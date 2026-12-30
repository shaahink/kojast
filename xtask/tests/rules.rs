//! Rules of `docs/engineering.md` section 2 that are about the text of the repository:
//! no path below a person's home folder, `unsafe` and `cfg` for a system only in the
//! files listed here, and nothing dropped without a reason. Each test reads the files as
//! they are on the disk; none asks `git`, which has no answer where the gate runs in a
//! container.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The files with `unsafe` in them. A new one is a decision.
const WITH_UNSAFE: &[&str] = &[
    "crates/kojast/src/feed/windows_calls.rs",
    "crates/kojast/src/serve/windows_calls.rs",
];

/// The files that are not the same on every system. A new one is a decision.
#[rustfmt::skip]
const WITH_CFG: &[&str] = &[
    "crates/kojast/src/answer.rs", "crates/kojast/src/exact_path.rs",
    "crates/kojast/src/feed.rs", "crates/kojast/src/lister.rs",
    "crates/kojast/src/main.rs", "crates/kojast/src/serve.rs",
    "crates/kojast/src/serve/tests.rs", "crates/kojast/src/store.rs",
    "crates/kojast/src/view.rs", "crates/kojast/tests/acceptance.rs",
    "crates/kojast/tests/denied/mod.rs",
    "crates/kojast/tests/disk_facts.rs", "crates/kojast/tests/inotify_facts.rs",
    "crates/kojast/tests/serve.rs", "crates/kojast/tests/serve_facts.rs",
    "crates/kojast/tests/watch.rs", "crates/kojast/tests/windows_facts.rs",
    "xtask/src/churn.rs", "xtask/src/decisions.rs", "xtask/src/fixture.rs",
    "xtask/src/index_dump.rs", "xtask/src/main.rs", "xtask/src/os_listing.rs",
    "xtask/src/watcher.rs", "xtask/tests/listing_facts.rs",
];

/// Folders whose files are not in the repository.
#[rustfmt::skip]
const SKIPPED: &[&str] = &[".git", ".claude", "eval/results/local", "private", "target"];

#[rustfmt::skip]
const TEXTS: &[&str] = &[
    "rs", "md", "toml", "yml", "ps1", "py", "sh", "json", "jsonl", "log", "txt",
];

/// The files of these kinds below these folders of the repository: the path from the
/// top, with `/`, and the text.
fn files(folders: &[&str], kinds: &[&str]) -> Result<Vec<(String, String)>> {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut folders: Vec<_> = folders.iter().map(|folder| top.join(folder)).collect();
    let mut all = Vec::new();
    while let Some(folder) = folders.pop() {
        for item in fs::read_dir(folder)? {
            let item = item?;
            let (path, kind) = (item.path(), item.file_type()?);
            if kind.is_dir() && !SKIPPED.iter().any(|name| path.ends_with(name)) {
                folders.push(path);
            } else if kind.is_file() && kinds.iter().any(|k| path.extension() == Some(k.as_ref())) {
                let name = path.strip_prefix(&top)?.to_string_lossy();
                let text = String::from_utf8_lossy(&fs::read(&path)?).into_owned();
                all.push((name.replace('\\', "/"), text));
            }
        }
    }
    Ok(all)
}

/// Rust text taken apart: the code, with strings empty, and the comments. Both have the
/// lines of the text. A comment within a comment ends both.
fn apart(text: &str) -> (String, String) {
    let (mut code, mut comments) = (String::new(), String::new());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let comment = if rest.starts_with("//") {
            Some(rest.find('\n').unwrap_or(rest.len()))
        } else if rest.starts_with("/*") {
            Some(rest.find("*/").map_or(rest.len(), |at| at + 2))
        } else {
            None
        };
        let length = comment.or_else(|| literal(rest));
        let (part, after) = rest.split_at(length.unwrap_or(first.len_utf8()));
        let line_ends = "\n".repeat(part.matches('\n').count());
        let (of_code, of_comments) = match (comment, length) {
            (Some(_), _) => (line_ends, part.into()),
            (None, Some(_)) => (format!("\"\"{line_ends}"), line_ends),
            (None, None) => (part.into(), line_ends),
        };
        code.push_str(&of_code);
        comments.push_str(&of_comments);
        rest = after;
    }
    (code, comments)
}

/// How long the string or character is that `text` begins with, if it does.
fn literal(text: &str) -> Option<usize> {
    if let Some(after) = text.strip_prefix('r') {
        let quoted = after.trim_start_matches('#');
        let hashes = after.len() - quoted.len();
        let end = format!("\"{}", "#".repeat(hashes));
        let inside = quoted.strip_prefix('"')?;
        return Some(1 + hashes + 1 + inside.find(&end)? + end.len());
    }
    if text.starts_with('"') {
        let mut is_escaped = false;
        for (at, c) in text.char_indices().skip(1) {
            match c {
                _ if is_escaped => is_escaped = false,
                '\\' => is_escaped = true,
                '"' => return Some(at + 1),
                _ => {}
            }
        }
    }
    let inside = text.strip_prefix('\'')?;
    if inside.starts_with('\\') {
        return Some(1 + 2 + inside.get(2..)?.find('\'')? + 1);
    }
    let length = inside.chars().next()?.len_utf8();
    inside[length..].starts_with('\'').then_some(length + 2) // Or it is a lifetime.
}

fn words(code: &str) -> impl Iterator<Item = &str> {
    code.split(|c: char| !c.is_alphanumeric() && c != '_')
}

/// Where the first thing in brackets ends, or the text before `,` or `;` if that is first.
fn end_of_first(code: &str) -> usize {
    let mut depth = 0;
    for (at, c) in code.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth <= 1 => return at + 1,
            ')' | ']' | '}' => depth -= 1,
            ',' | ';' if depth == 0 => return at + 1,
            _ => {}
        }
    }
    code.len()
}

fn has_unsafe(code: &str) -> bool {
    words(code).any(|word| word == "unsafe")
}

/// Whether `code` has a `cfg`, in any of its forms, that asks for the system.
fn has_cfg(code: &str) -> bool {
    let of_system = ["target_os", "target_family", "windows", "unix"];
    code.split("cfg")
        .skip(1)
        .any(|piece| words(&piece[..end_of_first(piece)]).any(|word| of_system.contains(&word)))
}

/// The lines where `drop(` is given what a call returns.
fn drops_of_calls(code: &str) -> BTreeSet<usize> {
    let is_of_name = |c: char| c.is_alphanumeric() || c == '_';
    let is_call = |(at, _): (usize, &str)| {
        let (before, after) = (&code[..at], &code[at + "drop".len()..]);
        let given = &after[1..end_of_first(after)];
        !before.ends_with(is_of_name)
            && !before.ends_with("fn ")
            && given
                .split('(')
                .rev()
                .skip(1)
                .any(|name| name.ends_with(|c| is_of_name(c) || c == '>'))
    };
    let calls = code.match_indices("drop(").filter(|found| is_call(*found));
    calls
        .map(|(at, _)| code[..at].matches('\n').count())
        .collect()
}

/// The lines of product code that drop an error or a missing value and do not say why.
fn dropped(text: &str) -> Vec<usize> {
    let (code, comments) = apart(text);
    let code = without_tests(&code);
    let calls = drops_of_calls(&code);
    let (code, comments): (Vec<_>, Vec<_>) = (code.lines().collect(), comments.lines().collect());
    let says_why = |n: usize| {
        let comment = comments.get(n).map_or("", |comment| comment.trim());
        let why = comment.strip_prefix("// Dropped:");
        why.is_some_and(|why| !why.trim().is_empty())
    };
    let is_alone = |n: usize| code[n].trim().is_empty();
    let drops = [".ok()", "unwrap_or_default()", "let _ ="];
    (0..code.len())
        .filter(|n| calls.contains(n) || drops.iter().any(|form| code[*n].contains(form)))
        .filter(|n| !says_why(*n) && !(*n > 0 && is_alone(*n - 1) && says_why(*n - 1)))
        .map(|n| n + 1)
        .collect()
}

/// `code` with the items under `#[cfg(test)]` empty.
fn without_tests(code: &str) -> String {
    let mark = "#[cfg(test)]";
    let (mut kept, mut rest) = (String::new(), code);
    while let Some((before, item)) = rest.split_once(mark) {
        let mut end = 0;
        // Other attributes, the parameters and the body are each in brackets.
        while !item[..end].ends_with(['}', ';', ',']) && end < item.len() {
            end += end_of_first(&item[end..]);
        }
        kept.push_str(before);
        kept.push_str(&"\n".repeat(item[..end].matches('\n').count()));
        rest = &item[end..];
    }
    kept + rest
}

/// The names of people's home folders in a line. What does not begin like a name, as in
/// `<name>`, `$user` or `...`, stands for any.
fn homes(line: &str) -> Vec<&str> {
    let is_separator = |c: char| c == '/' || c == '\\';
    let is_of_name = |c: char| c.is_alphanumeric() || "._-".contains(c);
    let lower = line.to_ascii_lowercase();
    let mut found = Vec::new();
    for folder in ["users", "home"] {
        for (at, _) in lower.match_indices(folder) {
            let (before, rest) = line.split_at(at);
            let (as_written, after) = rest.split_at(folder.len());
            let above = before.trim_end_matches(is_separator);
            let is_homes = match as_written {
                "Users" => before.ends_with(is_separator),
                "home" => before.ends_with('/') && !above.ends_with(is_of_name),
                // Windows does not mind the case.
                _ => folder == "users" && before.ends_with(is_separator) && above.ends_with(':'),
            };
            let name = after.trim_start_matches(is_separator);
            let end = name.find(|c| !is_of_name(c)).unwrap_or(name.len());
            let name = name[..end].trim_matches('.');
            if is_homes && after.starts_with(is_separator) && !name.is_empty() {
                found.push(name);
            }
        }
    }
    found
}

/// Checks that the files that have something are those of a list, no more and no fewer.
fn only_in(listed: &[&str], what: &str, has: impl Fn(&str) -> bool) -> Result<()> {
    let files = files(&["crates", "xtask"], &["rs"])?;
    let with = files.iter().filter(|(_, text)| has(&apart(text).0));
    let with: BTreeSet<&str> = with.map(|(file, _)| file.as_str()).collect();
    let listed: BTreeSet<&str> = listed.iter().copied().collect();
    let new: Vec<_> = with.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&with).collect();
    assert!(new.is_empty(), "{what}, and not on the list: {new:?}");
    assert!(gone.is_empty(), "on the list without {what}: {gone:?}");
    Ok(())
}

#[test]
fn no_path_below_a_home_folder() -> Result<()> {
    let files = files(&[""], TEXTS)?;
    let mut wrong = Vec::new();
    for (file, text) in &files {
        for (n, line) in (1..).zip(text.lines()) {
            let homes = homes(line).into_iter();
            wrong.extend(homes.map(|name| format!("{file}:{n}: the home folder of {name}")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(files.len() > 100, "only {} files were read", files.len());
    Ok(())
}

#[test]
fn unsafe_only_in_listed_files() -> Result<()> {
    only_in(WITH_UNSAFE, "unsafe", has_unsafe)
}

#[test]
fn cfg_for_a_system_only_in_listed_files() -> Result<()> {
    only_in(WITH_CFG, "cfg for a system", has_cfg)
}

#[test]
fn what_is_dropped_says_why() -> Result<()> {
    let files = files(&["crates"], &["rs"])?;
    let is_product = |file: &str| file.contains("/src/") && !file.ends_with("/tests.rs");
    let product = files.iter().filter(|(file, _)| is_product(file));
    let (mut count, mut wrong) = (0, Vec::new());
    for (file, text) in product {
        count += 1;
        let lines = dropped(text).into_iter();
        wrong.extend(lines.map(|n| format!("{file}:{n}: no `// Dropped:` with a reason")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(count > 10, "only {count} files were read");
    Ok(())
}

/// Told by the name of "everyone" that `icacls` is given.
#[test]
fn a_right_to_a_folder_is_taken_away_in_one_file() -> Result<()> {
    let everyone = ["*S-1", "1-0"].join("-"); // Or this file would have it too.
    let files = files(&["crates", "xtask"], &["rs"])?;
    let with = files.iter().filter(|(_, text)| text.contains(&everyone));
    let with: BTreeSet<_> = with.map(|(file, _)| file.as_str()).collect();
    assert_eq!(with, BTreeSet::from(["crates/kojast/tests/denied/mod.rs"]));
    Ok(())
}

#[test]
#[rustfmt::skip]
fn a_home_folder_is_seen_in_every_spelling() {
    // Not written out, or this file would break the rule.
    let path = |text: &str| text.replace('|', "\\").replace('+', "/");
    for text in [
        "C:|Users|some.body|x", "\"d:||users||some.body||x\"", "file:+++C:+Users+some.body",
        "+c+Users+some.body", "in `+Users+some.body`", "+home+some.body+x", "HOME=+home+some.body",
    ] {
        assert_eq!(homes(&path(text)), ["some.body"], "{text}");
    }
    for text in [
        "C:|Users|<name>", "+home+$user+x", "`+home` and +home+ and +home+...",
        "https:++example.org+home+page", "target users+groups", "C:|Users",
    ] {
        assert!(homes(&path(text)).is_empty(), "{text}");
    }
}

#[test]
fn code_is_told_from_strings_and_comments() {
    let text = "a(\"// \\\" b\"); // c\n/* d\ne */ f('\"', '\\'', r#\"g\"\n\"#); h::<'i>(j)";
    let (code, comments) = apart(text);
    assert_eq!(code, "a(\"\"); \n\n f(\"\", \"\", \"\"\n); h::<'i>(j)");
    assert_eq!(comments, "// c\n/* d\ne */\n");

    assert!(has_unsafe("let a = unsafe { b() };"));
    assert!(has_unsafe("#[unsafe(no_mangle)]"));
    assert!(!has_unsafe("#![forbid(unsafe_code)]"));
    for asks in [
        "#[cfg(unix)]",
        "#[cfg(not(any(target_os = \"\", b)))]",
        "if cfg!(windows) {",
        "#[cfg_attr(\n    not(windows),\n    allow(c))]",
        "#[cfg(test)] #[cfg(windows)]",
        "cfg_select! { unix => {} }",
    ] {
        assert!(has_cfg(asks), "{asks}");
    }
    assert!(!has_cfg("#[cfg(test)] use std::os::windows::fs;"));
}

#[test]
fn a_drop_without_a_reason_is_seen() {
    let bare = "a.ok();\nlet _ = b();\nc.unwrap_or_default();\nd.unwrap_or(0);";
    assert_eq!(dropped(bare), [1, 2, 3]);
    let with_reasons = "a.ok(); // Dropped: why.\n// Dropped: why.\nlet _ = b();";
    assert!(dropped(with_reasons).is_empty());
    // No reason, a reason for the line before, one too far up, one in a string.
    let not_reasons = "a.ok(); // Dropped:\nb.ok(); // Dropped: why.\nc.ok();\n\
                       // Dropped: why.\n\nd.ok();\ne(\"// Dropped: why.\").ok();";
    assert_eq!(dropped(not_reasons), [1, 3, 6, 7]);
    let tests = "#[cfg(test)]\nmod tests {\n    fn a(b: [u8; 2]) { c.ok(); }\n}\nd.ok();\n\
                 #[cfg(test)]\n#[path = \"e\"]\nfn f(g: u8) {\n    h.ok();\n}\ni.ok();";
    assert_eq!(dropped(tests), [5, 11]);
}

/// What a call gives may be an error. That a value with a name is one cannot be seen here.
#[test]
fn a_result_given_to_drop_is_seen() {
    let bare = "drop(a.send(b));\nmem::drop(c(\"d\"));\ne => drop(\n    f::<G>(),\n),";
    assert_eq!(dropped(bare), [1, 2, 3]);
    let with_reason = "// Dropped: why.\ndrop(a.send(b));\ndrop(c()); // Dropped: why.";
    assert!(dropped(with_reason).is_empty());
    let no_calls = "drop(a);\ndrop((b, c.d));\nfn drop(&mut self) {}\nraindrop(e());\n\
                    drop_the_rest(f());\ng.map(drop);";
    assert!(dropped(no_calls).is_empty());
}
