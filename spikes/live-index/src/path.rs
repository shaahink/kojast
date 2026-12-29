//! Paths as bytes: relative to the root, names joined by the system's separator, each
//! name as `OsStr::as_encoded_bytes` gives it (WTF-8 on Windows). The empty path is the root.

use std::cmp::Ordering;

pub const SEP: u8 = std::path::MAIN_SEPARATOR as u8;

pub fn names(path: &[u8]) -> impl Iterator<Item = &[u8]> {
    path.split(|&b| b == SEP).filter(|name| !name.is_empty())
}

/// How many folders are above the entry at `path`, the root not counted.
pub fn depth(path: &[u8]) -> usize {
    path.iter().filter(|&&b| b == SEP).count()
}

pub fn name(path: &[u8]) -> &[u8] {
    path.rsplit(|&b| b == SEP).next().unwrap_or(path)
}

/// The product's order (`PathBuf`'s): name by name, each byte by byte. That is the order
/// of the bytes with the separator below every other one.
pub fn compare(a: &[u8], b: &[u8]) -> Ordering {
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let rank = |path: &[u8]| {
        path.get(same)
            .map(|&b| if b == SEP { 0 } else { u16::from(b) + 1 })
    };
    rank(a).cmp(&rank(b)) // None, the end of a path, is below everything.
}

/// Whether `path` is somewhere below `folder`, and not `folder` itself.
pub fn is_below(path: &[u8], folder: &[u8]) -> bool {
    match path.strip_prefix(folder) {
        Some(rest) => folder.is_empty() && !rest.is_empty() || rest.first() == Some(&SEP),
        None => false,
    }
}

pub fn join(folder: &[u8], name: &[u8]) -> Vec<u8> {
    let mut path = folder.to_vec();
    if !path.is_empty() {
        path.push(SEP);
    }
    path.extend_from_slice(name);
    path
}

/// The first `count` names of `path`.
pub fn first_names(path: &[u8], count: usize) -> &[u8] {
    if count == 0 {
        return &[];
    }
    let mut ends = (0..path.len()).filter(|&i| path[i] == SEP);
    &path[..ends.nth(count - 1).unwrap_or(path.len())]
}
