//! A block with all its columns in one buffer of fixed size: the first remedy that the
//! first experiment named against the growth of memory. Every buffer is as large as every
//! other, so the heap can always use the room of one for the next, and an edit changes no
//! allocation. What is not used at the end of a buffer is the price.
//!
//! A change unpacks the block into one that is there to be worked on, and packs it again.
//! An entry whose names alone need more gets a buffer of several times the size.

use std::cell::RefCell;
use std::ops::Range;

use kojast::{Entry, Kind};

use crate::block::{Block, Columns, KINDS, Store};

/// Ends, depths, sizes, times and flags of one entry.
const ENTRY: usize = 2 + 2 + 4 + 4 + 1;
const WIDE: usize = 2 + 1 + 1 + 8 + 8;
const ODD: usize = 2 + 2;

/// `SIZE`: the bytes of its buffer.
#[derive(Clone, Default)]
pub struct Fixed<const SIZE: usize> {
    buffer: Box<[u8]>,
    entries: usize,
    /// Where in the buffer each part begins. The columns of `ENTRY` begin at 0.
    names: usize,
    upper: usize,
    wide: usize,
    odd: usize,
    odd_bytes: usize,
    first: usize,
    end: usize,
}

thread_local! {
    static OPEN: RefCell<Block> = RefCell::default();
}

fn upper_bytes(names: usize) -> usize {
    names.div_ceil(64) * 8
}

/// The bytes that `block` needs in a buffer.
fn need(block: &Block) -> usize {
    let odd: usize = block.odd_names.iter().map(|(_, name)| name.len()).sum();
    block.len() * ENTRY
        + block.names.len()
        + upper_bytes(block.names.len())
        + block.wide.len() * WIDE
        + block.odd_names.len() * ODD
        + odd
        + block.first.len()
}

/// The most that one more entry can need, but for the name in the first place.
fn need_of_one(name: usize) -> usize {
    ENTRY + name + upper_bytes(name) + 8 + WIDE + ODD + name
}

impl<const SIZE: usize> Fixed<SIZE> {
    fn column<const N: usize>(&self, before: usize) -> &[[u8; N]] {
        let start = before * self.entries;
        self.buffer[start..start + N * self.entries].as_chunks().0
    }

    fn pack(&mut self, block: &Block) {
        let need = need(block);
        let size = need.div_ceil(SIZE).max(1) * SIZE;
        if self.buffer.len() != size {
            self.buffer = vec![0; size].into();
        }
        let mut at = 0;
        let buffer = &mut self.buffer;
        let mut put = |bytes: &[u8]| {
            buffer[at..at + bytes.len()].copy_from_slice(bytes);
            at += bytes.len();
            at
        };
        block.ends.iter().for_each(|n| _ = put(&n.to_le_bytes()));
        block.depths.iter().for_each(|n| _ = put(&n.to_le_bytes()));
        block.sizes.iter().for_each(|n| _ = put(&n.to_le_bytes()));
        block.times.iter().for_each(|n| _ = put(&n.to_le_bytes()));
        self.entries = block.len();
        self.names = put(&block.flags);
        self.upper = put(&block.names);
        self.wide = self.upper;
        for word in &block.upper {
            self.wide = put(&word.to_le_bytes());
        }
        self.odd = self.wide;
        for (i, entry) in &block.wide {
            put(&i.to_le_bytes());
            put(&[entry.kind as u8, u8::from(entry.size.is_some())]);
            put(&entry.size.unwrap_or(0).to_le_bytes());
            self.odd = put(&entry.modified.to_le_bytes());
        }
        let mut end = 0;
        self.odd_bytes = self.odd;
        for (i, name) in &block.odd_names {
            end += name.len();
            put(&i.to_le_bytes());
            self.odd_bytes = put(&(end as u16).to_le_bytes());
        }
        self.first = self.odd_bytes;
        for (_, name) in &block.odd_names {
            self.first = put(name);
        }
        self.end = put(&block.first);
    }

    fn odd_index(&self) -> &[[u8; ODD]] {
        self.buffer[self.odd..self.odd_bytes].as_chunks().0
    }

    fn odd_range(&self, i: usize) -> Range<usize> {
        let index = self.odd_index();
        let end = |i: usize| usize::from(u16::from_le_bytes([index[i][2], index[i][3]]));
        let start = if i == 0 { 0 } else { end(i - 1) };
        self.odd_bytes + start..self.odd_bytes + end(i)
    }

    fn wide_at(record: &[u8; WIDE]) -> (u16, Entry) {
        let (numbers, _) = record[4..].as_chunks::<8>();
        let entry = Entry {
            kind: KINDS[usize::from(record[2])],
            size: (record[3] == 1).then_some(u64::from_le_bytes(numbers[0])),
            modified: i64::from_le_bytes(numbers[1]),
        };
        (u16::from_le_bytes([record[0], record[1]]), entry)
    }

    fn unpack(&self, open: &mut Block) {
        fn fill<T, const N: usize>(to: &mut Vec<T>, from: &[[u8; N]], f: fn([u8; N]) -> T) {
            to.clear();
            to.extend(from.iter().map(|bytes| f(*bytes)));
        }
        fill(&mut open.ends, self.column(0), u16::from_le_bytes);
        fill(&mut open.depths, self.column(2), u16::from_le_bytes);
        fill(&mut open.sizes, self.column(4), u32::from_le_bytes);
        fill(&mut open.times, self.column(8), u32::from_le_bytes);
        fill(&mut open.flags, self.column(12), |[flag]| flag);
        open.names.clear();
        open.names.extend_from_slice(self.names());
        let upper = self.buffer[self.upper..self.wide].as_chunks().0;
        fill(&mut open.upper, upper, u64::from_le_bytes);
        let wide = self.buffer[self.wide..self.odd].as_chunks().0;
        open.wide.clear();
        open.wide.extend(wide.iter().map(Self::wide_at));
        open.odd_names.clear();
        for (i, index) in self.odd_index().iter().enumerate() {
            let at = u16::from_le_bytes([index[0], index[1]]);
            let name = &self.buffer[self.odd_range(i)];
            open.odd_names.push((at, name.into()));
        }
        open.first.clear();
        open.first.extend_from_slice(self.first());
    }

    fn change(&mut self, f: impl FnOnce(&mut Block)) {
        OPEN.with_borrow_mut(|open| {
            if self.entries == 0 {
                *open = Block::default();
            } else {
                self.unpack(open);
            }
            f(open);
            self.pack(open);
        });
    }
}

impl<const SIZE: usize> Columns for Fixed<SIZE> {
    type Ends = [u8; 2];
    fn first(&self) -> &[u8] {
        &self.buffer[self.first..self.end]
    }
    fn names(&self) -> &[u8] {
        &self.buffer[self.names..self.upper]
    }
    fn ends(&self) -> &[[u8; 2]] {
        self.column(0)
    }
    fn is_upper(&self, byte: usize) -> bool {
        self.buffer[self.upper + byte / 8] >> (byte % 8) & 1 == 1
    }
    fn depth(&self, at: usize) -> usize {
        u16::from_le_bytes(self.column(2)[at]).into()
    }
    fn flag(&self, at: usize) -> u8 {
        self.buffer[12 * self.entries + at]
    }
    fn size(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.column(4)[at])
    }
    fn time(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.column(8)[at])
    }
    fn wide(&self, at: usize) -> Entry {
        let wide = self.buffer[self.wide..self.odd].as_chunks().0;
        let mut wide = wide.iter().map(Self::wide_at);
        let found = wide.find(|(i, _)| usize::from(*i) == at);
        found.expect("a wide entry is in the list").1
    }
    fn odd_name(&self, at: usize) -> &[u8] {
        let index = self.odd_index();
        let found = index.binary_search_by_key(&at, |i| u16::from_le_bytes([i[0], i[1]]).into());
        &self.buffer[self.odd_range(found.expect("an odd name is in the list"))]
    }
    fn end_of_deeper(&self, from: usize, depth: usize) -> Option<usize> {
        let mut depths = self.column(2)[from..].iter();
        let found = depths.position(|d| usize::from(u16::from_le_bytes(*d)) <= depth);
        found.map(|i| from + i)
    }
    fn bytes(&self) -> usize {
        size_of::<Self>() + 2 * size_of::<usize>() + self.buffer.len()
    }
}

impl<const SIZE: usize> Store for Fixed<SIZE> {
    fn fits(open: &Block, max: usize, name: usize) -> bool {
        // An empty block takes any entry, so that building always gets on.
        open.len() == 0 || open.len() < max && need(open) + need_of_one(name) <= SIZE
    }
    fn fits_all(open: &Block, max: usize, next: &Block) -> bool {
        open.len() + next.len() <= max && need(open) + need(next) + 8 <= SIZE
    }
    fn from_block(block: Block) -> Self {
        let mut new = Self::default();
        new.pack(&block);
        new
    }
    fn copy(&self, range: Range<usize>, first: Vec<u8>) -> Block {
        OPEN.with_borrow_mut(|open| {
            self.unpack(open);
            open.some(range, first)
        })
    }
    fn has_room(&self, max: usize, name: usize) -> bool {
        self.entries < 2 || self.entries < max && self.end + need_of_one(name) <= SIZE
    }
    fn joins(&self, max: usize, next: &Self) -> bool {
        self.entries + next.entries <= max * 3 / 4 && self.end + next.end + 8 <= SIZE * 3 / 4
    }
    fn set_first(&mut self, first: Vec<u8>) {
        self.change(|open| open.first = first);
    }
    fn set(&mut self, at: usize, entry: Entry) {
        // What `Block::change` says of an entry that fits its columns, in place.
        let is_wide = |size: Option<u64>, kind, time: i64| {
            size.is_some() != (kind == Kind::File)
                || u32::try_from(size.unwrap_or(0)).is_err()
                || u32::try_from(time).is_err()
        };
        let old = self.entry(at);
        if is_wide(old.size, old.kind, old.modified)
            || is_wide(entry.size, entry.kind, entry.modified)
        {
            self.change(|open| open.change(at, entry));
            return;
        }
        let n = self.entries;
        let flag = self.flag(at) & !(KINDS.len() as u8 - 1) | entry.kind as u8;
        let size = entry.size.unwrap_or(0) as u32;
        self.buffer[4 * n + 4 * at..][..4].copy_from_slice(&size.to_le_bytes());
        self.buffer[8 * n + 4 * at..][..4].copy_from_slice(&(entry.modified as u32).to_le_bytes());
        self.buffer[12 * n + at] = flag;
    }
    fn insert(&mut self, at: usize, depth: usize, name: &[u8], entry: Entry) {
        self.change(|open| open.put_in(at, depth, name, entry));
    }
    fn append(&mut self, next: &Self) {
        let next = next.copy(0..next.entries, Vec::new());
        self.change(|open| open.add(&next));
    }
    fn remove(&mut self, range: Range<usize>) {
        self.change(|open| open.take(range));
    }
    fn move_below(&mut self, from: &[u8], to: &[u8]) {
        self.change(|open| open.go_below(from, to));
    }
}
