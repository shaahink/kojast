//! Fact tests: what the Windows change feed really does, asserted on the real system.
//! Of Kojast only the thin layer over the system calls runs here, because `unsafe` is
//! allowed in that one file. Code that relies on one of these behaviours names the
//! test in a comment. Run as an ordinary user, on NTFS. Every wait has an end.
#![cfg(windows)]

#[path = "../src/feed/windows_calls.rs"]
mod calls;
mod denied;

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use calls::{
    Changes, begin_to_strip, delete_by, heeds_case, id_of, no_case_if_unknown, open_to_ask,
    path_of, rename_by, strip_by, to_rename_by,
};
use denied::Denied;

type TestResult = Result<(), Box<dyn Error>>;

const ROOM: u32 = 64 * 1024;

/// How long to wait for something the system is expected to say at once.
const LIMIT: Duration = Duration::from_secs(20);

/// What happened, as the numbers in `FILE_ACTION_*` say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Did {
    Added,
    Removed,
    Modified,
    OldName,
    NewName,
}
use Did::*;

type Seen = (Did, OsString);

/// A read that was issued: what it gives, and the feed back.
type Pending = Receiver<(io::Result<Vec<u8>>, Changes)>;

/// A folder `root` in a new folder, and a feed of its changes.
struct Probe {
    folder: PathBuf,
    root: PathBuf,
    changes: Option<Changes>,
    room: u32,
}

impl Probe {
    /// `before` makes what is there before the first read.
    fn new(
        room: u32,
        before: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<Self, Box<dyn Error>> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("kojast-facts-{}-{n}", std::process::id()));
        fs::create_dir(&folder)?;
        let folder = fs::canonicalize(folder)?;
        let root = folder.join("root");
        fs::create_dir(&root)?;
        before(&root)?;
        let changes = Some(Changes::of(&root)?);
        Ok(Probe {
            folder,
            root,
            changes,
            room,
        })
    }

    /// The same, after a first read, which has seen the new folder `first`.
    fn started(
        room: u32,
        before: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut probe = Probe::new(room, before)?;
        let seen = probe.read_while(|root| fs::create_dir(root.join("first")))?;
        assert_eq!(seen, [(Added, "first".into())]);
        Ok(probe)
    }

    /// Issues one read, on a thread of its own so that waiting for it can have an end.
    fn begin(&mut self) -> Result<Pending, Box<dyn Error>> {
        let mut changes = self.changes.take().ok_or("no feed")?;
        let (issued, is_issued) = channel();
        let (send, pending) = channel();
        let room = self.room;
        thread::spawn(move || send.send((changes.read(room, Some(issued)), changes)));
        is_issued.recv_timeout(LIMIT)??;
        Ok(pending)
    }

    /// The bytes of a read that was begun.
    fn end(&mut self, pending: &Pending) -> Result<io::Result<Vec<u8>>, Box<dyn Error>> {
        let ended = pending.recv_timeout(LIMIT);
        let (bytes, changes) = ended.map_err(|e| format!("nothing was reported: {e}"))?;
        self.changes = Some(changes);
        Ok(bytes)
    }

    /// What one read gives that is waiting while `change` is made.
    fn read_while(
        &mut self,
        change: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<Vec<Seen>, Box<dyn Error>> {
        let pending = self.begin()?;
        change(&self.root)?;
        records(&self.end(&pending)??)
    }

    /// What one read gives now. An error if there is nothing for too long.
    fn read(&mut self) -> Result<Vec<Seen>, Box<dyn Error>> {
        self.read_while(|_| Ok(()))
    }

    /// Everything reported up to now: makes one more folder and reads until it comes.
    fn all(&mut self) -> Result<Vec<Seen>, Box<dyn Error>> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let last = format!("last{}", NEXT.fetch_add(1, Ordering::Relaxed));
        fs::create_dir(self.root.join(&last))?;
        let mut all = Vec::new();
        loop {
            let seen = self.read()?;
            assert!(!seen.is_empty(), "changes were lost");
            for (did, name) in seen {
                if name == last.as_str() {
                    return Ok(all);
                }
                all.push((did, name));
            }
        }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.folder) {
            eprintln!("could not remove {:?}: {e}", self.folder);
        }
    }
}

/// Takes a buffer apart. Every byte of it must belong to a record.
fn records(bytes: &[u8]) -> Result<Vec<Seen>, Box<dyn Error>> {
    let mut all = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let number =
            |at: usize| Ok::<_, Box<dyn Error>>(u32::from_ne_bytes(rest[at..at + 4].try_into()?));
        let (next, length) = (number(0)? as usize, number(8)? as usize);
        let did = match number(4)? {
            1 => Added,
            2 => Removed,
            3 => Modified,
            4 => OldName,
            5 => NewName,
            other => return Err(format!("action {other}").into()),
        };
        let units = rest[12..12 + length].chunks(2);
        let units: Vec<u16> = units.map(|u| u16::from_ne_bytes([u[0], u[1]])).collect();
        all.push((did, OsString::from_wide(&units)));
        if next == 0 {
            assert_eq!(rest.len(), 12 + length, "bytes after the last record");
            return Ok(all);
        }
        assert_eq!(next % 4, 0);
        rest = &rest[next..];
    }
    Ok(all)
}

fn has(seen: &[Seen], did: Did, name: impl AsRef<OsStr>) -> bool {
    seen.iter().any(|(d, n)| *d == did && n == name.as_ref())
}

/// `path` as `cmd` takes it.
fn plain(path: &Path) -> Result<&str, Box<dyn Error>> {
    let path = path.to_str().ok_or("an odd path")?;
    Ok(path.strip_prefix(r"\\?\").unwrap_or(path))
}

fn run(program: &str, args: &[&str]) -> TestResult {
    let output = Command::new(program).args(args).output()?;
    match output.status.success() {
        true => Ok(()),
        false => Err(format!("{program} {args:?}: {output:?}").into()),
    }
}

/// Opening the folder is not enough to start the feed.
#[test]
fn capture_begins_with_the_first_read_and_not_with_opening() -> TestResult {
    let mut probe = Probe::new(ROOM, |_| Ok(()))?;
    fs::create_dir(probe.at("after opening"))?;
    let mut seen = probe.read_while(|root| fs::create_dir(root.join("after issuing")))?;
    seen.extend(probe.all()?);
    assert_eq!(seen, [(Added, "after issuing".into())]);
    Ok(())
}

/// Also F1 of `docs/matches.md`, for one program making the changes.
#[test]
fn changes_between_two_reads_are_kept_in_order_across_folders() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| fs::create_dir_all(root.join("a/b")))?;
    let mut expected = Vec::new();
    for n in 0..200 {
        let name = format!("{}{n}", ["", r"a\", r"a\b\"][n % 3]);
        fs::create_dir(probe.at(&name))?;
        expected.push((Added, OsString::from(name)));
    }
    let mut seen = probe.all()?;
    seen.retain(|(did, _)| *did != Modified); // The parents.
    assert_eq!(seen, expected);
    Ok(())
}

/// Nothing says how many changes were lost. Those before the last read are complete;
/// all others up to the read that says so are gone, and the feed goes on after it.
#[test]
fn an_overflow_is_a_read_without_bytes_and_the_feed_recovers() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    let long = "n".repeat(200);
    for n in 0..300 {
        fs::create_dir(probe.at(&format!("{n}{long}")))?; // Over 400 bytes each.
    }
    assert_eq!(probe.read()?, []);
    // Between the read that says so and the next one nothing is lost.
    fs::create_dir(probe.at("after"))?;
    assert_eq!(probe.all()?, [(Added, "after".into())]);
    Ok(())
}

/// The first read decides how much is kept between reads; a later, larger one does not.
#[test]
fn what_is_kept_between_reads_has_the_size_of_the_first_read() -> TestResult {
    let mut probe = Probe::started(1024, |_| Ok(()))?;
    probe.room = ROOM;
    for n in 0..100 {
        fs::create_dir(probe.at(&format!("a folder with number {n}")))?;
    }
    assert_eq!(probe.read()?, []);
    Ok(())
}

/// A name that does not fit is lost like any other, whoever is waiting.
#[test]
fn a_change_that_does_not_fit_the_waiting_read_is_an_overflow() -> TestResult {
    let mut probe = Probe::started(64, |_| Ok(()))?;
    let long = "n".repeat(100);
    let seen = probe.read_while(|root| fs::create_dir(root.join(long)))?;
    assert_eq!(seen, []);
    Ok(())
}

/// Two systems differ after the rename of a folder. Windows 11, build 26300, reports the
/// pair and nothing else (190 of 190 runs); Windows Server 2025, build 26100, on GitHub's
/// runner, then also reports the new name as modified (3 of 3 runs). The product does not
/// depend on that record being absent: `Feed::next_events` in `feed/windows.rs` looks at
/// each record by itself.
#[test]
fn a_rename_in_a_folder_is_an_old_and_a_new_name() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| {
        fs::create_dir_all(root.join("d/e"))?;
        fs::write(root.join("d/e/below"), "x")?;
        fs::write(root.join("f"), "x")
    })?;
    fs::rename(probe.at("f"), probe.at("g"))?;
    // One pair for a folder, however much is below it.
    fs::rename(probe.at("d"), probe.at("moved"))?;
    let mut seen = probe.all()?;
    // One such record, and only as the very last: anything else is still a failure.
    if seen.len() == 5 && seen.last() == Some(&(Modified, "moved".into())) {
        seen.pop();
    }
    let expected = [
        (OldName, "f"),
        (NewName, "g"),
        (OldName, "d"),
        (NewName, "moved"),
    ];
    assert_eq!(seen, expected.map(|(did, name)| (did, name.into())));
    Ok(())
}

/// Not relied on: every name is looked at by itself.
#[test]
fn a_read_that_waits_for_a_rename_gets_both_names() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| fs::create_dir(root.join("a")))?;
    for _ in 0..50 {
        for (from, to) in [("a", "b"), ("b", "a")] {
            let rename = |root: &Path| fs::rename(root.join(from), root.join(to));
            let seen = probe.read_while(rename)?;
            assert_eq!(seen, [(OldName, from.into()), (NewName, to.into())]);
        }
    }
    Ok(())
}

#[test]
fn a_move_to_another_folder_is_removed_and_added() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| {
        fs::create_dir_all(root.join("d/below"))?;
        fs::create_dir(root.join("to"))?;
        fs::create_dir(root.with_file_name("outside"))
    })?;
    fs::rename(probe.at("d"), probe.at(r"to\d"))?;
    let mut seen = probe.all()?;
    seen.retain(|(did, _)| *did != Modified);
    assert_eq!(seen, [(Removed, "d".into()), (Added, r"to\d".into())]);
    // Out of the root and in again: nothing is said about what is below.
    let outside = probe.root.with_file_name("outside").join("d");
    fs::rename(probe.at(r"to\d"), &outside)?;
    fs::rename(&outside, probe.at("back"))?;
    let mut seen = probe.all()?;
    seen.retain(|(did, _)| *did != Modified);
    assert_eq!(seen, [(Removed, r"to\d".into()), (Added, "back".into())]);
    Ok(())
}

/// A name is reported as the program that made the change spelled it, if that was the
/// short one, and this holds for every folder on the way too. In capitals, whatever case the
/// program used.
#[test]
fn a_change_through_a_short_name_is_reported_under_the_short_name() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| {
        fs::create_dir(root.join("a long folder name"))?;
        fs::write(root.join(r"a long folder name\a long file name.text"), "x")
    })?;
    let folder = path_of(&open_to_ask(&probe.at("ALONGF~1"))?)?;
    assert_eq!(
        folder,
        probe.at("a long folder name"),
        "are short names switched off?"
    );
    fs::write(probe.at(r"ALONGF~1\new"), "x")?;
    fs::write(probe.at(r"ALONGF~1\ALONGF~1.TEX"), "xy")?;
    fs::write(probe.at(r"alongf~1\alongf~1.tex"), "xyz")?;
    fs::remove_file(probe.at(r"ALONGF~1\ALONGF~1.TEX"))?;
    let seen = probe.all()?;
    assert!(has(&seen, Added, r"ALONGF~1\new"));
    assert!(
        !seen
            .iter()
            .any(|(_, name)| name.to_string_lossy().contains("alongf"))
    );
    assert!(has(&seen, Modified, r"ALONGF~1\ALONGF~1.TEX"));
    assert!(has(&seen, Removed, r"ALONGF~1\ALONGF~1.TEX"));
    assert!(
        !seen
            .iter()
            .any(|(_, name)| name.to_string_lossy().contains("long f"))
    );
    Ok(())
}

/// Unlike a short name, another case is put right by the system. But both the old and
/// the new name find the file after its case was changed.
#[test]
fn names_have_the_case_that_is_on_the_disk() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| {
        fs::create_dir(root.join("Folder"))?;
        fs::write(root.join(r"Folder\File"), "x")
    })?;
    fs::write(probe.at(r"FOLDER\FILE"), "xy")?;
    fs::write(probe.at(r"FOLDER\New"), "")?;
    let seen = probe.all()?;
    assert!(has(&seen, Modified, r"Folder\File") && has(&seen, Added, r"Folder\New"));
    assert!(
        !seen
            .iter()
            .any(|(_, name)| name.to_string_lossy().contains('L'))
    );

    fs::rename(probe.at("Folder"), probe.at("folder"))?;
    let seen = probe.all()?;
    assert!(
        has(&seen, OldName, "Folder") && has(&seen, NewName, "folder"),
        "{seen:?}"
    );
    assert!(fs::exists(probe.at("Folder"))?);
    Ok(())
}

#[test]
fn odd_names_are_reported_unchanged() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    let names = [
        "trail.".into(),
        "space ".into(),
        "n".repeat(255).into(),
        OsString::from_wide(&[0xD800, 0x61]),
    ];
    for name in &names {
        fs::create_dir(probe.root.join(name))?;
        fs::create_dir(probe.root.join(name).join(name))?;
    }
    let mut seen = probe.all()?;
    seen.retain(|(did, _)| *did != Modified);
    let below = |name: &OsString| Path::new(name).join(name).into_os_string();
    let expected = names
        .iter()
        .flat_map(|n| [(Added, n.clone()), (Added, below(n))]);
    assert_eq!(seen, expected.collect::<Vec<_>>());
    Ok(())
}

/// The one named in W5: the feed tells an ordinary user more than a listing does.
#[test]
fn names_below_a_folder_that_cannot_be_listed_are_reported() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| fs::create_dir(root.join("denied")))?;
    let _denied = Denied::listing(probe.at("denied"))?;
    fs::create_dir(probe.at(r"denied\hidden"))?;
    let seen = probe.all()?;
    assert!(has(&seen, Added, r"denied\hidden"), "{seen:?}");
    Ok(())
}

/// It looks like any other change, so whoever sees one has to ask the disk.
#[test]
fn a_change_of_access_is_a_modified_folder_but_not_for_the_root() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| fs::create_dir(root.join("d")))?;
    let access = Denied::listing(probe.at("d"))?;
    let denied = probe.all()?;
    drop(access);
    let allowed = probe.all()?;
    for seen in [denied, allowed] {
        assert!(has(&seen, Modified, "d"), "{seen:?}");
        assert!(seen.iter().all(|(did, _)| *did == Modified));
    }
    // With nothing in the root, because `icacls` touches what is in a folder as well.
    for item in fs::read_dir(&probe.root)? {
        fs::remove_dir(item?.path())?;
    }
    probe.all()?;
    for item in fs::read_dir(&probe.root)? {
        fs::remove_dir(item?.path())?;
    }
    let access = Denied::listing(probe.root.clone())?;
    let removed = probe.all()?; // The open handle still works.
    drop(access);
    assert!(
        removed.iter().all(|(did, _)| *did == Removed),
        "{removed:?}"
    );
    assert_eq!(removed.len(), 1);
    Ok(())
}

/// A fact about Rust. 53: the server does not answer. 67: it has no such share.
#[test]
fn a_share_that_cannot_be_reached_has_the_kind_of_a_name_that_is_not_there() {
    for code in [2, 3, 53, 67] {
        let error = std::io::Error::from_raw_os_error(code);
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{error}");
    }
}

#[test]
fn a_root_that_moves_is_not_reported_but_its_handle_knows_the_new_path() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    let place = open_to_ask(&probe.root)?;
    assert_eq!(path_of(&place)?, probe.root);
    let moved = probe.root.with_file_name("moved");
    fs::rename(&probe.root, &moved)?;
    fs::create_dir(&probe.root)?;
    fs::create_dir(probe.at("not seen"))?;
    fs::create_dir(moved.join("seen"))?;
    assert_eq!(probe.read()?, [(Added, "seen".into())]);
    assert_eq!(path_of(&place)?, moved);
    Ok(())
}

#[test]
fn a_root_that_is_deleted_ends_the_read_with_an_error() -> TestResult {
    let delete: [fn(&Path) -> TestResult; 2] = [
        |root| Ok(fs::remove_dir(root)?),
        |root| run("cmd", &["/d", "/c", "rmdir", plain(root)?]),
    ];
    for delete in delete {
        let mut probe = Probe::new(ROOM, |_| Ok(()))?;
        let place = open_to_ask(&probe.root)?;
        let pending = probe.begin()?;
        delete(&probe.root)?;
        assert!(!fs::exists(&probe.root)?);
        let read = probe.end(&pending)?.map_err(|e| e.raw_os_error());
        assert_eq!(read, Err(Some(5)), "not ERROR_ACCESS_DENIED");
        assert_ne!(path_of(&place).ok(), Some(probe.root.clone()));
    }
    Ok(())
}

/// F2 of `docs/matches.md`.
#[test]
fn a_write_through_one_hard_link_is_reported_under_that_name_only() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| {
        fs::write(root.join("one"), "x")?;
        fs::hard_link(root.join("one"), root.join("two"))
    })?;
    OpenOptions::new()
        .append(true)
        .open(probe.at("two"))?
        .write_all(b"more")?;
    let seen = probe.all()?;
    assert!(has(&seen, Modified, "two"), "{seen:?}");
    assert!(seen.iter().all(|(_, name)| name == "two"), "{seen:?}");
    let mut sizes = Vec::new();
    for item in fs::read_dir(&probe.root)? {
        let item = item?;
        if item.file_name() == "one" {
            sizes = vec![item.metadata()?.len(), fs::metadata(item.path())?.len()];
        }
    }
    assert_eq!(sizes, [1, 5], "the listing is old, the file itself is not");
    Ok(())
}

/// F3 of `docs/matches.md`: also if all changes before the last write were read already.
#[test]
fn a_closed_file_is_reported_after_its_last_write() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    for n in 0..50_u64 {
        let name = format!("f{n}");
        let path = probe.at(&name);
        let mut file = fs::File::create_new(&path)?;
        file.write_all(b"some")?;
        let before = probe.all()?;
        assert!(has(&before, Added, &name), "{before:?}");
        file.write_all(b"more")?;
        drop(file);
        let after = probe.all()?;
        assert!(has(&after, Modified, &name), "{after:?}");
        assert_eq!(fs::symlink_metadata(&path)?.len(), 8);
    }
    Ok(())
}

/// Closing a file is not always reported, but then nothing has changed since the last
/// event about it. So whoever looks at a file by its path at every event has its final
/// size and time after the last one. Each plan is one order of writing (w), setting the
/// time (t) or the length (l), someone else asking about the file (q), reading the feed
/// and looking (r), and closing (c).
#[test]
fn a_look_at_the_last_event_of_a_file_sees_its_final_size_and_time() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    let time = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let mut silent = 0;
    for (n, plan) in [
        "wrc",
        "wrwrc",
        "wwtrc",
        "wtrwrc",
        "wtrwc",
        "trwrc",
        "wrtrwrc",
        "wqrwrc",
        "wrqwrc",
        "lrc",
        "wrlrc",
        "lrwrc",
        "wtrwrwrc",
        "trwrwrwrc",
        "wrwqrc",
        "trwqrc",
        "wtrlc",
        "wtrlrc",
    ]
    .iter()
    .enumerate()
    {
        let name = format!("f{n}");
        let path = probe.at(&name);
        let look = || -> io::Result<_> {
            let meta = fs::symlink_metadata(&path)?;
            Ok((meta.len(), meta.modified()?))
        };
        let mut file = fs::File::create_new(&path)?;
        let mut last = None;
        let mut look_if_reported = |probe: &mut Probe| -> TestResult {
            let reported = probe.all()?.iter().any(|(_, seen)| *seen == *name);
            silent += usize::from(!reported);
            if reported {
                last = Some(look()?);
            }
            Ok(())
        };
        let steps = plan.strip_suffix('c').ok_or("not closed")?;
        for (length, step) in (100..).zip(steps.chars()) {
            match step {
                'w' => file.write_all(b"more")?,
                't' => file.set_modified(time)?,
                'l' => file.set_len(length)?,
                'q' => drop(look()?),
                _ => look_if_reported(&mut probe)?,
            }
        }
        drop(file);
        look_if_reported(&mut probe)?;
        assert_eq!(last, Some(look()?), "{plan}");
    }
    assert!(silent > 0, "every step was reported, so nothing was tested");
    Ok(())
}

/// The listing of a folder can be old about a file that is open, but never for good: if
/// what it says is not final, an event about the file is still to come. So after a
/// listing nobody has to ask for each file. The feed is read empty before each listing,
/// so that no event from before it counts. Every order of up to three of these steps is
/// tried, each followed by a listing, and then the file is closed: writing (w), setting
/// the time (t) or the length (l), someone else asking about the file (q), a new name (n)
/// and a write through a second handle that is closed again (x).
#[test]
fn a_listing_that_is_old_about_a_file_is_followed_by_an_event() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    let time = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let mut plans = vec![String::new()];
    let mut from = 0;
    for _ in 0..3 {
        let shorter = plans[from..].to_vec();
        from = plans.len();
        for plan in shorter {
            plans.extend("wtlqnx".chars().map(|step| format!("{plan}{step}")));
        }
    }
    let mut old = 0;
    for (n, plan) in plans.iter().enumerate() {
        let mut name = format!("f{n}");
        let mut file = fs::File::create_new(probe.at(&name))?;
        // What the listings said, and those of them that no event has followed.
        let (mut said, mut standing) = (Vec::new(), Vec::new());
        for (length, step) in (100..).zip(plan.chars()) {
            let path = probe.at(&name);
            match step {
                'w' => file.write_all(b"more")?,
                't' => file.set_modified(time)?,
                'l' => file.set_len(length)?,
                'q' => assert!(fs::symlink_metadata(&path)?.is_file()),
                'n' => {
                    name.push('n');
                    fs::rename(&path, probe.at(&name))?;
                }
                _ => OpenOptions::new()
                    .append(true)
                    .open(&path)?
                    .write_all(b"other")?,
            }
            if probe.all()?.iter().any(|(_, seen)| *seen == *name) {
                standing.clear();
            }
            let now = listed(&probe.at(&name))?;
            said.push(now);
            standing.push(now);
        }
        drop(file);
        if probe.all()?.iter().any(|(_, seen)| *seen == *name) {
            standing.clear();
        }
        standing.push(listed(&probe.at(&name))?);
        let meta = fs::symlink_metadata(probe.at(&name))?;
        let last = (meta.len(), meta.modified()?);
        assert!(
            standing.iter().all(|says| *says == last),
            "{plan}: {standing:?} {last:?}"
        );
        old += said.iter().filter(|says| **says != last).count();
        fs::remove_file(probe.at(&name))?;
    }
    assert!(old > 0, "no listing was old, so nothing was tested");
    Ok(())
}

/// The same for a listing taken at once when an event is read, while the changes go on:
/// the listing after the last event about a file has its final size, and that of a new
/// junction says that it is a link. If an event could come before the listing knows,
/// this would find it only sometimes.
#[test]
fn a_listing_after_the_last_event_of_a_name_is_final() -> TestResult {
    const FILES: usize = 300;
    let mut probe = Probe::started(ROOM, |root| fs::create_dir(root.join("to")))?;
    let root = probe.root.clone();
    let writer = thread::spawn(move || -> io::Result<()> {
        for n in 0..FILES {
            let mut file = fs::File::create_new(root.join(format!("f{n}")))?;
            file.write_all(&vec![0; n + 1])?;
            drop(file);
        }
        fs::create_dir(root.join("end"))
    });
    let mut sizes = vec![None; FILES];
    let mut ended = false;
    while !ended {
        let seen = probe.read()?;
        assert!(!seen.is_empty(), "changes were lost");
        // One listing for all events of a read: it is later than each of them.
        let mut now = std::collections::HashMap::new();
        for item in fs::read_dir(&probe.root)? {
            let item = item?;
            now.insert(item.file_name(), item.metadata()?.len());
        }
        for (_, name) in seen {
            ended |= name == "end";
            let number = name.to_str().and_then(|n| n.strip_prefix('f'));
            if let Some(Ok(n)) = number.map(str::parse::<usize>) {
                sizes[n] = now.get(&name).copied();
            }
        }
    }
    writer.join().map_err(|_| "it panicked")??;
    let expected: Vec<_> = (1..=FILES as u64).map(Some).collect();
    assert_eq!(sizes, expected);

    let (link, to) = (probe.at("link"), probe.at("to"));
    run(
        "cmd",
        &["/d", "/c", "mklink", "/J", plain(&link)?, plain(&to)?],
    )?;
    assert!(has(&probe.all()?, Modified, "link"));
    for item in fs::read_dir(&probe.root)? {
        let item = item?;
        assert_eq!(item.metadata()?.is_symlink(), item.file_name() == "link");
    }
    Ok(())
}

/// What the listing of its folder says about a file: its size and modified time.
fn listed(path: &Path) -> Result<(u64, SystemTime), Box<dyn Error>> {
    for item in fs::read_dir(path.parent().ok_or("no folder")?)? {
        let item = item?;
        if Some(item.file_name().as_os_str()) == path.file_name() {
            let meta = item.metadata()?;
            return Ok((meta.len(), meta.modified()?));
        }
    }
    Err(format!("{path:?} is not listed").into())
}

/// Not relied on: decision 6 of `docs/matches.md` gives it as a reason. The system may
/// write to the disk by itself at any time and report that, so one case is enough.
#[test]
fn a_write_to_an_open_file_can_go_unreported_until_it_is_closed() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    let mut unreported = 0;
    for n in 0..20 {
        let name = format!("f{n}");
        let mut file = fs::File::create_new(probe.at(&name))?;
        file.write_all(b"some")?;
        unreported += usize::from(probe.all()? == [(Added, name.clone().into())]);
        drop(file);
        assert!(has(&probe.all()?, Modified, &name));
    }
    assert!(unreported > 0);
    Ok(())
}

/// It is an empty folder for a moment, so it has to be reported once more after that.
#[test]
fn a_new_junction_is_reported_as_added_and_then_modified() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| fs::create_dir(root.join("to")))?;
    let (link, to) = (probe.at("link"), probe.at("to"));
    run(
        "cmd",
        &["/d", "/c", "mklink", "/J", plain(&link)?, plain(&to)?],
    )?;
    let seen = probe.all()?;
    assert_eq!(seen, [(Added, "link".into()), (Modified, "link".into())]);
    Ok(())
}

/// Of the thing itself, not of what a link leads to or of another hard link.
#[test]
fn the_path_of_an_open_file_is_spelled_as_on_the_disk() -> TestResult {
    let probe = Probe::new(ROOM, |root| {
        fs::create_dir(root.join("Folder"))?;
        fs::write(root.join(r"Folder\One long name"), "x")?;
        fs::hard_link(root.join(r"Folder\One long name"), root.join("Two"))?;
        fs::create_dir(root.join("trail."))
    })?;
    let (link, to) = (probe.at("Link"), probe.at("Folder"));
    run(
        "cmd",
        &["/d", "/c", "mklink", "/J", plain(&link)?, plain(&to)?],
    )?;
    for (asked, real) in [
        (r"FOLDER\ONE LONG NAME", r"Folder\One long name"),
        (r"folder\ONELON~1", r"Folder\One long name"),
        ("two", "Two"),
        ("link", "Link"),
        ("trail.", "trail."),
    ] {
        assert_eq!(path_of(&open_to_ask(&probe.at(asked))?)?, probe.at(real));
    }
    // Longer than the first buffer.
    let long = probe.at(&vec!["n".repeat(200); 5].join(r"\"));
    fs::create_dir_all(&long)?;
    assert_eq!(path_of(&open_to_ask(&long)?)?, long);
    Ok(())
}

/// So whoever looks at files is in the way of others for moments.
#[test]
fn a_folder_cannot_be_renamed_while_something_below_it_is_open() -> TestResult {
    let probe = Probe::new(ROOM, |root| {
        fs::create_dir(root.join("d"))?;
        fs::write(root.join(r"d\f"), "x")
    })?;
    let rename = || fs::rename(probe.at("d"), probe.at("e")).map_err(|e| e.kind());
    let open = open_to_ask(&probe.at(r"d\f"))?;
    assert_eq!(rename(), Err(io::ErrorKind::PermissionDenied));
    drop(open);
    assert_eq!(rename(), Ok(()));
    Ok(())
}

/// What F1 needs, with eight threads that change the same folders at once: the changes
/// of each are in their order, none is missing, and all come before a later marker.
#[test]
fn changes_by_several_threads_at_once_come_in_order_before_a_later_one() -> TestResult {
    let folders = |root: &Path| (0..8).try_for_each(|n| fs::create_dir(root.join(n.to_string())));
    let mut probe = Probe::started(ROOM, folders)?;
    let paths = |t: usize, n: usize| [t, (t + 1) % 8].map(|d| format!(r"{d}\{t}-{n}"));
    let change = |t: usize| -> io::Result<()> {
        for [from, to] in (0..20).map(|n| paths(t, n)) {
            fs::create_dir(probe.at(&from))?;
            fs::rename(probe.at(&from), probe.at(&to))?;
            fs::remove_dir(probe.at(&to))?;
        }
        Ok(())
    };
    thread::scope(|scope| {
        let threads: Vec<_> = (0..8).map(|t| scope.spawn(move || change(t))).collect();
        threads
            .into_iter()
            .try_for_each(|t| t.join().map_err(|_| io::Error::other("it panicked"))?)
    })?;
    let mut seen = probe.all()?;
    seen.retain(|(did, _)| *did != Modified);
    let mut turns = 0;
    for t in 0..8 {
        let of_this = |(_, name): &&Seen| name.to_string_lossy()[2..].starts_with(&format!("{t}-"));
        let expected = (0..20).flat_map(|n| {
            let [from, to] = paths(t, n).map(OsString::from);
            [
                (Added, from.clone()),
                (Removed, from),
                (Added, to.clone()),
                (Removed, to),
            ]
        });
        assert!(seen.iter().filter(of_this).cloned().eq(expected), "{t}");
        turns += seen.iter().filter(of_this).count();
    }
    assert_eq!(turns, seen.len());
    Ok(())
}

/// A change, the event for it, and whether each of two names is there after it.
type Step<'a> = (&'a (dyn Fn() -> io::Result<()> + Sync), Seen, [bool; 2]);

/// Whoever looks at a name as soon as its event is there sees what the event is about,
/// and not what was there before.
#[test]
fn what_an_event_says_is_already_so_on_the_disk() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    let there = |path: &Path| match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    };
    for n in 0..300 {
        let (a, b) = (format!("a{n}"), format!("b{n}"));
        let (at_a, at_b) = (probe.at(&a), probe.at(&b));
        let make = || fs::create_dir(&at_a);
        let rename = || fs::rename(&at_a, &at_b);
        let delete = || fs::remove_dir(&at_b);
        let steps: [Step; 3] = [
            (&make, (Added, a.into()), [true, false]),
            (&rename, (NewName, b.clone().into()), [false, true]),
            (&delete, (Removed, b.into()), [false, false]),
        ];
        for (change, expected, on_disk) in steps {
            let found = thread::scope(|scope| -> Result<_, Box<dyn Error>> {
                let pending = probe.begin()?;
                let changing = scope.spawn(change);
                let mut seen = records(&probe.end(&pending)??)?;
                while !seen.contains(&expected) {
                    seen = probe.read()?;
                }
                let found = [there(&at_a)?, there(&at_b)?];
                changing.join().map_err(|_| "it panicked")??;
                Ok(found)
            })?;
            assert_eq!(found, on_disk, "{expected:?}");
        }
    }
    Ok(())
}

/// A first look at something new can be reported once, as a change to it: the system
/// then writes down what it had put off. More looks are not, or an indexer that looks
/// at whatever is reported would never come to rest.
#[test]
fn looking_again_at_what_has_not_changed_is_not_reported() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| {
        fs::create_dir(root.join("d"))?;
        fs::write(root.join(r"d\f"), "x")
    })?;
    let mut open = fs::File::create_new(probe.at("open"))?;
    open.write_all(b"some")?;
    let look = |probe: &Probe| -> TestResult {
        for path in [probe.root.clone(), probe.at("d")] {
            assert!(fs::read_dir(&path)?.count() > 0);
        }
        for path in ["d", r"d\f", "open"].map(|path| probe.at(path)) {
            path_of(&open_to_ask(&path)?)?;
            fs::symlink_metadata(&path)?;
        }
        fs::read(probe.at(r"d\f"))?;
        Ok(())
    };
    look(&probe)?;
    let first = probe.all()?;
    assert!(
        first
            .iter()
            .all(|(did, name)| *did == Modified || name == "open"),
        "{first:?}"
    );
    for _ in 0..20 {
        look(&probe)?;
        assert_eq!(probe.all()?, []);
    }
    drop(open);
    Ok(())
}

/// The layout our own parser in `feed/windows.rs` expects; `records` checks it: twelve
/// bytes, the name, and room up to a multiple of four before the next one.
#[test]
fn a_read_gives_whole_records_and_the_last_ends_with_its_name() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    let names = (1..10).map(|n| "123456789"[..n].to_string());
    let names: Vec<String> = names.collect();
    for name in &names {
        fs::create_dir(probe.at(name))?;
    }
    let expected = names.iter().map(|name| (Added, OsString::from(name)));
    assert_eq!(probe.read()?, expected.collect::<Vec<_>>());
    Ok(())
}

/// Eight units and three, `~` and a number: of the names the system makes. One set by
/// hand can be any (`a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set`).
#[test]
fn a_short_name_made_by_the_system_has_a_tilde_and_a_number() -> TestResult {
    let probe = Probe::new(ROOM, |root| {
        for n in 0..300 {
            fs::write(root.join(format!("many of the same {n}.text")), "")?;
        }
        for name in [
            ".gitignore",
            "a.text",
            "two.dots.txt",
            "sp ace.txt",
            "a+b,c;d=[e].txt",
            "سلام این یک نام بلند است.txt",
            "\u{1f4d6}\u{1f4d6}\u{1f4d6}",
            "caf\u{e9} with a long name",
            "ends in a number 1234567",
            "no~tilde~here~at all",
        ] {
            fs::write(root.join(name), "")?;
        }
        Ok(())
    })?;
    let list = format!(
        "cd /d {} && for %I in (*) do @echo %~snxI",
        plain(&probe.root)?
    );
    let output = Command::new("cmd").args(["/d", "/c", &list]).output()?;
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    let mut count = 0;
    for name in said.lines() {
        let (first, extension) = name.split_once('.').unwrap_or((name, ""));
        let (_, number) = first.rsplit_once('~').ok_or(format!("{name:?}"))?;
        assert!(first.encode_utf16().count() <= 8 && extension.encode_utf16().count() <= 3);
        assert!(!extension.contains('.'), "{name}");
        assert!(!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()));
        count += 1;
    }
    assert_eq!(count, 310, "{output:?}");
    Ok(())
}

/// Another program that lets nobody else in is not in the way of asking.
#[test]
fn a_file_that_is_open_for_one_program_alone_can_be_asked_about() -> TestResult {
    use std::os::windows::fs::OpenOptionsExt;
    let probe = Probe::new(ROOM, |root| fs::write(root.join("Mine"), "123"))?;
    let mut alone = OpenOptions::new();
    let alone = alone.write(true).share_mode(0).open(probe.at("Mine"))?;
    assert!(fs::File::open(probe.at("Mine")).is_err());
    assert_eq!(path_of(&open_to_ask(&probe.at("mine"))?)?, probe.at("Mine"));
    assert_eq!(fs::symlink_metadata(probe.at("Mine"))?.len(), 3);
    drop(alone);
    Ok(())
}

#[test]
fn a_file_that_cannot_be_opened_even_to_ask_is_named_by_its_folder() -> TestResult {
    let probe = Probe::new(ROOM, |root| fs::write(root.join("Shut"), "123"))?;
    let _denied = Denied::rights(probe.at("Shut"), "F")?;
    for name in ["Shut", "shut"] {
        let asked = open_to_ask(&probe.at(name)).map(drop);
        let refused = asked.map_err(|e| e.kind());
        assert_eq!(refused, Err(io::ErrorKind::PermissionDenied));
    }
    let items = fs::read_dir(&probe.root)?.map(|item| Ok(item?.file_name()));
    let names = items.collect::<io::Result<Vec<_>>>()?;
    assert_eq!(names, ["Shut"]);
    // The standard library then takes the details from the folder too.
    assert_eq!(fs::symlink_metadata(probe.at("Shut"))?.len(), 3);
    Ok(())
}

/// Runs `fsutil file setshortname`. No right that an ordinary user lacks is needed.
fn set_short_name(path: &Path, short: &str) -> TestResult {
    let mut fsutil = Command::new("fsutil");
    let fsutil = fsutil.args(["file", "setshortname", plain(path)?, short]);
    let output = fsutil.output()?;
    match output.status.success() {
        true => Ok(()),
        false => Err(format!("{output:?}").into()),
    }
}

/// R15 of phase three. It need not look like one the system makes. Setting or stripping it is
/// a record of its own, under the short names. That is how `feed/windows.rs` knows it: a new
/// name in capitals after the old short one, or after none.
#[test]
fn a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| {
        fs::create_dir_all(root.join("a long folder name").join("b"))?;
        fs::write(root.join("a long file name.text"), "x")
    })?;
    for (name, before, short) in [
        ("a long file name.text", "ALONGF~1.TEX", "OTHER.TXT"),
        ("a long folder name", "ALONGF~1", "FOLDER"),
    ] {
        set_short_name(&probe.at(name), short)?;
        let seen = probe.all()?;
        assert!(has(&seen, OldName, before), "{seen:?}");
        assert!(has(&seen, NewName, short), "{seen:?}");
    }
    // Changes made through it come under it, as with the others.
    fs::write(probe.at("other.txt"), "xyz")?;
    fs::write(probe.at(r"Folder\b\new"), "xyz")?;
    let seen = probe.all()?;
    assert!(has(&seen, Modified, "OTHER.TXT"), "{seen:?}");
    assert!(has(&seen, Added, r"FOLDER\b\new"), "{seen:?}");
    let is_long = |(_, name): &Seen| name.to_string_lossy().contains("long");
    assert!(!seen.iter().any(is_long), "{seen:?}");

    set_short_name(&probe.at("a long folder name"), "")?;
    let seen = probe.all()?;
    assert!(has(&seen, Removed, "FOLDER"), "{seen:?}");
    assert!(fs::exists(probe.at("a long folder name"))?);

    set_short_name(&probe.at("a long folder name"), "small.d")?;
    assert_eq!(probe.all()?, [(NewName, "SMALL.D".into())]);
    Ok(())
}

/// From the record that it went until whoever took it away closes the file, the folder says of
/// the file what was so when it got its name. The file itself knows better, and nothing is
/// reported when the folder does too.
#[test]
fn a_folder_is_wrong_about_a_file_while_its_short_name_is_taken_away() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    for short in ["ALONGN~1", "OTHER"] {
        let long = probe.at("a long name");
        fs::write(&long, "")?;
        if short == "OTHER" {
            set_short_name(&long, short)?;
        }
        fs::write(&long, "12345")?;
        probe.all()?;
        let listed = || -> io::Result<Option<u64>> {
            let mut items = fs::read_dir(long.parent().unwrap_or(&long))?;
            let item = items.find(|item| item.as_ref().is_ok_and(|it| it.path() == long));
            item.map(|item| Ok(item?.metadata()?.len())).transpose()
        };
        assert_eq!(listed()?, Some(5));
        let stripping = begin_to_strip(&long)?;
        assert_eq!(probe.all()?, [(Removed, short.into())]);
        assert_eq!(listed()?, Some(0), "{short}");
        assert_eq!(fs::symlink_metadata(&long)?.len(), 5);
        assert_eq!(listed()?, Some(0), "{short}, after it was asked");
        drop(stripping);
        assert_eq!(listed()?, Some(5), "{short}, when it was closed");
        assert_eq!(probe.all()?, []);
        fs::remove_file(&long)?;
        probe.all()?;
    }
    Ok(())
}

/// So whether a name still leads to the same file can be told, also when the next one that was
/// made has the same names.
#[test]
fn a_file_has_one_id_under_all_its_names_and_the_next_file_another() -> TestResult {
    let probe = Probe::started(ROOM, |root| fs::write(root.join("a long name"), "x"))?;
    let long = probe.at("a long name");
    set_short_name(&long, "OTHER")?;
    let id = |name| id_of(&open_to_ask(&probe.at(name))?);
    let first = id("a long name")?;
    assert_eq!(id("OTHER")?, first);
    fs::rename(&long, probe.at("moved"))?;
    assert_eq!(id("moved")?, first);
    fs::remove_file(probe.at("moved"))?;
    fs::write(&long, "x")?;
    assert_ne!(id("a long name")?, first);
    Ok(())
}

/// So a name that was set by hand once can be that of a file nobody set it for, and a record
/// under it is never of a change made after it was taken away.
#[test]
fn a_short_name_passes_to_the_next_file_and_leaves_an_open_one() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| fs::write(root.join("a long name"), "x"))?;
    let long = probe.at("a long name");
    set_short_name(&long, "OTHER")?;
    fs::remove_file(&long)?;
    fs::write(&long, "x")?;
    assert_eq!(path_of(&open_to_ask(&probe.at("OTHER"))?)?, long);
    let seen = probe.all()?;
    let times = seen.iter().filter(|(_, name)| name == "OTHER").count();
    assert_eq!(times, 1, "{seen:?}");

    let mut open = OpenOptions::new().write(true).open(probe.at("OTHER"))?;
    set_short_name(&long, "")?;
    assert!(has(&probe.all()?, Removed, "OTHER"));
    open.write_all(b"12345")?;
    drop(open);
    let seen = probe.all()?;
    assert!(has(&seen, Modified, "a long name"), "{seen:?}");
    assert!(!seen.iter().any(|(_, name)| name == "OTHER"), "{seen:?}");
    Ok(())
}

/// Takes the file `a long name` in `folder` away by its short name and makes it anew by that.
/// Gives what was reported, once the new file has got the long name: the system forgets it after
/// some seconds, or when many other files go meanwhile, and then this is done again.
fn make_anew(
    probe: &mut Probe,
    folder: &Path,
    take_away: impl Fn(&Path) -> io::Result<()>,
) -> Result<Vec<Seen>, Box<dyn Error>> {
    let short = folder.join("ALONGN~1");
    let long = path_of(&open_to_ask(folder)?)?.join("a long name");
    for _ in 0..50 {
        probe.all()?;
        take_away(&short)?;
        fs::write(&short, "xy")?;
        if path_of(&open_to_ask(&short)?)? == long {
            return probe.all();
        }
        fs::remove_file(&short)?;
        fs::write(&long, "x")?;
    }
    Err("the system never gave the old name back".into())
}

/// Within some seconds the system gives a file that is made under the short name of one that went
/// the long name of that one too. What is done by the handle that made it is then reported with
/// every folder above it in capitals, and what is done by any other handle as always. Not so for a
/// name that is short by itself, for a folder that is made anew, or for a file that is moved there.
#[test]
fn a_file_made_anew_under_its_short_name_is_reported_with_its_folders_in_capitals() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| {
        let folder = root.join("a long folder").join("In");
        fs::create_dir_all(folder.join("some long folder"))?;
        fs::write(folder.join("readme.txt"), "x")?;
        fs::write(folder.join("a long name"), "x")
    })?;
    let backup = probe.at("backup");
    for (by, said) in [
        (r"a long folder\In", r"A LONG FOLDER\IN"),
        (r"ALONGF~1\In", r"ALONGF~1\IN"),
    ] {
        for is_moved in [false, true] {
            let folder = probe.at(by);
            let seen = make_anew(&mut probe, &folder, |short| match is_moved {
                true => fs::rename(short, &backup),
                false => fs::remove_file(short),
            })?;
            let name = format!(r"{said}\ALONGN~1");
            assert!(has(&seen, Added, &name), "{seen:?}");
            assert!(has(&seen, Modified, &name), "{seen:?}");
            fs::write(folder.join("ALONGN~1"), "xyz")?;
            let seen = probe.all()?;
            assert!(has(&seen, Modified, format!(r"{by}\ALONGN~1")), "{seen:?}");
            assert!(!has(&seen, Modified, &name), "{seen:?}");
        }
    }

    let at = probe.at(r"a long folder\In");
    fs::remove_file(at.join("readme.txt"))?;
    fs::write(at.join("README.TXT"), "x")?;
    fs::remove_dir(at.join("SOMELO~1"))?;
    fs::create_dir(at.join("SOMELO~1"))?;
    fs::remove_file(at.join("ALONGN~1"))?;
    fs::write(at.join("new"), "x")?;
    fs::rename(at.join("new"), at.join("ALONGN~1"))?;
    let seen = probe.all()?;
    for (did, name) in [
        (Added, "README.TXT"),
        (Added, "SOMELO~1"),
        (NewName, "ALONGN~1"),
    ] {
        assert!(
            has(&seen, did, format!(r"a long folder\In\{name}")),
            "{seen:?}"
        );
    }
    Ok(())
}

/// When the handle that made such a file deletes or renames it, the one record that the name went
/// is in capitals too, and has the short name. The new name, and that the handle takes the short
/// name away, are reported with the folders as they are.
#[test]
fn a_file_made_anew_that_its_own_handle_deletes_is_reported_in_capitals_alone() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| fs::create_dir(root.join("d")))?;
    let d = path_of(&open_to_ask(&probe.at("d"))?)?;
    let (short, long) = (d.join("ALONGN~1"), d.join("a long name"));
    for (goes, expected) in [
        ("deleted", &[(Removed, r"D\ALONGN~1")][..]),
        ("renamed", &[(OldName, r"D\ALONGN~1"), (NewName, r"d\new")]),
        ("stripped", &[(Removed, r"d\ALONGN~1")]),
    ] {
        let mut is_seen = false;
        // Else the system has forgotten the old name.
        for _ in 0..50 {
            fs::write(&long, "x")?;
            fs::remove_file(&short)?;
            let made = to_rename_by().create_new(true).open(&short)?;
            is_seen = path_of(&open_to_ask(&short)?)? == long;
            probe.all()?;
            match goes {
                "deleted" => delete_by(&made)?,
                "renamed" => rename_by(&made, &d.join("new"))?,
                _ => strip_by(&made)?,
            }
            drop(made);
            let seen = probe.all()?;
            for name in ["new", "a long name", "ALONGN~1"] {
                if d.join(name).exists() {
                    fs::remove_file(d.join(name))?;
                }
            }
            probe.all()?;
            if is_seen {
                let is_below =
                    |(did, name): &&Seen| *did != Modified && name.to_string_lossy().contains('\\');
                let below = Vec::from_iter(seen.iter().filter(is_below).cloned());
                let expected = expected.iter().map(|(did, name)| (*did, name.into()));
                assert_eq!(below, Vec::from_iter(expected), "{goes}");
                break;
            }
        }
        assert!(is_seen, "{goes}: the system never gave the old name back");
    }
    Ok(())
}

/// Where a folder heeds case, `d` and `D` in it are two, and the record does not say which.
#[test]
fn a_folder_that_heeds_case_is_reported_in_capitals_too() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| fs::create_dir(root.join("cs")))?;
    let cs = probe.at("cs");
    run(
        "fsutil",
        &["file", "setCaseSensitiveInfo", plain(&cs)?, "enable"],
    )?;
    for folder in ["d", "D"] {
        fs::create_dir(cs.join(folder))?;
    }
    assert!(heeds_case(&open_to_ask(&cs)?)?);
    assert!(!heeds_case(&open_to_ask(&probe.root)?)?);
    // Who does not know the question has no such folder; any other error is no answer.
    for (code, is_no) in [(1, true), (50, true), (87, true), (5, false), (1117, false)] {
        let answer = no_case_if_unknown(io::Error::from_raw_os_error(code));
        assert_eq!(answer.is_ok_and(|heeds| !heeds), is_no, "{code}");
    }
    fs::write(cs.join("d").join("a long name"), "x")?;
    let seen = make_anew(&mut probe, &cs.join("d"), |short| fs::remove_file(short))?;
    assert!(!fs::exists(cs.join("D").join("a long name"))?);
    assert!(has(&seen, Added, r"CS\D\ALONGN~1"), "{seen:?}");
    Ok(())
}

/// Deleted by the standard library, as in
/// `a_deleted_name_is_free_at_once_though_the_file_is_still_open`.
#[test]
fn a_deleted_name_that_is_still_open_is_not_found() -> TestResult {
    let probe = Probe::new(ROOM, |root| fs::write(root.join("x~1"), "x"))?;
    let _held = fs::File::open(probe.at("x~1"))?;
    fs::remove_file(probe.at("x~1"))?;
    let asked = open_to_ask(&probe.at("x~1")).map(drop);
    assert_eq!(asked.map_err(|e| e.kind()), Err(io::ErrorKind::NotFound));
    Ok(())
}
