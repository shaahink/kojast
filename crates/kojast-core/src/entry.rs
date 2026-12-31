//! What the index knows of one path, and what is said of one that could not be read.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::exact_path;

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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

/// What the index knows about one path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// What it is.
    pub kind: Kind,
    /// Length in bytes. Files only: other kinds report values that differ by system.
    pub size: Option<u64>,
    /// Modified time in whole seconds since 1970 UTC, rounded down.
    pub modified: i64,
}

/// One entry with its path, as saved in the index file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// Path relative to the root.
    #[serde(with = "exact_path")]
    pub path: PathBuf,
    /// What the index knows about it.
    #[serde(flatten)]
    pub entry: Entry,
}

/// A path the walk could not read, and the system's reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// Path relative to the root; empty for the root itself.
    #[serde(with = "exact_path")]
    pub path: PathBuf,
    /// The system's message.
    pub error: String,
}
