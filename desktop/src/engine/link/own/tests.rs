//! The tests of `engine/link/own.rs`.

use super::*;

/// An engine that says `line` first, and nothing after it.
fn says(line: String) -> Own {
    let output = std::io::Cursor::new(format!("{line}\n").into_bytes());
    Own::without_process(Talk::over(std::io::sink(), output))
}

fn first_line(protocol: u32, version: &str) -> String {
    format!(r#"{{"watching":"made up","resolved":"made up","protocol":{protocol}{version}}}"#)
}

/// The window's number is the library's: an engine of the next one is not asked, and the
/// message names both sides, each with its number and its version.
#[test]
fn an_engine_of_another_protocol_is_refused_with_both_numbers() {
    let other = kojast::PROTOCOL + 1;
    let program = Path::new("made up/kojast");
    let greeted = says(first_line(other, r#","version":"9.8.7""#)).greet(program);
    let why = greeted
        .map(|hello| hello.protocol)
        .err()
        .unwrap_or_default();
    let (theirs, ours) = why.split_once("; this window").unwrap_or_default();
    assert!(
        theirs.ends_with(&format!(
            "speaks version {other} of the protocol and is kojast 9.8.7"
        )),
        "{why}"
    );
    let this = format!(
        " speaks version {} and is kojast-desktop {}.",
        kojast::PROTOCOL,
        crate::VERSION
    );
    assert!(ours.starts_with(&this), "{why}");

    // One that does not name its version is named as such.
    let greeted = says(first_line(other, "")).greet(program);
    let why = greeted
        .map(|hello| hello.protocol)
        .err()
        .unwrap_or_default();
    assert!(
        why.contains("and does not name its version; this window"),
        "{why}"
    );

    // The same number is greeted, with its version or without.
    let greeted = says(first_line(kojast::PROTOCOL, r#","version":"9.8.7""#)).greet(program);
    assert_eq!(
        greeted.map(|hello| hello.version),
        Ok(Some("9.8.7".to_string()))
    );
    let greeted = says(first_line(kojast::PROTOCOL, "")).greet(program);
    assert_eq!(greeted.map(|hello| hello.version), Ok(None));
}
