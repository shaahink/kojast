//! The rules of the window's code that a test can read from its files: those of
//! `tracker/desktop/plan.md`, sections 4 and 5. Each rule is shown to see its fault, on a
//! made-up text, beside what it finds in the files.

use std::path::{Path, PathBuf};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Every Rust file below `desktop/src`, with its text.
fn sources() -> std::io::Result<Vec<(PathBuf, String)>> {
    let mut found = Vec::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|ending| ending == "rs") {
                let text = std::fs::read_to_string(&path)?;
                found.push((path, text));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Whether `text` begins with the name `PROTOCOL` and nothing more of a name after it.
fn names_the_constant(text: &str) -> bool {
    let after = text.trim_start().strip_prefix("PROTOCOL");
    let goes_on = |letter: char| letter.is_alphanumeric() || letter == '_';
    after.is_some_and(|after| !after.starts_with(goes_on))
}

/// The part of a name or a number that `text` ends with, or begins with.
fn word_at(text: &str, at_the_end: bool) -> &str {
    let is_of_a_word = |letter: char| letter.is_alphanumeric() || "_.:".contains(letter);
    let text = text.trim();
    match at_the_end {
        true => {
            let before = text.trim_end_matches(is_of_a_word).len();
            &text[before..]
        }
        false => {
            let rest = text.trim_start_matches(is_of_a_word);
            &text[..text.len() - rest.len()]
        }
    }
}

/// Whether a line compares a protocol with a number that is written out, on either side of
/// `==` or `!=`.
fn compares_with_a_written_number(line: &str) -> bool {
    let is_number = |word: &str| word.starts_with(|letter: char| letter.is_ascii_digit());
    let is_protocol = |word: &str| word.to_lowercase().contains("protocol");
    ["==", "!="].iter().any(|sign| {
        let mut sides = line.split(sign);
        let Some(mut left) = sides.next() else {
            return false;
        };
        sides.any(|right| {
            let (before, after) = (word_at(left, true), word_at(right, false));
            left = right;
            (is_protocol(before) && is_number(after)) || (is_number(before) && is_protocol(after))
        })
    })
}

/// The lines of a source text that give the window a number of the protocol of its own: a
/// constant or a static named `PROTOCOL`, or a protocol compared with a written number.
fn own_protocol_numbers(text: &str) -> Vec<&str> {
    let declares = |line: &str| {
        ["const ", "static "].iter().any(|kind| {
            let mut after = line.split(kind).skip(1);
            after.any(names_the_constant)
        })
    };
    let lines = text.lines();
    lines
        .filter(|line| declares(line) || compares_with_a_written_number(line))
        .collect()
}

/// The window takes the number from the library, `kojast::PROTOCOL`, and is built against
/// the `crates/` of the same commit: so its number is the engine's by construction, and no
/// check of the product has to read the window's source for it (DK1p).
#[test]
fn the_window_has_no_protocol_number_of_its_own() -> TestResult {
    let mut wrong = Vec::new();
    let sources = sources()?;
    assert!(
        sources.len() > 10,
        "only {} files were found",
        sources.len()
    );
    for (path, text) in &sources {
        for line in own_protocol_numbers(text) {
            wrong.push(format!("{}: {}", path.display(), line.trim()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let uses_the_librarys = |(_, text): &(PathBuf, String)| text.contains("kojast::PROTOCOL");
    assert!(sources.iter().any(uses_the_librarys));

    // The rule sees each way to break it, and passes over what does not.
    for broken in [
        "pub const PROTOCOL: u32 = 1;",
        "    const PROTOCOL : u32 = 1;",
        "static PROTOCOL: u32 = 1;",
        "if hello.protocol != 1 {",
        "if 2 == engine.protocol {",
        "let same = protocol == 1 && is_live;",
        "assert!(a == b && hello.protocol == 1_u32);",
    ] {
        assert_eq!(own_protocol_numbers(broken).len(), 1, "{broken}");
    }
    for sound in [
        "if hello.protocol != kojast::PROTOCOL {",
        "let other = kojast::PROTOCOL + 1;",
        "const PROTOCOLS: u32 = 2;",
        "const PROTOCOL_NAME: &str = \"one\";",
        "if entries == 1 && hello.protocol == theirs {",
        "/// The version of the protocol.",
    ] {
        assert!(own_protocol_numbers(sound).is_empty(), "{sound}");
    }
    Ok(())
}
