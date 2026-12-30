//! Which matches an answer shows. A view hides matches and counts them; the index
//! always holds everything.
//!
//! What a view hides is worked out during each search from the entries the index holds
//! at that moment. Nothing is read from the disk and nothing is kept for the next
//! search, so it follows every change. While the first scan is not finished, an entry
//! that a rule needs may still be missing, and more is shown than later.
//!
//! Left out on purpose: `.gitignore` and `.ignore` files, hidden and system attributes,
//! dot-files in general, and any setting.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsStr;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Entry, Kind};

/// What a search leaves out of its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    /// Nothing.
    All,
    /// What tools make and keep for themselves: histories, installed packages, build
    /// output, caches. A folder is hidden with everything below it, for what it is and
    /// never for what was asked.
    Tidy,
}

/// One thing that [`View::Tidy`] hides.
#[derive(Clone, Copy)]
pub(crate) enum Rule {
    /// A file of this name.
    File(&'static str),
    /// A folder of this name, wherever it is.
    Folder(&'static str),
    /// A folder of this name, if one of these files is beside it. `*` at the beginning
    /// stands for any text.
    FolderBeside(&'static str, &'static [&'static str]),
    /// A folder of any name with a file of this name directly in it.
    FolderHolding(&'static str),
}

use Rule::{File, Folder, FolderBeside, FolderHolding};

impl Rule {
    /// The name it goes by, or that of the file.
    pub fn name(self) -> &'static str {
        match self {
            File(name) | Folder(name) | FolderBeside(name, _) | FolderHolding(name) => name,
        }
    }
}

/// The projects whose build writes to `bin` and `obj`.
const DOTNET: &[&str] = &["*.csproj", "*.fsproj", "*.vbproj"];

/// All that [`View::Tidy`] hides. The names are compared exactly on Linux. On Windows,
/// where `Node_Modules` is the same folder as `node_modules`, the case of ASCII letters
/// does not count.
///
/// A name that is also an ordinary word needs a neighbour that shows what the folder is:
/// to hide a user's own folder is a worse mistake than to show a tool's. A link is not a
/// folder, and the root of the index is never hidden.
pub(crate) const TIDY: &[Rule] = &[
    // The history of a repository, as git stores it. By name: nobody else uses it.
    Folder(".git"),
    // Packages that npm and others install. By name: it is no ordinary word.
    Folder("node_modules"),
    // Python's compiled modules. By name, the same.
    Folder("__pycache__"),
    // The usual name of a Python environment in a project. By name, the same.
    Folder(".venv"),
    // What Cargo or Maven builds. An ordinary word, so only beside their project file;
    // elsewhere Cargo's own tag, the next rule but one, still tells.
    FolderBeside("target", &["Cargo.toml", "pom.xml"]),
    // What .NET builds. Ordinary words, so only beside a project file.
    FolderBeside("bin", DOTNET),
    FolderBeside("obj", DOTNET),
    // A cache that says so itself (https://bford.info/cachedir/): Cargo, pytest and
    // others write this file. Its content, a fixed signature, is not in the index.
    FolderHolding("CACHEDIR.TAG"),
    // Pictures and folder settings that Windows and macOS leave in folders. By name.
    File("Thumbs.db"),
    File(".DS_Store"),
];

/// Finds what [`View::Tidy`] hides during one pass over all entries.
///
/// Everything below a folder follows it in the map in one run, so a hidden folder is
/// remembered until its run ends, and only folders outside such runs are judged.
pub(crate) struct Tidy<'a> {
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
    pub fn new(entries: &'a BTreeMap<PathBuf, Entry>) -> Self {
        let mut holders = HashSet::new();
        for (path, entry) in entries {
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
        Tidy {
            entries,
            holders,
            is_within: false,
            until: None,
        }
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

/// As the system compares names; see [`TIDY`].
fn ends_with(text: &OsStr, end: &str) -> bool {
    let (text, end) = (text.as_encoded_bytes(), end.as_bytes());
    let Some(start) = text.len().checked_sub(end.len()) else {
        return false;
    };
    if cfg!(windows) {
        text[start..].eq_ignore_ascii_case(end)
    } else {
        &text[start..] == end
    }
}
