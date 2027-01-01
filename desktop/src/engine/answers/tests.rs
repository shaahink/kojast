//! The tests of `answers.rs`: lines of the engine as it writes them, and what is read of them.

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
