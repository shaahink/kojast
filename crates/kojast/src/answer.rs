//! Searching the index, and saying how far the answer can be trusted: whether
//! anything could not be read, and how old the index is.

use std::cmp::Reverse;
use std::path::{Path, PathBuf};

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

/// Finds every entry whose name (not its folder) contains `query`, ignoring case.
/// An empty query matches everything. `now` is in seconds since 1970 UTC.
///
/// Case is ignored letter by letter in any script; accents still count. A part of
/// a name that is not valid Unicode can only be matched by the text around it.
pub fn search(index: &Index, query: &str, sort: Sort, now: i64) -> Answer {
    let query = lower(query);
    let mut results: Vec<Row> = index
        .entries
        .iter()
        .filter(|(path, _)| name_contains(path, &query))
        .map(|(path, entry)| Row {
            path: path.clone(),
            entry: *entry,
        })
        .collect();
    if sort == Sort::Size {
        // Stable, so ties keep the path order; "no size" is below every size.
        results.sort_by_key(|row| Reverse(row.entry.size));
    }
    Answer {
        status: index.status(),
        root: index.root.clone(),
        taken_at: index.taken_at,
        age_seconds: now.saturating_sub(index.taken_at),
        refused: index.refused.clone(),
        failed: index.failed.clone(),
        results,
    }
}

fn name_contains(path: &Path, lower_query: &str) -> bool {
    path.file_name()
        .is_some_and(|name| lower(&name.to_string_lossy()).contains(lower_query))
}

/// Letter by letter, because `str::to_lowercase` treats a final sigma differently
/// in a whole name than in the part of it that was typed.
fn lower(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

impl Index {
    /// Whether everything under the root was seen.
    pub fn status(&self) -> Status {
        if self.refused.is_empty() && self.failed.is_empty() {
            Status::Complete
        } else {
            Status::Partial
        }
    }

    /// The status for people: complete or partial, with every path that could not
    /// be read, and the age of the index at `now`.
    pub fn status_text(&self, now: i64) -> String {
        let age = now.saturating_sub(self.taken_at);
        status_text(&self.root, &self.refused, &self.failed, age)
    }
}

impl Answer {
    /// The answer for people: one full path per line (after its size, if sorted by
    /// size), then the status. Programs should use the JSON form.
    pub fn to_text(&self, sort: Sort) -> String {
        let mut text = String::new();
        for row in &self.results {
            if sort == Sort::Size {
                let size = row.entry.size.map_or("-".into(), |size| size.to_string());
                text += &format!("{size:>15}  ");
            }
            text += &format!("{}\n", shown(&self.root.join(&row.path)));
        }
        let count = self.results.len();
        let matches = if count == 1 { "match" } else { "matches" };
        let status = status_text(&self.root, &self.refused, &self.failed, self.age_seconds);
        text + &format!("{count} {matches}\n{status}")
    }
}

fn status_text(root: &Path, refused: &[Problem], failed: &[Problem], age: i64) -> String {
    let mut text = if refused.is_empty() && failed.is_empty() {
        "status: complete\n".to_string()
    } else {
        format!(
            "status: partial, folders refused: {}, entries failed: {}\n",
            refused.len(),
            failed.len()
        )
    };
    for (what, problems) in [("refused", refused), ("failed", failed)] {
        for problem in problems {
            let path = shown(&root.join(&problem.path));
            text += &format!("  {what}: {path}: {}\n", problem.error);
        }
    }
    text + &format!("index of {}, taken {}\n", shown(root), age_text(age))
}

/// A path on one line. A name that is not Unicode, or holds control characters such
/// as a line break, is quoted and escaped instead of being shown wrongly.
fn shown(path: &Path) -> String {
    match path.to_str() {
        Some(text) if !text.contains(char::is_control) => text.to_string(),
        _ => format!("{path:?}"),
    }
}

fn age_text(seconds: i64) -> String {
    let (count, unit) = match seconds {
        ..0 => return "in the future: the clock has been set back".into(),
        0..60 => (seconds, "second"),
        60..3600 => (seconds / 60, "minute"),
        3600..86400 => (seconds / 3600, "hour"),
        _ => (seconds / 86400, "day"),
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

#[cfg(test)]
mod tests {
    use super::{Path, age_text, shown};

    #[test]
    fn a_name_with_a_line_break_stays_on_one_line() {
        assert_eq!(shown(Path::new("plain name")), "plain name");
        assert_eq!(shown(Path::new("two\nlines")), "\"two\\nlines\"");
    }

    #[test]
    fn age_is_rounded_down_and_never_hides_a_wrong_clock() {
        assert_eq!(age_text(59), "59 seconds ago");
        assert_eq!(age_text(3600), "1 hour ago");
        assert_eq!(age_text(3 * 86400 - 1), "2 days ago");
        assert!(age_text(-1).contains("clock"));
    }
}
