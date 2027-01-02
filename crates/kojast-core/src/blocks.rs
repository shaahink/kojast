//! The compact index: every entry of a root, in one list of small blocks in path order.
//! A change goes straight into the block it belongs to; nothing is folded in later. The
//! blocks are shared: a clone of [`Blocks`] is a snapshot of the index, and a change
//! copies a block first if a snapshot still holds it.
//!
//! The parts: `block.rs` keeps the entries of one block, `build.rs` makes blocks,
//! `listing.rs` takes a folder's listing as one change, `search.rs` answers questions, with
//! `below.rs` for the folder they name and `tidy.rs` for the view. `path.rs` and `bits.rs` serve them all. `check.rs` compares it all
//! with the map (`model.rs`). Ported from `spikes/live-index`; what was decided is in
//! `reports/Design note, the blocks in the product.md`.
//!
//! The engine and every saved index hold their entries in them, behind `Index`.
#![deny(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]

mod below;
mod bits;
mod block;
mod build;
mod listing;
mod path;
pub mod search;
mod tidy;

#[cfg(test)]
mod check;
#[cfg(test)]
mod endings;
#[cfg(test)]
pub(crate) mod fault;
#[cfg(test)]
pub(crate) mod random;
#[cfg(test)]
pub(crate) mod tests;

use std::ffi::OsString;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use block::{Block, Name};
use build::Builder;

use crate::{Entry, Kind, Misfit, Row};

/// How large a block may become.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// How many entries.
    pub entries: usize,
    /// Of all names in the block together, in lower case.
    pub name_bytes: usize,
}

impl Limits {
    /// 512 entries: see `reports/Compact index experiment.md` for the sizes tried. The
    /// names stay a little under what 16 bits can count.
    pub const USUAL: Limits = Limits {
        entries: 512,
        name_bytes: 60_000,
    };

    /// Two neighbours that together stay within this become one. Less than a whole block,
    /// or the next entry would split it again.
    fn joined(self) -> Limits {
        Limits {
            entries: self.entries * 3 / 4,
            name_bytes: self.name_bytes * 3 / 4,
        }
    }
}

/// What is wrong with blocks whose parts do not agree: a fault in this module, and never
/// one of the rows or changes it was given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unsound {
    /// The block with this number is empty or over its limits, or its columns are not all
    /// of one length.
    Count(usize),
    /// This entry is deeper than it can be where it stands.
    Depth(PathBuf),
    /// The block with this number says that its first entry has this path. By the entries
    /// before it and its own name it has another.
    First(usize, PathBuf),
    /// This entry does not come after the one before it.
    Order(PathBuf),
    /// The text that searches read for this entry is not its name in lower case.
    Text(PathBuf),
}

/// A place among the entries: block, then entry in it. The place after the last entry is
/// that of a block after the last.
type Place = (usize, usize);

/// Entries that go, and new ones of one folder that come in their place.
struct Swap<'a> {
    from: Place,
    to: Place,
    run: Vec<(Name<'a>, Entry)>,
}

/// The entries of one root. The root itself is not an entry.
#[derive(Clone)]
pub struct Blocks {
    list: Arc<Vec<Arc<Block>>>,
    limits: Limits,
    /// How many entries were put in, removed or changed since packing last began. `None`
    /// while the first scan is not over: filling an index is no reason to pack it.
    changes: Option<usize>,
    /// While it is being packed: the first path that is not packed yet.
    packing: Option<Vec<u8>>,
}

/// Empty, before a first scan.
impl Default for Blocks {
    fn default() -> Self {
        Blocks {
            list: Arc::default(),
            limits: Limits::USUAL,
            changes: None,
            packing: None,
        }
    }
}

impl Blocks {
    /// From rows in any order. It is packed then, and no scan is waited for.
    pub fn from_rows(rows: Vec<Row>) -> Result<Self, Misfit> {
        Self::with_limits(Limits::USUAL, rows)
    }

    fn with_limits(limits: Limits, mut rows: Vec<Row>) -> Result<Self, Misfit> {
        rows.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        let mut builder = Builder::new(limits);
        // The path before, and the ends in it of the folders that lead to the next one.
        let (mut last, mut folders) = (Vec::new(), Vec::<usize>::new());
        for Row { path, entry } in rows {
            let Some(bytes) = path::to_bytes(&path) else {
                return Err(Misfit::NoFolder(path));
            };
            if bytes == last {
                // The root has the path of no entry.
                let is_root = bytes.is_empty();
                return Err(if is_root {
                    Misfit::NoFolder(path)
                } else {
                    Misfit::Twice(path)
                });
            }
            let (folder, name) = path::split(&bytes);
            while folders.pop_if(|end| *end > folder.len()).is_some() {}
            let known = folders.last().map_or(&[][..], |end| &last[..*end]);
            if known != folder {
                return Err(Misfit::NoFolder(path));
            }
            let Some((name, depth)) = ready(folder, name, limits) else {
                return Err(Misfit::TooLong(path));
            };
            builder.push(folder, depth, &name, entry);
            if entry.kind == Kind::Folder {
                folders.push(bytes.len());
            }
            last = bytes;
        }
        Ok(Blocks {
            list: Arc::new(builder.finish()),
            limits,
            changes: Some(0),
            packing: None,
        })
    }

    /// Every entry, in path order.
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        let blocks = self.list.iter();
        blocks.flat_map(|block| rows_of(block, 0..block.len()))
    }

    /// How many entries there are.
    #[expect(clippy::len_without_is_empty, reason = "nobody asks")]
    pub fn len(&self) -> usize {
        self.list.iter().map(|block| block.len()).sum()
    }

    /// What is known of `path`.
    pub(crate) fn get(&self, path: &Path) -> Option<Entry> {
        match self.find(&path::to_bytes(path)?) {
            Ok((block, at)) => Some(self.list[block].entry(at)),
            Err(_) => None,
        }
    }

    /// Puts in or replaces one entry, and gives what was there. All below a folder goes if
    /// it is one no more.
    pub fn put(&mut self, path: &Path, entry: Entry) -> Result<Option<Entry>, Misfit> {
        let no_folder = || Misfit::NoFolder(path.to_path_buf());
        let bytes = path::to_bytes(path).ok_or_else(no_folder)?;
        let (folder, name) = path::split(&bytes);
        let place = match self.find(&bytes) {
            Ok(place) => place,
            Err(place) => {
                if name.is_empty() || !self.is_known_folder(folder) {
                    return Err(no_folder());
                }
                let ready = ready(folder, name, self.limits);
                let (name, depth) = ready.ok_or_else(|| Misfit::TooLong(path.to_path_buf()))?;
                self.insert(place, folder, depth, name, entry);
                return Ok(None);
            }
        };
        let was = self.list[place.0].entry(place.1);
        if was != entry {
            self.set(place, entry);
            if was.kind == Kind::Folder && entry.kind != Kind::Folder {
                self.take_out(self.after(place), self.end_of(place));
            }
        }
        Ok(Some(was))
    }

    /// Removes the entry at `path` and everything below it. The root's path removes all.
    pub(crate) fn remove(&mut self, path: &Path) {
        let Some(bytes) = path::to_bytes(path) else {
            return; // Nothing has such a path.
        };
        if bytes.is_empty() {
            self.take_out((0, 0), (self.list.len(), 0));
        } else if let Ok(place) = self.find(&bytes) {
            self.take_out(place, self.end_of(place));
        }
    }

    /// Removes everything below `folder`, which stays, and gives the names directly in it.
    pub(crate) fn clear_below(&mut self, folder: &Path) -> Vec<OsString> {
        let below = path::to_bytes(folder).and_then(|bytes| self.below(&bytes));
        let Some((from, to)) = below else {
            return Vec::new();
        };
        let (mut names, mut place) = (Vec::new(), from);
        while place < to {
            names.push(path::to_os(self.list[place.0].name(place.1).collect()));
            place = self.end_of(place);
        }
        self.take_out(from, to);
        names
    }

    /// Whether anything is known below `folder`.
    pub(crate) fn has_below(&self, folder: &Path) -> bool {
        let below = path::to_bytes(folder).and_then(|bytes| self.below(&bytes));
        below.is_some_and(|(from, to)| from < to)
    }

    /// To be called when the first scan is over: checks the depths of all entries, and
    /// counts changes from now on. Nothing is packed (`docs/decisions.md`, K60).
    pub fn scan_is_over(&mut self) -> Result<(), Misfit> {
        self.check_depths(0..self.list.len())?;
        self.changes = Some(0);
        Ok(())
    }

    /// Whether it is time to pack, or packing has begun and is not done: when the blocks
    /// hold more than 1.3 times what they would if packed, or after as many changes as
    /// there are entries (`docs/decisions.md`, K61). Goes over the list of blocks, so it is
    /// not to be asked for every change of many.
    pub fn is_loose(&self) -> bool {
        let changes = self.changes.unwrap_or(0);
        if self.packing.is_some() || changes == 0 {
            return self.packing.is_some();
        }
        let blocks = self.list.iter();
        let packed: usize = blocks.map(|b| b.bytes_if_packed(self.limits)).sum();
        // Each block counted as if it were full, but the last one packed is not. Without that
        // a tree of some ten entries would be loose after every change.
        let packed = packed + self.list.last().map_or(0, |last| last.fixed_bytes());
        changes >= self.len() || self.bytes() * 10 > packed * 13
    }

    /// Writes so many blocks anew, full and without spare room, to give memory back; the
    /// first call begins with the first blocks and each goes on where the one before
    /// stopped, whatever has changed since. True when that was the last.
    pub fn pack_some(&mut self, blocks: usize) -> Result<bool, Misfit> {
        let next = self.packing.take();
        if next.is_none() {
            self.changes = self.changes.map(|_| 0);
        }
        let is_before = |block: &Arc<Block>| {
            let next = next.as_deref().unwrap_or(&[]);
            path::compare(&block.first, next).is_lt()
        };
        let start = self.list.partition_point(is_before);
        let end = self.list.len().min(start + blocks.max(1));
        // With the last one of the call before, which may not be full.
        let start = start.saturating_sub(1);
        self.check_depths(start..end)?;
        let mut builder = Builder::new(self.limits);
        for block in &self.list[start..end] {
            builder.fill(block);
        }
        self.packing = self.list.get(end).map(|block| block.first.clone());
        self.blocks_mut().splice(start..end, builder.finish());
        if self.packing.is_none() {
            self.blocks_mut().shrink_to_fit();
        }
        Ok(self.packing.is_none())
    }

    /// How many blocks there are.
    pub fn block_count(&self) -> usize {
        self.list.len()
    }

    /// Bytes held, without what the allocator adds.
    pub fn bytes(&self) -> usize {
        let blocks: usize = self.list.iter().map(|block| block.bytes()).sum();
        self.list.capacity() * size_of::<Arc<Block>>() + blocks
    }

    /// Finds an entry that is deeper than it can be where it stands: at most one deeper
    /// than the entry before it, and only if that is a folder.
    fn check_depths(&self, blocks: Range<usize>) -> Result<(), Misfit> {
        let before = blocks.start.checked_sub(1).map(|before| &self.list[before]);
        let last_of = |block: &Block| {
            let last = block.len().checked_sub(1)?;
            Some((block.depth(last), block.is_folder(last)))
        };
        let mut before = before.and_then(|block| last_of(block));
        for block in &self.list[blocks] {
            let names = path::names(&block.first).count();
            let is_first_wrong = !block.is_empty() && names != block.depth(0) + 1;
            let wrong = is_first_wrong.then_some(0);
            if let Some(at) = wrong.or_else(|| block.first_misfit(before)) {
                let path = block.path(at, (0, &block.first));
                return Err(Misfit::NoFolder(path::to_os(path).into()));
            }
            before = last_of(block);
        }
        Ok(())
    }

    /// Whether all that must hold after every change does hold: the counts, the depths, the
    /// first path of each block, the order, and that searches read each name in lower case. Goes over every entry, so it is not to be
    /// asked after each change of a large index.
    #[cfg_attr(
        not(any(test, feature = "shadow-mode")),
        expect(dead_code, reason = "only tests and shadow mode ask")
    )]
    pub(crate) fn is_sound(&self) -> Result<(), Unsound> {
        for (at, block) in self.list.iter().enumerate() {
            let is_within = block.has_room(self.limits, 0, 0);
            if block.is_empty() || !is_within || !block.has_even_columns() {
                return Err(Unsound::Count(at));
            }
        }
        // The path as it follows from the entries before, whatever the blocks say of it.
        let (mut path, mut before) = (Vec::new(), Vec::new());
        let mut most = 0;
        for (at, block) in self.list.iter().enumerate() {
            for i in 0..block.len() {
                let depth = block.depth(i);
                std::mem::swap(&mut path, &mut before);
                path.clear();
                path.extend_from_slice(path::first_names(&before, depth));
                if depth > 0 {
                    path.push(path::SEPARATOR);
                }
                let start = path.len();
                path.extend(block.name(i));
                let shown = || PathBuf::from(path::to_os(path.clone()));
                if depth > most {
                    return Err(Unsound::Depth(shown()));
                }
                if i == 0 && block.first != path {
                    let first = path::to_os(block.first.clone());
                    return Err(Unsound::First(at, first.into()));
                }
                if path::compare(&before, &path).is_ge() {
                    return Err(Unsound::Order(shown()));
                }
                if !block.is_searched_as(i, &path[start..]) {
                    return Err(Unsound::Text(shown()));
                }
                most = depth + usize::from(block.is_folder(i));
            }
        }
        Ok(())
    }

    /// The numbers of the blocks that a change at or below `path` can have written, and of
    /// two more on each side: a change can write one more on each, by joining, and next to
    /// those are the neighbours. All of them for a path that no entry has, as that of the root.
    #[cfg(any(test, feature = "shadow-mode"))]
    pub(crate) fn near(&self, path: &Path) -> Range<usize> {
        let bytes = path::to_bytes(path).unwrap_or_default(); // Dropped: no entry has it.
        let (first, last) = match self.find(&bytes) {
            _ if bytes.is_empty() => (0, self.list.len()),
            Ok(place) => (place.0, self.end_of(place).0),
            Err(place) => (place.0, place.0),
        };
        first.saturating_sub(2)..self.list.len().min(last + 3)
    }

    /// The entries of these blocks, and the paths they lie between: that of the first one, and
    /// that of the next after the last. `None` where the blocks begin or end.
    #[cfg(any(test, feature = "shadow-mode"))]
    pub(crate) fn rows_in(
        &self,
        blocks: Range<usize>,
    ) -> (impl Iterator<Item = Row> + '_, [Option<PathBuf>; 2]) {
        let border = |at: usize| {
            let block = self.list.get(at).filter(|_| at > 0);
            block.map(|block| PathBuf::from(path::to_os(block.first.clone())))
        };
        let borders = [border(blocks.start), border(blocks.end)];
        let list = self.list[blocks].iter();
        (
            list.flat_map(|block| rows_of(block, 0..block.len())),
            borders,
        )
    }

    /// Where the entry with this path is, or where it would have to be put in.
    fn find(&self, path: &[u8]) -> Result<Place, Place> {
        let is_not_after = |block: &Arc<Block>| path::compare(&block.first, path).is_le();
        let Some(block) = self.list.partition_point(is_not_after).checked_sub(1) else {
            return Err((0, 0));
        };
        let found = self.list[block].find(path);
        found.map(|at| (block, at)).map_err(|at| (block, at))
    }

    fn is_known_folder(&self, path: &[u8]) -> bool {
        path.is_empty() || self.find(path).is_ok_and(|place| self.is_folder(place))
    }

    fn is_folder(&self, (block, at): Place) -> bool {
        self.list[block].is_folder(at)
    }

    /// The place after an entry, whatever is there.
    fn after(&self, (block, at): Place) -> Place {
        if at + 1 < self.list[block].len() {
            (block, at + 1)
        } else {
            (block + 1, 0)
        }
    }

    /// The first place after everything below an entry. Blocks that hold nothing else are
    /// stepped over by the paths of their first entries: no depth in them is looked at.
    fn end_of(&self, (number, at): Place) -> Place {
        let block = &self.list[number];
        let depth = block.depth(at);
        if let Some(end) = block.end_of_deeper(at + 1, depth) {
            return (number, end);
        }
        let after = number + 1;
        let path = block.path(at, (0, &block.first));
        let is_below = |next: &Arc<Block>| path::is_below(&next.first, &path);
        let last = number + self.list[after..].partition_point(is_below);
        if last == number {
            return (after, 0);
        }
        let end = self.list[last].end_of_deeper(0, depth);
        end.map_or((last + 1, 0), |end| (last, end))
    }

    /// Where the entries below a folder begin and end. `None` if no folder is known there.
    fn below(&self, folder: &[u8]) -> Option<(Place, Place)> {
        if folder.is_empty() {
            return Some(((0, 0), (self.list.len(), 0)));
        }
        match self.find(folder) {
            Ok(place) if self.is_folder(place) => Some((self.after(place), self.end_of(place))),
            _ => None,
        }
    }

    /// The list, to be changed; copied first if a snapshot still holds it.
    fn blocks_mut(&mut self) -> &mut Vec<Arc<Block>> {
        Arc::make_mut(&mut self.list)
    }

    fn count(&mut self, changes: usize) {
        self.changes = self.changes.map(|count| count.saturating_add(changes));
    }

    /// Changes everything about an entry but its name.
    fn set(&mut self, (block, at): Place, entry: Entry) {
        if crate::fault::BLOCKS_KEEP_DETAILS {
            return;
        }
        Arc::make_mut(&mut self.blocks_mut()[block]).set(at, entry);
        self.count(1);
    }

    /// Puts an entry in before the one at a place.
    fn insert(&mut self, place: Place, folder: &[u8], depth: u16, name: Name, entry: Entry) {
        #[cfg(test)]
        let depth = depth.saturating_sub(fault::is_on(fault::Fault::WrongDepth).into());
        let (mut block, mut at) = place;
        let limits = self.limits;
        let has_room = |block: &Block| block.has_room(limits, 1, name.len());
        // In half, and not at the place: the next entry may well be for the same block.
        let full = self.list.get(block).filter(|block| !has_room(block));
        let half = full.map_or(0, |block| block.len() / 2);
        if half > 0 {
            self.split(block, half);
            if at > half {
                (block, at) = (block + 1, at - half);
            }
        }
        match self.blocks_mut().get_mut(block) {
            // In place and with room to grow, as many come one after the other.
            Some(block)
                if at == block.len() && has_room(block) && !crate::fault::BLOCKS_DROP_NEW =>
            {
                Arc::make_mut(block).push(depth, &name, entry);
                self.count(1);
            }
            _ => self.swap(
                folder,
                depth,
                &[Swap {
                    from: (block, at),
                    to: (block, at),
                    run: vec![(name, entry)],
                }],
            ),
        }
    }

    /// Makes two blocks of one; the second begins with the entry at `at`.
    fn split(&mut self, block: usize, at: usize) {
        let old = Arc::clone(&self.list[block]);
        #[cfg(test)]
        let at = match fault::is_on(fault::Fault::SplitElsewhere) {
            true => (at + 1).min(old.len() - 1),
            false => at,
        };
        let halves = [0..at, at..old.len()].map(|range| {
            let mut half = Block::default();
            half.first = old.path(range.start, (0, &old.first));
            half.add(&old, range);
            half.shrink();
            Arc::new(half)
        });
        self.blocks_mut().splice(block..=block, halves);
    }

    /// Removes the entries from one place to another.
    fn take_out(&mut self, from: Place, to: Place) {
        if from < to {
            crate::fault::blocks_remove(|| self.list[from.0].name(from.1).collect());
            let run = Vec::new();
            self.swap(&[], 0, &[Swap { from, to, run }]);
        }
    }

    /// Makes all these changes, which are in path order and do not overlap, in one pass.
    /// What is new is in `folder` and has `depth` folders above it. Blocks between that
    /// nothing changes in stay as they are.
    fn swap(&mut self, folder: &[u8], depth: u16, swaps: &[Swap]) {
        let Some(first) = swaps.first() else {
            return;
        };
        // What comes before the first entry of a block may still have room in the one
        // before it.
        let start = match first.from {
            (block, 0) => block.saturating_sub(1),
            (block, _) => block,
        };
        let (mut builder, mut done) = (Builder::new(self.limits), (start, 0));
        let mut new = 0;
        for swap in swaps {
            self.copy(&mut builder, done, swap.from);
            for (name, entry) in &swap.run {
                // The one place of this fault: `insert` leaves its shorter way when it is on.
                let is_new_file = self.changes.is_some() && entry.kind != Kind::Folder;
                if is_new_file && crate::fault::blocks_drop(name.exact) {
                    continue;
                }
                builder.push(folder, depth, name, *entry);
            }
            new += swap.run.len();
            done = swap.to;
        }
        let mut end = done.0;
        if done.1 > 0 {
            end += 1;
            self.copy(&mut builder, done, (end, 0));
        }
        let count = |blocks: &[Arc<Block>]| blocks.iter().map(|b| b.len()).sum::<usize>();
        let before = count(&self.list[start..end]);
        let blocks = builder.finish();
        let gone = before + new - count(&blocks);
        let end_now = start + blocks.len();
        self.blocks_mut().splice(start..end, blocks);
        self.join(end_now);
        self.join(start);
        self.count(new + gone);
    }

    fn copy(&self, builder: &mut Builder, from: Place, to: Place) {
        let mut at = from.1;
        for (i, block) in self.list.iter().enumerate().skip(from.0) {
            if (i, at) >= to {
                return;
            }
            let end = if i == to.0 { to.1 } else { block.len() };
            builder.copy(block, at..end);
            at = 0;
        }
    }

    /// Makes a block and the one before it one if both are small, so that removing much
    /// does not leave many blocks with little in them.
    fn join(&mut self, at: usize) {
        let limits = self.limits.joined();
        let Some(before) = at.checked_sub(1) else {
            return;
        };
        let is_small = |[a, b]: [&Arc<Block>; 2]| a.has_room(limits, b.len(), b.name_bytes());
        let both = self.list.get(before).zip(self.list.get(at));
        if both.is_some_and(|(a, b)| is_small([a, b])) {
            let list = self.blocks_mut();
            let next = list.remove(at);
            let block = Arc::make_mut(&mut list[before]);
            #[cfg(test)]
            if fault::is_on(fault::Fault::JoinLosesOne) {
                let all = std::mem::take(block);
                block.first.clone_from(&all.first);
                block.add(&all, 0..all.len() - 1);
            }
            block.add(&next, 0..next.len());
            block.shrink();
        }
    }
}

/// A name ready to be put in, and how many folders are above it. `None` if a block could
/// not hold that.
fn ready<'a>(folder: &[u8], name: &'a [u8], limits: Limits) -> Option<(Name<'a>, u16)> {
    Some((Name::new(name, limits)?, depth_below(folder)?))
}

/// How many folders are above what is in this folder.
fn depth_below(folder: &[u8]) -> Option<u16> {
    u16::try_from(path::names(folder).count()).ok() // Dropped: it is a misfit then.
}

/// The entries of a block at these places, which must be in order.
fn rows_of<'a>(
    block: &'a Block,
    places: impl IntoIterator<Item = usize> + 'a,
) -> impl Iterator<Item = Row> + 'a {
    let mut known = (0, block.first.clone());
    places.into_iter().map(move |at| {
        known = (at, block.path(at, (known.0, &known.1)));
        Row {
            path: path::to_os(known.1.clone()).into(),
            entry: block.entry(at),
        }
    })
}
