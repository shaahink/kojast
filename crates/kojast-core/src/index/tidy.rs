//! What the view `tidy` hides, worked out over the map. The rules are in `view.rs`.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsStr;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use super::map::ask;
use crate::view::Rule::{File, Folder, FolderBeside, FolderHolding};
use crate::view::{Rule, TIDY, ends_with};
use crate::{Entry, Kind, Stop, Stopped};

/// Finds what [`View::Tidy`] hides during one pass over all entries.
///
/// Everything below a folder follows it in the map in one run, so a hidden folder is
/// remembered until its run ends, and only folders outside such runs are judged.
pub struct Tidy<'a> {
    entries: &'a BTreeMap<PathBuf, Entry>,
    /// The folders to which a [`FolderHolding`] rule applies.
    holders: HashSet<&'a Path>,
    /// Whether the pass is in a hidden folder,
    is_within: bool,
    /// and the first entry after that folder, if there is one.
    until: Option<&'a Path>,
}

impl<'a> Tidy<'a> {
    /// Looks through the entries once for the files that mark the folder they are in:
    /// such a file comes after some of what it hides.
    pub fn new(entries: &'a BTreeMap<PathBuf, Entry>, stop: &Stop) -> Result<Self, Stopped> {
        let mut holders = HashSet::new();
        for (at, (path, entry)) in entries.iter().enumerate() {
            ask(stop, at)?;
            let marks = |rule: &Rule| match rule {
                // The end of the path first, because taking a path apart costs more.
                FolderHolding(file) => {
                    ends_with(path.as_os_str(), file) && is_named(path.file_name(), file)
                }
                _ => false,
            };
            if entry.kind == Kind::File && TIDY.iter().any(marks) {
                holders.extend(path.parent());
            }
        }
        Ok(Tidy {
            entries,
            holders,
            is_within: false,
            until: None,
        })
    }

    /// Whether this entry is a hidden folder or is in one. To be asked about every entry
    /// in the order of the map, whether it matches or not.
    pub fn next_is_in_hidden_folder(&mut self, path: &'a Path, entry: &Entry) -> bool {
        if self.is_within {
            // The same path of the same map, so its place in memory says enough.
            if !self.until.is_some_and(|end| std::ptr::eq(end, path)) {
                return true;
            }
            self.is_within = false;
        }
        if entry.kind == Kind::Folder && self.hides_folder(path) {
            self.is_within = true;
            self.until = self.after(path).next().map(|(path, _)| path.as_path());
        }
        self.is_within
    }

    /// Whether this entry is a hidden file, wherever it is.
    pub fn hides_file(path: &Path, entry: &Entry) -> bool {
        let hides = |rule: &Rule| matches!(rule, File(name) if is_named(path.file_name(), name));
        entry.kind == Kind::File && TIDY.iter().any(hides)
    }

    fn hides_folder(&self, path: &Path) -> bool {
        let name = path.file_name();
        TIDY.iter().any(|rule| match rule {
            File(_) => false,
            Folder(folder) => is_named(name, folder),
            FolderBeside(folder, files) => is_named(name, folder) && self.is_beside(path, files),
            FolderHolding(_) => self.holders.contains(path),
        })
    }

    /// Whether one of `files` is in the folder that `path` is in. Goes over the names
    /// there, since neither a `*` nor a name in another case can be looked up.
    fn is_beside(&self, path: &Path, files: &[&str]) -> bool {
        let Some(folder) = path.parent() else {
            return false;
        };
        let after_folder = (Bound::Excluded(folder), Bound::Unbounded);
        let mut rest = self.entries.range::<Path, _>(after_folder);
        while let Some((path, entry)) = rest.next() {
            if !path.starts_with(folder) {
                return false;
            }
            let wanted = |file: &&str| match file.strip_prefix('*') {
                Some(end) => path.file_name().is_some_and(|name| ends_with(name, end)),
                None => is_named(path.file_name(), file),
            };
            if entry.kind == Kind::File && files.iter().any(wanted) {
                return true;
            }
            if entry.kind == Kind::Folder {
                rest = self.after(path); // Past all that is in it.
            }
        }
        false
    }

    /// The entries after `folder` and everything below it. No name comes between a name
    /// and the same name with a NUL at its end, and no name on a disk has a NUL in it.
    fn after(&self, folder: &Path) -> std::collections::btree_map::Range<'a, PathBuf, Entry> {
        let mut next = folder.as_os_str().to_os_string();
        next.push("\0");
        let from = Bound::Included(Path::new(&next));
        self.entries.range::<Path, _>((from, Bound::Unbounded))
    }
}

fn is_named(name: Option<&OsStr>, wanted: &str) -> bool {
    name.is_some_and(|name| name.len() == wanted.len() && ends_with(name, wanted))
}
