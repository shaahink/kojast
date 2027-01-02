//! Tests of what a search asks for beside words, a kind and endings, in the blocks: against the
//! map and against what is right, and how much of the names is looked at. The search itself is in
//! `search.rs` and `block.rs`.

use super::search::tests::Many;
use super::tests::{file, folder, row, tree};
use super::{Blocks, Limits, fault};
use crate::model::{Model, go_on, wanted};
use crate::{Caller, Entry, Kind, Query, Row, Sort, Stopped, View};

/// Endings in the middle, alone, without a dot, at a dot that ends the name, in capitals, not
/// ASCII, one the beginning of another; on files, folders and a link.
fn nasty() -> Vec<Row> {
    let link = Entry {
        kind: Kind::Link,
        ..folder()
    };
    let files = [
        ".rs",
        "MAIN.RS",
        "a.b.rs",
        "a.c",
        "a.cs",
        "a.css",
        "a.rs.",
        "a.rs.bak",
        "a.rs.rs",
        "a.rsx",
        "ars",
        "node_modules/in.rs",
        "rs",
        "src.rs/a.rs",
        "src.rs/deep/b.Rs",
        "src.rs/rs.c",
        "x.\u{130}",
        "x.\u{c4}rs",
        "x.\u{e4}RS",
        "x\u{c4}.rS",
        "y.tar.gz",
    ];
    let folders = ["node_modules", "old.c", "src.rs", "src.rs/deep"];
    let mut rows: Vec<Row> = files
        .iter()
        .zip(0..)
        .map(|(path, size)| row(*path, file(size % 5)))
        .collect();
    rows.extend(folders.map(|path| row(path, folder())));
    rows.push(row("link.rs", link));
    rows
}

/// Each with how many of [`nasty`] are right, counted by hand.
const TEXTS: [(&str, usize); 36] = [
    ("ext:rs", 8),
    ("*.rs", 10),
    ("ext:RS a", 4),
    ("a ext:.rs", 4),
    ("ext:rs rs", 8),
    ("ext:rs .rs.", 1),
    ("ext:c", 2),
    ("ext:cs", 1),
    ("ext:c;css", 3),
    ("ext:css;c;cs;c", 4),
    ("*.c", 3),
    ("ext:gz", 1),
    ("ext:tar.gz", 1),
    ("ext:tar", 0),
    ("ext:r", 0),
    ("ext:r;cs;zz", 1),
    ("*.r", 0),
    ("ext:\u{c4}RS", 2),
    ("ext:i\u{307}", 1),
    ("ext:i", 0),
    ("folder:", 4),
    ("file:", 21),
    ("folder: *.rs", 1),
    ("file: *.rs", 8),
    ("folder: ext:rs", 0),
    ("folder: e", 2),
    ("/src.rs ext:rs", 2),
    ("ext:rs /SRC.rs b", 1),
    ("/src.rs folder:", 1),
    ("ext:rs *.rs", 8),
    ("ext:rs;c ext:c;gz", 2),
    ("*.rs *.b.rs", 1),
    ("ext:gz ext:tar.gz;rs", 1),
    ("ext:rs ext:c", 0),
    ("*.rs *.c", 0),
    ("/src.rs file: folder:", 0),
];

/// In blocks of every small size and of the usual one, each text in both views and orders, with
/// and without a limit, by one thread and in shares.
#[test]
fn what_an_ending_and_a_kind_find_is_what_the_map_has() -> Result<(), String> {
    let map = Model::from_rows(nasty()).map_err(|why| why.to_string())?;
    for entries in (1..=nasty().len()).chain([Limits::USUAL.entries]) {
        let limits = Limits {
            entries,
            ..Limits::USUAL
        };
        let blocks = Blocks::with_limits(limits, nasty()).map_err(|why| why.to_string())?;
        for (text, total) in TEXTS {
            for (view, sort) in [
                (View::All, Sort::Path),
                (View::Tidy, Sort::Path),
                (View::All, Sort::Size),
                (View::Tidy, Sort::Size),
            ] {
                for limit in [0, 1, 3] {
                    let mut query = Query::new(text);
                    (query.view, query.sort, query.limit) = (view, sort, limit);
                    let what = wanted(&query).map_err(|why| why.to_string())?;
                    let expected = map.answer(&query)?;
                    let context = format!("{query:?}, blocks of {entries}");
                    assert_eq!(expected.total + expected.hidden, total, "{context}");
                    let by_one = blocks.search(&what, &Caller, &go_on());
                    let in_shares = blocks.search(&what, &Many(3), &go_on());
                    for hits in [by_one, in_shares] {
                        let hits = hits.map_err(|why| format!("{context}: {why}"))?;
                        let numbers = (hits.total(), hits.hidden());
                        assert_eq!(numbers, (expected.total, expected.hidden), "{context}");
                        assert!(hits.rows().eq(expected.rows.iter().cloned()), "{context}");
                    }
                }
            }
        }
    }
    Ok(())
}

/// Terms that leave nothing do not hide that the folder is not there.
#[test]
fn a_folder_that_is_not_there_is_an_error_though_nothing_fits() -> Result<(), String> {
    let map = Model::from_rows(nasty()).map_err(|why| why.to_string())?;
    let blocks = Blocks::from_rows(nasty()).map_err(|why| why.to_string())?;
    for (text, is_there) in [("/src.rs *.a *.b", true), ("/none *.a *.b", false)] {
        let query = Query::new(text);
        let what = wanted(&query).map_err(|why| why.to_string())?;
        let given = blocks
            .search(&what, &Caller, &go_on())
            .map(|hits| hits.total());
        assert_eq!(
            given,
            if is_there {
                Ok(0)
            } else {
                Err(Stopped::NotInIndex)
            },
            "{text}"
        );
        assert_eq!(map.answer(&query)?.has_folder, is_there, "{text}");
    }
    Ok(())
}

/// The longer of a word and the ending is looked for first, as fewer names have it: one look for
/// each name that has it, and one that finds no more.
#[test]
fn a_word_that_is_longer_than_the_ending_is_looked_for_first() -> Result<(), String> {
    let blocks = Blocks::from_rows(tree(1, 400)).map_err(|why| why.to_string())?;
    let blocks_of_it = blocks.list.len();
    for text in ["ext:txt 00001", "00001 ext:txt"] {
        let what = wanted(&Query::new(text)).map_err(|why| why.to_string())?;
        let mut total = 0;
        let looks = fault::looks(|| {
            let hits = blocks.search(&what, &Caller, &go_on());
            total = hits.map_or(0, |hits| hits.total());
        });
        assert_eq!((total, looks), (1, 1 + blocks_of_it), "{text}");
    }
    Ok(())
}

/// A name that has another ending now is found by that one and no more by the old one, in the
/// index as it is changed; so is one that is a folder now.
#[test]
fn a_changed_name_is_found_by_its_new_ending() -> Result<(), String> {
    let mut blocks = Blocks::from_rows(nasty()).map_err(|why| why.to_string())?;
    let total = |blocks: &Blocks, text: &str| {
        let what = wanted(&Query::new(text)).map_err(|why| why.to_string())?;
        let hits = blocks.search(&what, &Caller, &go_on());
        hits.map(|hits| hits.total()).map_err(|why| why.to_string())
    };
    blocks.remove("MAIN.RS".as_ref());
    for (path, entry) in [("MAIN.CS", file(1)), ("a.b.rs", folder())] {
        blocks
            .put(path.as_ref(), entry)
            .map_err(|why| why.to_string())?;
    }
    for (text, expected) in [("ext:rs", 6), ("*.rs", 9), ("ext:cs", 2), ("folder:", 5)] {
        assert_eq!(total(&blocks, text)?, expected, "{text}");
    }
    Ok(())
}

/// The fast way: one ending is looked for as a word, and only the names that have it are
/// compared; and whatever is asked for, the
/// only paths that are built are those of the rows.
#[test]
fn names_are_compared_only_where_the_ending_was_found_as_a_word() -> Result<(), String> {
    let mut rows = tree(10, 1000);
    // In three names, of which two end so.
    for name in ["a.rs", "a.rs.txt", "b.RS"] {
        rows.push(row(format!("folder 0004/{name}"), file(1)));
    }
    let blocks = Blocks::from_rows(rows).map_err(|why| why.to_string())?;
    for (text, total, compared) in [
        ("ext:rs", 2, 3),
        ("*.rs", 2, 3),
        ("a ext:rs", 1, 2),
        ("a.rs ext:rs", 1, 2),
        ("ext:zqxj", 0, 0),
        // No file of these is a folder, and the kind is asked first.
        ("folder: *.rs", 0, 0),
        ("folder:", 10, 0),
        // Several are compared with each file's name once.
        ("ext:rs;zqxj;cs", 2, 10_003),
        ("file 00001 ext:rs;txt", 10, 10),
    ] {
        for limit in [0, 1] {
            let mut query = Query::new(text);
            query.limit = limit;
            let what = wanted(&query).map_err(|why| why.to_string())?;
            let mut found = (0, 0);
            let looked_at = fault::compared_and_paths(|| {
                let hits = blocks.search(&what, &Caller, &go_on());
                found = hits.map_or((0, 0), |hits| (hits.total(), hits.rows().count()));
            });
            let sent = if limit == 0 { total } else { total.min(limit) };
            assert_eq!(found, (total, sent), "{text}");
            assert_eq!(
                looked_at,
                (compared, sent),
                "{text}: names compared, paths built"
            );
        }
    }
    Ok(())
}
