//! What an engine and its clients say to each other: the requests, the answers and the
//! errors, as types for both sides, and how each becomes a line.

use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use kojast_core::{Hits, HowRead, Sort, Stopped, Unread, exact_path};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::json;

use crate::answer::{OUTPUT_BUFFER, shown};
use crate::misleading::{escaped, write_json};
use crate::{Error, Problem, Row, View};

/// The version of the lines that a client and an engine send. What raises it, and what does
/// not: `docs/versions.md`. It is 2 since a text is read by rules and no longer as letters alone.
pub const PROTOCOL: u32 = 2;

/// The version of this program, which an engine and a client tell each other for showing.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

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
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hello {
    #[serde(with = "exact_path")]
    pub(crate) watching: PathBuf,
    #[serde(with = "exact_path")]
    pub(crate) resolved: PathBuf,
    pub(crate) protocol: u32,
    pub(crate) version: Option<String>,
}

impl Hello {
    /// The root as its user wrote it, made absolute. For showing.
    pub fn watching(&self) -> &Path {
        &self.watching
    }

    /// The root as the system resolves it: the same for every way to write it.
    pub fn resolved(&self) -> &Path {
        &self.resolved
    }

    /// The version of the protocol that the engine speaks.
    pub fn protocol(&self) -> u32 {
        self.protocol
    }

    /// The version of the engine's program, for showing. `None` from an engine that does
    /// not say it: 0.1.0 and the first builds of 0.2.0-dev. They speak protocol 1, so this
    /// client asks none of them.
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }
}

/// The first line, with its end.
pub(crate) fn hello(watching: &Path, resolved: &Path, protocol: u32) -> Result<Vec<u8>, Error> {
    let hello = Hello {
        watching: watching.into(),
        resolved: resolved.into(),
        protocol,
        version: Some(VERSION.into()),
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

impl StatusRequest {
    /// The status, with so many paths of each kind of problem at the most, 0 for all.
    pub fn with(problems: usize) -> Self {
        StatusRequest {
            status: true,
            problems,
        }
    }
}

impl Request {
    /// The status, with the usual number of problems.
    pub fn status() -> Self {
        Request::Status(StatusRequest::with(DEFAULT_PROBLEMS))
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
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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
pub struct Answer<'a> {
    /// How far it can be trusted, for which folder, and as of when.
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
    /// How the text of the question was read.
    pub read: HowRead,
    /// The matching entries, the first `limit` in the order asked for.
    pub results: Hits<'a>,
}

/// An [`Answer`] as it is sent, with these `results`: its rows, or none to count the rest.
#[derive(Serialize)]
struct AnswerWith<'a, R> {
    #[serde(flatten)]
    trust: &'a Trust<Taken>,
    total: usize,
    truncated: bool,
    limit: usize,
    view: View,
    hidden: usize,
    /// Before the rows: a client that reads the line as it comes knows it from the start.
    read: &'a HowRead,
    results: R,
}

impl Answer<'_> {
    fn with<R>(&self, results: R) -> AnswerWith<'_, R> {
        AnswerWith {
            trust: &self.trust,
            total: self.total,
            truncated: self.truncated,
            limit: self.limit,
            view: self.view,
            hidden: self.hidden,
            read: &self.read,
            results,
        }
    }

    fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        let rows = self.results.rows();
        #[cfg(test)]
        let rows = rows.inspect(|_| ROWS_MADE.set(ROWS_MADE.get() + 1));
        rows
    }
}

/// Each row is made when it is written. An engine sends the same bytes by [`Line`].
impl Serialize for Answer<'_> {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        struct Rows<'a>(&'a Answer<'a>);
        impl Serialize for Rows<'_> {
            fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
                out.collect_seq(self.0.rows())
            }
        }
        self.with(Rows(self)).serialize(out)
    }
}

#[cfg(test)]
thread_local! {
    /// How many rows this thread has made to write or to count them.
    pub(crate) static ROWS_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// An [`Answer`] that came from another process. A field that a later engine adds is passed
/// over.
#[derive(Debug, Deserialize)]
pub struct Reply {
    #[serde(flatten)]
    pub(crate) trust: Trust<Taken>,
    pub(crate) total: usize,
    pub(crate) truncated: bool,
    pub(crate) view: View,
    pub(crate) hidden: usize,
    pub(crate) results: Vec<Row>,
    #[serde(default)]
    pub(crate) read: Option<HowRead>,
}

impl Reply {
    /// How far it can be trusted, for which folder, and as of when.
    pub fn trust(&self) -> &Trust<Taken> {
        &self.trust
    }

    /// How many entries match and are not hidden by the view, sent or not.
    pub fn total(&self) -> usize {
        self.total
    }

    /// Whether there are more matches than rows. A higher limit gives them.
    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// The view that was applied.
    pub fn view(&self) -> View {
        self.view
    }

    /// How many more entries match and are hidden by the view.
    pub fn hidden(&self) -> usize {
        self.hidden
    }

    /// The matching entries that were sent, in the order asked for. Each path is relative to
    /// the root that [`Reply::trust`] names.
    pub fn rows(&self) -> &[Row] {
        &self.results
    }

    /// How the engine read the text of the question. `None` from an engine that does not
    /// say it: one of protocol 1.
    pub fn read(&self) -> Option<&HowRead> {
        self.read.as_ref()
    }
}

/// The answer to `status`. Both sides read and write it here; a field that a later engine
/// adds is passed over.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    #[serde(flatten)]
    pub(crate) trust: Trust<()>,
    pub(crate) entries: usize,
    pub(crate) marker: Option<String>,
    pub(crate) events: u64,
    pub(crate) lost: u64,
    #[serde(default)]
    pub(crate) version: Option<String>,
    #[serde(default)]
    pub(crate) protocol: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) process: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) scan_began: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) scan_ms: Option<u64>,
}

impl Report {
    /// How far the index can be trusted.
    pub fn trust(&self) -> &Trust<()> {
        &self.trust
    }

    /// How many entries the index holds.
    pub fn entries(&self) -> usize {
        self.entries
    }

    /// The last sync marker whose creation came through the feed (`docs/matches.md`).
    pub fn marker(&self) -> Option<&str> {
        self.marker.as_deref()
    }

    /// Events applied so far.
    pub fn events(&self) -> u64 {
        self.events
    }

    /// How many times the feed lost events, each answered by a new scan.
    pub fn lost(&self) -> u64 {
        self.lost
    }

    /// The version of the engine's program, as in its first line. `None` from an engine that
    /// does not say it: 0.1.0 and the first builds of 0.2.0-dev.
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// The version of the protocol that the engine speaks. `None` as for the version.
    pub fn protocol(&self) -> Option<u32> {
        self.protocol
    }

    /// The number of the engine's process on its system. `None` from an engine that does not
    /// say it: those before DK-E6.
    pub fn process(&self) -> Option<u32> {
        self.process
    }

    /// When the engine began its first scan, in seconds since 1970 UTC. `None` as for the
    /// process, and in the first moment of an engine, before it has published a state.
    pub fn scan_began(&self) -> Option<i64> {
        self.scan_began
    }

    /// How long the first scan took, in milliseconds: until the first state in which
    /// everything was listed. `None` while it runs, and as for the process.
    pub fn scan_ms(&self) -> Option<u64> {
        self.scan_ms
    }
}

/// Bytes in memory, up to a bound, with room for the end of the line. No more is reserved
/// than that.
struct Bounded<'a> {
    /// `None` if they are only counted.
    bytes: Option<Vec<u8>>,
    length: usize,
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
        if self.length >= self.ask_at {
            self.ask_at = self.length + BETWEEN_ASKING;
            self.is_stopped = (self.stop)();
            if self.is_stopped {
                return Err(io::ErrorKind::TimedOut.into());
            }
        }
        if bytes.len() > self.bound - self.length {
            self.is_full = true;
            return Err(io::ErrorKind::OutOfMemory.into());
        }
        self.length += bytes.len();
        if let Some(line) = &mut self.bytes {
            // Doubled as a `Vec` does it, but not beyond the bound and the end of the line.
            let needed = self.length + 1;
            if needed > line.capacity() {
                let most = self.bound.saturating_add(1);
                let room = needed.max(line.capacity() * 2).min(most);
                line.reserve_exact(room - line.len());
            }
            line.extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What came of writing or counting a line.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Written<T> {
    Whole(T),
    /// It is larger than the bound. The rest of the value was not written: a cut answer could
    /// be taken for a whole one.
    TooLarge,
    /// `stop` has said so meanwhile: a row is made when it is written.
    Stopped,
}

impl<T> Written<T> {
    fn map<U>(self, change: impl FnOnce(T) -> U) -> Written<U> {
        match self {
            Written::Whole(what) => Written::Whole(change(what)),
            Written::TooLarge => Written::TooLarge,
            Written::Stopped => Written::Stopped,
        }
    }
}

/// A length, and the bytes if they are kept.
type Bytes = (usize, Option<Vec<u8>>);

/// What an engine answers with, as one line of JSON.
pub(crate) trait Line: Serialize {
    /// Does what the first row would wait for and `stop` could not end there.
    fn prepare(&self, _stop: &dyn Fn() -> bool) -> Result<(), Stopped> {
        Ok(())
    }

    /// Without the end of the line. The same bytes each time.
    fn write(&self, out: &mut dyn Write) -> serde_json::Result<()> {
        write_json(out, &self)
    }
}

impl Line for Report {}

impl Line for Answer<'_> {
    /// The same bytes as by `serde`, which writes a row in some twenty pieces. Here it is one,
    /// as a large answer is gone through twice (X69).
    fn write(&self, out: &mut dyn Write) -> serde_json::Result<()> {
        let mut text = Vec::new();
        write_json(&mut text, &self.with([(); 0]))?;
        text.truncate(text.len() - "]}".len());
        for (n, row) in self.rows().enumerate() {
            if n > 0 {
                text.push(b',');
            }
            write_row(&mut text, &row)?;
            out.write_all(&text).map_err(serde_json::Error::io)?;
            text.clear();
        }
        text.extend(b"]}");
        out.write_all(&text).map_err(serde_json::Error::io)
    }

    fn prepare(&self, stop: &dyn Fn() -> bool) -> Result<(), Stopped> {
        self.results.put_in_order(stop)
    }
}

/// Takes a piece of an answer to whoever asked, all of it, or says why it could not.
pub(crate) type To<'a> = dyn FnMut(&[u8]) -> io::Result<()> + Send + 'a;

/// Sends the line with its end while it is written, through one buffer of [`OUTPUT_BUFFER`]
/// bytes; only a row that is longer goes by itself. The error inside is that of `to`. After any
/// error nothing more is sent, so the line has no end, and that is how a client knows that it
/// is cut. So all that can refuse an answer has to be asked before this.
pub(crate) fn send_line(value: &impl Line, to: &mut To) -> Result<io::Result<()>, Error> {
    struct Pieces<'a, 'b>(&'a mut To<'b>);
    impl Write for Pieces<'_, '_> {
        fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
            (self.0)(piece).map(|()| piece.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut out = BufWriter::with_capacity(OUTPUT_BUFFER, Pieces(to));
    let end = |out: &mut BufWriter<_>| out.write_all(b"\n").and_then(|()| out.flush());
    let written = value.write(&mut out);
    let written = written.and_then(|()| end(&mut out).map_err(serde_json::Error::io));
    // Dropped: what an error has left there. By itself the buffer would try to send it.
    drop(out.into_parts());
    match written {
        Err(e) if !e.is_io() => Err(Error::io("write", Path::new("an answer"), e.into())),
        written => Ok(written.map_err(Into::into)),
    }
}

fn write_row(out: &mut Vec<u8>, row: &Row) -> serde_json::Result<()> {
    // Looks at every byte, and is faster for it than to stop at the first.
    let is_plain = |text: &&str| {
        let bytes = text.as_bytes().iter();
        bytes.fold(true, |all, byte| all & matches!(byte, b' '..=b'~'))
    };
    let path = row.path.to_str().filter(is_plain);
    let (Some(path), Ok(modified)) = (path, u64::try_from(row.entry.modified)) else {
        return write_json(out, row);
    };
    out.extend_from_slice(br#"{"path":""#);
    let is_escaped = |byte: &u8| matches!(byte, b'"' | b'\\');
    let mut rest = path.as_bytes();
    while let Some(at) = rest.iter().position(is_escaped) {
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(&[b'\\', rest[at]]);
        rest = &rest[at + 1..];
    }
    out.extend_from_slice(rest);
    out.extend_from_slice(br#"","kind":""#);
    out.extend_from_slice(row.entry.kind.word().as_bytes());
    out.extend_from_slice(br#"","size":"#);
    match row.entry.size {
        Some(size) => write_number(out, size),
        None => out.extend_from_slice(b"null"),
    }
    out.extend_from_slice(br#","modified":"#);
    write_number(out, modified);
    out.push(b'}');
    Ok(())
}

fn write_number(out: &mut Vec<u8>, mut number: u64) {
    let mut digits = [b'0'; 20]; // As many as the largest has.
    let mut first = digits.len() - 1;
    while number > 9 {
        digits[first] += (number % 10) as u8;
        number /= 10;
        first -= 1;
    }
    digits[first] += number as u8;
    out.extend_from_slice(&digits[first..]);
}

/// One line with its end, which the `bound` does not count.
pub(crate) fn line_of(
    value: &impl Line,
    bound: usize,
    stop: &dyn Fn() -> bool,
) -> Result<Written<Vec<u8>>, Error> {
    let written = write(bound, Some(Vec::new()), stop, |out| value.write(out))?;
    Ok(written.map(ended))
}

fn ended((_, line): Bytes) -> Vec<u8> {
    let mut line = line.unwrap_or_default(); // Dropped: nothing. They were to be kept.
    line.push(b'\n');
    line
}

/// How many bytes [`line_of`] would give, without the end of the line. Nothing is kept.
pub(crate) fn length_of(
    value: &impl Line,
    bound: usize,
    stop: &dyn Fn() -> bool,
) -> Result<Written<usize>, Error> {
    let written = write(bound, None, stop, |out| value.write(out))?;
    Ok(written.map(|(length, _)| length))
}

fn write(
    bound: usize,
    bytes: Option<Vec<u8>>,
    stop: &dyn Fn() -> bool,
    into: impl FnOnce(&mut Bounded) -> serde_json::Result<()>,
) -> Result<Written<Bytes>, Error> {
    let mut line = Bounded {
        bytes,
        length: 0,
        bound,
        is_full: false,
        stop,
        ask_at: BETWEEN_ASKING,
        is_stopped: false,
    };
    match into(&mut line) {
        Ok(()) => Ok(Written::Whole((line.length, line.bytes))),
        Err(_) if line.is_stopped => Ok(Written::Stopped),
        Err(_) if line.is_full => Ok(Written::TooLarge),
        Err(e) => Err(Error::io("write", Path::new("an answer"), e.into())),
    }
}

/// The line by `serde`, or the error that says it is too large, for tests.
#[cfg(test)]
pub(crate) fn to_line(
    value: &impl Serialize,
    bound: usize,
    or_else: &str,
) -> Result<Vec<u8>, Error> {
    let or_else = or_else.into();
    let into = |out: &mut Bounded| write_json(out, value);
    Ok(match write(bound, Some(Vec::new()), &|| false, into)? {
        Written::Whole(line) => ended(line),
        _ => Refusal::AnswerTooLarge { bound, or_else }.line(),
    })
}

/// No row is shorter in JSON, whatever its path and kind; with the comma before the next it is
/// longer. So a count of rows can say that they are too many before one is made.
pub(crate) const LEAST_ROW: usize = r#"{"path":"a","kind":"file","size":0,"modified":0}"#.len();

/// Nor is any folder or entry with a problem.
const LEAST_PROBLEM: usize = r#"{"path":"","error":""}"#.len();

impl<T> Trust<T> {
    /// What its lists take at the least, in bytes, if each names `most` paths, or all if that
    /// is 0. It is told from the counts, so this can be asked of one that names fewer.
    pub(crate) fn least_of_problems(&self, most: usize) -> usize {
        let most = if most == 0 { usize::MAX } else { most };
        let lists = [&self.refused_folders, &self.failed_entries];
        let lists = lists.into_iter().chain(&self.unwatched_folders);
        lists.map(|list| list.count.min(most) * LEAST_PROBLEM).sum()
    }
}

/// Why an engine gives an error in place of an answer. Its line has the field `error` with
/// the words below, which are for people. A program that can do something about it reads the
/// field `code`, which only some of these have so far; a client that knows of none still reads
/// an error (`docs/architecture.md`, section 7).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    NotText,
    /// Longer than this many bytes.
    LineTooLong(usize),
    UnknownCommand(String),
    /// JSON that is no request, and what is wrong with it.
    NotUnderstood(String),
    /// The text is not searched for: too many words, or something that is not built.
    Unread(Unread),
    /// The index has no folder as the text names it, in words, and how the index stood.
    NotInIndex(String, (State, Status)),
    /// After so many seconds.
    SearchStopped(u64),
    AnswerTooLarge {
        /// The largest, in bytes.
        bound: usize,
        /// How else to get all of it; see `Service`.
        or_else: String,
    },
    /// It waited for the large answers of others, and its so many seconds ran out, in the line
    /// or after it.
    Busy(u64),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::NotText => write!(f, "the line is not valid UTF-8"),
            Refusal::LineTooLong(most) => write!(f, "the line is longer than {most} bytes"),
            Refusal::UnknownCommand(command) => write!(f, "unknown command {command:?}"),
            Refusal::NotUnderstood(why) => write!(f, "request not understood: {why}"),
            Refusal::Unread(why) => write!(f, "{why}"),
            Refusal::NotInIndex(why, (_, status)) => {
                let more = match status {
                    Status::Complete => "",
                    Status::Partial => "; the index is not whole, so the folder can still be there",
                };
                write!(
                    f,
                    "{why}; a folder is named in full, by the root as it was given or as the \
                     system resolves it{more}"
                )
            }
            Refusal::SearchStopped(after) => {
                write!(f, "the search was stopped after {after} seconds")
            }
            Refusal::AnswerTooLarge { bound, or_else } => write!(
                f,
                "the answer would be larger than {bound} bytes; ask for less, with limit and \
                 problems{or_else}"
            ),
            Refusal::Busy(after) => write!(
                f,
                "other large answers came first, and the {after} seconds for this one ran out; \
                 ask again, or for less, with limit and problems"
            ),
        }
    }
}

impl Refusal {
    /// The line that says so, with its end.
    pub fn line(&self) -> Vec<u8> {
        let told = Told {
            words: self.to_string(),
            code: self.code(),
            stands: match self {
                Refusal::NotInIndex(_, stands) => Some(*stands),
                _ => None,
            },
        };
        format!("{}\n", told.line()).into_bytes()
    }

    /// For programs. It stays when the words change.
    fn code(&self) -> Option<Code> {
        match self {
            Refusal::AnswerTooLarge { .. } => Some(Code::TooLarge),
            Refusal::Busy(_) => Some(Code::Busy),
            Refusal::Unread(Unread::NotBuilt(_)) => Some(Code::Unsupported),
            Refusal::NotInIndex(..) => Some(Code::NotInIndex),
            _ => None,
        }
    }
}

/// That the index of `root` lacks the folder of a text that was `read` so, for people.
pub(crate) fn no_folder(root: &Path, read: &HowRead) -> String {
    let folder = shown(Path::new(read.below().unwrap_or_default())); // Dropped: it names one.
    format!("the index of {} has no folder {folder}", shown(root))
}

/// What the line of an error says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Told {
    pub words: String,
    pub code: Option<Code>,
    /// How the index stood, as in an answer. Only with [`Code::NotInIndex`] so far.
    pub stands: Option<(State, Status)>,
}

impl Told {
    /// The line, without its end.
    pub fn line(&self) -> String {
        let error = json!(self.words);
        let mut line = format!(r#"{{"error":{error}"#);
        if let Some(code) = self.code {
            line += &format!(r#","code":"{}""#, code.word());
        }
        if let Some((state, status)) = self.stands {
            line += &format!(r#","state":{},"status":{}"#, json!(state), json!(status));
        }
        escaped(&(line + "}")).into_owned()
    }
}

/// What kind of error an engine gave, for a program that can do something about it. The words
/// are in `docs/architecture.md`, section 7, and keep their meaning (`docs/versions.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Code {
    /// `too_large`: the answer is over the engine's bound. Asked again it is the same: ask for
    /// less.
    TooLarge,
    /// `busy`: the answer waited for other large ones and its time ran out. Asking again can
    /// help, a few times at the most.
    Busy,
    /// `unsupported`: the text holds something that this engine has not built, which the
    /// words name. Asked again it is the same. In quotes its letters are looked for.
    Unsupported,
    /// `not_in_index`: the text names a folder that the index does not have. Whether it is on
    /// the disk is not known. The error says how the index stood: asking again can help while
    /// it is not whole.
    NotInIndex,
}

impl Code {
    const ALL: [Code; 4] = [
        Code::TooLarge,
        Code::Busy,
        Code::Unsupported,
        Code::NotInIndex,
    ];

    /// As it stands in a line.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Code::TooLarge => "too_large",
            Code::Busy => "busy",
            Code::Unsupported => "unsupported",
            Code::NotInIndex => "not_in_index",
        }
    }

    /// `None` for a word that this program does not know: it is taken as if there were none.
    pub(crate) fn of(word: &str) -> Option<Self> {
        Code::ALL.into_iter().find(|code| code.word() == word)
    }
}

/// Why the engine could not answer, if its `line` has the field for it, whatever that holds;
/// with the code and how the index stood, if the line has them in words that this program knows.
pub(crate) fn refusal_in(line: &[u8]) -> Result<Option<Told>, serde_json::Error> {
    /// An `Option` alone would take a `null` for a field that is not there.
    fn there<'de, D: Deserializer<'de>>(from: D) -> Result<Option<serde_json::Value>, D::Error> {
        Deserialize::deserialize(from).map(Some)
    }
    #[derive(Deserialize)]
    struct Answered {
        #[serde(default, deserialize_with = "there")]
        error: Option<serde_json::Value>,
        /// Of any form: a later engine may say more than a word.
        #[serde(default)]
        code: serde_json::Value,
        #[serde(default)]
        state: serde_json::Value,
        #[serde(default)]
        status: serde_json::Value,
    }
    let read: Answered = serde_json::from_slice(line)?;
    let state = State::deserialize(read.state).ok(); // Dropped: as a code that is not known.
    let status = Status::deserialize(read.status).ok(); // Dropped: the same.
    Ok(read.error.map(|why| Told {
        words: why.as_str().unwrap_or("it does not say why").into(),
        code: read.code.as_str().and_then(Code::of),
        stands: state.zip(status),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// The first line of 0.1.0 had no `version`, and its client reads the line as this older
    /// form of `Hello`. Each can read the other's line, so the field alone did not raise the
    /// protocol's number. Since protocol 2 the two refuse each other by that number.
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

    /// A client from before 0.2.0 reads the answer to `status` as this, and passes over the two
    /// new fields, so these alone did not raise the protocol's number.
    #[test]
    fn a_status_that_names_the_version_is_read_by_an_older_client() -> TestResult {
        #[derive(Deserialize)]
        struct Older {
            status: Status,
            state: State,
            entries: usize,
            marker: Option<String>,
            events: u64,
            lost: u64,
        }
        let none = Problems::default;
        let report = Report {
            trust: Trust::judge(None, none(), none(), ()),
            entries: 2,
            marker: Some("m".into()),
            events: 3,
            lost: 4,
            version: Some(VERSION.into()),
            protocol: Some(PROTOCOL),
            process: None,
            scan_began: None,
            scan_ms: None,
        };
        let line = to_line(&report, usize::MAX, "")?;
        assert_eq!(refusal_in(&line)?, None);
        let older: Older = serde_json::from_slice(&line)?;
        assert_eq!(
            (older.status, older.state),
            (Status::Complete, State::Saved)
        );
        assert_eq!((older.entries, older.marker.as_deref()), (2, Some("m")));
        assert_eq!((older.events, older.lost), (3, 4));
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
        assert_eq!(refusal_in(added.as_bytes())?, None);
        assert!(refusal_in(line("live", r#","error":0"#).as_bytes())?.is_some());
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

    /// Else an answer that fits would be refused by the count of its rows.
    #[test]
    fn no_row_and_no_problem_is_shorter_than_the_least() -> TestResult {
        let length = |value: &dyn Fn() -> serde_json::Result<String>| value().map(|s| s.len());
        for (kind, size) in [
            (Kind::File, Some(0)),
            (Kind::File, None),
            (Kind::Folder, None),
            (Kind::Link, None),
            (Kind::Other, None),
        ] {
            let modified = 0;
            let entry = crate::Entry::new(kind, size, modified);
            let path = "a".into();
            let row = Row::new(path, entry);
            assert!(
                length(&|| serde_json::to_string(&row))? >= LEAST_ROW,
                "{row:?}"
            );
        }
        let (path, error) = (PathBuf::new(), String::new());
        let problem = Problem::new(path, error);
        assert_eq!(length(&|| serde_json::to_string(&problem))?, LEAST_PROBLEM);
        Ok(())
    }

    /// The short way to write a row gives what `serde` does, for every kind, for numbers at the
    /// edges and for each character that is written as another.
    #[test]
    fn a_row_is_written_as_by_serde() -> TestResult {
        let mut paths: Vec<PathBuf> = vec!["a".into(), Path::new("a b").join("\u{e9}~")];
        paths.extend(
            (0..0x100u32)
                .chain([0x202e, 0xfeff, 0x1f600])
                .filter_map(|n| Some(Path::new("x").join(format!("{}y", char::from_u32(n)?)))),
        );
        for path in paths {
            for kind in [Kind::File, Kind::Folder, Kind::Link, Kind::Other] {
                for size in [None, Some(0), Some(9), Some(10), Some(u64::MAX)] {
                    for modified in [0, 9, 10, 99_999, 100_000, i64::MAX, -1, i64::MIN] {
                        let entry = crate::Entry::new(kind, size, modified);
                        let path = path.clone();
                        let row = Row::new(path, entry);
                        let (mut short, mut long) = (Vec::new(), Vec::new());
                        write_row(&mut short, &row)?;
                        write_json(&mut long, &row)?;
                        assert_eq!(short, long, "{row:?}");
                        assert_eq!(serde_json::from_slice::<Row>(&short)?, row);
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn an_error_is_told_by_its_field_wherever_it_stands() -> TestResult {
        for line in [
            &Refusal::NotUnderstood("no".into()).line()[..],
            br#"{"error":"request not understood: no","code":"later"}"#,
            br#"{"since":[1,{"a":2}],"error":"request not understood: no"}"#,
            br#" { "error" : "request not understood: no", "since" : 1 } "#,
        ] {
            let (said, why) = (String::from_utf8_lossy(line), refusal_in(line)?);
            let words = why.map(|told| told.words);
            assert_eq!(
                words.as_deref(),
                Some("request not understood: no"),
                "{said}"
            );
        }
        // An answer with a row that has this name is none.
        assert_eq!(
            refusal_in(br#"{"total":1,"results":[{"path":"error"}]}"#)?,
            None
        );
        Ok(())
    }

    /// That the folder can still be there is said only of an index that is not whole.
    #[test]
    fn an_error_about_a_folder_is_byte_for_byte_this() -> TestResult {
        let read = HowRead::deserialize(json!({ "below": "/srv/x\u{202e}" }))?;
        for (state, status, more) in [
            (State::Live, Status::Complete, ""),
            (
                State::Scanning,
                Status::Partial,
                "; the index is not whole, so the folder can still be there",
            ),
        ] {
            let why = no_folder(Path::new("/srv"), &read);
            let line = Refusal::NotInIndex(why, (state, status)).line();
            let (state, status) = (json!(state), json!(status));
            let expected = format!(
                r#"{{"error":"the index of /srv has no folder \"/srv/x\\u{{202e}}\"; a folder is named in full, by the root as it was given or as the system resolves it{more}","code":"not_in_index","state":{state},"status":{status}}}"#
            );
            assert_eq!(String::from_utf8(line.clone())?, format!("{expected}\n"));
            let told = refusal_in(&line)?.ok_or("no error")?;
            assert_eq!(told.line(), expected);
        }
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
        let line = String::from_utf8(Refusal::Busy(5).line())?;
        let expected = r#"{"error":"other large answers came first, and the 5 seconds for this one ran out; ask again, or for less, with limit and problems","code":"busy"}"#;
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
