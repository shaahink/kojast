//! What the blocks are checked against: the product's own map with the product's own
//! search. `put`, `remove` and `reconcile` of `live.rs` are private and do more than change
//! the map, so the few lines of them that do are repeated here.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use crate::{Entry, Index, Kind, Query, Row, search};

/// The part of an answer that depends on the entries.
#[derive(Debug, PartialEq)]
pub struct Reply {
    pub total: usize,
    pub hidden: usize,
    pub rows: Vec<Row>,
}

pub struct Model(Index);

impl Model {
    pub fn new() -> Self {
        Model(Index {
            root: PathBuf::new(),
            taken_at: 0,
            refused: Vec::new(),
            failed: Vec::new(),
            entries: BTreeMap::new(),
        })
    }

    pub fn entries(&self) -> &BTreeMap<PathBuf, Entry> {
        &self.0.entries
    }

    pub fn put(&mut self, path: &Path, entry: Entry) -> Option<Entry> {
        let was = self.0.entries.get(path).copied();
        if entry.kind != Kind::Folder && was.is_some_and(|was| was.kind == Kind::Folder) {
            self.remove(path);
        }
        self.0.entries.insert(path.to_path_buf(), entry);
        was
    }

    pub fn remove(&mut self, path: &Path) {
        for path in self.below(path) {
            self.0.entries.remove(&path);
        }
    }

    pub fn clear_below(&mut self, folder: &Path) {
        for path in self.below(folder) {
            if path != folder {
                self.0.entries.remove(&path);
            }
        }
    }

    #[allow(dead_code, reason = "until step 5 of W25")]
    pub fn set_children(
        &mut self,
        folder: &Path,
        listed: &BTreeMap<OsString, Entry>,
        keep: &BTreeSet<OsString>,
    ) -> Vec<OsString> {
        let mut gone = Vec::new();
        for path in self.below(folder) {
            let Some(name) = path.file_name() else {
                continue;
            };
            if path.parent() != Some(folder) || keep.contains(name) {
                continue;
            }
            let was = self.0.entries.get(&path).map(|entry| entry.kind);
            let now = listed.get(name).map(|entry| entry.kind);
            if now.is_none() || was == Some(Kind::Folder) && now != was {
                gone.push(name.to_os_string());
            }
            if now.is_none() {
                self.remove(&path);
            }
        }
        for (name, entry) in listed {
            if !keep.contains(name) {
                self.put(&folder.join(name), *entry);
            }
        }
        gone
    }

    pub fn rows(&self) -> impl Iterator<Item = Row> + '_ {
        self.0.entries.iter().map(|(path, entry)| Row {
            path: path.clone(),
            entry: *entry,
        })
    }

    pub fn answer(&self, query: &Query) -> Reply {
        let answer = search(&self.0, query, 0);
        let row = |found: &crate::Found| Row {
            path: found.path.to_path_buf(),
            entry: *found.entry,
        };
        Reply {
            total: answer.total,
            hidden: answer.hidden,
            rows: answer.results.iter().map(row).collect(),
        }
    }

    /// `path` and everything below it, as `below` in `live.rs`.
    fn below(&self, path: &Path) -> Vec<PathBuf> {
        let from = (Bound::Included(path), Bound::Unbounded);
        let keys = self.0.entries.range::<Path, _>(from).map(|(key, _)| key);
        keys.take_while(|key| key.starts_with(path))
            .cloned()
            .collect()
    }
}
