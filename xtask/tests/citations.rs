//! Keeps the rule "no fact test, no reliance" (`TRACKER.md`): code that relies on what a
//! system does names the test for it, and this checks that the test exists.
//!
//! A citation is a name in backticks in a comment, made of lower-case words with four or
//! more joined by `_`. Every such name must be that of a test function, so nothing else
//! is written in this form. Names of fact tests are long enough to be found by it. A shorter
//! name can be that of anything, so it only has to be a word of the code or of its strings.
//!
//! A cited test must also run on a system for which the citing line is built. A line that is
//! built for both can cite a test of one, since what it says is often about one.

mod rust_text;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::{Component, Path, PathBuf};

use rust_text::{apart, end_of_first, end_of_item, words};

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

/// The code in a line and its comment, if any. What follows `//` in a string counts as a
/// comment too, which does no harm.
fn parts<'a>(file: &Path, line: &'a str) -> (&'a str, Option<&'a str>) {
    let mark = if file.extension() == Some("rs".as_ref()) {
        "//"
    } else {
        "#"
    };
    let parts = line.split_once(mark);
    parts.map_or((line, None), |(code, comment)| (code, Some(comment)))
}

/// How many words are joined in a name, or 0 if it is no name of this kind.
fn length(name: &str) -> usize {
    let of_words = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    let words = name.split('_').filter(|word| !word.is_empty());
    if name.chars().all(of_words) {
        words.count()
    } else {
        0
    }
}

fn has_the_form(name: &str) -> bool {
    length(name) >= 4
}

/// Names in backticks that have two or more words, so also those that only may be citations.
fn cited(comment: &str) -> Vec<&str> {
    comment
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|name| length(name) >= 2)
        .collect()
}

/// The functions under `#[test]`, without the ignored ones, which prove nothing.
fn tests_in(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let (mut is_test, mut is_ignored) = (false, false);
    for (n, line) in text.lines().map(str::trim).enumerate() {
        if line == "#[test]" {
            is_test = true;
        } else if line.starts_with("#[ignore") {
            is_ignored = true;
        } else if let Some(rest) = line.strip_prefix("fn ") {
            if is_test && !is_ignored {
                found.extend(rest.split('(').next().map(|name| (n, name.into())));
            }
            (is_test, is_ignored) = (false, false);
        }
    }
    found
}

/// For which systems something is built: Linux and Windows.
type Systems = [bool; 2];

const BOTH: Systems = [true, true];
const NEITHER: Systems = [false, false];

fn and(a: Systems, b: Systems) -> Systems {
    [a[0] && b[0], a[1] && b[1]]
}

fn or(a: Systems, b: Systems) -> Systems {
    [a[0] || b[0], a[1] || b[1]]
}

/// Whether the condition of a `cfg` holds. `None` if that depends on more than the system,
/// as with `test`.
fn holds(condition: &str, is_windows: bool) -> Option<bool> {
    let condition = condition.trim().trim_end_matches(',');
    let (word, mut rest) = condition.split_once('(').unwrap_or((condition, ""));
    rest = rest.strip_suffix(')').unwrap_or(rest);
    let mut inner = Vec::new();
    while !rest.trim().is_empty() {
        let (one, after) = rest.split_at(end_of_first(rest));
        inner.push(holds(one, is_windows));
        rest = after.trim_start_matches(','); // It is still there after a bracket.
    }
    // One of these decides, whatever the others are.
    let decided_by = |one: bool| match () {
        () if inner.contains(&Some(one)) => Some(one),
        () if inner.contains(&None) => None,
        () => Some(!one),
    };
    match word.trim() {
        "windows" | "target_os = \"windows\"" => Some(is_windows),
        "unix" | "target_os = \"linux\"" => Some(!is_windows),
        "not" => decided_by(true).map(|holds| !holds),
        "any" => decided_by(true),
        "all" => decided_by(false),
        _ => None,
    }
}

/// The systems of the first `cfg` in `text`. Where it is not known, it may be built.
fn asked(text: &str) -> Systems {
    let from = text
        .find("[cfg(")
        .map_or(text, |at| &text[at + "[cfg".len()..]);
    let condition = &from[1..end_of_first(from) - 1];
    [false, true].map(|is_windows| holds(condition, is_windows) != Some(false))
}

/// The systems of each line, going by the text alone and not by what takes the file in.
/// What stands above an item, comments and attributes, belongs to it.
fn systems_in(text: &str) -> Vec<Systems> {
    let (code, comments) = apart(text);
    let (lines, texts): (Vec<_>, Vec<_>) = (code.lines().collect(), text.lines().collect());
    let comments: Vec<_> = comments.lines().collect();
    let line_at = |at: usize| code[..at].matches('\n').count();
    // The strings in a condition are only in the text.
    let asked_at = |line: usize| asked(&texts[line..].join("\n"));

    let of_file = code.find("#![cfg(");
    let mut systems = vec![of_file.map_or(BOTH, |at| asked_at(line_at(at))); texts.len()];
    for (at, _) in code.match_indices("#[cfg(") {
        let (first, last) = (line_at(at), line_at(at + 1 + end_of_item(&code[at + 1..])));
        let belongs = |n: &usize| {
            let line = lines[*n].trim();
            line.starts_with("#[") || line.is_empty() && !comments[*n].trim().is_empty()
        };
        let above = (0..first).rev().take_while(belongs).count();
        for line in systems.iter_mut().take(last + 1).skip(first - above) {
            *line = and(*line, asked_at(first));
        }
    }
    systems
}

/// `path` without `..`.
fn resolved(path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for part in path.components() {
        if part != Component::ParentDir || !resolved.pop() {
            resolved.push(part);
        }
    }
    resolved
}

/// The files that `file` may take in, each with the line that does: `mod name;`, perhaps
/// with a `#[path]` on the line before. Not all of them exist.
fn taken_in(file: &Path, text: &str) -> Vec<(PathBuf, usize)> {
    let (folder, own) = (file.with_file_name(""), file.with_extension(""));
    let (code, texts) = (apart(text).0, text.lines().collect::<Vec<_>>());
    let mut all = Vec::new();
    for (n, line) in code.lines().enumerate() {
        let name = line.trim().strip_suffix(';').and_then(|line| {
            let (before, name) = line.split_once("mod ")?;
            ["", "pub ", "pub(crate) "]
                .contains(&before)
                .then_some(name)
        });
        let Some(name) = name else { continue };
        let before = n.checked_sub(1).map_or("", |n| texts[n].trim());
        let path = before.strip_prefix("#[path = \"");
        let paths = match path.and_then(|path| path.strip_suffix("\"]")) {
            Some(path) => vec![folder.join(path)],
            None => [&folder, &own]
                .iter()
                .flat_map(|at| [at.join(format!("{name}.rs")), at.join(name).join("mod.rs")])
                .collect(),
        };
        all.extend(paths.into_iter().map(|path| (resolved(&path), n)));
    }
    all
}

/// The systems of each line of each file. A file is built where one that takes it in is.
fn systems_of(files: &[(PathBuf, String)]) -> Vec<Vec<Systems>> {
    let own: Vec<_> = files.iter().map(|(_, text)| systems_in(text)).collect();
    let takes: Vec<_> = files
        .iter()
        .map(|(file, text)| taken_in(file, text))
        .collect();
    let mut all = own.clone();
    loop {
        let of_file = |file: &Path| {
            let file = resolved(file);
            let takers = takes.iter().zip(&all);
            takers
                .flat_map(|(takes, lines)| takes.iter().map(move |(taken, n)| (taken, lines[*n])))
                .filter(|(taken, _)| **taken == file)
                .map(|(_, systems)| systems)
                .reduce(or)
        };
        let next: Vec<Vec<_>> = files
            .iter()
            .zip(&own)
            .map(|((file, _), own)| {
                let of_file = of_file(file).unwrap_or(BOTH);
                own.iter().map(|line| and(*line, of_file)).collect()
            })
            .collect();
        if next == all {
            return all;
        }
        all = next;
    }
}

/// How many citations and tests there are, and what is wrong with them.
fn judge(files: &[(PathBuf, String)]) -> (usize, usize, Vec<String>) {
    let systems = systems_of(files);
    let mut tests = BTreeMap::new();
    let mut known = BTreeSet::new();
    for ((file, text), systems) in files.iter().zip(&systems) {
        for (n, name) in tests_in(text) {
            let on = tests.entry(name).or_insert(NEITHER);
            *on = or(*on, systems[n]);
        }
        known.extend(text.lines().flat_map(|line| words(parts(file, line).0)));
    }

    let (mut count, mut wrong) = (0, Vec::new());
    for ((file, text), systems) in files.iter().zip(&systems) {
        let is_facts = file.to_string_lossy().ends_with("_facts.rs");
        for (_, name) in tests_in(text) {
            if is_facts && !has_the_form(&name) {
                let file = file.display();
                wrong.push(format!("{file}: {name} is too short to be cited"));
            }
        }
        for (n, (line, on)) in text.lines().zip(systems).enumerate() {
            for name in cited(parts(file, line).1.unwrap_or_default()) {
                count += usize::from(has_the_form(name));
                let why = match tests.get(name) {
                    // What is built for neither has nothing to rely on.
                    Some(test) if *on != NEITHER && and(*test, *on) == NEITHER => {
                        format!("{name} is a test of another system")
                    }
                    None if has_the_form(name) => format!("no test {name}"),
                    None if !known.contains(name) => format!("nothing has the name {name}"),
                    _ => continue,
                };
                wrong.push(format!("{}:{}: {why}", file.display(), n + 1));
            }
        }
    }
    (count, tests.len(), wrong)
}

#[test]
fn every_test_that_a_comment_names_exists() -> Result<()> {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for folder in ["crates", "xtask"] {
        sources(&top.join(folder), &mut files)?;
    }
    let (count, tests, wrong) = judge(&files);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Neither side was missed altogether.
    assert!(
        count > 50 && tests > 100,
        "{count} citations, {tests} tests"
    );
    println!("{count} citations, all of tests that exist");
    Ok(())
}

#[test]
fn citations_and_tests_are_told_from_other_text() {
    let comment = "as `one_two_three_four` and `is_spelled_so`, `a_b_c_D`, `one_two_three_five`";
    let names = ["one_two_three_four", "is_spelled_so", "one_two_three_five"];
    assert_eq!(cited(comment), names);
    let text = "#[test]\nfn a() {}\nfn b() {}\n#[cfg(unix)]\n#[test]\n#[ignore]\nfn c() {}\n\
                // #[test]\nfn d() {}\n#[test]\n#[cfg(windows)]\n    fn e() -> X {";
    assert_eq!(tests_in(text), [(1, "a".into()), (11, "e".into())]);
}

/// Files with made-up tests, for each system and for both. In `more`, `%` stands for `//`, or
/// this file would have comments that cite them.
fn with(more: &[(&str, &str)]) -> Vec<(PathBuf, String)> {
    let test = |name: &str| format!("#[test]\nfn {name}() {{}}\n");
    let linux = format!(
        "#![cfg(target_os = \"linux\")]\n{}",
        test("only_linux_has_this")
    );
    let parts = format!(
        "#[cfg(windows)]\nmod a {{\n{}}}\n#[cfg(not(any(test, windows)))]\n{}{}",
        test("only_windows_has_this"),
        test("also_only_on_linux"),
        test("on_both"),
    );
    let made = [
        ("t/linux.rs", linux.as_str()),
        ("t/parts.rs", parts.as_str()),
    ];
    let all = made.iter().chain(more);
    all.map(|(file, text)| (file.into(), text.replace('%', "//")))
        .collect()
}

#[test]
fn a_citation_of_a_test_of_the_other_system_is_wrong() {
    let modules = "#[cfg(windows)]\n#[path = \"sys/w.rs\"]\nmod system;\n\
                   #[cfg(target_os = \"linux\")]\nmod l;\n";
    let both =
        "% `only_linux_has_this`, `only_windows_has_this`, `also_only_on_linux`, `on_both`\n";
    // A file is built where the line is that takes it in, and what it takes in as well.
    let outer = "#[path = \"../sys/calls.rs\"]\nmod calls;\n";
    let own = "#![cfg(windows)]\n% `only_linux_has_this`\n% `only_windows_has_this`\n";
    // The comment above an item belongs to it, and the one after it does not.
    let part = "%/ `only_linux_has_this`\n#[cfg(windows)]\nfn a() {\n    \
                % `only_linux_has_this`\n}\n% `only_linux_has_this`\n";
    let files = with(&[
        ("s/lib.rs", modules),
        ("s/any.rs", both),
        ("s/sys/w.rs", outer),
        ("s/sys/calls.rs", both),
        ("s/l.rs", "% `only_windows_has_this`\n"),
        ("s/own.rs", own),
        ("s/part.rs", part),
    ]);
    let (.., wrong) = judge(&files);
    let expected = [
        "s/sys/calls.rs:1: only_linux_has_this is a test of another system",
        "s/sys/calls.rs:1: also_only_on_linux is a test of another system",
        "s/l.rs:1: only_windows_has_this is a test of another system",
        "s/own.rs:2: only_linux_has_this is a test of another system",
        "s/part.rs:1: only_linux_has_this is a test of another system",
        "s/part.rs:4: only_linux_has_this is a test of another system",
    ];
    assert_eq!(wrong, expected);
}

#[test]
fn a_short_name_that_nothing_has_is_wrong() {
    let text = "% `on_both`, `a_field`, `in_text`, `no_such`, `no_more` and `no_more`\n\
                % `word`, `_`, `not_a_name()`\nlet a_field = \"in_text\";\n";
    let (.., wrong) = judge(&with(&[("s/any.rs", text)]));
    let nothing = ["no_such", "no_more", "no_more"];
    assert_eq!(
        wrong,
        nothing.map(|name| format!("s/any.rs:1: nothing has the name {name}"))
    );
}
