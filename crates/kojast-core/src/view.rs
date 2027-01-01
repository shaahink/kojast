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

use std::ffi::OsStr;

use serde::{Deserialize, Serialize};

/// What a search leaves out of its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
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

/// As the system compares names; see [`TIDY`].
pub(crate) fn ends_with(text: &OsStr, end: &str) -> bool {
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
