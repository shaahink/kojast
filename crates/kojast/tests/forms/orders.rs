//! DK-E4: orders by name and by time of change, both ways, for any limit. The naive search puts
//! every match in order. What is equal stays in the order of its path, whichever way the order
//! goes, as it does today in the order by size.

use std::cmp::Ordering;

use serde_json::json;

use super::{Item, Tree, assert_rows, write_file};
use crate::{Fallible, TestResult};

/// How many files [`tree`] has. Each has `.item` in its name, and no folder has.
const FILES: usize = 1200;

/// Names of every beginning, each in twelve folders, in capitals in every other one, and fewer
/// times and sizes than files: so nothing is in the order of its path by chance, and every key is
/// there more than once.
fn tree() -> Fallible<Tree> {
    let beginnings = [
        "zeta",
        "alpha",
        "beta",
        "\u{e9}lan",
        "_low",
        "10",
        "9",
        "be",
        "ab c",
        "omega",
    ];
    let tree = Tree::on_the_disk(|root| {
        for n in 0..FILES {
            let (folder, number, beginning) = (n % 12, n / 12 % 10, beginnings[n / 120]);
            let name = match folder % 2 {
                0 => format!("{beginning}{number}.item"),
                _ => format!("{}{number}.ITEM", beginning.to_uppercase()),
            };
            let size = u64::try_from(n * 31 % 50)?;
            let modified = 1_700_000_000 + i64::try_from(n * 7919 % 300)? * 3600;
            write_file(&root.join(format!("d{folder}")).join(name), size, modified)?;
        }
        Ok(())
    })?;
    Ok(tree)
}

type Order = fn(&Item, &Item) -> Ordering;

fn by_name(a: &Item, b: &Item) -> Ordering {
    a.name().cmp(&b.name())
}

fn by_time(a: &Item, b: &Item) -> Ordering {
    a.modified.cmp(&b.modified)
}

fn by_size(a: &Item, b: &Item) -> Ordering {
    a.size.cmp(&b.size)
}

/// Those with `word` in their name, in this order; the greatest first if it is `descending`.
fn in_order<'a>(items: &'a [Item], word: &str, order: Order, descending: bool) -> Vec<&'a Item> {
    let has_word = |item: &&Item| item.name().contains(word);
    let mut found: Vec<&Item> = items.iter().filter(has_word).collect();
    // Stable, and the items are in the order of their paths.
    found.sort_by(|a, b| match descending {
        true => order(b, a),
        false => order(a, b),
    });
    found
}

/// Both orders in both directions, asked with this limit, against a full sort. Without
/// `--descending` an order begins with what is looked for first: the start of the alphabet, and
/// the newest. So the oldest first is asked for in the text.
fn assert_orders(limit: &[&str], most: usize) -> TestResult {
    let tree = tree()?;
    let cases: [(&str, &[&str], Order, bool); 5] = [
        (".item", &["--sort", "name"], by_name, false),
        (".item", &["--sort", "name", "--descending"], by_name, true),
        (".item", &["--sort", "modified"], by_time, true),
        (
            ".item",
            &["--sort", "modified", "--descending"],
            by_time,
            true,
        ),
        (".item sort:dm-ascending", &[], by_time, false),
    ];
    for (text, options, order, descending) in cases {
        let what = format!("{text} {options:?}");
        let expected = in_order(&tree.items, ".item", order, descending);
        assert_eq!(expected.len(), FILES);
        let first = &expected[..most.min(FILES)];
        for answer in tree.answers(text, &[options, limit].concat())? {
            assert_rows(&what, &answer, first, FILES)?;
            assert_eq!(answer["read"]["words"], json!([".item"]), "{what}");
        }
    }
    Ok(())
}

/// A hundred is what is sent when no limit is given.
#[test]
fn the_first_hundred_by_name_and_by_time_are_those_of_a_full_sort() -> TestResult {
    assert_orders(&[], 100)
}

#[test]
fn the_first_thousand_by_name_and_by_time_are_those_of_a_full_sort() -> TestResult {
    assert_orders(&["--limit", "1000"], 1000)
}

#[test]
fn without_a_limit_every_match_is_in_order() -> TestResult {
    assert_orders(&["--limit", "0"], FILES)
}

/// Written out, so that the naive order itself is seen to be the one that is meant.
#[test]
fn names_that_are_equal_but_for_case_stand_together_in_the_order_of_their_paths() -> TestResult {
    let tree = Tree::on_the_disk(|root| {
        for file in [
            "a/same.TXT",
            "a/zed.txt",
            "b/Same.txt",
            "b/\u{c9}t\u{e9}.txt",
            "c/SAME.txt",
            "c/\u{e9}t\u{c9}.txt",
            "d/abc.txt",
            "d/same.txt",
        ] {
            write_file(&root.join(file), 1, 1_000_000_000)?;
        }
        Ok(())
    })?;
    let ascending = [
        "d/abc.txt",
        "a/same.TXT",
        "b/Same.txt",
        "c/SAME.txt",
        "d/same.txt",
        "a/zed.txt",
        "b/\u{c9}t\u{e9}.txt",
        "c/\u{e9}t\u{c9}.txt",
    ];
    let descending = [
        "b/\u{c9}t\u{e9}.txt",
        "c/\u{e9}t\u{c9}.txt",
        "a/zed.txt",
        "a/same.TXT",
        "b/Same.txt",
        "c/SAME.txt",
        "d/same.txt",
        "d/abc.txt",
    ];
    for (more, is_descending, written) in [
        (&["--sort", "name"][..], false, ascending),
        (&["--sort", "name", "--descending"], true, descending),
    ] {
        let expected = in_order(&tree.items, ".txt", by_name, is_descending);
        let paths: Vec<_> = expected.iter().map(|item| item.path.as_path()).collect();
        assert_eq!(paths, written.map(std::path::Path::new), "{more:?}");
        for answer in tree.answers(".txt", more)? {
            assert_rows(&format!("{more:?}"), &answer, &expected, 8)?;
        }
        // The cut falls among those that are equal.
        for answer in tree.answers(".txt", &[more, &["--limit", "4"]].concat())? {
            assert_rows(&format!("{more:?}, 4"), &answer, &expected[..4], 8)?;
        }
    }
    Ok(())
}

#[test]
fn an_order_in_the_text_beats_the_option_and_read_says_which_was_applied() -> TestResult {
    let tree = tree()?;
    let by_path: Order = |a, b| a.path.cmp(&b.path);
    let cases: [(&str, Order, &str, bool); 12] = [
        ("sort:name", by_name, "name", false),
        ("sort:name-ascending", by_name, "name", false),
        ("sort:name-descending", by_name, "name", true),
        ("sort:dm", by_time, "modified", true),
        ("sort:dm-ascending", by_time, "modified", false),
        ("sort:dm-descending", by_time, "modified", true),
        ("sort:size", by_size, "size", true),
        ("sort:size-ascending", by_size, "size", false),
        ("sort:size-descending", by_size, "size", true),
        ("sort:path", by_path, "path", false),
        ("sort:path-ascending", by_path, "path", false),
        ("sort:path-descending", by_path, "path", true),
    ];
    for (term, order, sort, descending) in cases {
        let text = format!(".item {term}");
        let expected = in_order(&tree.items, ".item", order, descending);
        // Another order than that of the text, each way.
        let option = if sort == "name" { "size" } else { "name" };
        for more in [&["--sort", option][..], &["--sort", option, "--descending"]] {
            let what = format!("{text} {more:?}");
            for answer in tree.answers(&text, more)? {
                assert_rows(&what, &answer, &expected[..100], FILES)?;
                let read = json!({ "words": [".item"], "sort": sort, "descending": descending });
                assert_eq!(answer["read"], read, "{what}");
            }
        }
    }
    let told = tree.told(".item sort:name-descending")?;
    assert!(
        told.contains("name") && told.contains("descending"),
        "{told}"
    );
    // Without one in the text the option is applied, and nothing else is said.
    for answer in tree.answers(".item", &["--sort", "name"])? {
        let expected = in_order(&tree.items, ".item", by_name, false);
        assert_rows("the option alone", &answer, &expected[..100], FILES)?;
        let sort = answer["read"].get("sort");
        assert!(sort.is_none_or(|sort| sort == "name"), "{sort:?}");
    }
    Ok(())
}
