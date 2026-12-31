//! Variant "delta": the design of `reports/Design proposal 2026-12-28.md`, section 7.
//! A base that never changes (here the same blocks, full), a bit for each base entry that
//! is gone, and a small sorted map of what is new. A merge writes a whole new base from
//! both.
//!
//! The map holds full paths. It cannot be blocks like the base: a block needs the folders
//! above an entry to be beside it, and those are in the base.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::ops::Bound;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use kojast::{Entry, Kind};
use rayon::prelude::*;

use crate::ask::{Answer, Ask, Row, Text};
use crate::block::{Block, Columns};
use crate::blocks::{Blocks, Dead};
use crate::change::Change;
use crate::path::{self, SEP};

/// A path with 0 for the separator, so that the order of its bytes is path order. No name
/// has a 0 in it.
type Key = Box<[u8]>;

fn key(path: &[u8]) -> Key {
    path.iter().map(|&b| if b == SEP { 0 } else { b }).collect()
}

fn unkey(key: &[u8]) -> Vec<u8> {
    key.iter().map(|&b| if b == 0 { SEP } else { b }).collect()
}

/// The keys below a folder.
fn below(folder: &[u8]) -> (Bound<Key>, Bound<Key>) {
    if folder.is_empty() {
        return (Bound::Unbounded, Bound::Unbounded);
    }
    let end = |last: u8| [&key(folder)[..], &[last]].concat().into_boxed_slice();
    (Bound::Included(end(0)), Bound::Excluded(end(1)))
}

pub struct Delta {
    base: Arc<Blocks>,
    dead: Dead,
    added: BTreeMap<Key, Entry>,
    merge: Option<Merge>,
}

struct Merge {
    thread: JoinHandle<Blocks>,
    /// Every change since the merge began, to be made again on the new base.
    since: Vec<Change>,
}

impl Delta {
    pub fn new(base: Blocks) -> Self {
        let dead = Dead::none_of(&base);
        Delta {
            base: Arc::new(base),
            dead,
            added: BTreeMap::new(),
            merge: None,
        }
    }

    pub fn apply(&mut self, change: &Change) {
        if let Some(merge) = &mut self.merge {
            merge.since.push(change.clone());
        }
        match change {
            Change::Put(path, entry) => self.put(path, *entry),
            Change::Remove(path) => self.remove(path),
            Change::Rename(from, to) => self.rename(from, to),
            Change::ListAgain(folder, names) => self.list_again(folder, names),
        }
    }

    fn put(&mut self, path: &[u8], entry: Entry) {
        if entry.kind != Kind::Folder {
            // As the product does: a file in the place of a folder ends what was below it.
            self.remove(path);
        } else if let Ok(place) = self.base.find(path) {
            // What is below stays, and still takes its path from the dead entry.
            self.dead.mark(&self.base, place, (place.0, place.1 + 1));
        }
        self.added.insert(key(path), entry);
    }

    fn remove(&mut self, path: &[u8]) {
        if let Ok(place) = self.base.find(path) {
            self.dead.mark(&self.base, place, self.base.end_of(place));
        }
        if self
            .added
            .remove(&key(path))
            .is_none_or(|entry| entry.kind == Kind::Folder)
        {
            let below: Vec<Key> = self
                .added
                .range(below(path))
                .map(|(key, _)| key.clone())
                .collect();
            for key in below {
                self.added.remove(&key);
            }
        }
    }

    /// Every entry moved goes into the map, one by one.
    fn rename(&mut self, from: &[u8], to: &[u8]) {
        let all = Ask {
            below: from.to_vec(),
            limit: 0,
            ..Ask::text("")
        };
        let mut moved = self.answer(&all).rows;
        let itself = self.added.get(&key(from)).copied();
        let itself = itself.or_else(|| {
            let place = self.base.find(from).ok()?;
            Some(self.base.row(place).entry)
        });
        let Some(entry) = itself else {
            return;
        };
        moved.push(Row {
            path: from.to_vec(),
            entry,
        });
        self.remove(from);
        self.remove(to);
        for Row { path, entry } in moved {
            let path = [to, &path[from.len()..]].concat();
            self.added.insert(key(&path), entry);
        }
    }

    fn list_again(&mut self, folder: &[u8], names: &[(Vec<u8>, Entry)]) {
        let all = Ask {
            below: folder.to_vec(),
            limit: 0,
            ..Ask::text("")
        };
        let depth = path::depth(&path::join(folder, b"x"));
        for row in self.answer(&all).rows {
            let is_listed = || names.iter().any(|(name, _)| name == path::name(&row.path));
            if path::depth(&row.path) == depth && !is_listed() {
                self.remove(&row.path);
            }
        }
        for (name, entry) in names {
            self.put(&path::join(folder, name), *entry);
        }
    }

    pub fn answer(&self, ask: &Ask) -> Answer {
        // First what is in the base, then the map, then the two put together.
        let (in_base, hits) = self.base.search(ask, &self.dead);
        let text = Text::new(&ask.text);
        let new: Vec<(&Key, &Entry)> = self.added.range(below(&ask.below)).collect();
        let is_match = |(key, _): &(&Key, &Entry)| {
            text.is_empty() || {
                let name = key.rsplit(|&b| b == 0).next().unwrap_or(key);
                text.is_in(name)
            }
        };
        let mut new: Vec<_> = new.into_par_iter().filter(is_match).collect();
        let total = in_base + new.len();
        if ask.by_size {
            new.sort_by_key(|(_, entry)| Reverse(entry.size)); // Stable: ties in path order.
        }
        new.truncate(ask.most());
        let mut rows: Vec<Row> = hits
            .iter()
            .map(|(_, Reverse(place))| self.base.row(*place))
            .collect();
        rows.extend(new.iter().map(|(key, entry)| Row {
            path: unkey(key),
            entry: **entry,
        }));
        rows.sort_by(|a, b| {
            let by_size = b.entry.size.cmp(&a.entry.size);
            let by_path = path::compare(&a.path, &b.path);
            if ask.by_size {
                by_size.then(by_path)
            } else {
                by_path
            }
        });
        rows.truncate(ask.most());
        Answer { total, rows }
    }

    /// Starts to write a new base in another thread. It works on a copy of the map, and
    /// making that copy holds up the caller.
    pub fn begin_merge(&mut self, max: usize) {
        if self.merge.is_none() {
            let (base, dead, added) = (self.base.clone(), self.dead.clone(), self.added.clone());
            let thread = thread::spawn(move || merged(&base, &dead, added, max));
            self.merge = Some(Merge {
                thread,
                since: Vec::new(),
            });
        }
    }

    pub fn is_merge_ready(&self) -> bool {
        self.merge
            .as_ref()
            .is_some_and(|merge| merge.thread.is_finished())
    }

    /// Waits for the new base, takes it and makes the later changes again. Returns how
    /// many those were.
    pub fn finish_merge(&mut self) -> usize {
        let Some(merge) = self.merge.take() else {
            return 0;
        };
        *self = Delta::new(merge.thread.join().expect("the merge does not panic"));
        for change in &merge.since {
            self.apply(change);
        }
        merge.since.len()
    }

    pub fn bytes(&self) -> usize {
        // A node of the map has room for 11 entries and is about 3/4 full; the paths are
        // their own allocations.
        let entry = (size_of::<Key>() + size_of::<Entry>()) * 4 / 3;
        let paths: usize = self.added.keys().map(|key| key.len()).sum();
        self.base.bytes() + self.dead.bytes() + self.added.len() * entry + paths
    }
}

fn merged(base: &Blocks, dead: &Dead, added: BTreeMap<Key, Entry>, max: usize) -> Blocks {
    let mut new = Blocks::new(max);
    let mut open = Block::default();
    let mut added = added
        .into_iter()
        .map(|(key, entry)| (unkey(&key), entry))
        .peekable();
    for (i, block) in base.list.iter().enumerate() {
        block.each_path(|at, path| {
            if dead.is_dead((i, at)) {
                return;
            }
            while let Some((path, entry)) =
                added.next_if(|(new, _)| path::compare(new, path).is_lt())
            {
                new.push(&mut open, &path, entry);
            }
            new.push(&mut open, path, block.entry(at));
        });
    }
    for (path, entry) in added {
        new.push(&mut open, &path, entry);
    }
    new.finish(open);
    new
}
