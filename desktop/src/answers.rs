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
mod tests {
    use super::*;

    type TestResult = Result<(), String>;

    const NONE: &str = r#"{"count":0,"first":[]}"#;

    fn answer<T: Line>(line: &str) -> Result<T, String> {
        match read(line.as_bytes())? {
            Said::Answer(answer) => Ok(answer),
            Said::Refused(refusal) => Err(format!("refused: {}", refusal.why)),
        }
    }

    fn refusal<T: Line>(line: &str) -> Result<Refusal, String> {
        match read::<T>(line.as_bytes())? {
            Said::Refused(refusal) => Ok(refusal),
            Said::Answer(_) => Err("an answer".into()),
        }
    }

    /// The line is that of `each_answer_is_byte_for_byte_that_of_version_1` in `kojast`.
    #[test]
    fn a_status_of_version_1_is_read() -> TestResult {
        let one = |path: &str, why: &str| {
            format!(r#"{{"count":7,"first":[{{"path":"{path}","error":"{why}"}}]}}"#)
        };
        let line = format!(
            r#"{{"status":"partial","state":"scanning","reasons":["scanning","degraded","denied","failed"],"pending":3,"unwatched_folders":{},"refused_folders":{},"failed_entries":{},"entries":2,"marker":"m","events":40,"lost":1}}"#,
            one("d", "full"),
            one("d", "no"),
            one("e", "odd")
        ) + "\n";
        let report: Report = answer(&line)?;
        assert_eq!(report.trust.completeness, Completeness::Partial);
        assert_eq!(report.trust.state, State::Scanning);
        assert_eq!(
            report.trust.reasons,
            ["scanning", "degraded", "denied", "failed"]
        );
        assert_eq!(report.trust.pending, Some(3));
        assert_eq!((report.entries, report.events, report.lost), (2, 40, 1));
        let unwatched = report.trust.unwatched.ok_or("no unwatched folders")?;
        assert_eq!((unwatched.count, unwatched.first.len()), (7, 1));
        assert_eq!(unwatched.first[0].path, PathBuf::from("d"));
        assert_eq!(unwatched.first[0].error, "full");
        assert_eq!(report.trust.refused.first[0].error, "no");
        assert_eq!(report.trust.failed.first[0].path, PathBuf::from("e"));
        Ok(())
    }

    #[test]
    fn an_answer_of_version_1_is_read_with_its_rows() -> TestResult {
        let line = format!(
            r#"{{"status":"complete","state":"live","reasons":[],"pending":0,"unwatched_folders":{NONE},"root":"r","taken_at":9,"age_seconds":0,"refused_folders":{NONE},"failed_entries":{NONE},"total":5,"truncated":true,"limit":2,"view":"tidy","hidden":3,"results":[{{"path":"a\u202e\u0001\u007f\"","kind":"file","size":5,"modified":-1}},{{"path":"b","kind":"folder","size":null,"modified":7}}]}}"#
        ) + "\n";
        let found: Found = answer(&line)?;
        assert_eq!(found.trust.completeness, Completeness::Complete);
        assert_eq!(found.trust.state, State::Live);
        assert_eq!(found.trust.pending, Some(0));
        assert_eq!(found.root, PathBuf::from("r"));
        assert_eq!((found.taken_at, found.age_seconds), (9, 0));
        assert_eq!((found.total, found.truncated, found.limit), (5, true, 2));
        assert_eq!((found.view, found.hidden), (View::Tidy, 3));
        assert_eq!(found.rows.len(), 2);
        assert_eq!(found.rows[0].path, PathBuf::from("a\u{202e}\u{1}\u{7f}\""));
        assert_eq!(found.rows[0].entry.size, Some(5));
        assert_eq!(found.rows[0].entry.modified, -1);
        assert_eq!(found.rows[1].entry.kind, kojast::Kind::Folder);
        assert_eq!(found.rows[1].entry.size, None);
        Ok(())
    }

    /// A saved index has neither: nobody follows it.
    #[test]
    fn an_answer_of_a_saved_index_is_read() -> TestResult {
        let line = format!(
            r#"{{"status":"complete","state":"saved","reasons":[],"pending":null,"unwatched_folders":null,"root":"r","taken_at":1,"age_seconds":8,"refused_folders":{NONE},"failed_entries":{NONE},"total":0,"truncated":false,"limit":1,"view":"all","hidden":0,"results":[]}}"#
        );
        let found: Found = answer(&line)?;
        assert_eq!(found.trust.state, State::Saved);
        assert_eq!((found.trust.pending, found.trust.unwatched), (None, None));
        assert_eq!(found.age_seconds, 8);
        Ok(())
    }

    /// A name that is not valid Unicode, as the engine of this system writes it.
    fn odd() -> (std::ffi::OsString, &'static str) {
        #[cfg(unix)]
        return (
            std::os::unix::ffi::OsStringExt::from_vec(vec![b'b', 0xFF]),
            r#"{"bytes":[98,255]}"#,
        );
        #[cfg(windows)]
        return (
            std::os::windows::ffi::OsStringExt::from_wide(&[0x62, 0xD800]),
            r#"{"units":[98,55296]}"#,
        );
    }

    #[test]
    fn a_name_that_is_not_unicode_is_read_exactly() -> TestResult {
        let (odd, json) = odd();
        let line = format!(
            r#"{{"status":"complete","state":"live","reasons":[],"pending":0,"unwatched_folders":{NONE},"root":{json},"taken_at":9,"age_seconds":0,"refused_folders":{NONE},"failed_entries":{NONE},"total":1,"truncated":false,"limit":0,"view":"all","hidden":0,"results":[{{"path":{json},"kind":"link","size":null,"modified":7}}]}}"#
        );
        let found: Found = answer(&line)?;
        assert_eq!(found.root, PathBuf::from(&odd));
        assert_eq!(found.rows[0].path, PathBuf::from(&odd));
        let hello = format!(r#"{{"watching":{json},"resolved":{json},"protocol":1}}"#);
        let hello: Hello = answer(&hello)?;
        assert_eq!(hello.watching, Shown(PathBuf::from(&odd)));
        Ok(())
    }

    #[test]
    fn the_first_line_is_read() -> TestResult {
        let line = "{\"watching\":\"made up\",\"resolved\":\"made up\",\"protocol\":2}\n";
        let hello: Hello = answer(line)?;
        assert_eq!(hello.watching, Shown(PathBuf::from("made up")));
        assert_eq!(hello.protocol, 2);
        Ok(())
    }

    /// An engine since 0.2.0 names its version in its first line and in its status; one
    /// before does not, and is read all the same. Another protocol may give the field any
    /// form: its number must still be read, to refuse it by that.
    #[test]
    fn the_version_of_the_first_line_is_kept() -> TestResult {
        let line = |version: &str| {
            format!(r#"{{"watching":"made up","resolved":"made up","protocol":1{version}}}"#)
        };
        let hello: Hello = answer(&line(r#","version":"0.2.0-dev""#))?;
        assert_eq!(hello.version.as_deref(), Some("0.2.0-dev"));
        let older: Hello = answer(&line(""))?;
        assert_eq!((older.version, older.protocol), (None, 1));
        let other: Hello = answer(&line(r#","version":{"major":3}"#))?;
        assert_eq!((other.version, other.protocol), (None, 1));

        let status = |versions: &str| {
            format!(
                r#"{{"status":"complete","state":"live","reasons":[],"pending":0,"unwatched_folders":{NONE},"refused_folders":{NONE},"failed_entries":{NONE},"entries":2,"marker":null,"events":0,"lost":0{versions}}}"#
            )
        };
        let report: Report = answer(&status(r#","version":"0.2.0-dev","protocol":1"#))?;
        assert_eq!(report.version.as_deref(), Some("0.2.0-dev"));
        assert_eq!(report.protocol, Some(1));
        let older: Report = answer(&status(""))?;
        assert_eq!((older.version, older.protocol), (None, None));
        Ok(())
    }

    /// The engine's error has one field; whatever kind of answer was expected, it is read
    /// as the refusal it is.
    #[test]
    fn an_error_in_place_of_an_answer_is_a_refusal() -> TestResult {
        let line = "{\"error\":\"the search was stopped after 5 seconds\"}\n";
        let stopped = Refusal {
            why: "the search was stopped after 5 seconds".into(),
            code: None,
        };
        assert_eq!(refusal::<Found>(line)?, stopped);
        assert_eq!(refusal::<Report>(line)?, stopped);
        // The key alone makes it one.
        let said = refusal::<Report>(r#"{"error":null}"#)?;
        assert_eq!(said.why, "it does not say why");
        Ok(())
    }

    /// The words are for people and may change; the code stays (`Refusal::code` in `kojast`).
    #[test]
    fn a_refusal_is_told_by_its_code_whatever_its_words() -> TestResult {
        let coded = |words: &str, code: &str| {
            refusal::<Found>(&format!(r#"{{"error":"{words}","code":"{code}"}}"#))
        };
        assert_eq!(
            coded("in other words", "too_large")?.code,
            Some(Code::TooLarge)
        );
        assert_eq!(coded("come back later", "busy")?.code, Some(Code::Busy));
        assert_eq!(coded("come back later", "busy")?.why, "come back later");
        // The words of an answer too large, from an engine older than the code: no kind.
        let words = "the answer would be larger than 33554432 bytes; ask for less";
        let older = refusal::<Found>(&format!(r#"{{"error":"{words}"}}"#))?;
        assert_eq!(older.code, None);
        assert_eq!(coded(words, "busy")?.code, Some(Code::Busy));
        Ok(())
    }

    /// A code of a later engine is no kind this window knows: the words are all it has.
    #[test]
    fn an_error_with_a_code_it_does_not_know_is_shown_by_its_words() -> TestResult {
        let later =
            refusal::<Found>(r#"{"error":"below a folder is not built","code":"unsupported"}"#)?;
        assert_eq!(later.why, "below a folder is not built");
        assert_eq!(later.code, None);
        let odd = refusal::<Report>(r#"{"error":"no","code":7}"#)?;
        assert_eq!((odd.why.as_str(), odd.code), ("no", None));
        Ok(())
    }

    /// Protocol 1 has no such field; an engine that says how it read the text sends it
    /// (`tracker/desktop/plan.md`, DK-E2a), and a window that does not know its form yet
    /// still sees that it is there.
    #[test]
    fn an_answer_says_whether_it_tells_how_it_was_read() -> TestResult {
        let line = |read: &str| {
            format!(
                r#"{{"status":"complete","state":"live","reasons":[],"pending":0,"unwatched_folders":{NONE},"root":"r","taken_at":9,"age_seconds":0,"refused_folders":{NONE},"failed_entries":{NONE},"total":0,"truncated":false,"limit":2,"view":"all","hidden":0,"results":[]{read}}}"#
            )
        };
        assert!(!answer::<Found>(&line(""))?.says_how_read);
        assert!(answer::<Found>(&line(r#","read":{"words":["a"]}"#))?.says_how_read);
        Ok(())
    }

    #[test]
    fn words_and_fields_of_a_later_engine_are_kept_or_passed_over() -> TestResult {
        let line = format!(
            r#"{{"status":"doubtful","state":"asleep","reasons":["tired"],"pending":0,"unwatched_folders":{NONE},"refused_folders":{NONE},"failed_entries":{NONE},"entries":2,"marker":null,"events":0,"lost":0,"scan_seconds":1.5}}"#
        );
        let report: Report = answer(&line)?;
        assert_eq!(
            report.trust.completeness,
            Completeness::Other("doubtful".into())
        );
        assert_eq!(report.trust.state, State::Other("asleep".into()));
        assert_eq!(report.trust.reasons, ["tired"]);
        Ok(())
    }

    #[test]
    fn a_line_that_is_no_answer_is_an_error_that_says_so() {
        for (line, part) in [
            (&b""[..], "empty"),
            (b"\n", "empty"),
            (b"kojast: something on the wrong pipe\n", "not JSON"),
            (br#"{"status":"complete""#, "not JSON"),
            (br#"{"status":"complete"}"#, "missing field"),
            (b"[1,2]\n", "not an answer"),
            (b"\xff\xfe\n", "not JSON"),
        ] {
            let said = read::<Report>(line).map(|_| ());
            let shown = String::from_utf8_lossy(line);
            assert!(
                said.as_ref().is_err_and(|why| why.contains(part)),
                "{shown:?}: {said:?}"
            );
        }
    }
}
