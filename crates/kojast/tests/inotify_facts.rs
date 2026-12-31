//! Fact tests: what the Linux change feed really does, asserted on the real system
//! through `rustix` alone. No Kojast code runs here. Code that relies on one of these
//! behaviours names the test in a comment. Run as an ordinary user.
#![cfg(target_os = "linux")]

mod denied;

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use denied::Denied;
use rustix::fs::inotify::{self, CreateFlags, ReadFlags, Reader, WatchFlags};
use rustix::fs::{Mode, OFlags};
use rustix::io::Errno;

type TestResult = Result<(), Box<dyn Error>>;

/// How long to wait for something the system is expected to say at once.
const LIMIT: Duration = Duration::from_secs(20);

/// The same as `MASK` in `feed/linux.rs`: with others, other events come.
const MASK: WatchFlags = WatchFlags::CREATE
    .union(WatchFlags::DELETE)
    .union(WatchFlags::MOVED_FROM)
    .union(WatchFlags::MOVED_TO)
    .union(WatchFlags::ATTRIB)
    .union(WatchFlags::MODIFY)
    .union(WatchFlags::CLOSE_WRITE)
    .union(WatchFlags::MOVE_SELF)
    .union(WatchFlags::ONLYDIR)
    .union(WatchFlags::DONT_FOLLOW);

struct Seen {
    wd: i32,
    mask: ReadFlags,
    cookie: u32,
    name: OsString,
}

struct Probe {
    root: PathBuf,
    fd: OwnedFd,
}

impl Probe {
    fn new() -> Result<Self, Box<dyn Error>> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("kojast-facts-{}-{n}", std::process::id()));
        fs::create_dir(&root)?;
        let fd = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC)?;
        Ok(Probe { root, fd })
    }

    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    fn folder(&self, path: &str) -> std::io::Result<PathBuf> {
        fs::create_dir(self.at(path)).map(|()| self.at(path))
    }

    fn watch(&self, path: &Path) -> Result<i32, Errno> {
        inotify::add_watch(&self.fd, path, MASK)
    }

    /// Everything the feed holds now.
    fn read(&self) -> Result<Vec<Seen>, Errno> {
        let mut buffer = [MaybeUninit::uninit(); 65536];
        let mut reader = Reader::new(&self.fd, &mut buffer);
        let mut all = Vec::new();
        loop {
            match reader.next() {
                Ok(event) => all.push(Seen {
                    wd: event.wd(),
                    mask: event.events(),
                    cookie: event.cookie(),
                    name: event
                        .file_name()
                        .map(|name| OsString::from_vec(name.to_bytes().to_vec()))
                        .unwrap_or_default(),
                }),
                Err(Errno::AGAIN) => return Ok(all),
                Err(e) => return Err(e),
            }
        }
    }

    /// The same, as (watch, mask, name).
    fn short(&self) -> Result<Vec<(i32, ReadFlags, String)>, Errno> {
        let seen = self.read()?.into_iter();
        Ok(seen
            .map(|e| (e.wd, e.mask, e.name.to_string_lossy().into_owned()))
            .collect())
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.root) {
            eprintln!("could not remove {:?}: {e}", self.root);
        }
    }
}

fn row(wd: i32, mask: ReadFlags, name: &str) -> (i32, ReadFlags, String) {
    (wd, mask, name.to_string())
}

/// F1 of `docs/matches.md`: the marker comes after every earlier change.
#[test]
fn events_arrive_in_order_across_folders() -> TestResult {
    let probe = Probe::new()?;
    let mut watches = Vec::new();
    for n in 0..20 {
        watches.push(probe.watch(&probe.folder(&format!("d{n}"))?)?);
    }
    let mut made = Vec::new();
    for n in 0..2000 {
        let (from, to) = (n % 20, (n * 7 + 3) % 20);
        let (a, b) = (format!("d{from}/{n}"), format!("d{to}/{n}-moved"));
        fs::create_dir(probe.at(&a))?;
        fs::rename(probe.at(&a), probe.at(&b))?;
        fs::remove_dir(probe.at(&b))?;
        let dir = ReadFlags::ISDIR;
        made.push(row(watches[from], ReadFlags::CREATE | dir, &n.to_string()));
        made.push(row(
            watches[from],
            ReadFlags::MOVED_FROM | dir,
            &n.to_string(),
        ));
        made.push(row(
            watches[to],
            ReadFlags::MOVED_TO | dir,
            &format!("{n}-moved"),
        ));
        made.push(row(
            watches[to],
            ReadFlags::DELETE | dir,
            &format!("{n}-moved"),
        ));
    }
    assert!(probe.short()? == made, "not in the order of the changes");
    Ok(())
}

/// Not relied on: Kojast treats the two halves as two events.
#[test]
fn a_rename_is_a_pair_with_one_cookie() -> TestResult {
    let probe = Probe::new()?;
    let a = probe.watch(&probe.folder("a")?)?;
    let b = probe.watch(&probe.folder("b")?)?;
    File::create(probe.at("a/x"))?;
    probe.read()?;
    fs::rename(probe.at("a/x"), probe.at("b/y"))?;
    let seen = probe.read()?;
    assert_eq!(seen.len(), 2);
    assert_eq!((seen[0].wd, seen[0].mask), (a, ReadFlags::MOVED_FROM));
    assert_eq!((seen[1].wd, seen[1].mask), (b, ReadFlags::MOVED_TO));
    assert!(seen[0].cookie != 0 && seen[0].cookie == seen[1].cookie);
    Ok(())
}

#[test]
fn a_rename_onto_a_file_reports_no_delete() -> TestResult {
    let probe = Probe::new()?;
    let wd = probe.watch(&probe.root)?;
    File::create(probe.at("a"))?;
    File::create(probe.at("b"))?;
    probe.read()?;
    fs::rename(probe.at("a"), probe.at("b"))?;
    let expected = [
        row(wd, ReadFlags::MOVED_FROM, "a"),
        row(wd, ReadFlags::MOVED_TO, "b"),
    ];
    assert_eq!(probe.short()?, expected);
    Ok(())
}

/// F5, the Linux half.
#[test]
fn an_overflow_is_one_event_after_the_last_one_kept_and_the_feed_recovers() -> TestResult {
    let probe = Probe::new()?;
    let wd = probe.watch(&probe.root)?;
    let limit = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events")?;
    let limit: usize = limit.trim().parse()?;
    for n in 0..limit + 100 {
        fs::create_dir(probe.at(&n.to_string()))?;
    }
    let seen = probe.short()?;
    assert_eq!(seen.len(), limit + 1);
    let last = seen.last().cloned();
    assert_eq!(last, Some(row(-1, ReadFlags::QUEUE_OVERFLOW, "")));
    let created = ReadFlags::CREATE | ReadFlags::ISDIR;
    let kept = (0..limit).map(|n| row(wd, created, &n.to_string()));
    assert!(
        seen[..limit].iter().cloned().eq(kept),
        "a gap before the overflow"
    );

    fs::create_dir(probe.at("marker"))?;
    assert_eq!(probe.short()?, [row(wd, created, "marker")]);
    Ok(())
}

#[test]
fn a_watch_covers_one_folder_and_not_what_is_below_it() -> TestResult {
    let probe = Probe::new()?;
    let wd = probe.watch(&probe.root)?;
    probe.folder("d")?;
    File::create(probe.at("d/x"))?;
    let created = ReadFlags::CREATE | ReadFlags::ISDIR;
    assert_eq!(probe.short()?, [row(wd, created, "d")]);
    Ok(())
}

/// Why one watch number can stand for several paths in `feed/linux.rs`.
#[test]
fn a_watch_follows_its_folder_and_a_second_watch_has_the_same_number() -> TestResult {
    let probe = Probe::new()?;
    let wd = probe.watch(&probe.folder("d")?)?;
    fs::rename(probe.at("d"), probe.at("e"))?;
    assert_eq!(probe.watch(&probe.at("e"))?, wd);
    probe.read()?;
    probe.folder("e/x")?;
    let created = ReadFlags::CREATE | ReadFlags::ISDIR;
    assert_eq!(probe.short()?, [row(wd, created, "x")]);
    Ok(())
}

#[test]
fn a_second_watch_of_a_folder_keeps_the_events_that_wait() -> TestResult {
    let probe = Probe::new()?;
    let wd = probe.watch(&probe.root)?;
    probe.folder("before")?;
    assert_eq!(probe.watch(&probe.root)?, wd);
    probe.folder("after")?;
    let created = ReadFlags::CREATE | ReadFlags::ISDIR;
    let expected = [row(wd, created, "before"), row(wd, created, "after")];
    assert_eq!(probe.short()?, expected);
    Ok(())
}

#[test]
fn a_removed_watch_says_so_last_and_its_number_is_not_used_again() -> TestResult {
    let probe = Probe::new()?;
    let old = probe.watch(&probe.folder("d")?)?;
    probe.folder("d/x")?;
    inotify::remove_watch(&probe.fd, old)?;
    probe.folder("d/unseen")?;
    let new = probe.watch(&probe.at("d"))?;
    assert!(new > old);
    let expected = [
        row(old, ReadFlags::CREATE | ReadFlags::ISDIR, "x"),
        row(old, ReadFlags::IGNORED, ""),
    ];
    assert_eq!(probe.short()?, expected);
    Ok(())
}

/// Its own watch says only that it ended; that the folder was deleted, its parent says.
#[test]
fn a_deleted_folder_loses_its_watch() -> TestResult {
    let probe = Probe::new()?;
    let parent = probe.watch(&probe.root)?;
    let own = probe.watch(&probe.folder("d")?)?;
    probe.read()?;
    fs::remove_dir(probe.at("d"))?;
    let removed = inotify::remove_watch(&probe.fd, own);
    assert_eq!(removed, Err(Errno::INVAL));
    let mut seen = probe.short()?;
    seen.sort_by_key(|(wd, ..)| *wd);
    let deleted = ReadFlags::DELETE | ReadFlags::ISDIR;
    let expected = [row(parent, deleted, "d"), row(own, ReadFlags::IGNORED, "")];
    assert_eq!(seen, expected);
    Ok(())
}

/// How Kojast learns that the root itself is no longer where it was.
#[test]
fn a_moved_folder_says_so_itself() -> TestResult {
    let probe = Probe::new()?;
    let wd = probe.watch(&probe.folder("d")?)?;
    fs::rename(probe.at("d"), probe.at("e"))?;
    let seen = probe.short()?;
    assert!(matches!(&seen[..], [(w, mask, name)]
        if *w == wd && mask.contains(ReadFlags::MOVE_SELF) && name.is_empty()));
    Ok(())
}

/// So a root has to be asked for: a watch on it is not enough to know that its path
/// leads somewhere else now.
#[test]
fn a_folder_whose_parent_was_moved_says_nothing() -> TestResult {
    let probe = Probe::new()?;
    probe.folder("above")?;
    let wd = probe.watch(&probe.folder("above/d")?)?;
    fs::rename(probe.at("above"), probe.at("moved"))?;
    assert_eq!(probe.short()?, []);
    // The watch is still that of the same folder.
    probe.folder("moved/d/x")?;
    let created = ReadFlags::CREATE | ReadFlags::ISDIR;
    assert_eq!(probe.short()?, [row(wd, created, "x")]);
    Ok(())
}

/// So "not found" below a root that is held says nothing about what is above it.
#[test]
fn a_folder_that_is_held_is_read_and_watched_wherever_it_is() -> TestResult {
    let probe = Probe::new()?;
    probe.folder("above")?;
    let folder = probe.folder("above/d")?;
    probe.folder("above/d/sub")?;
    fs::write(folder.join("f"), "x")?;
    let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let held = rustix::fs::open(&folder, flags, Mode::empty())?;
    let way = PathBuf::from(format!("/proc/self/fd/{}", held.as_raw_fd()));
    let own = probe.watch(&way.join(""))?;
    let look = || -> TestResult {
        assert_eq!(fs::read_dir(way.join(""))?.count(), 2);
        assert_eq!(fs::symlink_metadata(way.join("f"))?.len(), 1);
        assert!(!fs::exists(way.join("none"))?);
        // The same numbers as before, so these are the same folders.
        assert_eq!(probe.watch(&way.join(""))?, own);
        Ok(())
    };
    look()?;
    let sub = probe.watch(&way.join("sub"))?;
    fs::rename(probe.at("above"), probe.at("moved"))?;
    look()?;
    assert_eq!(probe.watch(&way.join("sub"))?, sub);
    let denied = Denied::listing(probe.at("moved"))?;
    look()?;
    drop(denied);
    Ok(())
}

#[test]
fn a_change_of_access_is_reported_by_the_parent_and_by_the_folder() -> TestResult {
    let probe = Probe::new()?;
    let parent = probe.watch(&probe.root)?;
    let folder = probe.folder("d")?;
    let own = probe.watch(&folder)?;
    probe.read()?;
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500))?;
    let changed = ReadFlags::ATTRIB | ReadFlags::ISDIR;
    let mut seen = probe.short()?;
    seen.sort_by_key(|(wd, ..)| *wd);
    assert_eq!(seen, [row(parent, changed, "d"), row(own, changed, "")]);
    Ok(())
}

#[test]
fn a_folder_that_cannot_be_read_or_is_a_link_cannot_be_watched() -> TestResult {
    let probe = Probe::new()?;
    let folder = probe.folder("d")?;
    symlink(&folder, probe.at("link"))?;
    assert_eq!(probe.watch(&probe.at("link")), Err(Errno::NOTDIR));
    assert_eq!(probe.watch(&probe.at("gone")), Err(Errno::NOENT));
    let _denied = Denied::listing(&folder)?;
    assert_eq!(probe.watch(&folder), Err(Errno::ACCESS));
    Ok(())
}

/// What inotify(7) says of `/proc`, `/sys` and network file systems, shown on the one that every
/// Linux has: it reports what a program does to a file by its name, and not what comes about in
/// another way.
#[test]
fn a_program_that_starts_brings_no_event_about_its_folder_in_proc() -> TestResult {
    let probe = Probe::new()?;
    probe.watch(Path::new("/proc"))?;
    let mut child = std::process::Command::new("sleep").arg("60").spawn()?;
    let folder = Path::new("/proc").join(child.id().to_string());
    let (is_there, seen) = (folder.is_dir(), probe.short());
    child.kill()?;
    child.wait()?;
    assert!(is_there, "{folder:?}");
    assert_eq!(seen?, []);
    assert!(!folder.exists());
    assert_eq!(probe.short()?, [], "when it has ended");
    Ok(())
}

/// inotify(7) says that this one cannot be watched either. It can.
#[test]
fn a_new_terminal_is_reported_in_dev_pts() -> TestResult {
    let probe = Probe::new()?;
    let watch = probe.watch(Path::new("/dev/pts"))?;
    let _terminal = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/ptmx")?;
    let seen = probe.short()?;
    let is_new =
        |(wd, mask, _): &(i32, ReadFlags, String)| *wd == watch && mask.contains(ReadFlags::CREATE);
    assert!(seen.iter().any(is_new), "{seen:?}");
    Ok(())
}

/// The numbers are those of statfs(2). All that lies on one file system has the same.
#[test]
fn a_folder_says_on_what_kind_of_file_system_it_lies() -> TestResult {
    let kind = |path: &Path| rustix::fs::statfs(path).map(|about| about.f_type);
    assert_eq!(kind(Path::new("/proc"))?, 0x9FA0);
    assert_eq!(kind(Path::new("/proc/self"))?, 0x9FA0);
    assert_eq!(kind(Path::new("/sys"))?, 0x6265_6572);
    let probe = Probe::new()?;
    let folder = probe.folder("d")?;
    assert_eq!(kind(&folder)?, kind(&probe.root)?);
    assert!(![0x9FA0, 0x6265_6572].contains(&kind(&folder)?));
    Ok(())
}

/// F2 and F3 of `docs/matches.md`, the Linux halves. The size and time are read when
/// the event arrives, also for a file that was open meanwhile.
#[test]
fn every_kind_of_edit_is_reported_under_the_name_used() -> TestResult {
    let probe = Probe::new()?;
    let wd = probe.watch(&probe.root)?;
    File::create(probe.at("a"))?.write_all(b"12345")?;
    fs::hard_link(probe.at("a"), probe.at("b"))?;
    probe.read()?;

    let mut file = OpenOptions::new().append(true).open(probe.at("b"))?;
    file.write_all(b"678")?;
    assert_eq!(probe.short()?, [row(wd, ReadFlags::MODIFY, "b")]);
    let look = || fs::symlink_metadata(probe.at("b")).and_then(|m| Ok((m.len(), m.modified()?)));
    let open = look()?;
    drop(file);
    assert_eq!(probe.short()?, [row(wd, ReadFlags::CLOSE_WRITE, "b")]);
    assert_eq!((open.0, look()?), (8, open));

    // Without writing: the modified time alone is a MODIFY, together with the access
    // time it is an ATTRIB, and a new size is reported while the file stays open.
    let file = File::open(probe.at("b"))?;
    let time = std::time::UNIX_EPOCH;
    file.set_modified(time)?;
    assert_eq!(probe.short()?, [row(wd, ReadFlags::MODIFY, "b")]);
    assert_eq!(look()?, (8, time));
    file.set_times(fs::FileTimes::new().set_modified(time).set_accessed(time))?;
    assert_eq!(probe.short()?, [row(wd, ReadFlags::ATTRIB, "b")]);
    let file = OpenOptions::new().write(true).open(probe.at("b"))?;
    file.set_len(2)?;
    assert_eq!(probe.short()?, [row(wd, ReadFlags::MODIFY, "b")]);
    assert_eq!(look()?.0, 2);
    drop(file);
    Ok(())
}

/// The layout our own parser in `feed/linux.rs` expects: 16 bytes, the fourth number
/// being the length of the name with its padding, and a read never splits an event.
#[test]
fn a_read_gives_whole_events_or_none() -> TestResult {
    let probe = Probe::new()?;
    probe.watch(&probe.root)?;
    probe.folder("one")?;
    probe.folder("two")?;
    assert_eq!(rustix::io::read(&probe.fd, &mut [0; 31]), Err(Errno::INVAL));
    for name in ["one", "two"] {
        let mut buffer = [0; 63];
        assert_eq!(rustix::io::read(&probe.fd, &mut buffer)?, 32);
        assert_eq!(buffer[12..16], 16_u32.to_ne_bytes());
        assert_eq!(&buffer[16..19], name.as_bytes());
        assert_eq!(buffer[19..32], [0; 13]);
    }
    Ok(())
}

/// An event is left out only if the last one in the queue is the same and nobody has
/// read it, so whoever reads it later looks at the disk after both changes.
#[test]
fn equal_events_in_a_row_are_joined_until_they_are_read() -> TestResult {
    let probe = Probe::new()?;
    let wd = probe.watch(&probe.root)?;
    let mut file = File::create(probe.at("a"))?;
    probe.read()?;
    let modified = [row(wd, ReadFlags::MODIFY, "a")];
    for _ in 0..3 {
        file.write_all(b"x")?;
        file.write_all(b"x")?;
        assert_eq!(probe.short()?, modified);
    }
    Ok(())
}

/// Any program can write to it at any moment, so there can be more than was made here.
#[test]
fn each_write_to_a_device_is_reported_to_a_watch_of_it() -> TestResult {
    let probe = Probe::new()?;
    let null = Path::new("/dev/null");
    let wd = inotify::add_watch(&probe.fd, null, MASK.difference(WatchFlags::ONLYDIR))?;
    let mut device = OpenOptions::new().write(true).open(null)?;
    for _ in 0..3 {
        device.write_all(b"x")?;
        assert!(probe.short()?.contains(&row(wd, ReadFlags::MODIFY, "")));
    }
    Ok(())
}

/// What F1 needs, with eight threads that change the same folders at once: the changes
/// of each are in their order, none is missing, and all come before a later marker.
#[test]
fn changes_by_several_threads_at_once_come_in_order_before_a_later_one() -> TestResult {
    let probe = Probe::new()?;
    let root = probe.watch(&probe.root)?;
    let mut watches = Vec::new();
    for t in 0..8 {
        watches.push(probe.watch(&probe.folder(&t.to_string())?)?);
    }
    probe.read()?;
    let change = |t: usize| -> std::io::Result<()> {
        for n in 0..200 {
            let [from, to] = [t, (t + 1) % 8].map(|d| probe.at(&format!("{d}/{t}-{n}")));
            fs::create_dir(&from)?;
            fs::rename(&from, &to)?;
            fs::remove_dir(&to)?;
        }
        Ok(())
    };
    thread::scope(|scope| {
        let threads: Vec<_> = (0..8).map(|t| scope.spawn(move || change(t))).collect();
        threads
            .into_iter()
            .try_for_each(|t| t.join().map_err(|_| std::io::Error::other("it panicked"))?)
    })?;
    probe.folder("marker")?;
    let mut seen = probe.short()?;
    let dir = ReadFlags::ISDIR;
    assert_eq!(
        seen.pop(),
        Some(row(root, ReadFlags::CREATE | dir, "marker"))
    );
    for t in 0..8 {
        let of_this = |(_, _, name): &&(_, _, String)| name.starts_with(&format!("{t}-"));
        let (from, to) = (watches[t], watches[(t + 1) % 8]);
        let expected = (0..200).flat_map(|n| {
            let name = format!("{t}-{n}");
            [
                row(from, ReadFlags::CREATE | dir, &name),
                row(from, ReadFlags::MOVED_FROM | dir, &name),
                row(to, ReadFlags::MOVED_TO | dir, &name),
                row(to, ReadFlags::DELETE | dir, &name),
            ]
        });
        assert!(seen.iter().filter(of_this).cloned().eq(expected), "{t}");
    }
    assert_eq!(seen.len(), 8 * 200 * 4);
    Ok(())
}

/// Whoever looks at a name as soon as its event is there sees what the event is about,
/// and not what was there before.
#[test]
fn what_an_event_says_is_already_so_on_the_disk() -> TestResult {
    let probe = Probe::new()?;
    probe.watch(&probe.root)?;
    let (a, b) = (probe.at("a"), probe.at("b"));
    let make = || File::create_new(&a).map(drop);
    let rename = || fs::rename(&a, &b);
    let delete = || fs::remove_file(&b);
    type Step<'a> = (
        &'a (dyn Fn() -> std::io::Result<()> + Sync),
        ReadFlags,
        [bool; 2],
    );
    let steps: [Step; 3] = [
        (&make, ReadFlags::CREATE, [true, false]),
        (&rename, ReadFlags::MOVED_TO, [false, true]),
        (&delete, ReadFlags::DELETE, [false, false]),
    ];
    for _ in 0..300 {
        for (change, expected, on_disk) in &steps {
            let found = thread::scope(|scope| -> Result<_, Box<dyn Error>> {
                let changing = scope.spawn(change);
                let start = Instant::now();
                while !probe.read()?.iter().any(|e| e.mask.contains(*expected)) {
                    if start.elapsed() > LIMIT {
                        return Err(format!("no {expected:?}").into());
                    }
                    thread::yield_now();
                }
                let found = [fs::exists(&a)?, fs::exists(&b)?];
                changing.join().map_err(|_| "it panicked")??;
                Ok(found)
            })?;
            assert_eq!(found, *on_disk, "{expected:?}");
        }
        probe.read()?;
    }
    Ok(())
}

/// Or an indexer that looks at whatever is reported would never come to rest.
#[test]
fn looking_at_files_and_folders_is_not_reported() -> TestResult {
    let probe = Probe::new()?;
    probe.watch(&probe.root)?;
    probe.watch(&probe.folder("d")?)?;
    fs::write(probe.at("d/f"), "x")?;
    probe.read()?;
    assert_eq!(fs::read_dir(&probe.root)?.count(), 1);
    assert_eq!(fs::read_dir(probe.at("d"))?.count(), 1);
    fs::symlink_metadata(probe.at("d/f"))?;
    fs::read(probe.at("d/f"))?;
    probe.watch(&probe.at("d"))?;
    assert_eq!(probe.short()?, []);
    Ok(())
}

#[test]
fn odd_names_are_reported_unchanged() -> TestResult {
    let probe = Probe::new()?;
    probe.watch(&probe.root)?;
    // The last two are the longest name there can be, and one that fills its record.
    let (longest, full) = ([b'n'; 255], [b'n'; 15]);
    let names: [&[u8]; 6] = [
        b"odd\xff",
        b"two\nlines",
        b"back\\slash",
        b" ",
        &longest,
        &full,
    ];
    for name in names {
        fs::create_dir(probe.root.join(OsStr::from_bytes(name)))?;
    }
    let seen: Vec<OsString> = probe.read()?.into_iter().map(|e| e.name).collect();
    assert_eq!(seen, names.map(OsStr::from_bytes));
    Ok(())
}
