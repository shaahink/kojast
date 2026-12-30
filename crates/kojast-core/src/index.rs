//! The one door to the entries of a root. The engine, the walk and the saved file know
//! [`Index`] and not what holds the entries: today a sorted map ([`Map`]). The compact index
//! (`blocks.rs`) has the same functions, and the tests run the live rules over either.

mod map;
#[cfg(test)]
mod tests;
mod tidy;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

pub(crate) use map::{Map, row};

#[cfg(test)]
use crate::Blocks;
use crate::{Entry, Row, Stop, Stopped, Threads, Wanted};

/// Every entry of one root, by its path relative to it. The root is not an entry. Each
/// entry is in the root or in a folder that is an entry.
#[derive(Default)]
pub struct Index(Held);

enum Held {
    Map(Map),
    /// So that a test can run what stands above this door over the blocks.
    #[cfg(test)]
    Blocks(Blocks),
}

impl Default for Held {
    fn default() -> Self {
        Held::Map(Map::default())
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
    /// From rows in any order. An error if one comes twice or without its folder.
    pub fn from_rows(rows: Vec<Row>) -> Result<Self, Misfit> {
        Ok(Index(Held::Map(Map::from_rows(rows)?)))
    }

    /// Every entry, in path order.
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        let rows: Box<dyn Iterator<Item = Row>> = match &self.0 {
            Held::Map(map) => Box::new(map.rows()),
            #[cfg(test)]
            Held::Blocks(blocks) => Box::new(blocks.rows()),
        };
        rows
    }

    /// How many entries there are.
    #[expect(clippy::len_without_is_empty, reason = "nobody asks")]
    pub fn len(&self) -> usize {
        match &self.0 {
            Held::Map(map) => map.len(),
            #[cfg(test)]
            Held::Blocks(blocks) => blocks.len(),
        }
    }

    /// What is known of `path`.
    pub(crate) fn get(&self, path: &Path) -> Option<Entry> {
        match &self.0 {
            Held::Map(map) => map.get(path),
            #[cfg(test)]
            Held::Blocks(blocks) => blocks.get(path),
        }
    }

    /// Puts in or replaces one entry, and gives what was there. All below a folder goes if
    /// it is one no more. An error, and nothing changed, if a new entry has no folder.
    pub(crate) fn put(&mut self, path: &Path, entry: Entry) -> Result<Option<Entry>, Misfit> {
        match &mut self.0 {
            Held::Map(map) => map.put(path, entry),
            #[cfg(test)]
            Held::Blocks(blocks) => blocks.put(path, entry),
        }
    }

    /// Removes the entry at `path` and everything below it. The root's path removes all.
    pub(crate) fn remove(&mut self, path: &Path) {
        match &mut self.0 {
            Held::Map(map) => map.remove(path),
            #[cfg(test)]
            Held::Blocks(blocks) => blocks.remove(path),
        }
    }

    /// Removes everything below `folder`, which stays. Gives the names directly in it that
    /// had an entry, in order; what was below those went with them.
    pub(crate) fn clear_below(&mut self, folder: &Path) -> Vec<OsString> {
        match &mut self.0 {
            Held::Map(map) => map.clear_below(folder),
            #[cfg(test)]
            Held::Blocks(blocks) => blocks.clear_below(folder),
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
            #[cfg(test)]
            Held::Blocks(blocks) => blocks.set_children(folder, listed, touched, failed),
        }
    }

    /// Whether anything is known below `folder`.
    pub(crate) fn has_below(&self, folder: &Path) -> bool {
        match &self.0 {
            Held::Map(map) => map.has_below(folder),
            #[cfg(test)]
            Held::Blocks(blocks) => blocks.has_below(folder),
        }
    }

    /// Finds every entry whose name has all the words, counts them, and keeps the first in
    /// the order asked for. Matches that the view hides are counted apart.
    #[cfg_attr(not(test), expect(unused_variables, reason = "the map has no shares"))]
    pub fn search(
        &self,
        what: &Wanted,
        threads: &impl Threads,
        stop: &Stop,
    ) -> Result<Hits<'_>, Stopped> {
        Ok(Hits(match &self.0 {
            Held::Map(map) => Found::Map(map.search(what, stop)?),
            #[cfg(test)]
            Held::Blocks(blocks) => Found::Blocks(blocks.search(what, threads, stop)?),
        }))
    }
}

/// What a search found. It borrows the index that was searched, and builds a row when it
/// is taken.
pub struct Hits<'a>(Found<'a>);

enum Found<'a> {
    Map(map::Hits<'a>),
    #[cfg(test)]
    Blocks(crate::blocks::search::Hits<'a>),
}

impl Hits<'_> {
    /// How many entries match and are not hidden by the view.
    pub fn total(&self) -> usize {
        match &self.0 {
            Found::Map(hits) => hits.total,
            #[cfg(test)]
            Found::Blocks(hits) => hits.total(),
        }
    }

    /// How many more match and are hidden by the view.
    pub fn hidden(&self) -> usize {
        match &self.0 {
            Found::Map(hits) => hits.hidden,
            #[cfg(test)]
            Found::Blocks(hits) => hits.hidden(),
        }
    }

    /// The first matches in the order asked for, no more than the limit.
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        let rows: Box<dyn Iterator<Item = Row>> = match &self.0 {
            Found::Map(hits) => Box::new(hits.rows.iter().copied().map(row)),
            #[cfg(test)]
            Found::Blocks(hits) => Box::new(hits.rows()),
        };
        rows
    }
}
