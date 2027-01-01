//! The rules of the window's code that a test can read from its files: those of
//! `tracker/desktop/plan.md`, sections 4 and 5. Each rule is shown to see its fault, on a
//! made-up text, beside what it finds in the files. Rule 2 is a lint, and rule 11 is the test
//! of the recorded pictures in `src/view/tests.rs`; what says which check keeps which rule
//! is `README.md`, "How the code is arranged".

mod reading;

use std::path::{Path, PathBuf};

use reading::{lexed, structs, taken_in};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Every file below `folder` whose name ends in one of `endings`, with its text.
fn files(folder: &Path, endings: &[&str]) -> std::io::Result<Vec<(PathBuf, String)>> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let path = entry?.path();
            let ending = path.extension().and_then(|ending| ending.to_str());
            if path.is_dir() {
                folders.push(path);
            } else if ending.is_some_and(|ending| endings.contains(&ending)) {
                let text = std::fs::read_to_string(&path)?;
                found.push((path, text));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Every Rust file below `desktop/src`, with its text.
fn sources() -> std::io::Result<Vec<(PathBuf, String)>> {
    files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &["rs"])
}

/// A source text without the module of tests that it holds itself, if it holds one: from
/// its `#[cfg(test)]` to the `}` at the beginning of a line that closes it. What stands
/// after such a module is code like what stands before it, and what stands in a string or a
/// comment opens none and closes none.
fn outside_tests(text: &str) -> String {
    const OPENS: &str = "#[cfg(test)]\nmod tests {";
    const CLOSES: &str = "\n}\n";
    let bare = lexed(text).bare;
    let Some(begins) = bare.find(OPENS) else {
        return text.to_string();
    };
    let ends = bare[begins..].find(CLOSES);
    let ends = ends.map_or(text.len(), |ends| begins + ends + CLOSES.len());
    format!("{}{}", &text[..begins], &text[ends..])
}

/// The code of the window outside its tests: every file below `src` that is no `tests.rs`,
/// by its path below `src` with `/` between its parts, and its text without its own tests.
fn code() -> std::io::Result<Vec<(String, String)>> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for (path, text) in sources()? {
        let below = path.strip_prefix(&source).unwrap_or(&path);
        let name = below.to_string_lossy().replace('\\', "/");
        if !name.ends_with("tests.rs") {
            found.push((name, outside_tests(&text)));
        }
    }
    Ok(found)
}

/// Whether `line` names `what`: the text, and not as a part of a longer name.
fn names(line: &str, what: &str) -> bool {
    let is_of_a_name = |letter: char| letter.is_alphanumeric() || letter == '_';
    let joins = |one: Option<char>, other: Option<char>| {
        one.is_some_and(is_of_a_name) && other.is_some_and(is_of_a_name)
    };
    line.match_indices(what).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + what.len()..].chars().next();
        !joins(before, what.chars().next()) && !joins(what.chars().next_back(), after)
    })
}

/// A line with the paths taken from its names: `&mut crate::model::Model` is `&mut Model`.
fn without_paths(line: &str) -> String {
    let is_of_a_name = |letter: char| letter.is_alphanumeric() || letter == '_';
    let mut pieces: Vec<&str> = line.split("::").collect();
    let last = pieces.pop().unwrap_or_default();
    let heads = pieces
        .iter()
        .map(|piece| piece.trim_end_matches(is_of_a_name));
    heads.chain([last]).collect()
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
/// fields of the engine's answer to a search, which are the engine's to count. It goes when
/// the window holds the types of the library (DK27, its second part), and this exception
/// goes with it.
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
struct Pair(u8, Box<dyn Fn(u8, u8) -> u8>);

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
    let expected = [("One", 3), ("Unit", 0), ("Pair", 2), ("Inner", 1)];
    assert_eq!(
        counted,
        expected.map(|(name, fields)| (name.into(), fields))
    );
    // Thirteen, however they are written.
    let many: String = (0..13).map(|at| format!("    field_{at}: u8,\n")).collect();
    for opens in [
        "struct Wide {",
        "struct Wide { // What it holds: much.",
        "struct Wide<T>\nwhere\n    T: Fn(u8) -> u8,\n{",
    ] {
        let counted = structs(&format!("{opens}\n{many}}}\n"));
        assert_eq!(counted, [("Wide".to_string(), 13)], "{opens}");
    }
    let counted = structs(&format!("struct Wide({});", "u8, ".repeat(13)));
    assert_eq!(counted, [("Wide".to_string(), 13)]);
    Ok(())
}

/// Whether the file `name` is at one of `places`: the beginning of its path below `src`, or,
/// after a star, its name in whatever folder.
fn is_at(name: &str, places: &[&str]) -> bool {
    let is_there = |place: &&str| match place.strip_prefix('*') {
        Some(ending) => name.ends_with(ending),
        None => name.starts_with(place),
    };
    places.iter().any(is_there)
}

/// A rule on what the files of one kind may name.
struct Apart {
    /// The rule, as a failure says it, with its number in `tracker/desktop/plan.md`.
    rule: &'static str,
    /// The files it holds for; none for all of them.
    of: &'static [&'static str],
    /// What no line of them names, with or without a path before it.
    no: &'static [&'static str],
    /// The files that may: the named exceptions. One that names it no more must go.
    but: &'static [&'static str],
    /// A made-up fault: a file, and a line that breaks the rule there.
    fault: (&'static str, &'static str),
}

impl Apart {
    /// The lines of `text` that name what the rule is about, comments apart. A path taken in
    /// by `use` is read whole, in whatever brackets its parts stand.
    fn found_in<'a>(&self, text: &'a str) -> Vec<&'a str> {
        let code = lexed(text).code;
        let is_named = |line: &str| {
            let short = without_paths(line);
            let is_named = |what: &&str| names(line, what) || names(&short, what);
            self.no.iter().any(is_named)
        };
        let taken = taken_in(&code).into_iter();
        let taken = taken.filter(|(_, path)| is_named(path));
        let taken: Vec<usize> = taken.map(|(number, _)| number).collect();
        let lines = code.lines().zip(text.lines()).enumerate();
        let named =
            |(number, (line, _)): &(usize, (&str, &str))| is_named(line) || taken.contains(number);
        lines.filter(named).map(|(_, (_, line))| line).collect()
    }

    /// The lines of the file `name` that break the rule.
    fn broken_by<'a>(&self, name: &str, text: &'a str) -> Vec<&'a str> {
        let holds = (self.of.is_empty() || is_at(name, self.of)) && !is_at(name, self.but);
        if holds {
            self.found_in(text)
        } else {
            Vec::new()
        }
    }
}

/// Rules 4, 6, 7 and 9 of section 4, and B1 and B6 of section 5. The exceptions of section 5
/// are the `but` of B6, each with the task that takes it away.
const APART: [Apart; 12] = [
    Apart {
        rule: "4: the model and the update know no toolkit, file, process, network, channel or clock",
        of: &["model", "update", "message.rs"],
        no: &[
            "egui",
            "std::fs",
            "fs::",
            "File",
            "std::process",
            "Command",
            "std::net",
            "net::",
            "thread::",
            "mpsc",
            "Instant::now",
            "elapsed()",
            "SystemTime",
        ],
        but: &[],
        fault: (
            "update/results.rs",
            "    let now = std::time::Instant::now();",
        ),
    },
    Apart {
        rule: "4: no function under update/ has the whole model",
        of: &["update/"],
        no: &["Model"],
        but: &[],
        fault: (
            "update/screen.rs",
            "pub fn escape(model: &mut crate::model::Model) {",
        ),
    },
    Apart {
        rule: "4: a view changes no model and no part of one, and asks no engine",
        of: &["view"],
        no: &[
            "mut Model",
            "mut Search",
            "mut Results",
            "mut Engine",
            "mut Screen",
            "mut Settings",
            "Model as",
            "Search as",
            "Results as",
            "Engine as",
            "Screen as",
            "Settings as",
            "Wish",
        ],
        but: &[],
        fault: (
            "view/top.rs",
            "pub fn show(model: &mut model::Model, ui: &mut Ui) {",
        ),
    },
    Apart {
        rule: "4: a view reads the model and nothing of the system",
        of: &["view"],
        no: &[
            "std::fs",
            "fs::",
            "File::",
            "std::process",
            "Command",
            "std::net",
            "net::",
            "thread::",
            "std::env",
        ],
        but: &[],
        fault: (
            "view/top.rs",
            "    let text = std::fs::read_to_string(file);",
        ),
    },
    Apart {
        rule: "2: no function is let off the lint of its length",
        of: &[],
        no: &["too_many_lines", "clippy::pedantic", "clippy::all"],
        but: &[],
        fault: ("view/top.rs", "#[allow(clippy::too_many_lines)]"),
    },
    Apart {
        rule: "4: only app.rs implements egui_cpu::App",
        of: &[],
        no: &["App for", "App as"],
        but: &["app.rs"],
        fault: ("view.rs", "impl egui_cpu::App for Second {"),
    },
    Apart {
        rule: "4: a channel's end is the shell's, or of one of the files named here",
        of: &[],
        no: &["mpsc"],
        but: &[
            // The shell, in two files since `app.rs` would have over 400 lines.
            "app.rs",
            "app/outside.rs",
            // The engine's thread: its two channels are made where it is started.
            "engine.rs",
            // Its ends of the two.
            "engine/worker.rs",
            // The icon's thread hands back its window once, when it has made it.
            "platform/tray/windows_calls.rs",
        ],
        fault: ("view/list.rs", "    wishes: std::sync::mpsc::Sender<Wish>,"),
    },
    Apart {
        rule: "6: no key is read outside keys.rs",
        of: &[],
        no: &[
            "Key::",
            "Event::Key",
            "Event::Copy",
            "key_pressed",
            "key_down",
            "consume_key",
        ],
        // A script presses keys; it reads none.
        but: &["keys.rs", "script/"],
        fault: (
            "view/pages.rs",
            "if ui.input(|i| i.key_pressed(egui::Key::Enter)) {",
        ),
    },
    Apart {
        rule: "7: the update reads what the engine can do from its answer, never from a version",
        of: &["update"],
        no: &["version", "PROTOCOL"],
        but: &[],
        fault: (
            "update/news.rs",
            "    if engine.version.as_deref() == Some(\"0.3.0\") {",
        ),
    },
    Apart {
        rule: "9: unsafe only in files named windows_calls.rs",
        of: &[],
        no: &["unsafe", "unsafe_code"],
        but: &["*/windows_calls.rs"],
        fault: (
            "process.rs",
            "    let this = unsafe { GetCurrentProcess() };",
        ),
    },
    Apart {
        rule: "B1: the window uses the kojast library and nothing behind it",
        of: &[],
        no: &["kojast_core", "crates/"],
        but: &[],
        fault: ("engine/fetch.rs", "use kojast_core::Index;"),
    },
    Apart {
        rule: "B6: the window takes no question apart and arranges no rows",
        of: &[],
        no: &["fn words", "fn hints", "fn arranged"],
        // The text is taken apart in `query.rs` until the engine says how it read it (DK25).
        // The orders the engine lacks are given in `listing.rs` and asked for in
        // `engine/fetch.rs` until the engine has them (DK26).
        but: &["query.rs", "listing.rs", "engine/fetch.rs"],
        fault: ("view/top.rs", "fn words(text: &str) -> Vec<String> {"),
    },
];

/// B5 and B7 of section 5: whatever is asked of an engine goes through the library's typed
/// client, so the window writes no line of the protocol and reads none.
const THROUGH_THE_CLIENT: [Apart; 4] = [
    Apart {
        rule: "B5: the window writes no line of the protocol",
        of: &[],
        no: &["r#\"{", "{\\\"", "kojast::request", "kojast::ask"],
        but: &[],
        fault: (
            "engine/status.rs",
            "    let answer = kojast::ask(folder, root, \"status\", TO_FIND);",
        ),
    },
    Apart {
        rule: "B7: one file reads the lines of the engine",
        of: &[],
        no: &["Deserialize", "serde_json", "kojast::error_in"],
        // `answers.rs` until the window holds the types of the library (DK27, its second part).
        // `settings.rs` and `started.rs` read files of the window's own, and no line of the
        // engine.
        but: &["engine/answers.rs", "settings.rs", "engine/link/started.rs"],
        fault: (
            "engine/fetch.rs",
            "    let reply: Reply = serde_json::from_slice(&line)?;",
        ),
    },
    Apart {
        rule: "B7: who asks the engine reads its answer through answers.rs, and nobody else does",
        of: &[],
        no: &["answers::read", "read::<"],
        // Until the window holds the types of the library (DK27, its second part).
        but: &["engine/fetch.rs", "engine/status.rs"],
        fault: (
            "platform/open.rs",
            "    let report = answers::read::<Report>(&line)?;",
        ),
    },
    Apart {
        rule: "B7: the window holds neither the input nor the output of the engine's process",
        of: &[],
        no: &["ChildStdin", "ChildStdout", "stdin.take", "stdout.take"],
        but: &[],
        fault: (
            "engine/link/own.rs",
            "    let (input, output) = (child.stdin.take(), child.stdout.take());",
        ),
    },
];

/// The other half of B5: a question is the library's `Question`, made by its methods, and no
/// `Query` whose fields the window would have to name one by one.
const BY_THE_BUILDER: [Apart; 1] = [Apart {
    rule: "B5: a question is made by the builder",
    of: &[],
    no: &["Query"],
    but: &[],
    fault: ("query.rs", "        kojast::Query {"),
}];

/// The forms of a fault that the second reader of chunk 1 found green, each beside the file it
/// stands in. What no reading of texts can see is a line of the engine that is taken apart by
/// hand, with no word of the protocol in it. And `use std as s;` or `use std::{self as s};` is
/// left: `s::env` is then not seen, but nobody gives `std` another name by accident.
const OTHER_FORMS: [(&str, &str); 17] = [
    ("view/top.rs", "use std::{env, process};"),
    ("view/top.rs", "use std::{\n    fmt,\n    env,\n};"),
    ("update/news.rs", "pub(super) use std::{fmt, {net, io}};"),
    (
        "view/top.rs",
        "use crate::{model::{Model as Whole, Phase}, says};",
    ),
    ("view/top.rs", "use crate::model::Model as Whole;"),
    ("view/top.rs", "use crate::model::{Model as Whole, Phase};"),
    ("view/top.rs", "fn show<'a>(model: &'a mut Model) {"),
    ("view/top.rs", "fn show(open: &mut crate::model::Screen) {"),
    ("view/top.rs", "    let file = std::fs::File::open(path);"),
    ("view.rs", "use egui_cpu::App as Program;"),
    ("view/app.rs", "impl egui_cpu::App for Second {"),
    ("view/keys.rs", "if ui.input(|i| i.key_pressed(Enter)) {"),
    (
        "view/top.rs",
        "#[expect(clippy::too_many_lines, reason = \"long\")]",
    ),
    ("update/results.rs", "    let took = at.elapsed();"),
    (
        "engine/worker.rs",
        "    let line = \"{\\\"status\\\":true}\";",
    ),
    (
        "engine/worker.rs",
        "    let text = \"\n// no comment\"; use kojast_core::Index;",
    ),
    (
        "engine/worker.rs",
        "const A: &str = \"\n#[cfg(test)]\nmod tests {\";\nuse kojast_core::Index;",
    ),
];

/// Fails if a file breaks one of `rules`. Each rule is shown its made-up fault, in a file it
/// holds for; every place it names is a file of the window; and every exception still names
/// what it is let off for, so that the list of exceptions only shrinks.
fn they_hold(rules: &[Apart], code: &[(String, String)]) {
    assert!(code.len() > 40, "only {} files were found", code.len());
    let mut wrong = Vec::new();
    for rule in rules {
        for (name, text) in code {
            let broken = rule.broken_by(name, text);
            wrong.extend(
                broken
                    .iter()
                    .map(|line| format!("{}: {name}: {}", rule.rule, line.trim())),
            );
        }
        let (file, line) = rule.fault;
        assert_eq!(rule.broken_by(file, line), [line], "{}", rule.rule);
        let comment = format!("// {line}");
        assert!(rule.broken_by(file, &comment).is_empty(), "{}", rule.rule);
        for place in rule.of.iter().chain(rule.but) {
            let is_there = |(name, _): &(String, String)| is_at(name, &[place]);
            assert!(code.iter().any(is_there), "{}: no file {place}", rule.rule);
        }
        for place in rule.but {
            assert!(rule.broken_by(place, line).is_empty(), "{}", rule.rule);
            let needs_it = |(name, text): &(String, String)| {
                is_at(name, &[place]) && !rule.found_in(text).is_empty()
            };
            let why = format!("{}: {place} is no exception any more", rule.rule);
            assert!(code.iter().any(needs_it), "{why}");
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// B5 and B7: all that an engine is asked goes through the library's client.
#[test]
fn the_window_writes_no_line_of_the_protocol() -> TestResult {
    they_hold(&THROUGH_THE_CLIENT, &code()?);
    Ok(())
}

/// B5: so that the window compiles when a question can say more.
#[test]
fn a_question_is_made_by_the_builder() -> TestResult {
    let code = code()?;
    they_hold(&BY_THE_BUILDER, &code);
    let builds = |(_, text): &(String, String)| text.contains("Question::new(");
    assert!(code.iter().any(builds), "no file makes a question");
    Ok(())
}

/// The four kinds of code are kept apart, and the window from the engine (section 4, rules
/// 4, 6, 7 and 9; section 5, B1 and B6).
#[test]
fn the_kinds_of_code_are_kept_apart() -> TestResult {
    let code = code()?;
    they_hold(&APART, &code);

    for (file, text) in OTHER_FORMS {
        let text = outside_tests(text);
        let is_seen = |rule: &Apart| !rule.broken_by(file, &text).is_empty();
        let mut rules = APART.iter().chain(&THROUGH_THE_CLIENT);
        assert!(rules.any(is_seen), "{file}: {text}");
    }
    // One `App`, and not a second in the file that may have one.
    let app = code.iter().find(|(name, _)| name == "app.rs");
    let (_, app) = app.ok_or("no app.rs")?;
    assert_eq!(app.matches("App for ").count(), 1);
    Ok(())
}

/// Rule 1 of section 4: a file has at most 400 lines outside its tests, and a file of over
/// 250 lines in all holds no tests: they stand beside it, in `tests.rs`.
#[test]
fn no_file_is_long_and_a_long_one_has_its_tests_beside_it() -> TestResult {
    let is_too_long = |text: &str| {
        let outside = outside_tests(text);
        let holds_tests = outside.len() < text.len();
        outside.lines().count() > 400 || (holds_tests && text.lines().count() > 250)
    };
    let mut wrong = Vec::new();
    for (path, text) in &sources()? {
        let is_tests = path.file_name().is_some_and(|name| name == "tests.rs");
        if !is_tests && is_too_long(text) {
            wrong.push(path.display().to_string());
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    let lines = |count: usize| "fn one() {}\n".repeat(count);
    let with_tests = |count: usize| format!("{}#[cfg(test)]\nmod tests {{\n}}\n", lines(count));
    assert!(is_too_long(&lines(401)) && !is_too_long(&lines(400)));
    assert!(is_too_long(&with_tests(248)) && !is_too_long(&with_tests(247)));
    // What follows a module of tests is counted, and read by the other rules.
    let after = format!("{}{}", with_tests(1), lines(400));
    assert!(is_too_long(&after) && outside_tests(&after) == lines(401));
    assert!(!is_too_long(&format!(
        "{}#[cfg(test)]\nmod tests;\n",
        lines(398)
    )));
    Ok(())
}

/// The messages in the source text of `message.rs` that `tests` does not name.
fn untested<'a>(messages: &'a str, tests: &str) -> Vec<&'a str> {
    let of_the_enum = messages.split("pub enum Message {\n").nth(1);
    let of_the_enum = of_the_enum.and_then(|rest| rest.split("\n}").next());
    let variants = of_the_enum.unwrap_or_default().lines().filter_map(|line| {
        let name = line.strip_prefix("    ")?.split(['(', ',', ' ']).next()?;
        name.starts_with(char::is_uppercase).then_some(name)
    });
    let is_untested = |name: &&str| !names(tests, &format!("Message::{name}"));
    variants.filter(is_untested).collect()
}

/// Rule 5 of section 4: every message has a test of `update`, which opens no window.
#[test]
fn every_message_is_named_in_a_test_of_the_update() -> TestResult {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let messages = std::fs::read_to_string(source.join("message.rs"))?;
    let tests = std::fs::read_to_string(source.join("update/tests.rs"))?;
    assert!(
        messages.matches("\n    /// ").count() > 20,
        "the messages were not found"
    );
    assert_eq!(untested(&messages, &tests), Vec::<&str>::new());

    let made_up = "pub enum Message {\n    /// One.\n    One,\n    Two(u8),\n    Twofold,\n}\n";
    let tests = "update(&mut model, Message::One, now); Message::Twofold";
    assert_eq!(untested(made_up, tests), ["Two"]);
    Ok(())
}

/// The fields of a source text that hold many of something: a `Vec`, a map, a set or a
/// queue.
fn holding_many(text: &str) -> Vec<&str> {
    let many = ["Vec<", "VecDeque<", "Map<", "Set<"];
    let fields = text.lines().filter_map(|line| {
        let (name, kind) = line.trim().strip_prefix("pub ")?.split_once(": ")?;
        many.iter()
            .any(|kind_of| kind.contains(kind_of))
            .then_some(name)
    });
    fields.collect()
}

/// Rule 8 of section 4: whatever the model holds of which there can be many has a stated
/// most, in the table at the top of `model.rs`. Every field of a part of the model that
/// holds many has a row there; every row names a field that a part has; and a constant that
/// a row names is one of the code.
#[test]
fn what_the_model_holds_many_of_has_a_row_in_the_table_of_bounds() -> TestResult {
    let code = code()?;
    let text_of = |file: String| {
        let found = code.iter().find(|(name, _)| *name == file);
        found
            .map(|(_, text)| text.as_str())
            .ok_or(format!("no file {file}"))
    };
    let table = text_of("model.rs".into())?;
    let rows = table
        .lines()
        .filter(|line| line.starts_with("//! | ") && line.contains("| `"));
    let rows: Vec<Vec<&str>> = rows
        .map(|row| row.split('|').map(str::trim).collect())
        .collect();
    assert!(
        rows.len() >= 6,
        "the table of bounds has {} rows",
        rows.len()
    );
    let mut stated = Vec::new();
    for row in &rows {
        let (part, field) = row[2].trim_matches('`').split_once('.').ok_or("no part")?;
        let holds = text_of(format!("model/{part}.rs"))?.contains(&format!("pub {field}: "));
        assert!(holds, "model/{part}.rs has no field {field}");
        stated.push(format!("{part}.{field}"));
        for named in row[4].split('`').filter(|named| named.contains("::")) {
            let (file, constant) = named.split_once("::").ok_or("no constant")?;
            let declares = text_of(format!("{file}.rs"))?.contains(&format!("const {constant}:"));
            assert!(declares, "{file}.rs has no constant {constant}");
        }
    }
    for (name, text) in code.iter().filter(|(name, _)| name.starts_with("model/")) {
        let part = name.trim_start_matches("model/").trim_end_matches(".rs");
        for field in holding_many(text) {
            let row = format!("{part}.{field}");
            assert!(
                stated.contains(&row),
                "{row} holds many and has no row in model.rs"
            );
        }
    }

    let made_up = "pub struct Kept {\n    pub names: Vec<String>,\n    pub one: Option<String>,\n    \
                   pub by_name: BTreeMap<String, u8>,\n}\n";
    assert_eq!(holding_many(made_up), ["names", "by_name"]);
    Ok(())
}

/// The names of the crates that a manifest depends on, and the paths of those it takes by
/// one, whatever they are called there. A crate has a line, or a table of its own.
fn dependencies(manifest: &str) -> (Vec<&str>, Vec<&str>) {
    let (mut all, mut by_path) = (Vec::new(), Vec::new());
    let (mut is_inside, mut is_of_one) = (false, false);
    for line in manifest.lines().filter(|line| !line.starts_with('#')) {
        if let Some(table) = line.strip_prefix('[') {
            let table = table.trim_end().trim_end_matches(']');
            let own = table.rsplit_once("dependencies.").map(|(_, name)| name);
            all.extend(own);
            is_of_one = own.is_some();
            is_inside = is_of_one || table.ends_with("dependencies");
        } else if let (true, Some((name, value))) = (is_inside, line.split_once('=')) {
            if !is_of_one {
                all.push(name.trim());
            }
            let path = match (is_of_one, name.trim()) {
                (true, "path") => Some(value),
                _ => value.split_once("path").map(|(_, path)| path),
            };
            by_path.extend(path.and_then(|path| path.split('"').nth(1)));
        }
    }
    (all, by_path)
}

/// What the manifests say. The lint of rule 2 is denied, with its threshold. Every crate
/// has its row in the README's table (rule 10). The window takes one crate by its path, the
/// library (B1). And the product does not know the window (B2): it is no member of the
/// product's workspace, and nothing under `crates/` names it.
#[test]
fn the_manifests_keep_the_window_and_the_product_apart() -> TestResult {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(folder.join("Cargo.toml"))?;
    assert!(manifest.contains("\ntoo_many_lines = \"deny\"\n"));
    let lint = std::fs::read_to_string(folder.join("clippy.toml"))?;
    assert!(lint.contains("\ntoo-many-lines-threshold = 60\n"));

    let (crates, by_path) = dependencies(&manifest);
    assert!(crates.len() > 8, "{crates:?}");
    assert_eq!(by_path, ["../crates/kojast"]);
    let readme = std::fs::read_to_string(folder.join("README.md"))?;
    let table = readme
        .split("\n## The crates")
        .nth(1)
        .ok_or("no table of crates")?;
    let has_no_row = |name: &&&str| !table.contains(&format!("`{name}`"));
    assert_eq!(crates.iter().filter(has_no_row).count(), 0, "{crates:?}");

    let product = folder.parent().ok_or("the window is in no repository")?;
    let mut knowing = Vec::new();
    let mut read = vec![(
        product.join("Cargo.toml"),
        std::fs::read_to_string(product.join("Cargo.toml"))?,
    )];
    read.extend(files(&product.join("crates"), &["rs", "toml"])?);
    assert!(
        read.len() > 20,
        "only {} files of the product were found",
        read.len()
    );
    for (path, text) in &read {
        let lines = text.lines().filter(|line| names(line, "desktop"));
        knowing.extend(lines.map(|line| format!("{}: {}", path.display(), line.trim())));
    }
    assert!(knowing.is_empty(), "{}", knowing.join("\n"));

    let made_up = "[package]\nname = \"made-up\"\n[dependencies]\n# A comment.\n\
                   egui = \"0.38\"\nkojast_core = { path = \"../crates/kojast-core\" }\n[profile.release]\nlto = \"thin\"\n";
    assert_eq!(
        dependencies(made_up),
        (vec!["egui", "kojast_core"], vec!["../crates/kojast-core"])
    );
    let made_up = "[dependencies.kojast-core]\npath = \"../crates/kojast-core\"\n\
                   [target.'cfg(windows)'.dependencies]\nkojast = { path = \"../other\" }\n";
    assert_eq!(
        dependencies(made_up),
        (
            vec!["kojast-core", "kojast"],
            vec!["../crates/kojast-core", "../other"]
        )
    );
    assert!(names(
        "members = [\"crates/kojast\", \"desktop\", \"xtask\"]",
        "desktop"
    ));
    Ok(())
}
