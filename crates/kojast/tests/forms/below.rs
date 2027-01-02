//! DK-E2b: below a folder, and the error `not_in_index`. What is said while the first scan
//! runs is in `tests/watch.rs`, where the scan can be held.

use std::fs;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::time::Instant;

use kojast::Kind;
use serde_json::{Value, json};

use super::{Item, Tree, assert_rows, on_the_disk, typed, write_file};
use crate::denied::Denied;
use crate::{Fallible, Home, TO_SETTLE, TestResult, assert_said, spellings};

/// Names beside a folder that begin as its name does stand close to it in any order.
const FILES: [&str; 13] = [
    "my dir/Report.txt",
    "my dir/sub/report.md",
    "my/report.txt",
    "other/2026/report.txt",
    "work/2026 old/report.txt",
    "work/2026-old/report.txt",
    "work/2026.txt",
    "work/2026/Report.pdf",
    "work/2026/deep/er/REPORT 2.txt",
    "work/2026/notes.txt",
    "work/2026/reports/x.txt",
    "work/20260/report.txt",
    "work/report.txt",
];

fn tree() -> Fallible<Tree> {
    Tree::on_the_disk(|root| {
        for file in FILES {
            write_file(&root.join(file), 1, 1_000_000_000)?;
        }
        Ok(())
    })
}

#[test]
fn below_a_folder_with_and_without_a_closing_separator_is_the_same() -> TestResult {
    let tree = tree()?;
    for folder in ["work/2026", "work/2026/deep", "work", "my"] {
        let path = tree.typed(folder)?;
        let closed = tree.typed(&format!("{folder}/"))?;
        for folder_typed in [&path, &closed] {
            let read = tree.assert_finds(folder_typed, |item| item.is_below(folder))?;
            assert_eq!(read, json!({ "below": path }), "{folder_typed}");
            for text in [
                format!("{folder_typed} report"),
                format!("RePort {folder_typed}"),
            ] {
                let is_row = |item: &Item| item.is_below(folder) && item.name().contains("report");
                let read = tree.assert_finds(&text, is_row)?;
                let expected = json!({ "below": path, "words": ["report"] });
                assert_eq!(read, expected, "{text}");
            }
        }
    }
    let told = tree.told(&format!("{} report", tree.typed("work/2026")?))?;
    assert!(told.contains("2026") && told.contains("report"), "{told}");
    Ok(())
}

/// Asked of a saved index that was made by hand: the disk of Windows holds no such folders.
#[test]
fn two_folders_that_differ_only_in_case_are_both_searched() -> TestResult {
    let item = |path: &str, kind| Item {
        path: path.into(),
        kind,
        size: (kind == Kind::File).then_some(1),
        modified: 0,
    };
    let mut items = Vec::new();
    for folder in [
        "SRC",
        "SRC/deep",
        "Src",
        "Src/Inner",
        "other",
        "other/src",
        "src",
        "src/inner",
        "src2",
    ] {
        items.push(item(folder, Kind::Folder));
        items.push(item(&format!("{folder}/a file"), Kind::File));
    }
    let tree = Tree::made_up(items)?;
    let is_below = |item: &Item, folders: &[&str]| folders.iter().any(|one| item.is_below(one));
    for typed in ["src", "Src", "SRC", "sRc"] {
        let text = tree.typed(typed)?;
        let read = tree.assert_finds(&text, |item| is_below(item, &["SRC", "Src", "src"]))?;
        // One thing was asked for, so one is named, as it was typed.
        assert_eq!(read["below"], text, "{text}");
        let text = format!("{text} FILE");
        tree.assert_finds(&text, |item| {
            is_below(item, &["SRC", "Src", "src"]) && item.name().contains("file")
        })?;
    }
    // On the way down too.
    let text = tree.typed("SRC/INNER")?;
    tree.assert_finds(&text, |item| is_below(item, &["Src/Inner", "src/inner"]))?;
    Ok(())
}

/// What the error says of itself, beside its code: what it has looked in and for, and how the
/// index stands, in the words of every answer.
#[track_caller]
fn assert_says_not_in_index(error: &Value, folder: &str, state: &str, status: &str) -> TestResult {
    let words = error["error"].as_str().ok_or("no words")?;
    assert!(words.contains("the index of "), "{words}");
    assert!(words.contains("has no folder"), "{words}");
    assert!(words.contains(folder), "{folder} is not in: {words}");
    // The engine does not know that.
    assert!(!words.contains("missing"), "{words}");
    assert_eq!(error["state"], state, "{error}");
    assert_eq!(error["status"], status, "{error}");
    assert!(error.get("results").is_none(), "{error}");
    Ok(())
}

#[test]
fn a_folder_the_index_does_not_have_is_an_error_and_not_an_empty_answer() -> TestResult {
    let tree = tree()?;
    let beside = format!("{}-more", tree.typed("")?);
    fs::create_dir(&beside)?;
    let above = Path::new(&beside).parent().ok_or("no folder")?;
    for folder in [
        tree.typed("nothing")?,
        tree.typed("work/nothing/2026")?,
        // The beginning of a name is no folder, and a file is none.
        tree.typed("work/202")?,
        tree.typed("work/report.txt")?,
        // Both are on the disk, and not in this index.
        typed(above, "")?,
        beside.clone(),
    ] {
        for text in [folder.clone(), format!("{folder} report")] {
            let error = tree.refused(&text, "not_in_index")?;
            assert_says_not_in_index(&error, &folder, "live", "complete")?;
            let said = tree.refused_when_saved(&text)?;
            assert!(said.contains("has no folder"), "{said}");
            assert!(said.contains(&folder), "{said}");
        }
    }
    Ok(())
}

/// Below a folder that could not be listed the one asked for can be there. So the error says
/// that the index is not whole, also when nothing waits any more.
#[test]
fn a_folder_below_one_that_was_refused_is_an_error_that_says_the_index_is_not_whole() -> TestResult
{
    let home = Home::new()?;
    let root = std::path::absolute(home.path("one"))?;
    write_file(&root.join("shut/inner/file"), 1, 1_000_000_000)?;
    let _shut = Denied::listing(root.join("shut"))?;
    let mut engine = home.serve(&root)?;
    engine.assert_serves();
    engine.settle(&root)?;
    let folder = typed(&root, "shut/inner")?;
    let start = Instant::now();
    let error = loop {
        let output = home.search(&folder, Some(&root), &["--json"])?;
        assert_said(&output, 1, &[]);
        assert!(output.stdout.is_empty(), "{output:?}");
        let said = String::from_utf8(output.stderr)?;
        let line = said.lines().find(|line| line.starts_with('{'));
        let error: Value = serde_json::from_str(line.ok_or("no line of JSON")?)?;
        assert_eq!(error["code"], "not_in_index", "{error}");
        if error["state"] != "behind" {
            break error;
        }
        assert!(start.elapsed() < TO_SETTLE, "{error}");
    };
    assert_says_not_in_index(&error, &folder, "live", "partial")
}

/// The whole folder `one` with `shut/inner` in it, and a saved index `partial` of it, made while
/// `shut` could not be listed, and one `complete`, made before.
fn saved_twice() -> Fallible<(Home, PathBuf)> {
    let home = Home::new()?;
    let root = std::path::absolute(home.path("one"))?;
    write_file(&root.join("shut/inner/file"), 1, 1_000_000_000)?;
    let save = |name: &str| -> TestResult {
        let mut index = home.command();
        let index = index.args(["index", "--root"]).arg(&root);
        let index = index.arg("--index-file").arg(home.path(name)).output()?;
        assert_said(&index, 0, &[&format!("status: {name}")]);
        Ok(())
    };
    save("complete")?;
    let shut = Denied::listing(root.join("shut"))?;
    save("partial")?;
    drop(shut);
    Ok((home, root))
}

/// What is said on stderr when the saved index `name` is asked for a folder it does not have.
fn refused_by(home: &Home, name: &str, folder: &str, more: &[&str]) -> Fallible<String> {
    let saved = home.path(name);
    let args = [&["--index-file", saved.to_str().ok_or("odd path")?], more];
    let output = home.search(folder, None, &args.concat())?;
    assert_said(&output, 1, &["has no folder", folder]);
    assert!(output.stdout.is_empty(), "{output:?}");
    Ok(String::from_utf8(output.stderr)?)
}

/// A saved index has in its file what it could not read, so it knows that it is not whole.
#[test]
fn a_saved_index_that_is_not_whole_says_so_of_a_folder_it_does_not_have() -> TestResult {
    let (home, root) = saved_twice()?;
    let whole = refused_by(&home, "complete", &typed(&root, "shut/other")?, &[])?;
    assert!(!whole.contains("not whole"), "{whole}");
    let said = refused_by(&home, "partial", &typed(&root, "shut/inner")?, &[])?;
    assert!(said.contains("the index is not whole"), "{said}");
    Ok(())
}

/// For a program, in the fields that an engine's error has.
#[test]
fn a_saved_index_says_as_json_how_it_stands_when_it_does_not_have_a_folder() -> TestResult {
    let (home, root) = saved_twice()?;
    for (name, folder) in [("complete", "shut/other"), ("partial", "shut/inner")] {
        let folder = typed(&root, folder)?;
        let said = refused_by(&home, name, &folder, &["--json"])?;
        let line = said.lines().find(|line| line.starts_with('{'));
        let line = line.ok_or_else(|| format!("no line of JSON in: {said}"))?;
        let error: Value = serde_json::from_str(line)?;
        assert_eq!(error["code"], "not_in_index", "{error}");
        assert_says_not_in_index(&error, &folder, "saved", name)?;
    }
    Ok(())
}

/// The engine is given a link, so its first line says two roots. Only an engine knows both.
#[test]
fn a_folder_is_compared_with_the_root_as_given_and_as_resolved() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    for file in ["sub/file", "sub/deep/file", "sub/other"] {
        write_file(&one.join(file), 1, 1_000_000_000)?;
    }
    let [_, link] = spellings(&home)?;
    let mut engine = home.serve(&link)?;
    engine.assert_serves();
    engine.settle(&one)?;
    let items = on_the_disk(&one)?;
    let below = items.iter().filter(|item| item.is_below("sub"));
    let expected: Vec<&Item> = below.filter(|item| item.name().contains("file")).collect();
    assert_eq!(expected.len(), 2);

    let hello: Value = serde_json::from_str(&engine.hello)?;
    let root = |field: &str| -> Fallible<String> {
        Ok(hello[field].as_str().ok_or("an odd root")?.to_string())
    };
    let (given, resolved) = (root("watching")?, root("resolved")?);
    assert_ne!(given, resolved);
    // On Windows a resolved root begins with `\\?\`, which nobody types, so it is known without
    // that too. Elsewhere this is the one before.
    let plain = resolved.strip_prefix(r"\\?\").unwrap_or(&resolved);
    for root in [&given, &resolved, plain] {
        let folder = typed(Path::new(root), "sub")?;
        for folder in [folder.clone(), folder.to_uppercase(), folder.to_lowercase()] {
            let text = format!("{folder} file");
            let start = Instant::now();
            let answer = loop {
                let output = home.search(&text, Some(&link), &["--json"])?;
                assert_said(&output, 0, &[]);
                let answer: Value = serde_json::from_slice(&output.stdout)?;
                if answer["state"] == "live" {
                    break answer;
                }
                assert!(start.elapsed() < TO_SETTLE, "{answer}");
            };
            assert_rows(&text, &answer, &expected, expected.len())?;
            let read = json!({ "below": folder, "words": ["file"] });
            assert_eq!(answer["read"], read, "{text}");
        }
    }
    // The same folder on the disk, and no spelling that the index knows.
    let around = typed(&std::path::absolute(home.path("two"))?, "")?;
    let around = typed(Path::new(&around), "../one/sub")?;
    let output = home.search(&around, Some(&link), &["--json"])?;
    assert_said(&output, 1, &["not_in_index", "has no folder"]);

    // A saved index has the root as it was given, and nothing else.
    let saved = home.path("saved");
    let mut index = home.command();
    let index = index.args(["index", "--root"]).arg(&link);
    assert_said(&index.arg("--index-file").arg(&saved).output()?, 0, &[]);
    let saved = ["--json", "--index-file", saved.to_str().ok_or("odd path")?];
    let ask = |root: &str| home.search(&typed(Path::new(root), "sub")?, None, &saved);
    let output = ask(&given)?;
    assert_said(&output, 0, &[]);
    let below: Vec<&Item> = items.iter().filter(|item| item.is_below("sub")).collect();
    assert_rows(&given, &serde_json::from_slice(&output.stdout)?, &below, 4)?;
    for root in [&resolved, plain] {
        let words = ["has no folder", "only the root it was given"];
        assert_said(&ask(root)?, 1, &words);
    }
    Ok(())
}

#[test]
fn a_full_path_in_quotes_is_a_folder() -> TestResult {
    let tree = tree()?;
    for (folder, typed) in [
        ("my dir", "my dir"),
        ("my dir", "my dir/"),
        ("my dir", "MY DIR"),
        ("my dir/sub", "my dir/sub"),
        // Without a space the quotes change nothing either.
        ("work/2026", "work/2026"),
    ] {
        let path = tree.typed(typed)?;
        let quoted = format!("\"{path}\"");
        let path = path.trim_end_matches(MAIN_SEPARATOR);
        let read = tree.assert_finds(&quoted, |item| item.is_below(folder))?;
        assert_eq!(read, json!({ "below": path }), "{quoted}");
        let text = format!("{quoted} report");
        let is_row = |item: &Item| item.is_below(folder) && item.name().contains("report");
        let read = tree.assert_finds(&text, is_row)?;
        let expected = json!({ "below": path, "words": ["report"] });
        assert_eq!(read, expected, "{text}");
    }
    Ok(())
}

#[test]
fn the_root_itself_as_the_folder_is_the_whole_index() -> TestResult {
    let tree = tree()?;
    let all: Vec<&Item> = tree.items.iter().collect();
    let given = tree.typed("")?;
    for root in [given.clone(), format!("{given}{MAIN_SEPARATOR}")] {
        for text in [root.clone(), format!("\"{root}\""), root.to_uppercase()] {
            for answer in tree.answers(&text, &["--limit", "0"])? {
                assert_rows(&text, &answer, &all, all.len())?;
                // As the engine was given it, however it was typed.
                assert_eq!(answer["read"], json!({ "below": given }), "{text}");
            }
        }
        let text = format!("{root} report");
        let read = tree.assert_finds(&text, |item| item.name().contains("report"))?;
        assert_eq!(read["words"], json!(["report"]), "{text}");
    }
    Ok(())
}
