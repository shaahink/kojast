//! The Linux feed: inotify. One watch per folder, because a watch does not cover
//! what is below it (`a_watch_covers_one_folder_and_not_what_is_below_it`).
//!
//! Test names in comments are in `tests/inotify_facts.rs` and `tests/disk_facts.rs`.
//! Every one of them asserts, on the real system, the behaviour relied on where it is
//! named.

use std::collections::{BTreeSet, HashMap};
use std::ffi::OsStr;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustix::fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags};
use rustix::io::Errno;

use crate::Error;
use crate::live::{Change, Event};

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

/// Bytes in a record before its name (`a_read_gives_whole_events_or_none`).
const HEAD: usize = 16;

pub struct Feed {
    root: PathBuf,
    /// Which folder the root was when the feed was opened, see `check_root`.
    place: (u64, u64),
    queue: Arc<OwnedFd>,
    /// The paths each watch stands for. There can be two for a moment: a folder is
    /// found under its new path before the event that says it left the old one, and
    /// the system then gives the same watch again
    /// (`a_watch_follows_its_folder_and_a_second_watch_has_the_same_number`). An event
    /// is reported for both; a wrong one costs a look at the disk and nothing else.
    paths: HashMap<i32, BTreeSet<PathBuf>>,
    watches: HashMap<PathBuf, i32>,
}

pub struct Reader {
    queue: Arc<OwnedFd>,
}

impl Feed {
    pub fn open(root: &Path) -> Result<(Self, Reader), Error> {
        let failed = |e| Error::io("watch", root, e);
        let queue = inotify::init(CreateFlags::CLOEXEC);
        let queue = Arc::new(queue.map_err(|e| failed(e.into()))?);
        let reader = Reader {
            queue: Arc::clone(&queue),
        };
        let feed = Feed {
            root: root.to_path_buf(),
            place: place_of(root).map_err(failed)?,
            queue,
            paths: HashMap::new(),
            watches: HashMap::new(),
        };
        Ok((feed, reader))
    }

    /// The root is watched twice when `watch.rs` starts: before it says so, and again
    /// before the root is listed. A watch that is there already is kept
    /// (`a_second_watch_of_a_folder_keeps_the_events_that_wait`), because ending it would
    /// drop what has happened in between, see `forget`.
    pub fn watch(&mut self, folder: &Path) -> io::Result<()> {
        let watch = inotify::add_watch(&self.queue, self.root.join(folder), MASK);
        // Dropped: nothing. The error is returned below, after the old watch has ended.
        if watch.ok() != self.watches.get(folder).copied() {
            self.forget(folder)?; // It was for another folder, or there is none now.
        }
        let watch = watch?;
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

    /// The root is watched like any folder and reports what happens to itself, see
    /// `next_events`. But nothing is reported when a folder above it is moved
    /// (`a_folder_whose_parent_was_moved_says_nothing`), so whether its path still leads
    /// to it is asked (`a_folder_keeps_its_numbers_when_it_is_moved`).
    pub fn check_root(&mut self) -> io::Result<Option<Event>> {
        if place_of(&self.root)? != self.place {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(None)
    }

    pub fn next_events(&mut self, batch: &mut &[u8]) -> io::Result<Vec<Event>> {
        let record = Record::take(batch)?;
        let has = |flags: ReadFlags| record.mask.intersects(flags);
        // `an_overflow_is_one_event_after_the_last_one_kept_and_the_feed_recovers`
        if has(ReadFlags::QUEUE_OVERFLOW) {
            return Ok(vec![Event::Lost]);
        }
        if has(ReadFlags::IGNORED) {
            // Not ended by us, or it would have no paths any more. Normally the folder
            // was deleted and its parent says so too; the root has no parent.
            // Dropped: we ended this watch ourselves, so it has no paths and nothing to say.
            let paths = self.paths.remove(&record.watch).unwrap_or_default();
            for path in &paths {
                self.watches.remove(path);
            }
            let unsure = |path| Event::Name(path, Change::Unsure);
            return Ok(paths.into_iter().map(unsure).collect());
        }
        let Some(folders) = self.paths.get(&record.watch) else {
            return Ok(Vec::new()); // See `forget`.
        };
        if record.name.is_empty() {
            // About the watched folder itself. Its parent reports that too, except for
            // the root (`a_change_of_access_is_reported_by_the_parent_and_by_the_folder`,
            // `a_moved_folder_says_so_itself`).
            let root =
                folders.contains(Path::new("")) && has(ReadFlags::MOVE_SELF | ReadFlags::ATTRIB);
            let event = root.then(|| Event::Name(PathBuf::new(), Change::Unsure));
            return Ok(event.into_iter().collect());
        }
        // A rename is two events (`events_arrive_in_order_across_folders`), and its cookie
        // is not used: each name is looked at.
        let change = if has(ReadFlags::CREATE | ReadFlags::MOVED_TO) {
            Change::Appeared
        } else if has(ReadFlags::DELETE | ReadFlags::MOVED_FROM) {
            Change::Vanished
        } else if has(ReadFlags::ATTRIB) && has(ReadFlags::ISDIR) {
            Change::Unsure // It may be listable now, or no longer.
        } else {
            Change::Edited
        };
        let name = |folder: &PathBuf| Event::Name(folder.join(record.name), change);
        Ok(folders.iter().map(name).collect())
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
    /// (`a_read_gives_whole_events_or_none`).
    pub fn next(&mut self) -> io::Result<Vec<u8>> {
        let mut buffer = vec![0; 64 * 1024];
        loop {
            match rustix::io::read(&self.queue, &mut buffer) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(length) => {
                    buffer.truncate(length);
                    return Ok(buffer);
                }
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
