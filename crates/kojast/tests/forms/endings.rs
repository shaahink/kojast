//! DK-E3: endings, kinds, files or folders.

use std::fs;

use kojast::Kind;
use serde_json::{Value, json};

use super::{Item, Tree, assert_rows, write_file};
use crate::{Fallible, TestResult};

fn tree() -> Fallible<Tree> {
    Tree::on_the_disk(|root| {
        for file in [
            ".rs",
            "a.b.rs",
            "main.rs",
            "main.rs.bak",
            "main.rsx",
            "rs",
            "rs.txt",
            "src/MAIN.RS",
            "src/lib.rs.old/main",
            "src/mainrs",
            "src/x.rs",
            "folder.rs/inside",
            "album.mp3/cover.png",
            "media/Song.MP3",
            "media/song.flac",
            "media/song.mp3.txt",
            "media/film.mp4",
            "media/mp3",
            "office/letter.docx",
            "office/packed.zip",
            "office/setup.exe",
            "office/zip.old",
        ] {
            write_file(&root.join(file), 1, 1_000_000_000)?;
        }
        Ok(fs::create_dir(root.join("empty"))?)
    })
}

/// A file whose name ends in a dot and one of `endings`.
fn ends_in(item: &Item, endings: &[&str]) -> bool {
    let name = item.name();
    let ends = |ending: &&str| name.ends_with(&format!(".{ending}"));
    item.is_file() && endings.iter().any(ends)
}

/// The endings of `read`, in the order of the alphabet.
fn endings_of(read: &Value) -> Fallible<Vec<&str>> {
    let endings = read["endings"].as_array();
    let endings = endings.ok_or_else(|| format!("no endings: {read}"))?;
    let endings: Option<Vec<&str>> = endings.iter().map(Value::as_str).collect();
    let mut endings = endings.ok_or("an ending that is no text")?;
    endings.sort_unstable();
    Ok(endings)
}

/// Among the names are some that hold the ending in the middle, that end so without a dot, and
/// that are nothing else; and a folder that ends so.
#[test]
fn an_ending_is_looked_for_at_the_end_of_a_files_name_alone() -> TestResult {
    let tree = tree()?;
    let read = tree.assert_finds("ext:rs", |item| ends_in(item, &["rs"]))?;
    assert_eq!(read, json!({ "endings": ["rs"] }));
    let is_row = |item: &Item| ends_in(item, &["rs"]) && item.name().contains("main");
    let read = tree.assert_finds("Main ext:rs", is_row)?;
    assert_eq!(read, json!({ "endings": ["rs"], "words": ["main"] }));
    let read = tree.assert_finds("ext:mp3;flac", |item| ends_in(item, &["mp3", "flac"]))?;
    assert_eq!(endings_of(&read)?, ["flac", "mp3"]);
    let told = tree.told("ext:flac song")?;
    assert!(told.contains("flac") && told.contains("song"), "{told}");
    Ok(())
}

#[test]
fn a_dot_or_a_star_and_a_dot_before_an_ending_is_passed_over() -> TestResult {
    let tree = tree()?;
    for text in ["ext:.rs", "ext:*.rs", "ext:RS", "ext:.Rs"] {
        let read = tree.assert_finds(text, |item| ends_in(item, &["rs"]))?;
        assert_eq!(read, json!({ "endings": ["rs"] }), "{text}");
    }
    let text = "ext:.mp3;*.flac";
    let read = tree.assert_finds(text, |item| ends_in(item, &["mp3", "flac"]))?;
    assert_eq!(endings_of(&read)?, ["flac", "mp3"], "{text}");
    Ok(())
}

/// The same engine takes the ending that is whole, so what is refused is the rest.
#[test]
fn a_star_in_an_ending_and_no_ending_are_refused() -> TestResult {
    let tree = tree()?;
    tree.assert_finds("ext:mp3", |item| ends_in(item, &["mp3"]))?;
    for (text, named) in [("ext:mp*", "mp*"), ("ext:", "ext:")] {
        for text in [text.to_string(), format!("song {text}")] {
            let error = tree.refused(&text, "unsupported")?;
            let words = error["error"].as_str().ok_or("no words")?;
            assert!(words.contains(named), "{text}: {words}");
            let said = tree.refused_when_saved(&text)?;
            assert!(said.contains(named), "{text}: {said}");
        }
    }
    Ok(())
}

#[test]
fn a_star_and_an_ending_find_folders_too() -> TestResult {
    let tree = tree()?;
    let is_row = |item: &Item| item.name().ends_with(".rs");
    let with_folder = |item: &Item| is_row(item) && item.kind == Kind::Folder;
    assert!(tree.items.iter().any(with_folder));
    let read = tree.assert_finds("*.rs", is_row)?;
    // How `read` says it is not designed. But it is not what `ext:rs` is read as, which finds
    // other rows, and it names the ending.
    let files_only = tree.assert_finds("ext:rs", |item| ends_in(item, &["rs"]))?;
    assert_ne!(read, files_only);
    assert!(read.to_string().contains("rs"), "{read}");
    tree.assert_finds("*.RS main", |item| {
        is_row(item) && item.name().contains("main")
    })?;
    Ok(())
}

#[test]
fn folder_alone_finds_every_folder_and_file_every_file() -> TestResult {
    let tree = tree()?;
    for (text, kind, word) in [
        ("folder:", Kind::Folder, "folder"),
        ("file:", Kind::File, "file"),
    ] {
        let read = tree.assert_finds(text, |item| item.kind == kind)?;
        assert_eq!(read, json!({ "kind": word }), "{text}");
        let text = format!("{text} rs");
        let is_row = |item: &Item| item.kind == kind && item.name().contains("rs");
        let read = tree.assert_finds(&text, is_row)?;
        assert_eq!(read, json!({ "kind": word, "words": ["rs"] }), "{text}");
    }
    Ok(())
}

/// The table of each kind is the form's own, and `read` says what was applied. So the naive
/// search goes by the endings of `read`, and of each table the test knows only what nobody would
/// leave out and what belongs to another.
#[test]
fn audio_and_its_kin_find_the_files_of_their_table() -> TestResult {
    let tree = tree()?;
    let known: [(&str, &[&str]); 6] = [
        ("audio:", &["flac", "mp3"]),
        ("zip:", &["zip"]),
        ("doc:", &["docx", "txt", "htm", "html"]),
        ("exe:", &["exe"]),
        ("image:", &["png"]),
        ("video:", &["mp4"]),
    ];
    for (text, own) in known {
        let answers = tree.answers(text, &["--limit", "0"])?;
        let read = &answers[0]["read"];
        let endings = endings_of(read)?;
        for (kind, theirs) in known {
            for ending in theirs {
                let is_in = endings.contains(ending);
                assert_eq!(is_in, kind == text, "{text}: {ending} in {read}");
            }
        }
        assert!(!endings.contains(&"rs"), "{text}: {read}");
        let found = tree.assert_finds(text, |item| ends_in(item, &endings))?;
        assert_eq!(&found, read, "{text}");
        // The files of the tree that end so are all of them of the known endings.
        tree.assert_finds(text, |item| ends_in(item, own))?;
    }
    let is_row = |item: &Item| ends_in(item, &["mp3", "flac"]) && item.name().contains("g.f");
    tree.assert_finds("audio: g.f", is_row)?;
    Ok(())
}

/// A tree for what two terms find together: names of two dots, and files of two tables.
fn mixed() -> Fallible<Tree> {
    Tree::on_the_disk(|root| {
        for file in [
            "a.b.rs",
            "main.rs",
            "backup.tar.gz",
            "notes.gz",
            "tar.gz",
            "media/Song.MP3",
            "media/song.flac",
            "media/film.mp4",
            "src.rs/inside.txt",
        ] {
            write_file(&root.join(file), 1, 1_000_000_000)?;
        }
        Ok(())
    })
}

/// The parts of `read` that each of two terms gives by itself, together.
fn both_parts(tree: &Tree, terms: [&str; 2]) -> Fallible<Value> {
    let mut parts = serde_json::Map::new();
    for term in terms {
        let read = &tree.answers(term, &[])?[0]["read"];
        parts.extend(read.as_object().ok_or("no read")?.clone());
    }
    Ok(Value::Object(parts))
}

/// Each part narrows the rest, a second of the same form too. Two terms of one part are read as
/// what is left of them; parts beside each other each say what was read.
#[test]
fn a_second_term_of_endings_or_of_a_kind_narrows_the_first() -> TestResult {
    let tree = mixed()?;
    for (one, other, endings, read) in [
        ("audio:", "*.mp3", &["mp3"][..], None),
        ("zip:", "*.tar.gz", &["tar.gz"], None),
        ("ext:rs", "*.rs", &["rs"], None),
        ("file:", "ext:rs", &["rs"], None),
        ("ext:gz", "ext:tar.gz", &["tar.gz"], Some(json!(["tar.gz"]))),
        (
            "ext:mp3;flac",
            "ext:flac;rs",
            &["flac"],
            Some(json!(["flac"])),
        ),
        ("audio:", "ext:mp3;mp4", &["mp3"], Some(json!(["mp3"]))),
        ("ext:rs", "ext:.RS", &["rs"], Some(json!(["rs"]))),
    ] {
        let read = match read {
            Some(endings) => json!({ "endings": endings }),
            None => both_parts(&tree, [one, other])?,
        };
        for text in [format!("{one} {other}"), format!("{other} {one}")] {
            let found = tree.assert_finds(&text, |item| ends_in(item, endings))?;
            assert_eq!(found, read, "{text}");
        }
    }
    let is_row = |item: &Item| item.name().ends_with(".b.rs");
    let read = tree.assert_finds("*.rs *.b.rs", is_row)?;
    assert_eq!(read, json!({ "name_ends": ".b.rs" }));
    for (text, kind, word) in [
        ("file: file:", Kind::File, "file"),
        ("folder: folder:", Kind::Folder, "folder"),
    ] {
        let read = tree.assert_finds(text, |item| item.kind == kind)?;
        assert_eq!(read, json!({ "kind": word }), "{text}");
    }
    Ok(())
}

/// Terms that leave nothing are no mistake of the text, so they are answered, and `read` says that
/// no entry of any index fits. A part is left out only when its own terms exclude each other;
/// every other part says what was read.
#[test]
fn terms_that_exclude_each_other_find_nothing_and_read_says_so() -> TestResult {
    let tree = mixed()?;
    for (one, other, are_of_one_part) in [
        ("ext:mp3", "ext:flac", true),
        ("audio:", "video:", true),
        ("*.mp3", "*.flac", true),
        ("file:", "folder:", true),
        ("audio:", "*.rs", false),
        ("folder:", "ext:rs", false),
    ] {
        let mut read = match are_of_one_part {
            true => json!({}),
            false => both_parts(&tree, [one, other])?,
        };
        read["nothing_fits"] = true.into();
        for text in [format!("{one} {other}"), format!("{other} {one}")] {
            for answer in tree.answers(&text, &["--limit", "0"])? {
                assert_rows(&text, &answer, &[], 0)?;
                assert_eq!(answer["hidden"], 0, "{text}: {answer}");
                assert_eq!(answer["read"], read, "{text}");
            }
        }
        // Each by itself has rows, so that it is the two together that have none.
        for text in [one, other] {
            assert_ne!(tree.answers(text, &[])?[0]["total"], 0, "{text}");
        }
    }
    let told = tree.told("song ext:mp3 ext:flac")?;
    assert!(told.contains("nothing can match"), "{told}");
    Ok(())
}

/// A quotation mark inside a term is a letter, and the term ends at the space. Who types
/// `ext:"a b"` means neither the ending `"a` nor the word `b"`.
#[test]
fn a_quotation_mark_behind_ext_is_refused() -> TestResult {
    let tree = mixed()?;
    for (text, named) in [
        ("ext:\"a b\"", "ext:\"a"),
        ("ext:\"rs\"", "ext:\"rs\""),
        ("song ext:mp3;\"flac\"", "ext:mp3;\"flac\""),
    ] {
        let error = tree.refused(text, "unsupported")?;
        let words = error["error"].as_str().ok_or("no words")?.to_string();
        for words in [words, tree.refused_when_saved(text)?] {
            for part in [named, "without quotation marks"] {
                assert!(words.contains(part), "{text}: {words}");
            }
        }
    }
    Ok(())
}

#[test]
fn an_empty_ending_in_a_list_is_refused_as_such() -> TestResult {
    let tree = mixed()?;
    for text in ["ext:rs;", "ext:;rs", "ext:rs;;c"] {
        let error = tree.refused(text, "unsupported")?;
        let words = error["error"].as_str().ok_or("no words")?;
        for part in [text, "an ending of the list is empty"] {
            assert!(words.contains(part), "{text}: {words}");
        }
    }
    Ok(())
}

/// Green before and after: what a terminal acts on is escaped in an ending as in a word.
#[test]
fn a_letter_that_a_terminal_acts_on_is_escaped_in_an_ending() -> TestResult {
    let tree = mixed()?;
    for text in ["ext:r\u{1b}[31m", "*.r\u{1b}[31m"] {
        let told = tree.told(text)?;
        assert!(
            told.contains(r"r\u{1b}[31m") && !told.contains('\u{1b}'),
            "{told:?}"
        );
    }
    Ok(())
}
