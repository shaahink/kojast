//! Fact tests: what the Linux change feed really does, asserted on the real system
//! through `rustix` alone. No Kojast code runs here. Code that relies on one of these
//! behaviours names the test in a comment. Run as an ordinary user.
#![cfg(target_os = "linux")]

use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use rustix::fs::inotify::{self, CreateFlags, ReadFlags, Reader, WatchFlags};
use rustix::io::Errno;

type TestResult = Result<(), Box<dyn Error>>;

const ALL: WatchFlags = WatchFlags::CREATE
    .union(WatchFlags::DELETE)
    .union(WatchFlags::MOVE)
    .union(WatchFlags::ATTRIB)
    .union(WatchFlags::MODIFY)
    .union(WatchFlags::CLOSE_WRITE)
    .union(WatchFlags::MOVE_SELF)
    .union(WatchFlags::DELETE_SELF)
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
        inotify::add_watch(&self.fd, path, ALL)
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

#[test]
fn a_deleted_folder_loses_its_watch() -> TestResult {
    let probe = Probe::new()?;
    let wd = probe.watch(&probe.folder("d")?)?;
    fs::remove_dir(probe.at("d"))?;
    let removed = inotify::remove_watch(&probe.fd, wd);
    assert_eq!(removed, Err(Errno::INVAL));
    let seen = probe.short()?;
    assert_eq!(seen.last(), Some(&row(wd, ReadFlags::IGNORED, "")));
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
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o000))?;
    let watched = probe.watch(&folder);
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700))?;
    assert_eq!(watched, Err(Errno::ACCESS), "run this as an ordinary user");
    Ok(())
}

/// F2 and F3, the Linux halves. The size and time are read when the event arrives.
#[test]
fn every_kind_of_edit_is_reported_under_the_name_used() -> TestResult {
    let probe = Probe::new()?;
    let wd = probe.watch(&probe.root)?;
    File::create(probe.at("a"))?.write_all(b"12345")?;
    fs::hard_link(probe.at("a"), probe.at("b"))?;
    probe.read()?;

    let mut file = OpenOptions::new().append(true).open(probe.at("b"))?;
    file.write_all(b"678")?;
    drop(file);
    let expected = [
        row(wd, ReadFlags::MODIFY, "b"),
        row(wd, ReadFlags::CLOSE_WRITE, "b"),
    ];
    assert_eq!(probe.short()?, expected);
    assert_eq!(fs::symlink_metadata(probe.at("b"))?.len(), 8);

    // Without writing: the modified time alone is a MODIFY, together with the access
    // time it is an ATTRIB, and a new size is reported while the file stays open.
    let file = File::open(probe.at("b"))?;
    let time = std::time::UNIX_EPOCH;
    file.set_modified(time)?;
    assert_eq!(probe.short()?, [row(wd, ReadFlags::MODIFY, "b")]);
    file.set_times(fs::FileTimes::new().set_modified(time).set_accessed(time))?;
    assert_eq!(probe.short()?, [row(wd, ReadFlags::ATTRIB, "b")]);
    let file = OpenOptions::new().write(true).open(probe.at("b"))?;
    file.set_len(2)?;
    assert_eq!(probe.short()?, [row(wd, ReadFlags::MODIFY, "b")]);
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
