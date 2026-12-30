//! Paths and what is wrong with each, for the lists that every answer needs.

use std::collections::BTreeMap;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A sorted map that is shared by its clones. The first change after a clone copies it, and
/// one that changes nothing does not (`docs/decisions.md`, K83): with few watches on Linux
/// it can have a hundred thousand paths.
#[derive(Clone, Debug, Default)]
pub struct ProblemsByPath(Arc<BTreeMap<PathBuf, String>>);

impl Deref for ProblemsByPath {
    type Target = BTreeMap<PathBuf, String>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl ProblemsByPath {
    /// Says `why` of `path`, in place of what was said.
    pub fn insert(&mut self, path: PathBuf, why: String) {
        if self.0.get(&path) != Some(&why) {
            count_copies(if Arc::get_mut(&mut self.0).is_some() {
                0
            } else {
                self.0.len()
            });
            Arc::make_mut(&mut self.0).insert(path, why);
        }
    }

    /// Says nothing of `path` any more.
    pub fn remove(&mut self, path: &Path) {
        if self.0.contains_key(path) {
            count_copies(if Arc::get_mut(&mut self.0).is_some() {
                0
            } else {
                self.0.len()
            });
            Arc::make_mut(&mut self.0).remove(path);
        }
    }
}

/// Called with how many paths are copied for a change. A test counts them.
fn count_copies(_count: usize) {
    #[cfg(test)]
    COPIES.with(|copies| copies.set(copies.get() + _count));
}

#[cfg(test)]
thread_local! {
    static COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clone_stands_still_and_only_a_change_copies() {
        let mut problems = ProblemsByPath::default();
        problems.insert("a".into(), "no".into());
        let then = problems.clone();
        problems.insert("a".into(), "no".into());
        problems.remove("b".as_ref());
        assert!(Arc::ptr_eq(&then.0, &problems.0));
        problems.insert("b".into(), "no".into());
        problems.remove("a".as_ref());
        assert!(then.keys().eq([Path::new("a")]));
        assert!(problems.keys().eq([Path::new("b")]));
    }

    /// As the engine does it: a snapshot is held, and the next change comes. With a copy of the
    /// list for each, the scan of a disk with 200,000 unwatched folders took minutes.
    #[test]
    fn a_change_after_a_snapshot_copies_as_little_of_a_long_list_as_of_a_short_one() {
        for count in [50_000, 100] {
            let mut problems = ProblemsByPath::default();
            let path = |n: usize| PathBuf::from(format!("d/{:05}", n * 7_919 % count));
            (0..count).for_each(|n| problems.insert(path(n), "no".into()));
            for n in 0..200 {
                let held = problems.clone();
                COPIES.with(|copies| copies.set(0));
                match n % 2 {
                    0 => problems.remove(&path(n / 2)),
                    _ => problems.insert(path(n / 2), "no".into()),
                }
                let copies = COPIES.with(std::cell::Cell::get);
                assert!((1..=60).contains(&copies), "{copies} of {count} are copied");
                assert_eq!(held.len().abs_diff(problems.len()), 1);
            }
        }
    }
}
