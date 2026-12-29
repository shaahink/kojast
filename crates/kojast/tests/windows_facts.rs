//! Fact tests: what the Windows change feed really does, asserted on the real system.
//! Of Kojast only the thin layer over the system calls runs here, because `unsafe` is
//! allowed in that one file. Code that relies on one of these behaviours names the
//! test in a comment. Run as an ordinary user, on NTFS.
#![cfg(windows)]

#[path = "../src/feed/windows_calls.rs"]
mod calls;

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::thread;

use calls::{Changes, open_to_ask, path_of};

type TestResult = Result<(), Box<dyn Error>>;

const ROOM: u32 = 64 * 1024;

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

    /// What one read gives that is waiting while `change` is made.
    fn read_while(
        &mut self,
        change: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<Vec<Seen>, Box<dyn Error>> {
        let mut changes = self.changes.take().ok_or("no feed")?;
        let (issued, is_issued) = channel();
        let room = self.room;
        let read = thread::spawn(move || (changes.read(room, Some(issued)), changes));
        is_issued.recv()??;
        change(&self.root)?;
        let (bytes, changes) = read.join().map_err(|_| "the reader panicked")?;
        self.changes = Some(changes);
        records(&bytes?)
    }

    /// What one read gives now. Waits if there is nothing.
    fn read(&mut self) -> Result<Vec<Seen>, Box<dyn Error>> {
        let changes = self.changes.as_mut().ok_or("no feed")?;
        records(&changes.read(self.room, None)?)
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

/// `path` as `cmd` and `icacls` take it.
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

fn deny_listing(folder: &Path) -> TestResult {
    run("icacls", &[plain(folder)?, "/deny", "*S-1-1-0:(RD)"])
}

fn allow_listing(folder: &Path) -> TestResult {
    run("icacls", &[plain(folder)?, "/remove:d", "*S-1-1-0"])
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
    let seen = probe.all()?;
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
/// short one, and this holds for every folder on the way too. Any case of it.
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
    println!("{seen:?}");
    assert!(has(&seen, Added, r"ALONGF~1\new"));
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
    deny_listing(&probe.at("denied"))?;
    let made = fs::create_dir(probe.at(r"denied\hidden"));
    let refused = fs::read_dir(probe.at("denied")).map(drop);
    let seen = probe.all()?;
    allow_listing(&probe.at("denied"))?;
    made?;
    assert_eq!(
        refused.map_err(|e| e.kind()),
        Err(io::ErrorKind::PermissionDenied)
    );
    assert!(has(&seen, Added, r"denied\hidden"), "{seen:?}");
    Ok(())
}

/// It looks like any other change, so whoever sees one has to ask the disk.
#[test]
fn a_change_of_access_is_a_modified_folder_but_not_for_the_root() -> TestResult {
    let mut probe = Probe::started(ROOM, |root| fs::create_dir(root.join("d")))?;
    deny_listing(&probe.at("d"))?;
    let denied = probe.all()?;
    allow_listing(&probe.at("d"))?;
    let allowed = probe.all()?;
    for seen in [denied, allowed] {
        assert!(has(&seen, Modified, "d"), "{seen:?}");
        assert!(seen.iter().all(|(did, _)| *did == Modified));
    }
    deny_listing(&probe.root)?;
    // The open handle still works.
    let seen = probe.all();
    allow_listing(&probe.root)?;
    assert!(seen?.iter().all(|(_, name)| !name.is_empty()));
    Ok(())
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
        let read =
            probe.read_while(|root| delete(root).map_err(|e| io::Error::other(e.to_string())));
        assert!(read.is_err(), "{read:?}");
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

/// F3 of `docs/matches.md`.
#[test]
fn a_closed_file_is_reported_after_its_last_write() -> TestResult {
    let mut probe = Probe::started(ROOM, |_| Ok(()))?;
    for n in 0..50_u64 {
        let path = probe.at(&format!("f{n}"));
        let mut file = fs::File::create_new(&path)?;
        file.write_all(b"some")?;
        let before = probe.all()?;
        assert!(has(&before, Added, format!("f{n}")), "{before:?}");
        file.write_all(b"more")?;
        drop(file);
        let after = probe.all()?;
        assert!(has(&after, Modified, format!("f{n}")), "{after:?}");
        assert_eq!(fs::symlink_metadata(&path)?.len(), 8);
    }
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
