//! Tests of the blocks by themselves; that they agree with the map is in `check.rs`.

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

impl Blocks {
    /// What must hold after every change, besides what is in it.
    pub fn is_sound(&self) -> Result<(), String> {
        let mut before: Option<Vec<u8>> = None;
        for (i, block) in self.list.iter().enumerate() {
            let is_within = block.has_room(self.limits, 0, 0);
            if block.is_empty() || !is_within {
                return Err(format!("block {i} has {} entries", block.len()));
            }
            for at in 0..block.len() {
                let path = block.path(at, (0, &block.first));
                if path::names(&path).count() != block.depth(at) + 1 {
                    return Err(format!("the depth of entry {at} in block {i}"));
                }
                if before.is_some_and(|before| path::compare(&before, &path).is_ge()) {
                    return Err(format!("the order at entry {at} in block {i}"));
                }
                before = Some(path);
            }
        }
        self.check_depths(0..self.list.len())
            .map_err(|why| format!("{why:?}"))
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
