//! What an engine says, read from its lines: the first line, the answer to `status`, the
//! answer to a search, and an error in place of either. No input or output.
//!
//! The library has no typed client yet (task W39, in `tracker/desktop/plan.md`), so the
//! fields are read here, and this is the one file of the window that reads a line. A field
//! this window does not know is passed over, and a state or reason it does not know is kept
//! as its word and shown as that, so a newer engine of the same protocol version is not
//! refused for saying more. A row and a problem are the library's own types, which read a
//! path that is not Unicode exactly. The number of the protocol is the library's,
//! `kojast::PROTOCOL`: the window has none of its own.

use std::path::PathBuf;

use kojast::{Problems, Row, View};
use serde::Deserialize;
use serde::de::DeserializeOwned;

/// The first line of an engine.
#[derive(Debug, Deserialize)]
pub struct Hello {
    /// The root as its user wrote it, made absolute.
    pub watching: Shown,
    /// The version of the protocol.
    pub protocol: u32,
    /// The version of the engine's program, for showing. `None` from an engine before 0.2.0,
    /// which does not say it.
    #[serde(default, deserialize_with = "text_if_any")]
    pub version: Option<String>,
}

/// A field that is a text in this protocol. An engine of another protocol may give it any
/// form, and is then refused for its number, not for this field.
fn text_if_any<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    let value = serde_json::Value::deserialize(from)?;
    Ok(value.as_str().map(str::to_string))
}

/// A path as the engine writes it: a string, or the system's raw numbers where the path
/// is not Unicode (`exact_path.rs` in `kojast-core`, which the library does not export).
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Text(String),
    Bytes {
        #[cfg_attr(not(unix), expect(dead_code, reason = "read where paths are bytes"))]
        bytes: Vec<u8>,
    },
    Units {
        #[cfg_attr(not(windows), expect(dead_code, reason = "read where paths are units"))]
        units: Vec<u16>,
    },
}

/// A path of the engine that stands alone in a line, read exactly.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Written")]
pub struct Shown(pub PathBuf);

impl TryFrom<Written> for Shown {
    type Error = &'static str;

    fn try_from(written: Written) -> Result<Self, Self::Error> {
        match written {
            Written::Text(text) => Ok(Shown(text.into())),
            #[cfg(windows)]
            Written::Units { units } => {
                use std::os::windows::ffi::OsStringExt;
                Ok(Shown(std::ffi::OsString::from_wide(&units).into()))
            }
            #[cfg(unix)]
            Written::Bytes { bytes } => {
                use std::os::unix::ffi::OsStringExt;
                Ok(Shown(std::ffi::OsString::from_vec(bytes).into()))
            }
            #[allow(unreachable_patterns)]
            Written::Bytes { .. } | Written::Units { .. } => {
                Err("a path was written on another system")
            }
        }
    }
}

/// Whether anything may be missing from the index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Completeness {
    /// No reason applies.
    Complete,
    /// Something may be missing; the reasons say why.
    Partial,
    /// A word of a later engine.
    Other(String),
}

/// How the index relates to the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// The first scan is not over.
    Scanning,
    /// Folders wait to be listed again, or events wait to be applied.
    Behind,
    /// Some folders cannot be watched.
    Degraded,
    /// Followed, and nothing waits.
    Live,
    /// Loaded from a file and followed by nobody.
    Saved,
    /// A word of a later engine.
    Other(String),
}

/// How far the index can be trusted: the fields every answer has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trust {
    /// Whether anything may be missing.
    pub completeness: Completeness,
    /// How the index relates to the disk.
    pub state: State,
    /// Why something may be missing, in the engine's words: `scanning`, `behind`,
    /// `degraded`, `denied`, `failed`.
    pub reasons: Vec<String>,
    /// Folders and batches of events that wait. `None` for a saved index.
    pub pending: Option<u64>,
    /// Folders whose changes are not seen. `None` for a saved index.
    pub unwatched: Option<Problems>,
    /// Folders that could not be listed.
    pub refused: Problems,
    /// Entries whose details could not be read.
    pub failed: Problems,
}

/// The answer to `status`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// How far the index can be trusted.
    pub trust: Trust,
    /// How many entries the index holds.
    pub entries: u64,
    /// Events applied so far.
    pub events: u64,
    /// How many times the feed lost events, each answered by listing the root again.
    pub lost: u64,
    /// The version of the engine's program and of its protocol, for a window that has not
    /// seen its first line. `None` from an engine that does not say them.
    pub version: Option<String>,
    /// See `version`.
    pub protocol: Option<u32>,
}

/// The answer to a search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// How far it can be trusted.
    pub trust: Trust,
    /// The indexed folder; the path of every row is relative to it.
    pub root: PathBuf,
    /// The last moment, in seconds since 1970 UTC, at which the index is known to have had
    /// everything it can see.
    pub taken_at: i64,
    /// Seconds since then.
    pub age_seconds: i64,
    /// How many entries match and are not hidden.
    pub total: u64,
    /// Whether there are more matches than rows.
    pub truncated: bool,
    /// The limit the engine applied.
    pub limit: u64,
    /// The view the engine applied.
    pub view: View,
    /// How many more match and are hidden by the view.
    pub hidden: u64,
    /// The first rows, in the order asked for.
    pub rows: Vec<Row>,
    /// Whether the answer says how the engine read the text (its field `read`). An engine
    /// that says it takes no sign for plain letters without saying so.
    pub says_how_read: bool,
}

/// What a line of the engine is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said<T> {
    /// What was asked for.
    Answer(T),
    /// The engine's error in place of an answer.
    Refused(Refusal),
}

/// An error of the engine: its words, and what a program can read of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The engine's words, for people. They may change from one engine to the next.
    pub why: String,
    /// The kind, if the engine names one that this window knows. A code it does not know is
    /// taken as if there were none (`docs/versions.md`), and the error is shown by its words.
    pub code: Option<Code>,
}

/// The kinds of error this window does something about (`docs/architecture.md`, section 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// The answer is over the engine's bound. Asked again it is the same.
    TooLarge,
    /// The answer waited for other large ones until its time ran out. Asking again can help.
    Busy,
}

impl Refusal {
    /// The refusal in `line`, whose words the library has read already.
    fn of(why: String, line: &[u8]) -> Self {
        #[derive(Deserialize)]
        struct Coded {
            #[serde(default)]
            code: serde_json::Value,
        }
        // Dropped: why the code cannot be read. The line is an error either way.
        let coded = serde_json::from_slice::<Coded>(line).ok();
        let code = match coded.as_ref().and_then(|coded| coded.code.as_str()) {
            Some("too_large") => Some(Code::TooLarge),
            Some("busy") => Some(Code::Busy),
            _ => None,
        };
        Refusal { why, code }
    }
}

/// Reads one line of an engine: an answer of the kind `T`, or the error it holds instead.
/// The error of this function says what is wrong with the line, for a person.
pub fn read<T: Line>(line: &[u8]) -> Result<Said<T>, String> {
    if line.iter().all(u8::is_ascii_whitespace) {
        return Err("the line is empty".into());
    }
    // An answer is read once. Only a line that is none is looked at again, for its error.
    let wrong = match serde_json::from_slice::<T::Fields>(line) {
        Ok(fields) => return Ok(Said::Answer(T::of(fields))),
        Err(wrong) => wrong,
    };
    if !wrong.is_data() {
        return Err(format!("the line is not JSON: {wrong}"));
    }
    let is_object = line.trim_ascii_start().starts_with(b"{");
    match kojast::error_in(line) {
        Ok(Some(why)) if is_object => Ok(Said::Refused(Refusal::of(why, line))),
        _ if is_object => Err(format!(
            "the line is not the answer that was expected: {wrong}"
        )),
        _ => Err("the line is not an answer: it is JSON, but no object".into()),
    }
}

/// A kind of line: how it is made from the fields as the engine writes them.
pub trait Line: Sized {
    /// The fields, as `serde` reads them.
    type Fields: DeserializeOwned;
    /// The line, from its fields.
    fn of(fields: Self::Fields) -> Self;
}

impl Line for Hello {
    type Fields = Hello;

    fn of(fields: Hello) -> Self {
        fields
    }
}

/// The fields of the answer to `status` that this window reads. The seven of `Trust` are
/// written out here and below and not shared through `flatten`, which would have `serde`
/// keep every row of an answer twice while it reads.
#[derive(Deserialize)]
pub struct ReportFields {
    status: String,
    state: String,
    reasons: Vec<String>,
    pending: Option<u64>,
    unwatched_folders: Option<Problems>,
    refused_folders: Problems,
    failed_entries: Problems,
    entries: u64,
    events: u64,
    lost: u64,
    #[serde(default, deserialize_with = "text_if_any")]
    version: Option<String>,
    #[serde(default)]
    protocol: Option<u32>,
}

impl Line for Report {
    type Fields = ReportFields;

    fn of(fields: ReportFields) -> Self {
        Report {
            trust: Trust::of(
                &fields.status,
                &fields.state,
                fields.reasons,
                fields.pending,
                fields.unwatched_folders,
                fields.refused_folders,
                fields.failed_entries,
            ),
            entries: fields.entries,
            events: fields.events,
            lost: fields.lost,
            version: fields.version,
            protocol: fields.protocol,
        }
    }
}

/// The fields of the answer to a search.
#[derive(Deserialize)]
pub struct FoundFields {
    status: String,
    state: String,
    reasons: Vec<String>,
    pending: Option<u64>,
    unwatched_folders: Option<Problems>,
    refused_folders: Problems,
    failed_entries: Problems,
    root: Shown,
    taken_at: i64,
    age_seconds: i64,
    total: u64,
    truncated: bool,
    limit: u64,
    view: View,
    hidden: u64,
    results: Vec<Row>,
    /// Passed over but for whether it is there.
    #[serde(default)]
    read: Option<serde::de::IgnoredAny>,
}

impl Line for Found {
    type Fields = FoundFields;

    fn of(fields: FoundFields) -> Self {
        Found {
            trust: Trust::of(
                &fields.status,
                &fields.state,
                fields.reasons,
                fields.pending,
                fields.unwatched_folders,
                fields.refused_folders,
                fields.failed_entries,
            ),
            root: fields.root.0,
            taken_at: fields.taken_at,
            age_seconds: fields.age_seconds,
            total: fields.total,
            truncated: fields.truncated,
            limit: fields.limit,
            view: fields.view,
            hidden: fields.hidden,
            rows: fields.results,
            says_how_read: fields.read.is_some(),
        }
    }
}

impl Trust {
    #[allow(clippy::too_many_arguments)] // The seven fields, once.
    fn of(
        status: &str,
        state: &str,
        reasons: Vec<String>,
        pending: Option<u64>,
        unwatched: Option<Problems>,
        refused: Problems,
        failed: Problems,
    ) -> Self {
        Trust {
            completeness: match status {
                "complete" => Completeness::Complete,
                "partial" => Completeness::Partial,
                other => Completeness::Other(other.into()),
            },
            state: match state {
                "scanning" => State::Scanning,
                "behind" => State::Behind,
                "degraded" => State::Degraded,
                "live" => State::Live,
                "saved" => State::Saved,
                other => State::Other(other.into()),
            },
            reasons,
            pending,
            unwatched,
            refused,
            failed,
        }
    }
}

#[cfg(test)]
mod tests;
