//! Paths and what is wrong with each, for the lists that every answer needs.

use std::cmp::Ordering;
use std::mem::swap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::keys::Sorted;

/// A sorted map that costs nothing to clone. A change after that copies the nodes from the root
/// of the tree to its place, some twenty in a hundred thousand, and shares all others; one that
/// changes nothing copies nothing (`docs/decisions.md`, K83, K146). With few watches on Linux
/// it can have a hundred thousand paths, and a snapshot is taken every 20 ms while they come.
#[derive(Clone, Default)]
pub struct ProblemsByPath {
    top: Tree,
    len: usize,
}

type Tree = Option<Arc<Node>>;

/// Of an AVL tree: the heights of the two sides differ by one at the most, whatever the order
/// in which the paths come, so no way down is long.
#[derive(Clone)]
struct Node {
    /// Shared, so that a copy of the node copies no text.
    problem: Arc<(PathBuf, String)>,
    before: Tree,
    after: Tree,
    height: usize,
}

impl ProblemsByPath {
    /// How many paths there are.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether anything is said of `path`.
    pub fn contains_key(&self, path: &Path) -> bool {
        self.get(path).is_some()
    }

    /// What is said of `path`.
    pub fn get(&self, path: &Path) -> Option<&String> {
        let mut tree = &self.top;
        while let Some(node) = tree {
            tree = match path.cmp(&node.problem.0) {
                Ordering::Less => &node.before,
                Ordering::Equal => return Some(&node.problem.1),
                Ordering::Greater => &node.after,
            };
        }
        None
    }

    /// Each path with what is said of it, in the order of the paths.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&PathBuf, &String)> {
        let mut problems = Problems::default();
        problems.go_down(&self.top);
        problems.left = self.len;
        problems
    }

    /// The paths, in their order.
    pub fn keys(&self) -> impl Iterator<Item = &PathBuf> {
        self.iter().map(|(path, _)| path)
    }

    /// Says `why` of `path`, in place of what was said.
    pub fn insert(&mut self, path: PathBuf, why: String) {
        let said = self.get(&path);
        if said != Some(&why) {
            self.len += usize::from(said.is_none());
            put(&mut self.top, Arc::new((path, why)));
        }
    }

    /// Says nothing of `path` any more.
    pub fn remove(&mut self, path: &Path) {
        if self.contains_key(path) {
            self.len -= 1;
            take(&mut self.top, path);
        }
    }
}

impl std::fmt::Debug for ProblemsByPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map().entries(self.iter()).finish()
    }
}

impl Sorted for ProblemsByPath {
    fn keys_from<'a>(&'a self, path: &Path) -> impl Iterator<Item = &'a PathBuf> {
        let mut problems = Problems::default();
        let mut tree = &self.top;
        while let Some(node) = tree {
            tree = match node.problem.0.as_path() < path {
                true => &node.after,
                false => {
                    problems.waiting.push(node);
                    &node.before
                }
            };
        }
        problems.map(|(path, _)| path)
    }
}

/// Those still to come: each of `waiting`, and all after it in its part of the tree.
#[derive(Default)]
struct Problems<'a> {
    waiting: Vec<&'a Node>,
    /// How many, if that is known.
    left: usize,
}

impl<'a> Problems<'a> {
    fn go_down(&mut self, mut tree: &'a Tree) {
        while let Some(node) = tree {
            self.waiting.push(node);
            tree = &node.before;
        }
    }
}

impl<'a> Iterator for Problems<'a> {
    type Item = (&'a PathBuf, &'a String);

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.waiting.pop()?;
        self.go_down(&node.after);
        self.left = self.left.saturating_sub(1);
        Some((&node.problem.0, &node.problem.1))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl ExactSizeIterator for Problems<'_> {}

/// The node to change: a copy, if a snapshot has it too.
fn own(node: &mut Arc<Node>) -> &mut Node {
    #[cfg(test)]
    COPIES.with(|copies| copies.set(copies.get() + usize::from(Arc::strong_count(node) > 1)));
    Arc::make_mut(node)
}

fn put(tree: &mut Tree, problem: Arc<(PathBuf, String)>) {
    let Some(node) = tree else {
        *tree = Some(Arc::new(Node {
            problem,
            before: None,
            after: None,
            height: 1,
        }));
        return;
    };
    let node = own(node);
    match problem.0.cmp(&node.problem.0) {
        Ordering::Less => put(&mut node.before, problem),
        Ordering::Equal => node.problem = problem,
        Ordering::Greater => put(&mut node.after, problem),
    }
    balance(node);
}

fn take(tree: &mut Tree, path: &Path) {
    let Some(node) = tree else {
        return;
    };
    let node = own(node);
    match path.cmp(&node.problem.0) {
        Ordering::Less => take(&mut node.before, path),
        Ordering::Greater => take(&mut node.after, path),
        // The next one takes its place, or all before it if there is none.
        Ordering::Equal => match take_first(&mut node.after) {
            Some(next) => node.problem = next,
            None => {
                *tree = node.before.take();
                return;
            }
        },
    }
    balance(node);
}

fn take_first(tree: &mut Tree) -> Option<Arc<(PathBuf, String)>> {
    let node = own(tree.as_mut()?);
    if let Some(first) = take_first(&mut node.before) {
        balance(node);
        return Some(first);
    }
    let first = Arc::clone(&node.problem);
    *tree = node.after.take();
    Some(first)
}

fn height(tree: &Tree) -> usize {
    tree.as_ref().map_or(0, |node| node.height)
}

/// To be called when one side has changed by one path.
fn balance(node: &mut Node) {
    let (before, after) = (height(&node.before), height(&node.after));
    if before > after + 1 {
        if let Some(side) = &mut node.before
            && height(&side.before) < height(&side.after)
        {
            raise_after(own(side));
        }
        raise_before(node);
    } else if after > before + 1 {
        if let Some(side) = &mut node.after
            && height(&side.after) < height(&side.before)
        {
            raise_before(own(side));
        }
        raise_after(node);
    }
    measure(node);
}

fn measure(node: &mut Node) {
    node.height = 1 + height(&node.before).max(height(&node.after));
}

/// Puts the node before it in the place of `node`, which comes after that one then.
fn raise_before(node: &mut Node) {
    if let Some(mut side) = node.before.take() {
        let low = own(&mut side);
        node.before = low.after.take();
        measure(node);
        swap(node, low);
        node.after = Some(side);
        measure(node);
    }
}

/// The same the other way round.
fn raise_after(node: &mut Node) {
    if let Some(mut side) = node.after.take() {
        let low = own(&mut side);
        node.after = low.before.take();
        measure(node);
        swap(node, low);
        node.before = Some(side);
        measure(node);
    }
}

#[cfg(test)]
thread_local! {
    /// Nodes that were copied by this test: each has its own thread.
    static COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_clone_stands_still_and_only_a_change_copies() {
        let mut problems = ProblemsByPath::default();
        problems.insert("a".into(), "no".into());
        let then = problems.clone();
        problems.insert("a".into(), "no".into());
        problems.remove("b".as_ref());
        let is_same = |a: &Arc<Node>, b| Arc::ptr_eq(a, b);
        assert!(
            then.top
                .iter()
                .zip(&problems.top)
                .all(|(a, b)| is_same(a, b))
        );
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

    /// The height that a tree must say, if every part of it is balanced.
    fn sound(tree: &Tree) -> Option<usize> {
        let Some(node) = tree else {
            return Some(0);
        };
        let (before, after) = (sound(&node.before)?, sound(&node.after)?);
        let is_right = before.abs_diff(after) < 2 && node.height == 1 + before.max(after);
        is_right.then_some(node.height)
    }

    /// Against the map of the standard library, with every tenth state kept to the end.
    #[test]
    fn it_is_the_sorted_map_and_no_snapshot_moves() {
        let (mut problems, mut model) = (ProblemsByPath::default(), BTreeMap::new());
        let (mut kept, mut number) = (Vec::new(), 1_usize);
        for step in 0..6_000 {
            number = number.wrapping_mul(6_364_136_223_846_793_005 % usize::MAX) ^ step;
            let number = number >> 7;
            let path = PathBuf::from(format!("d{}/{}", number % 9, number / 9 % 60));
            // It grows, shrinks to nothing and grows again.
            if number / 540 % 8 < [6, 1, 5][step / 2_000] {
                let why = format!("{}", number % 3);
                problems.insert(path.clone(), why.clone());
                model.insert(path.clone(), why);
            } else {
                problems.remove(&path);
                model.remove(&path);
            }
            assert!(sound(&problems.top).is_some(), "step {step}");
            assert_eq!(problems.iter().len(), model.len());
            assert!(problems.iter().eq(model.iter()), "step {step}");
            for from in [path.as_path(), Path::new("d4"), Path::new("e")] {
                assert!(problems.keys_from(from).eq(model.keys_from(from)));
            }
            if step % 10 == 0 {
                kept.push((problems.clone(), model.clone()));
            }
        }
        assert!(kept.iter().any(|(_, model)| model.len() > 200));
        for (problems, model) in &kept {
            assert!(problems.iter().eq(model.iter()));
        }
    }
}
