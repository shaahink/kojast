//! The parallel walk: lists every folder under a root once and records what it
//! could not read. It does not follow links and does not watch for changes; what
//! `engine.rs` needs, one folder at a time and each with its point, is in `lister.rs`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use kojast_core::live::Look;

use crate::lister::with_stand_ins;
use crate::{Entry, Error, Index, Kind, Problem, Row, SavedIndex};

const THREADS: usize = 8;

/// What one thread found, or what one folder held.
#[derive(Default)]
struct Found {
    entries: Vec<(PathBuf, Entry)>,
    refused: Vec<Problem>,
    failed: Vec<Problem>,
    /// Folders that were there when the folder above them was listed, and then were not.
    gone: BTreeSet<PathBuf>,
}

impl Found {
    /// What the listing of `folder` says of its names. If it has one twice, the last counts.
    fn of(folder: &Path, names: Vec<(OsString, Look)>) -> Self {
        let mut found = Found::default();
        for (name, look) in BTreeMap::from_iter(with_stand_ins(names)) {
            found.add(folder.join(name), look);
        }
        found
    }

    /// The folders among the entries, which are to be listed next.
    fn folders(&self) -> Vec<PathBuf> {
        let folders = self.entries.iter().filter(|(_, e)| e.kind == Kind::Folder);
        folders.map(|(path, _)| path.clone()).collect()
    }

    fn append(&mut self, mut other: Found) {
        self.entries.append(&mut other.entries);
        self.refused.append(&mut other.refused);
        self.failed.append(&mut other.failed);
        self.gone.append(&mut other.gone);
    }

    fn add(&mut self, path: PathBuf, look: Look) {
        match look {
            Look::Entry(entry) => self.entries.push((path, entry)),
            Look::Nothing => {}
            Look::Unreadable(error) | Look::Failed(error) => {
                self.failed.push(Problem { path, error })
            }
        }
    }
}

/// Indexes everything under `root`, as the user running this.
///
/// A folder that cannot be listed, or an entry that cannot be read, is recorded
/// in the index. What went away during the walk is not there, and no problem: `kojast
/// watch` sees it the same way. It is an error only if `root` is not a folder that can be
/// reached, or goes away itself, or the walk itself could not run.
pub fn walk(root: &Path) -> Result<SavedIndex, Error> {
    let taken_at = unix_seconds(SystemTime::now())?;
    let shown_root = std::path::absolute(root).map_err(|e| Error::io("resolve", root, e))?;
    let disk_root = folder_on_disk(root)?;

    let mut all = Found::default();
    list_below(&disk_root, vec![PathBuf::new()], &mut all)?;

    #[cfg(feature = "deliberate-fault-drops-every-hundredth-entry")]
    drop_every_hundredth(&mut all.entries);

    all.refused.sort_by(|a, b| a.path.cmp(&b.path));
    all.failed.sort_by(|a, b| a.path.cmp(&b.path));
    let entries = Index::from_rows(in_path_order(all.entries))?;
    Ok(SavedIndex {
        root: shown_root,
        taken_at,
        refused: all.refused,
        failed: all.failed,
        entries,
    })
}

/// The same entries in path order, if those of a folder are side by side and in order, as
/// [`Found::of`] leaves them: then the listings are only put into each other. To sort all
/// paths took a third of `kojast index` for 684,000 entries. What has no place among them
/// comes last, for [`Index::from_rows`] to judge.
fn in_path_order(mut entries: Vec<(PathBuf, Entry)>) -> Vec<Row> {
    let mut rows = Vec::with_capacity(entries.len());
    let mut listings = HashMap::new();
    for listing in entries.chunk_by_mut(|a, b| a.0.parent() == b.0.parent()) {
        let folder = listing.first().and_then(|(path, _)| path.parent());
        let folder = folder.unwrap_or(Path::new("")).to_path_buf();
        listings.insert(folder, listing.iter_mut());
    }
    let mut open = Vec::from_iter(listings.remove(Path::new("")));
    while let Some(listing) = open.last_mut() {
        let Some((path, entry)) = listing.next() else {
            open.pop();
            continue;
        };
        if entry.kind == Kind::Folder {
            open.extend(listings.remove(path));
        }
        rows.push(Row {
            path: std::mem::take(path),
            entry: *entry,
        });
    }
    // A path that was taken above is empty now. No entry has an empty path of its own: each
    // is a folder's path and a name.
    let left = entries
        .into_iter()
        .filter(|(path, _)| !path.as_os_str().is_empty());
    rows.extend(left.map(|(path, entry)| Row { path, entry }));
    rows
}

/// The full path of `root`, which must be a folder, in the form to read it by.
pub fn folder_on_disk(root: &Path) -> Result<PathBuf, Error> {
    // On Windows this is the `\\?\` form, which takes names literally. Without it
    // a folder named "x." would be listed as "x"
    // (`a_dot_at_the_end_of_a_name_counts_only_in_the_long_form`).
    let disk_root = fs::canonicalize(root).map_err(|e| Error::io("open", root, e))?;
    let meta = fs::metadata(&disk_root).map_err(|e| Error::io("open", root, e))?;
    if !meta.is_dir() {
        let why = io::Error::from(io::ErrorKind::NotADirectory);
        return Err(Error::io("index", root, why));
    }
    Ok(disk_root)
}

/// Lists the folders of `level`, which are known already, and everything below them.
fn list_below(root: &Path, mut level: Vec<PathBuf>, all: &mut Found) -> Result<(), Error> {
    // One level of folders at a time, so threads share nothing but a counter.
    while !level.is_empty() {
        let found = list_level(root, &level)?;
        level = found.folders();
        all.append(found);
    }
    if all.gone.is_empty() {
        return Ok(());
    }
    // Perhaps the root itself, and all that was still to be listed with it.
    folder_on_disk(root)?;
    if all.gone.contains(Path::new("")) {
        let gone = io::Error::from(io::ErrorKind::NotFound);
        return Err(Error::io("list", root, gone));
    }
    all.entries.retain(|(path, _)| !all.gone.contains(path));
    Ok(())
}

/// The deliberate fault described in `Cargo.toml`: of the entries that are no folders
/// exactly one in a hundred, by path order, is lost and nothing in the index admits it. A
/// folder that is lost would be an error, because of what is in it.
#[cfg(feature = "deliberate-fault-drops-every-hundredth-entry")]
fn drop_every_hundredth(entries: &mut Vec<(PathBuf, Entry)>) {
    const _: () = assert!(
        option_env!("KOJAST_ALLOW_DELIBERATE_FAULT").is_some(),
        "this feature breaks Kojast on purpose; see crates/kojast/Cargo.toml"
    );
    eprintln!(
        "kojast: BUILT WITH A DELIBERATE FAULT: every hundredth entry that is no folder is dropped"
    );
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut count = 0;
    entries.retain(|(_, entry)| {
        count += usize::from(entry.kind != Kind::Folder);
        entry.kind == Kind::Folder || count % 100 != 0
    });
}

/// Lists all `folders`, shared out over the threads.
fn list_level(root: &Path, folders: &[PathBuf]) -> Result<Found, Error> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut found = Found::default();
        while let Some(folder) = folders.get(next.fetch_add(1, Ordering::Relaxed)) {
            match list_folder(root, folder) {
                Ok(listing) => found.append(listing),
                Err(e) if is_gone(&e) => found.gone.extend([folder.clone()]),
                Err(e) => {
                    let list = match e.kind() {
                        io::ErrorKind::PermissionDenied => &mut found.refused,
                        _ => &mut found.failed,
                    };
                    list.push(Problem {
                        path: folder.clone(),
                        error: e.to_string(),
                    });
                }
            }
        }
        found
    };
    thread::scope(|scope| {
        let mut threads = Vec::new();
        for _ in 0..THREADS.min(folders.len()) {
            let started = thread::Builder::new().spawn_scoped(scope, work);
            threads.push(started.map_err(|e| Error::Worker(e.to_string()))?);
        }
        let mut all = Found::default();
        for thread in threads {
            let found = thread.join();
            all.append(found.map_err(|_| Error::Worker("it panicked".into()))?);
        }
        Ok(all)
    })
}

/// The entries directly inside `folder`, hidden ones too
/// (`hidden_and_system_files_are_listed_like_any_other`). A folder that may not be listed
/// is an error and not an empty one (`a_folder_that_may_not_be_listed_says_permission_denied`).
/// All or nothing: if the listing breaks off
/// halfway nothing in the folder is an entry, and it is named with the error, as refused
/// only if that is a refusal by access (`docs/matches.md`, decision 7).
fn list_folder(root: &Path, folder: &Path) -> io::Result<Found> {
    let mut names = Vec::new();
    for item in fs::read_dir(root.join(folder))? {
        let item = item?;
        // Describes a link itself, not its target
        // (`a_link_to_a_folder_is_described_itself_and_not_followed`). On Windows it comes
        // from the listing, which is right for closed files
        // (`a_listing_has_the_final_size_and_time_of_a_closed_file`) and can be old for
        // others (`the_listing_of_an_open_file_is_old_until_the_file_is_asked`,
        // `a_write_through_one_hard_link_is_reported_under_that_name_only`).
        names.push((item.file_name(), seen(item.metadata())));
    }
    Ok(Found::of(folder, names))
}

/// The entry for something with this `meta`, which must not be that of a link's target.
/// A pipe or socket is none of the first three
/// (`a_socket_or_pipe_is_no_file_no_folder_and_no_link`).
fn entry_of(meta: &fs::Metadata) -> io::Result<Entry> {
    let kind = if meta.is_symlink() {
        Kind::Link
    } else if meta.is_dir() {
        Kind::Folder
    } else if meta.is_file() {
        Kind::File
    } else {
        Kind::Other
    };
    Ok(Entry {
        kind,
        size: (kind == Kind::File).then_some(meta.len()),
        modified: unix_seconds(meta.modified()?).map_err(io::Error::other)?,
    })
}

/// What is at `path` now.
pub fn look(path: &Path) -> Look {
    seen(fs::symlink_metadata(path))
}

/// That nothing is there is an answer and not a problem: by the time an event or a name
/// is followed up, the file may have gone again.
pub fn seen(meta: io::Result<fs::Metadata>) -> Look {
    match meta.and_then(|meta| entry_of(&meta)) {
        Ok(entry) => Look::Entry(entry),
        Err(e) if is_gone(&e) => Look::Nothing,
        Err(e) => not_seen(&e),
    }
}

/// What an error says about the name whose details were asked for.
pub fn not_seen(error: &io::Error) -> Look {
    match error.kind() {
        io::ErrorKind::PermissionDenied => Look::Unreadable(error.to_string()),
        _ => Look::Failed(error.to_string()),
    }
}

/// The path is not there, or something on the way to it is no longer a folder
/// (`a_path_that_leads_nowhere_is_not_found_or_not_a_folder`). A network share that cannot be
/// reached now is not gone: see [`is_unreached`].
pub fn is_gone(error: &io::Error) -> bool {
    let kind = error.kind();
    !is_unreached(error) && matches!(kind, io::ErrorKind::NotFound | io::ErrorKind::NotADirectory)
}

/// A network share that cannot be reached now, though Rust gives it the kind of a name that is
/// not there (`a_share_that_cannot_be_reached_has_the_kind_of_a_name_that_is_not_there`):
/// Windows says 53 if the server does not answer, and 67 if it has no such share. Elsewhere
/// these numbers never have this kind.
pub fn is_unreached(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound && matches!(error.raw_os_error(), Some(53 | 67))
}

/// Whole seconds since 1970 UTC, rounded down, so half a second before 1970 is -1. Files
/// can have such times (`the_disk_keeps_times_before_1970_and_parts_of_a_second`).
pub fn unix_seconds(time: SystemTime) -> Result<i64, Error> {
    let (seconds, before_1970) = match time.duration_since(UNIX_EPOCH) {
        Ok(after) => (after.as_secs(), false),
        Err(e) => {
            let before = e.duration();
            let part = u64::from(before.subsec_nanos() > 0);
            (before.as_secs().saturating_add(part), true)
        }
    };
    let seconds = i64::try_from(seconds).map_err(|_| Error::Time)?;
    Ok(if before_1970 { -seconds } else { seconds })
}

/// What goes away between two steps of the walk. Each step is given a disk on which that
/// has happened already, so nothing has to happen in time.
#[cfg(test)]
mod tests {
    use std::path::Component;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A path in the temp folder where nothing is.
    fn nowhere(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("kojast-walk-{name}-{}", std::process::id()))
    }

    /// Neither says anything about the folder.
    #[test]
    fn a_network_share_that_cannot_be_reached_is_not_gone() {
        for code in [53, 67] {
            let error = io::Error::from_raw_os_error(code);
            assert!(!is_gone(&error), "{error}");
        }
        assert!(
            is_gone(&io::Error::from_raw_os_error(2)),
            "not found, on every system"
        );
    }

    #[test]
    fn a_folder_that_vanished_before_it_was_listed_is_gone() -> TestResult {
        let root = nowhere("folder");
        fs::create_dir(&root)?;
        let folder = Entry {
            kind: Kind::Folder,
            size: None,
            modified: 0,
        };
        let mut all = Found::default();
        all.entries.push(("kept".into(), folder));
        all.entries.push(("gone".into(), folder));
        fs::create_dir(root.join("kept"))?;
        let listed = list_below(&root, vec!["kept".into(), "gone".into()], &mut all);
        fs::remove_dir_all(&root)?;
        listed?;
        assert!(all.refused.is_empty(), "{:?}", all.refused);
        let paths: Vec<_> = all.entries.iter().map(|(path, _)| path).collect();
        assert_eq!(paths, [Path::new("kept")]);
        Ok(())
    }

    /// A listing that is read while names change can have one twice. The last counts, as for
    /// the engine.
    #[test]
    fn a_doubled_name_counts_once_and_a_doubled_folder_is_walked_once() {
        let entry = |kind| {
            Look::Entry(Entry {
                kind,
                size: None,
                modified: 0,
            })
        };
        let (file, folder) = (entry(Kind::File), entry(Kind::Folder));
        let of = |looks: &[&Look]| {
            let names = looks.iter().map(|look| ("d".into(), (*look).clone()));
            Found::of(Path::new("in"), names.collect())
        };
        let path = Path::new("in").join("d");
        assert_eq!(
            of(&[&folder, &folder]).folders(),
            std::slice::from_ref(&path)
        );
        let found = of(&[&folder, &file]);
        assert_eq!((found.entries.len(), found.folders().len()), (1, 0));
        // Gone since, and a refusal that has passed.
        let denied = Look::Unreadable("no".into());
        assert_eq!(of(&[&file, &Look::Nothing]).entries, []);
        let found = of(&[&file, &denied]);
        assert_eq!((found.entries.len(), found.failed.len()), (0, 1));
        let found = of(&[&denied, &file]);
        assert_eq!((found.entries.len(), found.failed.len()), (1, 0));
    }

    /// As a disk that another system wrote can list them. `kojast index` ended with an error.
    #[test]
    fn a_name_that_is_not_one_here_is_failed_and_the_rest_is_indexed() -> TestResult {
        let entry = |kind| Entry {
            kind,
            size: None,
            modified: 0,
        };
        let names = [
            ("a:b", Kind::File),
            (r"a\b", Kind::File),
            ("c:x", Kind::Folder),
            ("a/b", Kind::File),
            ("..", Kind::Folder),
            ("kept", Kind::Folder),
        ];
        // The system says itself which they are: on Linux the first three are like any other.
        let is_one = |name: &str| {
            let mut parts = Path::new(name).components();
            parts.next() == Some(Component::Normal(name.as_ref())) && parts.next().is_none()
        };
        let right = Vec::from_iter(names.iter().filter(|(name, _)| is_one(name)));
        let failed = names.len() - right.len();
        assert!(failed >= 2 && right.contains(&&("kept", Kind::Folder)));
        let folders = right.iter().filter(|(_, kind)| *kind == Kind::Folder);
        let folders = Vec::from_iter(folders.map(|(name, _)| Path::new("in").join(name)));
        let names = names.map(|(name, kind)| (OsString::from(name), Look::Entry(entry(kind))));
        let mut found = Found::of(Path::new("in"), names.to_vec());
        assert_eq!(found.folders(), folders);
        assert_eq!(found.failed.len(), failed, "{:?}", found.failed);
        for problem in &found.failed {
            assert_eq!(problem.path.parent(), Some(Path::new("in")), "{problem:?}");
        }
        found.entries.push(("in".into(), entry(Kind::Folder)));
        let index = Index::from_rows(in_path_order(found.entries))?;
        assert_eq!(index.len(), 1 + names.len() - failed);
        Ok(())
    }

    /// The levels as the threads hand them over: folders in any order, each with its own
    /// entries side by side.
    #[test]
    fn listings_are_put_into_path_order_and_nothing_is_lost() {
        let kinds = [
            ("b", Kind::Folder),
            ("b.x", Kind::File),
            ("d", Kind::Folder),
            ("d/a", Kind::Folder),
            ("d/z", Kind::File),
            ("b/c", Kind::Folder),
            ("d/a/y", Kind::File),
            ("b/c/x", Kind::File),
        ];
        let entry = |kind| Entry {
            kind,
            size: None,
            modified: 0,
        };
        let entries = |more: &[(&str, Kind)]| {
            let all = kinds.iter().chain(more);
            Vec::from_iter(all.map(|(path, kind)| (PathBuf::from(path), entry(*kind))))
        };
        let sorted = |given| BTreeMap::from_iter(given).into_keys().collect::<Vec<_>>();
        let paths = |rows: Vec<Row>| Vec::from_iter(rows.into_iter().map(|row| row.path));
        assert_eq!(paths(in_path_order(entries(&[]))), sorted(entries(&[])));
        // Two runs of one folder, and one that nobody listed: a misfit must not vanish here.
        for more in [("b/c/y", Kind::File), ("no/x", Kind::File)] {
            let mut given = paths(in_path_order(entries(&[more])));
            given.sort();
            assert_eq!(given, sorted(entries(&[more])));
        }
    }

    #[test]
    fn an_entry_that_vanished_before_it_was_read_is_gone() {
        let mut found = Found::default();
        found.add("gone".into(), look(&nowhere("entry")));
        assert!(found.failed.is_empty(), "{:?}", found.failed);
        assert!(found.entries.is_empty());
        // What is there and cannot be read is still admitted.
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        found.add("shut".into(), seen(Err(denied)));
        assert_eq!(found.failed.len(), 1);
    }

    /// As for the engine (`only_a_refusal_by_access_is_a_refusal`). No system takes a path with
    /// a NUL in it, and that is neither a refusal nor a folder that has gone.
    #[test]
    fn a_folder_with_an_error_that_is_no_refusal_is_failed() -> TestResult {
        let found = list_level(&nowhere("error"), &["a\0b".into()])?;
        assert!(found.refused.is_empty(), "{:?}", found.refused);
        assert!(found.gone.is_empty(), "{:?}", found.gone);
        assert_eq!(found.failed.len(), 1);
        Ok(())
    }

    /// Also when it went later: then every folder still to be listed is gone with it, and
    /// an index without them must not look complete.
    #[test]
    fn a_root_that_vanished_during_the_walk_is_an_error() {
        for next in ["", "folder"] {
            let mut all = Found::default();
            let listed = list_below(&nowhere("root"), vec![next.into()], &mut all);
            assert!(listed.is_err(), "{next:?}: {:?}", all.refused);
        }
    }
}
