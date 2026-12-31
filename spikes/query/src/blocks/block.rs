//! A run of neighbouring entries in path order, packed side by side in columns.
//!
//! There is no parent number. Entries stand in the order of a walk that goes into each
//! folder at once, so a depth says it all: the parent of an entry is the nearest one
//! before it that is one less deep, and what is below a folder is everything after it
//! that is deeper, up to the first that is not. A block keeps the full path of its first
//! entry, for the parents that are in blocks before it. So no entry says where another
//! one is, and entries can be put in, taken out and moved without renumbering any.
//!
//! The columns are 16 bits wide where they count, so a block has limits ([`Limits`]). Who
//! adds to a block asks [`Block::has_room`] first.

// Copied from `crates/kojast-core/src/blocks` at e3a3da4, without its tests.

use std::cmp::Ordering;
use std::ops::Range;

use memchr::memchr;
use memchr::memmem::Finder;

#[cfg(test)]
use super::fault;
use super::{Limits, bits, path};
use crate::{Entry, Kind};

mod filter;
pub use filter::Filter;

const KIND: u8 = 0b11;
/// The size or time does not fit its column; the entry is in `wide`.
const WIDE: u8 = 0b100;
/// The name cannot be told from `names` and `upper`; it is in `odd_names`.
const ODD_NAME: u8 = 0b1000;

#[derive(Clone, Default)]
pub struct Block {
    /// The path of the first entry.
    pub first: Vec<u8>,
    /// The names in lower case without separators, just as searches look at them.
    names: Vec<u8>,
    /// For each byte of `names`: it is an upper-case ASCII letter on the disk.
    upper: Vec<u64>,
    /// Where each name ends.
    ends: Vec<u16>,
    /// How many folders are above each entry, the root not counted.
    depths: Vec<u16>,
    sizes: Vec<u32>,
    times: Vec<u32>,
    /// The kind, and the bits above. Whoever changes an entry leaves the others alone.
    flags: Vec<u8>,
    /// Entries of 4 GiB or more, or from before 1970 or after 2106, by place, in order.
    wide: Vec<(u16, Entry)>,
    /// Names with an upper-case letter that is not ASCII, or that are not valid Unicode,
    /// as they are on the disk; by place, in order.
    odd_names: Vec<(u16, Box<[u8]>)>,
}

/// A name made ready to be put into a block.
pub struct Name<'a> {
    pub exact: &'a [u8],
    lower: Vec<u8>,
    upper: Vec<u64>,
    is_odd: bool,
}

impl<'a> Name<'a> {
    /// `None` if it is too long even for a block of its own. No system has such names.
    pub fn new(exact: &'a [u8], limits: Limits) -> Option<Self> {
        let lower = path::lower(exact);
        if lower.len() > limits.name_bytes {
            return None;
        }
        let mut upper = vec![0; lower.len().div_ceil(64)];
        let mut is_odd = lower.len() != exact.len();
        for (i, (byte, lower)) in exact.iter().zip(&lower).enumerate() {
            if byte.is_ascii_uppercase() {
                bits::set(&mut upper, i);
            } else {
                is_odd |= byte != lower;
            }
        }
        if is_odd {
            upper.fill(0);
        }
        #[cfg(test)]
        if fault::is_on(fault::Fault::CapitalLost)
            && let Some(word) = upper.iter_mut().find(|word| **word != 0)
        {
            *word &= *word - 1;
        }
        #[cfg(test)]
        let lower = match is_odd && fault::is_on(fault::Fault::OddTextWrong) {
            true => vec![b'?'; lower.len()],
            false => lower,
        };
        Some(Name {
            exact,
            lower,
            upper,
            is_odd,
        })
    }

    /// How many bytes it takes among the names of a block.
    pub fn len(&self) -> usize {
        self.lower.len()
    }
}

/// A place or a length in a block, which its limits keep far below 65,536.
fn short(number: usize) -> u16 {
    debug_assert!(number <= u16::MAX.into(), "a block over its limits");
    u16::try_from(number).unwrap_or(u16::MAX)
}

fn kind_bits(kind: Kind) -> u8 {
    match kind {
        Kind::File => 0,
        Kind::Folder => 1,
        Kind::Link => 2,
        Kind::Other => 3,
    }
}

impl Block {
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    pub fn name_bytes(&self) -> usize {
        self.names.len()
    }

    /// Whether each column has as much as there are entries, or bytes of names.
    pub fn has_even_columns(&self) -> bool {
        let of_entries = [
            self.depths.len(),
            self.sizes.len(),
            self.times.len(),
            self.flags.len(),
        ];
        let last = self.ends.last().copied().map_or(0, usize::from);
        of_entries.iter().all(|len| *len == self.len())
            && self.ends.is_sorted()
            && last == self.names.len()
            && self.upper.len() == last.div_ceil(64)
    }

    /// Whether `entries` more with names of `name_bytes` in all still fit.
    pub fn has_room(&self, limits: Limits, entries: usize, name_bytes: usize) -> bool {
        self.len() + entries <= limits.entries && self.names.len() + name_bytes <= limits.name_bytes
    }

    /// Changes everything about an entry but its name, and the flags this does not know.
    pub fn set(&mut self, at: usize, entry: Entry) {
        #[cfg(test)]
        let entry = match entry.size {
            Some(size) if fault::is_on(fault::Fault::SizeCut) => Entry {
                size: Some(size & u64::from(u32::MAX)),
                ..entry
            },
            _ => entry,
        };
        let size = u32::try_from(entry.size.unwrap_or(0)).ok(); // Dropped: it is wide then.
        let time = u32::try_from(entry.modified).ok(); // Dropped: it is wide then.
        // A size on something that is no file has no column either.
        let has_size = entry.size.is_some() == (entry.kind == Kind::File);
        let is_wide = size.is_none() || time.is_none() || !has_size;
        self.flags[at] = self.flags[at] & !(KIND | WIDE) | kind_bits(entry.kind);
        self.sizes[at] = size.unwrap_or(0);
        self.times[at] = time.unwrap_or(0);
        match (place_in(&self.wide, at), is_wide) {
            (Ok(i), true) => self.wide[i].1 = entry,
            (Err(i), true) => self.wide.insert(i, (short(at), entry)),
            (Ok(i), false) => drop(self.wide.remove(i)), // Dropped: the entry before.
            (Err(_), false) => {}
        }
        if is_wide {
            self.flags[at] |= WIDE;
        }
    }

    /// Puts an entry behind the last. There must be room for it.
    pub fn push(&mut self, depth: u16, name: &Name, entry: Entry) {
        let at = self.len();
        if name.is_odd {
            self.odd_names.push((short(at), name.exact.into()));
        }
        let bytes = self.names.len();
        bits::append(&mut self.upper, bytes, &name.upper, 0, name.len());
        self.names.extend_from_slice(&name.lower);
        self.ends.push(short(self.names.len()));
        self.depths.push(depth);
        self.sizes.push(0);
        self.times.push(0);
        self.flags.push(if name.is_odd { ODD_NAME } else { 0 });
        self.set(at, entry);
    }

    /// Puts some entries of another block behind the last. There must be room for them.
    pub fn add(&mut self, other: &Block, range: Range<usize>) {
        let (count, bytes) = (self.len(), self.names.len());
        let from = other.bytes_of(range.clone());
        bits::append(&mut self.upper, bytes, &other.upper, from.start, from.len());
        self.names.extend_from_slice(&other.names[from.clone()]);
        let ends = other.ends[range.clone()].iter();
        self.ends
            .extend(ends.map(|end| short(usize::from(*end) - from.start + bytes)));
        self.depths.extend_from_slice(&other.depths[range.clone()]);
        self.sizes.extend_from_slice(&other.sizes[range.clone()]);
        self.times.extend_from_slice(&other.times[range.clone()]);
        self.flags.extend_from_slice(&other.flags[range.clone()]);
        let moved = |at: u16| short(usize::from(at) - range.start + count);
        let wide = some_of(&other.wide, &range).iter();
        self.wide.extend(wide.map(|(at, e)| (moved(*at), *e)));
        let odd_names = some_of(&other.odd_names, &range).iter();
        self.odd_names
            .extend(odd_names.map(|(at, name)| (moved(*at), name.clone())));
    }

    #[cfg(test)]
    pub fn drop_odd_name(&mut self) {
        self.odd_names.pop();
    }

    /// Gives back the room that growing has left over.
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

    /// Bytes held, without what the allocator adds.
    pub fn bytes(&self) -> usize {
        size_of::<Block>()
            + 2 * size_of::<usize>() // The counts in front of it in its `Arc`.
            + self.first.capacity()
            + self.names.capacity()
            + self.upper.capacity() * size_of::<u64>()
            + (self.ends.capacity() + self.depths.capacity()) * size_of::<u16>()
            + (self.sizes.capacity() + self.times.capacity()) * size_of::<u32>()
            + self.flags.capacity()
            + self.wide.capacity() * size_of::<(u16, Entry)>()
            + self.odd_names.capacity() * size_of::<(u16, Box<[u8]>)>()
            + self.odd_names.iter().map(|(_, name)| name.len()).sum::<usize>()
    }

    /// What a block takes however few entries it has.
    pub fn fixed_bytes(&self) -> usize {
        let counts = 2 * size_of::<usize>(); // In front of it in its `Arc`.
        size_of::<Block>() + counts + self.first.len()
    }

    /// What [`Block::bytes`] would be of these entries, without room left over, in a
    /// block that is full.
    pub fn bytes_if_packed(&self, limits: Limits) -> usize {
        let of_block = self.fixed_bytes();
        // By the limit that is nearer: that is the one a full block meets.
        let by_count = of_block * self.len() / limits.entries;
        let by_names = of_block * self.name_bytes() / limits.name_bytes;
        let of_entry = 2 * size_of::<u16>() + 2 * size_of::<u32>() + 1;
        by_count.max(by_names)
            + self.len() * of_entry
            + self.name_bytes()
            + self.name_bytes() / 8
            + self.wide.len() * size_of::<(u16, Entry)>()
            + self.odd_names.len() * size_of::<(u16, Box<[u8]>)>()
            + self
                .odd_names
                .iter()
                .map(|(_, name)| name.len())
                .sum::<usize>()
    }

    pub fn depth(&self, at: usize) -> usize {
        self.depths[at].into()
    }

    pub fn is_folder(&self, at: usize) -> bool {
        self.flags[at] & KIND == kind_bits(Kind::Folder)
    }

    pub fn is_file(&self, at: usize) -> bool {
        self.flags[at] & KIND == kind_bits(Kind::File)
    }

    /// Where the names of these entries are among all names.
    pub fn bytes_of(&self, range: Range<usize>) -> Range<usize> {
        let end_before = |at: usize| match at.checked_sub(1) {
            Some(before) => self.ends[before].into(),
            None => 0,
        };
        end_before(range.start)..end_before(range.end)
    }

    /// The bytes of a name as they are on the disk.
    pub fn name(&self, at: usize) -> impl Iterator<Item = u8> + '_ {
        let odd = (self.flags[at] & ODD_NAME != 0).then(|| place_in(&self.odd_names, at));
        let (odd, plain) = match odd {
            Some(Ok(i)) => (&self.odd_names[i].1[..], 0..0),
            _ => (&[][..], self.bytes_of(at..at + 1)),
        };
        let plain = plain.map(|i| self.names[i] ^ u8::from(bits::is_set(&self.upper, i)) << 5);
        odd.iter().copied().chain(plain)
    }

    /// Whether searches read what they should for this name, which is as it is on the disk.
    pub fn is_searched_as(&self, at: usize, name: &[u8]) -> bool {
        self.names[self.bytes_of(at..at + 1)] == path::lower(name)
    }

    pub fn entry(&self, at: usize) -> Entry {
        if self.flags[at] & WIDE != 0
            && let Ok(i) = place_in(&self.wide, at)
        {
            return self.wide[i].1;
        }
        let kind = match self.flags[at] & KIND {
            0 => Kind::File,
            1 => Kind::Folder,
            2 => Kind::Link,
            _ => Kind::Other,
        };
        Entry {
            kind,
            size: (kind == Kind::File).then_some(self.sizes[at].into()),
            modified: self.times[at].into(),
        }
    }

    /// The full path of an entry. `known` is the place and path of one that is not after
    /// it, and only what is between the two is looked at. The first entry always serves.
    pub fn path(&self, at: usize, known: (usize, &[u8])) -> Vec<u8> {
        let (known_at, known) = known;
        if at == known_at {
            return known.to_vec();
        }
        let (mut above, mut depth) = (vec![at], self.depth(at));
        for i in (known_at + 1..at).rev() {
            if depth == 0 {
                break;
            }
            if self.depth(i) + 1 == depth {
                above.push(i);
                depth -= 1;
            }
        }
        // Nothing between is a parent that is still missing, so both have it in common.
        let mut path = path::first_names(known, depth).to_vec();
        for i in above.into_iter().rev() {
            if !path.is_empty() {
                path.push(path::SEPARATOR);
            }
            path.extend(self.name(i));
        }
        path
    }

    /// Where `wanted` is, or where it would have to be put in. It must not be before the
    /// first entry.
    pub fn find(&self, wanted: &[u8]) -> Result<usize, usize> {
        let mut rest = path::names(wanted).peekable();
        // How many names of `wanted` the entry looked at has above it.
        let mut same = 0;
        for name in path::names(&self.first).take(self.depth(0)) {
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

    /// The first entry from `from` on that is not deeper than `depth`.
    pub fn end_of_deeper(&self, from: usize, depth: usize) -> Option<usize> {
        let mut depths = self.depths[from..].iter();
        let found = depths.position(|d| usize::from(*d) <= depth);
        found.map(|i| from + i)
    }

    /// The last entry before `before` that is one less deep than `depth`.
    pub fn parent_of(&self, before: usize, depth: usize) -> Option<usize> {
        let mut depths = self.depths[..before].iter();
        depths.rposition(|d| usize::from(*d) + 1 == depth)
    }

    /// The first entry whose depth cannot be: more than one deeper than the entry before
    /// it, or one deeper than what is no folder. `before` is the depth of the last entry of
    /// the block before, and whether it is a folder.
    pub fn first_misfit(&self, before: Option<(usize, bool)>) -> Option<usize> {
        let mut most = before.map_or(0, |(depth, is_folder)| depth + usize::from(is_folder));
        (0..self.len()).find(|at| {
            let depth = self.depth(*at);
            let is_wrong = depth > most;
            most = depth + usize::from(self.is_folder(*at));
            is_wrong
        })
    }

    /// For the order by size, without building the whole entry.
    pub fn size(&self, at: usize) -> Option<u64> {
        match self.flags[at] & (WIDE | KIND) {
            0 => Some(self.sizes[at].into()),
            flags if flags & WIDE != 0 => self.entry(at).size,
            _ => None,
        }
    }

    /// Sets the bit of every entry whose name has all these words in it. `found` gets one
    /// bit for each entry.
    pub fn search(&self, words: &[Finder], found: &mut Vec<u64>) {
        found.clear();
        found.resize(self.len().div_ceil(64), 0);
        // The first word is looked for in all names at once, and the others in the names
        // that have it.
        let Some((first, others)) = words.split_first() else {
            for (i, word) in found.iter_mut().enumerate() {
                *word = bits::within(i, 0, self.len());
            }
            return;
        };
        let needle = first.needle();
        let (mut from, mut at) = (0, 0);
        loop {
            #[cfg(test)]
            fault::count_look();
            let rest = &self.names[from..];
            let next = match needle {
                [byte] => memchr(*byte, rest),
                _ => first.find(rest),
            };
            let Some(next) = next.map(|i| from + i) else {
                return;
            };
            while usize::from(self.ends[at]) <= next {
                at += 1;
            }
            let name = self.bytes_of(at..at + 1);
            let is_across = next + needle.len() > name.end;
            #[cfg(test)]
            let is_across = is_across && !fault::is_on(fault::Fault::MatchAcrossNames);
            let name_bytes = &self.names[name.clone()];
            if !is_across && others.iter().all(|word| word.find(name_bytes).is_some()) {
                bits::set(found, at);
            }
            // Also after a match that runs over into the next name: this was the first one
            // in the name, and any later one runs over too.
            from = name.end;
        }
    }
}

/// Where the entry at `at` is in a list by place, or where it would have to be.
fn place_in<T>(list: &[(u16, T)], at: usize) -> Result<usize, usize> {
    list.binary_search_by_key(&at, |(place, _)| (*place).into())
}

/// The part of a list by place that is about these entries.
fn some_of<'a, T>(list: &'a [(u16, T)], range: &Range<usize>) -> &'a [(u16, T)] {
    let before = |end: usize| list.partition_point(|(at, _)| usize::from(*at) < end);
    &list[before(range.start)..before(range.end)]
}
