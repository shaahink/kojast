//! Below a folder: which entries of the blocks those are. Everything below a folder stands
//! together, so what is looked at is a stretch, and every other block is left alone.

use super::{Blocks, Place};

/// Where the entries below the wanted folder are. Several folders can have the name that was
/// typed, but for case: a stretch for each, in order and none within another.
pub struct Below {
    stretches: Vec<(Place, Place)>,
    /// The folders that lead there, that one too.
    pub folders: Vec<Place>,
}

impl Blocks {
    /// Finds the folders to which `names`, in lower case, lead from the root; all there is for
    /// none of them. `None` if there is no such folder.
    pub fn find_below(&self, names: &[String]) -> Option<Below> {
        let mut stretches = vec![((0, 0), (self.list.len(), 0))];
        let mut folders = Vec::new();
        for name in names {
            let found = stretches
                .iter()
                .flat_map(|within| self.named(name, *within));
            let found: Vec<Place> = found.filter(|place| self.is_folder(*place)).collect();
            let below = |place: &Place| (self.after(*place), self.end_of(*place));
            stretches = found.iter().map(below).collect();
            folders.extend(found);
        }
        #[cfg(test)]
        if super::fault::is_on(super::fault::Fault::FolderEndsEarly) && !names.is_empty() {
            for (from, to) in stretches.iter_mut().filter(|(from, to)| from < to) {
                *to = match *to {
                    (block, 0) => (block - 1, self.list[block - 1].len() - 1),
                    (block, at) => (block, at - 1),
                };
                *to = (*to).max(*from);
            }
        }
        (!stretches.is_empty()).then_some(Below { stretches, folders })
    }

    /// The entries of a folder that have this name in lower case. `within` is all below the
    /// folder; what is deeper is stepped over.
    pub fn named(&self, name: &str, (from, to): (Place, Place)) -> Vec<Place> {
        let mut found = Vec::new();
        let mut place = from;
        while place < to {
            if self.list[place.0].is_named(place.1, name) {
                found.push(place);
            }
            place = self.end_of(place);
        }
        found
    }

    /// The blocks that hold any of it, in order, each with the first place in it and the one
    /// after the last. A block that holds the end of one folder and the beginning of another
    /// is there for each.
    pub fn parts(&self, below: &Below) -> Vec<(usize, [usize; 2])> {
        let mut parts = Vec::new();
        for (from, to) in &below.stretches {
            for block in from.0..self.list.len().min(to.0 + 1) {
                let first = if block == from.0 { from.1 } else { 0 };
                let all = self.list[block].len();
                let end = if block == to.0 { to.1 } else { all };
                if first < end {
                    parts.push((block, [first, end]));
                }
            }
        }
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{file, folder, row, tree};
    use super::super::{Limits, fault};
    use super::*;
    use crate::model::{Model, go_on, wanted};
    use crate::{Caller, Misfit, Query, Row, View};

    fn asked(text: &str, view: View) -> Query<'_> {
        let mut query = Query::new(text);
        query.view = view;
        query
    }

    /// Folders that differ in case, one whose name others begin with, one with nothing in it,
    /// the last one, and folders that the view hides, above and below the one asked for.
    fn nasty() -> Vec<Row> {
        let mut rows = Vec::new();
        for path in [
            "SRC",
            "SRC/Deep",
            "SRC/Deep/er",
            "Src",
            "a",
            "a b",
            "a-b",
            "a/b",
            "ab",
            "empty",
            "node_modules",
            "node_modules/in",
            "src",
            "src/deep",
            "srcs",
            "tagged",
            "tagged/in",
            "z",
            "z/last",
        ] {
            rows.push(row(path, folder()));
            let is_empty = path == "empty" || path == "Src";
            for n in 0..if is_empty { 0 } else { 5 } {
                rows.push(row(format!("{path}/file {n}"), file(n)));
            }
        }
        rows.push(row("file", file(1)));
        rows.push(row("sRc", file(1))); // No folder.
        rows.push(row("tagged/CACHEDIR.TAG", file(1)));
        rows
    }

    /// In blocks of every small size, so that each folder begins, ends and goes on at each place
    /// of a block.
    #[test]
    fn what_is_below_a_folder_is_what_the_map_has() -> Result<(), String> {
        let map = Model::from_rows(nasty()).map_err(|why| why.to_string())?;
        for entries in 1..=nasty().len() {
            let limits = Limits {
                entries,
                ..Limits::USUAL
            };
            let blocks = Blocks::with_limits(limits, nasty());
            let blocks = blocks.map_err(|why| why.to_string())?;
            for (text, total, hidden) in [
                ("/src", 28, 0),
                ("/SRC/DEEP file", 15, 0),
                ("/a", 11, 0),
                ("\"/a b\"", 5, 0),
                ("/empty", 0, 0),
                ("/z", 11, 0),
                ("/z/last", 5, 0),
                ("/ file", 86, 0),
                ("/node_modules", 11, 11),
                ("/node_modules/in 1", 1, 1),
                ("/tagged", 12, 12),
                ("/tagged/in", 5, 5),
            ] {
                for view in [View::All, View::Tidy] {
                    let query = asked(text, view);
                    let what = wanted(&query).map_err(|why| why.to_string())?;
                    let hits = blocks.search(&what, &Caller, &go_on());
                    let hits = hits.map_err(|why| format!("{text}: {why}"))?;
                    let expected = map.answer(&query)?;
                    let context = format!("{text}, {view:?}, blocks of {entries}");
                    assert!(hits.rows().eq(expected.rows), "{context}");
                    assert_eq!(hits.hidden(), expected.hidden, "{context}");
                    assert_eq!(hits.total() + hits.hidden(), total, "{context}");
                    if view == View::Tidy && !text.starts_with("/ ") {
                        assert_eq!(hits.hidden(), hidden, "{context}");
                    }
                }
            }
            for text in ["/file", "/sr", "/src/file", "/a/b/c", "/none/a", "/a/a"] {
                let what = wanted(&asked(text, View::All)).map_err(|why| why.to_string())?;
                let hits = blocks.search(&what, &Caller, &go_on());
                assert_eq!(hits.err(), Some(crate::Stopped::NotInIndex), "{text}");
                assert!(!map.answer(&asked(text, View::All))?.has_folder, "{text}");
            }
        }
        Ok(())
    }

    /// At the usual limits a folder fills blocks, and those after it can be of a folder whose name
    /// begins as its own does.
    #[test]
    fn a_folder_whose_name_begins_another_ends_where_that_begins() -> Result<(), String> {
        let mut rows = Vec::new();
        for (name, files) in [("a", 1500), ("a b", 1500), ("ab", 1500), ("b", 10)] {
            rows.push(row(name, folder()));
            rows.extend((0..files).map(|n| row(format!("{name}/file {n:05}"), file(n))));
        }
        let blocks = Blocks::from_rows(rows).map_err(|why| why.to_string())?;
        for (text, total) in [("/a", 1500), ("\"/a b\"", 1500), ("/ab", 1500), ("/b", 10)] {
            let what = wanted(&asked(text, View::All)).map_err(|why| why.to_string())?;
            let hits = blocks.search(&what, &Caller, &go_on());
            assert_eq!(hits.map(|hits| hits.total()), Ok(total), "{text}");
        }
        Ok(())
    }

    /// A hundredth of an index of 200 blocks or so. Each look at a name that is not there is one
    /// look at one block; the depths of two blocks at the most are gone over for the end of a
    /// folder, however many blocks it fills.
    #[test]
    fn a_search_below_a_folder_looks_at_no_other_block() -> Result<(), Misfit> {
        let blocks = Blocks::from_rows(tree(100, 1000))?;
        let looks = |text: &str, view| {
            let what = wanted(&asked(text, view)).map_err(|why| why.to_string());
            let search = || what.map(|what| blocks.search(&what, &Caller, &go_on()).is_ok());
            fault::looks(|| assert_eq!(search(), Ok(true), "{text}"))
        };
        let all = blocks.block_count();
        assert!(all > 190, "{all} blocks");
        assert_eq!(looks("zqxj", View::All), all);
        let of_one = looks("\"/Folder 0050\" zqxj", View::All);
        assert!((2..=3).contains(&of_one), "{of_one} looks");
        // What the view hides is looked for in the same blocks.
        assert_eq!(looks("\"/Folder 0050\" zqxj", View::Tidy), 2 * of_one);
        let large = Blocks::from_rows(tree(3, 50_000))?;
        for name in 0..3 {
            let place = large.find(format!("folder 000{name}").as_bytes());
            let place = place.map_err(|_| Misfit::NoFolder("folder".into()))?;
            let walks = fault::walks(|| {
                let (block, _) = large.end_of(place);
                assert!(block > place.0 + 90, "{block}");
            });
            assert!(walks <= 2, "{walks}");
        }
        Ok(())
    }
}
