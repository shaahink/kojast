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

/// The structs of a source text with named fields, and how many fields each has. A field
/// is a line one step in from its struct that names something and its type; a comment, an
/// attribute and the later lines of a long type are none.
fn structs(text: &str) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    let mut inside: Option<(String, String, usize)> = None;
    for line in text.lines() {
        let indent = &line[..line.len() - line.trim_start().len()];
        let trimmed = line.trim();
        match &mut inside {
            None => {
                let opens = trimmed.ends_with('{');
                let mut words = trimmed.split_whitespace();
                let names = words.by_ref().any(|word| word == "struct");
                let is_code = !trimmed.starts_with("//");
                if let (true, true, true, Some(name)) = (is_code, names, opens, words.next()) {
                    let name = name.split(['<', '{']).next().unwrap_or(name);
                    inside = Some((indent.to_string(), name.to_string(), 0));
                }
            }
            Some((outer, _, _)) if indent == outer && trimmed.starts_with('}') => {
                found.extend(inside.take().map(|(_, name, fields)| (name, fields)));
            }
            Some((outer, _, fields)) => {
                let one_step_in = indent.len() == outer.len() + 4;
                let names = trimmed.split_once(':').is_some_and(|(name, _)| {
                    let name = name
                        .trim_start_matches("pub ")
                        .trim_start_matches("pub(crate) ");
                    let name = name.trim_start_matches("pub(super) ");
                    !name.is_empty()
                        && name
                            .chars()
                            .all(|letter| letter.is_alphanumeric() || letter == '_')
                });
                if one_step_in && names && !trimmed.starts_with("//") {
                    *fields += 1;
                }
            }
        }
    }
    found
}

/// Whether `path` is the file `name` below `desktop/src`, such as `engine/answers.rs`.
fn is_file(path: &Path, name: &str) -> bool {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    path.strip_prefix(source)
        .is_ok_and(|below| below == Path::new(name))
}

/// Rule 3 of section 4: a struct with more than twelve fields holds more than one thing,
/// and is taken apart.
///
/// One struct is passed over, by its name: `FoundFields` in `engine/answers.rs` has the
/// fields of the engine's answer to a search, which are the engine's to count. It goes
/// with task DK27 of `tracker/desktop/plan.md`, when the library gives out the typed
/// client, and this exception goes with it.
#[test]
fn no_struct_has_over_twelve_fields() -> TestResult {
    const MOST: usize = 12;
    let mut wrong = Vec::new();
    let mut seen = 0;
    for (path, text) in &sources()? {
        let is_answers = is_file(path, "engine/answers.rs");
        for (name, fields) in structs(text) {
            seen += 1;
            let is_the_engines_line = is_answers && name == "FoundFields";
            if fields > MOST && !is_the_engines_line {
                wrong.push(format!("{}: {name} has {fields}", path.display()));
            }
        }
    }
    assert!(seen > 20, "only {seen} structs were found");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    // The rule counts what it should, and passes over what is no field.
    let text = "\
/// One.
#[derive(Default)]
pub struct One<'a> {
    /// A comment: with a colon.
    pub first: &'a str,
    #[allow(dead_code)]
    second: Option<(
        u64,
        Instant,
    )>,
    pub(crate) third: Vec<u8>,
}

struct Unit;
struct Pair(u8, u8);

impl One<'_> {
    fn new() -> Self {
        let made = One {
            first: \"\",
            second: None,
            third: Vec::new(),
        };
        made
    }
}

    struct Inner {
        only: u8,
    }
";
    let counted = structs(text);
    assert_eq!(counted, [("One".to_string(), 3), ("Inner".to_string(), 1)]);
    let many: String = (0..13).map(|at| format!("    field_{at}: u8,\n")).collect();
    let counted = structs(&format!("struct Wide {{\n{many}}}\n"));
    assert_eq!(counted, [("Wide".to_string(), 13)]);
    Ok(())
}

/// The update hands each message on to a function that takes the parts of the model it
/// changes by name (section 4): only `update.rs` itself has the whole model in its hand.
/// So what a function can change is read from its first line.
#[test]
fn no_function_under_update_takes_the_whole_model() -> TestResult {
    let takes_it = |line: &str| line.contains("&mut Model") || line.contains(": Model");
    let mut wrong = Vec::new();
    let mut seen = 0;
    let update = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("update");
    for (path, text) in &sources()? {
        // The tests make a model by hand and give it to the update.
        let is_tests = path.file_name().is_some_and(|name| name == "tests.rs");
        if !path.starts_with(&update) || is_tests {
            continue;
        }
        seen += 1;
        for line in text.lines().filter(|line| takes_it(line)) {
            wrong.push(format!("{}: {}", path.display(), line.trim()));
        }
    }
    assert!(seen >= 4, "only {seen} files below update/ were found");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    assert!(takes_it(
        "pub fn escape(model: &mut Model, now: Instant) -> Vec<Effect> {"
    ));
    assert!(takes_it("    model: Model,"));
    assert!(!takes_it(
        "pub fn escape(sought: &mut Search, open: &mut Screen) {"
    ));
    assert!(!takes_it("use crate::model::{Results, Screen};"));
    Ok(())
}
