//! Drives the model and both variants with the same generated changes on small trees and
//! compares every answer after every change. Blocks are tiny here (2 to 9 entries), so
//! that nearly every change meets a border between blocks. Every tenth seed has a larger
//! tree and blocks of 65 to 200, so that a block has more than one word of bits.

use std::collections::BTreeMap;
use std::sync::Arc;

use kojast::{Entry, Kind};

use crate::ask::{Answer, Ask};
use crate::block::Store;
use crate::blocks::{Blocks, BlocksOf};
use crate::change::Change;
use crate::delta::Delta;
use crate::fixed::Fixed;
use crate::model::{Model, bytes};
use crate::path;
use crate::pool::Way;
use crate::pool::own::Pool;
use crate::random::Random;

/// Names that differ only in case; with letters below and above the separator; with
/// letters whose lower case is longer, or ASCII; one that is not valid Unicode.
fn some_names() -> Vec<Vec<u8>> {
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
        "node_modules",
        "a name that is longer than sixty-four letters, SO that Its Upper Case Letters need two words",
    ];
    let mut names: Vec<Vec<u8>> = texts.iter().map(|text| text.as_bytes().to_vec()).collect();
    names.push(if cfg!(windows) {
        b"x\xED\xA0\x80Y".to_vec()
    } else {
        b"x\xFFY".to_vec()
    });
    names
}

/// Some are in no single name but in two names that can stand side by side ("ba").
const TEXTS: [&str; 23] = [
    "aa",
    "ba",
    "txta",
    "",
    "a",
    "A",
    "B a",
    "a b",
    "\"a b\"",
    "txt READ",
    "\u{c4}",
    "\u{e4} TXT",
    "k",
    "\u{212a}",
    "i",
    "\u{307}x",
    "\u{3c3}",
    "\u{3c2}",
    "\u{fffd}",
    "xy",
    "need two",
    "no such name",
    "aa .",
];

fn some_entry(random: &mut Random) -> Entry {
    let kind = [
        Kind::File,
        Kind::File,
        Kind::Folder,
        Kind::Folder,
        Kind::Link,
        Kind::Other,
    ];
    let kind = *random.pick(&kind);
    let size = *random.pick(&[0, 1, 2, 2, 7, 4_294_967_295, 4_294_967_296, u64::MAX / 2]);
    Entry {
        kind,
        size: (kind == Kind::File).then_some(size),
        modified: *random.pick(&[0, 5, 1_800_000_000, -1, -11_644_473_600, 4_294_967_296]),
    }
}

/// A change that `live.rs` could make to this tree now.
fn some_change(random: &mut Random, model: &Model, names: &[Vec<u8>], full: usize) -> Change {
    let entries: Vec<(&[u8], Kind)> = model
        .0
        .entries
        .iter()
        .map(|(path, entry)| (bytes(path), entry.kind))
        .collect();
    let mut folders: Vec<&[u8]> = vec![b""];
    folders.extend(
        entries
            .iter()
            .filter(|(_, kind)| *kind == Kind::Folder)
            .map(|(path, _)| path),
    );
    // Often a folder near the last ones, for deep trees; paths stay below about ten names.
    let mut folder = *random.pick(&folders);
    while path::depth(folder) > 8 {
        folder = *random.pick(&folders);
    }
    let new = path::join(folder, random.pick(names));
    if entries.is_empty() {
        return Change::Put(new, some_entry(random));
    }
    let old = random.pick(&entries).0.to_vec();
    // Small trees say more when something goes wrong, and are faster to go through.
    let is_full = entries.len() > full;
    match random.below(if is_full { 60 } else { 100 }) {
        0..8 => Change::Remove(old),
        8..24 => {
            // Neither may be below the other, and an entry does not move onto itself.
            let is_possible =
                old != new && !path::is_below(&old, &new) && !path::is_below(&new, &old);
            if is_possible {
                Change::Rename(old, new)
            } else {
                Change::Remove(new)
            }
        }
        24..34 => {
            let mut listed = BTreeMap::new();
            for (path, _) in &entries {
                let is_in =
                    path::is_below(path, folder) && path::join(folder, path::name(path)) == *path;
                if is_in && random.below(12) > 0 {
                    let mut entry = model.0.entries[&crate::model::to_path(path)];
                    if random.below(5) == 0 {
                        entry = some_entry(random);
                    }
                    listed.insert(path::name(path).to_vec(), entry);
                }
            }
            for _ in 0..random.below(4) {
                listed.insert(random.pick(names).clone(), some_entry(random));
            }
            Change::ListAgain(folder.to_vec(), listed.into_iter().collect())
        }
        34..46 => Change::Put(old, some_entry(random)),
        _ => Change::Put(new, some_entry(random)),
    }
}

fn some_asks(random: &mut Random, model: &Model) -> Vec<Ask> {
    let keys: Vec<&[u8]> = model.0.entries.keys().map(|path| bytes(path)).collect();
    let mut asks = Vec::new();
    for text in TEXTS {
        let limit = *random.pick(&[0, 0, 1, 3]);
        asks.push(Ask {
            limit,
            ..Ask::text(text)
        });
    }
    for limit in [0, 3] {
        asks.push(Ask {
            limit,
            by_size: true,
            ..Ask::text("")
        });
        asks.push(Ask {
            limit,
            by_size: true,
            ..Ask::text("a")
        });
        for text in ["", "a", "\u{e4}"] {
            let below = if keys.is_empty() {
                b"a".to_vec()
            } else {
                random.pick(&keys).to_vec()
            };
            asks.push(Ask {
                limit,
                below,
                ..Ask::text(text)
            });
        }
    }
    asks
}

/// Which deliberate fault to make, to see that the check notices.
#[derive(Clone, Copy, PartialEq)]
pub enum Fault {
    None,
    /// Every fiftieth change does not reach the variants.
    SkipEveryFiftieth,
}

#[derive(Default)]
pub struct Counts {
    pub changes: usize,
    pub answers: usize,
    pub merges: usize,
    pub changes_during_a_merge: usize,
    pub snapshots: usize,
    pub most_entries: usize,
}

/// One sequence. An error says what differed first; all names in it are made up.
pub fn run(seed: u64, steps: usize, fault: Fault, counts: &mut Counts) -> Result<(), String> {
    let names = some_names();
    let mut random = Random(seed);
    let is_large = seed % 10 == 0;
    let max = if is_large {
        65 + random.below(136)
    } else {
        2 + random.below(8)
    };
    let full = if is_large { 700 } else { 120 };
    let mut model = Model::empty();
    // Half of the seeds begin with a tree, so that the delta has a base from the start.
    if seed % 2 == 0 {
        for _ in 0..if is_large { 1500 } else { 100 } {
            let change = some_change(&mut random, &model, &names, full);
            if !is_large || matches!(change, Change::Put(..)) {
                model.apply(&change);
            }
        }
    }
    let entries = || {
        model
            .0
            .entries
            .iter()
            .map(|(path, entry)| (bytes(path), *entry))
    };
    let mut blocks = Blocks::build(max, entries());
    blocks.parallel = seed % 4 < 2;
    // The second experiment's: a listing as one change, and one buffer to a block, so
    // small that some entries need more than one. Asked with each way to share out.
    let mut runs = Blocks::build(max, entries());
    let mut small = BlocksOf::<Fixed<300>>::build(max, entries());
    let mut fixed = BlocksOf::<Fixed<4096>>::build(max, entries());
    let ways = [
        Way::Own(Pool::new(4).expect("start threads")),
        Way::Started(4),
        Way::One,
        Way::Rayon,
    ];
    let mut delta = Delta::new(Blocks::build(max, entries()));
    let mut merge_left: Option<usize> = None;
    type Then = (Blocks, Vec<(Ask, Answer)>, usize);
    let mut snapshot: Option<Then> = None;

    for step in 0..steps {
        let change = some_change(&mut random, &model, &names, full);
        let context = |what: &str| {
            format!("seed {seed}, step {step}, blocks of {max}, {what}, after {change:?}")
        };
        model.apply(&change);
        if fault == Fault::None || step % 50 != 49 {
            apply(&mut blocks, &change);
            apply_with_runs(&mut runs, &change);
            apply_with_runs(&mut small, &change);
            apply_with_runs(&mut fixed, &change);
            if step % 40 == 39 {
                runs.pack();
                small.pack();
                fixed.pack();
            }
            delta.apply(&change);
        }
        counts.changes += 1;
        counts.changes_during_a_merge += usize::from(merge_left.is_some());
        counts.most_entries = counts.most_entries.max(model.0.entries.len());

        // A merge goes on for 0 to 9 changes before its result is taken.
        match &mut merge_left {
            None if random.below(12) == 0 => {
                delta.begin_merge(max);
                merge_left = Some(random.below(10));
            }
            Some(0) => {
                delta.finish_merge();
                counts.merges += 1;
                merge_left = None;
            }
            Some(left) => *left -= 1,
            None => {}
        }

        blocks.assert_sound();
        runs.assert_sound();
        small.assert_sound();
        fixed.assert_sound();
        let shared = (
            Arc::new(runs.clone()),
            Arc::new(small.clone()),
            Arc::new(fixed.clone()),
        );
        if blocks.len() != model.0.entries.len() {
            return Err(context("another number of entries"));
        }
        let mut answers = Vec::new();
        for ask in some_asks(&mut random, &model) {
            let expected = model.answer(&ask);
            for (variant, answer) in [
                ("blocks", blocks.answer(&ask)),
                ("delta", delta.answer(&ask)),
                ("runs", shared.0.answer_by(&ask, &ways[step % 4])),
                ("small", shared.1.answer_by(&ask, &ways[(step + 1) % 4])),
                ("fixed", shared.2.answer_by(&ask, &ways[(step + 2) % 4])),
            ] {
                counts.answers += 1;
                if answer != expected {
                    let what = format!("{variant}, {ask:?}: {answer:?} and not {expected:?}");
                    return Err(context(&what));
                }
            }
            answers.push((ask, expected));
        }
        // A snapshot must go on giving the answers of its own moment.
        snapshot = match snapshot {
            Some((then, answers, 0)) => {
                counts.snapshots += 1;
                if answers
                    .iter()
                    .any(|(ask, answer)| then.answer(ask) != *answer)
                {
                    return Err(context("a snapshot changed"));
                }
                None
            }
            Some((then, answers, left)) => Some((then, answers, left - 1)),
            None => Some((blocks.clone(), answers, random.below(10))),
        };
    }
    Ok(())
}

/// As [`apply`], but a listing is one change.
pub fn apply_with_runs<B: Store>(blocks: &mut BlocksOf<B>, change: &Change) {
    match change {
        Change::Put(path, entry) => blocks.put(path, *entry),
        Change::Remove(path) => blocks.remove(path),
        Change::Rename(from, to) => blocks.rename(from, to),
        Change::ListAgain(folder, names) => {
            blocks.set_children(folder, names.clone());
        }
    }
}

pub fn apply(blocks: &mut Blocks, change: &Change) {
    match change {
        Change::Put(path, entry) => blocks.put(path, *entry),
        Change::Remove(path) => blocks.remove(path),
        Change::Rename(from, to) => blocks.rename(from, to),
        Change::ListAgain(folder, names) => blocks.list_again(folder, names),
    }
}
