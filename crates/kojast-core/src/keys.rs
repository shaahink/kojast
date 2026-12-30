//! What is below a folder, in anything sorted by path.

use std::collections::BTreeMap;
use std::ops::Bound;
use std::path::{Path, PathBuf};

/// The keys at or below `path`. They are neighbours, because paths are ordered name
/// by name.
pub fn below<T>(map: &BTreeMap<PathBuf, T>, path: &Path) -> Vec<PathBuf> {
    map.range::<Path, _>((Bound::Included(path), Bound::Unbounded))
        .map(|(key, _)| key)
        .take_while(|key| key.starts_with(path))
        .inspect(|_| count_visit())
        .cloned()
        .collect()
}

/// The keys one below `folder`. All below it are looked at and only these are copied: a
/// folder that is listed again by itself can have the whole index below it.
pub fn directly_in<T>(map: &BTreeMap<PathBuf, T>, folder: &Path) -> Vec<PathBuf> {
    map.range::<Path, _>((Bound::Excluded(folder), Bound::Unbounded))
        .map(|(key, _)| key)
        .take_while(|key| key.starts_with(folder))
        .inspect(|_| count_visit())
        .filter(|key| key.parent() == Some(folder))
        .cloned()
        .collect()
}

/// Called for each key that is looked at to find what is below a folder. A test counts them.
fn count_visit() {
    #[cfg(test)]
    VISITS.with(|visits| visits.set(visits.get() + 1));
}

#[cfg(test)]
thread_local! {
    /// How often [`count_visit`] was called by this test: each has its own thread.
    pub static VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
