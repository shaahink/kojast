//! The model: the product's own map with the product's own search. The changes are made
//! to it as `live.rs` makes them (`put`, `remove` and `reconcile` there are private, so
//! their few lines are repeated here).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;
use std::path::{Path, PathBuf};

use kojast::{Entry, Index, Kind, Query, Sort, View};

use crate::ask::{Answer, Ask, Row};
use crate::change::Change;

pub struct Model(pub Index);

pub fn bytes(path: &Path) -> &[u8] {
    path.as_os_str().as_encoded_bytes()
}

/// The path with these bytes. On Windows they are WTF-8: UTF-8, and for a surrogate
/// without its partner the three bytes that UTF-8 has no meaning for.
pub fn to_path(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    return PathBuf::from(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(bytes));
    #[cfg(windows)]
    {
        let mut units = Vec::new();
        let mut rest = bytes;
        loop {
            match std::str::from_utf8(rest) {
                Ok(text) => {
                    units.extend(text.encode_utf16());
                    let text =
                        <std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(
                            &units,
                        );
                    return PathBuf::from(text);
                }
                Err(e) => {
                    let (text, odd) = rest.split_at(e.valid_up_to());
                    units.extend(String::from_utf8_lossy(text).encode_utf16());
                    units.push(0xD000 | u16::from(odd[1] & 0x3F) << 6 | u16::from(odd[2] & 0x3F));
                    rest = &odd[3..];
                }
            }
        }
    }
}

impl Model {
    pub fn empty() -> Self {
        Model(Index {
            root: PathBuf::new(),
            taken_at: 0,
            refused: Vec::new(),
            failed: Vec::new(),
            entries: BTreeMap::new(),
        })
    }

    pub fn apply(&mut self, change: &Change) {
        match change {
            Change::Put(path, entry) => self.put(to_path(path), *entry),
            Change::Remove(path) => self.remove(&to_path(path)),
            Change::Rename(from, to) => {
                let (from, to) = (to_path(from), to_path(to));
                self.remove(&to);
                for path in below(&self.0.entries, &from) {
                    let entry = self.0.entries.remove(&path).expect("just found");
                    let rest = path.strip_prefix(&from).expect("it is below");
                    let new = if rest.as_os_str().is_empty() {
                        to.clone()
                    } else {
                        to.join(rest)
                    };
                    self.0.entries.insert(new, entry);
                }
            }
            Change::ListAgain(folder, names) => {
                let folder = to_path(folder);
                for path in below(&self.0.entries, &folder) {
                    let name = path.file_name().map(|name| name.as_encoded_bytes());
                    let is_listed = names.iter().any(|(listed, _)| Some(&listed[..]) == name);
                    if path.parent() == Some(&folder) && !is_listed {
                        self.remove(&path);
                    }
                }
                for (name, entry) in names {
                    self.put(folder.join(to_path(name)), *entry);
                }
            }
        }
    }

    /// Makes the names directly in `folder` these, as `reconcile` in `live.rs` does it.
    pub fn reconcile(&mut self, folder: &[u8], names: &[(Vec<u8>, Entry)]) {
        let folder = to_path(folder);
        let listed: BTreeSet<&[u8]> = names.iter().map(|(name, _)| &name[..]).collect();
        for path in below(&self.0.entries, &folder) {
            let name = path.file_name().map(|name| name.as_encoded_bytes());
            let is_listed = name.is_some_and(|name| listed.contains(name));
            if path.parent() == Some(&folder) && !is_listed {
                self.remove(&path);
            }
        }
        for (name, entry) in names {
            self.put(folder.join(to_path(name)), *entry);
        }
    }

    pub fn put(&mut self, path: PathBuf, entry: Entry) {
        let was_folder = self.0.entries.get(&path).map(|e| e.kind) == Some(Kind::Folder);
        if entry.kind != Kind::Folder && was_folder {
            self.remove(&path);
        }
        // As `live.rs`: the key is a copy, with no room left over.
        self.0.entries.insert(path.as_path().to_path_buf(), entry);
    }

    pub fn remove(&mut self, path: &Path) {
        for path in below(&self.0.entries, path) {
            self.0.entries.remove(&path);
        }
    }

    pub fn answer(&self, ask: &Ask) -> Answer {
        let row = |(path, entry): (&Path, &Entry)| Row {
            path: bytes(path).to_vec(),
            entry: *entry,
        };
        // The product has no question for one folder, but `live.rs` asks itself this one.
        if !ask.below.is_empty() && ask.text.is_empty() && !ask.by_size {
            let folder = to_path(&ask.below);
            let after = (Bound::Excluded(&*folder), Bound::Unbounded);
            let mut all = self.0.entries.range::<Path, _>(after);
            let mut all = all
                .by_ref()
                .take_while(|(path, _)| path.starts_with(&folder));
            let rows: Vec<Row> = all
                .by_ref()
                .take(ask.most())
                .map(|(path, entry)| row((path, entry)))
                .collect();
            return Answer {
                total: rows.len() + all.count(),
                rows,
            };
        }
        let sort = if ask.by_size { Sort::Size } else { Sort::Path };
        let is_all = !ask.below.is_empty();
        let limit = if is_all { 0 } else { ask.limit };
        let query = Query {
            text: &ask.text,
            sort,
            limit,
            view: View::All,
            // The model has no refused folders; how many would be named does not matter.
            problems: 0,
        };
        let answer = kojast::search(&self.0, &query, 0);
        let mut rows: Vec<Row> = answer
            .results
            .iter()
            .map(|f| row((f.path, f.entry)))
            .collect();
        let mut total = answer.total;
        if is_all {
            rows.retain(|row| crate::path::is_below(&row.path, &ask.below));
            total = rows.len();
            rows.truncate(ask.most());
        }
        Answer { total, rows }
    }

    /// Bytes per the structure of the map: 11 entries to a node, about 3/4 full, and each
    /// path an allocation of its own.
    pub fn bytes(&self) -> usize {
        let entry = (size_of::<PathBuf>() + size_of::<Entry>()) * 4 / 3;
        let paths: usize = self.0.entries.keys().map(|path| path.capacity()).sum();
        self.0.entries.len() * entry + paths
    }

    /// The first 100 of all entries by size, sorting only what is needed: a fairer rival
    /// for "the 100 largest" than the product's sort of every match.
    pub fn largest_without_full_sort(&self) -> usize {
        let mut all: Vec<_> = self
            .0
            .entries
            .iter()
            .map(|(path, e)| (Reverse(e.size), path))
            .collect();
        all.select_nth_unstable(99.min(self.0.entries.len() - 1));
        all.truncate(100);
        all.sort_unstable();
        all.len()
    }
}

/// `path` and everything below it, as `below` in `live.rs`.
fn below(entries: &BTreeMap<PathBuf, Entry>, path: &Path) -> Vec<PathBuf> {
    entries
        .range::<Path, _>((Bound::Included(path), Bound::Unbounded))
        .map(|(key, _)| key)
        .take_while(|key| key.starts_with(path))
        .cloned()
        .collect()
}
