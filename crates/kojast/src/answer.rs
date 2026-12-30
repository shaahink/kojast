//! Searching the index, and saying how far the answer can be trusted: whether
//! anything may be missing and why, and how old the index is.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::misleading::{is_misleading, write_json};
use crate::view::Tidy;
use crate::{Entry, Index, Problem, Row, View, exact_path};

/// The most rows of an answer to a request that gives no limit of its own; 0 sends all.
/// That there is a limit by default is not approved yet: gate G1 in `TRACKER.md`.
pub const DEFAULT_LIMIT: usize = 100;

/// The view of a request that names none. Which one it should be is not decided yet:
/// gate G6 in `TRACKER.md`.
pub const DEFAULT_VIEW: View = View::All;

/// The size of the buffer an answer is written through, in bytes. An answer of 100 rows
/// is about 7 kB; one of 641,000 rows is 98 MB and takes about 380 writes.
pub const OUTPUT_BUFFER: usize = 256 * 1024;

/// The most paths in each list of problems of an answer to a request that names no
/// number; 0 sends all. The count is always there. With too few watches on Linux whole
/// lists made every answer 21.5 MB.
pub const DEFAULT_PROBLEMS: usize = 10;

/// The order of results.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    /// By path, folder by folder.
    Path,
    /// Largest file first; entries without a size last; ties by path.
    Size,
}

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

/// Paths that something is wrong with: how many, and the first of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problems {
    /// All of them.
    pub count: usize,
    /// The first in the order of their paths, as many as were asked for.
    pub first: Vec<Problem>,
}

impl Problems {
    /// Counts `all` and keeps `most` of them, or all if that is 0. Only those are copied.
    pub(crate) fn of(all: impl ExactSizeIterator<Item = Problem>, most: usize) -> Self {
        let most = if most == 0 { usize::MAX } else { most };
        Problems {
            count: all.len(),
            first: all.take(most).collect(),
        }
    }
}

/// Whether the index has everything under its root.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// No [`Reason`] applies: every folder was listed and every entry read, and an
    /// index that follows the disk is [`State::Live`].
    Complete,
    /// Something may be missing; the reasons say why.
    Partial,
}

/// How the index relates to the disk at this moment. If several of the first three are
/// so, it is the first of them; the reasons name the others too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// The first scan is not finished.
    Scanning,
    /// Some folders wait to be listed again, or events wait to be applied.
    Behind,
    /// Some folders cannot be watched, so changes in them are not seen.
    Degraded,
    /// Every change the feed has delivered is in the index.
    Live,
    /// Loaded from a file and followed by nobody: true for the time it was taken.
    Saved,
}

/// Why something may be missing from an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    /// As [`State::Scanning`]. Work that waits is then part of the scan, and `Behind`
    /// is not given beside it.
    Scanning,
    /// As [`State::Behind`].
    Behind,
    /// As [`State::Degraded`]; `unwatched_folders` says which.
    Degraded,
    /// Folders could not be listed; `refused_folders` says which.
    Denied,
    /// The details of some entries could not be read; `failed_entries` says which.
    Failed,
}

/// What an index that follows the disk knows about how far it has come.
pub(crate) struct Following {
    /// The first scan is over.
    pub scanned: bool,
    /// Folders waiting to be listed, and batches of events waiting to be applied.
    pub pending: usize,
    /// Folders whose changes are not seen.
    pub unwatched: Problems,
}

/// How far an index can be trusted. Made in one place, [`Trust::judge`], for every
/// answer that says it.
#[derive(Serialize)]
pub(crate) struct Trust {
    pub status: Status,
    pub state: State,
    pub reasons: Vec<Reason>,
    pub pending: Option<usize>,
    pub unwatched_folders: Option<Problems>,
    pub refused_folders: Problems,
    pub failed_entries: Problems,
}

impl Trust {
    /// `following` is `None` for a saved index.
    pub fn judge(following: Option<Following>, refused: Problems, failed: Problems) -> Self {
        let mut reasons = Vec::new();
        let mut state = State::Saved;
        if let Some(following) = &following {
            if !following.scanned {
                reasons.push((Reason::Scanning, State::Scanning));
            } else if following.pending > 0 {
                reasons.push((Reason::Behind, State::Behind));
            }
            if following.unwatched.count > 0 {
                reasons.push((Reason::Degraded, State::Degraded));
            }
            state = reasons.first().map_or(State::Live, |(_, state)| *state);
        }
        let mut reasons: Vec<Reason> = reasons.into_iter().map(|(reason, _)| reason).collect();
        if refused.count > 0 {
            reasons.push(Reason::Denied);
        }
        if failed.count > 0 {
            reasons.push(Reason::Failed);
        }
        let status = if reasons.is_empty() {
            Status::Complete
        } else {
            Status::Partial
        };
        let (pending, unwatched_folders) = following.map(|f| (f.pending, f.unwatched)).unzip();
        Trust {
            status,
            state,
            reasons,
            pending,
            unwatched_folders,
            refused_folders: refused,
            failed_entries: failed,
        }
    }
}

/// What a search looks through. The entries stay where they are, however many there are.
pub(crate) struct Searched<'a> {
    pub root: &'a Path,
    pub taken_at: i64,
    pub entries: &'a BTreeMap<PathBuf, Entry>,
}

/// One matching entry, still in the index. In JSON the same as a [`Row`](crate::Row).
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Found<'a> {
    /// Path relative to the root.
    #[serde(with = "exact_path")]
    pub path: &'a Path,
    /// What the index knows about it.
    #[serde(flatten)]
    pub entry: &'a Entry,
}

/// The reply to one search. It borrows from the index that was searched.
#[derive(Clone, Debug, Serialize)]
pub struct Answer<'a> {
    /// Whether anything may be missing.
    pub status: Status,
    /// How the index relates to the disk.
    pub state: State,
    /// Every reason why something may be missing. Empty exactly if `status` is
    /// `Complete`.
    pub reasons: Vec<Reason>,
    /// Folders waiting to be listed, and batches of events waiting to be applied.
    /// `None` for a saved index, which nobody keeps up with the disk.
    pub pending: Option<usize>,
    /// Folders whose changes are not seen. `None` for a saved index: that is all.
    pub unwatched_folders: Option<Problems>,
    /// The indexed folder; every other path is relative to it.
    #[serde(with = "exact_path")]
    pub root: &'a Path,
    /// The last moment, in seconds since 1970 UTC, at which the index is known to have
    /// had everything it can see: now if it is live, else the last moment it was, and the
    /// start of the program if it never was. For a saved index the start of its walk.
    pub taken_at: i64,
    /// Seconds since then. Negative if the clock has been set back.
    pub age_seconds: i64,
    /// Folders that could not be listed.
    pub refused_folders: Problems,
    /// Entries whose details could not be read.
    pub failed_entries: Problems,
    /// How many entries match and are not hidden by the view, sent or not.
    pub total: usize,
    /// Whether `results` holds fewer than `total`. This is not a reason for `Partial`:
    /// the index has the others, and a higher limit gives them.
    pub truncated: bool,
    /// The most rows that were to be sent; 0 for all.
    pub limit: usize,
    /// The view that was applied.
    pub view: View,
    /// How many more entries match and are hidden by the view. [`View::All`] shows them.
    pub hidden: usize,
    /// The matching entries, the first `limit` in the order asked for.
    pub results: Vec<Found<'a>>,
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
    let searched = Searched {
        root: &index.root,
        taken_at: index.taken_at,
        entries: &index.entries,
    };
    search_trusting(searched, index.trust(query.problems), query, now)
}

/// [`search`], with what is known about how far the entries can be trusted.
pub(crate) fn search_trusting<'a>(
    searched: Searched<'a>,
    trust: Trust,
    query: &Query,
    now: i64,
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
        View::Tidy => Some(Tidy::new(searched.entries)),
    };
    let mut hidden = 0;
    let entries = searched.entries.iter();
    let mut matches =
        entries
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
        status: trust.status,
        state: trust.state,
        reasons: trust.reasons,
        pending: trust.pending,
        unwatched_folders: trust.unwatched_folders,
        root: searched.root,
        taken_at: searched.taken_at,
        age_seconds: now.saturating_sub(searched.taken_at),
        refused_folders: trust.refused_folders,
        failed_entries: trust.failed_entries,
        total,
        truncated: results.len() < total,
        limit,
        view,
        hidden,
        results,
    }
}

/// Whether the last part of `path`, in lower case, contains each fragment. Makes no new
/// string, except for a name that is not valid Unicode: this runs for every entry.
fn name_contains(path: &Path, lower_fragments: &[String]) -> bool {
    path.file_name().is_some_and(|name| {
        let name = name.to_string_lossy();
        lower_fragments.iter().all(|part| contains(&name, part))
    })
}

/// The same as `lower(name).contains(lower_part)`.
fn contains(name: &str, lower_part: &str) -> bool {
    if name.is_ascii() {
        // Then its lower case is ASCII too, byte for byte, and a part that is not
        // ASCII is equal to nothing in it.
        let (name, part) = (name.as_bytes(), lower_part.as_bytes());
        let Some(first) = part.first() else {
            return true;
        };
        let starts = name.len().saturating_sub(part.len() - 1);
        return (0..starts).any(|at| {
            name[at].to_ascii_lowercase() == *first
                && name[at..at + part.len()].eq_ignore_ascii_case(part)
        });
    }
    // One letter can be several in lower case, and a match may begin at any of them.
    let mut rest = lower_letters(name);
    loop {
        let mut here = rest.clone();
        if lower_part.chars().all(|letter| here.next() == Some(letter)) {
            return true;
        }
        if rest.next().is_none() {
            return false;
        }
    }
}

/// The fragments of a query in lower case, by the rules at [`search`]. None is empty.
///
/// All of them have to be in a name, so order and repeats change no answer. Repeats are
/// dropped, and a name of n letters has at most n of each length, so however long the
/// query is, a name is soon found to lack one. The longest are first, as they are in the
/// fewest names, and in none that is shorter.
fn fragments(query: &str) -> Vec<String> {
    let mut fragments = Vec::new();
    let mut rest = query;
    while !rest.is_empty() {
        let fragment;
        (fragment, rest) = match rest.strip_prefix('"') {
            Some(rest) => quoted(rest),
            None => {
                let (word, rest) = rest.split_once(' ').unwrap_or((rest, ""));
                (word.to_string(), rest)
            }
        };
        if !fragment.is_empty() {
            fragments.push(lower(&fragment));
        }
    }
    fragments.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    fragments.dedup();
    fragments
}

/// Splits what follows an opening quote into the quoted text and what comes after it.
fn quoted(mut rest: &str) -> (String, &str) {
    let mut text = String::new();
    while let Some((part, after)) = rest.split_once('"') {
        text += part;
        let Some(after_two) = after.strip_prefix('"') else {
            return (text, after);
        };
        text.push('"');
        rest = after_two;
    }
    (text + rest, "")
}

/// Letter by letter, because `str::to_lowercase` treats a final sigma differently
/// in a whole name than in the part of it that was typed.
fn lower(text: &str) -> String {
    lower_letters(text).collect()
}

fn lower_letters(text: &str) -> impl Iterator<Item = char> + Clone {
    text.chars().flat_map(char::to_lowercase)
}

impl Index {
    /// Of the index by itself, as it was taken, with this many `problems` in each list.
    fn trust(&self, problems: usize) -> Trust {
        let refused = Problems::of(self.refused.iter().cloned(), problems);
        let failed = Problems::of(self.failed.iter().cloned(), problems);
        Trust::judge(None, refused, failed)
    }

    /// Whether everything under the root was seen.
    pub fn status(&self) -> Status {
        self.trust(1).status
    }

    /// The status for people: complete or partial and why, with every path that could
    /// not be read, and the age of the index at `now`.
    pub fn status_text(&self, now: i64) -> String {
        let age = now.saturating_sub(self.taken_at);
        status_text(&self.root, &self.trust(0), age)
    }
}

impl Answer<'_> {
    /// The answer for programs: JSON without the end of the line. Characters that would
    /// mislead a reader of a terminal are escaped; the values are the same.
    pub fn write_json(&self, out: impl Write) -> io::Result<()> {
        Ok(write_json(out, self)?)
    }

    /// The answer for people: one full path per line (after its size, if sorted by
    /// size), then the status. Programs should use the JSON form.
    pub fn to_text(&self, sort: Sort) -> String {
        let mut text = String::new();
        for row in &self.results {
            if sort == Sort::Size {
                let size = row.entry.size.map_or("-".into(), |size| size.to_string());
                text += &format!("{size:>15}  ");
            }
            text += &format!("{}\n", shown(&self.root.join(row.path)));
        }
        let total = self.total;
        let matches = if total == 1 { "match" } else { "matches" };
        let cut = if self.truncated {
            format!(", {} shown; --limit 0 shows all", self.results.len())
        } else {
            String::new()
        };
        let hidden = if self.hidden > 0 {
            let view = format!("{:?}", self.view).to_lowercase();
            let hidden = self.hidden;
            format!("{hidden} more hidden by the view {view}; --view all shows them\n")
        } else {
            String::new()
        };
        let trust = Trust {
            status: self.status,
            state: self.state,
            reasons: self.reasons.clone(),
            pending: self.pending,
            unwatched_folders: self.unwatched_folders.clone(),
            refused_folders: self.refused_folders.clone(),
            failed_entries: self.failed_entries.clone(),
        };
        let status = status_text(self.root, &trust, self.age_seconds);
        text + &format!("{total} {matches}{cut}\n{hidden}{status}")
    }
}

/// An [`Answer`] that came from another process.
#[derive(Debug, Deserialize)]
pub struct Reply {
    status: Status,
    state: State,
    reasons: Vec<Reason>,
    pending: Option<usize>,
    unwatched_folders: Option<Problems>,
    #[serde(with = "exact_path")]
    root: PathBuf,
    taken_at: i64,
    age_seconds: i64,
    refused_folders: Problems,
    failed_entries: Problems,
    total: usize,
    truncated: bool,
    limit: usize,
    view: View,
    hidden: usize,
    results: Vec<Row>,
}

fn found(row: &Row) -> Found<'_> {
    let Row { path, entry } = row;
    Found { path, entry }
}

impl Reply {
    /// The same as [`Answer::to_text`].
    pub fn to_text(&self, sort: Sort) -> String {
        let answer = Answer {
            status: self.status,
            state: self.state,
            reasons: self.reasons.clone(),
            pending: self.pending,
            unwatched_folders: self.unwatched_folders.clone(),
            root: &self.root,
            taken_at: self.taken_at,
            age_seconds: self.age_seconds,
            refused_folders: self.refused_folders.clone(),
            failed_entries: self.failed_entries.clone(),
            total: self.total,
            truncated: self.truncated,
            limit: self.limit,
            view: self.view,
            hidden: self.hidden,
            results: self.results.iter().map(found).collect(),
        };
        answer.to_text(sort)
    }
}

fn status_text(root: &Path, trust: &Trust, age: i64) -> String {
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
            text += &format!("  {what}: {more} more; --problems 0 names all\n");
        }
    }
    text + &format!("index of {}, taken {}\n", shown(root), age_text(age))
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

    use super::{Path, age_text, fragments, lower, name_contains, shown};

    /// A line of 64 kB has room for 32,000 times `e`, and every one of them would be
    /// looked for in every name that has an `e`.
    #[test]
    fn a_fragment_said_again_is_looked_for_once_and_the_longest_first() {
        let query = "e E \"e\" rs readme ".repeat(5000);
        assert_eq!(fragments(&query), ["readme", "rs", "e"]);
    }

    /// What matching means: the plain way to do it, with new strings for every name.
    /// The matching in use must agree with this on everything.
    fn model(path: &Path, fragments: &[&str]) -> bool {
        let lower = |text: &str| -> String { text.chars().flat_map(char::to_lowercase).collect() };
        path.file_name().is_some_and(|name| {
            let name = lower(&name.to_string_lossy());
            fragments.iter().all(|part| name.contains(&lower(part)))
        })
    }

    /// Asks both and gives their answer.
    #[track_caller]
    fn agreed(path: &Path, fragments: &[&str]) -> bool {
        let lowered: Vec<String> = fragments.iter().map(|part| lower(part)).collect();
        let expected = model(path, fragments);
        let found = name_contains(path, &lowered);
        assert_eq!(found, expected, "{path:?} with {fragments:?}");
        found
    }

    /// Part of a name that is not valid Unicode.
    fn odd_part() -> OsString {
        #[cfg(unix)]
        return std::os::unix::ffi::OsStringExt::from_vec(vec![0xFF, 0xC3]);
        #[cfg(windows)]
        return std::os::windows::ffi::OsStringExt::from_wide(&[0xD800]);
    }

    #[test]
    fn matching_agrees_with_the_model_on_nasty_names() {
        let texts = [
            "",
            "ReadMe.TXT",
            "README",
            "aab",
            "aaab",
            "2026-12 (3)",
            "x",
            // Greek; the last letter of the first is a final sigma in lower case.
            "ΟΔΟΣ",
            "οδος",
            "οδοσ",
            "ΟΔΟΣ.txt",
            "Привет МИР",
            // A capital I with a dot is two letters in lower case, "i" and U+0307.
            "\u{130}stanbul",
            "D\u{130}\u{130}X",
            "i\u{307}s",
            "I\u{307}",
            "\u{307}x",
            "ı",
            "Straße",
            "STRASSE",
            "STRA\u{1E9E}E",
            "o\u{FB03}ce",
            "OFFICE",
            // The Kelvin sign: not ASCII, but its lower case is.
            "20 \u{212A}",
            "20 k",
            "É",
            "E\u{301}",
            "\u{FFFD}",
            "𐐀𐐨 emoji 🦀",
            // Paths whose last part is not simply what follows the last separator.
            "Folder/Name",
            "Folder\\Name",
            "folder/",
            "folder/.",
            "folder/..",
            "..",
            ".",
            "/",
            "c:",
            "c:name",
            "c:folder/name",
            "//server/share",
            "\\\\server\\share",
            "\\\\?\\c:\\a/b",
        ];
        let mut names: Vec<OsString> = texts.map(OsString::from).to_vec();
        for text in texts {
            let mut end = OsString::from(text);
            end.push(odd_part());
            let mut middle = end.clone();
            middle.push(text);
            names.extend([end, middle]);
        }
        // Every text, and every part of the lower case of every text.
        let mut fragments: Vec<String> = texts.map(String::from).to_vec();
        for text in texts {
            let letters: Vec<char> = lower(text).chars().collect();
            for start in 0..letters.len() {
                for end in start + 1..=letters.len() {
                    fragments.push(letters[start..end].iter().collect());
                }
            }
        }
        for name in &names {
            let path = Path::new(name);
            assert_eq!(agreed(path, &[]), path.file_name().is_some());
            for (i, fragment) in fragments.iter().enumerate() {
                agreed(path, &[fragment]);
                agreed(path, &[fragment, &fragments[(i * 7 + 1) % fragments.len()]]);
            }
        }

        // The model itself, where it is easy to be wrong.
        for (name, fragment, expected) in [
            ("D\u{130}X", "\u{307}x", true),
            ("D\u{130}X", "di\u{307}x", true),
            ("D\u{130}X", "dix", false),
            ("ΟΔΟΣ", "οδοσ", true),
            ("ΟΔΟΣ", "οδος", false),
            ("20 \u{212A}", "20 K", true),
            ("Straße", "ss", false),
            ("x", "xx", false),
        ] {
            let found = agreed(Path::new(name), &[fragment]);
            assert_eq!(found, expected, "{name:?} with {fragment:?}");
        }
    }

    #[test]
    fn matching_agrees_with_the_model_on_generated_names() {
        // SplitMix64 from a fixed seed: the same pairs on every run and system.
        let mut state = 13_u64;
        let mut below = |limit: usize| {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) % limit as u64) as usize
        };
        let plain = ['a', 'A', 'b', 'B', '.', '1'];
        let nasty = [
            'i', 'I', '\u{130}', '\u{307}', 'σ', 'ς', 'Σ', 'k', '\u{212A}', 'ß', '\u{1E9E}', 'ж',
            'Ж', '/', '\\', ':', '.', '\u{FFFD}',
        ];
        let (mut matched, pairs) = (0, 6000);
        for pair in 0..pairs {
            let letters: &[char] = if pair % 3 == 0 { &plain } else { &nasty };
            let mut text = |most: usize| -> String {
                let length = below(most + 1);
                (0..length).map(|_| letters[below(letters.len())]).collect()
            };
            let mut name = OsString::from(text(12));
            let (more, first, second) = (text(4), text(3), text(2));
            if pair % 5 == 0 {
                name.push(odd_part());
                name.push(more);
            }
            matched += usize::from(agreed(Path::new(&name), &[&first, &second]));
        }
        // Neither answer is rare, so agreeing means something.
        assert!((pairs / 10..pairs * 9 / 10).contains(&matched), "{matched}");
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
