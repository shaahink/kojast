//! Tests of the blocks by themselves; that they agree with the map is in `check.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;

use super::random::Random;
use super::*;

pub fn file(size: u64) -> Entry {
    Entry {
        kind: Kind::File,
        size: Some(size),
        modified: 0,
    }
}

pub fn folder() -> Entry {
    Entry {
        kind: Kind::Folder,
        size: None,
        modified: 0,
    }
}

pub fn row(path: impl Into<PathBuf>, entry: Entry) -> Row {
    let path = path.into();
    Row { path, entry }
}

/// How many blocks of `now` are not those of `then`.
pub fn rewritten(then: &Blocks, now: &Blocks) -> usize {
    let is_new = |block: &&Arc<Block>| !then.list.iter().any(|old| Arc::ptr_eq(old, block));
    now.list.iter().filter(is_new).count()
}

impl From<Unsound> for String {
    fn from(why: Unsound) -> Self {
        format!("{why:?}")
    }
}

/// `folders` folders with `files` files in each.
pub fn tree(folders: usize, files: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    for i in 0..folders {
        let path = PathBuf::from(format!("folder {i:04}"));
        let name = |j: usize| path.join(format!("File {j:05}.txt"));
        rows.extend((0..files).map(|j| row(name(j), file(j as u64))));
        rows.push(row(path, folder()));
    }
    rows
}

#[test]
fn an_entry_without_its_folder_is_a_misfit() -> Result<(), Misfit> {
    let no_folder = |path: &str| Misfit::NoFolder(path.into());
    let mut blocks = Blocks::from_rows(vec![row("a", folder()), row("b", file(1))])?;
    // No folder, a folder in none, a file as a folder, and paths that no entry has.
    for path in ["c/a", "a/b/c", "b/a", "", "..", "a/../b", "/a"] {
        let before: Vec<Row> = blocks.rows().collect();
        assert_eq!(blocks.put(path.as_ref(), file(1)), Err(no_folder(path)));
        assert_eq!(blocks.rows().collect::<Vec<_>>(), before);
        let rows = vec![row(path, file(1)), row("a", folder()), row("b", file(1))];
        let loaded = Blocks::from_rows(rows);
        assert_eq!(loaded.err(), Some(no_folder(path)));
    }
    // A folder of that name elsewhere, and one whose name only begins so, do not help.
    let rows = vec![
        row("a", folder()),
        row("a/c", folder()),
        row("c/d", file(1)),
    ];
    assert_eq!(Blocks::from_rows(rows).err(), Some(no_folder("c/d")));
    let rows = vec![row("a", folder()), row("ab/c", file(1))];
    assert_eq!(Blocks::from_rows(rows).err(), Some(no_folder("ab/c")));
    Ok(())
}

#[test]
fn a_doubled_name_cannot_be_put() -> Result<(), Misfit> {
    let mut blocks = Blocks::default();
    assert_eq!(blocks.put("a".as_ref(), file(1))?, None);
    assert_eq!(blocks.put("a".as_ref(), file(2))?, Some(file(1)));
    assert_eq!(blocks.rows().collect::<Vec<_>>(), [row("a", file(2))]);
    let rows = vec![row("a", file(1)), row("b", file(1)), row("a", file(2))];
    let twice = Some(Misfit::Twice("a".into()));
    assert_eq!(Blocks::from_rows(rows).err(), twice);
    Ok(())
}

#[test]
fn a_name_longer_than_a_block_is_a_misfit() -> Result<(), Misfit> {
    let longest = "a".repeat(Limits::USUAL.name_bytes);
    let too_long = format!("{longest}a");
    let mut blocks = Blocks::default();
    blocks.put(longest.as_ref(), file(1))?;
    blocks.put("b".as_ref(), file(1))?;
    let misfit = Misfit::TooLong(too_long.clone().into());
    assert_eq!(blocks.put(too_long.as_ref(), file(1)), Err(misfit.clone()));
    let rows = vec![row(too_long, file(1))];
    assert_eq!(Blocks::from_rows(rows).err(), Some(misfit));
    assert_eq!((blocks.len(), blocks.list.len()), (2, 2));
    Ok(())
}

/// 240 names of 250 bytes are as much as one block holds, long before 512 entries.
#[test]
fn a_block_at_its_limit_of_name_bytes() -> Result<(), String> {
    let name = |i: usize| format!("{i:0250}");
    let most = Limits::USUAL.name_bytes / 250;
    let rows = |count| (0..count).map(|i| row(name(2 * i), file(1))).collect();
    let mut blocks = Blocks::from_rows(rows(most)).map_err(|e| format!("{e:?}"))?;
    assert_eq!(blocks.list.len(), 1);
    assert_eq!(blocks.list[0].name_bytes(), Limits::USUAL.name_bytes);
    let more = Blocks::from_rows(rows(most + 1)).map_err(|e| format!("{e:?}"))?;
    assert_eq!(more.list.len(), 2);

    // One more in the middle, at the front and at the end, until there are many blocks.
    let mut random = Random(5);
    for i in 0..300 {
        let new = [1, 2 * most + i, 2 * random.below(most) + 1][i % 3];
        let put = blocks.put(name(new).as_ref(), file(2));
        put.map_err(|e| format!("{e:?}"))?;
        assert_eq!(blocks.get(name(new).as_ref()), Some(file(2)));
        if i % 50 == 0 {
            blocks.is_sound()?;
        }
    }
    assert!(blocks.list.len() > 2);
    Ok(())
}

#[test]
fn removing_much_leaves_few_blocks() -> Result<(), String> {
    let rows = tree(10, 500);
    let mut blocks = Blocks::from_rows(rows.clone()).map_err(|e| format!("{e:?}"))?;
    for row in rows.iter().filter(|row| row.entry.size.is_some()) {
        if row.entry.size.is_some_and(|size| size % 50 != 0) {
            blocks.remove(&row.path);
        }
    }
    blocks.is_sound()?;
    assert_eq!(blocks.len(), 10 * 11);
    assert!(blocks.list.len() <= 2, "{} blocks", blocks.list.len());
    blocks.remove(Path::new(""));
    assert_eq!((blocks.len(), blocks.list.len()), (0, 0));
    Ok(())
}

#[test]
fn a_snapshot_shares_what_a_change_leaves_alone() -> Result<(), Misfit> {
    let mut blocks = Blocks::from_rows(tree(20, 500))?;
    let then = blocks.clone();
    let rows: Vec<Row> = then.rows().collect();
    // As it is, so nothing is written.
    blocks.put(&rows[700].path, rows[700].entry)?;
    assert_eq!(rewritten(&then, &blocks), 0);
    blocks.put(&rows[700].path, file(9))?;
    assert_eq!(rewritten(&then, &blocks), 1);
    blocks.remove(&rows[3000].path);
    assert_eq!(rewritten(&then, &blocks), 2);
    assert_eq!(then.rows().collect::<Vec<_>>(), rows);
    assert_eq!(blocks.get(&rows[700].path), Some(file(9)));
    Ok(())
}

/// 3,000 entries in blocks of 64 at most, put in name by name and out of order, so that
/// most blocks are half full.
fn loose_blocks() -> Result<Blocks, Misfit> {
    let limits = Limits {
        entries: 64,
        ..Limits::USUAL
    };
    let mut rows = tree(6, 499);
    let mut random = Random(1);
    let mut blocks = Blocks {
        limits,
        ..Blocks::default()
    };
    for row in rows.extract_if(.., |row| row.entry.kind == Kind::Folder) {
        blocks.put(&row.path, row.entry)?;
    }
    while !rows.is_empty() {
        let row = rows.swap_remove(random.below(rows.len()));
        blocks.put(&row.path, row.entry)?;
    }
    Ok(blocks)
}

#[test]
fn packing_goes_by_ranges_and_changes_no_entry() -> Result<(), String> {
    let mut blocks = loose_blocks().map_err(|e| format!("{e:?}"))?;
    let (rows, loose) = (blocks.rows().collect::<Vec<_>>(), blocks.list.len());
    let mut calls = 1;
    loop {
        let then = blocks.clone();
        let is_done = blocks.pack_some(8).map_err(|e| format!("{e:?}"))?;
        // Those asked for, and the last one of the call before.
        assert!(rewritten(&then, &blocks) <= 9);
        blocks.is_sound()?;
        if is_done {
            break;
        }
        // A change in between, before and after the place where it goes on.
        for row in [&rows[1], &rows[rows.len() - 1]] {
            blocks.remove(&row.path);
            let put = blocks.put(&row.path, row.entry);
            put.map_err(|e| format!("{e:?}"))?;
        }
        calls += 1;
    }
    assert_eq!(calls, loose.div_ceil(8));
    assert_eq!(blocks.rows().collect::<Vec<_>>(), rows);
    let least = rows.len().div_ceil(blocks.limits.entries);
    assert!(
        blocks.list.len() <= least + 2,
        "{} blocks",
        blocks.list.len()
    );
    Ok(())
}

#[test]
fn it_is_loose_after_many_changes_or_with_much_room_unused() -> Result<(), Misfit> {
    let mut blocks = loose_blocks()?;
    assert!(!blocks.is_loose(), "a scan is not over");
    blocks.scan_is_over()?;
    assert!(!blocks.is_loose(), "nothing changed since");
    blocks.put("a new one".as_ref(), file(1))?;
    assert!(!blocks.is_loose(), "one change");

    // As many changes as there are entries; the last two are made here.
    blocks.changes = Some(blocks.len() - 2);
    for (size, is_loose) in [(2, false), (3, true)] {
        blocks.put("a new one".as_ref(), file(size))?;
        assert_eq!(blocks.is_loose(), is_loose);
    }
    assert!(!blocks.pack_some(8)?);
    assert!(blocks.is_loose(), "it is not done");
    while !blocks.pack_some(8)? {}
    assert!(!blocks.is_loose());

    // Few changes, but columns with much spare room.
    let mut blocks = Blocks::from_rows(tree(1, 200))?;
    for i in 0..60 {
        blocks.put(format!("z{i:02}").as_ref(), file(1))?;
    }
    assert!(blocks.changes < Some(blocks.len()));
    assert!(blocks.is_loose());
    Ok(())
}

/// Packing a small tree would give nothing back: its one block is as small as it can be.
#[test]
fn a_small_tree_that_is_packed_is_not_loose() -> Result<(), Misfit> {
    let rows = |size| ["a", "b", "c"].map(|name| row(name, file(size))).to_vec();
    let mut blocks = Blocks::from_rows(rows(1))?;
    blocks.put("a".as_ref(), file(2))?;
    assert_eq!(blocks.bytes(), Blocks::from_rows(rows(2))?.bytes());
    assert!(!blocks.is_loose());
    Ok(())
}

/// The list of blocks gives back its room too, or what is left after much was removed would be
/// loose again after every change.
#[test]
fn what_is_left_of_a_large_tree_is_not_loose_when_it_is_packed() -> Result<(), Misfit> {
    let mut rows = tree(1, 3);
    rows.push(row("z", folder()));
    let mut blocks = Blocks::from_rows(rows)?;
    for i in 0..2000 {
        let name = Path::new("z").join(format!("{i:0250}"));
        blocks.put(&name, file(1))?;
    }
    blocks.remove("z".as_ref());
    while !blocks.pack_some(8)? {}
    blocks.put("a new one".as_ref(), file(1))?;
    assert_eq!((blocks.list.len(), blocks.is_loose()), (1, false));
    Ok(())
}

#[test]
fn a_depth_that_cannot_be_is_found() -> Result<(), Misfit> {
    let limits = Limits::USUAL;
    // Depth 1 below a file; and depth 2 below a folder at the top.
    for (kind, wrong) in [(file(1), 1), (folder(), 2)] {
        let mut builder = Builder::new(limits);
        for (name, depth, entry) in [("a", 0, kind), ("b", wrong, file(1)), ("c", 0, file(1))] {
            if let Some(name) = Name::new(name.as_bytes(), limits) {
                builder.push(b"", depth, &name, entry);
            }
        }
        let mut blocks = Blocks {
            list: Arc::new(builder.finish()),
            ..Blocks::default()
        };
        assert!(matches!(blocks.scan_is_over(), Err(Misfit::NoFolder(_))));
        assert!(matches!(blocks.pack_some(1), Err(Misfit::NoFolder(_))));
    }
    // Across the border between two blocks.
    let mut blocks = Blocks::from_rows(tree(1, 1500))?;
    blocks.scan_is_over()?;
    blocks.blocks_mut().remove(0);
    assert!(blocks.scan_is_over().is_err());
    Ok(())
}

/// The file `a`, and an entry below it.
pub fn with_wrong_depth() -> Blocks {
    as_given(&[("", &[(0, "a", file(1)), (1, "b", file(1))])])
}

/// A folder, and the entries of a block: depth, name and what it is.
type Given<'a> = (&'a str, &'a [(u16, &'a str, Entry)]);

/// Blocks with these entries as they are, right or wrong; the first path of
/// each block is that of its first name in the folder given.
fn as_given(blocks: &[Given]) -> Blocks {
    let limits = Limits::USUAL;
    let mut list = Vec::new();
    for (folder, entries) in blocks {
        let mut block = Block::default();
        for (depth, name, entry) in *entries {
            if let Some(name) = Name::new(name.as_bytes(), limits) {
                block.push(*depth, &name, *entry);
            }
        }
        block.first = path::join(folder.as_bytes(), entries[0].1.as_bytes());
        list.push(Arc::new(block));
    }
    Blocks {
        list: Arc::new(list),
        ..Blocks::default()
    }
}

#[test]
fn what_is_wrong_with_unsound_blocks_is_named() {
    let (f, d) = (file(1), folder());
    let below = |folder: &str, name: &str| Path::new(folder).join(name);
    fn given(blocks: &[Given]) -> Result<(), Unsound> {
        as_given(blocks).is_sound()
    }
    assert_eq!(given(&[]), Ok(()));
    let right: [(&str, &[_]); 2] = [("", &[(0, "a", d), (1, "b", f)]), ("a", &[(1, "c", f)])];
    assert_eq!(given(&right), Ok(()));

    // In one block, twice the same, across two blocks, and below the separator: `a b` is
    // after all that is in `a`.
    let order = |name: &str| Err(Unsound::Order(name.into()));
    assert_eq!(given(&[("", &[(0, "b", f), (0, "a", f)])]), order("a"));
    assert_eq!(given(&[("", &[(0, "a", f), (0, "a", f)])]), order("a"));
    assert_eq!(
        given(&[("", &[(0, "b", f)]), ("", &[(0, "a", f)])]),
        order("a")
    );
    let entries = [(0, "a b", f), (0, "a", d), (1, "c", f)];
    assert_eq!(given(&[("", &entries)]), order("a"));

    // Another name, and the right name in another folder.
    let mut blocks = as_given(&right);
    Arc::make_mut(&mut blocks.blocks_mut()[1]).first = path::join(b"a", b"d");
    let first = |path| Err(Unsound::First(1, path));
    assert_eq!(blocks.is_sound(), first(below("a", "d")));
    assert_eq!(
        given(&[right[0], ("b", right[1].1)]),
        first(below("b", "c"))
    );

    let depth = Err(Unsound::Depth(below("a", "b")));
    assert_eq!(given(&[("", &[(0, "a", f), (1, "b", f)])]), depth);
    assert_eq!(given(&[("", &[(0, "a", f)]), ("a", &[(1, "b", f)])]), depth);

    // No entry, and more than the limits allow.
    let mut blocks = as_given(&right);
    blocks.blocks_mut()[1] = Arc::default();
    assert_eq!(blocks.is_sound(), Err(Unsound::Count(1)));
    let mut blocks = as_given(&right);
    blocks.limits.entries = 1;
    assert_eq!(blocks.is_sound(), Err(Unsound::Count(0)));
}

/// X59: rows come from the name as it is on the disk, and searches read another text.
#[test]
fn a_wrong_text_for_searches_is_unsound() -> Result<(), Misfit> {
    let mut names = path::odd_names();
    names.push("\u{c4}rger".into());
    for name in names {
        let text = Err(Unsound::Text(name.clone().into()));
        let rows = vec![
            row("a", file(1)),
            Row {
                path: name.into(),
                entry: file(1),
            },
        ];
        assert_eq!(Blocks::from_rows(rows.clone())?.is_sound(), Ok(()));
        let wrong = fault::with(fault::Fault::OddTextWrong, || {
            Blocks::from_rows(rows.clone())
        })?;
        assert_eq!(wrong.rows().collect::<Vec<_>>(), rows);
        assert_eq!(wrong.is_sound(), text);
    }
    Ok(())
}

fn names<T>(names: &[(&str, T)]) -> BTreeMap<OsString, T>
where
    T: Copy,
{
    let names = names.iter().map(|(name, value)| ((*name).into(), *value));
    names.collect()
}

fn touched(names: &[&str]) -> BTreeSet<OsString> {
    names.iter().map(OsString::from).collect()
}

/// The listing of a folder as it is known.
fn listing_of(blocks: &Blocks, folder: &str) -> BTreeMap<OsString, Entry> {
    let rows = blocks
        .rows()
        .filter(|row| row.path.parent() == Some(folder.as_ref()));
    rows.filter_map(|row| Some((row.path.file_name()?.into(), row.entry)))
        .collect()
}

#[test]
fn a_listing_in_which_nothing_changed_rewrites_nothing() -> Result<(), Misfit> {
    let mut blocks = Blocks::from_rows(tree(5, 2000))?;
    let then = blocks.clone();
    for folder in ["", "folder 0000", "folder 0003"] {
        let listed = listing_of(&blocks, folder);
        let gone =
            blocks.set_children(folder.as_ref(), &listed, &BTreeSet::new(), &BTreeSet::new())?;
        assert!(gone.is_empty());
        assert_eq!(rewritten(&then, &blocks), 0);
        assert!(Arc::ptr_eq(&then.list, &blocks.list), "not even the list");
        assert_eq!(blocks.changes, Some(0));
    }
    // One entry differs: one block is written.
    let mut listed = listing_of(&blocks, "folder 0003");
    listed.insert("File 00900.txt".into(), file(77));
    blocks.set_children(
        "folder 0003".as_ref(),
        &listed,
        &BTreeSet::new(),
        &BTreeSet::new(),
    )?;
    assert_eq!(rewritten(&then, &blocks), 1);
    Ok(())
}

/// `b` and `d` are new, and `c`, which an event has touched, stands between them.
#[test]
fn a_touched_name_between_two_new_ones_stays_there() -> Result<(), String> {
    for (known, limit) in [(true, 2), (true, 512), (false, 2), (false, 512)] {
        let limits = Limits {
            entries: limit,
            ..Limits::USUAL
        };
        let mut rows = vec![row("x", folder()), row("y", file(1))];
        if known {
            rows.extend([row("x/c", folder()), row("x/c/1", file(1))]);
        }
        let blocks = Blocks::with_limits(limits, rows.clone());
        let mut blocks = blocks.map_err(|e| format!("{e:?}"))?;
        // It was listed before the event, as something else.
        let listed = names(&[("b", file(1)), ("c", file(9)), ("d", file(1))]);
        let gone = blocks.set_children(
            "x".as_ref(),
            &listed,
            &touched(&["c", "e"]),
            &BTreeSet::new(),
        );
        assert_eq!(gone, Ok(Vec::new()));
        blocks.is_sound()?;
        rows.extend([row("x/b", file(1)), row("x/d", file(1))]);
        rows.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(blocks.rows().collect::<Vec<_>>(), rows);
    }
    Ok(())
}

#[test]
fn a_listing_gives_back_what_is_gone_or_no_folder_now() -> Result<(), String> {
    let rows = [
        row("a", folder()),
        row("a/1", file(1)),
        row("b", folder()),
        row("b/1", file(1)),
        row("c", file(1)),
        row("d", file(1)),
        row("e", folder()),
        row("e/1", file(1)),
    ];
    let mut blocks = Blocks::from_rows(rows.to_vec()).map_err(|e| format!("{e:?}"))?;
    // `a` stays, `b` is a file now, `c` a folder, `d` is gone and `e` too, but touched.
    let listed = names(&[("a", folder()), ("b", file(2)), ("c", folder())]);
    let gone = blocks.set_children("".as_ref(), &listed, &touched(&["e"]), &BTreeSet::new());
    assert_eq!(gone, Ok(vec!["b".into(), "d".into()]));
    let left: Vec<Row> = blocks.rows().collect();
    let expected = [
        row("a", folder()),
        row("a/1", file(1)),
        row("b", file(2)),
        row("c", folder()),
        row("e", folder()),
        row("e/1", file(1)),
    ];
    assert_eq!(left, expected);
    Ok(blocks.is_sound()?)
}

#[test]
fn a_listing_of_no_known_folder_is_a_misfit() -> Result<(), Misfit> {
    let mut blocks = Blocks::from_rows(vec![row("a", folder()), row("b", file(1))])?;
    let then = blocks.clone();
    let none = BTreeSet::new();
    let listed = names(&[("x", file(1))]);
    for folder in ["b", "c", "a/c", ".."] {
        let given = blocks.set_children(folder.as_ref(), &listed, &none, &BTreeSet::new());
        let path = Path::new(folder).join("x");
        assert_eq!(given, Err(Misfit::NoFolder(path)));
        // With nothing to put in there is nothing wrong.
        let given = blocks.set_children(folder.as_ref(), &BTreeMap::new(), &none, &BTreeSet::new());
        assert_eq!(given, Ok(Vec::new()));
        let given =
            blocks.set_children(folder.as_ref(), &listed, &touched(&["x"]), &BTreeSet::new());
        assert_eq!(given, Ok(Vec::new()));
    }
    for name in ["x/y", "..", ""] {
        let listed = names(&[("a", file(1)), (name, file(1))]);
        assert!(
            blocks
                .set_children("a".as_ref(), &listed, &none, &BTreeSet::new())
                .is_err()
        );
    }
    assert!(Arc::ptr_eq(&then.list, &blocks.list), "nothing was changed");
    Ok(())
}

/// Listed at once, listed again with every kind of change, and emptied; each in one pass,
/// so that no block is written more than once.
#[test]
fn a_folder_of_10_000_children() -> Result<(), String> {
    let misfit = |e: Misfit| format!("{e:?}");
    let name = |i: usize| OsString::from(format!("Child {i:06}"));
    let none = BTreeSet::new();
    let mut blocks = Blocks::from_rows(vec![row("a", folder()), row("b", file(1))]);
    let blocks = blocks.as_mut().map_err(|e| misfit(e.clone()))?;

    let mut listed: BTreeMap<_, _> = (0..10_000).map(|i| (name(2 * i), file(1))).collect();
    let gone = blocks.set_children("a".as_ref(), &listed, &none, &BTreeSet::new());
    assert_eq!(gone.map_err(misfit)?, [""; 0]);
    let least = 10_002_usize.div_ceil(Limits::USUAL.entries);
    assert!(blocks.list.len() <= least + 1);

    // Every second one gone, and a new one after each that is left.
    listed.retain(|name, _| name.to_string_lossy().ends_with(['0', '4', '8']));
    let left = listed.len();
    listed.extend((0..10_000).map(|i| (name(2 * i + 1), file(2))));
    let gone = blocks.set_children("a".as_ref(), &listed, &none, &BTreeSet::new());
    assert_eq!(gone.map_err(misfit)?.len(), 10_000 - left);
    blocks.is_sound()?;
    let least = (listed.len() + 2).div_ceil(Limits::USUAL.entries);
    assert!(blocks.list.len() <= least + 2);
    let known = blocks
        .rows()
        .filter(|row| row.path.starts_with("a"))
        .skip(1);
    let expected = listed
        .iter()
        .map(|(name, entry)| row(Path::new("a").join(name), *entry));
    assert!(known.eq(expected));

    let gone = blocks.set_children("a".as_ref(), &BTreeMap::new(), &none, &BTreeSet::new());
    assert_eq!(gone.map_err(misfit)?.len(), listed.len());
    assert_eq!(
        blocks.rows().collect::<Vec<_>>(),
        [row("a", folder()), row("b", file(1))]
    );
    Ok(())
}
