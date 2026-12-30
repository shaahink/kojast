//! Searching the blocks. The blocks are shared out, each share is searched by itself, and
//! what the shares found is put together in their order. Who does the shares is up to
//! [`Threads`]; nothing here starts a thread or reads a clock.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;

use memchr::memmem::Finder;

use super::block::Block;
use super::tidy::{self, Hidden};
use super::words::{TooManyWords, words};
use super::{Blocks, Place, bits, rows_of};
use crate::{Query, Row, Sort, View};

/// Asked once for each block: whether the search is to be given up.
pub type Stop = Arc<dyn Fn() -> bool + Send + Sync>;

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// [`Stop`] said so.
    Asked,
    /// A thread did not finish its share. An answer without it would be wrong.
    ShareLost,
}

/// Who does the shares of a search.
pub trait Threads {
    /// How many shares can be done at the same time.
    fn count(&self) -> usize;

    /// `share(0)` to `share(count - 1)`, in this order; `None` if one was lost.
    fn share_out<T: Send + 'static>(
        &self,
        count: usize,
        share: impl Fn(usize) -> T + Send + Sync + 'static,
    ) -> Option<Vec<T>>;
}

/// The thread that asks does it all.
pub struct Caller;

impl Threads for Caller {
    fn count(&self) -> usize {
        1
    }

    fn share_out<T: Send + 'static>(
        &self,
        count: usize,
        share: impl Fn(usize) -> T + Send + Sync + 'static,
    ) -> Option<Vec<T>> {
        Some((0..count).map(share).collect())
    }
}

/// What a search is for, made ready to be looked for.
#[derive(Clone)]
pub struct Wanted {
    words: Vec<Finder<'static>>,
    sort: Sort,
    /// The most rows.
    most: usize,
    view: View,
}

impl Wanted {
    /// Takes the text of `query` apart.
    pub fn new(query: &Query) -> Result<Self, TooManyWords> {
        let words = words(query.text)?;
        let ready = |word: &String| Finder::new(word).into_owned();
        Ok(Wanted {
            words: words.iter().map(ready).collect(),
            sort: query.sort,
            most: match query.limit {
                0 => usize::MAX,
                limit => limit,
            },
            view: query.view,
        })
    }
}

/// A match and what the order by size goes by. The greatest comes first: no size is below
/// every size, and of two alike the first in path order counts as greater.
type BySize = (Option<u64>, Reverse<Place>);

/// What one share found.
#[derive(Default)]
struct Part {
    total: usize,
    hidden: usize,
    /// Blocks with matches, and a bit for each: enough of them for the rows wanted.
    by_path: Vec<(usize, Vec<u64>)>,
    /// How many matches those are.
    kept: usize,
    /// The first in the order by size, the least of them on top.
    by_size: BinaryHeap<Reverse<BySize>>,
    /// The matches in the block at hand; here so that it is allocated once.
    found: Vec<u64>,
}

impl Part {
    fn look(&mut self, at: usize, block: &Block, what: &Wanted, hidden: &Hidden) {
        let mut found = std::mem::take(&mut self.found);
        block.search(&what.words, &mut found);
        if what.view == View::Tidy {
            self.hidden += hidden.take_from(at, block, &mut found);
        }
        let count = bits::count(&found);
        self.total += count;
        match what.sort {
            Sort::Path if count > 0 && self.kept < what.most => {
                self.by_path.push((at, found.clone()));
                self.kept += count;
            }
            Sort::Path => {}
            Sort::Size => {
                for i in bits::each(&found) {
                    let new = (block.size(i), Reverse((at, i)));
                    if self.by_size.len() < what.most {
                        self.by_size.push(Reverse(new));
                    } else if let Some(mut least) = self.by_size.peek_mut()
                        && new > least.0
                    {
                        *least = Reverse(new);
                    }
                }
            }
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
    /// One of these is empty, by the order asked for.
    by_path: Vec<(usize, Vec<u64>)>,
    by_size: Vec<BySize>,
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

    /// The first matches in the order asked for, no more than the limit.
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        let list = &self.blocks.list;
        let by_path = self.by_path.iter();
        let by_path = by_path.flat_map(|(at, found)| rows_of(&list[*at], bits::each(found)));
        let by_size = self.by_size.iter();
        let by_size = by_size.flat_map(|(_, Reverse((block, at)))| rows_of(&list[*block], [*at]));
        by_path.take(self.most).chain(by_size)
    }
}

impl Blocks {
    /// Finds every entry whose name has all the words, counts them, and keeps the first in
    /// the order asked for. What it means is at [`crate::search`].
    pub fn search(
        &self,
        what: &Wanted,
        threads: &impl Threads,
        stop: &Stop,
    ) -> Result<Hits<'_>, Stopped> {
        let hidden = match what.view {
            View::All => Hidden::default(),
            View::Tidy => tidy::hidden(self, threads, stop)?,
        };
        let shared = what.clone();
        let parts = self.look_at_all(threads, stop, move |at, block, part: &mut Part| {
            part.look(at, block, &shared, &hidden);
        })?;
        #[cfg(test)]
        let parts = match super::fault::is_on(super::fault::Fault::SharesReversed) {
            true => parts.into_iter().rev().collect(),
            false => parts,
        };
        let mut hits = Hits {
            blocks: self,
            total: parts.iter().map(|part| part.total).sum(),
            hidden: parts.iter().map(|part| part.hidden).sum(),
            most: what.most,
            by_path: Vec::new(),
            by_size: Vec::new(),
        };
        for part in parts {
            hits.by_path.extend(part.by_path);
            let by_size = part.by_size.into_iter();
            hits.by_size.extend(by_size.map(|Reverse(hit)| hit));
        }
        hits.by_size.sort_unstable_by(|a, b| b.cmp(a));
        hits.by_size.truncate(what.most);
        Ok(hits)
    }

    /// Shows `look` every block with its number, and gives what each share came to, in
    /// order. With several threads there are four shares for each: some take longer, and
    /// who is done early then finds more to do.
    pub fn look_at_all<T: Default + Send + 'static>(
        &self,
        threads: &impl Threads,
        stop: &Stop,
        look: impl Fn(usize, &Block, &mut T) + Send + Sync + 'static,
    ) -> Result<Vec<T>, Stopped> {
        let shares = match threads.count() {
            0 | 1 => 1,
            count => count * 4,
        };
        let size = self.list.len().div_ceil(shares).max(1);
        let count = self.list.len().div_ceil(size);
        let (list, stop) = (Arc::clone(&self.list), Arc::clone(stop));
        let parts = threads.share_out(count, move |share| {
            let mut part = T::default();
            for (at, block) in list.iter().enumerate().skip(share * size).take(size) {
                if stop() {
                    return None;
                }
                look(at, block, &mut part);
            }
            Some(part)
        });
        let parts = parts.filter(|parts| parts.len() == count);
        let parts = parts.ok_or(Stopped::ShareLost)?.into_iter();
        parts.collect::<Option<_>>().ok_or(Stopped::Asked)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::super::tests::{file, tree};
    use super::*;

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
    struct Lost;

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
}
