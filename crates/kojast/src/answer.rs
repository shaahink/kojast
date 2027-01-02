//! Searching the index, and saying how far the answer can be trusted: whether
//! anything may be missing and why, and how old the index is.

use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use kojast_core::{Caller, Query, Roots, Sort, Stop, Stopped, Threads, Wanted};

use crate::misleading::{is_misleading, write_json};
use crate::protocol::{
    Answer, Hello, Problems, Reply, Report, SearchRequest, Status, Taken, Trust, no_folder,
};
use crate::{Error, Index, Refused, SavedIndex};

/// The size of the buffer an answer is written through, in bytes. An answer of 100 rows
/// is about 7 kB; one of 641,000 rows is 98 MB and takes about 380 writes.
pub const OUTPUT_BUFFER: usize = 256 * 1024;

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

impl<'a> From<&'a SearchRequest> for Query<'a> {
    fn from(request: &'a SearchRequest) -> Self {
        let mut query = Query::new(&request.search);
        query.sort = request.sort;
        query.limit = request.limit;
        query.view = request.view;
        query.problems = request.problems;
        query
    }
}

/// Searches an index that does not follow the disk, such as a saved one.
///
/// What it finds is said at [`Wanted::new`], and a text that is not searched for is
/// [`Error::Query`]. A folder in the text is found by the root as the index was given it, and
/// one that is not there is [`Error::NotInIndex`], which has how the index stands. It goes on until it is done. `now` is in seconds since 1970 UTC.
pub fn search<'a>(index: &'a SavedIndex, query: &Query, now: i64) -> Result<Answer<'a>, Error> {
    let taken = Taken::at(&index.root, index.taken_at, now);
    let trust = trust(index, query.problems, taken);
    let wanted = Wanted::new(query).map_err(Error::Query)?;
    let wanted = wanted.within(&Roots::new(&index.root, None));
    let stands = (trust.state, trust.status);
    let go_on: Stop = Arc::new(|| false);
    let found = search_trusting(&index.entries, trust, query, &wanted, &Caller, &go_on);
    found.map_err(|why| match why {
        Stopped::NotInIndex => {
            let told = no_folder(&index.root, wanted.read(), stands);
            Error::NotInIndex(Refused::new(told))
        }
        why => Error::Search(why),
    })
}

/// [`search`] for what `query` wants, with what is known about how far the entries can be
/// trusted. `threads` do the work, and it gives up when `stop` says so.
pub(crate) fn search_trusting<'a>(
    entries: &'a Index,
    trust: Trust<Taken>,
    query: &Query,
    wanted: &Wanted,
    threads: &impl Threads,
    stop: &Stop,
) -> Result<Answer<'a>, Stopped> {
    let results = entries.search(wanted, threads, stop)?;
    Ok(Answer {
        trust,
        total: results.total(),
        truncated: query.limit > 0 && results.total() > query.limit,
        limit: query.limit,
        view: query.view,
        hidden: results.hidden(),
        read: wanted.read().clone(),
        results,
    })
}

/// Of a saved index by itself, as it was taken, with this many `problems` in each list.
fn trust<T>(index: &SavedIndex, problems: usize, taken: T) -> Trust<T> {
    let refused = Problems::of(index.refused.iter().cloned(), problems);
    let failed = Problems::of(index.failed.iter().cloned(), problems);
    Trust::judge(None, refused, failed, taken)
}

/// Whether everything under the root of a saved index was seen.
pub fn status(index: &SavedIndex) -> Status {
    trust(index, 1, ()).status
}

/// The status of a saved index for people: complete or partial and why, with every path
/// that could not be read, and the age of the index at `now`.
pub fn status_text(index: &SavedIndex, now: i64) -> String {
    let taken = Taken::at(&index.root, index.taken_at, now);
    trust_text(&trust(index, 0, taken), "")
}

impl Answer<'_> {
    /// The answer for programs: JSON without the end of the line. Characters that would
    /// mislead a reader of a terminal are escaped; the values are the same.
    pub fn write_json(&self, out: impl Write) -> io::Result<()> {
        Ok(write_json(out, self)?)
    }

    /// The same as [`Reply::to_text`].
    pub fn to_text(&self, sort: Sort, hints: Hints) -> String {
        let reply = Reply {
            trust: self.trust.clone(),
            total: self.total,
            truncated: self.truncated,
            view: self.view,
            hidden: self.hidden,
            results: self.results.rows().collect(),
            read: Some(self.read.clone()),
        };
        reply.to_text(sort, hints)
    }
}

impl Reply {
    /// The answer for people: one full path per line (after its size, if sorted by
    /// size), then how the text was read, if the engine says it and the text named
    /// anything, then the status. Programs should use the JSON form.
    pub fn to_text(&self, sort: Sort, hints: Hints) -> String {
        let mut text = String::new();
        for row in &self.results {
            if sort == Sort::Size {
                let size = row.entry.size.map_or("-".into(), |size| size.to_string());
                text += &format!("{size:>15}  ");
            }
            text += &format!("{}\n", shown(&self.trust.taken.root.join(&row.path)));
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
        // As a name that misleads is shown: quoted, and escaped where it must be.
        let word = |word: &String| format!(" {word:?}");
        let mut read: String = match &self.read {
            Some(read) => {
                let below = read.below().map(|folder| shown(Path::new(folder)));
                let below = below.map(|folder| format!(" below {folder}"));
                let ends = |ending: &String| format!("{:?}", format!(".{ending}"));
                let endings: Vec<String> = read.endings().iter().map(ends).collect();
                let endings = (!endings.is_empty())
                    .then(|| format!(" files ending in {}", endings.join(" or ")));
                let name_ends = read
                    .name_ends()
                    .map(|end| format!(" names ending in {end:?}"));
                let kind = read.kind().map(|kind| format!(" {}s only", kind.word()));
                let forms = endings
                    .into_iter()
                    .chain(name_ends)
                    .chain(kind)
                    .chain(below)
                    .chain(read.nothing_fits().then(|| " (nothing can match)".into()));
                read.words().iter().map(word).chain(forms).collect()
            }
            None => String::new(),
        };
        if !read.is_empty() {
            read = format!("read as:{read}\n");
        }
        text + &format!("{read}{total} {matches}{cut}\n{hidden}{status}")
    }
}

impl Report {
    /// The status of the index of `engine` for people: its state and how many entries it has,
    /// whether anything may be missing and why, which folder it is of, how far the changes
    /// are applied, and which program answers: its version, its process, and when its first
    /// scan began, as an age by this machine's clock. Programs should use the JSON form.
    pub fn to_text(&self, engine: &Hello, hints: Hints) -> String {
        let state = format!("{:?}", self.trust.state).to_lowercase();
        let entries = if self.entries == 1 {
            "entry"
        } else {
            "entries"
        };
        let mut text = format!("state: {state}, {} {entries}\n", self.entries);
        text += &problems_text(&self.trust, &engine.watching, hints.all_problems);
        text += &format!("index of {}\n", shown(&engine.watching));
        if engine.resolved != engine.watching {
            text += &format!("  on the disk: {}\n", shown(&engine.resolved));
        }
        let waiting = self.trust.pending.unwrap_or(0);
        text += &format!(
            "changes: {} events applied, {waiting} folders or batches waiting, events lost {} \
             times\n",
            self.events, self.lost
        );
        if let Some(marker) = &self.marker {
            text += &format!("  the last marker seen: {}\n", shown(Path::new(marker)));
        }
        let version = match self.version.as_deref().or(engine.version()) {
            Some(version) => format!("kojast {}", version.escape_debug()),
            None => "a kojast that does not name its version".into(),
        };
        let protocol = self.protocol.unwrap_or(engine.protocol);
        text += &format!("engine: {version}, protocol {protocol}");
        if let Some(id) = self.process {
            text += &format!(", process {id}");
        }
        text += "\n";
        if let Some(began) = self.scan_began {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let now = now.map_or(0, |now| i64::try_from(now.as_secs()).unwrap_or(i64::MAX));
            let age = age_text(now.saturating_sub(began));
            text += &format!("  first scan: began {age}");
            // While it runs nothing is said of its length: the state says `scanning`.
            if let Some(ms) = self.scan_ms {
                text += &format!(", took {ms} ms");
            }
            text += "\n";
        }
        text
    }
}

fn trust_text(trust: &Trust<Taken>, hint: &str) -> String {
    let root = &trust.taken.root;
    problems_text(trust, root, hint)
        + &format!(
            "index of {}, taken {}\n",
            shown(root),
            age_text(trust.taken.age_seconds)
        )
}

/// Whether anything may be missing, why, and the paths that are named, below `root`.
fn problems_text<T>(trust: &Trust<T>, root: &Path, hint: &str) -> String {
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
    text
}

/// A path on one line. A name that is not Unicode, or holds characters that mislead such
/// as a line break, is quoted and escaped instead of being shown wrongly.
pub(crate) fn shown(path: &Path) -> String {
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
