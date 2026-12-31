//! The product's blocks, as far as a search needs them. `find` and `end_by_walking` are
//! those of `crates/kojast-core/src/blocks.rs` at e3a3da4; the rest is this experiment's.

#[allow(dead_code)]
pub mod bits;
#[allow(dead_code)]
pub mod block;
#[allow(dead_code)]
pub mod build;
#[allow(dead_code)]
pub mod path;

use std::sync::Arc;

use block::{Block, Name};
use build::Builder;

use crate::{Raw, fault};

/// How large a block may become.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub entries: usize,
    pub name_bytes: usize,
}

impl Limits {
    pub const USUAL: Limits = Limits {
        entries: 512,
        name_bytes: 60_000,
    };
}

/// Block, then entry in it.
pub type Place = (usize, usize);

pub struct Tree {
    pub list: Vec<Arc<Block>>,
    /// How many entries are before each block, and in all. For the check and for counts.
    pub starts: Vec<usize>,
}

impl Tree {
    /// From rows in path order.
    pub fn new(rows: &[Raw], limits: Limits) -> Tree {
        let mut builder = Builder::new(limits);
        for row in rows {
            let bytes = path::to_bytes(&row.path).expect("a path of names");
            let (folder, name) = path::split(&bytes);
            let depth = path::names(folder).count().try_into().expect("a depth");
            let name = Name::new(name, limits).expect("a name that fits");
            builder.push(folder, depth, &name, row.entry);
        }
        let list = builder.finish();
        let mut starts = vec![0];
        for block in &list {
            starts.push(starts[starts.len() - 1] + block.len());
        }
        Tree { list, starts }
    }

    pub fn len(&self) -> usize {
        self.starts[self.list.len()]
    }

    /// The number of the entry in path order.
    pub fn number(&self, (block, at): Place) -> usize {
        self.starts[block] + at
    }

    pub fn place(&self, number: usize) -> Place {
        let block = self.starts.partition_point(|start| *start <= number) - 1;
        (block, number - self.starts[block])
    }

    pub fn path(&self, (block, at): Place) -> Vec<u8> {
        let block = &self.list[block];
        block.path(at, (0, &block.first))
    }

    pub fn find(&self, path: &[u8]) -> Option<Place> {
        let is_not_after = |block: &Arc<Block>| path::compare(&block.first, path).is_le();
        let block = self.list.partition_point(is_not_after).checked_sub(1)?;
        Some((block, self.list[block].find(path).ok()?))
    }

    pub fn is_folder(&self, (block, at): Place) -> bool {
        self.list[block].is_folder(at)
    }

    pub fn after(&self, (block, at): Place) -> Place {
        if at + 1 < self.list[block].len() {
            (block, at + 1)
        } else {
            (block + 1, 0)
        }
    }

    /// The first place after everything below an entry, as the product finds it: the depths
    /// of all entries below it are walked.
    pub fn end_by_walking(&self, (block, at): Place) -> Place {
        let depth = self.list[block].depth(at);
        let mut from = at + 1;
        for (i, next) in self.list.iter().enumerate().skip(block) {
            if let Some(end) = next.end_of_deeper(from, depth) {
                return (i, end);
            }
            from = 0;
        }
        (self.list.len(), 0)
    }

    /// The same by a binary search: the blocks that begin below the folder stand side by
    /// side, so only the last of them has to be walked. Keeps nothing more.
    pub fn end_by_searching(&self, place: Place, path: &[u8]) -> Place {
        let (block, at) = place;
        let is_below = |b: &Arc<Block>| {
            b.first.starts_with(path) && b.first.get(path.len()) == Some(&path::SEPARATOR)
        };
        let next = block + 1 + self.list[block + 1..].partition_point(is_below);
        let from = if next == block + 1 { at + 1 } else { 0 };
        let end = self.list[next - 1].end_of_deeper(from, self.list[block].depth(at));
        let end = end.map_or((next, 0), |end| (next - 1, end));
        match fault("end") {
            true => self.after(end),
            false => end,
        }
    }

    /// The folders meant by a path as typed: the one with exactly this path, or else all
    /// whose path is the same but for the case of letters.
    pub fn folders(&self, wanted: &[u8]) -> Vec<(Place, Vec<u8>)> {
        if let Some(place) = self.find(wanted).filter(|place| self.is_folder(*place)) {
            return vec![(place, wanted.to_vec())];
        }
        // What is below each folder found so far, from the root down.
        let mut found = vec![(None, Vec::new())];
        for name in path::names(wanted) {
            let lower = path::lower(name);
            let mut next = Vec::new();
            for (folder, above) in found {
                let (mut place, end) = match folder {
                    None => ((0, 0), (self.list.len(), 0)),
                    Some(at) => (self.after(at), self.end_by_searching(at, &above)),
                };
                while place < end {
                    let block = &self.list[place.0];
                    if !block.is_folder(place.1) {
                        place = self.after(place);
                        continue;
                    }
                    let exact: Vec<u8> = block.name(place.1).collect();
                    let path = path::join(&above, &exact);
                    let after = self.end_by_searching(place, &path);
                    if block.lower_name(place.1) == lower && !fault("case") {
                        next.push((Some(place), path));
                    }
                    place = after;
                }
            }
            found = next;
        }
        let known = |(place, path): (Option<Place>, _)| Some((place?, path));
        found.into_iter().filter_map(known).collect()
    }

    /// What is below any of these folders, as stretches in order that do not overlap.
    pub fn below(&self, folders: &[Vec<u8>]) -> Vec<(Place, Place)> {
        let mut parts: Vec<_> = folders
            .iter()
            .flat_map(|folder| self.folders(folder))
            .map(|(place, path)| (self.after(place), self.end_by_searching(place, &path)))
            .collect();
        parts.sort_unstable();
        // Of two folders one is below the other or they are apart.
        parts.dedup_by(|b, a| b.1 <= a.1);
        parts
    }
}
