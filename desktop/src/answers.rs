//! What an engine says, read from its lines: the first line, the answer to `status`, the
//! answer to a search, and an error in place of either. No input or output.
//!
//! The library has no typed client yet (task W39 of phase three), so the fields are read
//! here. A field this window does not know is passed over, and a state or reason it does
//! not know is kept as its word and shown as that, so a newer engine of the same protocol
//! version is not refused for saying more. A row and a problem are the library's own types,
//! which read a path that is not Unicode exactly.

use std::path::PathBuf;

use kojast::{Problems, Row, View};
use serde::Deserialize;
use serde::de::DeserializeOwned;

/// The version of the protocol this window speaks.
pub const PROTOCOL: u32 = 1;

/// The first line of an engine.
#[derive(Debug, Deserialize)]
pub struct Hello {
    /// The root as its user wrote it, made absolute.
    pub watching: Shown,
    /// The version of the protocol.
    pub protocol: u32,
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
}

/// What a line of the engine is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said<T> {
    /// What was asked for.
    Answer(T),
    /// The engine's reason for not answering, in its words.
    Refused(String),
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
        Ok(Some(why)) if is_object => Ok(Said::Refused(why)),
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

/// Whether the engine's reason for not answering is that the answer would be too large to
/// send. The protocol has only the words (`Refusal` in `kojast`), so they are looked at.
pub fn is_too_large(refusal: &str) -> bool {
    refusal.starts_with("the answer would be larger than")
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), String>;

    const NONE: &str = r#"{"count":0,"first":[]}"#;

    fn answer<T: Line>(line: &str) -> Result<T, String> {
        match read(line.as_bytes())? {
            Said::Answer(answer) => Ok(answer),
            Said::Refused(why) => Err(format!("refused: {why}")),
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

    /// The engine's error has one field; whatever kind of answer was expected, it is read
    /// as the refusal it is.
    #[test]
    fn an_error_in_place_of_an_answer_is_a_refusal() -> TestResult {
        let line = "{\"error\":\"the search was stopped after 5 seconds\"}\n";
        let stopped = Said::Refused("the search was stopped after 5 seconds".to_string());
        assert_eq!(read::<Found>(line.as_bytes())?, stopped);
        assert_eq!(read::<Report>(line.as_bytes())?, stopped.clone_as());
        // The key alone makes it one.
        let said = read::<Report>(br#"{"error":null}"#)?;
        assert_eq!(said, Said::Refused("it does not say why".into()));
        Ok(())
    }

    impl Said<Found> {
        fn clone_as(&self) -> Said<Report> {
            match self {
                Said::Refused(why) => Said::Refused(why.clone()),
                Said::Answer(_) => Said::Refused(String::new()),
            }
        }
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

    /// The words are those of `Refusal::AnswerTooLarge` in `kojast`.
    #[test]
    fn an_answer_too_large_is_told_from_other_refusals() {
        assert!(is_too_large(
            "the answer would be larger than 33554432 bytes; ask for less, with limit and problems"
        ));
        assert!(!is_too_large("the search was stopped after 5 seconds"));
    }
}
