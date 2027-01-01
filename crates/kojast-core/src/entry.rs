//! What the index knows of one path, and what is said of one that could not be read.

use std::path::PathBuf;

use serde::{Deserialize, Serialize, Serializer};

use crate::exact_path;

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Kind {
    /// A regular file.
    File,
    /// A folder.
    Folder,
    /// A symbolic link or Windows junction. Never followed.
    Link,
    /// A pipe, socket or device.
    Other,
}

impl Kind {
    /// Its word in an answer and in a saved index. Every kind has to be given one here: only
    /// in this crate does the compiler see that none is missing.
    pub fn word(self) -> &'static str {
        match self {
            Kind::File => "file",
            Kind::Folder => "folder",
            Kind::Link => "link",
            Kind::Other => "other",
        }
    }
}

impl Serialize for Kind {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_str(self.word())
    }
}

/// What the index knows about one path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Entry {
    /// What it is.
    pub kind: Kind,
    /// Length in bytes. Files only: other kinds report values that differ by system.
    pub size: Option<u64>,
    /// Modified time in whole seconds since 1970 UTC, rounded down.
    pub modified: i64,
}

impl Entry {
    /// An entry with what is known of every one.
    pub fn new(kind: Kind, size: Option<u64>, modified: i64) -> Self {
        Entry {
            kind,
            size,
            modified,
        }
    }
}

/// One entry with its path, as saved in the index file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Row {
    /// Path relative to the root.
    #[serde(with = "exact_path")]
    pub path: PathBuf,
    /// What the index knows about it.
    #[serde(flatten)]
    pub entry: Entry,
}

impl Row {
    /// The row of `entry`, at `path` below the root.
    pub fn new(path: PathBuf, entry: Entry) -> Self {
        Row { path, entry }
    }
}

/// A path the walk could not read, and the system's reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Problem {
    /// Path relative to the root; empty for the root itself.
    #[serde(with = "exact_path")]
    pub path: PathBuf,
    /// The system's message.
    pub error: String,
}

impl Problem {
    /// The `error` of the system at `path` below the root.
    pub fn new(path: PathBuf, error: String) -> Self {
        Problem { path, error }
    }
}
