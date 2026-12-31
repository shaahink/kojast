//! A question, the fast answer from the blocks and the naive one from full paths.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use memchr::memmem::Finder;
use rayon::prelude::*;

use crate::blocks::block::{Block, Filter};
use crate::blocks::{Place, Tree, bits, path};
use crate::{Kind, Raw};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Path,
    /// By name in lower case, then by path.
    Name,
    /// The largest first; what has no size last.
    Size,
    /// What changed last first.
    Time,
}

#[derive(Clone, Debug)]
pub struct Question {
    /// Each is in the name; in lower case.
    pub words: Vec<String>,
    /// Below one of these; anywhere if there are none.
    pub folders: Vec<Vec<u8>>,
    pub filters: Vec<Filter>,
    pub order: Order,
    pub most: usize,
}

pub struct Found {
    pub searched: usize,
    pub total: usize,
    /// The first in the order asked for.
    pub places: Vec<Place>,
}

/// The least so many by a key, the greatest of them on top.
type Least<K> = BinaryHeap<(K, Place)>;

fn put<K: Ord>(least: &mut Least<K>, most: usize, new: (K, Place)) {
    if least.len() < most {
        least.push(new);
    } else if let Some(mut top) = least.peek_mut()
        && new < *top
    {
        *top = new;
    }
}

#[derive(Default)]
struct Part<'a> {
    total: usize,
    by_path: Vec<Place>,
    by_name: Least<&'a [u8]>,
    by_size: Least<Reverse<Option<u64>>>,
    by_time: Least<Reverse<i64>>,
}

fn merged<K: Ord>(parts: Vec<Least<K>>, most: usize) -> Vec<Place> {
    let mut all: Vec<_> = parts.into_iter().flatten().collect();
    all.sort_unstable();
    all.truncate(most);
    all.into_iter().map(|(_, place)| place).collect()
}

pub fn fast(tree: &Tree, question: &Question) -> Found {
    let whole = vec![((0, 0), (tree.list.len(), 0))];
    let stretches = match question.folders.is_empty() {
        true => whole,
        false => tree.below(&question.folders),
    };
    let mut work: Vec<(usize, usize, usize)> = Vec::new();
    for (from, to) in stretches {
        let mut start = from.1;
        for (i, block) in tree.list.iter().enumerate().skip(from.0) {
            if (i, start) >= to {
                break;
            }
            work.push((i, start, if i == to.0 { to.1 } else { block.len() }));
            start = 0;
        }
    }
    let searched = work.iter().map(|(_, from, to)| to - from).sum();
    let words: Vec<_> = question.words.iter().map(|w| Finder::new(w.as_bytes())).collect();
    // As in the product: four shares for each thread.
    let share = work.len().div_ceil(rayon::current_num_threads() * 4).max(1);
    let look = |share: &[(usize, usize, usize)]| {
        let (mut part, mut found) = (Part::default(), Vec::new());
        for &(at, from, to) in share {
            let block: &Block = &tree.list[at];
            block.search(&words, &mut found);
            if to - from < block.len() {
                Block::cut(&mut found, from, to);
            }
            for filter in &question.filters {
                block.keep(&mut found, filter);
            }
            part.total += bits::count(&found);
            let most = question.most;
            match question.order {
                Order::Path if part.by_path.len() >= most => {}
                Order::Path => part.by_path.extend(bits::each(&found).map(|i| (at, i))),
                Order::Name => bits::each(&found)
                    .for_each(|i| put(&mut part.by_name, most, (block.lower_name(i), (at, i)))),
                Order::Size => bits::each(&found)
                    .for_each(|i| put(&mut part.by_size, most, (Reverse(block.size(i)), (at, i)))),
                Order::Time => bits::each(&found)
                    .for_each(|i| put(&mut part.by_time, most, (Reverse(block.modified(i)), (at, i)))),
            }
        }
        part
    };
    let parts: Vec<Part> = work.par_chunks(share).map(look).collect();
    let total = parts.iter().map(|part| part.total).sum();
    let most = question.most;
    let places = match question.order {
        Order::Path => parts.into_iter().flat_map(|p| p.by_path).take(most).collect(),
        Order::Name => merged(parts.into_iter().map(|p| p.by_name).collect(), most),
        Order::Size => merged(parts.into_iter().map(|p| p.by_size).collect(), most),
        Order::Time => merged(parts.into_iter().map(|p| p.by_time).collect(), most),
    };
    Found {
        searched,
        total,
        places,
    }
}

fn lower(text: &OsStr) -> String {
    text.to_string_lossy().chars().flat_map(char::to_lowercase).collect()
}

fn names(path: &Path) -> Vec<&OsStr> {
    path.components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect()
}

/// The numbers of all rows that match, in the order asked for. Looks at nothing but the full
/// path and details of each row, one by one, and shares no step with [`fast`].
pub fn naive(rows: &[Raw], question: &Question) -> Vec<usize> {
    let folders: Vec<(PathBuf, bool)> = question
        .folders
        .iter()
        .map(|folder| {
            let folder = PathBuf::from(path::to_os(folder.clone()));
            let is_it = |row: &Raw| row.entry.kind == Kind::Folder && row.path.as_os_str() == folder.as_os_str();
            let is_exact = rows.par_iter().any(is_it);
            (folder, is_exact)
        })
        .collect();
    let is_below = |path: &Path| {
        folders.is_empty()
            || folders.iter().any(|(folder, is_exact)| {
                if *is_exact {
                    return path != folder && path.starts_with(folder);
                }
                let (above, all) = (names(folder), names(path));
                all.len() > above.len() && above.iter().zip(&all).all(|(a, b)| lower(a) == lower(b))
            })
    };
    let matches = |row: &Raw| {
        let path = row.path.as_path();
        let name = lower(path.file_name().expect("a name"));
        let is_let_through = |filter: &Filter| match filter {
            Filter::Ending(endings) => {
                let ending = name.rsplit_once('.').map(|(_, ending)| format!(".{ending}").into_bytes());
                row.entry.kind != Kind::Folder && ending.is_some_and(|ending| endings.contains(&ending))
            }
            Filter::Kind(kind) => row.entry.kind == *kind,
            Filter::Over(size) => row.entry.size.unwrap_or(0) > *size,
            Filter::Since(time) => row.entry.modified >= *time,
        };
        question.words.iter().all(|word| name.contains(word.as_str()))
            && question.filters.iter().all(is_let_through)
            && is_below(path)
    };
    let mut found: Vec<usize> = (0..rows.len()).into_par_iter().filter(|i| matches(&rows[*i])).collect();
    let row = |i: &usize| &rows[*i];
    match question.order {
        Order::Path => {}
        // These keep the order by path where the key is the same.
        Order::Name => found.sort_by_cached_key(|i| lower(row(i).path.file_name().expect("a name"))),
        Order::Size => found.sort_by(|a, b| row(b).entry.size.cmp(&row(a).entry.size)),
        Order::Time => found.sort_by(|a, b| row(b).entry.modified.cmp(&row(a).entry.modified)),
    }
    found
}
