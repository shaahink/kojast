//! The naive index: a sorted map from path to entry, plus everything the walk
//! could not see. How it gets filled, saved and searched lives elsewhere.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::{Error, exact_path};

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

/// One entry with its path, as saved in the index file and given in answers.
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

/// Everything known about one root at one moment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Index {
    /// The folder that was indexed, as an absolute path.
    #[serde(with = "exact_path")]
    pub root: PathBuf,
    /// When the walk started, in seconds since 1970 UTC. Later changes may be missing.
    pub taken_at: i64,
    /// Folders that could not be listed, sorted. Each is also an entry (except
    /// the root), and nothing below it is.
    pub refused: Vec<Problem>,
    /// Names that were listed but whose details could not be read, sorted.
    /// They are not in `entries`.
    pub failed: Vec<Problem>,
    /// Every entry, by path relative to the root. The root is not an entry.
    #[serde(with = "rows")]
    pub entries: BTreeMap<PathBuf, Entry>,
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

/// The entry map as a JSON list of rows, because JSON keys must be Unicode.
mod rows {
    use super::{BTreeMap, Entry, PathBuf, Row};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(
        entries: &BTreeMap<PathBuf, Entry>,
        out: S,
    ) -> Result<S::Ok, S::Error> {
        out.collect_seq(entries.iter().map(|(path, entry)| Row {
            path: path.clone(),
            entry: *entry,
        }))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        input: D,
    ) -> Result<BTreeMap<PathBuf, Entry>, D::Error> {
        let mut entries = BTreeMap::new();
        for row in Vec::<Row>::deserialize(input)? {
            if entries.contains_key(&row.path) {
                return Err(D::Error::custom(format!("{:?} is listed twice", row.path)));
            }
            entries.insert(row.path, row.entry);
        }
        Ok(entries)
    }
}
