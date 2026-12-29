//! The parallel walk: lists every folder under a root once and records what it
//! could not read. It does not follow links and does not watch for changes; what
//! `watch.rs` needs, one folder at a time and each with its point, is in `lister.rs`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::SystemTime;

use crate::{Entry, Error, Index, Kind, Problem, unix_seconds};

const THREADS: usize = 8;

/// What one thread found, or what one folder held.
#[derive(Default)]
struct Found {
    entries: Vec<(PathBuf, Entry)>,
    refused: Vec<Problem>,
    failed: Vec<Problem>,
}

impl Found {
    fn append(&mut self, mut other: Found) {
        self.entries.append(&mut other.entries);
        self.refused.append(&mut other.refused);
        self.failed.append(&mut other.failed);
    }
}

/// Indexes everything under `root`, as the user running this.
///
/// A folder that cannot be listed, or an entry that cannot be read, is recorded
/// in the index. It is an error only if `root` is not a folder that can be reached,
/// or the walk itself could not run.
pub fn walk(root: &Path) -> Result<Index, Error> {
    let taken_at = unix_seconds(SystemTime::now())?;
    let shown_root = std::path::absolute(root).map_err(|e| Error::io("resolve", root, e))?;
    let disk_root = folder_on_disk(root)?;

    let mut all = Found::default();
    // One level of folders at a time, so threads share nothing but a counter.
    let mut level = vec![PathBuf::new()];
    while !level.is_empty() {
        let found = list_level(&disk_root, &level)?;
        let folders = found.entries.iter().filter(|(_, e)| e.kind == Kind::Folder);
        level = folders.map(|(path, _)| path.clone()).collect();
        all.append(found);
    }

    #[cfg(feature = "deliberate-fault-drops-every-hundredth-entry")]
    drop_every_hundredth(&mut all.entries);

    all.refused.sort_by(|a, b| a.path.cmp(&b.path));
    all.failed.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Index {
        root: shown_root,
        taken_at,
        refused: all.refused,
        failed: all.failed,
        entries: BTreeMap::from_iter(all.entries),
    })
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

/// The deliberate fault described in `Cargo.toml`: exactly one entry in a hundred,
/// by path order, is lost and nothing in the index admits it.
#[cfg(feature = "deliberate-fault-drops-every-hundredth-entry")]
fn drop_every_hundredth(entries: &mut Vec<(PathBuf, Entry)>) {
    const _: () = assert!(
        option_env!("KOJAST_ALLOW_DELIBERATE_FAULT").is_some(),
        "this feature breaks Kojast on purpose; see crates/kojast/Cargo.toml"
    );
    eprintln!("kojast: BUILT WITH A DELIBERATE FAULT: every hundredth entry is dropped");
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut count = 0;
    entries.retain(|_| {
        count += 1;
        count % 100 != 0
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
                Err(e) => found.refused.push(problem(folder, &e)),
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
/// halfway the folder counts as refused, and nothing below a refused folder is
/// an entry (`docs/matches.md`, decision 7).
fn list_folder(root: &Path, folder: &Path) -> io::Result<Found> {
    let mut found = Found::default();
    for item in fs::read_dir(root.join(folder))? {
        let item = item?;
        let path = folder.join(item.file_name());
        // Describes a link itself, not its target
        // (`a_link_to_a_folder_is_described_itself_and_not_followed`). On Windows it comes
        // from the listing, which is right for closed files
        // (`a_listing_has_the_final_size_and_time_of_a_closed_file`) and can be old for
        // others (`the_listing_of_an_open_file_is_old_until_the_file_is_asked`,
        // `a_write_through_one_hard_link_is_reported_under_that_name_only`).
        match item.metadata().and_then(|meta| entry_of(&meta)) {
            Ok(entry) => found.entries.push((path, entry)),
            Err(e) => found.failed.push(problem(&path, &e)),
        }
    }
    Ok(found)
}

/// The entry for something with this `meta`, which must not be that of a link's target.
/// A pipe or socket is none of the first three
/// (`a_socket_or_pipe_is_no_file_no_folder_and_no_link`).
pub fn entry_of(meta: &fs::Metadata) -> io::Result<Entry> {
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

fn problem(path: &Path, error: &io::Error) -> Problem {
    Problem {
        path: path.to_path_buf(),
        error: error.to_string(),
    }
}
