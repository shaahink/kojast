//! The one door to the entries of a root. The engine, the walk and the saved file know
//! [`Index`] and not what holds the entries: the compact index ([`Blocks`]). It can hold a
//! sorted map instead ([`Map`]), which the tests compare with, and run the live rules over
//! either. In shadow mode it holds both and compares them (`shadow.rs`).

mod map;
#[cfg(any(test, feature = "shadow-mode"))]
pub(crate) mod shadow;
#[cfg(test)]
mod tests;
mod tidy;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

pub(crate) use map::{Map, row};

#[cfg(any(test, feature = "shadow-mode"))]
pub use shadow::{Compared, Counts, Shadow};

use crate::{Blocks, Entry, Row, Stop, Stopped, Threads, Wanted, blocks};

/// Every entry of one root, by its path relative to it. The root is not an entry. Each
/// entry is in the root or in a folder that is an entry.
#[derive(Default)]
pub struct Index(Held);

enum Held {
    Map(Map),
    Blocks(Blocks),
    #[cfg(any(test, feature = "shadow-mode"))]
    Both(Box<Shadow>),
}

impl Default for Held {
    fn default() -> Self {
        Held::Blocks(Blocks::default())
    }
}

impl From<Blocks> for Index {
    fn from(blocks: Blocks) -> Self {
        Index(Held::Blocks(blocks))
    }
}

/// An entry that the index cannot hold, or would show at a wrong path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Misfit {
    /// The folder it is in is not known, is no folder, or cannot be one.
    NoFolder(PathBuf),
    /// Two rows have this path.
    Twice(PathBuf),
    /// Its name has more bytes than a block, or it is in more than 65,535 folders. The map
    /// has no such limits.
    TooLong(PathBuf),
}

impl fmt::Display for Misfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Misfit::NoFolder(path) => write!(f, "{path:?} is not in a folder that is known"),
            Misfit::Twice(path) => write!(f, "{path:?} is listed twice"),
            Misfit::TooLong(path) => write!(f, "{path:?} is too long for the index"),
        }
    }
}

impl std::error::Error for Misfit {}

impl Index {
    /// From rows in any order. An error if one comes twice or without its folder, or if its
    /// name is longer than the index can hold.
    pub fn from_rows(rows: Vec<Row>) -> Result<Self, Misfit> {
        Ok(Blocks::from_rows(rows)?.into())
    }

    /// The same, held by the map: for tests and timings, which compare with it.
    pub fn from_rows_in_a_map(rows: Vec<Row>) -> Result<Self, Misfit> {
        Ok(Index(Held::Map(Map::from_rows(rows)?)))
    }

    /// The entries as they are now. A copy of the list of blocks, which are shared, costs next
    /// to nothing; one of a map is a second map. In shadow mode it is of the blocks alone.
    pub fn snapshot(&self) -> Self {
        Index(match &self.0 {
            Held::Map(map) => Held::Map(map.clone()),
            Held::Blocks(blocks) => Held::Blocks(blocks.clone()),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => Held::Blocks(both.blocks().clone()),
        })
    }

    /// Every entry, in path order.
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        let rows: Box<dyn Iterator<Item = Row>> = match &self.0 {
            Held::Map(map) => Box::new(map.rows()),
            Held::Blocks(blocks) => Box::new(blocks.rows()),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => Box::new(both.map().rows()),
        };
        rows
    }

    /// How many entries there are.
    #[expect(clippy::len_without_is_empty, reason = "nobody asks")]
    pub fn len(&self) -> usize {
        match &self.0 {
            Held::Map(map) => map.len(),
            Held::Blocks(blocks) => blocks.len(),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.map().len(),
        }
    }

    /// What is known of `path`.
    pub(crate) fn get(&self, path: &Path) -> Option<Entry> {
        match &self.0 {
            Held::Map(map) => map.get(path),
            Held::Blocks(blocks) => blocks.get(path),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.get(path),
        }
    }

    /// Puts in or replaces one entry, and gives what was there. All below a folder goes if
    /// it is one no more. An error, and nothing changed, if a new entry has no folder.
    pub(crate) fn put(&mut self, path: &Path, entry: Entry) -> Result<Option<Entry>, Misfit> {
        match &mut self.0 {
            Held::Map(map) => map.put(path, entry),
            Held::Blocks(blocks) => blocks.put(path, entry),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.put(path, entry),
        }
    }

    /// Removes the entry at `path` and everything below it. The root's path removes all.
    pub(crate) fn remove(&mut self, path: &Path) {
        match &mut self.0 {
            Held::Map(map) => map.remove(path),
            Held::Blocks(blocks) => blocks.remove(path),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.remove(path),
        }
    }

    /// Removes everything below `folder`, which stays. Gives the names directly in it that
    /// had an entry, in order; what was below those went with them.
    pub(crate) fn clear_below(&mut self, folder: &Path) -> Vec<OsString> {
        match &mut self.0 {
            Held::Map(map) => map.clear_below(folder),
            Held::Blocks(blocks) => blocks.clear_below(folder),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.clear_below(folder),
        }
    }

    /// Makes the names directly in `folder` those of its listing. Two sets of names stay as
    /// they are known, or unknown: those that later events have `touched`, and those whose
    /// details `failed`, of which the listing says only that they are there. A folder that
    /// stays keeps what is known below it.
    ///
    /// Gives every name that had an entry and has none now, and every one that was a folder
    /// and is none now, in order. After an error nothing is changed.
    pub(crate) fn set_children(
        &mut self,
        folder: &Path,
        listed: &BTreeMap<OsString, Entry>,
        touched: &BTreeSet<OsString>,
        failed: &BTreeSet<OsString>,
    ) -> Result<Vec<OsString>, Misfit> {
        match &mut self.0 {
            Held::Map(map) => map.set_children(folder, listed, touched, failed),
            Held::Blocks(blocks) => blocks.set_children(folder, listed, touched, failed),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.set_children(folder, listed, touched, failed),
        }
    }

    /// Whether anything is known below `folder`.
    pub(crate) fn has_below(&self, folder: &Path) -> bool {
        match &self.0 {
            Held::Map(map) => map.has_below(folder),
            Held::Blocks(blocks) => blocks.has_below(folder),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.has_below(folder),
        }
    }

    /// Finds every entry whose name has all the words, counts them, and keeps the first in
    /// the order asked for. Matches that the view hides are counted apart.
    pub fn search(
        &self,
        what: &Wanted,
        threads: &impl Threads,
        stop: &Stop,
    ) -> Result<Hits<'_>, Stopped> {
        Ok(Hits(match &self.0 {
            Held::Map(map) => Found::Map(map.search(what, stop)?), // It has no shares.
            Held::Blocks(blocks) => Found::Blocks(blocks.search(what, threads, stop)?),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => Found::Map(both.search(what, threads, stop)?),
        }))
    }

    /// To be called when the first scan is over: the blocks check the depths of all entries and
    /// count changes from now on, see [`is_loose`](Index::is_loose).
    pub fn scan_is_over(&mut self) -> Result<(), Misfit> {
        match &mut self.0 {
            Held::Map(_) => Ok(()),
            Held::Blocks(blocks) => blocks.scan_is_over(),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.scan_is_over(),
        }
    }

    /// Whether it is time to pack, or packing has begun and is not done. A map never is. Not to
    /// be asked for every change of many: it looks at every block.
    pub fn is_loose(&self) -> bool {
        match &self.0 {
            Held::Map(_) => false,
            Held::Blocks(blocks) => blocks.is_loose(),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.is_loose(),
        }
    }

    /// Packs so many blocks, going on where the last call stopped. True when nothing is left.
    pub fn pack_some(&mut self, blocks: usize) -> Result<bool, Misfit> {
        match &mut self.0 {
            Held::Map(_) => Ok(true),
            Held::Blocks(held) => held.pack_some(blocks),
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.pack_some(blocks),
        }
    }

    /// How many blocks there are, and the bytes they hold with their spare room. A map has none.
    #[cfg(feature = "counts")]
    pub fn held(&self) -> (usize, usize) {
        let blocks = match &self.0 {
            Held::Map(_) => return (0, 0),
            Held::Blocks(blocks) => blocks,
            #[cfg(any(test, feature = "shadow-mode"))]
            Held::Both(both) => both.blocks(),
        };
        (blocks.block_count(), blocks.bytes())
    }

    /// An empty index held by the map and by the blocks, which are compared after each change
    /// and for each answer. What it gives is what the map gives.
    #[cfg(any(test, feature = "shadow-mode"))]
    pub fn in_shadow(compared: Compared) -> Self {
        Index(Held::Both(Box::new(Shadow::new(compared))))
    }

    /// What the comparison has come to, if it is made.
    #[cfg(any(test, feature = "shadow-mode"))]
    pub fn shadow(&self) -> Option<&Shadow> {
        match &self.0 {
            Held::Both(both) => Some(both),
            Held::Map(_) | Held::Blocks(_) => None,
        }
    }
}

/// What a search found. It borrows the index that was searched, and builds a row when it
/// is taken.
pub struct Hits<'a>(Found<'a>);

enum Found<'a> {
    Map(map::Hits<'a>),
    Blocks(blocks::search::Hits<'a>),
}

impl Hits<'_> {
    /// How many entries match and are not hidden by the view.
    pub fn total(&self) -> usize {
        match &self.0 {
            Found::Map(hits) => hits.total,
            Found::Blocks(hits) => hits.total(),
        }
    }

    /// How many more match and are hidden by the view.
    pub fn hidden(&self) -> usize {
        match &self.0 {
            Found::Map(hits) => hits.hidden,
            Found::Blocks(hits) => hits.hidden(),
        }
    }

    /// Makes the order of the rows, if the first row would, and asks `stop` meanwhile. The map
    /// has it from the start.
    pub fn put_in_order(&self, stop: &dyn Fn() -> bool) -> Result<(), Stopped> {
        match &self.0 {
            Found::Map(_) => Ok(()),
            Found::Blocks(hits) => hits.put_in_order(stop),
        }
    }

    /// The first matches in the order asked for, no more than the limit.
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        let rows: Box<dyn Iterator<Item = Row>> = match &self.0 {
            Found::Map(hits) => Box::new(hits.rows.iter().copied().map(row)),
            Found::Blocks(hits) => Box::new(hits.rows()),
        };
        rows
    }
}
