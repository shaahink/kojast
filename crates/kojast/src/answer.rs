//! Stub: always "complete" and always empty.

use std::path::PathBuf;

use serde::Serialize;

use crate::{Index, Problem, Row, exact_path};

/// The order of results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// By path, folder by folder.
    Path,
    /// Largest file first; entries without a size last; ties by path.
    Size,
}

/// Whether the index saw everything under its root.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Every folder was listed and every entry read.
    Complete,
    /// Something could not be read; `refused` and `failed` say what.
    Partial,
}

/// The reply to one search.
#[derive(Clone, Debug, Serialize)]
pub struct Answer {
    /// Whether anything may be missing.
    pub status: Status,
    /// The indexed folder; every other path is relative to it.
    #[serde(with = "exact_path")]
    pub root: PathBuf,
    /// When the index was taken, in seconds since 1970 UTC.
    pub taken_at: i64,
    /// Seconds since then. Negative if the clock has been set back.
    pub age_seconds: i64,
    /// Folders that could not be listed.
    pub refused: Vec<Problem>,
    /// Entries whose details could not be read.
    pub failed: Vec<Problem>,
    /// The matching entries, all of them.
    pub results: Vec<Row>,
}

/// Stub.
pub fn search(index: &Index, _query: &str, _sort: Sort, _now: i64) -> Answer {
    Answer {
        status: Status::Complete,
        root: index.root.clone(),
        taken_at: 0,
        age_seconds: 0,
        refused: Vec::new(),
        failed: Vec::new(),
        results: Vec::new(),
    }
}

impl Answer {
    /// Stub.
    pub fn to_text(&self, _sort: Sort) -> String {
        String::new()
    }
}
