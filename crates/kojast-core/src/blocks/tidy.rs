//! The view `tidy` on the blocks: which entries it hides. What it means and why is in
//! `view.rs`, with the rules.
//!
//! The folders it hides are found first, in one look at the names of the blocks that are
//! searched, and then each match is asked whether it is in one of them.

use std::ops::Range;

use super::below::Below;
use super::block::Block;
use super::{Blocks, Place, bits, path};
use crate::view::Rule::{self, File, Folder, FolderBeside, FolderHolding};
use crate::view::TIDY;
use crate::{Stop, Stopped, Threads};

/// The hidden folders with all that is below them, in order and none within another.
#[derive(Default)]
pub struct Hidden {
    runs: Vec<(Place, Place)>,
}

impl Hidden {
    /// Takes the hidden entries out of the matches in a block, and says how many it were.
    pub fn take_from(&self, at: usize, block: &Block, found: &mut [u64]) -> usize {
        let before = bits::count(found);
        let first = self.runs.partition_point(|(_, end)| *end <= (at, 0));
        let runs = self.runs[first..].iter();
        for (start, end) in runs.take_while(|(start, _)| start.0 <= at) {
            let from = if start.0 == at { start.1 } else { 0 };
            let to = if end.0 == at { end.1 } else { block.len() };
            for (i, word) in found.iter_mut().enumerate() {
                *word &= !bits::within(i, from, to);
            }
        }
        let lengths = lengths(|rule| matches!(rule, File(_)));
        for (i, word) in found.iter_mut().enumerate() {
            for bit in bits::each(&[*word]) {
                let place = i * 64 + bit;
                let hides = |rule: &Rule| matches!(rule, File(_)) && is_named(block, place, *rule);
                if has_length(block, place, lengths)
                    && block.is_file(place)
                    && TIDY.iter().any(hides)
                {
                    *word &= !(1 << bit);
                }
            }
        }
        before - bits::count(found)
    }
}

/// What a look at the names finds: folders that a rule names, each with the files it needs
/// beside it if any, and files that mark the folder they are in.
#[derive(Default)]
struct Found {
    folders: Vec<(Place, &'static [&'static str])>,
    marks: Vec<Place>,
}

impl Found {
    fn look(&mut self, at: usize, block: &Block, places: Range<usize>) {
        let lengths = lengths(|rule| !matches!(rule, File(_)));
        for i in places.filter(|i| has_length(block, *i, lengths)) {
            let (is_folder, is_file) = (block.is_folder(i), block.is_file(i));
            for rule in TIDY {
                match rule {
                    Folder(_) if is_folder && is_named(block, i, *rule) => {
                        self.folders.push(((at, i), &[]));
                    }
                    FolderBeside(_, files) if is_folder && is_named(block, i, *rule) => {
                        self.folders.push(((at, i), files));
                    }
                    FolderHolding(_) if is_file && is_named(block, i, *rule) => {
                        self.marks.push((at, i));
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Finds the hidden folders that hold something of `below`: those in it, and those that lead
/// there, each with what it holds that can mark it.
pub fn hidden(
    blocks: &Blocks,
    below: &Below,
    threads: &impl Threads,
    stop: &Stop,
) -> Result<Hidden, Stopped> {
    let look = |at, block: &Block, [from, to]: [usize; 2], found: &mut Found| {
        #[cfg(test)]
        super::fault::count_look();
        found.look(at, block, from..to);
    };
    let mut found = blocks.look_at_all(below, threads, stop, look)?;
    let mut leading = Found::default();
    for folder in &below.folders {
        let mut look = |(at, i): Place| leading.look(at, &blocks.list[at], i..i + 1);
        look(*folder);
        let inside = (blocks.after(*folder), blocks.end_of(*folder));
        for rule in TIDY.iter().filter(|rule| matches!(rule, FolderHolding(_))) {
            let marks = blocks.named(&rule.name().to_lowercase(), inside);
            marks.into_iter().for_each(&mut look);
        }
    }
    found.push(leading);
    let mut folders = Vec::new();
    for found in found {
        folders.extend(found.folders);
        let marked = found.marks.into_iter();
        // One that is directly in the root marks nothing: the root is never hidden.
        folders.extend(marked.filter_map(|mark| Some((blocks.parent(mark)?, &[][..]))));
    }
    folders.sort_unstable();
    let mut hidden = Hidden::default();
    for (place, files) in folders {
        let is_within = hidden.runs.last().is_some_and(|(_, end)| place < *end);
        if !is_within && (files.is_empty() || blocks.has_beside(place, files)) {
            hidden.runs.push((place, blocks.end_of(place)));
        }
    }
    Ok(hidden)
}

impl Blocks {
    /// The folder that an entry is in. `None` for the root.
    fn parent(&self, (block, at): Place) -> Option<Place> {
        let depth = self.list[block].depth(at);
        if depth == 0 {
            return None;
        }
        let mut before = at;
        for i in (0..=block).rev() {
            if let Some(parent) = self.list[i].parent_of(before, depth) {
                return Some((i, parent));
            }
            before = i.checked_sub(1).map_or(0, |i| self.list[i].len());
        }
        None
    }

    /// Whether one of these files is in the folder that an entry is in.
    fn has_beside(&self, place: Place, files: &[&str]) -> bool {
        let (mut place, end) = match self.parent(place) {
            Some(parent) => (self.after(parent), self.end_of(parent)),
            None => ((0, 0), (self.list.len(), 0)),
        };
        while place < end {
            let block = &self.list[place.0];
            let wanted = |file: &&str| match file.strip_prefix('*') {
                Some(end) => {
                    let name: Vec<u8> = block.name(place.1).collect();
                    let start = name.len().checked_sub(end.len());
                    start.is_some_and(|start| path::is_same_name(&name[start..], end))
                }
                None => is_name(block, place.1, file),
            };
            if block.is_file(place.1) && files.iter().any(wanted) {
                return true;
            }
            place = self.end_of(place);
        }
        false
    }
}

fn is_named(block: &Block, at: usize, rule: Rule) -> bool {
    is_name(block, at, rule.name())
}

/// A bit for each length that the name in one of these rules has; all are shorter than 64.
fn lengths(of: impl Fn(&Rule) -> bool) -> u64 {
    let rules = TIDY.iter().filter(|rule| of(rule));
    rules.fold(0, |all, rule| all | 1 << rule.name().len())
}

/// Whether a name has one of these lengths. Asked first, and for every entry: nearly all
/// names are done with it.
fn has_length(block: &Block, at: usize, lengths: u64) -> bool {
    let length = block.bytes_of(at..at + 1).len();
    length < 64 && lengths >> length & 1 == 1
}

/// Whether a name is this one, which is ASCII.
fn is_name(block: &Block, at: usize, wanted: &str) -> bool {
    block.bytes_of(at..at + 1).len() == wanted.len()
        && path::is_same_name(&block.name(at).collect::<Vec<_>>(), wanted)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::Limits;
    use super::super::tests::{file, folder, row};
    use super::*;
    use crate::model::{Model, go_on};
    use crate::{Caller, Entry, Kind, Query, Sort, View, Wanted};

    /// Every rule, with whether it hides the entry.
    fn every_rule() -> [(&'static str, Entry, bool); 43] {
        let link = Entry {
            kind: Kind::Link,
            ..folder()
        };
        [
            (".git", folder(), true),
            (".git/a", folder(), true),
            (".git/a/b", file(1), true),
            ("Thumbs.db", file(1), true),
            ("a", folder(), false),
            ("a/bin", folder(), true),
            ("a/bin/x", file(1), true),
            ("a/bin/obj", folder(), true),
            ("a/node_modules", link, false),
            ("a/x.csproj", file(1), false),
            ("b", folder(), false),
            ("b/bin", folder(), false),
            ("b/bin/x", file(1), false),
            ("b/x.csproj", folder(), false),
            ("b/x.csproj/y.csproj", file(1), false),
            ("c", folder(), true),
            ("c/B", folder(), true),
            ("c/B/x", file(1), true),
            ("c/CACHEDIR.TAG", file(1), true),
            ("CACHEDIR.TAG", file(1), false),
            ("d", folder(), false),
            ("d/.DS_Store", file(1), true),
            ("d/.venv", folder(), true),
            ("d/Cargo.toml", file(1), false),
            ("d/__pycache__", folder(), true),
            ("d/node_modules", folder(), true),
            ("d/obj", folder(), false),
            ("d/target", folder(), true),
            ("e", folder(), false),
            ("e/pom.xml", file(1), false),
            ("e/target", folder(), true),
            ("f", folder(), false),
            ("f/bin", folder(), true),
            ("f/x.fsproj", file(1), false),
            ("g", folder(), false),
            ("g/obj", folder(), true),
            ("g/x.vbproj", file(1), false),
            ("h", folder(), false),
            ("h/obj", folder(), true),
            ("h/x.csproj", file(1), false),
            ("target", folder(), false),
            ("target/x", file(1), false),
            ("z", file(1), false),
        ]
    }

    fn everything_tidy() -> Query<'static> {
        Query {
            text: "",
            sort: Sort::Path,
            limit: 0,
            view: View::Tidy,
            problems: 0,
        }
    }

    /// The map goes by the same rules in its own way.
    #[test]
    fn the_rules_are_those_of_the_product() -> Result<(), String> {
        let rows = every_rule();
        let all = rows.map(|(path, entry, _)| row(path, entry)).to_vec();
        let map = Model::from_rows(all).map_err(|e| e.to_string())?;
        let found = map.answer(&everything_tidy())?;
        let expected = rows.iter().filter(|(_, _, is_hidden)| !is_hidden);
        let mut expected: Vec<_> = expected.map(|(path, _, _)| Path::new(path)).collect();
        expected.sort();
        let shown: Vec<_> = found.rows.iter().map(|row| &*row.path).collect();
        assert_eq!(shown, expected);
        assert_eq!(found.hidden, rows.len() - expected.len());
        Ok(())
    }

    /// Every rule, in blocks of every small size, so that a folder, what hides it and what
    /// is in it are in different blocks.
    #[test]
    fn tidy_hides_across_the_borders_of_blocks() -> Result<(), String> {
        let rows = every_rule();
        let expected = rows.iter().filter(|(_, _, is_hidden)| !is_hidden);
        let mut expected: Vec<_> = expected
            .map(|(path, entry, _)| row(*path, *entry))
            .collect();
        expected.sort_by(|a, b| a.path.cmp(&b.path));
        for entries in 1..=rows.len() {
            let limits = Limits {
                entries,
                ..Limits::USUAL
            };
            let all = rows.map(|(path, entry, _)| row(path, entry)).to_vec();
            let blocks = Blocks::with_limits(limits, all).map_err(|e| format!("{e:?}"))?;
            let what = Wanted::new(&everything_tidy()).map_err(|e| format!("{e:?}"))?;
            let hits = blocks.search(&what, &Caller, &go_on());
            let hits = hits.map_err(|e| format!("{e:?}"))?;
            assert!(
                hits.rows().eq(expected.iter().cloned()),
                "blocks of {entries}"
            );
            assert_eq!(hits.hidden(), rows.len() - expected.len());
        }
        Ok(())
    }
}
