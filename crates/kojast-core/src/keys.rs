//! What is below a folder, in anything sorted by path.

use std::collections::BTreeMap;
use std::ops::Bound;
use std::path::{Path, PathBuf};

/// Something with paths for keys, in their order.
pub trait Sorted {
    /// The keys from `path` on.
    fn keys_from<'a>(&'a self, path: &Path) -> impl Iterator<Item = &'a PathBuf>;
}

impl<T> Sorted for BTreeMap<PathBuf, T> {
    fn keys_from<'a>(&'a self, path: &Path) -> impl Iterator<Item = &'a PathBuf> {
        let from = (Bound::Included(path), Bound::Unbounded);
        self.range::<Path, _>(from).map(|(key, _)| key)
    }
}

/// The keys at or below `path`. They are neighbours, because paths are ordered name
/// by name.
pub fn below(map: &impl Sorted, path: &Path) -> Vec<PathBuf> {
    map.keys_from(path)
        .take_while(|key| key.starts_with(path))
        .inspect(|_| count_visit())
        .cloned()
        .collect()
}

/// The keys one below `folder`. All below it are looked at and only these are copied: a
/// folder that is listed again by itself can have the whole index below it.
pub fn directly_in(map: &impl Sorted, folder: &Path) -> Vec<PathBuf> {
    map.keys_from(folder)
        .skip_while(|key| *key == folder)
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
