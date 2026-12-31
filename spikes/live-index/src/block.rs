//! A run of neighbouring entries in path order, packed side by side in columns.
//!
//! There is no parent number. Entries stand in the order of a walk that goes into each
//! folder at once, so a depth says it all: the parent of an entry is the nearest one
//! before it that is one less deep, and what is below a folder is everything after it
//! that is deeper, up to the first that is not. A block keeps the full path of its first
//! entry, for the parents that are in blocks before it. So no entry says where another
//! one is, and entries can be put in, taken out and moved without renumbering any.

use std::cmp::Ordering;
use std::ops::Range;

use kojast::{Entry, Kind};
use memchr::memchr;

use crate::ask::{self, Text};
use crate::{bits, path};

/// The most bytes of names in one block, a little under what 16 bits can count.
const NAMES_MOST: usize = 60_000;

const KIND: u8 = 0b11;
/// The size or time does not fit its column; the entry is in `wide`.
const WIDE: u8 = 0b100;
/// The name cannot be told from `names` and `upper`; it is in `odd_names`.
const ODD_NAME: u8 = 0b1000;
pub const KINDS: [Kind; 4] = [Kind::File, Kind::Folder, Kind::Link, Kind::Other];

#[derive(Clone, Default)]
pub struct Block {
    /// The path of the first entry.
    pub first: Vec<u8>,
    /// The names in lower case without separators, just as searches look at them.
    pub names: Vec<u8>,
    /// For each byte of `names`: it is an upper-case ASCII letter on the disk.
    pub upper: Vec<u64>,
    /// Where each name ends.
    pub ends: Vec<u16>,
    pub depths: Vec<u16>,
    pub sizes: Vec<u32>,
    pub times: Vec<u32>,
    pub flags: Vec<u8>,
    /// Entries of 4 GiB or more, or from before 1970 or after 2106, by place.
    pub wide: Vec<(u16, Entry)>,
    /// Names with an upper-case letter that is not ASCII, or that are not valid Unicode,
    /// as they are on the disk; by place, in order.
    pub odd_names: Vec<(u16, Box<[u8]>)>,
}

impl Block {
    /// Whether `more` entries with names of `bytes` in all still fit.
    fn is_below(&self, max: usize, more: usize, bytes: usize) -> bool {
        self.len() + more <= max && self.names.len() + bytes <= NAMES_MOST
    }

    /// Changes everything about an entry but its name.
    pub fn change(&mut self, at: usize, entry: Entry) {
        self.wide.retain(|(i, _)| usize::from(*i) != at);
        let size = u32::try_from(entry.size.unwrap_or(0));
        let time = u32::try_from(entry.modified);
        // A size on something that is no file has no column either.
        let fits =
            size.is_ok() && time.is_ok() && entry.size.is_some() == (entry.kind == Kind::File);
        self.flags[at] = self.flags[at] & ODD_NAME | entry.kind as u8;
        if !fits {
            self.flags[at] |= WIDE;
            self.wide.push((at as u16, entry));
        }
        self.sizes[at] = size.unwrap_or(0);
        self.times[at] = time.unwrap_or(0);
    }

    /// Puts an entry in before the one at `at`.
    pub fn put_in(&mut self, at: usize, depth: usize, name: &[u8], entry: Entry) {
        if at == self.len() {
            self.push(depth, name, entry);
            return;
        }
        let tail = self.some(at..self.len(), Vec::new());
        self.cut(at);
        self.push(depth, name, entry);
        self.add(&tail);
    }

    pub fn push(&mut self, depth: usize, name: &[u8], entry: Entry) {
        let lower = ask::lower_name(name);
        let mut upper = vec![0; lower.len().div_ceil(64)];
        let mut is_odd = lower.len() != name.len();
        if !is_odd {
            for (i, (&byte, &lower)) in name.iter().zip(lower.iter()).enumerate() {
                if byte.is_ascii_uppercase() {
                    bits::set(&mut upper, i);
                } else {
                    is_odd |= byte != lower;
                }
            }
        }
        if is_odd {
            self.odd_names.push((self.len() as u16, name.into()));
        }
        bits::append(&mut self.upper, self.names.len(), &upper, lower.len());
        self.names.extend_from_slice(&lower);
        self.ends.push(self.names.len() as u16);
        self.depths.push(depth as u16);
        self.sizes.push(0);
        self.times.push(0);
        self.flags.push(if is_odd { ODD_NAME } else { 0 });
        self.change(self.len() - 1, entry);
    }

    /// A copy of some of the entries.
    pub fn some(&self, range: Range<usize>, first: Vec<u8>) -> Block {
        let from = if range.start == 0 {
            0
        } else {
            usize::from(self.ends[range.start - 1])
        };
        let to = if range.end == 0 {
            0
        } else {
            usize::from(self.ends[range.end - 1])
        };
        let wide = self
            .wide
            .iter()
            .filter(|(i, _)| range.contains(&usize::from(*i)));
        let odd_names = self
            .odd_names
            .iter()
            .filter(|(i, _)| range.contains(&usize::from(*i)));
        Block {
            first,
            names: self.names[from..to].to_vec(),
            upper: bits::copy(&self.upper, from, to - from),
            ends: self.ends[range.clone()]
                .iter()
                .map(|end| end - from as u16)
                .collect(),
            depths: self.depths[range.clone()].to_vec(),
            sizes: self.sizes[range.clone()].to_vec(),
            times: self.times[range.clone()].to_vec(),
            flags: self.flags[range.clone()].to_vec(),
            wide: wide
                .map(|(i, entry)| (i - range.start as u16, *entry))
                .collect(),
            odd_names: odd_names
                .map(|(i, name)| (i - range.start as u16, name.clone()))
                .collect(),
        }
    }

    /// Drops the entries from `at` on.
    pub fn cut(&mut self, at: usize) {
        let bytes = if at == 0 {
            0
        } else {
            usize::from(self.ends[at - 1])
        };
        self.upper = bits::copy(&self.upper, 0, bytes);
        self.names.truncate(bytes);
        self.ends.truncate(at);
        self.depths.truncate(at);
        self.sizes.truncate(at);
        self.times.truncate(at);
        self.flags.truncate(at);
        self.wide.retain(|(i, _)| usize::from(*i) < at);
        self.odd_names.retain(|(i, _)| usize::from(*i) < at);
    }

    /// Puts all entries of `other` behind these.
    pub fn add(&mut self, other: &Block) {
        let (count, bytes) = (self.len() as u16, self.names.len());
        bits::append(&mut self.upper, bytes, &other.upper, other.names.len());
        self.names.extend_from_slice(&other.names);
        self.ends
            .extend(other.ends.iter().map(|end| end + bytes as u16));
        self.depths.extend_from_slice(&other.depths);
        self.sizes.extend_from_slice(&other.sizes);
        self.times.extend_from_slice(&other.times);
        self.flags.extend_from_slice(&other.flags);
        self.wide
            .extend(other.wide.iter().map(|(i, entry)| (i + count, *entry)));
        self.odd_names.extend(
            other
                .odd_names
                .iter()
                .map(|(i, name)| (i + count, name.clone())),
        );
    }

    /// Takes `range` out. `first` has to be set by the caller if the range begins at 0.
    pub fn take(&mut self, range: Range<usize>) {
        let tail = self.some(range.end..self.len(), Vec::new());
        self.cut(range.start);
        self.add(&tail);
    }

    /// Makes a block that was cut out below `from` one below `to`.
    pub fn go_below(&mut self, from: &[u8], to: &[u8]) {
        self.first = [to, &self.first[from.len()..]].concat();
        let (from, to) = (path::depth(from), path::depth(to));
        for depth in &mut self.depths {
            *depth = (usize::from(*depth) + to - from) as u16;
        }
    }

    pub fn shrink(&mut self) {
        self.first.shrink_to_fit();
        self.names.shrink_to_fit();
        self.upper.shrink_to_fit();
        self.ends.shrink_to_fit();
        self.depths.shrink_to_fit();
        self.sizes.shrink_to_fit();
        self.times.shrink_to_fit();
        self.flags.shrink_to_fit();
        self.wide.shrink_to_fit();
        self.odd_names.shrink_to_fit();
    }
}

/// A number of 16 bits in a column, whether the column is typed or plain bytes.
pub trait Short: Copy {
    fn get(self) -> usize;
}

impl Short for u16 {
    fn get(self) -> usize {
        self.into()
    }
}

impl Short for [u8; 2] {
    fn get(self) -> usize {
        u16::from_le_bytes(self).into()
    }
}

/// Reading a block, however its columns are kept.
pub trait Columns {
    type Ends: Short;
    fn first(&self) -> &[u8];
    fn names(&self) -> &[u8];
    fn ends(&self) -> &[Self::Ends];
    fn is_upper(&self, byte: usize) -> bool;
    fn depth(&self, at: usize) -> usize;
    fn flag(&self, at: usize) -> u8;
    fn size(&self, at: usize) -> u32;
    fn time(&self, at: usize) -> u32;
    fn wide(&self, at: usize) -> Entry;
    fn odd_name(&self, at: usize) -> &[u8];
    /// The first entry from `from` on that is not deeper than `depth`.
    fn end_of_deeper(&self, from: usize, depth: usize) -> Option<usize>;
    /// Bytes held, without what the allocator adds.
    fn bytes(&self) -> usize;

    fn len(&self) -> usize {
        self.ends().len()
    }

    fn names_len(&self) -> usize {
        self.names().len()
    }

    fn name_range(&self, at: usize) -> Range<usize> {
        let ends = self.ends();
        let start = if at == 0 { 0 } else { ends[at - 1].get() };
        start..ends[at].get()
    }

    /// The bytes of name `at` as they are on the disk.
    fn name(&self, at: usize) -> impl Iterator<Item = u8> + '_ {
        let (odd, range) = if self.flag(at) & ODD_NAME != 0 {
            (self.odd_name(at), 0..0)
        } else {
            (&[][..], self.name_range(at))
        };
        let plain = range.map(|i| self.names()[i] ^ u8::from(self.is_upper(i)) << 5);
        odd.iter().copied().chain(plain)
    }

    fn is_folder(&self, at: usize) -> bool {
        self.flag(at) & KIND == Kind::Folder as u8
    }

    fn entry(&self, at: usize) -> Entry {
        if self.flag(at) & WIDE != 0 {
            return self.wide(at);
        }
        let kind = KINDS[usize::from(self.flag(at) & KIND)];
        Entry {
            kind,
            size: (kind == Kind::File).then_some(self.size(at).into()),
            modified: self.time(at).into(),
        }
    }

    /// For size order: 0 without a size, otherwise the size and one.
    fn size_rank(&self, at: usize) -> u64 {
        match self.flag(at) & (WIDE | KIND) {
            0 => u64::from(self.size(at)) + 1,
            flags if flags & WIDE != 0 => self.entry(at).size.map_or(0, |size| size + 1),
            _ => 0,
        }
    }

    fn path(&self, at: usize) -> Vec<u8> {
        let mut chain = vec![at];
        let mut depth = self.depth(at);
        for i in (0..at).rev() {
            if depth == 0 {
                break;
            }
            if self.depth(i) + 1 == depth {
                chain.push(i);
                depth -= 1;
            }
        }
        let mut full = path::first_names(self.first(), depth).to_vec();
        for &i in chain.iter().rev() {
            if !full.is_empty() {
                full.push(path::SEP);
            }
            full.extend(self.name(i));
        }
        full
    }

    /// Calls `f` with every entry and its path, faster than one [`Block::path`] each.
    fn each_path(&self, mut f: impl FnMut(usize, &[u8])) {
        let mut path = path::first_names(self.first(), self.depth(0)).to_vec();
        // How long the path is after each of its names.
        let mut lengths: Vec<usize> = (1..=self.depth(0))
            .map(|count| path::first_names(self.first(), count).len())
            .collect();
        for at in 0..self.len() {
            let depth = self.depth(at);
            lengths.truncate(depth);
            path.truncate(lengths.last().copied().unwrap_or(0));
            if depth > 0 {
                path.push(path::SEP);
            }
            path.extend(self.name(at));
            lengths.push(path.len());
            f(at, &path);
        }
    }

    /// Where `wanted` is, or where it would have to be put in. It must not be before
    /// the first entry.
    fn find(&self, wanted: &[u8]) -> Result<usize, usize> {
        let mut rest = path::names(wanted).peekable();
        let above = path::names(self.first()).take(self.depth(0));
        // How many names of `wanted` the entry looked at has above it.
        let mut same = 0;
        for name in above {
            if rest.next_if_eq(&name).is_none() {
                break;
            }
            same += 1;
        }
        let Some(mut name) = rest.next() else {
            return Err(0); // A folder above the first entry; it is in a block before.
        };
        for at in 0..self.len() {
            match self.depth(at).cmp(&same) {
                Ordering::Greater => {}
                Ordering::Less => return Err(at),
                Ordering::Equal => match self.name(at).cmp(name.iter().copied()) {
                    Ordering::Less => {}
                    Ordering::Greater => return Err(at),
                    Ordering::Equal => match rest.next() {
                        None => return Ok(at),
                        Some(next) => (name, same) = (next, same + 1),
                    },
                },
            }
        }
        Err(self.len())
    }

    /// Sets the bit of every entry whose name matches. `out` has one bit per entry.
    fn search(&self, text: &Text, out: &mut Vec<u64>) {
        out.clear();
        out.resize(self.len().div_ceil(64), 0);
        if text.is_empty() {
            out.fill(u64::MAX);
            bits::keep(out, 0, self.len());
            return;
        }
        // Looks for the first fragment in all names at once, and for the others in the
        // names that have it.
        let (names, ends) = (self.names(), self.ends());
        let (first, others) = text.finders.split_first().expect("not empty");
        let needle = first.needle();
        let (mut from, mut at) = (0, 0);
        loop {
            let rest = &names[from..];
            let found = match needle {
                [byte] => memchr(*byte, rest),
                _ => first.find(rest),
            };
            let Some(found) = found.map(|i| from + i) else {
                return;
            };
            while ends[at].get() <= found {
                at += 1;
            }
            let name = self.name_range(at);
            if found + needle.len() > name.end {
                from = found + 1; // It runs over into the next name.
                continue;
            }
            if others
                .iter()
                .all(|part| part.find(&names[name.clone()]).is_some())
            {
                bits::set(out, at);
            }
            from = name.end;
        }
    }
}

/// Changing a block, however its columns are kept.
pub trait Store: Columns + Clone + Default + Send + Sync + 'static {
    /// Whether one more entry, or all of `next`, still fits into a block being made.
    fn fits(open: &Block, max: usize, name: usize) -> bool;
    fn fits_all(open: &Block, max: usize, next: &Block) -> bool;
    fn from_block(block: Block) -> Self;
    /// A copy of some of the entries, to be worked on.
    fn copy(&self, range: Range<usize>, first: Vec<u8>) -> Block;
    fn has_room(&self, max: usize, name: usize) -> bool;
    /// Whether this and `next` are small enough to be one block.
    fn joins(&self, max: usize, next: &Self) -> bool;
    fn set_first(&mut self, first: Vec<u8>);
    fn set(&mut self, at: usize, entry: Entry);
    fn insert(&mut self, at: usize, depth: usize, name: &[u8], entry: Entry);
    fn append(&mut self, next: &Self);
    fn remove(&mut self, range: Range<usize>);
    fn move_below(&mut self, from: &[u8], to: &[u8]);

    fn part(&self, range: Range<usize>, first: Vec<u8>) -> Self {
        Self::from_block(self.copy(range, first))
    }
}

impl Columns for Block {
    type Ends = u16;
    fn first(&self) -> &[u8] {
        &self.first
    }
    fn names(&self) -> &[u8] {
        &self.names
    }
    fn ends(&self) -> &[u16] {
        &self.ends
    }
    fn is_upper(&self, byte: usize) -> bool {
        bits::is_set(&self.upper, byte)
    }
    fn depth(&self, at: usize) -> usize {
        self.depths[at].into()
    }
    fn flag(&self, at: usize) -> u8 {
        self.flags[at]
    }
    fn size(&self, at: usize) -> u32 {
        self.sizes[at]
    }
    fn time(&self, at: usize) -> u32 {
        self.times[at]
    }
    fn wide(&self, at: usize) -> Entry {
        let wide = self.wide.iter().find(|(i, _)| usize::from(*i) == at);
        wide.expect("a wide entry is in the list").1
    }
    fn odd_name(&self, at: usize) -> &[u8] {
        let found = self
            .odd_names
            .binary_search_by_key(&at, |(i, _)| (*i).into());
        &self.odd_names[found.expect("an odd name is in the list")].1
    }
    fn end_of_deeper(&self, from: usize, depth: usize) -> Option<usize> {
        let found = self.depths[from..]
            .iter()
            .position(|&d| usize::from(d) <= depth);
        found.map(|i| from + i)
    }
    fn bytes(&self) -> usize {
        size_of::<Block>()
            + 2 * size_of::<usize>() // The counts in front of it in its `Arc`.
            + self.first.capacity()
            + self.names.capacity()
            + self.upper.capacity() * 8
            + self.ends.capacity() * 2
            + self.depths.capacity() * 2
            + self.sizes.capacity() * 4
            + self.times.capacity() * 4
            + self.flags.capacity()
            + self.wide.capacity() * size_of::<(u16, Entry)>()
            + self.odd_names.capacity() * size_of::<(u16, Box<[u8]>)>()
            + self.odd_names.iter().map(|(_, name)| name.len()).sum::<usize>()
    }
}

impl Store for Block {
    fn fits(open: &Block, max: usize, name: usize) -> bool {
        open.is_below(max, 1, name)
    }
    fn fits_all(open: &Block, max: usize, next: &Block) -> bool {
        open.is_below(max, next.len(), next.names_len())
    }
    fn from_block(mut block: Block) -> Self {
        block.shrink();
        block
    }
    fn copy(&self, range: Range<usize>, first: Vec<u8>) -> Block {
        self.some(range, first)
    }
    fn part(&self, range: Range<usize>, first: Vec<u8>) -> Self {
        self.some(range, first)
    }
    fn has_room(&self, max: usize, name: usize) -> bool {
        self.is_below(max, 1, name)
    }
    fn joins(&self, max: usize, next: &Self) -> bool {
        self.is_below(max * 3 / 4, next.len(), next.names_len())
    }
    fn set_first(&mut self, first: Vec<u8>) {
        self.first = first;
    }
    fn set(&mut self, at: usize, entry: Entry) {
        self.change(at, entry);
    }
    fn insert(&mut self, at: usize, depth: usize, name: &[u8], entry: Entry) {
        let is_last = at == self.len();
        self.put_in(at, depth, name, entry);
        if !is_last {
            self.shrink(); // As in the first experiment: not after one put at the end.
        }
    }
    fn append(&mut self, next: &Self) {
        self.add(next);
    }
    fn remove(&mut self, range: Range<usize>) {
        self.take(range);
        self.shrink();
    }
    fn move_below(&mut self, from: &[u8], to: &[u8]) {
        self.go_below(from, to);
    }
}
