//! What an engine and its clients say to each other: the requests, the answers and the
//! errors, as types for both sides, and how each becomes a line.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use kojast_core::{Hits, Sort, TooManyWords, exact_path};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::json;

use crate::misleading::{escaped, write_json};
use crate::{Error, Problem, Row, View};

/// The version of the lines that a client and an engine send. What raises it, and what does
/// not: `docs/versions.md`.
pub const PROTOCOL: u32 = 1;

/// The most rows of an answer to a request that gives no limit of its own; 0 sends all.
/// Why there is a limit by default: `docs/decisions.md`, K25.
pub const DEFAULT_LIMIT: usize = 100;

/// The view of a request that names none (`docs/decisions.md`, K30).
pub const DEFAULT_VIEW: View = View::All;

/// The most paths in each list of problems of an answer to a request that names no
/// number; 0 sends all. The count is always there. With too few watches on Linux whole
/// lists made every answer 21.5 MB.
pub const DEFAULT_PROBLEMS: usize = 10;

/// The first line of an engine, on every way in.
#[derive(Serialize, Deserialize)]
pub(crate) struct Hello {
    /// The root as its user wrote it, made absolute. For showing.
    #[serde(with = "exact_path")]
    pub watching: PathBuf,
    /// The root as the system resolves it: the same for every way to write it.
    #[serde(with = "exact_path")]
    pub resolved: PathBuf,
    pub protocol: u32,
    /// The version of the engine's program, for showing. `None` from an engine before 0.2.0,
    /// which speaks the same protocol and does not say it.
    pub version: Option<String>,
}

/// The first line, with its end.
pub(crate) fn hello(watching: &Path, resolved: &Path, protocol: u32) -> Result<Vec<u8>, Error> {
    let hello = Hello {
        watching: watching.into(),
        resolved: resolved.into(),
        protocol,
        version: Some(env!("CARGO_PKG_VERSION").into()),
    };
    let mut line = Vec::new();
    write_json(&mut line, &hello).map_err(|e| Error::Service(e.to_string()))?;
    line.push(b'\n');
    Ok(line)
}

/// What a client asks. Both sides read and write it here.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Search(SearchRequest),
    Status(StatusRequest),
}

/// A line that begins with `{`. A field that is unknown, missing or of the wrong kind is
/// an error, so that a misspelt limit is not passed over. The error names the fields in
/// the order they have here.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SearchRequest {
    pub search: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default = "default_view")]
    pub view: View,
    #[serde(default = "default_sort")]
    pub sort: Sort,
    #[serde(default = "default_problems")]
    pub problems: usize,
}

/// The other form of such a line: one with a field `status`.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StatusRequest {
    /// Must be true. It is there to say what is asked for.
    status: bool,
    #[serde(default = "default_problems")]
    pub problems: usize,
}

impl Request {
    /// The status, with the usual number of problems.
    pub fn status() -> Self {
        Request::Status(StatusRequest {
            status: true,
            problems: DEFAULT_PROBLEMS,
        })
    }

    /// The line that asks this, without its end. In JSON the fields are in the order of
    /// their names.
    pub fn line(&self) -> String {
        match self {
            Request::Search(request) => json!(request).to_string(),
            status if *status == Request::status() => "status".into(),
            Request::Status(request) => json!(request).to_string(),
        }
    }

    /// What `line` asks: JSON, or one of the two short forms `status` and `search TEXT`.
    pub fn read(line: &str) -> Result<Self, Refusal> {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.starts_with('{') {
            let not_understood = |e: serde_json::Error| Refusal::NotUnderstood(e.to_string());
            // Which form it is has to be known first, else no error could name the field
            // that is wrong.
            let form = serde_json::from_str::<serde_json::Value>(line);
            if form.is_ok_and(|form| form.get("status").is_some()) {
                let request: StatusRequest = serde_json::from_str(line).map_err(not_understood)?;
                if !request.status {
                    return Err(Refusal::NotUnderstood("status can only be true".into()));
                }
                return Ok(Request::Status(request));
            }
            let request = serde_json::from_str(line).map_err(not_understood)?;
            return Ok(Request::Search(request));
        }
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        match command {
            "status" => Ok(Request::status()),
            "search" => Ok(Request::Search(SearchRequest {
                search: rest.into(),
                limit: DEFAULT_LIMIT,
                view: DEFAULT_VIEW,
                sort: Sort::Path,
                problems: DEFAULT_PROBLEMS,
            })),
            _ => Err(Refusal::UnknownCommand(command.into())),
        }
    }
}

fn default_sort() -> Sort {
    Sort::Path
}

fn default_problems() -> usize {
    DEFAULT_PROBLEMS
}

fn default_limit() -> usize {
    DEFAULT_LIMIT
}

fn default_view() -> View {
    DEFAULT_VIEW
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
    /// No [`Reason`] applies. What that promises, and what not, is at [`Trust::status`].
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
    /// None of the above: followed, and nothing waits. For what that is worth, see
    /// [`Trust::status`].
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
    /// The details of some entries could not be read, or folders could not be listed for
    /// another reason than access; `failed_entries` says which.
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

/// How far an answer can be trusted: the same fields in every answer that says it, made in
/// one place, `Trust::judge`. `T` is what an answer to a search has in the middle of them,
/// [`Taken`]; the answer to `status` has nothing there. In JSON all of it is one object.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trust<T> {
    /// Whether anything may be missing.
    ///
    /// `complete` promises this: every folder was listed, every entry read, and all that
    /// the feed has delivered is applied. It does not promise that all that is on the disk
    /// is in the index. The system may not have delivered a change yet, and the engine
    /// cannot know of it. So a client that makes a file and asks at once can get `complete`
    /// without that file. One that needs its own change asks again. For a saved index it
    /// says that the walk saw everything, and nothing of what changed since.
    /// (`docs/decisions.md`, K54.)
    pub status: Status,
    /// How the index relates to the disk.
    pub state: State,
    /// Every reason why something may be missing. Empty exactly if `status` is
    /// `Complete`.
    pub reasons: Vec<Reason>,
    /// Folders waiting to be listed, and batches of events waiting to be applied.
    /// `None` for a saved index, which nobody keeps up with the disk.
    pub pending: Option<usize>,
    /// Folders whose changes are not seen, and folders that could not be listed again: what
    /// is below them can be old. `None` for a saved index: that is all.
    pub unwatched_folders: Option<Problems>,
    /// Of which folder it is, and as of when.
    #[serde(flatten)]
    pub taken: T,
    /// Folders that could not be listed.
    pub refused_folders: Problems,
    /// Entries whose details could not be read (what is said of one is then left out, or as
    /// it was before), and folders that could not be listed for
    /// another reason than access, if nothing is known below them.
    pub failed_entries: Problems,
}

/// Which folder an answer is about, and as of when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taken {
    /// The indexed folder; every other path is relative to it.
    #[serde(with = "exact_path")]
    pub root: PathBuf,
    /// The last moment, in seconds since 1970 UTC, at which the index is known to have
    /// had everything it can see: now if it is live, else the last moment it was, and the
    /// start of the program if it never was. For a saved index the start of its walk.
    pub taken_at: i64,
    /// Seconds since then. Negative if the clock has been set back.
    pub age_seconds: i64,
}

impl Taken {
    pub(crate) fn at(root: &Path, taken_at: i64, now: i64) -> Self {
        Taken {
            root: root.into(),
            taken_at,
            age_seconds: now.saturating_sub(taken_at),
        }
    }
}

impl<T> Trust<T> {
    /// `following` is `None` for a saved index.
    pub(crate) fn judge(
        following: Option<Following>,
        refused: Problems,
        failed: Problems,
        taken: T,
    ) -> Self {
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
            taken,
            refused_folders: refused,
            failed_entries: failed,
        }
    }
}

/// The reply to one search. It borrows from the index that was searched.
#[derive(Serialize)]
pub struct Answer<'a> {
    /// How far it can be trusted, for which folder, and as of when.
    #[serde(flatten)]
    pub trust: Trust<Taken>,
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
    #[serde(serialize_with = "write_rows")]
    pub results: Hits<'a>,
}

/// Each row is made when it is written.
fn write_rows<S: Serializer>(results: &Hits, out: S) -> Result<S::Ok, S::Error> {
    let rows = results.rows();
    #[cfg(test)]
    let rows = rows.inspect(|_| ROWS_MADE.set(ROWS_MADE.get() + 1));
    out.collect_seq(rows)
}

#[cfg(test)]
thread_local! {
    /// How many rows this thread has made to write or to count them.
    pub(crate) static ROWS_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// An [`Answer`] that came from another process.
#[derive(Debug, Deserialize)]
pub struct Reply {
    #[serde(flatten)]
    pub(crate) trust: Trust<Taken>,
    pub(crate) total: usize,
    pub(crate) truncated: bool,
    pub(crate) view: View,
    pub(crate) hidden: usize,
    pub(crate) results: Vec<Row>,
}

/// The answer to `status`.
#[derive(Serialize)]
pub(crate) struct Report {
    #[serde(flatten)]
    pub trust: Trust<()>,
    pub entries: usize,
    /// The last sync marker whose creation came through the feed.
    pub marker: Option<String>,
    /// Events applied so far.
    pub events: u64,
    /// How many times the feed lost events, each answered by a new scan.
    pub lost: u64,
}

/// Bytes in memory, up to a bound, with room for the end of the line. No more is reserved
/// than that.
struct Bounded<'a> {
    bytes: Vec<u8>,
    bound: usize,
    is_full: bool,
    /// Asked after every [`BETWEEN_ASKING`] bytes, whether to give it up.
    stop: &'a dyn Fn() -> bool,
    ask_at: usize,
    is_stopped: bool,
}

/// Some hundred rows, so within a few milliseconds and not for each piece of a row.
const BETWEEN_ASKING: usize = 64 << 10;

impl Write for Bounded<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.bytes.len() >= self.ask_at {
            self.ask_at = self.bytes.len() + BETWEEN_ASKING;
            self.is_stopped = (self.stop)();
            if self.is_stopped {
                return Err(io::ErrorKind::TimedOut.into());
            }
        }
        if bytes.len() > self.bound - self.bytes.len() {
            self.is_full = true;
            return Err(io::ErrorKind::OutOfMemory.into());
        }
        // Doubled as a `Vec` does it, but not beyond the bound and the end of the line.
        let needed = self.bytes.len() + bytes.len() + 1;
        if needed > self.bytes.capacity() {
            let most = self.bound.saturating_add(1);
            let room = needed.max(self.bytes.capacity() * 2).min(most);
            self.bytes.reserve_exact(room - self.bytes.len());
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// One line of JSON with its end. If it does not fit, the line is an error that says so,
/// with `or_else`, and the rest of the value is not written: a cut answer could be taken for
/// a whole one.
pub(crate) fn to_line(
    value: &impl Serialize,
    bound: usize,
    or_else: &str,
) -> Result<Vec<u8>, Error> {
    // Dropped: nothing. It is there, as nobody stops it.
    to_line_until(value, bound, or_else, &|| false).map(Option::unwrap_or_default)
}

/// The same, and `None` if `stop` has said so meanwhile: a row is made when it is written.
pub(crate) fn to_line_until(
    value: &impl Serialize,
    bound: usize,
    or_else: &str,
    stop: &dyn Fn() -> bool,
) -> Result<Option<Vec<u8>>, Error> {
    let mut line = Bounded {
        bytes: Vec::new(),
        bound,
        is_full: false,
        stop,
        ask_at: BETWEEN_ASKING,
        is_stopped: false,
    };
    match write_json(&mut line, value) {
        Ok(()) => {
            line.bytes.push(b'\n');
            Ok(Some(line.bytes))
        }
        Err(_) if line.is_stopped => Ok(None),
        Err(_) if line.is_full => {
            let or_else = or_else.into();
            Ok(Some(Refusal::AnswerTooLarge { bound, or_else }.line()))
        }
        Err(e) => Err(Error::io("write", Path::new("an answer"), e.into())),
    }
}

/// Why an engine gives an error in place of an answer. In version 1 of the protocol its
/// line has one field, `error`, with the words below: they are for people, and which of
/// these it is has no field of its own.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    NotText,
    /// Longer than this many bytes.
    LineTooLong(usize),
    UnknownCommand(String),
    /// JSON that is no request, and what is wrong with it.
    NotUnderstood(String),
    TooManyWords(TooManyWords),
    /// After so many seconds.
    SearchStopped(u64),
    AnswerTooLarge {
        /// The largest, in bytes.
        bound: usize,
        /// How else to get all of it; see `Service`.
        or_else: String,
    },
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::NotText => write!(f, "the line is not valid UTF-8"),
            Refusal::LineTooLong(most) => write!(f, "the line is longer than {most} bytes"),
            Refusal::UnknownCommand(command) => write!(f, "unknown command {command:?}"),
            Refusal::NotUnderstood(why) => write!(f, "request not understood: {why}"),
            Refusal::TooManyWords(why) => write!(f, "{why}"),
            Refusal::SearchStopped(after) => {
                write!(f, "the search was stopped after {after} seconds")
            }
            Refusal::AnswerTooLarge { bound, or_else } => write!(
                f,
                "the answer would be larger than {bound} bytes; ask for less, with limit and \
                 problems{or_else}"
            ),
        }
    }
}

impl Refusal {
    /// The line that says so, with its end.
    pub fn line(&self) -> Vec<u8> {
        let line = json!({ "error": self.to_string() }).to_string();
        format!("{}\n", escaped(&line)).into_bytes()
    }
}

/// Why the engine could not answer, if its `line` has the field for it, whatever that holds.
pub fn error_in(line: &[u8]) -> Result<Option<String>, serde_json::Error> {
    /// An `Option` alone would take a `null` for a field that is not there.
    fn there<'de, D: Deserializer<'de>>(from: D) -> Result<Option<serde_json::Value>, D::Error> {
        Deserialize::deserialize(from).map(Some)
    }
    #[derive(Deserialize)]
    struct Answered {
        #[serde(default, deserialize_with = "there")]
        error: Option<serde_json::Value>,
    }
    let Answered { error } = serde_json::from_slice(line)?;
    Ok(error.map(|why| why.as_str().unwrap_or("it does not say why").into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// The first line of 0.1.0 had no `version`, and its client reads the line as this older
    /// form of `Hello`: neither refuses the other, so the protocol's number stays.
    #[test]
    fn a_first_line_with_or_without_the_version_is_read_by_both_sides() -> TestResult {
        #[derive(Deserialize)]
        struct Older {
            #[serde(with = "exact_path")]
            watching: PathBuf,
            #[serde(with = "exact_path")]
            resolved: PathBuf,
            protocol: u32,
        }
        let (watching, resolved) = (Path::new("a"), Path::new("b"));
        let line = hello(watching, resolved, PROTOCOL)?;
        let older: Older = serde_json::from_slice(&line)?;
        assert_eq!((&*older.watching, &*older.resolved), (watching, resolved));
        assert_eq!(older.protocol, PROTOCOL);
        let ours: Hello = serde_json::from_slice(&line)?;
        assert_eq!(ours.version.as_deref(), Some(env!("CARGO_PKG_VERSION")));

        let before = r#"{"watching":"a","resolved":"b","protocol":1}"#;
        let before: Hello = serde_json::from_str(before)?;
        assert_eq!(before.resolved, resolved);
        assert_eq!(before.version, None);
        Ok(())
    }

    /// What `docs/versions.md` says of an addition to an answer: a client passes over a new
    /// field, but not one named `error`, and refuses a new word in a field it knows.
    #[test]
    fn a_new_field_in_an_answer_is_passed_over_and_a_new_word_is_not() -> TestResult {
        let none = r#"{"count":0,"first":[]}"#;
        let line = |state: &str, more: &str| {
            format!(
                r#"{{"status":"complete","state":"{state}","reasons":[],"pending":0,"unwatched_folders":{none},"root":"r","taken_at":9,"age_seconds":0,"refused_folders":{none},"failed_entries":{none},"total":1,"truncated":false,"limit":0,"view":"all","hidden":0,"results":[{{"path":"a","kind":"file","size":5,"modified":7{more}}}]{more}}}"#
            )
        };
        let read = |line: &str| serde_json::from_str::<Reply>(line);
        assert_eq!(read(&line("live", ""))?.results.len(), 1);
        let added = line("live", r#","new":{"a":[1]}"#);
        assert_eq!(read(&added)?.results.len(), 1);
        assert_eq!(error_in(added.as_bytes())?, None);
        assert!(error_in(line("live", r#","error":0"#).as_bytes())?.is_some());
        assert!(read(&line("resting", "")).is_err());
        assert!(read(&line("live", "").replace(r#""hidden":0,"#, "")).is_err());
        Ok(())
    }

    /// Room is what is taken from the system, and eight answers can wait at once.
    #[test]
    fn an_answer_takes_no_more_room_than_its_bound() -> TestResult {
        let value = "x".repeat(30_000);
        let parts: Vec<_> = (0..100).map(|n| &value[..300 * n]).collect();
        let whole = to_line(&parts, usize::MAX, "")?;
        let line = to_line(&parts, whole.len() - 1, "")?;
        assert_eq!(line.len(), whole.len());
        assert!(line.capacity() <= whole.len(), "{}", line.capacity());
        Ok(())
    }

    #[test]
    fn an_error_is_told_by_its_field_wherever_it_stands() -> TestResult {
        for line in [
            &Refusal::NotUnderstood("no".into()).line()[..],
            br#"{"since":[1,{"a":2}],"error":"request not understood: no"}"#,
            br#" { "error" : "request not understood: no", "since" : 1 } "#,
        ] {
            let (said, why) = (String::from_utf8_lossy(line), error_in(line)?);
            assert_eq!(why.as_deref(), Some("request not understood: no"), "{said}");
        }
        // An answer with a row that has this name is none.
        assert_eq!(
            error_in(br#"{"total":1,"results":[{"path":"error"}]}"#)?,
            None
        );
        Ok(())
    }

    /// The two errors about a bound. A client of version 1 passes over the code. The others: `each_error_is_byte_for_byte_that_of_version_1`.
    #[test]
    fn an_error_about_a_bound_is_byte_for_byte_this() -> TestResult {
        let line = String::from_utf8(Refusal::LineTooLong(65536).line())?;
        let expected = r#"{"error":"the line is longer than 65536 bytes"}"#;
        assert_eq!(line, format!("{expected}\n"));
        let line = String::from_utf8(to_line(&"longer", 7, ", or \"else\" \u{202e}")?)?;
        let expected = r#"{"error":"the answer would be larger than 7 bytes; ask for less, with limit and problems, or \"else\" \u202e","code":"too_large"}"#;
        assert_eq!(line, format!("{expected}\n"));
        Ok(())
    }

    /// The words that no other test has as they are sent.
    #[test]
    fn each_state_reason_and_kind_has_the_word_of_version_1() -> TestResult {
        use State::{Behind, Degraded, Live, Saved, Scanning};
        let states = serde_json::to_string(&[Scanning, Behind, Degraded, Live, Saved])?;
        assert_eq!(states, r#"["scanning","behind","degraded","live","saved"]"#);
        let kinds = serde_json::to_string(&[Kind::File, Kind::Folder, Kind::Link, Kind::Other])?;
        assert_eq!(kinds, r#"["file","folder","link","other"]"#);
        assert_eq!(serde_json::to_string(&Reason::Behind)?, r#""behind""#);
        Ok(())
    }

    /// The bytes that `kojast search` and a second engine sent before there was a type for
    /// them, and an engine reads them as what was meant.
    #[test]
    fn each_request_is_byte_for_byte_that_of_version_1() -> TestResult {
        let search = |search: &str, limit, view, sort, problems| {
            Request::Search(SearchRequest {
                search: search.into(),
                limit,
                view,
                sort,
                problems,
            })
        };
        let some = StatusRequest {
            status: true,
            problems: 0,
        };
        for (request, line) in [
            (
                search("a \"b\" \u{202e}\u{e9}", 100, View::All, Sort::Path, 10),
                "{\"limit\":100,\"problems\":10,\"search\":\"a \\\"b\\\" \u{202e}\u{e9}\",\
                 \"sort\":\"path\",\"view\":\"all\"}",
            ),
            (
                search("", 0, View::Tidy, Sort::Size, 0),
                r#"{"limit":0,"problems":0,"search":"","sort":"size","view":"tidy"}"#,
            ),
            (Request::status(), "status"),
            (Request::Status(some), r#"{"problems":0,"status":true}"#),
        ] {
            assert_eq!(request.line(), line);
            assert_eq!(Request::read(line), Ok(request));
        }
        Ok(())
    }
}
