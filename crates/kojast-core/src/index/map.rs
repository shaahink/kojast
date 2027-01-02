//! The naive index: a sorted map from path to entry, and the search that looks at every
//! one. It is simple enough to be believed, so the blocks are checked against it
//! (`model.rs`). The product holds it in shadow mode only. The map and `tidy.rs` go there when
//! they leave the product (task W26d).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::ops::Bound;
use std::path::{Component, Path, PathBuf};

use super::Misfit;
use super::tidy::Tidy;
use crate::keys::{below, directly_in};
use crate::search::{lower, name_contains};
use crate::{Entry, Kind, Row, Sort, Stop, Stopped, View, Wanted};

/// After so many entries a search asks whether to give up: some ten thousand are looked at
/// in a millisecond.
const ASKED_EVERY: usize = 4096;

/// Every entry of one root, by its path. What each function does is said at the one of the
/// same name of [`Index`](super::Index).
#[derive(Clone, Default)]
pub struct Map {
    pub(crate) entries: BTreeMap<PathBuf, Entry>,
}

/// What a search found, in the order asked for.
pub struct Hits<'a> {
    pub total: usize,
    pub hidden: usize,
    pub rows: Vec<(&'a PathBuf, &'a Entry)>,
}

impl Map {
    pub fn from_rows(mut rows: Vec<Row>) -> Result<Self, Misfit> {
        rows.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        let mut last = None;
        // The folders that lead to the next row.
        let mut above: Vec<&Path> = Vec::new();
        for Row { path, entry } in &rows {
            if last.replace(path) == Some(path) {
                return Err(Misfit::Twice(path.clone()));
            }
            // The bytes first: nearly always they are the same, and to compare two paths part
            // by part costs several times as much.
            let is_of = |folder: &Path, above: &Path| {
                above.as_os_str() == folder.as_os_str() || above == folder
            };
            let folder = path.parent().filter(|_| path.file_name().is_some());
            let folder = folder.ok_or_else(|| Misfit::NoFolder(path.clone()))?;
            while above.pop_if(|above| !is_of(folder, above)).is_some() {}
            if above.is_empty() && !folder.as_os_str().is_empty() {
                return Err(Misfit::NoFolder(path.clone()));
            }
            if entry.kind == Kind::Folder {
                above.push(path);
            }
        }
        let entries = rows.into_iter().map(|row| (row.path, row.entry)).collect();
        Ok(Map { entries })
    }

    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        self.entries.iter().map(row)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn get(&self, path: &Path) -> Option<Entry> {
        self.entries.get(path).copied()
    }

    pub fn put(&mut self, path: &Path, entry: Entry) -> Result<Option<Entry>, Misfit> {
        let is_in_folder = || path.parent().is_some_and(|folder| self.is_folder(folder));
        if !self.entries.contains_key(path) && (path.file_name().is_none() || !is_in_folder()) {
            return Err(Misfit::NoFolder(path.to_path_buf()));
        }
        Ok(self.set(path, entry))
    }

    /// Puts in an entry that has its folder.
    fn set(&mut self, path: &Path, entry: Entry) -> Option<Entry> {
        let was = self.entries.insert(path.to_path_buf(), entry);
        if entry.kind != Kind::Folder && was.is_some_and(|was| was.kind == Kind::Folder) {
            self.clear_below(path);
        }
        was
    }

    pub fn remove(&mut self, path: &Path) {
        for path in below(&self.entries, path) {
            self.entries.remove(&path);
        }
    }

    pub fn clear_below(&mut self, folder: &Path) -> Vec<OsString> {
        let mut gone = Vec::new();
        for path in below(&self.entries, folder) {
            if path != folder {
                self.entries.remove(&path);
                if path.parent() == Some(folder) {
                    gone.extend(path.file_name().map(OsStr::to_os_string));
                }
            }
        }
        gone
    }

    pub fn set_children(
        &mut self,
        folder: &Path,
        listed: &BTreeMap<OsString, Entry>,
        touched: &BTreeSet<OsString>,
        failed: &BTreeSet<OsString>,
    ) -> Result<Vec<OsString>, Misfit> {
        let is_kept = |name: &OsStr| touched.contains(name) || failed.contains(name);
        let is_known = self.is_folder(folder);
        for name in listed.keys().filter(|name| !is_kept(name)) {
            if !is_known || !is_name(name) {
                return Err(Misfit::NoFolder(folder.join(name)));
            }
        }
        let mut gone = Vec::new();
        for path in directly_in(&self.entries, folder) {
            let Some(name) = path.file_name().filter(|name| !is_kept(name)) else {
                continue;
            };
            let is = |entry: &Entry| entry.kind == Kind::Folder;
            let now = listed.get(name);
            if now.is_none() || self.is_folder(&path) && !now.is_some_and(is) {
                gone.push(name.to_os_string());
            }
            if now.is_none() {
                self.remove(&path);
            }
        }
        for (name, entry) in listed.iter().filter(|(name, _)| !is_kept(name)) {
            self.set(&folder.join(name), *entry);
        }
        Ok(gone)
    }

    pub fn has_below(&self, folder: &Path) -> bool {
        let after = (Bound::Excluded(folder), Bound::Unbounded);
        let next = self.entries.range::<Path, _>(after).next();
        next.is_some_and(|(path, _)| path.starts_with(folder))
    }

    /// On the thread that asks: there are no shares.
    pub fn search(&self, what: &Wanted, stop: &Stop) -> Result<Hits<'_>, Stopped> {
        let mut tidy = match what.view {
            View::All => None,
            View::Tidy => Some(Tidy::new(&self.entries, stop)?),
        };
        let folder = what.below.as_ref().ok_or(Stopped::NotInIndex)?;
        let mut is_known = folder.is_empty();
        let (mut total, mut hidden, mut rows) = (0, 0, Vec::new());
        for (at, (path, entry)) in self.entries.iter().enumerate() {
            ask(stop, at)?;
            let tidy = tidy.as_mut();
            // Asked about every entry, and the rest about a match only.
            let is_hidden = tidy.map(|tidy| tidy.next_is_in_hidden_folder(path, entry));
            // The folder itself is not below itself.
            let mut names = path.iter().map(|name| lower(&name.to_string_lossy()));
            let leads_there = |name: &String| names.next().as_ref() == Some(name);
            if !folder.iter().all(leads_there) {
                continue;
            }
            if names.next().is_none() {
                is_known |= entry.kind == Kind::Folder;
                continue;
            }
            let is_of_kind = what.kind.is_none_or(|kind| kind == entry.kind);
            let can_be = is_of_kind && !what.nothing_fits;
            if !can_be || !name_contains(path, &what.words) || !ends_so(path, &what.endings) {
                continue;
            }
            if is_hidden.is_some_and(|is| is || Tidy::hides_file(path, entry)) {
                hidden += 1;
                continue;
            }
            total += 1;
            // In path order only what is sent is held.
            if what.sort == Sort::Size || rows.len() < what.most {
                rows.push((path, entry));
            }
        }
        if !is_known {
            return Err(Stopped::NotInIndex);
        }
        if what.sort == Sort::Size {
            // Stable, so ties keep the path order; "no size" is below every size.
            rows.sort_by_key(|(_, entry)| Reverse(entry.size));
            rows.truncate(what.most);
        }
        Ok(Hits {
            total,
            hidden,
            rows,
        })
    }

    /// The root is one, though it is no entry.
    fn is_folder(&self, path: &Path) -> bool {
        let is = |entry: Entry| entry.kind == Kind::Folder;
        path.as_os_str().is_empty() || self.get(path).is_some_and(is)
    }
}

pub fn row((path, entry): (&PathBuf, &Entry)) -> Row {
    Row {
        path: path.clone(),
        entry: *entry,
    }
}

/// Whether the name ends in one of `endings`, or may end in anything.
fn ends_so(path: &Path, endings: &[String]) -> bool {
    endings.is_empty()
        || path.file_name().is_some_and(|name| {
            let name = lower(&name.to_string_lossy());
            endings.iter().any(|ending| name.ends_with(ending))
        })
}

/// To be called for each entry that is looked at, with its number.
pub fn ask(stop: &Stop, at: usize) -> Result<(), Stopped> {
    if at.is_multiple_of(ASKED_EVERY) && stop() {
        return Err(Stopped::Asked);
    }
    Ok(())
}

/// Whether it is one name in a folder, and not a path.
fn is_name(name: &OsStr) -> bool {
    let mut parts = Path::new(name).components();
    parts.next() == Some(Component::Normal(name)) && parts.next().is_none()
}
