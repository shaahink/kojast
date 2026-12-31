//! Timings of the blocks, on request and on one thread, in this process alone; they judge nothing. The
//! command is in `docs/verification.md`, section 3.
//!
//! `KOJAST_INDEX_FILE` names a file that `kojast index` wrote for a tree of the disk.
//! It holds names of the disk, so it stays outside the repository. Without it a tree is
//! made up. Only questions, counts and times are printed, and never a name of the tree.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use kojast_core::{Blocks, Caller, Stop, Wanted};

use crate::{Entry, Index, Kind, Query, Row, SavedIndex, Sort, View, search};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// As many as a call of `pack_some` is to take (`docs/decisions.md`, K62).
const PACKED_AT_ONCE: usize = 32;

/// `folders` folders with `files` files in each.
fn tree(folders: usize, files: usize) -> Vec<Row> {
    let entry = |kind, size| Entry {
        kind,
        size,
        modified: 0,
    };
    let mut rows = Vec::new();
    for i in 0..folders {
        let folder = PathBuf::from(format!("folder {i:04}"));
        rows.extend((0..files).map(|j| Row {
            path: folder.join(format!("File {j:05}.txt")),
            entry: entry(Kind::File, Some(j as u64)),
        }));
        rows.push(Row {
            path: folder,
            entry: entry(Kind::Folder, None),
        });
    }
    rows
}

fn index() -> Result<SavedIndex> {
    if let Some(file) = std::env::var_os("KOJAST_INDEX_FILE") {
        return Ok(crate::load(Path::new(&file))?);
    }
    println!("a made-up tree; KOJAST_INDEX_FILE names a real one");
    Ok(SavedIndex {
        root: PathBuf::new(),
        taken_at: 0,
        refused: Vec::new(),
        failed: Vec::new(),
        entries: Index::from_rows(tree(300, 1000))?,
    })
}

fn packed(index: &SavedIndex) -> Result<Blocks> {
    let rows = index.entries.rows().collect();
    Ok(Blocks::from_rows(rows).map_err(|e| format!("{e:?}"))?)
}

/// Filled as a scan does it: a listing at a time, a folder before those in it.
fn by_listing(index: &SavedIndex) -> Result<Blocks> {
    let mut listings = BTreeMap::<(usize, PathBuf), BTreeMap<_, _>>::new();
    for Row { path, entry } in index.entries.rows() {
        let folder = path.parent().ok_or("an entry without a folder")?;
        let name = path.file_name().ok_or("an entry without a name")?;
        let depth = folder.components().count();
        let listing = listings.entry((depth, folder.to_path_buf())).or_default();
        listing.insert(name.to_os_string(), entry);
    }
    let (mut blocks, none) = (Blocks::default(), BTreeSet::new());
    let start = Instant::now();
    for ((_, folder), listed) in &listings {
        let gone = blocks.set_children(folder, listed, &none, &none);
        gone.map_err(|e| format!("{e:?}"))?;
    }
    println!("filled by {} listings: {:.1} ms", listings.len(), ms(start));
    let start = Instant::now();
    blocks.scan_is_over().map_err(|e| format!("{e:?}"))?;
    println!("depths checked: {:.2} ms", ms(start));
    Ok(blocks)
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// The median and the slowest of so many times, in ms.
fn times(count: usize, mut run: impl FnMut()) -> (f64, f64) {
    let one = |_| {
        let start = Instant::now();
        run();
        ms(start)
    };
    let mut times: Vec<f64> = (0..count).map(one).collect();
    times.sort_by(f64::total_cmp);
    let median = times.get(count / 2).copied().unwrap_or(0.0);
    (median, times.last().copied().unwrap_or(0.0))
}

fn say_size(what: &str, blocks: &Blocks) {
    let bytes = blocks.bytes() as f64 / blocks.len() as f64;
    let (entries, count) = (blocks.len(), blocks.block_count());
    println!("{what}: {entries} entries, {count} blocks, structures {bytes:.1} bytes per entry");
}

#[test]
#[ignore = "measures and judges nothing"]
fn the_standard_questions() -> Result<()> {
    let mut index = index()?;
    let (packed, listed) = (packed(&index)?, by_listing(&index)?);
    // What answers below as "map".
    index.entries = Index::from_rows_in_a_map(index.entries.rows().collect())?;
    say_size("packed", &packed);
    say_size("by listing", &listed);

    // A file name that few entries have, as in the prototype.
    let is_rare = |name: &str| {
        let query = question(name, Sort::Path, View::All);
        name.is_ascii()
            && !name.contains([' ', '"'])
            && name.len() > 6
            && ask(&packed, &query).is_ok_and(|total| total <= 10)
    };
    let rows = index.entries.rows().step_by(1 + index.entries.len() / 200);
    let mut names = rows.filter_map(|row| Some(row.path.file_name()?.to_str()?.to_string()));
    let exact = names.find(|name| is_rare(name));
    let exact = exact.as_deref().unwrap_or("zqxjkvbw.txt");

    println!("ms, one thread, with the first 100 rows: median, slowest");
    println!(
        "{:<18} {:>16} {:>16} {:>9}",
        "", "packed", "by listing", "map"
    );
    for (what, text, sort, view) in [
        ("no match", "zqxjkvbw", Sort::Path, View::All),
        ("e", "e", Sort::Path, View::All),
        ("e by size", "e", Sort::Size, View::All),
        ("ending", ".js", Sort::Path, View::All),
        ("exact file name", exact, Sort::Path, View::All),
        ("package json", "package json", Sort::Path, View::All),
        ("largest", "", Sort::Size, View::All),
        ("no match, tidy", "zqxjkvbw", Sort::Path, View::Tidy),
        ("e, tidy", "e", Sort::Path, View::Tidy),
        ("e by size, tidy", "e", Sort::Size, View::Tidy),
    ] {
        let query = question(text, sort, view);
        let total = search(&index, &query, 0)?.total;
        let of = |blocks: &Blocks| -> Result<(f64, f64)> {
            assert_eq!(ask(blocks, &query)?, total, "{what}");
            Ok(times(51, || assert_eq!(ask(blocks, &query), Ok(total))))
        };
        let (packed, listed) = (of(&packed)?, of(&listed)?);
        let map = times(5, || {
            assert!(search(&index, &query, 0).is_ok_and(|all| all.total == total));
        });
        println!(
            "{what:<18} {:>8.3} {:>7.3} {:>8.3} {:>7.3} {:>9.1}   {total} matches",
            packed.0, packed.1, listed.0, listed.1, map.0
        );
    }
    Ok(())
}

fn question(text: &str, sort: Sort, view: View) -> Query<'_> {
    Query {
        text,
        sort,
        limit: 100,
        view,
        problems: 0,
    }
}

/// Asks, builds the rows, and gives the total.
fn ask(blocks: &Blocks, query: &Query) -> std::result::Result<usize, String> {
    let stop: Stop = Arc::new(|| false);
    let what = Wanted::new(query).map_err(|e| format!("{e:?}"))?;
    let hits = blocks.search(&what, &Caller, &stop);
    let hits = hits.map_err(|e| format!("{e:?}"))?;
    assert!(hits.rows().count() <= 100);
    Ok(hits.total())
}

#[test]
#[ignore = "measures and judges nothing"]
fn packing_32_blocks() -> Result<()> {
    let mut blocks = by_listing(&index()?)?;
    say_size("before", &blocks);
    // Something must have changed, or it is not worth asking whether it is loose.
    let mut first = blocks.rows().next().ok_or("the tree is empty")?;
    first.entry.modified ^= 1;
    let was = blocks.put(&first.path, first.entry);
    was.map_err(|e| format!("{e:?}"))?;
    let loose = times(101, || {
        black_box(blocks.is_loose());
    });
    println!("is_loose: {:.3} ms, slowest {:.3}", loose.0, loose.1);
    let (mut all, start) = (Vec::new(), Instant::now());
    loop {
        let start = Instant::now();
        let is_done = blocks.pack_some(PACKED_AT_ONCE);
        all.push(ms(start));
        if is_done.map_err(|e| format!("{e:?}"))? {
            break;
        }
    }
    let whole = ms(start);
    all.sort_by(f64::total_cmp);
    let (median, slowest) = (all[all.len() / 2], all[all.len() - 1]);
    println!(
        "packing {PACKED_AT_ONCE} blocks: median {median:.2} ms, slowest {slowest:.2}, {} calls, {whole:.1} ms in all",
        all.len()
    );
    say_size("after", &blocks);
    Ok(())
}

/// A snapshot is held all the time, and a new one takes its place after each step, as when the
/// owner publishes.
#[test]
#[ignore = "measures and judges nothing"]
fn what_a_snapshot_costs() -> Result<()> {
    let mut blocks = by_listing(&index()?)?;
    say_size("before", &blocks);
    let made = times(1001, || {
        black_box(blocks.clone());
    });
    println!("made and dropped: {:.4} ms, slowest {:.4}", made.0, made.1);
    let rows: Vec<Row> = blocks.rows().step_by(1 + blocks.len() / 2000).collect();
    for is_held in [false, true] {
        let mut held = None;
        let mut at = rows.iter().cycle();
        let put = times(rows.len(), || {
            if let Some(Row { path, entry }) = at.next() {
                let mut entry = *entry;
                entry.modified ^= 1 + i64::from(is_held);
                held = is_held.then(|| blocks.clone());
                assert!(blocks.put(path, entry).is_ok());
            }
        });
        println!(
            "a change, snapshot held {is_held}: {:.4} ms, slowest {:.4}",
            put.0, put.1
        );
        let mut packed = blocks.clone();
        let (mut steps, mut is_done) = (Vec::new(), false);
        while !is_done {
            held = is_held.then(|| packed.clone());
            let start = Instant::now();
            is_done = packed
                .pack_some(PACKED_AT_ONCE)
                .map_err(|e| format!("{e:?}"))?;
            steps.push(ms(start));
        }
        steps.sort_by(f64::total_cmp);
        println!(
            "packing, snapshot held {is_held}: median {:.3} ms, slowest {:.3}, {} steps, {:.1} ms in all",
            steps[steps.len() / 2],
            steps[steps.len() - 1],
            steps.len(),
            steps.iter().sum::<f64>()
        );
        drop(held);
    }
    Ok(())
}
