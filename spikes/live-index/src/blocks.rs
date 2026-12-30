//! Variant "blocks": the whole index is one list of small blocks in path order, and
//! changes go straight into the block they belong to. There is no delta and no merge.
//! The blocks are shared: a copy of the list is a snapshot of the index, and a change
//! copies a block first if a snapshot still holds it.
//!
//! How a block keeps its columns is open (`Store`): in a buffer each as in the first
//! experiment, or all in one buffer of fixed size (`fixed.rs`).

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ops::Range;
use std::sync::Arc;

use kojast::{Entry, Kind};
use rayon::prelude::*;

use crate::ask::{Answer, Ask, Row, Text};
use crate::block::{Block, Columns, Store};
use crate::pool::Way;
use crate::{bits, path};

/// The most entries in a block. See the report for the sizes tried.
pub const BLOCK_MAX: usize = 512;

/// A place among the entries: block, then entry in it.
pub type Place = (usize, usize);

/// A matching entry and what it is ordered by; the greatest comes first.
pub type Hit = (u64, Reverse<Place>);

/// The blocks of the first experiment.
pub type Blocks = BlocksOf<Block>;

/// Entries with their names, in some order.
pub type Named = Vec<(Vec<u8>, Entry)>;

#[derive(Clone)]
pub struct BlocksOf<B> {
    pub list: Vec<Arc<B>>,
    max: usize,
    /// Whether a query is shared out over the threads.
    pub parallel: bool,
}

impl<B: Store> BlocksOf<B> {
    pub fn new(max: usize) -> Self {
        BlocksOf {
            list: Vec::new(),
            max,
            parallel: true,
        }
    }

    /// From entries in path order.
    pub fn build(max: usize, entries: impl Iterator<Item = (impl AsRef<[u8]>, Entry)>) -> Self {
        let mut blocks = Self::new(max);
        let mut block = Block::default();
        for (path, entry) in entries {
            let path = path.as_ref();
            blocks.push(&mut block, path, entry);
        }
        blocks.finish(block);
        blocks
    }

    /// For [`Blocks::build`] in pieces: `path` comes after all that was pushed before.
    pub fn push(&mut self, block: &mut Block, path: &[u8], entry: Entry) {
        let name = path::name(path);
        if !B::fits(block, self.max, name.len()) {
            self.finish(std::mem::take(block));
        }
        if block.len() == 0 {
            block.first = path.to_vec();
        }
        block.push(path::depth(path), name, entry);
    }

    pub fn finish(&mut self, block: Block) {
        if block.len() > 0 {
            self.list.push(Arc::new(B::from_block(block)));
        }
    }

    pub fn len(&self) -> usize {
        self.list.iter().map(|block| block.len()).sum()
    }

    pub fn find(&self, path: &[u8]) -> Result<Place, Place> {
        let after = self
            .list
            .partition_point(|block| path::compare(block.first(), path).is_le());
        let Some(at) = after.checked_sub(1) else {
            return Err((0, 0));
        };
        self.list[at]
            .find(path)
            .map(|i| (at, i))
            .map_err(|i| (at, i))
    }

    pub fn is_folder(&self, (block, at): Place) -> bool {
        self.list[block].is_folder(at)
    }

    /// The first place after everything below the entry at `(block, at)`.
    pub fn end_of(&self, (block, at): Place) -> Place {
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

    /// Where the entries below `folder` begin and end.
    pub fn below(&self, folder: &[u8]) -> (Place, Place) {
        if folder.is_empty() {
            return ((0, 0), (self.list.len(), 0));
        }
        match self.find(folder) {
            Ok(place) => ((place.0, place.1 + 1), self.end_of(place)),
            Err(place) => (place, place),
        }
    }

    /// Puts in or replaces one entry. As with the product's map, the folder it is in must
    /// be known (`live.rs` sees to that), and what was below a folder goes if the new
    /// entry is no folder.
    pub fn put(&mut self, path: &[u8], entry: Entry) {
        match self.find(path) {
            Ok(place) => {
                if entry.kind != Kind::Folder && self.is_folder(place) {
                    let end = self.end_of(place);
                    self.remove_range((place.0, place.1 + 1), end);
                }
                // Still there, but blocks may have been joined.
                let (block, at) = self.find(path).expect("only what is below was removed");
                Arc::make_mut(&mut self.list[block]).set(at, entry);
            }
            Err(place) => self.insert(place, path, entry),
        }
    }

    fn insert(&mut self, (at_block, at): Place, path: &[u8], entry: Entry) {
        if self.list.is_empty() {
            self.list.push(Arc::default());
        }
        let name = path::name(path);
        let (mut at_block, mut at) = (at_block, at);
        if !self.list[at_block].has_room(self.max, name.len()) {
            let half = self.list[at_block].len() / 2;
            self.split((at_block, half));
            if at > half {
                (at_block, at) = (at_block + 1, at - half);
            }
        }
        let block = Arc::make_mut(&mut self.list[at_block]);
        block.insert(at, path::depth(path), name, entry);
        if at == 0 {
            block.set_first(path.to_vec());
        }
    }

    /// Removes the entry and everything below it.
    pub fn remove(&mut self, path: &[u8]) {
        if let Ok(place) = self.find(path) {
            let end = self.end_of(place);
            self.remove_range(place, end);
        }
    }

    fn remove_range(&mut self, from: Place, to: Place) {
        let is_one_block = from.0 == to.0 || to == (from.0 + 1, 0);
        if !is_one_block || from.1 == 0 {
            drop(self.take_out(from, to));
        } else {
            let block = Arc::make_mut(&mut self.list[from.0]);
            let end = if from.0 == to.0 { to.1 } else { block.len() };
            block.remove(from.1..end);
            self.join(from.0 + 1);
            self.join(from.0);
        }
    }

    /// Takes whole blocks out, after making `from` and `to` borders between blocks.
    fn take_out(&mut self, from: Place, to: Place) -> Vec<Arc<B>> {
        // The later one first, so that the earlier place stays right.
        let to = self.split(to);
        let before = self.list.len();
        let from = self.split(from);
        let to = to + self.list.len() - before;
        let out = self.list.drain(from..to).collect();
        self.join(from);
        out
    }

    /// Makes `place` the beginning of a block, and says of which.
    fn split(&mut self, (block, at): Place) -> usize {
        if at == 0 {
            return block;
        }
        if at < self.list[block].len() {
            let old = &self.list[block];
            let head = old.part(0..at, old.first().to_vec());
            let tail = old.part(at..old.len(), old.path(at));
            self.list[block] = Arc::new(head);
            self.list.insert(block + 1, Arc::new(tail));
        }
        block + 1
    }

    /// Joins the block at `at` to the one before it if both are small, so that removing
    /// much does not leave many blocks with little in them.
    fn join(&mut self, at: usize) {
        if at == 0 || at >= self.list.len() {
            return;
        }
        let next = &self.list[at];
        if self.list[at - 1].joins(self.max, next) {
            let next = self.list.remove(at);
            Arc::make_mut(&mut self.list[at - 1]).append(&next);
        }
    }

    /// Gives the entry at `from` the path `to`, with everything below it. What was at
    /// `to` goes. `from` must exist, and neither may be below the other. The entries
    /// moved are not looked at one by one: only their depths and the first paths of
    /// their blocks change.
    pub fn rename(&mut self, from: &[u8], to: &[u8]) {
        self.remove(to);
        let Ok(place) = self.find(from) else {
            return;
        };
        let end = self.end_of(place);
        let root = self.list[place.0].entry(place.1);
        let below = self.take_out((place.0, place.1), end);
        // The entry itself gets a new name, so it is put in anew, and the rest behind it.
        let Err(target) = self.find(to) else {
            unreachable!("it was removed");
        };
        self.insert(target, to, root);
        let (block, at) = self.find(to).expect("just put in");
        let at = self.split((block, at + 1));
        let below: Vec<_> = below
            .into_par_iter()
            .enumerate()
            .filter_map(|(i, mut block)| {
                if i == 0 {
                    if block.len() == 1 {
                        return None;
                    }
                    block = Arc::new(block.part(1..block.len(), block.path(1)));
                }
                Arc::make_mut(&mut block).move_below(from, to);
                Some(block)
            })
            .collect();
        let end = at + below.len();
        self.list.splice(at..at, below);
        self.join(end);
        self.join(at);
    }

    /// Makes the names directly in `folder` these. A folder among them keeps what is
    /// known below it until it is read again itself, as in the product.
    pub fn list_again(&mut self, folder: &[u8], names: &[(Vec<u8>, Entry)]) {
        for name in self.names_in(folder) {
            if !names.iter().any(|(listed, _)| *listed == name) {
                self.remove(&path::join(folder, &name));
            }
        }
        for (name, entry) in names {
            self.put(&path::join(folder, name), *entry);
        }
    }

    /// The same as one change: what is listed as it is known is not touched, and new names
    /// that stand side by side are put in together. Says how many entries it changed.
    pub fn set_children(&mut self, folder: &[u8], mut listed: Named) -> usize {
        if !listed.is_sorted_by(|a, b| a.0 < b.0) {
            listed.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        }
        let (mut edited, mut gone) = (Vec::new(), Vec::new());
        // Each run of new names has no known name between them that stays.
        let mut runs: Vec<Named> = vec![Vec::new()];
        let mut names = listed.into_iter().peekable();
        self.each_child(folder, |place, name, entry| {
            while let Some(new) = names.next_if(|(listed, _)| listed[..] < *name) {
                runs.last_mut().expect("never empty").push(new);
            }
            match names.next_if(|(listed, _)| listed[..] == *name) {
                Some((name, now)) => {
                    if now != entry {
                        let loses_below = entry.kind == Kind::Folder && now.kind != entry.kind;
                        edited.push((place, loses_below.then_some(name), now));
                    }
                    if runs.last().is_some_and(|run| !run.is_empty()) {
                        runs.push(Vec::new());
                    }
                }
                None => gone.push(path::join(folder, name)),
            }
        });
        runs.last_mut().expect("never empty").extend(names);
        let new: usize = runs.iter().map(Vec::len).sum();
        let changed = edited.len() + gone.len() + new;
        // Places first, while they are right.
        for ((block, at), loses_below, entry) in &edited {
            if loses_below.is_none() {
                Arc::make_mut(&mut self.list[*block]).set(*at, *entry);
            }
        }
        for (_, name, entry) in edited {
            if let Some(name) = name {
                self.put(&path::join(folder, &name), entry);
            }
        }
        gone.iter().for_each(|path| self.remove(path));
        runs.iter().for_each(|run| self.insert_run(folder, run));
        changed
    }

    /// Puts in names of one folder that belong side by side.
    fn insert_run(&mut self, folder: &[u8], run: &[(Vec<u8>, Entry)]) {
        let Some((name, _)) = run.first() else {
            return;
        };
        let mut path = path::join(folder, name);
        let Err((at_block, at)) = self.find(&path) else {
            unreachable!("the names are new");
        };
        if self.list.is_empty() {
            self.list.push(Arc::default());
        }
        let old = &self.list[at_block];
        let mut open = old.copy(0..at, old.first().to_vec());
        let mut new = Self::new(self.max);
        let start = path.len() - name.len();
        for (name, entry) in run {
            path.truncate(start);
            path.extend_from_slice(name);
            new.push(&mut open, &path, *entry);
        }
        if at < old.len() {
            let tail = old.copy(at..old.len(), old.path(at));
            if B::fits_all(&open, self.max, &tail) {
                open.add(&tail);
            } else {
                new.finish(std::mem::replace(&mut open, tail));
            }
        }
        new.finish(open);
        let end = at_block + new.list.len();
        self.list.splice(at_block..=at_block, new.list);
        self.join(end);
        self.join(end - 1);
        self.join(at_block);
    }

    /// Calls `f` for each entry directly in `folder`, with its place and name.
    fn each_child(&self, folder: &[u8], mut f: impl FnMut(Place, &[u8], Entry)) {
        let (mut place, end) = self.below(folder);
        let mut name = Vec::new();
        while place < end {
            let block = &self.list[place.0];
            if place.1 == block.len() {
                place = (place.0 + 1, 0);
                continue;
            }
            name.clear();
            name.extend(block.name(place.1));
            f(place, &name, block.entry(place.1));
            place = self.end_of(place);
        }
    }

    /// The names directly in `folder`.
    fn names_in(&self, folder: &[u8]) -> Vec<Vec<u8>> {
        let (mut place, end) = self.below(folder);
        let mut names = Vec::new();
        while place < end {
            if place.1 == self.list[place.0].len() {
                place = (place.0 + 1, 0);
                continue;
            }
            names.push(path::name(&self.list[place.0].path(place.1)).to_vec());
            place = self.end_of(place);
        }
        names
    }

    /// Writes all blocks anew, full and without gaps between them in memory. Nothing needs
    /// this to be right; it is for seeing how much memory the changes left unused.
    pub fn pack(&mut self) {
        let mut new = Self::new(self.max);
        let mut open = Block::default();
        for block in std::mem::take(&mut self.list) {
            block.each_path(|at, path| new.push(&mut open, path, block.entry(at)));
        }
        new.finish(open);
        self.list = new.list;
    }

    pub fn row(&self, (block, at): Place) -> Row {
        let block = &self.list[block];
        Row {
            path: block.path(at),
            entry: block.entry(at),
        }
    }

    pub fn answer(&self, ask: &Ask) -> Answer {
        let (total, hits) = self.search(ask, &Dead::default());
        let rows = hits
            .iter()
            .map(|(_, Reverse(place))| self.row(*place))
            .collect();
        Answer { total, rows }
    }

    /// As [`BlocksOf::answer`], with the threads that `way` says. `self` is a snapshot.
    pub fn answer_by(self: &Arc<Self>, ask: &Ask, way: &Way) -> Answer {
        let search = self.search_for(ask);
        let blocks = search.blocks.clone();
        let threads = if matches!(way, Way::One) {
            1
        } else {
            way.threads() * 4
        };
        let share = blocks.len().div_ceil(threads).max(1);
        let count = blocks.len().div_ceil(share);
        let (index, dead) = (Arc::clone(self), Dead::default());
        let parts = way.share_out(count, move |i| {
            let from = blocks.start + i * share;
            index.search_some(&search, &dead, from..blocks.end.min(from + share))
        });
        let (total, hits) = gather(parts, ask);
        let rows = hits.iter().map(|(_, Reverse(place))| self.row(*place));
        Answer {
            total,
            rows: rows.collect(),
        }
    }

    fn search_for(&self, ask: &Ask) -> Search {
        let (from, to) = self.below(&ask.below);
        Search {
            text: Text::new(&ask.text),
            from,
            to,
            blocks: from.0..self.list.len().min(to.0 + 1),
            most: ask.most(),
            by_size: ask.by_size,
        }
    }

    /// How many entries match, and the first of them in the order asked for.
    pub fn search(&self, ask: &Ask, dead: &Dead) -> (usize, Vec<Hit>) {
        let search = self.search_for(ask);
        let blocks = search.blocks.clone();
        let parts: Vec<Part> = if self.parallel {
            let share = blocks
                .len()
                .div_ceil(rayon::current_num_threads() * 4)
                .max(1);
            let starts: Vec<usize> = blocks.clone().step_by(share).collect();
            let shares = starts
                .into_par_iter()
                .map(|at| at..blocks.end.min(at + share));
            shares
                .map(|some| self.search_some(&search, dead, some))
                .collect()
        } else {
            vec![self.search_some(&search, dead, blocks)]
        };
        gather(parts, ask)
    }

    fn search_some(&self, search: &Search, dead: &Dead, blocks: Range<usize>) -> Part {
        let (from, to, most) = (search.from, search.to, search.most);
        let mut found = Vec::new();
        let mut total = 0;
        let mut largest = BinaryHeap::new();
        let mut path_order = Vec::new();
        for i in blocks {
            let block = &self.list[i];
            block.search(&search.text, &mut found);
            if i == from.0 || i == to.0 {
                let start = if i == from.0 { from.1 } else { 0 };
                let end = if i == to.0 { to.1 } else { block.len() };
                bits::keep(&mut found, start, end);
            }
            dead.take_from(i, &mut found);
            total += bits::count(&found);
            if search.by_size {
                for at in bits::each(&found) {
                    let hit = (block.size_rank(at), Reverse((i, at)));
                    if largest.len() < most {
                        largest.push(Reverse(hit));
                    } else if largest.peek().is_some_and(|Reverse(least)| hit > *least) {
                        largest.pop();
                        largest.push(Reverse(hit));
                    }
                }
            } else if path_order.len() < most {
                let room = most - path_order.len();
                path_order.extend(
                    bits::each(&found)
                        .take(room)
                        .map(|at| (0, Reverse((i, at)))),
                );
            }
        }
        path_order.extend(largest.into_iter().map(|Reverse(hit)| hit));
        (total, path_order)
    }

    pub fn bytes(&self) -> usize {
        let blocks: usize = self.list.iter().map(|block| block.bytes()).sum();
        self.list.capacity() * size_of::<Arc<B>>() + blocks
    }

    /// What must hold after every change; for the checks.
    pub fn assert_sound(&self) {
        let mut before: Option<Vec<u8>> = None;
        for block in &self.list {
            assert!(block.len() > 0 && block.len() <= self.max, "a block's size");
            assert_eq!(block.first(), block.path(0), "a block's first path");
            for at in 0..block.len() {
                let path = block.path(at);
                assert_eq!(path::depth(&path), block.depth(at), "a depth");
                assert!(
                    before.is_none_or(|b| path::compare(&b, &path).is_lt()),
                    "the order"
                );
                before = Some(path);
            }
        }
    }
}

/// What a question comes to on one state of the blocks.
struct Search {
    text: Text,
    from: Place,
    to: Place,
    blocks: Range<usize>,
    most: usize,
    by_size: bool,
}

/// How many matches some blocks have, and the first of them.
type Part = (usize, Vec<Hit>);

fn gather(parts: Vec<Part>, ask: &Ask) -> Part {
    let total = parts.iter().map(|(total, _)| total).sum();
    let mut hits: Vec<Hit> = parts.into_iter().flat_map(|(_, hits)| hits).collect();
    if ask.by_size {
        // Few, unless all rows are asked for.
        if hits.len() > 10_000 {
            hits.par_sort_unstable_by(|a, b| b.cmp(a));
        } else {
            hits.sort_unstable_by(|a, b| b.cmp(a));
        }
    }
    hits.truncate(ask.most());
    (total, hits)
}

/// Which entries of blocks that never change are gone. Empty: none.
#[derive(Clone, Default)]
pub struct Dead {
    words: Vec<u64>,
    per_block: usize,
}

impl Dead {
    pub fn none_of(blocks: &Blocks) -> Self {
        let per_block = blocks.max.div_ceil(64);
        Dead {
            words: vec![0; per_block * blocks.list.len()],
            per_block,
        }
    }

    pub fn is_dead(&self, (block, at): Place) -> bool {
        bits::is_set(&self.words[block * self.per_block..], at)
    }

    pub fn mark(&mut self, blocks: &Blocks, from: Place, to: Place) {
        for block in from.0..blocks.list.len().min(to.0 + 1) {
            let start = if block == from.0 { from.1 } else { 0 };
            let end = if block == to.0 {
                to.1
            } else {
                blocks.list[block].len()
            };
            for at in start..end {
                bits::set(&mut self.words[block * self.per_block..], at);
            }
        }
    }

    fn take_from(&self, block: usize, found: &mut [u64]) {
        if self.per_block > 0 {
            let dead = &self.words[block * self.per_block..];
            found.iter_mut().zip(dead).for_each(|(w, dead)| *w &= !dead);
        }
    }

    pub fn bytes(&self) -> usize {
        self.words.capacity() * 8
    }
}
