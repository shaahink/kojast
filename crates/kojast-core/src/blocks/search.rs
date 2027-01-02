//! Searching the blocks. The blocks are shared out, each share is searched by itself, and
//! what the shares found is put together in their order. Who does the shares is up to
//! [`Threads`]; nothing here starts a thread or reads a clock.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;
use std::sync::{Arc, OnceLock};

use super::below::Below;
use super::block::Block;
use super::tidy::{self, Hidden};
use super::{Blocks, Place, bits, path};
use crate::{Row, Sort, Stop, Stopped, Threads, View, Wanted};

/// A match and what the order by size goes by, in 16 bytes, as an answer with every row holds
/// one for each. The greatest comes first: no size is below every size, and of two alike the
/// first in path order counts as greater.
#[derive(Clone, Copy, PartialEq, Eq)]
struct BySize {
    /// 0 if there is none.
    size: u64,
    block: u32,
    at: u16,
    has_size: bool,
}

impl BySize {
    /// No block has [`BEFORE`] entries and no memory 2^32 blocks. If it were not so, the
    /// place would be past the end, where taking the row is a panic and no other row.
    fn new(size: Option<u64>, (block, at): Place) -> Self {
        BySize {
            size: size.unwrap_or(0),
            block: u32::try_from(block).unwrap_or(u32::MAX),
            at: u16::try_from(at).unwrap_or(BEFORE),
            has_size: size.is_some(),
        }
    }

    fn place(&self) -> Place {
        (self.block as usize, self.at.into())
    }
}

impl Ord for BySize {
    fn cmp(&self, other: &Self) -> Ordering {
        let key = |hit: &Self| (hit.has_size, hit.size, Reverse((hit.block, hit.at)));
        key(self).cmp(&key(other))
    }
}

impl PartialOrd for BySize {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// So many matches are gathered or sorted within a few milliseconds.
const BETWEEN_ASKING: usize = 1 << 16;

/// The greatest first. Asks between parts of it whether to give up: a sort by itself cannot be
/// stopped, so the greater half is put before the rest until a part is small.
fn sort(hits: &mut [BySize], stop: &dyn Fn() -> bool) -> Result<(), Stopped> {
    if stop() {
        return Err(Stopped::Asked);
    }
    if hits.len() <= BETWEEN_ASKING {
        hits.sort_unstable_by(|a, b| b.cmp(a));
        return Ok(());
    }
    let (greater, _, rest) = hits.select_nth_unstable_by(hits.len() / 2, |a, b| b.cmp(a));
    sort(greater, stop)?;
    sort(rest, stop)
}

/// Up to so many rows by size are found while the blocks are looked at. For more, only what
/// matches is noted, and the order is made when the first row is taken: until then a search
/// holds next to nothing, however much it found.
const FEW: usize = 1000;

/// Keeps `new` if it is among the first `most`.
fn keep(first: &mut BinaryHeap<Reverse<BySize>>, most: usize, new: BySize) {
    if first.len() < most {
        first.push(Reverse(new));
    } else if let Some(mut least) = first.peek_mut()
        && new > least.0
    {
        *least = Reverse(new);
    }
}

/// What one share found.
#[derive(Default)]
struct Part {
    total: usize,
    hidden: usize,
    /// Blocks with matches, and a bit for each: enough of them for the rows wanted.
    matches: Vec<(usize, Vec<u64>)>,
    /// How many matches those are.
    kept: usize,
    /// If only a [`FEW`] are wanted by size: the first, the least of them on top.
    by_size: BinaryHeap<Reverse<BySize>>,
    /// The matches in the block at hand; here so that it is allocated once.
    found: Vec<u64>,
}

impl Part {
    /// Looks at the entries of a block `from` one place `to` another.
    fn look(
        &mut self,
        (at, block): (usize, &Block),
        [from, to]: [usize; 2],
        what: &Wanted,
        hidden: &Hidden,
    ) {
        if what.nothing_fits {
            return;
        }
        let mut found = std::mem::take(&mut self.found);
        block.search(&what.finders, &mut found);
        if let Some(kind) = what.kind {
            block.keep_kind(kind, &mut found);
        }
        if to - from < block.len() {
            for (i, word) in found.iter_mut().enumerate() {
                *word &= bits::within(i, from, to);
            }
        }
        if !what.endings.is_empty() {
            block.keep_endings(&what.endings, &mut found);
        }
        if what.view == View::Tidy && !crate::fault::BLOCKS_HIDE_NOTHING {
            self.hidden += hidden.take_from(at, block, &mut found);
        }
        let count = bits::count(&found);
        self.total += count;
        let is_by_size = what.sort == Sort::Size;
        if is_by_size && what.most <= FEW {
            for i in bits::each(&found) {
                let new = BySize::new(block.size(i), (at, i));
                keep(&mut self.by_size, what.most, new);
            }
        } else if count > 0 && (is_by_size || self.kept < what.most) {
            self.matches.push((at, found.clone()));
            self.kept += count;
        }
        self.found = found;
    }
}

/// What a search found. It borrows the blocks that were searched, and builds a row when it
/// is taken.
pub struct Hits<'a> {
    blocks: &'a Blocks,
    total: usize,
    hidden: usize,
    most: usize,
    sort: Sort,
    /// Blocks with matches in path order, and a bit for each; a block can be there twice, with
    /// the matches below one folder and then those below another. Empty if `by_size` was there
    /// from the start.
    matches: Vec<(usize, Vec<u64>)>,
    by_size: OnceLock<Vec<BySize>>,
}

impl Hits<'_> {
    /// How many entries match and are not hidden by the view.
    pub fn total(&self) -> usize {
        self.total
    }

    /// How many more match and are hidden by the view.
    pub fn hidden(&self) -> usize {
        self.hidden
    }

    /// Makes the order by size, if it is not there, which else the first row does. That can be
    /// of every entry, so this asks meanwhile whether to give up.
    pub fn put_in_order(&self, stop: &dyn Fn() -> bool) -> Result<(), Stopped> {
        if self.sort == Sort::Size && self.by_size.get().is_none() {
            let sorted = self.sorted(stop)?;
            self.by_size.get_or_init(|| sorted);
        }
        Ok(())
    }

    /// The first matches in the order asked for, no more than the limit.
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        let is_by_path = self.sort == Sort::Path;
        let by_path = is_by_path.then(|| self.places().take(self.most));
        let in_order = || self.sorted(&|| false).unwrap_or_default(); // Dropped: it never stops.
        let by_size = (!is_by_path).then(|| self.by_size.get_or_init(in_order));
        let by_size = by_size.into_iter().flatten().map(BySize::place);
        let list = &self.blocks.list;
        let mut paths = Paths::new(list, self.total.min(self.most) > FEW);
        let places = by_path.into_iter().flatten().chain(by_size);
        places.map(move |(block, at)| Row {
            path: path::to_os(paths.of(block, at).to_vec()).into(),
            entry: list[block].entry(at),
        })
    }

    fn places(&self) -> impl Iterator<Item = Place> + '_ {
        let blocks = self.matches.iter();
        blocks.flat_map(|(block, found)| bits::each(found).map(|at| (*block, at)))
    }

    /// The first by size. No more is held meanwhile than is wanted.
    fn sorted(&self, stop: &dyn Fn() -> bool) -> Result<Vec<BySize>, Stopped> {
        let list = &self.blocks.list;
        let mut all = self.places().enumerate().map(|(n, at)| {
            if n % BETWEEN_ASKING == 0 && stop() {
                return Err(Stopped::Asked);
            }
            Ok(BySize::new(list[at.0].size(at.1), at))
        });
        let mut first = Vec::with_capacity(self.total.min(self.most));
        if self.total <= self.most {
            for new in all {
                first.push(new?);
            }
        } else {
            let mut least_on_top = BinaryHeap::with_capacity(self.most);
            all.try_for_each(|new| {
                keep(&mut least_on_top, self.most, new?);
                Ok(())
            })?;
            first.extend(least_on_top.into_iter().map(|Reverse(hit)| hit));
        }
        sort(&mut first, stop)?;
        Ok(first)
    }
}

/// Builds the paths of entries, each from that of its folder. What is known of a block is kept:
/// of each block if many rows are wanted, else of the last.
struct Paths<'a> {
    list: &'a [Arc<Block>],
    are_many: bool,
    known: Vec<InBlock>,
    /// Of the last entry.
    path: Vec<u8>,
}

/// What is known of one block.
#[derive(Clone, Default)]
struct InBlock {
    /// Which one, if it was met.
    number: Option<usize>,
    /// Where the folder of each entry is in it, or [`BEFORE`]. Only if many rows are wanted;
    /// for few it is looked for each time.
    folders: Vec<u16>,
    /// The folder of the last entry, if it is in the block, and the depth of that entry.
    last: Option<(Option<usize>, usize)>,
    /// The path of that folder.
    path: Vec<u8>,
}

/// In place of a folder that is in a block before. No block has so many entries.
const BEFORE: u16 = u16::MAX;

impl<'a> Paths<'a> {
    fn new(list: &'a [Arc<Block>], are_many: bool) -> Self {
        let blocks = if are_many { list.len() } else { 1 };
        Paths {
            list,
            are_many,
            known: vec![InBlock::default(); blocks],
            path: Vec::new(),
        }
    }

    fn of(&mut self, number: usize, at: usize) -> &[u8] {
        #[cfg(test)]
        super::fault::count_path();
        let block = &*self.list[number];
        self.path.clear();
        if at == 0 {
            self.path.extend_from_slice(&block.first);
            return &self.path;
        }
        let known = &mut self.known[if self.are_many { number } else { 0 }];
        if known.number != Some(number) {
            *known = InBlock {
                number: Some(number),
                ..InBlock::default()
            };
            if self.are_many {
                known.folders = folders_in(block);
            }
        }
        let last = Some((known.folder(block, at), block.depth(at)));
        if known.last != last {
            known.last = last;
            known.go_to_folder(block, at);
        }
        self.path.extend_from_slice(&known.path);
        add_name(&mut self.path, block, at);
        &self.path
    }
}

impl InBlock {
    /// Where the folder of an entry is in the block; `None` if it is in one before, or the root.
    fn folder(&self, block: &Block, at: usize) -> Option<usize> {
        match self.folders.get(at) {
            Some(folder) => Some(*folder).filter(|at| *at != BEFORE).map(usize::from),
            None => block.parent_of(at, block.depth(at)),
        }
    }

    /// Makes `path` that of the folder of an entry.
    fn go_to_folder(&mut self, block: &Block, at: usize) {
        let (mut folder, mut depth) = (self.folder(block, at), block.depth(at));
        let mut above = Vec::new();
        while let Some(at) = folder.filter(|at| *at > 0) {
            above.push(at);
            depth -= 1;
            folder = self.folder(block, at);
        }
        // What is above the first entry of a block is above all that has no folder in it.
        let start = match folder {
            Some(_) => &block.first,
            None => path::first_names(&block.first, depth),
        };
        self.path.clear();
        self.path.extend_from_slice(start);
        for at in above.into_iter().rev() {
            add_name(&mut self.path, block, at);
        }
    }
}

fn add_name(path: &mut Vec<u8>, block: &Block, at: usize) {
    if !path.is_empty() {
        path.push(path::SEPARATOR);
    }
    path.extend(block.name(at));
}

/// For each entry the nearest one before it that is one less deep, or [`BEFORE`].
fn folders_in(block: &Block) -> Vec<u16> {
    // The last entry of each depth.
    let mut last = Vec::new();
    let places = (0..BEFORE).take(block.len());
    let folders = places.map(|at| {
        let depth = block.depth(at.into());
        let above = depth.checked_sub(1).and_then(|above| last.get(above));
        let folder = above.copied().unwrap_or(BEFORE);
        if last.len() <= depth {
            last.resize(depth + 1, BEFORE);
        }
        last[depth] = at;
        folder
    });
    folders.collect()
}

impl Blocks {
    /// Finds every entry whose name has all the words, below the folder if one is wanted,
    /// counts them, and keeps the first in the order asked for. What it means is at [`Wanted::new`].
    pub fn search(
        &self,
        what: &Wanted,
        threads: &impl Threads,
        stop: &Stop,
    ) -> Result<Hits<'_>, Stopped> {
        let below = what.below.as_ref().and_then(|names| self.find_below(names));
        let below = below.ok_or(Stopped::NotInIndex)?;
        let hidden = match what.view {
            View::All => Hidden::default(),
            View::Tidy => tidy::hidden(self, &below, threads, stop)?,
        };
        let shared = what.clone();
        let look = move |at, block: &Block, places, part: &mut Part| {
            part.look((at, block), places, &shared, &hidden);
        };
        let parts = self.look_at_all(&below, threads, stop, look)?;
        #[cfg(test)]
        let parts = match super::fault::is_on(super::fault::Fault::SharesReversed) {
            true => parts.into_iter().rev().collect(),
            false => parts,
        };
        let (mut matches, mut by_size) = (Vec::new(), Vec::new());
        let total = parts.iter().map(|part| part.total).sum();
        let hidden = parts.iter().map(|part| part.hidden).sum();
        for part in parts {
            matches.extend(part.matches);
            by_size.extend(part.by_size.into_iter().map(|Reverse(hit)| hit));
        }
        // The sort itself is not stopped, now or later.
        if what.sort == Sort::Size && stop() {
            return Err(Stopped::Asked);
        }
        by_size.sort_unstable_by(|a, b| b.cmp(a));
        by_size.truncate(what.most);
        let is_sorted = what.most <= FEW;
        Ok(Hits {
            blocks: self,
            total,
            hidden,
            most: what.most,
            sort: what.sort,
            matches,
            by_size: is_sorted
                .then_some(by_size)
                .map_or_else(OnceLock::new, OnceLock::from),
        })
    }

    /// Shows `look` every block that holds something of `below`, with its number and the places
    /// of that in it, and gives what each share came to, in order. With several threads there are four shares for each: some take longer, and
    /// who is done early then finds more to do.
    pub fn look_at_all<T: Default + Send + 'static>(
        &self,
        below: &Below,
        threads: &impl Threads,
        stop: &Stop,
        look: impl Fn(usize, &Block, [usize; 2], &mut T) + Send + Sync + 'static,
    ) -> Result<Vec<T>, Stopped> {
        let shares = match threads.count() {
            0 | 1 => 1,
            count => count * 4,
        };
        let blocks = self.parts(below);
        let size = blocks.len().div_ceil(shares).max(1);
        let count = blocks.len().div_ceil(size);
        let (list, stop) = (Arc::clone(&self.list), Arc::clone(stop));
        let parts = threads.share_out(count, move |share| {
            let mut part = T::default();
            for (at, places) in blocks.iter().skip(share * size).take(size) {
                if stop() {
                    return None;
                }
                look(*at, &list[*at], *places, &mut part);
            }
            Some(part)
        });
        let parts = parts.filter(|parts| parts.len() == count);
        let parts = parts.ok_or(Stopped::ShareLost)?.into_iter();
        parts.collect::<Option<_>>().ok_or(Stopped::Asked)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use std::path::PathBuf;

    use super::super::Limits;
    use super::super::tests::{self, file, row, tree};
    use super::*;
    use crate::{Caller, Query};

    fn query(text: &str) -> Query<'_> {
        Query {
            text,
            sort: Sort::Path,
            limit: 3,
            view: View::All,
            problems: 0,
        }
    }

    fn go_on() -> Stop {
        Arc::new(|| false)
    }

    /// So many threads that do their shares in turn, the last first.
    pub struct Many(pub usize);

    impl Threads for Many {
        fn count(&self) -> usize {
            self.0
        }

        fn share_out<T: Send + 'static>(
            &self,
            count: usize,
            share: impl Fn(usize) -> T + Send + Sync + 'static,
        ) -> Option<Vec<T>> {
            assert!(count <= self.0 * 4);
            let mut parts: Vec<T> = (0..count).rev().map(share).collect();
            parts.reverse();
            Some(parts)
        }
    }

    /// Loses the last share.
    pub struct Lost;

    impl Threads for Lost {
        fn count(&self) -> usize {
            2
        }

        fn share_out<T: Send + 'static>(
            &self,
            count: usize,
            share: impl Fn(usize) -> T + Send + Sync + 'static,
        ) -> Option<Vec<T>> {
            Some((1..count).map(share).collect())
        }
    }

    #[test]
    fn shares_give_the_same_answer_as_one_thread() -> Result<(), String> {
        let mut rows = tree(9, 700);
        for (i, row) in rows.iter_mut().enumerate().filter(|(i, _)| i % 7 == 0) {
            if row.entry.size.is_some() {
                row.entry = file(i as u64 % 40);
                row.path.set_file_name(format!(".DS_Store {i}"));
            }
        }
        let blocks = Blocks::from_rows(rows).map_err(|e| format!("{e:?}"))?;
        for sort in [Sort::Path, Sort::Size] {
            for (text, limit) in [
                ("e", 0),
                ("e", 5),
                ("0", 900),
                ("", 1),
                ("zz", 0),
                ("ds 7", 0),
            ] {
                for view in [View::All, View::Tidy] {
                    let what = Wanted::new(&Query {
                        sort,
                        limit,
                        view,
                        ..query(text)
                    });
                    let what = what.map_err(|e| format!("{e:?}"))?;
                    let stopped = |why| format!("{why:?}");
                    let one = blocks.search(&what, &Caller, &go_on()).map_err(stopped)?;
                    for threads in [Many(2), Many(5), Many(100)] {
                        let many = blocks.search(&what, &threads, &go_on()).map_err(stopped)?;
                        assert_eq!(many.total(), one.total());
                        assert_eq!(many.hidden(), one.hidden());
                        assert!(many.rows().eq(one.rows()));
                        assert_eq!(one.rows().count(), one.total().min(what.most));
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_search_that_is_stopped_or_loses_a_share_gives_no_answer() -> Result<(), String> {
        let blocks = Blocks::from_rows(tree(4, 1000)).map_err(|e| format!("{e:?}"))?;
        for view in [View::All, View::Tidy] {
            let what = Wanted::new(&Query { view, ..query("e") });
            let what = what.map_err(|e| format!("{e:?}"))?;
            let lost = blocks.search(&what, &Lost, &go_on());
            assert_eq!(lost.err(), Some(Stopped::ShareLost));

            // Asked once for each block, and it ends there.
            let asked = Arc::new(AtomicUsize::new(0));
            let count = Arc::clone(&asked);
            let stop: Stop = Arc::new(move || count.fetch_add(1, Ordering::Relaxed) == 2);
            let stopped = blocks.search(&what, &Caller, &stop);
            assert_eq!(stopped.err(), Some(Stopped::Asked));
            assert_eq!(asked.load(Ordering::Relaxed), 3);
        }
        Ok(())
    }

    /// However many rows are wanted, each is the one that the list of all entries has, and the
    /// order by size is that of a sort that keeps ties in path order. The blocks are small, so
    /// folders begin in one and go on in others, at every depth.
    #[test]
    fn a_row_is_the_same_whatever_the_limit() -> Result<(), String> {
        let mut rows = Vec::new();
        for a in 0..12 {
            let mut folder = PathBuf::new();
            for b in 0..9 {
                folder.push(format!("Folder {a} {b}"));
                rows.push(row(&folder, tests::folder()));
                let many = if b == 4 { 100 } else { 11 };
                for c in 0..many {
                    let size = (a * 31 + b * 17 + c * 7) % 40;
                    rows.push(row(folder.join(format!("\u{c9} e{c}")), file(size)));
                    rows.push(row(folder.join(format!("Z e{c}")), file(size + 1)));
                }
            }
        }
        rows.push(row("e at the top", file(3)));
        for entries in [1, 2, 7, 64, 512] {
            let limits = Limits {
                entries,
                ..Limits::USUAL
            };
            let blocks = Blocks::with_limits(limits, rows.clone());
            let blocks = blocks.map_err(|e| format!("{e:?}"))?;
            let by_path: Vec<Row> = blocks.rows().collect();
            assert!(by_path.len() > 2 * FEW);
            let mut by_size = by_path.clone();
            by_size.sort_by_key(|row| Reverse(row.entry.size));
            for (sort, all) in [(Sort::Path, &by_path), (Sort::Size, &by_size)] {
                for limit in [0, 1, 7, FEW - 1, FEW, FEW + 1, all.len() - 1, all.len()] {
                    let what = Wanted::new(&Query {
                        sort,
                        limit,
                        ..query("e")
                    });
                    let what = what.map_err(|e| format!("{e:?}"))?;
                    let hits = blocks.search(&what, &Many(3), &go_on());
                    let hits = hits.map_err(|e| e.to_string())?;
                    let expected = &all[..all.len().min(what.most)];
                    // Twice: what was sorted is kept.
                    for _ in 0..2 {
                        let same = hits.rows().eq(expected.iter().cloned());
                        assert!(same, "{sort:?}, {limit} rows, {entries} in a block");
                    }
                }
            }
        }
        Ok(())
    }

    /// Issue 47. It is asked while the matches are gathered and between parts of the sort, and
    /// whenever it says so there is no order; asked again without that, it is the right one.
    #[test]
    fn a_sort_by_size_is_stopped_between_its_parts() -> Result<(), String> {
        let blocks = Blocks::from_rows(tree(300, 1000)).map_err(|e| format!("{e:?}"))?;
        for (limit, least) in [(0, 10), (200_000, 8)] {
            let what = Wanted::new(&Query {
                sort: Sort::Size,
                limit,
                ..query("")
            });
            let what = what.map_err(|e| format!("{e:?}"))?;
            let hits = blocks.search(&what, &Caller, &go_on());
            let hits = hits.map_err(|e| e.to_string())?;
            assert!(hits.total() > 300_000);
            let asked = AtomicUsize::new(0);
            for more in 0.. {
                asked.store(0, Ordering::Relaxed);
                let stop = || asked.fetch_add(1, Ordering::Relaxed) == more;
                if hits.put_in_order(&stop).is_ok() {
                    break;
                }
                assert_eq!(asked.load(Ordering::Relaxed), more + 1, "it went on");
                assert!(hits.by_size.get().is_none());
            }
            let asked = asked.load(Ordering::Relaxed);
            assert!(asked >= least, "asked {asked} times only");
            let sizes: Vec<_> = hits.rows().map(|row| row.entry.size).collect();
            assert_eq!(sizes.len(), hits.total().min(what.most));
            assert!(sizes.is_sorted_by(|a, b| a >= b));
        }
        Ok(())
    }

    #[test]
    fn a_match_by_size_takes_sixteen_bytes() {
        assert_eq!(size_of::<BySize>(), 16);
    }

    /// X52. With all rows wanted the sort can be of every entry.
    #[test]
    fn a_search_by_size_is_asked_once_more_before_it_sorts() -> Result<(), String> {
        let blocks = Blocks::from_rows(tree(4, 1000)).map_err(|e| format!("{e:?}"))?;
        for (sort, more) in [(Sort::Path, 0), (Sort::Size, 1)] {
            let what = Wanted::new(&Query { sort, ..query("e") });
            let what = what.map_err(|e| format!("{e:?}"))?;
            let asked = Arc::new(AtomicUsize::new(0));
            let count = Arc::clone(&asked);
            let stop: Stop = Arc::new(move || {
                count.fetch_add(1, Ordering::Relaxed);
                false
            });
            let found = blocks.search(&what, &Caller, &stop);
            found.map_err(|e| e.to_string())?;
            assert_eq!(asked.load(Ordering::Relaxed), blocks.block_count() + more);
        }
        Ok(())
    }
}
