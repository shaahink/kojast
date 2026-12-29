//! Keeps the rule "no fact test, no reliance" (`TRACKER.md`): code that relies on what a
//! system does names the test for it, and this checks that the test exists.
//!
//! A citation is a name in backticks in a comment, made of lower-case words with four or
//! more joined by `_`. Every such name must be that of a test function, so nothing else
//! is written in this form. Names of fact tests are long enough to be found by it.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Everything of ours below `folder` that can hold a citation.
fn sources(folder: &Path, all: &mut Vec<(PathBuf, String)>) -> Result<()> {
    for item in fs::read_dir(folder)? {
        let path = item?.path();
        if path.is_dir() {
            sources(&path, all)?;
        } else if ["rs", "ps1", "toml"]
            .iter()
            .any(|e| path.extension() == Some(e.as_ref()))
        {
            all.push((path.clone(), fs::read_to_string(&path)?));
        }
    }
    Ok(())
}

/// The comment in a line, if any. What follows `//` in a string counts too, which does
/// no harm.
fn comment(file: &Path, line: &str) -> Option<String> {
    let mark = if file.extension() == Some("rs".as_ref()) {
        "//"
    } else {
        "#"
    };
    line.split_once(mark)
        .map(|(_, comment)| comment.to_string())
}

fn has_the_form(name: &str) -> bool {
    let of_words = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    name.chars().all(of_words) && name.split('_').filter(|word| !word.is_empty()).count() >= 4
}

/// Names in backticks that have the form of a citation.
fn cited(comment: &str) -> Vec<&str> {
    comment
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|name| has_the_form(name))
        .collect()
}

/// The functions under `#[test]`, without the ignored ones, which prove nothing.
fn tests_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let (mut is_test, mut is_ignored) = (false, false);
    for line in text.lines().map(str::trim) {
        if line == "#[test]" {
            is_test = true;
        } else if line.starts_with("#[ignore") {
            is_ignored = true;
        } else if let Some(rest) = line.strip_prefix("fn ") {
            if is_test && !is_ignored {
                found.extend(rest.split('(').next().map(String::from));
            }
            (is_test, is_ignored) = (false, false);
        }
    }
    found
}

#[test]
fn every_test_that_a_comment_names_exists() -> Result<()> {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for folder in ["crates", "xtask"] {
        sources(&top.join(folder), &mut files)?;
    }
    let tests: BTreeSet<String> = files.iter().flat_map(|(_, text)| tests_in(text)).collect();

    let (mut count, mut wrong) = (0, Vec::new());
    for (file, text) in &files {
        let is_facts = file.to_string_lossy().ends_with("_facts.rs");
        for name in tests_in(text)
            .iter()
            .filter(|name| is_facts && !has_the_form(name))
        {
            wrong.push(format!(
                "{}: {name} is too short to be cited",
                file.display()
            ));
        }
        for (n, line) in (1..).zip(text.lines()) {
            let comment = comment(file, line).unwrap_or_default();
            for name in cited(&comment) {
                count += 1;
                if !tests.contains(name) {
                    wrong.push(format!("{}:{n}: no test {name}", file.display()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Neither side was missed altogether.
    assert!(
        count > 50 && tests.len() > 100,
        "{count} citations, {} tests",
        tests.len()
    );
    println!("{count} citations, all of tests that exist");
    Ok(())
}

#[test]
fn citations_and_tests_are_told_from_other_text() {
    let comment = "as `one_two_three_four` and `is_spelled_so`, `a_b_c_D`, `one_two_three_five`";
    assert_eq!(cited(comment), ["one_two_three_four", "one_two_three_five"]);
    let text = "#[test]\nfn a() {}\nfn b() {}\n#[cfg(unix)]\n#[test]\n#[ignore]\nfn c() {}\n\
                // #[test]\nfn d() {}\n#[test]\n#[cfg(windows)]\n    fn e() -> X {";
    assert_eq!(tests_in(text), ["a", "e"]);
}
