//! DK-E5: size and time of change. That a named day is refused on Linux is in `tests/serve.rs`.
//! The bounds of a day by a made-up rule have no test yet: what hands the rule in is made with
//! the form.

use kojast::{Kind, unix_seconds};
use serde_json::{Value, json};
use std::time::SystemTime;

use super::{Item, Tree, assert_rows, write_file};
use crate::{Fallible, TestResult};

const KB: u64 = 1024;
const MB: u64 = 1024 * KB;

type IsWithin = fn(u64) -> bool;

/// What a bound in `read` may be.
type Bounds = &'static [Option<i64>];

fn has_size(item: &Item, is_within: impl Fn(u64) -> bool) -> bool {
    item.size.is_some_and(is_within)
}

/// The two bounds of `read[part]`. One that was not applied is null.
fn bounds(read: &Value, part: &str) -> Fallible<[Option<i64>; 2]> {
    match read[part].as_array().map(Vec::as_slice) {
        Some([from, to]) => {
            for bound in [from, to] {
                assert!(bound.is_null() || bound.is_i64(), "{part}: {read}");
            }
            Ok([from.as_i64(), to.as_i64()])
        }
        _ => Err(format!("no two bounds of {part}: {read}").into()),
    }
}

/// There is a file at each bound, one byte below it and one above. A folder has no size.
#[test]
fn a_size_is_compared_to_the_byte_at_each_bound_and_in_a_range() -> TestResult {
    let sizes = [
        0,
        1,
        KB - 1,
        KB,
        KB + 1,
        2 * KB - 1,
        2 * KB,
        2 * KB + 1,
        MB - 1,
        MB,
        MB + 1,
    ];
    let tree = Tree::on_the_disk(|root| {
        for size in sizes {
            write_file(&root.join(format!("of/{size} bytes")), size, 1_000_000_000)?;
        }
        Ok(())
    })?;
    // The design does not say whether `read` has the number that was typed or the first that is
    // within, so either is taken.
    let cases: [(&str, IsWithin, Bounds, Bounds); 6] = [
        ("size:>1kb", |n| n > KB, &[Some(1024), Some(1025)], &[None]),
        (
            "size:<1kb",
            |n| n < KB,
            &[None, Some(0)],
            &[Some(1023), Some(1024)],
        ),
        (
            "size:>1mb",
            |n| n > MB,
            &[Some(1 << 20), Some((1 << 20) + 1)],
            &[None],
        ),
        (
            "size:1kb..2kb",
            |n| (KB..=2 * KB).contains(&n),
            &[Some(1024)],
            &[Some(2048)],
        ),
        (
            "size:2kb..1mb",
            |n| (2 * KB..=MB).contains(&n),
            &[Some(2048)],
            &[Some(1 << 20)],
        ),
        ("size:empty", |n| n == 0, &[None, Some(0)], &[Some(0)]),
    ];
    for (text, is_within, from, to) in cases {
        let read = tree.assert_finds(text, |item| has_size(item, is_within))?;
        let found = bounds(&read, "size")?;
        assert!(from.contains(&found[0]), "{text}: {read}");
        assert!(to.contains(&found[1]), "{text}: {read}");
        assert_eq!(read.as_object().map(|read| read.len()), Some(1), "{read}");
        // On top of a word. The marker of the test is empty too and has not this one.
        let text = format!("bytes {text}");
        let is_row = |item: &Item| item.name().contains("bytes") && has_size(item, is_within);
        let read = tree.assert_finds(&text, is_row)?;
        assert_eq!(read["words"], json!(["bytes"]), "{text}");
    }
    let told = tree.told("bytes size:1kb..2kb")?;
    assert!(told.contains("size") && told.contains("bytes"), "{told}");
    Ok(())
}

/// Made by hand: no disk gives a file whose size cannot be told at will.
#[test]
fn an_entry_without_a_size_is_within_no_bounds() -> TestResult {
    let item = |path: &str, kind, size| Item {
        path: path.into(),
        kind,
        size,
        modified: 0,
    };
    let tree = Tree::made_up(vec![
        item("empty", Kind::File, Some(0)),
        item("folder", Kind::Folder, None),
        item("large", Kind::File, Some(5 * KB)),
        item("link", Kind::Link, None),
        item("not known", Kind::File, None),
        item("small", Kind::File, Some(KB)),
    ])?;
    for (text, expected) in [
        ("size:empty", &["empty"][..]),
        ("size:<1mb", &["empty", "large", "small"]),
        ("size:<1kb", &["empty"]),
        ("size:>1kb", &["large"]),
        ("size:1kb..1mb", &["large", "small"]),
    ] {
        tree.assert_finds(text, |item| {
            expected.contains(&&*item.name()) && item.size.is_some()
        })?;
    }
    Ok(())
}

/// The clock goes on between the making of the files and the question, so there is a file for
/// every second about the bound. `read` says which bound was applied: it has to lie where the
/// clock was meanwhile, and the rows are those of a naive search by it, to the second.
#[test]
fn a_span_finds_what_changed_since_then_to_the_second() -> TestResult {
    for (text, span) in [
        ("second dm:7days", 7 * 86_400),
        ("second dm:2hours", 2 * 3600),
    ] {
        let made = unix_seconds(SystemTime::now())?;
        let tree = Tree::on_the_disk(|root| {
            let about_the_bound = (-10..120).map(|n| made - span + n);
            for modified in about_the_bound.chain([made - 60, made - 30 * 86_400]) {
                let name = format!("of/second {modified}");
                write_file(&root.join(name), 1, modified)?;
            }
            Ok(())
        })?;
        for answer in tree.answers(text, &["--limit", "0"])? {
            let now = unix_seconds(SystemTime::now())?;
            let read = &answer["read"];
            assert_eq!(read["words"], json!(["second"]), "{text}");
            let [from, to] = bounds(read, "modified")?;
            let from = from.ok_or("no beginning")?;
            assert!(
                (made - span..=now - span).contains(&from),
                "{text}: {read}, made at {made} and asked before {now}"
            );
            assert!(to.is_none_or(|to| to >= made), "{text}: {read}");
            let is_row = |item: &&Item| item.name().contains("second") && item.modified >= from;
            let expected: Vec<&Item> = tree.items.iter().filter(is_row).collect();
            assert!((1..132).contains(&expected.len()), "{text}: {read}");
            assert_rows(text, &answer, &expected, expected.len())?;
        }
    }
    Ok(())
}
