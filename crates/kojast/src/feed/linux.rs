//! The Linux feed: inotify. One watch per folder, because a watch does not cover
//! what is below it (`a_watch_covers_one_folder_and_not_what_is_below_it`).
//!
//! Test names in comments are in `tests/inotify_facts.rs` and `tests/disk_facts.rs`.
//! Every one of them asserts, on the real system, the behaviour relied on where it is
//! named.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Seek};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use kojast_core::fault;
use kojast_core::live::{Change, Event};
use rustix::event::{PollFd, PollFlags, poll};
use rustix::fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags};
use rustix::fs::{AtFlags, CWD, Mode, OFlags, StatxAttributes, StatxFlags};
use rustix::io::Errno;

use crate::Error;
use crate::walk::is_gone;

/// What to report about each folder. `MODIFY` is needed beside `CLOSE_WRITE` for a
/// new size or time without a write (`every_kind_of_edit_is_reported_under_the_name_used`).
const MASK: WatchFlags = WatchFlags::CREATE
    .union(WatchFlags::DELETE)
    .union(WatchFlags::MOVED_FROM)
    .union(WatchFlags::MOVED_TO)
    .union(WatchFlags::ATTRIB)
    .union(WatchFlags::MODIFY)
    .union(WatchFlags::CLOSE_WRITE)
    .union(WatchFlags::MOVE_SELF)
    // `a_folder_that_cannot_be_read_or_is_a_link_cannot_be_watched`
    .union(WatchFlags::ONLYDIR)
    .union(WatchFlags::DONT_FOLLOW);

/// The kinds of file system that do not report every change to a watch, by the number that
/// statfs(2) gives for them, as in the system's `linux/magic.h`. Which they are is from
/// inotify(7): it "does not catch remote events that occur on network filesystems", and
/// "pseudo-filesystems such as /proc, /sys" cannot be watched
/// (`a_program_that_starts_brings_no_event_about_its_folder_in_proc`). `/dev/pts`, which it
/// names too, can be (`a_new_terminal_is_reported_in_dev_pts`).
const NOT_ALL_REPORTED: &[(u32, &str)] = &[
    (0x6969, "nfs"),
    (0x517B, "smb"),
    (0xFE53_4D42, "smb"),
    (0xFF53_4D42, "cifs"),
    (0x5346_414F, "afs"),
    (0x6B41_4653, "afs"),
    (0x7375_7245, "coda"),
    (0x00C3_6400, "ceph"),
    (0x564C, "ncp"),
    (0x2003_0528, "orangefs"), // From the system's `fs/orangefs/protocol.h`.
    // From `lustre_user.h`, which was in the system's `drivers/staging` up to version 4.17.
    (0x0BD0_0BD0, "lustre"),
    (0x1983_0326, "beegfs"), // From its own `FhgfsOpsSuper.h`.
    // Shared with other computers as a disk, or with the host of a virtual machine.
    (0x7461_636F, "ocfs2"),
    (0x0116_1970, "gfs2"), // From the system's `linux/gfs2_ondisk.h`.
    (0x0102_1997, "9p"),
    (0x786F_4256, "vboxsf"), // From the system's `fs/vboxsf/super.c`.
    (0x00C0_FFEE, "hostfs"),
    (0xBACB_ACBC, "vmhgfs"), // From `hgfsDevLinux.h` of open-vm-tools.
    (FUSE, "fuse"),
    (0x9FA0, "proc"),
    (0x6265_6572, "sysfs"),
    (0x0027_E0EB, "cgroup"),
    (0x6367_7270, "cgroup2"),
    (0x6462_6720, "debugfs"),
    (0x7472_6163, "tracefs"),
];

/// Whatever a program makes of it: a network folder, as `sshfs` does, or a disk of this computer.
const FUSE: u32 = 0x6573_5546;

/// The mounts that this process sees, one in a line. No watch reports that something is mounted
/// on its folder. This file is marked "with priority" for poll(2) when a line has come, gone or
/// changed since that was last said, or since it was opened: proc_pid_mounts(5), and
/// `mounts_poll()` in the system's `fs/proc_namespace.c`. The hosted run `mounts` asserts both.
const MOUNTS: &str = "/proc/self/mountinfo";

/// By the path below the root, what is mounted there, the one over the other: the number of each
/// mount, that of its file system, and which folder or file of it is shown. What is mounted on
/// the root or above it has the empty path. A number can be used again, so another folder
/// or file can have the same line. If the one before was deleted or moved, its own watch says so.
/// Not if a folder above it was moved, or if a program still has it open: then nothing says it
/// when the unmount and the new mount both come before the table is read once (issue 122).
type Table = BTreeMap<PathBuf, Vec<Vec<u8>>>;

/// Bytes in a record before its name (`a_read_gives_whole_events_or_none`).
const HEAD: usize = 16;

/// A folder above the root can be moved away and back, and nothing says so
/// (`a_folder_whose_parent_was_moved_says_nothing`). So "not found" below the root may be about
/// the root.
pub const ROOT_CAN_BE_AWAY: bool = true;

/// The root, held open. What is not found through it is not there, wherever the root is by now
/// (`a_folder_that_is_held_is_read_and_watched_wherever_it_is`). Not to be kept: its file
/// system cannot be unmounted meanwhile.
pub struct Held {
    way: PathBuf,
    _root: OwnedFd,
}

impl Held {
    pub fn at(&self, path: &Path) -> PathBuf {
        self.way.join(path)
    }
}

pub struct Feed {
    root: PathBuf,
    /// Which folder the root was when the feed was opened.
    was: (u64, u64),
    queue: Arc<OwnedFd>,
    /// The paths each watch stands for. There can be two for a moment: a folder is
    /// found under its new path before the event that says it left the old one, and
    /// the system then gives the same watch again
    /// (`a_watch_follows_its_folder_and_a_second_watch_has_the_same_number`). An event
    /// is reported for both; a wrong one costs a look at the disk and nothing else.
    paths: HashMap<i32, BTreeSet<PathBuf>>,
    watches: HashMap<PathBuf, i32>,
    /// The folders at which a file system begins that does not report every change, with its
    /// number. What is below one on the same file system is not said again.
    not_all_reported: BTreeMap<PathBuf, u64>,
    table: File,
    /// Whether the reader has said that the table has changed, and it was not read since. So
    /// it is read once, however often it changes until then.
    is_told: Arc<AtomicBool>,
    mounts: Table,
    /// Whether what is mounted can have another path since the table was read. The rename of a
    /// folder above it does not mark the table, nor does that of a file on which it is mounted, in
    /// another namespace; and nobody hears one in a folder without a watch.
    is_old: bool,
    /// Whether the table was read while the root was away, so that it was not compared.
    is_behind: bool,
    /// The mounted files of which not every change is reported, and why.
    unreported: BTreeMap<PathBuf, String>,
    /// The folders of mounted files of which something else is to be said than `watch` said.
    untold: BTreeSet<PathBuf>,
}

/// Where the root is.
pub struct Place {
    root: PathBuf,
    /// Which folder it was when the feed was opened.
    was: (u64, u64),
}

pub struct Reader {
    queue: Arc<OwnedFd>,
    /// The table of mounts, opened for this alone.
    wakes: OwnedFd,
    is_told: Arc<AtomicBool>,
    /// What one read can fill. Each batch gets a copy of its own bytes only, because any
    /// number of batches can wait to be applied.
    buffer: Vec<u8>,
}

impl Feed {
    pub fn open(root: &Path) -> Result<(Self, Reader, Place), Error> {
        // Without it nobody would know that something was mounted, and no answer could say so.
        let open = || File::open(MOUNTS).map_err(|e| Error::io("open", Path::new(MOUNTS), e));
        // First what tells of changes, and then what is read.
        let wakes = open()?;
        Self::open_with(root, open()?, wakes.into())
    }

    /// With this as the table of mounts, and this to wait for its changes. Only tests may call it
    /// from outside: over a made-up table the feed misses every real mount.
    pub fn open_with(
        root: &Path,
        table: File,
        wakes: OwnedFd,
    ) -> Result<(Self, Reader, Place), Error> {
        let failed = |e| Error::io("watch", root, e);
        let queue = inotify::init(CreateFlags::CLOEXEC);
        let queue = Arc::new(queue.map_err(|e| failed(e.into()))?);
        let reader = Reader {
            queue: Arc::clone(&queue),
            wakes,
            is_told: Arc::default(),
            buffer: vec![0; 64 * 1024],
        };
        let was = place_of(root).map_err(failed)?;
        let mut feed = Feed {
            root: root.to_path_buf(),
            was,
            queue,
            paths: HashMap::new(),
            watches: HashMap::new(),
            not_all_reported: BTreeMap::new(),
            table,
            is_told: Arc::clone(&reader.is_told),
            mounts: Table::new(),
            is_old: false,
            is_behind: false,
            unreported: BTreeMap::new(),
            untold: BTreeSet::new(),
        };
        let mounts = feed.read_table();
        feed.mounts = mounts.map_err(|e| Error::io("read", Path::new(MOUNTS), e))?;
        for path in feed.mounts.keys().cloned().collect::<Vec<_>>() {
            feed.watch_if_file(&path);
        }
        let place = Place {
            root: root.to_path_buf(),
            was,
        };
        Ok((feed, reader, place))
    }

    /// Opens the root by its path. An error as for a path that leads nowhere if it is not there or
    /// is another folder.
    pub fn hold(&self) -> io::Result<Held> {
        let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC;
        let root = rustix::fs::open(&self.root, flags, Mode::empty())?;
        let way = PathBuf::from(format!("/proc/self/fd/{}", root.as_raw_fd()));
        let (is, way) = match place_of(&way) {
            Ok(is) => (is, way),
            // Dropped: why. There is no `/proc`, so the path has to do, which a second move
            // at the wrong moment can still lead astray.
            Err(_) => (place_of(&self.root)?, self.root.clone()),
        };
        if is != self.was {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(Held { way, _root: root })
    }

    /// As [`Feed::watch`], but found through `root`.
    pub fn watch_in(&mut self, root: &Held, folder: &Path) -> io::Result<()> {
        self.watch_at(&root.at(folder), folder)
    }

    /// The root is watched twice when `watch.rs` starts: before it says so, and again
    /// before the root is listed. A watch that is there already is kept
    /// (`a_second_watch_of_a_folder_keeps_the_events_that_wait`), because ending it would
    /// drop what has happened in between, see `forget`.
    ///
    /// `Unsupported` says that the folder is watched, and that not every change in it or below
    /// it will be reported. On most kinds what this computer changes there is; on 9p that holds
    /// for what lies directly in the mounted folder, and not below it (X-W30c-6).
    pub fn watch(&mut self, folder: &Path) -> io::Result<()> {
        self.watch_at(&self.root.join(folder), folder)
    }

    fn watch_at(&mut self, path: &Path, folder: &Path) -> io::Result<()> {
        self.add_watch(path, folder, MASK)?;
        if self.is_behind && folder.as_os_str().is_empty() {
            // Dropped: what the table says of each place. All below the root is read next.
            drop(self.look_at_table()?);
        }
        // Each time: one could not be seen before if the folder was shut, or if something else
        // was mounted over it, and nothing in the table changes with that.
        let below = self.mounts.range(folder.to_path_buf()..);
        let below = below.map(|(on, _)| on);
        let below = below.take_while(|on| on.starts_with(folder));
        let files = below.filter(|on| on.parent() == Some(folder)).cloned();
        for file in files.collect::<Vec<_>>() {
            self.watch_if_file(&file);
        }
        self.untold.remove(folder); // It is said below.
        let why = match self.begins_not_all_reported(path, folder)? {
            Some(kind) => {
                format!("on another file system ({kind}), which does not report every change")
            }
            None => {
                let mut files = self.unreported.iter();
                let Some((file, why)) = files.find(|(file, _)| file.parent() == Some(folder))
                else {
                    return Ok(());
                };
                // Dropped: nothing. What has a folder has a name.
                let name = file.file_name().unwrap_or_default();
                format!(
                    "a file is mounted in it, {name:?}, not all changes of which are reported: {why}"
                )
            }
        };
        Err(io::Error::new(io::ErrorKind::Unsupported, why))
    }

    /// The kind of the file system of `folder`, which is at `path`, if it is one that does not
    /// report every change and is not that of a folder above it for which this was said. Asked
    /// each time, since another one can be there now.
    fn begins_not_all_reported(
        &mut self,
        path: &Path,
        folder: &Path,
    ) -> io::Result<Option<&'static str>> {
        self.not_all_reported.remove(folder);
        let Some((kind, device)) = not_all_reported(path)? else {
            return Ok(None);
        };
        let mut above = folder.ancestors().skip(1);
        let above = above.find_map(|above| self.not_all_reported.get(above));
        if above == Some(&device) {
            return Ok(None);
        }
        self.not_all_reported.insert(folder.to_path_buf(), device);
        Ok(Some(kind))
    }

    fn add_watch(&mut self, path: &Path, folder: &Path, mask: WatchFlags) -> io::Result<()> {
        let watch = inotify::add_watch(&self.queue, path, mask);
        // Dropped: nothing. The error is returned below, after the old watch has ended.
        if watch.ok() != self.watches.get(folder).copied() {
            self.end_watch(folder)?; // It was for another folder, or there is none now.
            self.is_old |= mask.contains(WatchFlags::ONLYDIR); // Until now nobody heard.
        }
        let watch = watch.map_err(not_added)?;
        self.watches.insert(folder.to_path_buf(), watch);
        let paths = self.paths.entry(watch).or_default();
        paths.insert(folder.to_path_buf());
        Ok(())
    }

    /// The system's watch ends when no path needs it. Events of an ended watch that
    /// are still in the queue are then dropped unseen. They are not lost: they
    /// happened before the watch ended, and the folder, if it is still under the root,
    /// is listed after that. Its number never means another folder
    /// (`a_removed_watch_says_so_last_and_its_number_is_not_used_again`).
    pub fn forget(&mut self, folder: &Path) -> io::Result<()> {
        // A file can be mounted there by now. It has a watch of its own, which stays.
        if self.mounts.contains_key(folder) && self.watch_if_file(folder) {
            self.not_all_reported.remove(folder);
            return Ok(());
        }
        self.end_watch(folder)
    }

    fn end_watch(&mut self, folder: &Path) -> io::Result<()> {
        self.not_all_reported.remove(folder);
        let Some(watch) = self.watches.remove(folder) else {
            return Ok(());
        };
        let Some(paths) = self.paths.get_mut(&watch) else {
            return Ok(());
        };
        paths.remove(folder);
        if !paths.is_empty() {
            return Ok(());
        }
        self.paths.remove(&watch);
        match inotify::remove_watch(&self.queue, watch) {
            // It ended with its folder: `a_deleted_folder_loses_its_watch`.
            Ok(()) | Err(Errno::INVAL) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// An empty batch is no record: the reader says with it that the table of mounts has changed.
    pub fn next_events(
        &mut self,
        batch: &mut &[u8],
        _: &dyn Fn(&Path) -> bool,
    ) -> io::Result<Vec<Event>> {
        if batch.is_empty() {
            return self.look_at_table();
        }
        let record = Record::take(batch)?;
        let has = |flags: ReadFlags| record.mask.intersects(flags);
        // `an_overflow_is_one_event_after_the_last_one_kept_and_the_feed_recovers`
        if has(ReadFlags::QUEUE_OVERFLOW) {
            self.is_old = true; // A folder with a mount below it can have moved.
            return Ok(vec![Event::Lost]);
        }
        if has(ReadFlags::IGNORED) {
            // Not ended by us, or it would have no paths any more. Normally the folder
            // was deleted and its parent says so too; the root has no parent.
            // Dropped: we ended this watch ourselves, so it has no paths and nothing to say.
            let paths = self.paths.remove(&record.watch).unwrap_or_default();
            for path in &paths {
                self.watches.remove(path);
                if self.mounts.contains_key(path) {
                    self.watch_if_file(path); // Another one, with the same line in the table.
                }
            }
            let unsure = |path| Event::Name(path, Change::Unsure);
            return Ok(paths.into_iter().map(unsure).collect());
        }
        // What is mounted below a folder moves with it, and that does not mark the table. Of one
        // that is moved in, nobody here knows whether there is something.
        let is_moved = has(ReadFlags::MOVED_FROM | ReadFlags::MOVED_TO);
        self.is_old |= is_moved && has(ReadFlags::ISDIR);
        let Some(folders) = self.paths.get(&record.watch).cloned() else {
            return Ok(Vec::new()); // See `forget`.
        };
        if record.name.is_empty() {
            // About the watched folder itself. Its parent reports that too, except for
            // the root (`a_change_of_access_is_reported_by_the_parent_and_by_the_folder`,
            // `a_moved_folder_says_so_itself`) and for what is mounted: its parent knows
            // what lies under that.
            let mut events = Vec::new();
            for path in folders {
                let is_root = path.as_os_str().is_empty();
                if !is_root && !self.mounts.contains_key(&path) {
                    continue;
                }
                let change = if has(ReadFlags::MOVE_SELF) {
                    // By now another one can be mounted there, with the same line in the table.
                    self.watch_if_file(&path);
                    Change::Unsure
                } else if !has(ReadFlags::ISDIR) {
                    Change::Edited // A mounted file.
                } else if has(ReadFlags::ATTRIB) {
                    self.touched(&path)
                } else {
                    continue;
                };
                events.push(Event::Name(path, change));
            }
            return Ok(events);
        }
        // A rename is two events (`events_arrive_in_order_across_folders`), and its cookie
        // is not used: each name is looked at.
        let is_touched = has(ReadFlags::ATTRIB) && has(ReadFlags::ISDIR);
        let change = if has(ReadFlags::CREATE | ReadFlags::MOVED_TO) {
            Change::Appeared
        } else if has(ReadFlags::DELETE | ReadFlags::MOVED_FROM) {
            Change::Vanished
        } else if is_touched {
            Change::Touched // It may be listable now, or no longer.
        } else {
            Change::Edited
        };
        let mut events = Vec::new();
        for folder in folders {
            let path = folder.join(record.name);
            // Files are renamed all the time, so of one it is asked whether it is mounted on.
            self.is_old |= is_moved
                && (self.mounts.contains_key(&path)
                    || has(ReadFlags::MOVED_TO) && may_be_mounted_on(&self.root.join(&path)));
            let change = match change {
                Change::Touched => self.touched(&path),
                change => change,
            };
            events.push(Event::Name(path, change));
        }
        Ok(events)
    }

    /// To be asked before anybody is told that nothing is left to be done: the table is read then
    /// if it can be out of date, once for all that has made it so.
    pub fn look_again(&mut self) -> io::Result<Vec<Event>> {
        match self.is_old {
            true => self.look_at_table(),
            false => Ok(self.told()),
        }
    }

    /// They are watched again before they are listed, and `watch` says how it is now.
    fn told(&mut self) -> Vec<Event> {
        let folders = std::mem::take(&mut self.untold).into_iter();
        folders.map(|it| Event::Name(it, Change::Touched)).collect()
    }

    /// Reads the table of mounts again. What is there now, and what is below it, is to be read
    /// again wherever something was mounted or unmounted since the last time.
    fn look_at_table(&mut self) -> io::Result<Vec<Event>> {
        // Before it is read: a change from now on is said again.
        self.is_told.store(false, Ordering::SeqCst);
        let now = self.read_table()?;
        // While the root is away its paths are not those of the table. Whoever takes this looks
        // for it, and has it watched and read again if it is back: then the table is compared.
        // If a folder above it is shut for a while, the paths in the table stay, unless the root is
        // away as well. So the table is compared, and once more later. Each look at what has
        // changed fails until then, and is made again.
        let is = place_of(&self.root);
        self.is_old = is.is_err();
        self.is_behind = is.map_or_else(|e| is_gone(&e), |is| is != self.was);
        if self.is_behind {
            return Ok(vec![Event::Name(PathBuf::new(), Change::Unsure)]);
        }
        let before = std::mem::replace(&mut self.mounts, now);
        let paths: BTreeSet<_> = before.keys().chain(self.mounts.keys()).collect();
        let is_other = |path: &&PathBuf| before.get(*path) != self.mounts.get(*path);
        let changed: Vec<PathBuf> = paths.into_iter().filter(is_other).cloned().collect();
        let mut events = Vec::new();
        for path in changed {
            events.push(Event::Name(path.clone(), Change::Unsure));
            if path.as_os_str().is_empty() {
                continue; // The root, or above it: `Place` knows whether it is still the same.
            }
            self.end_watch(&path)?;
            if self.mounts.contains_key(&path) {
                self.watch_if_file(&path);
            } else {
                self.is_unreported(&path, None);
            }
        }
        events.extend(self.told());
        Ok(events)
    }

    fn read_table(&mut self) -> io::Result<Table> {
        let mut table = Vec::new();
        self.table.rewind()?;
        self.table.read_to_end(&mut table)?;
        mounts_in(&table, &self.root).ok_or_else(|| {
            io::Error::other(format!(
                "{MOUNTS} was cut short or has a line of another form"
            ))
        })
    }

    /// If a file is mounted at `path`, watches that: the watch of the folder it is in reports no
    /// change of it, by whatever path it is made (issue 112). Whether it is one. Not so a device or
    /// a pipe: what is written to it is not in the index, and each write would be an event
    /// (`each_write_to_a_device_is_reported_to_a_watch_of_it`, issue 132).
    fn watch_if_file(&mut self, path: &Path) -> bool {
        let on = self.root.join(path);
        // Dropped: why nothing can be said of it. Then its name in the folder says that, or
        // there is none, as something else is mounted above it.
        let is_file = std::fs::symlink_metadata(&on).is_ok_and(|it| it.is_file());
        if !is_file {
            self.is_unreported(path, None);
            return false;
        }
        let watched = self.add_watch(&on, path, MASK.difference(WatchFlags::ONLYDIR));
        let why = match watched.and_then(|()| not_all_reported(&on)) {
            Ok(None) => None,
            Ok(Some((kind, _))) => Some(format!("on another file system ({kind})")),
            Err(e) => Some(e.to_string()),
        };
        self.is_unreported(path, why);
        true
    }

    /// Why not every change of the mounted file `path` is reported, if so. Its folder is told if
    /// that was not said before.
    fn is_unreported(&mut self, path: &Path, why: Option<String>) {
        if self.unreported.get(path) == why.as_ref() {
            return;
        }
        self.untold.extend(path.parent().map(Path::to_path_buf));
        self.unreported.remove(path);
        self.unreported
            .extend(why.map(|why| (path.to_path_buf(), why)));
    }

    /// The times or the access of the folder at `path` have changed. Whether it is still
    /// the one that was listed is known by its watch: a second watch of the same folder has
    /// the same number and keeps the events that wait
    /// (`a_watch_follows_its_folder_and_a_second_watch_has_the_same_number`,
    /// `a_second_watch_of_a_folder_keeps_the_events_that_wait`). If it had none, or cannot
    /// be watched now, nobody can tell.
    fn touched(&mut self, path: &Path) -> Change {
        let before = self.watches.get(path).copied();
        // Dropped: why it cannot be watched. It is read again, and that says it.
        let is_watched =
            before.is_some() && self.add_watch(&self.root.join(path), path, MASK).is_ok();
        let is_same = self.watches.get(path).copied() == before || fault::ALWAYS_THE_SAME;
        if is_watched && is_same {
            Change::Touched
        } else {
            Change::Unsure
        }
    }
}

impl Place {
    /// The root is watched like any folder and reports what happens to itself, see
    /// `next_events`. But nothing is reported when a folder above it is moved
    /// (`a_folder_whose_parent_was_moved_says_nothing`), so whether its path still leads
    /// to it is asked (`a_folder_keeps_its_numbers_when_it_is_moved`). Any error but "gone"
    /// says nothing about the root.
    pub fn look(&mut self) -> io::Result<Option<Event>> {
        if place_of(&self.root)? != self.was {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(None)
    }
}

/// Whether something is mounted on `path`. Also if nobody can tell: it is not there by now, or the
/// system is older than Linux 5.8.
fn may_be_mounted_on(path: &Path) -> bool {
    let flags = AtFlags::SYMLINK_NOFOLLOW | AtFlags::NO_AUTOMOUNT | AtFlags::STATX_DONT_SYNC;
    let seen = rustix::fs::statx(CWD, path, flags, StatxFlags::empty());
    let mount = StatxAttributes::MOUNT_ROOT;
    // Dropped: why it cannot be seen. The table is read then, which is only slower.
    !seen.is_ok_and(|it| {
        it.stx_attributes_mask.contains(mount) && !it.stx_attributes.contains(mount)
    })
}

/// The kind of the file system at `path`, if it does not report every change, and its number.
fn not_all_reported(path: &Path) -> io::Result<Option<(&'static str, u64)>> {
    // The numbers have 32 bits, in a field that has more on most systems.
    let number = rustix::fs::statfs(path)?.f_type as u32;
    let Some((_, kind)) = NOT_ALL_REPORTED.iter().find(|(of, _)| *of == number) else {
        return Ok(None);
    };
    let device = std::fs::metadata(path)?.dev();
    // A disk has a number of its own there, and what is no disk has 0.
    let is_disk = number == FUSE && rustix::fs::major(device) != 0;
    Ok((!is_disk).then_some((*kind, device)))
}

/// What the table says of the root and of what is below it. Nothing if it is not whole. Its form is
/// in proc_pid_mountinfo(5): number, number of the parent, file system, what is shown of it,
/// where, and more.
fn mounts_in(table: &[u8], root: &Path) -> Option<Table> {
    let mut mounts = Table::new();
    for line in table.strip_suffix(b"\n")?.split(|byte| *byte == b'\n') {
        let mut fields = line.split(|byte| *byte == b' ');
        let (number, _, system) = (fields.next()?, fields.next()?, fields.next()?);
        let (shown, on, _) = (fields.next()?, fields.next()?, fields.next()?);
        let on = PathBuf::from(OsString::from_vec(unescaped(on)?));
        let path = match on.strip_prefix(root) {
            Ok(below) => below.to_path_buf(),
            Err(_) if root.starts_with(&on) => PathBuf::new(),
            Err(_) => continue,
        };
        let mount = [number, system, shown].join(&b' ');
        mounts.entry(path).or_default().push(mount);
    }
    Some(mounts)
}

/// A space, a tab, a new line and a backslash are written as a backslash and three octal digits.
fn unescaped(mut text: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len());
    while let Some((byte, mut rest)) = text.split_first() {
        let mut byte = *byte;
        if byte == b'\\' {
            let digits;
            (digits, rest) = rest.split_at_checked(3)?;
            // Dropped: why it is no number. The caller says that the table is not whole.
            byte = u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok()?;
        }
        bytes.push(byte);
        text = rest;
    }
    Some(bytes)
}

/// Why there is no watch, as a user is told. The system says "No space left on device" when its
/// table of watches is full, which is not about a disk.
fn not_added(error: Errno) -> io::Error {
    match error {
        Errno::NOSPC => io::Error::new(
            io::ErrorKind::StorageFull,
            "the system's limit of watches is reached (fs.inotify.max_user_watches)",
        ),
        error => error.into(),
    }
}

/// The numbers of the file system and of the folder at `path`.
fn place_of(path: &Path) -> io::Result<(u64, u64)> {
    let meta = std::fs::metadata(path)?;
    Ok((meta.dev(), meta.ino()))
}

/// A name on Linux is found by its exact bytes and by nothing else
/// (`a_name_is_found_by_its_exact_bytes_and_nothing_else`), except in folders that were
/// set to ignore case, which are not provided for.
pub fn is_spelled_so(_path: &Path) -> io::Result<bool> {
    Ok(true)
}

impl Reader {
    /// Waits for changes. A read gives whole records only
    /// (`a_read_gives_whole_events_or_none`). An empty batch says that the table of mounts has
    /// changed.
    pub fn next(&mut self) -> io::Result<Vec<u8>> {
        loop {
            let table = PollFd::new(&self.wakes, PollFlags::PRI);
            let mut asked = [table, PollFd::new(&*self.queue, PollFlags::IN)];
            match poll(&mut asked, None) {
                Err(Errno::INTR) => continue,
                ready => ready?,
            };
            let [table, queue] = asked.map(|asked| asked.revents());
            // With the mark comes an error, which is none.
            if !table.is_empty() && !table.contains(PollFlags::PRI) {
                let why = format!("{MOUNTS} no longer says when it changes");
                return Err(io::Error::other(why));
            }
            // The mark is gone with this. If it was said before and the table was not read
            // since, that reading will see this change too.
            if table.contains(PollFlags::PRI) && !self.is_told.swap(true, Ordering::SeqCst) {
                return Ok(Vec::new());
            }
            if queue.is_empty() {
                continue;
            }
            match rustix::io::read(&self.queue, &mut self.buffer) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(length) => return Ok(self.buffer[..length].to_vec()),
                Err(Errno::INTR) => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
}

/// One `struct inotify_event`: watch, mask, cookie and name length, four bytes each,
/// then the name, filled up with zeros. The bytes of the name are those on the disk
/// (`odd_names_are_reported_unchanged`).
struct Record<'a> {
    watch: i32,
    mask: ReadFlags,
    name: &'a OsStr,
}

impl<'a> Record<'a> {
    /// Takes the first record off `batch`. Bytes that do not fit are an error.
    fn take(batch: &mut &'a [u8]) -> io::Result<Self> {
        Self::split(batch).ok_or_else(|| io::Error::other("inotify gave a broken record"))
    }

    fn split(batch: &mut &'a [u8]) -> Option<Self> {
        let (head, rest) = batch.split_at_checked(HEAD)?;
        // Dropped: nothing. Four bytes always fit.
        let number = |at: usize| head.get(at..at + 4)?.try_into().ok();
        let watch = i32::from_ne_bytes(number(0)?);
        let mask = u32::from_ne_bytes(number(4)?);
        // Dropped: why it does not fit. `take` returns an error for it.
        let length = usize::try_from(u32::from_ne_bytes(number(12)?)).ok()?;
        let (name, rest) = rest.split_at_checked(length)?;
        let end = name.iter().position(|b| *b == 0).unwrap_or(length);
        *batch = rest;
        Some(Record {
            watch,
            mask: ReadFlags::from_bits_retain(mask),
            name: OsStr::from_bytes(&name[..end]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_record_is_an_error_and_never_skipped() {
        let mut whole = Vec::new();
        for number in [7_u32, ReadFlags::CREATE.bits(), 0, 16] {
            whole.extend(number.to_ne_bytes());
        }
        whole.extend(b"name\0\0\0\0\0\0\0\0\0\0\0\0");
        for length in 1..whole.len() {
            assert!(Record::take(&mut &whole[..length]).is_err(), "{length}");
        }
        let mut batch = whole.as_slice();
        let record = Record::take(&mut batch).ok();
        let record = record.map(|r| (r.watch, r.mask, r.name.to_os_string()));
        assert_eq!(record, Some((7, ReadFlags::CREATE, "name".into())));
        assert!(batch.is_empty());
    }

    /// A new folder with the folder `d` in it, removed when dropped.
    struct Temp(PathBuf);

    impl Temp {
        fn new() -> io::Result<Self> {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let name = format!("kojast-touch-{}-{n}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            std::fs::create_dir_all(folder.join("d"))?;
            Ok(Temp(std::fs::canonicalize(folder)?))
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            if let Err(e) = std::fs::remove_dir_all(&self.0) {
                eprintln!("could not remove {:?}: {e}", self.0);
            }
        }
    }

    /// The events of what `change` does, with the root and `d` watched before it.
    fn events_of(
        temp: &Temp,
        change: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<Vec<Event>, Box<dyn std::error::Error>> {
        let (mut feed, mut reader, _) = Feed::open(&temp.0)?;
        feed.watch(Path::new(""))?;
        feed.watch(Path::new("d"))?;
        change(&temp.0)?;
        let batch = reader.next()?;
        let mut batch = batch.as_slice();
        let mut events = Vec::new();
        while !batch.is_empty() {
            events.extend(feed.next_events(&mut batch, &|_| false)?);
        }
        Ok(events)
    }

    fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }

    /// As `touch` does it: both times.
    fn touch(path: &Path) -> io::Result<()> {
        let now = std::time::SystemTime::now();
        let times = std::fs::FileTimes::new()
            .set_accessed(now)
            .set_modified(now);
        std::fs::File::open(path)?.set_times(times)
    }

    #[test]
    fn a_touched_folder_is_still_the_same() -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new()?;
        let about = |path: &str, change| vec![Event::Name(path.into(), change)];
        let touched = events_of(&temp, |root| touch(&root.join("d")))?;
        assert_eq!(touched, about("d", Change::Touched));
        let touched = events_of(&temp, |root| set_mode(&root.join("d"), 0o750))?;
        assert_eq!(touched, about("d", Change::Touched));
        assert_eq!(events_of(&temp, touch)?, about("", Change::Touched));
        // It cannot be asked.
        let refused = events_of(&temp, |root| set_mode(&root.join("d"), 0));
        set_mode(&temp.0.join("d"), 0o700)?;
        assert_eq!(refused?, about("d", Change::Unsure));
        Ok(())
    }

    /// `/proc` is the one kind of its sort that an ordinary user meets on every Linux
    /// (`a_program_that_starts_brings_no_event_about_its_folder_in_proc`).
    #[test]
    fn a_folder_whose_kind_does_not_report_every_change_is_said()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new()?;
        let (mut feed, _reader, _) = Feed::open(Path::new("/"))?;
        let plain = temp.0.strip_prefix("/")?;
        feed.watch(plain)?;
        // Each time it is watched: whoever has the reason may have dropped it.
        for _ in 0..2 {
            let why = feed.watch(Path::new("proc")).err().ok_or("nothing said")?;
            let why = why.to_string();
            assert!(why.starts_with("on another file system (proc)"), "{why}");
        }
        // It is said once, of the folder where the other file system begins.
        feed.watch(Path::new("proc/sys"))?;
        feed.forget(Path::new("proc"))?;
        assert!(feed.watch(Path::new("proc/sys")).is_err());
        Ok(())
    }

    /// As `/sys/fs/cgroup` below `/sys`: what is said of a file system is said of that one alone.
    #[test]
    fn a_kind_is_said_below_a_named_folder_of_another_file_system()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut feed, _reader, _) = Feed::open(Path::new("/"))?;
        let proc = place_of(Path::new("/proc"))?.0;
        for (above, is_said) in [(proc, false), (proc + 1, true)] {
            feed.not_all_reported.insert(PathBuf::new(), above);
            // In a container a file is mounted in it, which is another reason.
            let why = feed.watch(Path::new("proc")).err();
            let why = why.map(|e| e.to_string()).unwrap_or_default();
            assert_eq!(
                why.starts_with("on another file system (proc)"),
                is_said,
                "{why}"
            );
        }
        Ok(())
    }

    /// `ENOSPC` is "No space left on device", which has a user look at the disk (issue 65).
    #[test]
    fn a_full_table_of_watches_is_called_what_it_is() {
        let why = not_added(Errno::NOSPC);
        assert_eq!(why.kind(), io::ErrorKind::StorageFull);
        let why = why.to_string();
        let expected = "the system's limit of watches is reached (fs.inotify.max_user_watches)";
        assert_eq!(why, expected);
        let other = not_added(Errno::ACCESS);
        assert_eq!(other.raw_os_error(), Some(Errno::ACCESS.raw_os_error()));
    }

    /// The folder `root` with the folder `d` in it, beside a made-up table of mounts.
    struct Mounts {
        temp: Temp,
        root: PathBuf,
    }

    type Opened = (Feed, Reader, Place);

    /// Its number, the folder of its file system that it shows, and where it is.
    type Mount<'a> = (u32, &'a str, &'a Path);

    impl Mounts {
        fn new() -> io::Result<Self> {
            let temp = Temp::new()?;
            let root = temp.0.join("root");
            std::fs::create_dir_all(root.join("d"))?;
            let mounts = Mounts { temp, root };
            mounts.are(&[])?;
            Ok(mounts)
        }

        fn are(&self, mounts: &[Mount]) -> io::Result<()> {
            let mut table = b"21 1 8:1 / / rw,relatime shared:1 - ext4 /dev/a rw\n".to_vec();
            for (number, shows, on) in mounts {
                table.extend(format!("{number} 21 0:45 {shows} ").bytes());
                for byte in on.as_os_str().as_bytes() {
                    match byte {
                        // As the kernel writes them.
                        b' ' | b'\t' | b'\n' | b'\\' => {
                            table.extend(format!("\\{byte:03o}").bytes())
                        }
                        byte => table.push(*byte),
                    }
                }
                table.extend(b" rw shared:7 master:2 - tmpfs a\\040name rw,size=4k\n");
            }
            self.table_is(&table)
        }

        fn table_is(&self, bytes: &[u8]) -> io::Result<()> {
            std::fs::write(self.temp.0.join("table"), bytes)
        }

        fn open(&self, wakes: impl Into<OwnedFd>) -> Result<Opened, Box<dyn std::error::Error>> {
            let table = std::fs::File::open(self.temp.0.join("table"))?;
            Ok(Feed::open_with(&self.root, table, wakes.into())?)
        }

        /// Without anything that says that the table has changed.
        fn open_silent(&self) -> Result<Opened, Box<dyn std::error::Error>> {
            self.open(std::fs::File::open(self.temp.0.join("table"))?)
        }

        /// All events up to that of a file that is made now in `folder`, which is watched, and
        /// what is found then, as the engine asks for it.
        fn events(
            &self,
            feed: &mut Feed,
            reader: &mut Reader,
            folder: &str,
        ) -> Result<Vec<Event>, Box<dyn std::error::Error>> {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let last = Path::new(folder).join(format!("last-{n}"));
            std::fs::write(self.root.join(&last), "")?;
            let mut events = Vec::new();
            loop {
                let batch = reader.next()?;
                let mut batch = batch.as_slice();
                while !batch.is_empty() {
                    for event in feed.next_events(&mut batch, &|_| false)? {
                        if matches!(&event, Event::Name(path, _) if *path == last) {
                            events.extend(feed.look_again()?);
                            return Ok(events);
                        }
                        events.push(event);
                    }
                }
            }
        }
    }

    fn unsure(path: impl Into<PathBuf>) -> Event {
        Event::Name(path.into(), Change::Unsure)
    }

    /// An empty batch says that the table has changed (issue 34).
    #[test]
    fn a_mount_point_that_comes_goes_or_changes_is_looked_at_again()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let (d, at) = (mounts.root.join("d"), |name| mounts.root.join(name));
        let odd = OsStr::from_bytes(b"a b\tc\\d\ne\\040\xff");
        let (odd_at, beside) = (mounts.root.join(odd), mounts.temp.0.join("root2"));
        mounts.are(&[(30, "/", &d)])?;
        let (mut feed, _reader, _) = mounts.open_silent()?;
        let steps: [(&[Mount], Vec<Event>); 10] = [
            (&[(30, "/", &d)], vec![]), // It was there when the feed was opened.
            (&[], vec![unsure("d")]),
            (&[(31, "/", &d)], vec![unsure("d")]),
            (&[(31, "/", &d), (32, "/", &d)], vec![unsure("d")]), // One over the other.
            (&[(31, "/", &d), (32, "/", &d)], vec![]),
            (&[(33, "/", &d)], vec![unsure("d")]),
            (&[(33, "/x", &d)], vec![unsure("d")]), // The number is used again.
            (&[(33, "/x", &d), (34, "/", &beside)], vec![]),
            (&[(33, "/x", &d), (35, "/", &odd_at)], vec![unsure(odd)]),
            (
                &[(36, "/", &at("d/e")), (37, "/", &at("f"))],
                vec![unsure(odd), unsure("d"), unsure("d/e"), unsure("f")],
            ),
        ];
        for (nth, (table, expected)) in steps.into_iter().enumerate() {
            mounts.are(table)?;
            assert_eq!(
                feed.next_events(&mut &[][..], &|_| false)?,
                expected,
                "{nth}"
            );
        }
        Ok(())
    }

    /// Whoever takes that event asks `Place` whether the root is still the one that was opened.
    #[test]
    fn a_mount_on_or_above_the_root_is_about_the_root() -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        for on in [&mounts.root, &mounts.temp.0] {
            mounts.are(&[])?;
            let (mut feed, _reader, _) = mounts.open_silent()?;
            mounts.are(&[(30, "/", on)])?;
            assert_eq!(
                feed.next_events(&mut &[][..], &|_| false)?,
                [unsure("")],
                "{on:?}"
            );
        }
        Ok(())
    }

    /// Its paths are not those of the table then, and nothing marks the table when it is back.
    /// But the root is watched and read again.
    #[test]
    fn a_change_while_the_root_is_away_is_found_when_it_is_back()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let (file, other) = (mounts.root.join("f"), mounts.temp.0.join("other"));
        let away = mounts.temp.0.join("away");
        std::fs::write(&file, "")?;
        std::fs::hard_link(&file, &other)?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        std::fs::rename(&mounts.root, &away)?;
        mounts.are(&[(30, "/f", &away.join("f"))])?;
        assert_eq!(feed.next_events(&mut &[][..], &|_| false)?, [unsure("")]);
        assert!(feed.watch(Path::new("")).is_err(), "still away");
        std::fs::rename(&away, &mounts.root)?;
        mounts.are(&[(30, "/f", &file)])?;
        feed.watch(Path::new(""))?;
        mounts.events(&mut feed, &mut reader, "")?;
        std::fs::write(&other, "more")?;
        let events = mounts.events(&mut feed, &mut reader, "")?;
        let edited = Event::Name("f".into(), Change::Edited);
        assert!(events.contains(&edited), "{events:?}");
        assert_eq!(feed.next_events(&mut &[][..], &|_| false)?, []);
        Ok(())
    }

    /// Issue 112. A second name of the file stands for its other path, which the watch of the
    /// folder does not see either (the hosted run `mounts` mounts one).
    #[test]
    fn a_mounted_file_is_watched_itself() -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let (file, other) = (mounts.root.join("f"), mounts.temp.0.join("other"));
        std::fs::write(&file, "four")?;
        std::fs::hard_link(&file, &other)?;
        let edited = Event::Name("f".into(), Change::Edited);
        for is_first in [true, false] {
            let mounted: &[Mount] = &[(30, "/f", &file)];
            mounts.are(if is_first { mounted } else { &[] })?;
            let (mut feed, mut reader, _) = mounts.open_silent()?;
            feed.watch(Path::new(""))?;
            if !is_first {
                mounts.are(mounted)?;
                assert_eq!(feed.next_events(&mut &[][..], &|_| false)?, [unsure("f")]);
            }
            std::fs::write(&other, "no longer four")?;
            let events = mounts.events(&mut feed, &mut reader, "")?;
            assert!(events.contains(&edited), "{is_first}: {events:?}");
            // It is an ordinary file again.
            mounts.are(&[])?;
            assert_eq!(feed.next_events(&mut &[][..], &|_| false)?, [unsure("f")]);
            std::fs::write(&other, "again")?;
            let events = mounts.events(&mut feed, &mut reader, "")?;
            assert_eq!(events, [], "{is_first}");
        }
        Ok(())
    }

    /// Issue 132. Nothing that is written to a device or a pipe is in the index, and it can be
    /// written to without a break. The hosted run `mounts` mounts a device.
    #[test]
    fn a_mounted_device_or_pipe_is_not_watched_itself() -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        mounts.are(&[(30, "/null", Path::new("/dev/null"))])?;
        let table = std::fs::File::open(mounts.temp.0.join("table"))?;
        let (feed, ..) = Feed::open_with(Path::new("/dev"), table.try_clone()?, table.into())?;
        assert_eq!(feed.watches, HashMap::new());

        let (pipe, other) = (mounts.root.join("p"), mounts.temp.0.join("other"));
        let mode = rustix::fs::Mode::RWXU;
        rustix::fs::mknodat(rustix::fs::CWD, &pipe, rustix::fs::FileType::Fifo, mode, 0)?;
        std::fs::hard_link(&pipe, &other)?;
        mounts.are(&[(30, "/p", &pipe)])?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        // For both ways, or it would wait for who reads.
        let mut open = std::fs::File::options();
        std::io::Write::write_all(&mut open.read(true).write(true).open(&other)?, b"x")?;
        assert_eq!(mounts.events(&mut feed, &mut reader, "")?, []);
        Ok(())
    }

    /// No answer may say `complete` of its folder then.
    #[test]
    fn a_mounted_file_that_cannot_be_watched_is_said_of_its_folder()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let file = mounts.root.join("d/f");
        std::fs::write(&file, "")?;
        set_mode(&file, 0)?;
        mounts.are(&[(30, "/f", &file)])?;
        let (mut feed, _reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        let why = feed.watch(Path::new("d")).err().ok_or("nothing said")?;
        assert_eq!(why.kind(), io::ErrorKind::Unsupported);
        let why = why.to_string();
        assert!(why.starts_with("a file is mounted in it"), "{why}");
        assert_eq!(feed.look_again()?, [], "it was said just now");
        // Whoever names the folder hears of it when that changes.
        let of_folder = Event::Name("d".into(), Change::Touched);
        mounts.are(&[])?;
        let events = feed.next_events(&mut &[][..], &|_| false)?;
        assert_eq!(events, [unsure("d/f"), of_folder.clone()]);
        feed.watch(Path::new("d"))?;
        mounts.are(&[(31, "/f", &file)])?;
        let events = feed.next_events(&mut &[][..], &|_| false)?;
        assert_eq!(events, [unsure("d/f"), of_folder]);
        assert!(feed.watch(Path::new("d")).is_err());
        Ok(())
    }

    /// That changes the table and does not mark it as changed.
    #[test]
    fn what_is_mounted_below_a_renamed_folder_is_looked_for_in_the_table()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let [old, new, other] = ["d/f", "e/f", "other"].map(|name| mounts.root.join(name));
        std::fs::write(&old, "")?;
        std::fs::hard_link(&old, &other)?;
        mounts.are(&[(30, "/f", &old)])?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        assert_eq!(feed.look_again()?, []);
        std::fs::rename(mounts.root.join("d"), mounts.root.join("e"))?;
        mounts.are(&[(30, "/f", &new)])?;
        let events = mounts.events(&mut feed, &mut reader, "")?;
        assert!(events.contains(&unsure("e/f")), "{events:?}");
        std::fs::write(&other, "more")?;
        let events = mounts.events(&mut feed, &mut reader, "")?;
        let edited = Event::Name("e/f".into(), Change::Edited);
        assert!(events.contains(&edited), "{events:?}");
        Ok(())
    }

    /// Whether a change of `other`, a second name of the file `path`, is reported.
    fn is_followed(
        mounts: &Mounts,
        feed: &mut Feed,
        reader: &mut Reader,
        other: &Path,
        path: &str,
        beside: &str,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        mounts.events(feed, reader, beside)?; // What came before.
        std::fs::write(other, "another size")?;
        let events = mounts.events(feed, reader, beside)?;
        Ok(events.contains(&Event::Name(path.into(), Change::Edited)))
    }

    /// Nothing changes in the table when the folder is opened, but it is watched then.
    #[test]
    fn a_mounted_file_is_watched_when_its_folder_can_be_entered()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let (d, other) = (mounts.root.join("d"), mounts.temp.0.join("other"));
        std::fs::write(d.join("f"), "")?;
        std::fs::hard_link(d.join("f"), &other)?;
        mounts.are(&[(30, "/f", &d.join("f"))])?;
        set_mode(&d, 0)?;
        let opened = mounts.open_silent();
        set_mode(&d, 0o700)?;
        let (mut feed, mut reader, _) = opened?;
        feed.watch(Path::new("d"))?;
        assert!(is_followed(
            &mounts,
            &mut feed,
            &mut reader,
            &other,
            "d/f",
            "d"
        )?);
        Ok(())
    }

    /// There is no first half of such a rename, and the table is not marked as changed.
    #[test]
    fn what_is_mounted_below_a_folder_that_is_moved_in_is_looked_for_in_the_table()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let [out, other] = ["out", "other"].map(|name| mounts.temp.0.join(name));
        std::fs::create_dir(&out)?;
        std::fs::write(out.join("f"), "")?;
        std::fs::hard_link(out.join("f"), &other)?;
        mounts.are(&[(30, "/f", &out.join("f"))])?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        assert_eq!(feed.look_again()?, []);
        std::fs::rename(&out, mounts.root.join("in"))?;
        mounts.are(&[(30, "/f", &mounts.root.join("in/f"))])?;
        assert!(is_followed(
            &mounts,
            &mut feed,
            &mut reader,
            &other,
            "in/f",
            ""
        )?);
        Ok(())
    }

    /// As when the folder around it was shut, or was not reached by the first scan. Nothing says
    /// that there was a rename.
    #[test]
    fn what_is_mounted_below_a_folder_that_was_renamed_unheard_is_looked_for()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let (d, other) = (mounts.root.join("d"), mounts.temp.0.join("other"));
        std::fs::create_dir(d.join("old"))?;
        std::fs::write(d.join("old/f"), "")?;
        std::fs::hard_link(d.join("old/f"), &other)?;
        mounts.are(&[(30, "/f", &d.join("old/f"))])?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        assert_eq!(feed.look_again()?, []);
        std::fs::rename(d.join("old"), d.join("new"))?;
        mounts.are(&[(30, "/f", &d.join("new/f"))])?;
        assert_eq!(feed.look_again()?, [], "nobody heard of anything");
        feed.watch(Path::new("d"))?;
        feed.watch(Path::new("d/new"))?;
        assert!(is_followed(
            &mounts,
            &mut feed,
            &mut reader,
            &other,
            "d/new/f",
            ""
        )?);
        Ok(())
    }

    /// It cannot be seen then, but it is not away: to read all of it again would lose all of it.
    #[test]
    fn a_root_below_a_shut_folder_is_not_taken_for_another()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let d = mounts.root.join("d");
        mounts.are(&[(30, "/", &d)])?;
        let (mut feed, _reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        mounts.are(&[])?;
        set_mode(&mounts.temp.0, 0)?;
        let found = feed.look_again();
        set_mode(&mounts.temp.0, 0o700)?;
        assert_eq!(found?, [unsure("d")]);
        // The root can have been away as well, and be back.
        mounts.are(&[(30, "/", &d)])?;
        assert_eq!(feed.look_again()?, [unsure("d")]);
        assert_eq!(feed.look_again()?, []);
        Ok(())
    }

    /// Where something is mounted on it, that is refused; another namespace can do it.
    #[test]
    fn a_mounted_file_that_is_renamed_itself_is_watched_under_its_new_name()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let [old, new, other] = ["d/f", "d/g", "../other"].map(|name| mounts.root.join(name));
        std::fs::write(&old, "")?;
        std::fs::hard_link(&old, &other)?;
        mounts.are(&[(30, "/f", &old)])?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        feed.watch(Path::new("d"))?;
        assert_eq!(feed.look_again()?, []);
        std::fs::rename(&old, &new)?;
        mounts.are(&[(30, "/f", &new)])?;
        assert!(is_followed(
            &mounts,
            &mut feed,
            &mut reader,
            &other,
            "d/g",
            ""
        )?);
        Ok(())
    }

    /// An editor renames one with each save.
    #[test]
    fn the_rename_of_an_ordinary_file_has_no_table_read() -> Result<(), Box<dyn std::error::Error>>
    {
        let mounts = Mounts::new()?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        assert_eq!(feed.look_again()?, []);
        mounts.table_is(b"cut short")?;
        std::fs::write(mounts.root.join("new"), "")?;
        std::fs::rename(mounts.root.join("new"), mounts.root.join("f"))?;
        mounts.events(&mut feed, &mut reader, "")?;
        assert!(may_be_mounted_on(Path::new("/proc")));
        assert!(!may_be_mounted_on(&mounts.root.join("f")));
        assert!(may_be_mounted_on(&mounts.root.join("new")), "it has gone");
        // Nobody can tell what this one was.
        std::fs::rename(mounts.root.join("f"), mounts.root.join("short"))?;
        std::fs::remove_file(mounts.root.join("short"))?;
        assert!(mounts.events(&mut feed, &mut reader, "").is_err());
        Ok(())
    }

    /// Its reading takes long if it is long. A table that is cut short makes each one an error.
    #[test]
    fn many_renames_have_the_table_read_once() -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        assert_eq!(feed.look_again()?, []);
        mounts.table_is(b"cut short")?;
        for (from, to) in [("d", "e"), ("e", "d"), ("d", "e")] {
            std::fs::rename(mounts.root.join(from), mounts.root.join(to))?;
        }
        let batch = reader.next()?;
        let mut batch = batch.as_slice();
        while !batch.is_empty() {
            feed.next_events(&mut batch, &|_| false)?;
        }
        assert!(feed.look_again().is_err());
        mounts.are(&[])?;
        Ok(())
    }

    /// The first watch has ended by then.
    #[test]
    fn a_mounted_file_that_is_refused_a_second_watch_is_said_of_its_folder()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let (file, other) = (mounts.root.join("d/f"), mounts.temp.0.join("other"));
        std::fs::write(&file, "")?;
        std::fs::hard_link(&file, &other)?;
        mounts.are(&[(30, "/f", &file)])?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        feed.watch(Path::new("d"))?;
        set_mode(&file, 0)?;
        std::fs::rename(&other, mounts.temp.0.join("moved"))?;
        let events = mounts.events(&mut feed, &mut reader, "")?;
        let of_folder = Event::Name("d".into(), Change::Touched);
        assert!(events.contains(&of_folder), "{events:?}");
        assert!(feed.watch(Path::new("d")).is_err());
        assert_eq!(feed.look_again()?, [], "it was said");
        std::fs::remove_file(&file)?;
        feed.watch(Path::new("d"))?; // Nothing is left to be said.
        Ok(())
    }

    /// The rename of a folder with a mount below it can be among them.
    #[test]
    fn the_table_is_read_again_after_lost_events() -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let [old, new, other] = ["d/f", "e/f", "../other"].map(|name| mounts.root.join(name));
        std::fs::write(&old, "")?;
        std::fs::hard_link(&old, &other)?;
        mounts.are(&[(30, "/f", &old)])?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        // Nothing is watched yet, so nothing is said of it.
        std::fs::rename(mounts.root.join("d"), mounts.root.join("e"))?;
        mounts.are(&[(30, "/f", &new)])?;
        let mut loss = Vec::new();
        loss.extend((-1_i32).to_ne_bytes());
        for number in [ReadFlags::QUEUE_OVERFLOW.bits(), 0, 0] {
            loss.extend(number.to_ne_bytes());
        }
        let events = feed.next_events(&mut loss.as_slice(), &|_| false)?;
        assert_eq!(events, [Event::Lost]);
        assert_eq!(feed.look_again()?, [unsure("d/f"), unsure("e/f")]);
        feed.watch(Path::new(""))?;
        feed.watch(Path::new("e"))?;
        assert!(is_followed(
            &mounts,
            &mut feed,
            &mut reader,
            &other,
            "e/f",
            ""
        )?);
        Ok(())
    }

    /// Unmounted, moved away, made anew and mounted again, it can have the same line in the table.
    #[test]
    fn a_mount_point_whose_folder_was_moved_may_be_another()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let d = mounts.root.join("d");
        std::fs::create_dir(mounts.root.join("beside"))?;
        mounts.are(&[(30, "/d", &d)])?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new("d"))?;
        feed.watch(Path::new("beside"))?;
        std::fs::rename(&d, mounts.temp.0.join("away"))?;
        std::fs::create_dir(&d)?;
        assert_eq!(feed.next_events(&mut &[][..], &|_| false)?, []);
        let events = mounts.events(&mut feed, &mut reader, "beside")?;
        assert_eq!(events, [unsure("d")]);
        Ok(())
    }

    /// The watch ends with the file, and the table has the same line for the next one.
    #[test]
    fn a_mounted_file_that_was_replaced_is_watched_anew() -> Result<(), Box<dyn std::error::Error>>
    {
        let mounts = Mounts::new()?;
        let (file, other) = (mounts.root.join("f"), mounts.temp.0.join("other"));
        std::fs::write(&file, "")?;
        mounts.are(&[(30, "/f", &file)])?;
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        std::fs::remove_file(&file)?;
        std::fs::write(&file, "")?;
        std::fs::hard_link(&file, &other)?;
        assert!(is_followed(
            &mounts,
            &mut feed,
            &mut reader,
            &other,
            "f",
            ""
        )?);
        Ok(())
    }

    /// Whoever hears that it is a file now has the folder forgotten that was there.
    #[test]
    fn a_folder_that_became_a_mounted_file_leaves_that_its_watch()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let (d, other) = (mounts.root.join("d"), mounts.temp.0.join("other"));
        let (mut feed, mut reader, _) = mounts.open_silent()?;
        feed.watch(Path::new(""))?;
        feed.watch(Path::new("d"))?;
        std::fs::remove_dir(&d)?;
        std::fs::write(&d, "")?;
        std::fs::hard_link(&d, &other)?;
        mounts.are(&[(30, "/f", &d)])?;
        assert_eq!(feed.next_events(&mut &[][..], &|_| false)?, [unsure("d")]);
        feed.forget(Path::new("d"))?;
        assert!(is_followed(
            &mounts,
            &mut feed,
            &mut reader,
            &other,
            "d",
            ""
        )?);
        Ok(())
    }

    /// Its parent has another folder under that name, and reports nothing of this one (X142).
    #[test]
    fn a_touched_mount_point_says_so_itself() -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let d = mounts.root.join("d");
        let touched = Event::Name("d".into(), Change::Touched);
        for is_mounted in [false, true] {
            let table: &[Mount] = &[(30, "/", &d)];
            mounts.are(if is_mounted { table } else { &[] })?;
            let (mut feed, mut reader, _) = mounts.open_silent()?;
            feed.watch(Path::new("d"))?;
            touch(&d)?;
            let events = mounts.events(&mut feed, &mut reader, "d")?;
            assert_eq!(events.contains(&touched), is_mounted, "{events:?}");
        }
        Ok(())
    }

    /// Then nobody knows what is mounted, which is not the same as no change.
    #[test]
    fn a_table_that_cannot_be_read_or_waited_for_is_an_error()
    -> Result<(), Box<dyn std::error::Error>> {
        let mounts = Mounts::new()?;
        let (mut feed, _reader, _) = mounts.open_silent()?;
        for table in [
            "",
            "21 1 8:1 / / rw shared:1 - ext4 /dev/a rw", // Cut short.
            "21 1 8:1 /\n",
            "21 1 8:1 / /a\\04 rw - ext4 /dev/a rw\n",
        ] {
            mounts.table_is(table.as_bytes())?;
            assert!(
                feed.next_events(&mut &[][..], &|_| false).is_err(),
                "{table:?}"
            );
        }
        mounts.are(&[])?;
        assert_eq!(feed.next_events(&mut &[][..], &|_| false)?, []);

        // A stream whose other end is closed. There is an event too, or a wait could be for ever.
        let (wakes, other) = std::os::unix::net::UnixStream::pair()?;
        drop(other);
        let (mut feed, mut reader, _) = mounts.open(wakes)?;
        feed.watch(Path::new(""))?;
        std::fs::write(mounts.root.join("new"), "")?;
        assert!(reader.next().is_err());
        Ok(())
    }

    /// The one other thing that is ready "with priority" is a stream with a byte out of its
    /// order. It stays so until that is read, as if the table changed all the time.
    #[test]
    fn a_table_that_always_changes_is_read_once_at_a_time_and_holds_nothing_up()
    -> Result<(), Box<dyn std::error::Error>> {
        use rustix::event::{PollFd, PollFlags, poll};
        let mounts = Mounts::new()?;
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let sender = std::net::TcpStream::connect(listener.local_addr()?)?;
        let (wakes, _) = listener.accept()?;
        rustix::net::send(&sender, b"!", rustix::net::SendFlags::OOB)?;
        poll(&mut [PollFd::new(&wakes, PollFlags::PRI)], None)?;

        let (mut feed, mut reader, _) = mounts.open(wakes)?;
        feed.watch(Path::new(""))?;
        std::fs::write(mounts.root.join("a"), "")?;
        assert_eq!(reader.next()?, [0; 0], "it says that the table has changed");
        // It was not read since, so that is not said again, and what waits is passed on.
        assert!(!reader.next()?.is_empty());
        // What changes from the moment on at which the reading begins is said again, also if
        // the reading fails.
        for table in [&b"cut short"[..], b"21 1 8:1 / / rw - ext4 /dev/a rw\n"] {
            mounts.table_is(table)?;
            let read = feed.next_events(&mut &[][..], &|_| false);
            assert_eq!(read.is_ok(), table.ends_with(b"\n"));
            // If it were not said, this would come and not a wait without end.
            std::fs::write(mounts.root.join("b"), "")?;
            assert_eq!(reader.next()?, [0; 0]);
        }
        Ok(())
    }

    /// C13 of phase three: batches wait in a queue without a bound.
    #[test]
    fn a_batch_takes_no_more_room_than_its_bytes() -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new()?;
        let (mut feed, mut reader, _) = Feed::open(&temp.0)?;
        feed.watch(Path::new(""))?;
        std::fs::write(temp.0.join("new"), "")?;
        let batch = reader.next()?;
        assert!(batch.len() < 1000, "{}", batch.len());
        assert_eq!(batch.capacity(), batch.len());
        Ok(())
    }

    /// When the event is applied, the path leads to another folder.
    #[test]
    fn a_folder_replaced_before_its_event_is_another() -> Result<(), Box<dyn std::error::Error>> {
        let temp = Temp::new()?;
        let events = events_of(&temp, |root| {
            touch(&root.join("d"))?;
            std::fs::rename(root.join("d"), root.join("e"))?;
            std::fs::create_dir(root.join("d"))
        })?;
        let first = events.first();
        assert_eq!(first, Some(&Event::Name("d".into(), Change::Unsure)));
        Ok(())
    }

    /// A real session, recorded by `cargo xtask churn --record`; its `manifest.txt`
    /// says how. The parser must take it apart without a remainder and find the
    /// marker's events last.
    #[test]
    fn a_recorded_session_is_read_to_its_last_byte() -> Result<(), Box<dyn std::error::Error>> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/linux");
        let feed = folder.join("feed.bin");
        let bytes = std::fs::read(&feed)?;
        let manifest = std::fs::read_to_string(folder.join("manifest.txt"))?;
        let hash = std::process::Command::new("sha256sum")
            .arg(&feed)
            .output()?;
        let hash = String::from_utf8(hash.stdout)?;
        let hash = hash.split(' ').next().ok_or("no hash")?;
        assert_eq!(hash.len(), 64);
        assert!(manifest.contains(hash), "feed.bin is not the recorded one");

        let mut batch = bytes.as_slice();
        let mut records = Vec::new();
        while !batch.is_empty() {
            records.push(Record::take(&mut batch)?);
        }
        assert!(records.len() > 200);
        let of = |flag| records.iter().filter(|r| r.mask.contains(flag)).count();
        assert_eq!(of(ReadFlags::QUEUE_OVERFLOW), 0);
        for flag in [
            ReadFlags::CREATE,
            ReadFlags::DELETE,
            ReadFlags::MOVED_FROM,
            ReadFlags::MOVED_TO,
            ReadFlags::MODIFY,
            ReadFlags::CLOSE_WRITE,
            ReadFlags::IGNORED,
        ] {
            assert!(of(flag) > 0, "{flag:?}");
        }
        let last: Vec<_> = records.iter().rev().take(2).collect();
        assert_eq!(last[1].mask, ReadFlags::CREATE);
        assert_eq!(last[0].mask, ReadFlags::CLOSE_WRITE);
        assert!(last.iter().all(|r| r.name == ".kojast-sync-1"));
        Ok(())
    }
}
