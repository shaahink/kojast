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
            Arc::make_mut(&mut self.0).insert(path, why);
        }
    }

    /// Says nothing of `path` any more.
    pub fn remove(&mut self, path: &Path) {
        if self.0.contains_key(path) {
            Arc::make_mut(&mut self.0).remove(path);
        }
    }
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
}
