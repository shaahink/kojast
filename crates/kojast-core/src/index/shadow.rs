//! Shadow mode: the map and the blocks side by side, for the running engine. Every change goes
//! to both, and they are compared after it; every question is asked of both. What is given is
//! always what the map gives.
//!
//! The first difference is kept, with the path it is at, for the engine to end with
//! ([`Shadow::difference`]). The blocks are left alone from then on: one mistake in them makes
//! others.
//!
//! It cannot see a mistake in `live.rs`, which decides what both are told. And with
//! [`Compared::Near`] it cannot see damage far from every change that is gone again before
//! all is compared.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Debug;
use std::ops::Bound;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use super::Misfit;
use super::map::{Hits, Map, row};
use crate::{Blocks, Entry, Row, Stop, Stopped, Threads, Wanted};

/// What is compared after each change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compared {
    /// Every entry, and whether the blocks are sound.
    Everything,
    /// For a large tree: what the change named and all below it, the blocks that it touched and
    /// their neighbours, and the number of entries.
    Near,
}

/// What has been compared so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Changes of the index: each was made to both, and compared.
    pub changes: u64,
    /// Entries compared after those changes, each time counted.
    pub entries: u64,
    /// Questions about one path that `live.rs` asked of both.
    pub looks: u64,
    /// Answers to searches: their rows, order, total and what the view hid.
    pub answers: u64,
    /// Those of the answers that the blocks were asked for by one thread.
    pub by_one: u64,
    /// Steps of packing, after each of which everything was compared.
    pub packed: u64,
    /// Those of the changes that came between two steps of one packing.
    pub amid: u64,
}

impl Compared {
    /// The blocks are packed in shadow mode after this part of as many changes as there are
    /// entries. By the rule of the product no churn and no burst would come to it.
    fn packed_after(self) -> u64 {
        match self {
            Compared::Everything => 256,
            Compared::Near => 32,
        }
    }
}

/// An index that is held twice.
pub struct Shadow {
    map: Map,
    blocks: Blocks,
    compared: Compared,
    /// Changes since the scan was over or packing was last done.
    changes: Option<u64>,
    is_packing: bool,
    counts: Mutex<Counts>,
    difference: OnceLock<String>,
}

impl Shadow {
    pub(super) fn new(compared: Compared) -> Self {
        Shadow {
            map: Map::default(),
            blocks: Blocks::default(),
            compared,
            changes: None,
            is_packing: false,
            counts: Mutex::default(),
            difference: OnceLock::new(),
        }
    }

    pub(super) fn map(&self) -> &Map {
        &self.map
    }

    pub(super) fn blocks(&self) -> &Blocks {
        &self.blocks
    }

    /// The first difference, with what was done and the path. The index is not to be used any
    /// more then.
    pub fn difference(&self) -> Option<&str> {
        self.difference.get().map(String::as_str)
    }

    /// What has been compared so far.
    pub fn counts(&self) -> Counts {
        *self.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Compares every entry now, and asks whether the blocks are sound. The number of entries,
    /// or nothing if there is a [`difference`](Shadow::difference).
    pub fn compare_everything(&self) -> Option<usize> {
        self.judge("everything", || compare_everything(&self.map, &self.blocks))
    }

    pub(super) fn put(&mut self, path: &Path, entry: Entry) -> Result<Option<Entry>, Misfit> {
        let given = self.map.put(path, entry);
        self.follow("put", path, &given, |blocks| blocks.put(path, entry));
        given
    }

    pub(super) fn remove(&mut self, path: &Path) {
        self.map.remove(path);
        self.follow("remove", path, &(), |blocks| blocks.remove(path));
    }

    pub(super) fn clear_below(&mut self, folder: &Path) -> Vec<OsString> {
        let given = self.map.clear_below(folder);
        self.follow("clear below", folder, &given, |blocks| {
            blocks.clear_below(folder)
        });
        given
    }

    pub(super) fn set_children(
        &mut self,
        folder: &Path,
        listed: &BTreeMap<OsString, Entry>,
        touched: &BTreeSet<OsString>,
        failed: &BTreeSet<OsString>,
    ) -> Result<Vec<OsString>, Misfit> {
        let given = self.map.set_children(folder, listed, touched, failed);
        self.follow("list", folder, &given, |blocks| {
            blocks.set_children(folder, listed, touched, failed)
        });
        given
    }

    /// The map is as it was. What the blocks find wrong with themselves is a difference.
    pub(super) fn scan_is_over(&mut self) -> Result<(), Misfit> {
        self.changes = Some(0);
        let is_right = self.blocks.scan_is_over();
        self.judge("the end of the scan", || match is_right {
            Ok(()) => Ok(0),
            Err(why) => Err(format!("the blocks are wrong: {why}")),
        });
        Ok(())
    }

    /// Sooner than the blocks say, see [`Compared::packed_after`].
    pub(super) fn is_loose(&self) -> bool {
        let part = self.compared.packed_after();
        let is_enough = |changes| changes > 0 && changes * part >= self.map.len() as u64;
        self.is_packing || self.blocks.is_loose() || self.changes.is_some_and(is_enough)
    }

    /// Any block can have been written, so everything is compared. The trees of churn have some
    /// ten blocks, so there a step is made smaller, for changes to come between two.
    pub(super) fn pack_some(&mut self, blocks: usize) -> Result<bool, Misfit> {
        let blocks = match self.compared {
            Compared::Everything => blocks.div_ceil(16),
            Compared::Near => blocks,
        };
        let is_done = self.blocks.pack_some(blocks)?;
        self.judge("packing", || compare_everything(&self.map, &self.blocks));
        self.is_packing = !is_done;
        if is_done {
            self.changes = Some(0);
        }
        self.count(|counts| counts.packed += 1);
        Ok(is_done)
    }

    pub(super) fn get(&self, path: &Path) -> Option<Entry> {
        self.look("get", path, self.map.get(path), |blocks| blocks.get(path))
    }

    pub(super) fn has_below(&self, folder: &Path) -> bool {
        let given = self.map.has_below(folder);
        self.look("has below", folder, given, |blocks| {
            blocks.has_below(folder)
        })
    }

    /// Both have the time that `stop` allows between them. That the blocks have no answer for
    /// another reason is a difference.
    pub(super) fn search(
        &self,
        what: &Wanted,
        threads: &impl Threads,
        stop: &Stop,
    ) -> Result<Hits<'_>, Stopped> {
        let expected = match self.map.search(what, stop) {
            Err(Stopped::NotInIndex) => None,
            expected => Some(expected?),
        };
        if self.difference().is_some() {
            return expected.ok_or(Stopped::NotInIndex);
        }
        let given = self.blocks.search(what, threads, stop);
        if let Err(Stopped::Asked) = given
            && stop()
        {
            return Err(Stopped::Asked);
        }
        let (words, sort, view) = (&what.words, what.sort, what.view);
        let below = &what.below;
        let (endings, kind, nothing_fits) = (&what.endings, what.kind, what.nothing_fits);
        let doing = format!(
            "search for {words:?}, endings {endings:?}, kind {kind:?}, by {sort:?}, view {view:?}, \
             below {below:?}, nothing fits: {nothing_fits}"
        );
        self.judge(&doing, || {
            let Some(expected) = &expected else {
                let given = given.map(|hits| hits.total()).err();
                return same(&given, &Some(Stopped::NotInIndex)).map(|()| 0);
            };
            let given = given.map_err(|why| format!("the blocks give no answer: {why}"))?;
            let numbers = (given.total(), given.hidden());
            same(&numbers, &(expected.total, expected.hidden))?;
            compare_rows(given.rows(), expected.rows.iter().copied())
        });
        self.count(|counts| {
            counts.answers += 1;
            counts.by_one += u64::from(threads.count() <= 1);
        });
        expected.ok_or(Stopped::NotInIndex)
    }

    /// Makes a change of the map, which gave `expected`, to the blocks too.
    fn follow<T: Debug + PartialEq>(
        &mut self,
        what: &str,
        path: &Path,
        expected: &T,
        change: impl FnOnce(&mut Blocks) -> T,
    ) {
        if self.difference().is_some() {
            return;
        }
        let given = change(&mut self.blocks);
        let entries = self.judge(&format!("{what} {path:?}"), || {
            same(&given, expected)?;
            match self.compared {
                Compared::Everything => compare_everything(&self.map, &self.blocks),
                Compared::Near => compare_near(&self.map, &self.blocks, path),
            }
        });
        self.changes = self.changes.map(|changes| changes + 1);
        let amid = u64::from(self.is_packing);
        self.count(|counts| {
            counts.changes += 1;
            counts.amid += amid;
            counts.entries += entries.unwrap_or(0) as u64;
        });
    }

    fn look<T: Debug + PartialEq>(
        &self,
        what: &str,
        path: &Path,
        expected: T,
        ask: impl FnOnce(&Blocks) -> T,
    ) -> T {
        self.judge(&format!("{what} {path:?}"), || {
            same(&ask(&self.blocks), &expected).map(|()| 0)
        });
        self.count(|counts| counts.looks += 1);
        expected
    }

    /// Keeps the difference that `compare` finds, unless there was one before. What it gives,
    /// if there is none.
    fn judge(&self, doing: &str, compare: impl FnOnce() -> Result<usize, String>) -> Option<usize> {
        if self.difference().is_some() {
            return None;
        }
        match compare() {
            Ok(entries) => Some(entries),
            Err(why) => {
                self.difference.get_or_init(|| format!("{doing}: {why}"));
                None
            }
        }
    }

    fn count(&self, add: impl FnOnce(&mut Counts)) {
        add(&mut self.counts.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

fn same<T: Debug + PartialEq>(given: &T, expected: &T) -> Result<(), String> {
    if given == expected {
        return Ok(());
    }
    Err(differ(given, expected))
}

fn differ<T: Debug>(given: &T, expected: &T) -> String {
    format!("the blocks give {given:?}, the map {expected:?}")
}

/// Each function that compares gives how many entries it has compared.
fn compare_rows<'a>(
    mut given: impl Iterator<Item = Row>,
    mut expected: impl Iterator<Item = (&'a PathBuf, &'a Entry)>,
) -> Result<usize, String> {
    let mut count = 0;
    loop {
        let (given, expected) = (given.next(), expected.next());
        // The text of the paths, since `Path` takes `a//b` for `a/b`.
        let is_same = match (&given, expected) {
            (Some(given), Some((path, entry))) => {
                given.path.as_os_str() == path.as_os_str() && given.entry == *entry
            }
            (None, None) => return Ok(count),
            _ => false,
        };
        if !is_same {
            return Err(differ(&given, &expected.map(row)));
        }
        count += 1;
    }
}

pub(crate) fn compare_everything(map: &Map, blocks: &Blocks) -> Result<usize, String> {
    let count = compare_rows(blocks.rows(), map.entries.iter())?;
    same(&blocks.len(), &map.len())?;
    let is_sound = blocks.is_sound();
    is_sound.map_err(|why| format!("the blocks are unsound: {why:?}"))?;
    Ok(count)
}

/// The entries of the blocks that a change at or below `path` can have written, and of their
/// neighbours, against the map between the same two paths; and the number of all entries.
pub(crate) fn compare_near(map: &Map, blocks: &Blocks, path: &Path) -> Result<usize, String> {
    let (given, [start, end]) = blocks.rows_in(blocks.near(path));
    if let (Some(start), Some(end)) = (&start, &end)
        && start >= end
    {
        return Err(format!("the blocks have {start:?} before {end:?}"));
    }
    let start = start.as_deref().map_or(Bound::Unbounded, Bound::Included);
    let end = end.as_deref().map_or(Bound::Unbounded, Bound::Excluded);
    let count = compare_rows(given, map.entries.range::<Path, _>((start, end)))?;
    same(&blocks.len(), &map.len())?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::blocks::fault::{self, Fault};
    use crate::blocks::search::tests::Lost;
    use crate::blocks::search::tests::Many;
    use crate::blocks::tests::{file, folder, tree};
    use crate::model::go_on;
    use crate::{Caller, Query, Sort, View};

    type Result = std::result::Result<(), Box<dyn std::error::Error>>;

    const BOTH: [Compared; 2] = [Compared::Everything, Compared::Near];

    /// Ten folders with 700 files in each, so there are many blocks.
    fn shadow(compared: Compared) -> std::result::Result<Shadow, Misfit> {
        let rows = tree(10, 700);
        Ok(Shadow {
            map: Map::from_rows(rows.clone())?,
            blocks: Blocks::from_rows(rows)?,
            ..Shadow::new(compared)
        })
    }

    fn ask(shadow: &Shadow, text: &str) -> Result {
        for sort in [Sort::Path, Sort::Size] {
            for view in [View::All, View::Tidy] {
                let what = Wanted::new(&Query {
                    text,
                    sort,
                    limit: 5,
                    view,
                    problems: 0,
                });
                let what = what.map_err(|why| why.to_string())?;
                let stopped = |why: Stopped| why.to_string();
                shadow.search(&what, &Caller, &go_on()).map_err(stopped)?;
            }
        }
        Ok(())
    }

    #[test]
    fn what_the_map_gives_is_given_and_all_of_it_is_compared() -> Result {
        for compared in BOTH {
            let mut both = shadow(compared)?;
            let new = Path::new("folder 0003").join("new");
            assert_eq!(both.put(&new, file(7)), Ok(None));
            assert_eq!(both.get(&new), Some(file(7)));
            assert_eq!(both.put(&new, folder()), Ok(Some(file(7))));
            assert!(!both.has_below(&new));
            let no_folder = Err(Misfit::NoFolder("no/x".into()));
            assert_eq!(both.put("no/x".as_ref(), file(1)), no_folder);
            both.remove(&new);
            let gone = both.clear_below("folder 0004".as_ref());
            assert_eq!(gone.len(), 700);
            let (listed, none) = ([("a".into(), file(1))].into(), BTreeSet::new());
            let gone = both.set_children("folder 0005".as_ref(), &listed, &none, &none);
            assert_eq!(gone.map(|gone| gone.len()), Ok(700));
            ask(&both, "1")?;
            let what = Wanted::new(&Query {
                text: "1",
                sort: Sort::Path,
                limit: 5,
                view: View::All,
                problems: 0,
            });
            let what = what.map_err(|why| why.to_string())?;
            let by_many = both
                .search(&what, &Many(3), &go_on())
                .map(|hits| hits.total);
            assert!(by_many.is_ok_and(|total| total > 5));
            both.scan_is_over()?;
            assert_eq!(both.is_loose(), both.blocks.is_loose());
            while !both.pack_some(3)? {}
            assert_eq!(both.compare_everything(), Some(10 + 8 * 700 + 1));
            assert_eq!(both.difference(), None);
            let counts = both.counts();
            assert_eq!(
                (counts.changes, counts.looks, counts.answers, counts.by_one),
                (6, 2, 5, 4),
                "{counts:?}"
            );
            // Near a change are some blocks of 512, and not all entries each time.
            let is_all = counts.entries > 30_000;
            assert_eq!(is_all, compared == Compared::Everything, "{counts:?}");
        }
        Ok(())
    }

    /// Of each thing that is compared one mistake in the blocks: the entries near a change, what
    /// a change gives back, an answer. The path or the question is named, and what comes after
    /// does not take its place.
    #[test]
    fn a_difference_is_kept_with_its_path() -> Result {
        for compared in BOTH {
            let new = Path::new("folder 0003").join("new");
            let put = |both: &mut Shadow| both.put(&new, file(7)).map(drop);
            let mut both = shadow(compared)?;
            fault::with(Fault::WrongDepth, || put(&mut both))?;
            let said = both.difference().ok_or("no difference")?.to_string();
            assert!(said.starts_with("put") && said.contains("new"), "{said}");
            both.remove(&new);
            assert_eq!(both.compare_everything(), None);
            assert_eq!(both.difference(), Some(said.as_str()));

            let mut both = shadow(compared)?;
            let (listed, none) = (BTreeMap::new(), BTreeSet::new());
            let list = || both.set_children("folder 0003".as_ref(), &listed, &none, &none);
            fault::with(Fault::SecondBlockForgotten, list)?;
            let said = both.difference().ok_or("no difference")?;
            assert!(said.contains("folder 0003"), "{said}");

            let both = shadow(compared)?;
            fault::with(Fault::MatchAcrossNames, || ask(&both, "txtf"))?;
            let said = both.difference().ok_or("no difference")?;
            assert!(said.contains("txtf"), "{said}");

            // By the ending and the kind, as the words alone would not say what was asked.
            let both = shadow(compared)?;
            fault::with(Fault::EndingAnywhere, || ask(&both, "ext:tx"))?;
            let said = both.difference().ok_or("no difference")?;
            assert!(said.contains(".tx") && said.contains("File"), "{said}");
        }
        Ok(())
    }

    /// X60: the map has an answer, so that the blocks have none is not for the caller alone.
    #[test]
    fn an_answer_that_only_the_blocks_lack_is_a_difference() -> Result {
        let both = shadow(Compared::Near)?;
        let query = Query {
            text: "txt",
            sort: Sort::Path,
            limit: 5,
            view: View::All,
            problems: 0,
        };
        let what = Wanted::new(&query).map_err(|why| why.to_string())?;
        let found = both.search(&what, &Lost, &go_on());
        assert_eq!(found.map(|hits| hits.total).ok(), Some(7000));
        let said = both.difference().ok_or("no difference")?;
        assert!(said.contains("txt"), "{said}");

        // One that was stopped has not answered wrongly: the map is done here, the blocks not.
        let both = shadow(Compared::Near)?;
        let asked = Arc::new(AtomicUsize::new(0));
        let stop_after = |most: usize| -> Stop {
            let asked = Arc::clone(&asked);
            Arc::new(move || asked.fetch_add(1, Ordering::Relaxed) >= most)
        };
        let done = both.map.search(&what, &stop_after(usize::MAX)).is_ok();
        let by_map = asked.swap(0, Ordering::Relaxed);
        assert!(done && both.search(&what, &Caller, &stop_after(by_map)).is_err());
        assert!(asked.load(Ordering::Relaxed) > by_map);
        assert_eq!(both.difference(), None);
        Ok(())
    }

    /// Both ways round: the folder of the text is lost in one of them, and is in the other.
    #[test]
    fn a_folder_that_only_one_of_them_has_is_a_difference() -> Result {
        let query = Query::new("\"/folder 0003\"");
        let what = crate::model::wanted(&query).map_err(|why| why.to_string())?;
        for (is_lost_in_map, given) in [(true, Err(Stopped::NotInIndex)), (false, Ok(700))] {
            let mut both = shadow(Compared::Near)?;
            match is_lost_in_map {
                true => both.map.remove("folder 0003".as_ref()),
                false => both.blocks.remove("folder 0003".as_ref()),
            }
            let found = both.search(&what, &Caller, &go_on());
            assert_eq!(found.map(|hits| hits.total), given);
            let said = both.difference().ok_or("no difference")?;
            assert!(said.contains("below Some([\"folder 0003\"])"), "{said}");
        }
        Ok(())
    }

    /// Packing comes sooner than in the product and in smaller steps, so that changes come
    /// between two of them; what a step does wrong is seen after it, and so is a wrong depth.
    #[test]
    fn packing_is_compared_and_comes_often() -> Result {
        let new = |i: usize| Path::new("folder 0003").join(format!("NEW Ä{i:05}"));
        for (compared, changes) in BOTH.into_iter().zip([28, 227]) {
            let mut both = shadow(compared)?;
            both.scan_is_over()?;
            for i in 0..changes {
                assert!(!both.is_loose(), "{i} changes");
                both.put(&new(i), file(7))?;
            }
            assert!(both.is_loose(), "after a 256th of 7,038 or a 32nd of 7,237");
            assert!(!both.pack_some(4)?, "it has 15 blocks or more");
            both.put(&new(changes), file(7))?;
            assert!(both.is_loose(), "it is not done");
            let mut steps = 1;
            while both.is_loose() {
                both.pack_some(4)?;
                steps += 1;
            }
            let counts = both.counts();
            assert_eq!((counts.packed, counts.amid), (steps, 1));
            assert_eq!(both.difference(), None);

            fault::with(Fault::PackingDropsOddName, || both.pack_some(99))?;
            let said = both.difference().ok_or("no difference")?;
            assert!(said.starts_with("packing"), "{said}");

            let mut both = shadow(compared)?;
            both.blocks = crate::blocks::tests::with_wrong_depth();
            both.scan_is_over()?;
            assert!(both.difference().is_some());
        }
        Ok(())
    }

    /// Damage far from the change: seen at once where everything is compared; else at once if
    /// the number of entries is another, and if not when all is compared at the end.
    #[test]
    fn damage_elsewhere_is_seen_at_the_end_at_the_latest() -> Result {
        let far = Path::new("folder 0009").join("File 00650.txt");
        let new = Path::new("folder 0000").join("new");
        for compared in BOTH {
            let mut both = shadow(compared)?;
            both.blocks.put(&far, file(99_999))?;
            both.put(&new, file(7))?;
            let is_seen = both.difference().is_some();
            assert_eq!(is_seen, compared == Compared::Everything);
            assert_eq!(both.compare_everything(), None);
            let said = both.difference().ok_or("no difference")?;
            assert!(said.contains("File 00650.txt"), "{said}");

            let mut both = shadow(compared)?;
            both.blocks.remove(&far);
            both.put(&new, file(7))?;
            assert!(both.difference().is_some(), "{compared:?}");
        }
        Ok(())
    }
}
