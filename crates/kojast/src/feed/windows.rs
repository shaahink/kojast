//! The Windows feed: `ReadDirectoryChangesW`. One handle on the root covers everything
//! below it, so single folders are neither watched nor forgotten.
//!
//! The thread that has the [`Reader`] waits in one overlapped read after another. It is
//! overlapped only because a plain read cannot say when it has begun, and nothing is
//! captured before that. A thread that waits is otherwise enough: commands, listings
//! and the index have threads of their own, and nobody has to stop the wait, because
//! `kojast watch` ends as a program and the system then ends the read.
//!
//! Test names in comments are in `tests/windows_facts.rs`. Every one of them asserts,
//! on the real system, the behaviour relied on where it is named. The system calls are
//! in `windows_calls.rs`; everything here is safe code.
//!
//! The feed also names what is in folders that the user cannot list
//! (`names_below_a_folder_that_cannot_be_listed_are_reported`). Those names are passed
//! on, and `live.rs` drops them.

#[path = "windows_calls.rs"]
mod calls;

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use kojast_core::live::{Change, Event};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ACTION_ADDED, FILE_ACTION_MODIFIED, FILE_ACTION_REMOVED, FILE_ACTION_RENAMED_NEW_NAME,
    FILE_ACTION_RENAMED_OLD_NAME,
};

use crate::Error;
use crate::walk::is_gone;
use calls::{Changes, open_to_ask, path_of};

/// Bytes that one read can return, and so also what the system keeps between two reads
/// (`what_is_kept_between_reads_has_the_size_of_the_first_read`).
const ROOM: u32 = 64 * 1024;

/// Bytes in a record before its name: three numbers of four bytes
/// (`a_read_gives_whole_records_and_the_last_ends_with_its_name`).
const HEAD: usize = 12;

pub struct Feed {
    root: PathBuf,
    /// Says when the first read has been issued. `None` once it has.
    begun: Option<Receiver<io::Result<()>>>,
}

/// Where the root is.
pub struct Place {
    root: PathBuf,
    /// The watched folder itself, wherever it is now. Not the handle that is read from,
    /// which must have no other use.
    folder: File,
    /// Whether the root could be listed when that was last asked.
    listable: bool,
}

pub struct Reader {
    changes: Changes,
    begun: Option<Sender<io::Result<()>>>,
}

/// While the root is open, and `Place` has it open, no folder above it can be moved
/// (`a_folder_cannot_be_renamed_while_something_below_it_is_open`). So "not found" is about
/// the name.
pub const ROOT_CAN_BE_AWAY: bool = false;

/// Not needed here, see [`ROOT_CAN_BE_AWAY`].
pub struct Held(PathBuf);

impl Held {
    pub fn at(&self, path: &Path) -> PathBuf {
        self.0.join(path)
    }
}

impl Feed {
    pub fn open(root: &Path) -> Result<(Self, Reader, Place), Error> {
        let failed = |e| Error::io("watch", root, e);
        let mut place = Place {
            root: root.to_path_buf(),
            folder: open_to_ask(root).map_err(failed)?,
            listable: true,
        };
        let changes = Changes::of(root).map_err(failed)?;
        let (begin, begun) = channel();
        let feed = Feed {
            root: root.to_path_buf(),
            begun: Some(begun),
        };
        // `place` was opened first and is still there, so both are the same folder.
        place.look().map_err(failed)?;
        let reader = Reader {
            changes,
            begun: Some(begin),
        };
        Ok((feed, reader, place))
    }

    /// The first time, waits until the reader has issued its first read: only then are
    /// changes captured (`capture_begins_with_the_first_read_and_not_with_opening`),
    /// and from then on also between reads
    /// (`changes_between_two_reads_are_kept_in_order_across_folders`).
    pub fn watch(&mut self, _folder: &Path) -> io::Result<()> {
        match self.begun.take() {
            None => Ok(()),
            Some(begun) => {
                let ended = |_| io::Error::other("the reader of changes ended");
                begun.recv().map_err(ended)?
            }
        }
    }

    pub fn hold(&self) -> io::Result<Held> {
        Ok(Held(self.root.clone()))
    }

    pub fn watch_in(&mut self, _root: &Held, folder: &Path) -> io::Result<()> {
        self.watch(folder)
    }

    pub fn forget(&mut self, _folder: &Path) -> io::Result<()> {
        Ok(())
    }

    pub fn next_events(&mut self, batch: &mut &[u8]) -> io::Result<Vec<Event>> {
        if batch.is_empty() {
            // `an_overflow_is_a_read_without_bytes_and_the_feed_recovers`
            return Ok(vec![Event::Lost]);
        }
        let record = Record::take(batch)?;
        // A rename is two records, and for a folder some systems then report the new name
        // as modified (`a_rename_in_a_folder_is_an_old_and_a_new_name`). A move removes and
        // adds (`a_move_to_another_folder_is_removed_and_added`). Neither is put together
        // again: each name is looked at. What was added can still turn into a link
        // (`a_new_junction_is_reported_as_added_and_then_modified`).
        let change = match record.action {
            FILE_ACTION_ADDED | FILE_ACTION_RENAMED_NEW_NAME => Change::Appeared,
            FILE_ACTION_REMOVED | FILE_ACTION_RENAMED_OLD_NAME => Change::Vanished,
            FILE_ACTION_MODIFIED => Change::Edited,
            _ => Change::Unsure, // Not known, so assume the most.
        };
        Ok(vec![self.event(&record.name, change)])
    }

    /// Says a record as an event about names as they are on the disk. A record can hold
    /// short names, like `ALONGF~1.TEX`
    /// (`a_change_through_a_short_name_is_reported_under_the_short_name`).
    fn event(&self, name: &OsStr, change: Change) -> Event {
        let mut path = PathBuf::new();
        let mut parts = Path::new(name).iter().peekable();
        while let Some(part) = parts.next() {
            if !may_be_short(part) {
                path.push(part);
                continue;
            }
            let is_last = parts.peek().is_none();
            let is_deleted = is_last && change == Change::Vanished;
            match self.real_name(&path.join(part)) {
                Ok(real) if real == part => path.push(real),
                // If the short name has gone to something else since the change, then
                // what had it has an event of its own for that, later in the feed. What
                // was deleted has not: the short name says nothing about it any more.
                Ok(real) if !is_deleted => path.push(real),
                // Nobody can tell which name in that folder it was. The folder's listing
                // says what is gone (rule 6 of `live.rs`), and what the name went to has an
                // event of its own. No file id is needed: this says nothing about the
                // folder itself, and what replaces that has an event of its own too.
                Ok(_) => return Event::Name(path, Change::Touched),
                Err(e) if is_last && is_gone(&e) => return Event::Name(path, Change::Touched),
                // It may still be there, or the change was below it. Then only reading all
                // of the folder finds it.
                Err(_) => return Event::Name(path, Change::Unsure),
            }
        }
        // `a_change_of_access_is_a_modified_folder_but_not_for_the_root`: a folder that
        // was refused is read again by any event; one that is refused now needs this.
        if change == Change::Edited && self.is_refused(&path) {
            return Event::Name(path, Change::Unsure);
        }
        Event::Name(path, change)
    }

    /// How `path` is spelled on the disk, or why that cannot be found out. That
    /// others have it open does not matter
    /// (`a_file_that_is_open_for_one_program_alone_can_be_asked_about`).
    fn real_name(&self, path: &Path) -> io::Result<OsString> {
        let real = path_of(&open_to_ask(&self.root.join(path))?)?;
        let name = real.file_name().map(OsStr::to_os_string);
        name.ok_or_else(|| io::Error::other("it has no name"))
    }

    fn is_refused(&self, path: &Path) -> bool {
        let listed = fs::read_dir(self.root.join(path));
        listed.is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
    }

    /// Nothing is owed here: what the system reports is all there is.
    pub fn look_again(&mut self) -> io::Result<Vec<Event>> {
        Ok(Vec::new())
    }
}

impl Place {
    /// The feed says nothing when the root is moved or its access changes
    /// (`a_root_that_moves_is_not_reported_but_its_handle_knows_the_new_path`,
    /// `a_change_of_access_is_a_modified_folder_but_not_for_the_root`), so it is asked.
    /// If the root is deleted the feed ends, and this then says why
    /// (`a_root_that_is_deleted_ends_the_read_with_an_error`). Any error but "gone" says
    /// nothing about the root.
    pub fn look(&mut self) -> io::Result<Option<Event>> {
        match path_of(&self.folder) {
            Ok(path) if path == self.root => {}
            Ok(_) => return Err(io::ErrorKind::NotFound.into()),
            // A folder that was deleted may have no path to give.
            Err(e) => {
                return Err(fs::symlink_metadata(&self.root)
                    .err()
                    .filter(is_gone)
                    .unwrap_or(e));
            }
        }
        let listable = Self::is_listable(fs::read_dir(&self.root))?;
        let changed = std::mem::replace(&mut self.listable, listable) != listable;
        Ok(changed.then(|| Event::Name(PathBuf::new(), Change::Unsure)))
    }

    /// Whether the root can be listed, by what came of asking. Why not is found and kept by the
    /// listing that follows a change. An error that says nothing about it is no change: the
    /// whole tree would be listed for it.
    pub fn is_listable<T>(asked: io::Result<T>) -> io::Result<bool> {
        match asked {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied || is_gone(&e) => Ok(false),
            Err(e) => Err(e),
        }
    }
}

/// Whether what is at `path` has exactly that name. Windows also finds it by its short
/// name and in any other case, so after a rename from `a` to `A` there still seems to
/// be an `a` (`names_have_the_case_that_is_on_the_disk`,
/// `the_path_of_an_open_file_is_spelled_as_on_the_disk`).
pub fn is_spelled_so(path: &Path) -> io::Result<bool> {
    match open_to_ask(path).and_then(|file| path_of(&file)) {
        Ok(real) => Ok(real.file_name() == path.file_name()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(e),
        // It cannot be opened even to ask. Its folder may still name it
        // (`a_file_that_cannot_be_opened_even_to_ask_is_named_by_its_folder`).
        Err(e) => {
            for item in fs::read_dir(path.parent().ok_or(e)?)? {
                if Some(item?.file_name().as_os_str()) == path.file_name() {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    }
}

/// Whether a name has the form of the short names that Windows makes: eight units and
/// an extension of three, with `~` and a number at the end of the first part
/// (`a_short_name_made_by_the_system_has_a_tilde_and_a_number`). One set by hand can look
/// different (`a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set`), and is
/// not recognised: a change made through it is missed, and nothing says so.
fn may_be_short(name: &OsStr) -> bool {
    let units: Vec<u16> = name.encode_wide().collect();
    let mut parts = units.split(|unit| *unit == u16::from(b'.'));
    let (first, extension) = (parts.next().unwrap_or(&[]), parts.next().unwrap_or(&[]));
    let is_digit = |unit: &u16| (u16::from(b'0')..=u16::from(b'9')).contains(unit);
    let digits = first.iter().rev().take_while(|unit| is_digit(unit)).count();
    let before = first[..first.len() - digits].last();
    first.len() <= 8
        && extension.len() <= 3
        && parts.next().is_none()
        && digits > 0
        && before == Some(&u16::from(b'~'))
}

impl Reader {
    /// Waits for changes. An empty batch means that some were lost, also when a single
    /// one was too long (`a_change_that_does_not_fit_the_waiting_read_is_an_overflow`).
    pub fn next(&mut self) -> io::Result<Vec<u8>> {
        let begun = self.begun.take();
        let read = self.changes.read(ROOM, begun.clone());
        if let (Err(e), Some(begun)) = (&read, begun) {
            let same = e.raw_os_error().map(io::Error::from_raw_os_error);
            // Dropped: heard only if the read never began; the error itself is returned.
            let _ = begun.send(Err(same.unwrap_or_else(|| e.kind().into())));
        }
        read
    }
}

/// One `FILE_NOTIFY_INFORMATION`: the distance to the next one, the action and the
/// length of the name, four bytes each, then the name in 16-bit units, as they are on
/// the disk (`odd_names_are_reported_unchanged`).
struct Record {
    action: u32,
    name: OsString,
}

impl Record {
    /// Takes the first record off `batch`. Bytes that do not fit are an error.
    fn take(batch: &mut &[u8]) -> io::Result<Self> {
        Self::split(batch).ok_or_else(|| io::Error::other("Windows gave a broken record"))
    }

    fn split(batch: &mut &[u8]) -> Option<Self> {
        let (head, after) = batch.split_at_checked(HEAD)?;
        // Dropped: nothing. Four bytes always fit.
        let number = |at: usize| Some(u32::from_ne_bytes(head.get(at..at + 4)?.try_into().ok()?));
        // Dropped: why it does not fit. `take` returns an error for it.
        let next = usize::try_from(number(0)?).ok()?;
        // Dropped: the same.
        let length = usize::try_from(number(8)?).ok()?;
        let (name, _) = after.split_at_checked(length)?;
        if length == 0 || length % 2 != 0 {
            return None;
        }
        // The last record has no next one and ends with its name.
        let end = if next == 0 { HEAD + length } else { next };
        if end < HEAD + length {
            return None;
        }
        let rest = batch.get(end..)?;
        // A next one that is not there.
        if next != 0 && rest.is_empty() {
            return None;
        }
        *batch = rest;
        let units = name
            .as_chunks()
            .0
            .iter()
            .map(|unit| u16::from_ne_bytes(*unit));
        Some(Record {
            action: number(4)?,
            name: OsString::from_wide(&units.collect::<Vec<_>>()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::denied::Denied;

    fn record(next: u32, action: u32, name: &str) -> Vec<u8> {
        let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_ne_bytes).collect();
        let length = u32::try_from(units.len()).unwrap_or(0);
        let numbers = [next, action, length].map(u32::to_ne_bytes);
        [numbers.concat(), units].concat()
    }

    #[test]
    fn a_broken_record_is_an_error_and_never_skipped() {
        let mut whole = record(20, FILE_ACTION_ADDED, "abc");
        whole.extend([0, 0]);
        whole.extend(record(0, FILE_ACTION_REMOVED, "d"));
        for length in (1..20).chain([20]) {
            assert!(Record::take(&mut &whole[..length]).is_err(), "{length}");
        }
        for (next, name) in [(16, "abc"), (4, "a"), (400, "a"), (0, "")] {
            let broken = record(next, FILE_ACTION_ADDED, name);
            assert!(
                Record::take(&mut broken.as_slice()).is_err(),
                "{next} {name}"
            );
        }
        let mut batch = whole.as_slice();
        for expected in [(FILE_ACTION_ADDED, "abc"), (FILE_ACTION_REMOVED, "d")] {
            let record = Record::take(&mut batch).ok();
            let record = record.map(|r| (r.action, r.name));
            assert_eq!(record, Some((expected.0, expected.1.into())));
        }
        assert!(batch.is_empty());
    }

    #[test]
    fn only_names_of_the_short_form_are_taken_for_short_names() {
        for short in ["ALONGF~1.TEX", "a~1", "AB12C3~1", "ALONG~12.T", "~1"] {
            assert!(may_be_short(short.as_ref()), "{short}");
        }
        for not in [
            "file~",
            "~$doc.docx",
            "a~b",
            "toolong~1",
            "a~1.text",
            "a~1.b.c",
            "a1",
            "",
        ] {
            assert!(!may_be_short(not.as_ref()), "{not}");
        }
    }

    /// Only the last part of a path may be missing: a change below a part that is not
    /// found can be in a folder that is still there under its long name.
    #[test]
    fn a_short_name_that_is_gone_touches_its_folder() -> Result<(), Box<dyn std::error::Error>> {
        let name = format!("kojast-short-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        fs::create_dir_all(root.join("d").join("shut~1"))?;
        let root = fs::canonicalize(root)?;
        let (feed, ..) = Feed::open(&root)?;
        let shut = Denied::rights(root.join("d").join("shut~1"), "F")?;
        let mut wrong = Vec::new();
        for (name, change, folder, expected) in [
            ("x~1", Change::Appeared, "", Change::Touched),
            ("x~1", Change::Vanished, "", Change::Touched),
            (r"d\x~1", Change::Edited, "d", Change::Touched),
            (r"x~1\f", Change::Appeared, "", Change::Unsure),
            (r"d\A~1\b\c", Change::Edited, "d", Change::Unsure),
        ] {
            let event = feed.event(name.as_ref(), change);
            if event != Event::Name(folder.into(), expected) {
                wrong.push((name, event));
            }
        }
        let is_shut = feed.real_name(Path::new(r"d\shut~1")).is_err();
        let event = feed.event(r"d\shut~1".as_ref(), Change::Edited);
        drop(shut);
        fs::remove_dir_all(&root)?;
        assert!(wrong.is_empty(), "{wrong:?}");
        assert!(is_shut, "it can be asked");
        assert_eq!(event, Event::Name("d".into(), Change::Unsure));
        Ok(())
    }

    /// Not a folder, so the system refuses the first read. The reason must come out
    /// where the start of the feed is waited for, and the wait must end.
    #[test]
    fn a_feed_that_cannot_begin_says_why() -> Result<(), Box<dyn std::error::Error>> {
        let root = fs::canonicalize(std::env::current_exe()?)?;
        let (mut feed, mut reader, _) = Feed::open(&root)?;
        let read = std::thread::spawn(move || reader.next().map_err(|e| e.raw_os_error()));
        let watched = feed.watch(Path::new("")).map_err(|e| e.raw_os_error());
        let read = read.join().map_err(|_| "the reader panicked")?;
        assert!(matches!(watched, Err(Some(_))), "{watched:?}");
        assert_eq!(read.err(), watched.err());
        Ok(())
    }

    /// The start-up of `watch.rs`: the scan begins when `watch` has returned, so any
    /// change after that must come through the feed.
    #[test]
    fn a_change_right_after_watch_has_returned_is_seen() -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("kojast-feed-{}", std::process::id()));
        fs::create_dir(&root)?;
        let mut missed = 0;
        for n in 0..100 {
            let (mut feed, mut reader, _) = Feed::open(&fs::canonicalize(&root)?)?;
            let (send, batches) = channel();
            std::thread::spawn(move || send.send(reader.next().is_ok()));
            feed.watch(Path::new(""))?;
            fs::create_dir(root.join(n.to_string()))?;
            let limit = std::time::Duration::from_secs(5);
            missed += usize::from(batches.recv_timeout(limit) != Ok(true));
            if missed > 0 {
                break;
            }
        }
        fs::remove_dir_all(&root)?;
        assert_eq!(missed, 0);
        Ok(())
    }

    /// A real session, recorded by `cargo xtask churn --record`; its `manifest.txt`
    /// says how. The parser must take it apart without a remainder and find the
    /// marker last.
    #[test]
    fn a_recorded_session_is_read_to_its_last_byte() -> Result<(), Box<dyn std::error::Error>> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/windows");
        let feed = folder.join("feed.bin");
        let bytes = fs::read(&feed)?;
        let manifest = fs::read_to_string(folder.join("manifest.txt"))?;
        let hash = std::process::Command::new("certutil")
            .arg("-hashfile")
            .arg(&feed)
            .arg("SHA256")
            .output()?;
        let hash = String::from_utf8_lossy(&hash.stdout).into_owned();
        let hash = hash.lines().nth(1).ok_or("no hash")?;
        assert_eq!(hash.len(), 64);
        assert!(manifest.contains(hash), "feed.bin is not the recorded one");

        let mut batch = bytes.as_slice();
        let mut records = Vec::new();
        while !batch.is_empty() {
            records.push(Record::take(&mut batch)?);
        }
        assert!(records.len() > 200);
        for action in [
            FILE_ACTION_ADDED,
            FILE_ACTION_REMOVED,
            FILE_ACTION_MODIFIED,
            FILE_ACTION_RENAMED_OLD_NAME,
            FILE_ACTION_RENAMED_NEW_NAME,
        ] {
            assert!(records.iter().any(|r| r.action == action), "{action}");
        }
        assert!(records.iter().all(|r| (1..=5).contains(&r.action)));
        let added = |r: &&Record| r.action == FILE_ACTION_ADDED;
        let last = records.iter().rev().find(added).ok_or("no added")?;
        assert_eq!(last.name, ".kojast-sync-1");
        Ok(())
    }
}
