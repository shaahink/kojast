//! Searching the index, and saying how far the answer can be trusted: whether
//! anything may be missing and why, and how old the index is.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use kojast_core::search::{fragments, name_contains};
use kojast_core::view::Tidy;

use crate::misleading::{is_misleading, write_json};
use crate::protocol::{
    Answer, Found, Problems, Reply, Request, SearchRequest, Sort, Status, Taken, Trust,
};
use crate::{Entry, Index, Row, View};

/// The size of the buffer an answer is written through, in bytes. An answer of 100 rows
/// is about 7 kB; one of 641,000 rows is 98 MB and takes about 380 writes.
pub const OUTPUT_BUFFER: usize = 256 * 1024;

/// What a search asks for.
#[derive(Clone, Copy, Debug)]
pub struct Query<'a> {
    /// The fragments to look for; see [`search`].
    pub text: &'a str,
    /// The order of the rows.
    pub sort: Sort,
    /// The most rows to send, 0 for all.
    pub limit: usize,
    /// Which matches to show.
    pub view: View,
    /// The most paths to name in each list of problems, 0 for all.
    pub problems: usize,
}

/// What the text for people adds where it leaves something out: how the program that shows
/// it can be asked for the rest. Each stands right after the count; empty, nothing does.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hints<'a> {
    /// After the number of rows shown, if there are more.
    pub all_rows: &'a str,
    /// After the number of matches that the view hides.
    pub hidden: &'a str,
    /// After the number of problems that are not named.
    pub all_problems: &'a str,
}

impl Query<'_> {
    /// The line that asks an engine this, without its end. Every choice is in it, so that
    /// the defaults are those of the client.
    pub fn request(&self) -> String {
        let request = SearchRequest {
            search: self.text.into(),
            limit: self.limit,
            view: self.view,
            sort: self.sort,
            problems: self.problems,
        };
        Request::Search(request).line()
    }
}

impl<'a> From<&'a SearchRequest> for Query<'a> {
    fn from(request: &'a SearchRequest) -> Self {
        Query {
            text: &request.search,
            sort: request.sort,
            limit: request.limit,
            view: request.view,
            problems: request.problems,
        }
    }
}

/// Searches an index that does not follow the disk, such as a saved one.
///
/// Finds every entry whose name (not its folder) contains each fragment of the text, in
/// any order, ignoring case. An empty text matches everything. The answer counts them
/// all and holds the first `limit` in the order of `sort`, or all if `limit` is 0. Matches
/// that the view hides are counted apart and are not among them.
/// `now` is in seconds since 1970 UTC.
///
/// The fragments:
/// - Spaces separate them.
/// - One that begins with `"` goes on to the next `"`, spaces included, or to the end if
///   there is none.
/// - Any other `"` is a letter like the rest; between quotes it is written twice.
///
/// Case is ignored letter by letter in any script; accents still count. A part of
/// a name that is not valid Unicode can only be matched by the text around it.
pub fn search<'a>(index: &'a Index, query: &Query, now: i64) -> Answer<'a> {
    let taken = Taken::at(&index.root, index.taken_at, now);
    search_trusting(&index.entries, trust(index, query.problems, taken), query)
}

/// [`search`], with what is known about how far the entries can be trusted.
pub(crate) fn search_trusting<'a>(
    entries: &'a BTreeMap<PathBuf, Entry>,
    trust: Trust<Taken>,
    query: &Query,
) -> Answer<'a> {
    let Query {
        text,
        sort,
        limit,
        view,
        problems: _, // Bounded already, in `trust`.
    } = *query;
    let fragments = fragments(text);
    let most = if limit == 0 { usize::MAX } else { limit };
    let mut tidy = match view {
        View::All => None,
        View::Tidy => Some(Tidy::new(entries)),
    };
    let mut hidden = 0;
    let mut matches = entries
        .iter()
        .map(|(path, entry)| Found { path, entry })
        .filter(|&Found { path, entry }| {
            let tidy = tidy.as_mut();
            let is_hidden = tidy.map(|tidy| tidy.next_is_in_hidden_folder(path, entry));
            if !name_contains(path, &fragments) {
                return false;
            }
            let is_hidden = is_hidden.is_some_and(|is| is || Tidy::hides_file(path, entry));
            hidden += usize::from(is_hidden);
            !is_hidden
        });
    // In path order only what is sent is held; the rest is counted.
    let (results, total) = match sort {
        Sort::Path => {
            let first: Vec<_> = matches.by_ref().take(most).collect();
            let total = first.len() + matches.count();
            (first, total)
        }
        Sort::Size => {
            let mut all: Vec<_> = matches.collect();
            let total = all.len();
            // Stable, so ties keep the path order; "no size" is below every size.
            all.sort_by_key(|found| Reverse(found.entry.size));
            all.truncate(most);
            (all, total)
        }
    };
    Answer {
        trust,
        total,
        truncated: results.len() < total,
        limit,
        view,
        hidden,
        results,
    }
}

/// Of a saved index by itself, as it was taken, with this many `problems` in each list.
fn trust<T>(index: &Index, problems: usize, taken: T) -> Trust<T> {
    let refused = Problems::of(index.refused.iter().cloned(), problems);
    let failed = Problems::of(index.failed.iter().cloned(), problems);
    Trust::judge(None, refused, failed, taken)
}

/// Whether everything under the root of a saved index was seen.
pub fn status(index: &Index) -> Status {
    trust(index, 1, ()).status
}

/// The status of a saved index for people: complete or partial and why, with every path
/// that could not be read, and the age of the index at `now`.
pub fn status_text(index: &Index, now: i64) -> String {
    let taken = Taken::at(&index.root, index.taken_at, now);
    trust_text(&trust(index, 0, taken), "")
}

impl Answer<'_> {
    /// The answer for programs: JSON without the end of the line. Characters that would
    /// mislead a reader of a terminal are escaped; the values are the same.
    pub fn write_json(&self, out: impl Write) -> io::Result<()> {
        Ok(write_json(out, self)?)
    }

    /// The answer for people: one full path per line (after its size, if sorted by
    /// size), then the status. Programs should use the JSON form.
    pub fn to_text(&self, sort: Sort, hints: Hints) -> String {
        let mut text = String::new();
        for row in &self.results {
            if sort == Sort::Size {
                let size = row.entry.size.map_or("-".into(), |size| size.to_string());
                text += &format!("{size:>15}  ");
            }
            text += &format!("{}\n", shown(&self.trust.taken.root.join(row.path)));
        }
        let total = self.total;
        let matches = if total == 1 { "match" } else { "matches" };
        let cut = if self.truncated {
            format!(", {} shown{}", self.results.len(), hints.all_rows)
        } else {
            String::new()
        };
        let hidden = if self.hidden > 0 {
            let view = format!("{:?}", self.view).to_lowercase();
            let (hidden, hint) = (self.hidden, hints.hidden);
            format!("{hidden} more hidden by the view {view}{hint}\n")
        } else {
            String::new()
        };
        let status = trust_text(&self.trust, hints.all_problems);
        text + &format!("{total} {matches}{cut}\n{hidden}{status}")
    }
}

fn found(row: &Row) -> Found<'_> {
    let Row { path, entry } = row;
    Found { path, entry }
}

impl Reply {
    /// The same as [`Answer::to_text`].
    pub fn to_text(&self, sort: Sort, hints: Hints) -> String {
        let answer = Answer {
            trust: self.trust.clone(),
            total: self.total,
            truncated: self.truncated,
            limit: self.limit,
            view: self.view,
            hidden: self.hidden,
            results: self.results.iter().map(found).collect(),
        };
        answer.to_text(sort, hints)
    }
}

fn trust_text(trust: &Trust<Taken>, hint: &str) -> String {
    let root = &trust.taken.root;
    let (refused, failed) = (&trust.refused_folders, &trust.failed_entries);
    let none = Problems::default();
    let unwatched = trust.unwatched_folders.as_ref().unwrap_or(&none);
    let mut text = if trust.reasons.is_empty() {
        "status: complete\n".to_string()
    } else {
        // The same words as in JSON.
        let words: Vec<String> = trust.reasons.iter().map(|r| format!("{r:?}")).collect();
        let words = words.join(", ").to_lowercase();
        let (refused, failed) = (refused.count, failed.count);
        let unwatched = match unwatched.count {
            0 => String::new(),
            count => format!(", folders not watched: {count}"),
        };
        format!(
            "status: partial ({words}), folders refused: {refused}, entries failed: {failed}{unwatched}\n"
        )
    };
    for (what, problems) in [
        ("refused", refused),
        ("failed", failed),
        ("not watched", unwatched),
    ] {
        for problem in &problems.first {
            let path = shown(&root.join(&problem.path));
            text += &format!("  {what}: {path}: {}\n", problem.error);
        }
        let more = problems.count.saturating_sub(problems.first.len());
        if more > 0 {
            text += &format!("  {what}: {more} more{hint}\n");
        }
    }
    text + &format!(
        "index of {}, taken {}\n",
        shown(root),
        age_text(trust.taken.age_seconds)
    )
}

/// A path on one line. A name that is not Unicode, or holds characters that mislead such
/// as a line break, is quoted and escaped instead of being shown wrongly.
fn shown(path: &Path) -> String {
    match path.to_str() {
        Some(text) if !text.contains(is_misleading) => text.to_string(),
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
    use std::ffi::OsString;

    use super::{Path, age_text, shown};

    /// Part of a name that is not valid Unicode.
    fn odd_part() -> OsString {
        #[cfg(unix)]
        return std::os::unix::ffi::OsStringExt::from_vec(vec![0xFF, 0xC3]);
        #[cfg(windows)]
        return std::os::windows::ffi::OsStringExt::from_wide(&[0xD800]);
    }

    #[test]
    fn a_name_with_a_line_break_stays_on_one_line() {
        assert_eq!(shown(Path::new("plain name")), "plain name");
        assert_eq!(shown(Path::new("two\nlines")), "\"two\\nlines\"");
    }

    /// All such characters are tried in `tests/acceptance.rs`.
    #[test]
    fn a_name_that_would_be_shown_as_another_is_quoted_and_escaped() {
        let invoice = "invoice\u{202e}fdp.exe";
        assert_eq!(shown(Path::new(invoice)), r#""invoice\u{202e}fdp.exe""#);
        let mut odd = OsString::from(invoice);
        odd.push(odd_part());
        assert!(shown(Path::new(&odd)).starts_with(r#""invoice\u{202e}fdp.exe"#));
    }

    #[test]
    fn age_is_rounded_down_and_never_hides_a_wrong_clock() {
        assert_eq!(age_text(59), "59 seconds ago");
        assert_eq!(age_text(3600), "1 hour ago");
        assert_eq!(age_text(3 * 86400 - 1), "2 days ago");
        assert!(age_text(-1).contains("clock"));
    }
}
