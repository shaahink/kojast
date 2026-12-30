//! Ways to hold and search the names that were tried beside the one in use.

use std::collections::HashMap;
use std::time::Duration;

use memchr::memmem::Finder;

use crate::ask::Ask;
use crate::block::Columns;
use crate::blocks::Blocks;
use crate::measure::{millis, times};
use crate::path;

/// Each distinct name once, and a number per entry. Search the distinct names, mark
/// those that match, then go over the numbers of all entries. No changes, ASCII only.
struct Distinct {
    names: Vec<u8>,
    starts: Vec<u32>,
    of_entry: Vec<u32>,
}

impl Distinct {
    fn build(blocks: &Blocks) -> Self {
        let mut known: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut new = Distinct {
            names: Vec::new(),
            starts: Vec::new(),
            of_entry: Vec::new(),
        };
        for block in &blocks.list {
            block.each_path(|_, path| {
                let name = path::name(path);
                let id = *known.entry(name.to_vec()).or_insert_with(|| {
                    new.starts.push(new.names.len() as u32);
                    new.names.extend(name.iter().map(u8::to_ascii_lowercase));
                    new.names.push(0);
                    new.starts.len() as u32 - 1
                });
                new.of_entry.push(id);
            });
        }
        new
    }

    /// With a bit per byte of name for its case, as the blocks have.
    fn bytes(&self) -> usize {
        self.names.len() + self.names.len() / 8 + self.starts.len() * 4 + self.of_entry.len() * 4
    }

    fn search(&self, needle: &str) -> (usize, Vec<usize>) {
        let finder = Finder::new(needle);
        let mut is_match = vec![false; self.starts.len()];
        let (mut from, mut id) = (0, 0);
        while let Some(found) = finder.find(&self.names[from..]) {
            let at = (from + found) as u32;
            while self.starts.get(id + 1).is_some_and(|start| *start <= at) {
                id += 1;
            }
            is_match[id] = true;
            from = self
                .starts
                .get(id + 1)
                .map_or(self.names.len(), |start| *start as usize);
        }
        let hits = self
            .of_entry
            .iter()
            .enumerate()
            .filter(|(_, id)| is_match[**id as usize]);
        let first: Vec<usize> = hits.take(100).map(|(at, _)| at).collect();
        let total = self
            .of_entry
            .iter()
            .filter(|id| is_match[**id as usize])
            .count();
        (total, first)
    }
}

pub fn run(blocks: &Blocks) {
    let entries = blocks.len() as f64;
    let mut serial = blocks.clone();
    serial.parallel = false;

    println!(
        "\nTRIED: each distinct name once, against names side by side (one thread, ASCII only)"
    );
    let distinct = Distinct::build(blocks);
    let side_by_side: usize = blocks
        .list
        .iter()
        .map(|b| b.names_len() * 9 / 8 + b.len() * 2)
        .sum();
    println!(
        "  distinct names {} ({:.1}% of entries); names, case bits and offsets: {:.1} bytes per entry, side by side {:.1}",
        distinct.starts.len(),
        100.0 * distinct.starts.len() as f64 / entries,
        distinct.bytes() as f64 / entries,
        side_by_side as f64 / entries
    );
    for text in ["zqxjkvbw", "e", "readme"] {
        let once = times(21, || distinct.search(text));
        let beside = times(21, || serial.answer(&Ask::text(text)));
        println!(
            "  {text:<10} distinct {} ms, side by side {} ms",
            millis(once),
            millis(beside)
        );
    }

    println!(
        "\nTRIED: other block sizes (search on all threads; an edit is a new size for one of 2,000 entries)"
    );
    for max in [64, 128, 256, 512, 1024, 2048] {
        let mut other = Blocks::new(max);
        let mut open = crate::block::Block::default();
        for block in &blocks.list {
            block.each_path(|at, path| other.push(&mut open, path, block.entry(at)));
        }
        other.finish(open);
        let none = times(21, || other.answer(&Ask::text("zqxjkvbw")));
        let many = times(21, || other.answer(&Ask::text("e")));
        let step = (other.list.len() / 2000).max(1);
        let some: Vec<_> = other
            .list
            .iter()
            .step_by(step)
            .map(|b| b.path(b.len() / 2))
            .collect();
        let bytes = other.bytes() as f64 / entries;
        let edits = times(5, || {
            for path in &some {
                let place = other.find(path).expect("it is there");
                let entry = other.row(place).entry;
                other.put(path, entry);
            }
        });
        let inserts = times(1, || {
            for path in &some {
                let new = [path, &b"-new"[..]].concat();
                let place = other.find(path).expect("it is there");
                other.put(&new, other.row(place).entry);
            }
        });
        let each = |time: Duration| time.as_secs_f64() * 1e6 / some.len() as f64;
        println!(
            "  {max:>5}: {bytes:>5.1} bytes per entry, no match {} ms, e {} ms, an edit {:.1} us, a new name {:.1} us",
            millis(none),
            millis(many),
            each(edits.0),
            each(inserts.0)
        );
    }

    println!(
        "\nTRIED: the same names with every Latin letter made a Cyrillic one (no name is ASCII then)"
    );
    let mut other = Blocks::new(crate::blocks::BLOCK_MAX);
    let mut open = crate::block::Block::default();
    for block in &blocks.list {
        block.each_path(|at, path| {
            // Not in path order any more, which a search for names does not need.
            let name = String::from_utf8_lossy(path::name(path));
            let letter = |c: char| match c {
                'a'..='z' => char::from_u32(c as u32 - 'a' as u32 + 0x430),
                'A'..='Z' => char::from_u32(c as u32 - 'A' as u32 + 0x410),
                _ => Some(c),
            };
            let name: String = name.chars().filter_map(letter).collect();
            other.push(&mut open, name.as_bytes(), block.entry(at));
        });
    }
    other.finish(open);
    let mut serial = other.clone();
    for (text, what) in [
        ("\u{444}\u{444}\u{449}\u{449}\u{444}", "no match"),
        ("\u{434}", "the letter for e"),
    ] {
        let all = times(21, || other.answer(&Ask::text(text)));
        serial.parallel = false;
        let one = times(5, || serial.answer(&Ask::text(text)));
        println!(
            "  {what}: all threads {} ms, one thread {} ms",
            millis(all),
            millis(one)
        );
    }
    println!("  {:.1} bytes per entry", other.bytes() as f64 / entries);
}
