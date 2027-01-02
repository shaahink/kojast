//! The model check: the same random changes go to the product's map and to the blocks, and
//! after each of them every entry and every answer of a fixed set of questions must be the
//! same. Blocks are tiny here, so that nearly every change meets a border between blocks,
//! and often their limit of name bytes is what fills them. Every fifth seed has a larger
//! tree and blocks of more than 64 entries, and every third has deep paths. The limits
//! that the product uses are met by the second check, in `check/usual.rs`.
//!
//! The ordinary tests run a few seeds. The full check, 100 seeds of 200 steps, is run on
//! request; its command is in `docs/verification.md`, section 2. `KOJAST_CHECK_SEEDS` and
//! `KOJAST_CHECK_STEPS` give other numbers.

mod made_up;
mod usual;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use super::fault::{self, Fault};
use super::path::odd_names;
use super::random::Random;
use super::{Blocks, Limits};
use crate::live::Look;
use crate::live::tests::reconciled;
use crate::model::{Model, Reply, go_on, wanted};
use crate::{Caller, Entry, Index, Kind, Misfit, Query, Row, Sort, Stopped, Threads, View};

/// Names that differ only in case; with letters below and above the separator; whose lower
/// case is longer, or ASCII; that the view `tidy` knows, and that are not valid Unicode.
fn some_names() -> Vec<OsString> {
    let texts = [
        "a",
        "A",
        "b",
        "B",
        "a b",
        "a-b",
        "a.b",
        "A.B",
        "a!",
        "a~",
        "ab",
        "aab",
        "Read Me.TXT",
        "readme.txt",
        "\u{e4}.txt",
        "\u{c4}.TXT",
        "20 \u{212a}",
        "\u{130}x",
        "\u{39f}\u{394}\u{39f}\u{3a3}",
        "a name that is longer than sixty-four letters, SO that Its Upper Case Letters need two",
        ".git",
        "node_modules",
        "Node_Modules",
        "target",
        "Cargo.toml",
        "bin",
        "B.csproj",
        "\u{c4}.csproj",
        "CACHEDIR.TAG",
        "Thumbs.db",
        "THUMBS.DB",
    ];
    let texts = texts.iter().map(OsString::from);
    texts.chain(odd_names()).collect()
}

/// Every name fits, and three or four of the longest do not.
const NAME_BYTES_LEAST: usize = 100;

/// Some are in no single name but in two names that can stand side by side ("ba").
const TEXTS: [&str; 25] = [
    "zqxj",
    "",
    "e",
    "ba",
    "aa",
    "txta",
    ".txt",
    "readme.txt",
    "txt READ",
    "B a",
    "a b",
    "\"a b\"",
    "aa .",
    "tx READ txt me .t",
    "xy",
    "\u{c4}",
    "\u{e4} TXT",
    "k",
    "\u{212a}",
    "i",
    "\u{307}x",
    "\u{3c3}",
    "\u{3c2}",
    "\u{fffd}",
    "need two",
];

/// Below folders whose names some others have in another case or begin with, and at any depth.
const BELOW: [&str; 8] = [
    "/a",
    "/A e",
    "\"/a b\" a",
    "/a/b",
    "/",
    "/A/B a",
    "/target",
    "\"/a name that is longer than sixty-four letters, so that its upper case letters need two\"",
];

/// Endings and kinds. One that stands only in the middle of names, or is only the beginning of
/// one, finds nothing.
const FORMS: [&str; 11] = [
    "ext:txt",
    "*.TXT",
    "ext:tx;b;db",
    "folder:",
    "file: a",
    "a ext:a",
    "folder: *.csproj",
    "/a ext:txt;b",
    "ext:toml /target",
    "*.txt ext:txt;b",
    "ext:a ext:b",
];

/// The questions asked after every change.
fn questions() -> Vec<Query<'static>> {
    let ask = |text, sort, view, limit| Query {
        text,
        sort,
        limit,
        view,
        problems: 0,
    };
    let mut all = Vec::new();
    for (i, text) in TEXTS.into_iter().enumerate() {
        all.push(ask(text, Sort::Path, View::All, [0, 3, 1][i % 3]));
    }
    for (i, text) in BELOW.into_iter().enumerate() {
        let (sort, view) = (
            [Sort::Path, Sort::Size][i % 2],
            [View::All, View::Tidy][i / 2 % 2],
        );
        all.push(ask(text, sort, view, [0, 3][i % 2]));
    }
    for (i, text) in FORMS.into_iter().enumerate() {
        let (sort, view) = (
            [Sort::Path, Sort::Size][i % 2],
            [View::All, View::Tidy][i / 2 % 2],
        );
        all.push(ask(text, sort, view, [0, 0, 2][i % 3]));
    }
    for text in ["", "a", "txt"] {
        for limit in [0, 3] {
            all.push(ask(text, Sort::Size, View::All, limit));
            all.push(ask(text, Sort::Size, View::Tidy, limit));
            all.push(ask(text, Sort::Path, View::Tidy, limit));
        }
    }
    all.push(ask("db", Sort::Path, View::Tidy, 0));
    all.push(ask("e", Sort::Path, View::Tidy, 2));
    all
}

#[derive(Debug)]
enum Change {
    Put(PathBuf, Entry),
    Remove(PathBuf),
    ClearBelow(PathBuf),
    /// A listing of a folder, with the names that events touched meanwhile. The rule for it is
    /// that of `live.rs`, run over the map and over the blocks.
    List(PathBuf, Vec<(OsString, Look)>, BTreeSet<OsString>),
}

fn some_entry(random: &mut Random) -> Entry {
    use Kind::{File, Folder, Link, Other};
    let kind = *random.pick(&[File, File, File, Folder, Folder, Folder, Link, Other]);
    let size = *random.pick(&[0, 1, 2, 2, 7, 4_294_967_295, 4_294_967_296, u64::MAX]);
    Entry {
        kind,
        size: (kind == File).then_some(size),
        modified: *random.pick(&[0, 5, 1_800_000_000, -1, -11_644_473_600, 4_294_967_296]),
    }
}

/// How the trees of one seed are.
struct Shape {
    names: Vec<OsString>,
    /// From so many entries on more goes than comes.
    full: usize,
    /// No folder with so many names in its path gets anything in it.
    deepest: usize,
}

/// A change that `live.rs` could make to this tree now.
fn some_change(random: &mut Random, model: &Model, shape: &Shape) -> Change {
    let entries = model.entries();
    let folders = entries.iter().filter(|(path, entry)| {
        entry.kind == Kind::Folder && path.components().count() < shape.deepest
    });
    let mut folders: Vec<&Path> = folders.map(|(path, _)| path.as_path()).collect();
    folders.push(Path::new(""));
    let mut folder = *random.pick(&folders);
    if shape.deepest > 10 && random.once_in(2) {
        let deepest = folders.iter().max_by_key(|path| path.components().count());
        folder = deepest.copied().unwrap_or(folder);
    }
    let new = folder.join(random.pick(&shape.names));
    let known: Vec<&PathBuf> = entries.keys().collect();
    if known.is_empty() {
        return Change::Put(new, some_entry(random));
    }
    let old = random.pick(&known).to_path_buf();
    // Small trees say more when something goes wrong, and are faster to go through.
    let is_full = entries.len() > shape.full;
    match random.below(if is_full { 45 } else { 100 }) {
        0..10 => Change::Remove(old),
        10..14 => Change::Remove(new),
        14..20 => Change::ClearBelow(folder.to_path_buf()),
        20..40 => {
            let (listed, touched) = some_listing(random, entries, folder, &shape.names);
            Change::List(folder.to_path_buf(), listed, touched)
        }
        40..55 => Change::Put(old, some_entry(random)),
        _ => Change::Put(new, some_entry(random)),
    }
}

/// Most of what is known, some of it changed, and something new. Some names are touched,
/// and of these a few are known, a few are listed too, and a few are neither. A few come
/// twice, and of a few no details could be read.
fn some_listing(
    random: &mut Random,
    entries: &BTreeMap<PathBuf, Entry>,
    folder: &Path,
    names: &[OsString],
) -> (Vec<(OsString, Look)>, BTreeSet<OsString>) {
    let (mut listed, mut touched) = (Vec::new(), BTreeSet::new());
    let children = entries
        .iter()
        .filter(|(path, _)| path.parent() == Some(folder));
    for (path, entry) in children {
        let Some(name) = path.file_name().map(OsString::from) else {
            continue;
        };
        if random.once_in(6) {
            touched.insert(name.clone());
        }
        let is_changed = random.once_in(6);
        if !random.once_in(6) {
            let now = if is_changed {
                some_entry(random)
            } else {
                *entry
            };
            listed.push((name.clone(), Look::Entry(now)));
        }
        if random.once_in(8) {
            let no = || "no".to_string();
            let entry = Look::Entry(some_entry(random));
            let looks = [
                Look::Nothing,
                Look::Unreadable(no()),
                Look::Failed(no()),
                entry,
            ];
            listed.push((name, random.pick(&looks).clone()));
        }
    }
    for _ in 0..random.below(6) {
        let new = Look::Entry(some_entry(random));
        listed.push((random.pick(names).clone(), new));
    }
    for _ in 0..random.below(3) {
        touched.insert(random.pick(names).clone());
    }
    (listed, touched)
}

/// Makes the change to both. An error says what they gave back.
fn apply(model: &mut Model, blocks: &mut Blocks, change: &Change) -> Result<(), String> {
    let fail = |why: Misfit| why.to_string();
    let (expected, given) = match change {
        Change::Put(path, entry) => {
            let (expected, given) = (model.put(path, *entry), blocks.put(path, *entry));
            (format!("{expected:?}"), format!("{given:?}"))
        }
        Change::Remove(path) => {
            model.remove(path);
            blocks.remove(path);
            return Ok(());
        }
        Change::ClearBelow(folder) => {
            let (expected, given) = (model.clear_below(folder), blocks.clear_below(folder));
            (format!("{expected:?}"), format!("{given:?}"))
        }
        Change::List(folder, listed, touched) => {
            let both = [
                Index::from(std::mem::take(model)),
                Index::from(std::mem::take(blocks)),
            ];
            let [expected, given] = both.map(|index| reconciled(index, folder, touched, listed));
            let (expected, given) = (expected.map_err(fail)?, given.map_err(fail)?);
            *model = expected.0.try_into()?;
            *blocks = given.0.try_into()?;
            (expected.1, given.1)
        }
    };
    if expected == given {
        Ok(())
    } else {
        Err(format!("it gave back {given} and not {expected}"))
    }
}

fn answer(blocks: &Blocks, query: &Query, threads: &impl Threads) -> Result<Reply, String> {
    let what = wanted(query).map_err(|why| format!("{query:?}: {why:?}"))?;
    let hits = match blocks.search(&what, threads, &go_on()) {
        Err(Stopped::NotInIndex) => return Ok(Reply::default()),
        hits => hits.map_err(|why| format!("{query:?}: {why:?}"))?,
    };
    Ok(Reply {
        has_folder: true,
        total: hits.total(),
        hidden: hits.hidden(),
        rows: hits.rows().collect(),
    })
}

/// The first row that is not the same in both.
fn compare_rows(mut given: impl Iterator<Item = Row>, expected: &[Row]) -> Result<(), String> {
    for (i, expected) in expected.iter().enumerate() {
        let given = given.next();
        if given.as_ref() != Some(expected) {
            return Err(format!("row {i} is {given:?} and not {expected:?}"));
        }
    }
    match given.next() {
        Some(row) => Err(format!("one row too many: {row:?}")),
        None => Ok(()),
    }
}

/// Every entry and every answer.
fn compare(
    blocks: &Blocks,
    rows: &[Row],
    answers: &[(Query, Reply)],
    counts: &mut Counts,
) -> Result<(), String> {
    compare_rows(blocks.rows(), rows).map_err(|why| format!("in the list of entries {why}"))?;
    if blocks.len() != rows.len() {
        let (is, should) = (blocks.len(), rows.len());
        return Err(format!("the number of entries is {is} and not {should}"));
    }
    for (query, expected) in answers {
        let given = answer(blocks, query, &Caller)?;
        let numbers = |reply: &Reply| (reply.has_folder, reply.total, reply.hidden);
        let (is, should) = (numbers(&given), numbers(expected));
        if is != should {
            return Err(format!(
                "{query:?}: folder, total and hidden are {is:?} and not {should:?}"
            ));
        }
        compare_rows(given.rows.into_iter(), &expected.rows)
            .map_err(|why| format!("{query:?}: {why}"))?;
        counts.answers += 1;
        if BELOW.contains(&query.text) {
            counts.below += expected.total;
            counts.no_folder += usize::from(!expected.has_folder);
        }
        if FORMS.contains(&query.text) {
            counts.forms += expected.total;
        }
        counts.hidden += expected.hidden;
    }
    Ok(())
}

/// A copy of the blocks, what it must answer, and after how many changes it is asked.
type Snapshot = (Blocks, Vec<Row>, Vec<(Query<'static>, Reply)>, usize);

#[derive(Debug, Default)]
struct Counts {
    changes: usize,
    answers: usize,
    /// Matches of a text that names a folder, and how many of those texts named none there is.
    below: usize,
    no_folder: usize,
    /// Matches of a text that asks for an ending or a kind.
    forms: usize,
    /// Matches that the view `tidy` has hidden.
    hidden: usize,
    snapshots: usize,
    packings: usize,
    most_entries: usize,
    deepest: usize,
}

/// One sequence. An error names the seed, the step and the first difference. All names in
/// it are made up.
fn run(seed: u64, steps: usize, counts: &mut Counts) -> Result<(), String> {
    let mut random = Random(seed);
    let is_large = seed.is_multiple_of(5);
    let limits = Limits {
        entries: if is_large {
            65 + random.below(136)
        } else {
            2 + random.below(8)
        },
        name_bytes: NAME_BYTES_LEAST + random.below(if is_large { 5000 } else { 300 }),
    };
    let shape = Shape {
        names: some_names(),
        full: if is_large { 500 } else { 100 },
        deepest: if seed.is_multiple_of(3) { 40 } else { 8 },
    };
    let mut model = Model::default();
    // Half of the seeds begin with a tree.
    if seed.is_multiple_of(2) {
        for _ in 0..shape.full {
            if let Change::Put(path, entry) = some_change(&mut random, &model, &shape) {
                let was = model.put(&path, entry);
                was.map_err(|why| format!("seed {seed}: {why}"))?;
            }
        }
    }
    let mut rows: Vec<Row> = model.rows().collect();
    rows.reverse(); // Rows may come in any order.
    let blocks = Blocks::with_limits(limits, rows);
    let mut blocks = blocks.map_err(|why| format!("seed {seed}: {why:?}"))?;
    let questions = questions();
    let mut snapshot: Option<Snapshot> = None;

    for step in 0..steps {
        let change = some_change(&mut random, &model, &shape);
        let context = |why: String| {
            format!("seed {seed}, step {step}, blocks of {limits:?}: {why}; after {change:?}")
        };
        apply(&mut model, &mut blocks, &change).map_err(context)?;
        if random.once_in(8) {
            let is_done = blocks.pack_some(1 + random.below(3));
            counts.packings += usize::from(is_done == Ok(true));
            is_done.map_err(|why| context(format!("packing: {why:?}")))?;
        }
        let rows: Vec<Row> = model.rows().collect();
        let answers = questions.iter().map(|q| Ok((*q, model.answer(q)?)));
        let answers: Vec<_> = answers.collect::<Result<_, String>>()?;
        compare(&blocks, &rows, &answers, counts).map_err(context)?;
        blocks.is_sound().map_err(|why| context(why.into()))?;
        for _ in 0..3 {
            let path = change_path(&change).join(random.pick(&shape.names));
            if blocks.get(&path) != model.get(&path) {
                return Err(context(format!("another entry at {path:?}")));
            }
        }

        // A snapshot must go on giving the answers of its own moment.
        snapshot = match snapshot {
            Some((then, rows, answers, 0)) => {
                compare(&then, &rows, &answers, counts)
                    .map_err(|why| context(format!("a snapshot changed: {why}")))?;
                counts.snapshots += 1;
                None
            }
            Some((then, rows, answers, left)) => Some((then, rows, answers, left - 1)),
            None => Some((blocks.clone(), rows, answers, random.below(10))),
        };
        counts.changes += 1;
        counts.most_entries = counts.most_entries.max(model.entries().len());
        let depths = model.entries().keys().map(|path| path.components().count());
        counts.deepest = counts.deepest.max(depths.max().unwrap_or(0));
    }
    Ok(())
}

fn change_path(change: &Change) -> &Path {
    match change {
        Change::Put(path, _) | Change::Remove(path) => path.parent().unwrap_or(path),
        Change::ClearBelow(folder) | Change::List(folder, ..) => folder,
    }
}

/// Runs the seeds and ends with the first difference.
fn run_all(seeds: RangeInclusive<u64>, steps: usize) -> Result<(), String> {
    let mut counts = Counts::default();
    for seed in seeds.clone() {
        run(seed, steps, &mut counts)?;
    }
    println!("model check, seeds {seeds:?} of {steps} steps, no difference: {counts:?}");
    Ok(())
}

/// What the gate runs, in some seconds.
const SEEDS: RangeInclusive<u64> = 1..=10;
const STEPS: usize = 60;

#[test]
fn the_blocks_agree_with_the_map() -> Result<(), String> {
    run_all(SEEDS, STEPS)
}

/// A check that finds nothing says something only if it finds a fault that is there.
#[track_caller]
fn assert_found(fault: Fault) {
    let found = fault::with(fault, || run_all(SEEDS, STEPS));
    println!("{fault:?} is found: {found:?}");
    assert!(found.is_err(), "{fault:?} is not found");
}

#[test]
fn a_wrong_depth_is_found() {
    assert_found(Fault::WrongDepth);
}

#[test]
fn a_match_across_two_names_is_found() {
    assert_found(Fault::MatchAcrossNames);
}

#[test]
fn a_split_at_the_wrong_place_is_found() {
    assert_found(Fault::SplitElsewhere);
}

#[test]
fn a_capital_lost_is_found() {
    assert_found(Fault::CapitalLost);
}

#[test]
fn a_folder_that_ends_one_entry_early_is_found() {
    assert_found(Fault::FolderEndsEarly);
}

#[test]
fn an_ending_matched_in_the_middle_of_a_name_is_found() {
    assert_found(Fault::EndingAnywhere);
}

#[test]
fn a_listing_that_removes_a_touched_name_is_found() {
    assert_found(Fault::TouchedIsRemoved);
}

/// On request, see the top of this file.
#[test]
#[ignore = "takes too long for the gate"]
fn the_blocks_agree_with_the_map_at_length() -> Result<(), String> {
    let (seeds, steps) = asked_for(100, 200)?;
    run_all(seeds, steps)
}

/// The seeds and steps that the environment names, or these.
fn asked_for(seeds: u64, steps: u64) -> Result<(RangeInclusive<u64>, usize), String> {
    let number = |name: &str, usual: u64| match std::env::var(name) {
        Ok(text) => text.parse().map_err(|why| format!("{name}: {why}")),
        Err(_) => Ok(usual),
    };
    let steps = number("KOJAST_CHECK_STEPS", steps)?;
    let steps = usize::try_from(steps).map_err(|why| why.to_string())?;
    Ok((1..=number("KOJAST_CHECK_SEEDS", seeds)?, steps))
}
