//! The second model check: the map and the blocks at the limits the product uses, 512
//! entries and 60,000 bytes of names to a block, on trees in which these limits matter.
//! Names are made up by a generator and not taken from a list; folders have up to several
//! thousand children; and every answer is asked of one thread and of several shares.
//!
//! One step is one to some hundred changes in one place, as an engine gets them in a burst.
//! After every step this is compared: the entries of all blocks near the change and their
//! number; the order of all entries and the first path of each block; some questions made up
//! from names that are there, by one thread and in shares; what `is_loose` says. Every
//! entry, and some fixed questions in every number of shares, are compared after every
//! `whole_every`-th step and after the last. The line at the end says how often each was.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::ops::{Bound, RangeInclusive};
use std::path::{Path, PathBuf};

use super::super::fault::{self, Fault};
use super::super::path::name_bytes;
use super::super::random::Random;
use super::super::search::tests::Many;
use super::super::{Blocks, Limits, path, rows_of};
use super::made_up::{
    Listing, Question, Style, fixed_questions, folder, made_up, some_children, some_entry,
    some_name, some_question, some_text, varied,
};
use super::{answer, asked_for, compare_rows, made_up};
use crate::model::{Model, Reply};
use crate::{Caller, Entry, Kind, Row};

/// What the check has seen. It is printed, so that nobody takes it for more than it was.
#[derive(Default)]
struct Counts {
    sums: BTreeMap<&'static str, usize>,
    most: BTreeMap<&'static str, usize>,
}

impl Counts {
    fn add(&mut self, what: &'static str, count: usize) {
        *self.sums.entry(what).or_default() += count;
    }

    fn most(&mut self, what: &'static str, count: usize) {
        let most = self.most.entry(what).or_default();
        *most = count.max(*most);
    }

    fn take_in(&mut self, other: Counts) {
        for (what, count) in other.sums {
            self.add(what, count);
        }
        for (what, count) in other.most {
            self.most(what, count);
        }
    }
}

/// How large the check is.
#[derive(Clone)]
struct Extent {
    seeds: RangeInclusive<u64>,
    steps: usize,
    whole_every: usize,
    /// Questions made up after every step, and fixed ones asked after a whole comparison.
    asked: usize,
    asked_whole: usize,
    /// From so many entries on more goes than comes.
    full: usize,
    /// The children of the largest folder at the beginning.
    children: usize,
}

/// Threads asked in turn; the last is more than there are blocks in any tree here.
const THREADS: [usize; 4] = [2, 3, 8, 5000];

/// Asks one thread and all these, and compares each with the map's answer.
fn compare_answer(
    blocks: &Blocks,
    question: &Question,
    expected: &Reply,
    threads: &[usize],
    counts: &mut Counts,
) -> Result<(), String> {
    let judge = |given: Reply, by: usize| {
        let say = |why| format!("{question:?}, {by} threads: {why}");
        let is = (given.total, given.hidden);
        let should = (expected.total, expected.hidden);
        if is != should {
            return Err(say(format!(
                "total and hidden are {is:?} and not {should:?}"
            )));
        }
        compare_rows(given.rows.into_iter(), &expected.rows).map_err(say)
    };
    let query = question.query();
    judge(answer(blocks, &query, &Caller)?, 1)?;
    counts.add("answers of one thread", 1);
    for count in threads {
        judge(answer(blocks, &query, &Many(*count))?, *count)?;
        counts.add("answers in shares", 1);
        let shares = blocks
            .list
            .len()
            .div_ceil(blocks.list.len().div_ceil(count * 4).max(1));
        counts.most("shares", shares);
    }
    counts.add("matches", expected.total);
    counts.add("hidden matches", expected.hidden);
    Ok(())
}

/// The map and the blocks, and what else must be true of the blocks.
struct Both {
    model: Model,
    blocks: Blocks,
    /// Entries put in, removed or changed since packing last began, by the rule of K90:
    /// `None` before the first scan is over.
    changes: Option<usize>,
    is_packing: bool,
    calls: usize,
    changes_in_all: usize,
}

impl Both {
    fn new() -> Self {
        Both {
            model: Model::default(),
            blocks: Blocks::default(),
            changes: None,
            is_packing: false,
            calls: 0,
            changes_in_all: 0,
        }
    }

    fn end_scan(&mut self) -> Result<(), String> {
        let is_over = self.blocks.scan_is_over();
        is_over.map_err(|why| format!("scan_is_over: {why:?}"))?;
        self.changes = Some(0);
        Ok(())
    }

    fn len(&self) -> usize {
        self.model.entries().len()
    }

    fn count(&mut self, changes: usize) {
        self.calls += 1;
        self.changes_in_all += changes;
        self.changes = self.changes.map(|count| count + changes);
    }

    fn put(&mut self, path: &Path, entry: Entry) -> Result<(), String> {
        let before = self.len();
        let expected = self.model.put(path, entry).map_err(|e| e.to_string())?;
        // One for the entry, if it is new or another, and one for each that was below it.
        let gone = before + usize::from(expected.is_none()) - self.len();
        self.count(usize::from(expected != Some(entry)) + gone);
        let given = self.blocks.put(path, entry);
        if given != Ok(expected) {
            return Err(format!("put {path:?} gave {given:?} and not {expected:?}"));
        }
        Ok(())
    }

    fn remove(&mut self, path: &Path) {
        let before = self.len();
        self.model.remove(path);
        self.count(before - self.len());
        self.blocks.remove(path);
    }

    fn clear_below(&mut self, folder: &Path) {
        let before = self.len();
        self.model.clear_below(folder);
        self.count(before - self.len());
        self.blocks.clear_below(folder);
    }

    fn list(
        &mut self,
        folder: &Path,
        listed: &Listing,
        keep: &BTreeSet<OsString>,
    ) -> Result<(), String> {
        let (before, known) = (self.len(), self.children(folder));
        let mut differ = 0;
        let mut new = 0;
        for (name, entry) in listed.iter().filter(|(name, _)| !keep.contains(*name)) {
            match known.get(name) {
                Some(was) => differ += usize::from(was != entry),
                None => new += 1,
            }
        }
        let none = BTreeSet::new();
        let expected = self.model.set_children(folder, listed, keep, &none);
        let expected = expected.map_err(|why| why.to_string())?;
        self.count(differ + new + (before + new - self.len()));
        let given = self.blocks.set_children(folder, listed, keep, &none);
        match given {
            Ok(given) if given == expected => Ok(()),
            Ok(given) => {
                let wrong = given.iter().zip(&expected).find(|(a, b)| a != b);
                let (is, should) = (given.len(), expected.len());
                Err(format!(
                    "listing {folder:?} gave back {is} names and not {should}, first: {wrong:?}"
                ))
            }
            Err(why) => Err(format!("listing {folder:?} gave {why:?}")),
        }
    }

    fn pack_some(&mut self, blocks: usize, counts: &mut Counts) -> Result<(), String> {
        if !self.is_packing {
            self.changes = self.changes.map(|_| 0);
        }
        let is_done = self.blocks.pack_some(blocks);
        let is_done = is_done.map_err(|why| format!("packing: {why:?}"))?;
        self.is_packing = !is_done;
        counts.add("calls of pack_some", 1);
        counts.add("whole packings", usize::from(is_done));
        Ok(())
    }

    /// The map's entries directly in a folder.
    fn children(&self, folder: &Path) -> Listing {
        let is_child = |path: &Path| path.parent() == Some(folder);
        self.below(folder)
            .filter(|(path, _)| is_child(path))
            .filter_map(|(path, entry)| Some((path.file_name()?.to_os_string(), *entry)))
            .collect()
    }

    fn below<'a>(&'a self, folder: &'a Path) -> impl Iterator<Item = (&'a PathBuf, &'a Entry)> {
        let from = (Bound::Excluded(folder), Bound::Unbounded);
        let rest = self.model.entries().range::<Path, _>(from);
        rest.take_while(move |(path, _)| path.starts_with(folder))
    }

    /// Removes an entry and those after it in its folder one by one, so that neighbouring
    /// blocks get small.
    fn remove_from(&mut self, first: &Path, count: usize) {
        let from = (Bound::Included(first), Bound::Unbounded);
        let rest = self.model.entries().range::<Path, _>(from);
        let siblings = rest.filter(|(path, _)| path.parent() == first.parent());
        let siblings: Vec<PathBuf> = siblings.take(count).map(|(path, _)| path.clone()).collect();
        for path in siblings {
            self.remove(&path);
        }
    }

    /// A chain of folders, some with an entry before what is in the next one. Its names are
    /// short, or a path would soon be many kilobytes.
    fn put_chain(&mut self, random: &mut Random, folder: &Path) -> Result<(), String> {
        let mut path = folder.to_path_buf();
        for _ in 0..random.below(60) {
            path.push(made_up(random, 2).replace(['.', ' '], "z"));
            self.put(&path, made_up::folder())?;
            if random.once_in(3) {
                self.put(&path.join("a!"), some_entry(random))?;
            }
        }
        Ok(())
    }

    /// The names in a folder that stand first or last in a block.
    fn at_borders(&self, folder: &Path) -> Vec<OsString> {
        let mut names = Vec::new();
        for block in self.blocks.list.iter() {
            for row in rows_of(block, [0, block.len() - 1]) {
                if row.path.parent() == Some(folder) {
                    names.extend(row.path.file_name().map(OsStr::to_os_string));
                }
            }
        }
        names
    }

    /// The entries of the blocks that a change at or below `path` can have written, and of
    /// two more on each side, against the map between the same two paths.
    fn compare_near(&self, path: &Path, counts: &mut Counts) -> Result<(), String> {
        let blocks = &self.blocks;
        let bytes = path::to_bytes(path).ok_or("not a path of an entry")?;
        let (first, last) = match blocks.find(&bytes) {
            _ if bytes.is_empty() => (0, blocks.list.len()),
            Ok(place) => (place.0, blocks.end_of(place).0),
            Err(place) => (place.0, place.0),
        };
        let (from, to) = (first.saturating_sub(2), blocks.list.len().min(last + 3));
        let border = |at: usize| {
            let block = blocks.list.get(at).filter(|_| at > 0);
            block.map(|block| PathBuf::from(path::to_os(block.first.clone())))
        };
        let (start, end) = (border(from), border(to));
        let start = start.as_deref().map_or(Bound::Unbounded, Bound::Included);
        let end = end.as_deref().map_or(Bound::Unbounded, Bound::Excluded);
        let mut expected = self.model.entries().range::<Path, _>((start, end));
        for block in &blocks.list[from..to] {
            for given in rows_of(block, 0..block.len()) {
                counts.add("entries compared near a change", 1);
                same_row(Some(&given), expected.next())?;
            }
        }
        counts.add("comparisons near a change", 1);
        same_row(None, expected.next())?;
        let (is, should) = (blocks.len(), self.len());
        if is != should {
            return Err(format!("the number of entries is {is} and not {should}"));
        }
        Ok(())
    }

    fn compare_whole(&self, counts: &mut Counts) -> Result<(), String> {
        let mut expected = self.model.entries().iter();
        for given in self.blocks.rows() {
            counts.add("entries compared in those", 1);
            same_row(Some(&given), expected.next())?;
        }
        counts.add("comparisons of every entry", 1);
        same_row(None, expected.next())
    }

    /// By the rules of K61 and K90. A fresh packing is made only if `is_whole`; without it
    /// only what the number of changes says is judged.
    fn compare_looseness(&self, is_whole: bool, counts: &mut Counts) -> Result<(), String> {
        let given = self.blocks.is_loose();
        counts.add("calls of is_loose", 1);
        let changes = self.changes.unwrap_or(0);
        let expected = if self.is_packing || changes == 0 {
            self.is_packing
        } else if changes >= self.len() {
            true
        } else if is_whole {
            let fresh = Blocks::from_rows(self.model.rows().collect());
            let fresh = fresh.map_err(|why| format!("{why:?}"))?.bytes();
            // The blocks reckon what a fresh packing would take and do not make it. They
            // may be wrong by a twentieth, and by the rounding of the smallest columns.
            let limit = fresh * 13 / 10;
            let margin = 64 + fresh / 20;
            if self.blocks.bytes().abs_diff(limit) <= margin {
                counts.add("near 1.3, not judged", 1);
                return Ok(());
            }
            let is_loose = self.blocks.bytes() > limit;
            counts.add("loose by the bytes alone", usize::from(is_loose));
            is_loose
        } else {
            counts.add("few changes, bytes not looked at", 1);
            return Ok(());
        };
        if given == expected {
            return Ok(());
        }
        let (bytes, entries) = (self.blocks.bytes(), self.len());
        Err(format!(
            "is_loose says {given}: {changes} changes, {entries} entries, {bytes} bytes"
        ))
    }
}

fn same_row(given: Option<&Row>, expected: Option<(&PathBuf, &Entry)>) -> Result<(), String> {
    // The text of the paths, since `Path` takes `a//b` for `a/b`.
    let is_same = match (given, expected) {
        (Some(given), Some((path, entry))) => {
            given.path.as_os_str() == path.as_os_str() && given.entry == *entry
        }
        (None, None) => true,
        _ => false,
    };
    if is_same {
        return Ok(());
    }
    Err(format!("an entry is {given:?} and not {expected:?}"))
}

/// Makes the changes of one step, and gives what they were and the path they were at or
/// below.
fn change(
    random: &mut Random,
    both: &mut Both,
    extent: &Extent,
    counts: &mut Counts,
) -> Result<(&'static str, PathBuf), String> {
    let paths: Vec<&PathBuf> = both.model.entries().keys().collect();
    if paths.is_empty() {
        let listed = some_children(random, extent.children, Style::Mixed);
        both.list(Path::new(""), &listed, &BTreeSet::new())?;
        return Ok(("filling the root", PathBuf::new()));
    }
    let old = random.pick(&paths).to_path_buf();
    // The folder of any entry: a large one more likely than a small one.
    let folder_of_old = old.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let is_folder = |path: &&&PathBuf| {
        let entry = both.model.entries().get(**path);
        entry.is_some_and(|entry| entry.kind == Kind::Folder)
    };
    let start = random.below(paths.len());
    let some_folder = paths[start..].iter().find(is_folder);
    let some_folder = some_folder.map_or(folder_of_old.clone(), |path| path.to_path_buf());
    let beside = old.file_name().map(OsStr::to_os_string);
    let style = match random.once_in(3) {
        true => Style::Long,
        false => Style::Mixed,
    };
    let is_full = both.len() > extent.full;
    let none = BTreeSet::new();
    match random.below(if is_full { 74 } else { 100 }) {
        0..6 => {
            let count = 1 + random.below(500);
            both.remove_from(&old, count);
            Ok(("removing neighbours", folder_of_old))
        }
        6..18 => {
            let path = random.pick(&paths).to_path_buf();
            both.put(&path, some_entry(random))?;
            Ok(("another entry at a name", path))
        }
        18..43 => {
            let what = list_at_borders(random, both, &folder_of_old, style)?;
            Ok((what, folder_of_old))
        }
        43..48 => {
            let listed = both.children(&folder_of_old);
            let changes = both.changes_in_all;
            let then = both.blocks.clone();
            both.list(&folder_of_old, &listed, &none)?;
            if both.changes_in_all != changes
                || !std::sync::Arc::ptr_eq(&then.list, &both.blocks.list)
            {
                return Err(format!(
                    "listing {folder_of_old:?} as it is wrote something"
                ));
            }
            Ok(("listing what is known", folder_of_old))
        }
        48..51 => {
            // Rarely the root: then all is gone.
            let folder = match folder_of_old.as_os_str().is_empty() && !random.once_in(40) {
                true => some_folder,
                false => folder_of_old,
            };
            match random.once_in(2) {
                true => both.remove(&folder),
                false => both.clear_below(&folder),
            }
            Ok(("removing a folder or all in it", folder))
        }
        51..56 => {
            let folders = [folder_of_old, some_folder, "again".into()];
            let mut folders = folders
                .into_iter()
                .filter(|path| !path.as_os_str().is_empty());
            let folder = folders.next().unwrap_or("again".into()); // The root is no entry.
            let listed = both.children(&folder);
            both.put(
                &folder,
                Entry {
                    kind: Kind::File,
                    size: Some(1),
                    modified: 0,
                },
            )?;
            both.put(&folder, self::folder())?;
            if !is_full {
                both.list(&folder, &listed, &none)?;
            }
            Ok(("a folder, a file, and a folder again", folder))
        }
        56..68 => {
            for _ in 0..1 + random.below(3) {
                let blocks = *random.pick(&[1, 1, 2, 5, 32]);
                both.pack_some(blocks, counts)?;
            }
            Ok(("packing some", PathBuf::new())) // Any block may be written.
        }
        68..71 => {
            while {
                both.pack_some(1 + random.below(8), counts)?;
                both.is_packing
            } {}
            Ok(("packing to the end", PathBuf::new()))
        }
        71..74 => {
            both.end_scan()?;
            counts.add("calls of scan_is_over", 1);
            Ok(("the scan is over", old))
        }
        74..86 => {
            let mut beside = beside;
            for _ in 0..1 + random.below(60) {
                let name = some_name(random, beside.as_deref(), style);
                both.put(&folder_of_old.join(&name), some_entry(random))?;
                beside = Some(name);
            }
            Ok(("new names one by one", folder_of_old))
        }
        86..95 => {
            let count = random.below(1 + extent.children / 2);
            let mut listed = both.children(&some_folder);
            listed.extend(some_children(random, count, style));
            both.list(&some_folder, &listed, &none)?;
            Ok(("filling a folder", some_folder))
        }
        _ => {
            both.put_chain(random, &some_folder)?;
            Ok(("folders in folders", some_folder))
        }
    }
}

/// A listing that differs from what is known where blocks meet, and in a few other places:
/// names changed, new beside them and gone, and some of them touched by events.
fn list_at_borders(
    random: &mut Random,
    both: &mut Both,
    folder: &Path,
    style: Style,
) -> Result<&'static str, String> {
    let mut listed = both.children(folder);
    let mut names = both.at_borders(folder);
    let known: Vec<OsString> = listed.keys().cloned().collect();
    for _ in 0..random.below(6) {
        names.push(random.pick(&known).clone());
    }
    let mut keep = BTreeSet::new();
    let mut new = |random: &mut Random, name, listed: &mut Listing| {
        if random.once_in(6) {
            keep.insert(OsString::clone(&name));
        }
        listed.insert(name, some_entry(random));
    };
    for name in names {
        match random.below(8) {
            0 | 1 => new(random, name, &mut listed),
            2 | 3 => drop(listed.remove(&name)), // Dropped: it is gone.
            4 | 5 => {
                let near = varied(random, &name);
                if name_bytes(&near).is_some() {
                    new(random, near, &mut listed);
                }
            }
            6 => {
                let name = some_name(random, Some(&name), style);
                new(random, name, &mut listed);
            }
            _ => {}
        }
    }
    if random.once_in(16) {
        listed.retain(|_, _| random.once_in(2));
    }
    both.list(folder, &listed, &keep)?;
    Ok("listing with changes at the borders of blocks")
}

/// The blocks of a moment, every entry they held then, and answers they gave.
struct Snapshot {
    blocks: Blocks,
    rows: Vec<Row>,
    answers: Vec<(Question, Reply)>,
    /// After how many more steps it is asked again.
    left: usize,
}

impl Snapshot {
    fn compare(&self, counts: &mut Counts) -> Result<(), String> {
        compare_rows(self.blocks.rows(), &self.rows)?;
        for (question, expected) in &self.answers {
            compare_answer(&self.blocks, question, expected, &[3], counts)?;
        }
        counts.add("snapshots", 1);
        Ok(())
    }
}

/// One sequence. An error names the seed, the step and the first difference. All names in
/// it are made up.
fn run(seed: u64, extent: &Extent, counts: &mut Counts) -> Result<(), String> {
    let mut random = Random(seed);
    let mut both = begin(&mut random, seed, extent).map_err(|why| format!("seed {seed}: {why}"))?;
    let fixed = fixed_questions(&mut random);
    let mut snapshot: Option<Snapshot> = None;
    for step in 0..extent.steps {
        if snapshot.is_none() && random.once_in(3) {
            let ask =
                |question: &Question| Ok((question.clone(), both.model.answer(&question.query())?));
            snapshot = Some(Snapshot {
                blocks: both.blocks.clone(),
                rows: both.model.rows().collect(),
                answers: (0..2)
                    .map(|_| ask(random.pick(&fixed)))
                    .collect::<Result<_, String>>()?,
                left: random.below(6),
            });
        }
        let (what, path) = change(&mut random, &mut both, extent, counts)
            .map_err(|why| format!("seed {seed}, step {step}: {why}"))?;
        let context = |why: String| format!("seed {seed}, step {step}, {what}, {path:?}: {why}");

        let is_whole = step % extent.whole_every == 0 || step + 1 == extent.steps;
        both.compare_near(&path, counts).map_err(context)?;
        both.blocks.is_sound().map_err(|why| context(why.into()))?;
        if is_whole {
            both.compare_whole(counts).map_err(context)?;
            for _ in 0..extent.asked_whole {
                let question = random.pick(&fixed);
                let expected = both.model.answer(&question.query())?;
                compare_answer(&both.blocks, question, &expected, &THREADS, counts)
                    .map_err(context)?;
            }
        }
        for _ in 0..extent.asked {
            let text = some_text(&mut random, both.model.entries());
            let question = some_question(&mut random, text);
            let expected = both.model.answer(&question.query())?;
            let threads = *random.pick(&THREADS);
            compare_answer(&both.blocks, &question, &expected, &[threads], counts)
                .map_err(context)?;
        }
        both.compare_looseness(is_whole, counts).map_err(context)?;
        look_up(&mut random, &both, counts).map_err(context)?;

        // No line of the product can make this fault: without `unsafe` nothing changes a
        // block that a snapshot holds. So it is made here.
        if fault::is_on(Fault::SnapshotSeesChange)
            && let Some(then) = &mut snapshot
        {
            then.blocks = both.blocks.clone();
        }
        snapshot = match snapshot {
            Some(then) if then.left == 0 => {
                then.compare(counts)
                    .map_err(|why| context(format!("a snapshot changed: {why}")))?;
                None
            }
            Some(then) => Some(Snapshot {
                left: then.left - 1,
                ..then
            }),
            None => None,
        };
        measure(&both, counts);
        counts.add("steps", 1);
    }
    counts.add("calls that change", both.calls);
    counts.add("changes", both.changes_in_all);
    Ok(())
}

/// A tree with one large folder of names of any length, one of long names, and folders of
/// some hundred children in both; made from rows in every second seed, else by listings.
fn begin(random: &mut Random, seed: u64, extent: &Extent) -> Result<Both, String> {
    let mut both = Both::new();
    let none = BTreeSet::new();
    let top = [("Many", folder()), ("long", folder()), ("many ", folder())];
    let top: Listing = top.map(|(name, entry)| (name.into(), entry)).into();
    both.list(Path::new(""), &top, &none)?;
    let count = extent.children;
    for (name, count, style) in [
        ("Many", count, Style::Mixed),
        ("long", count / 3, Style::Long),
        ("many ", count / 10, Style::Mixed),
    ] {
        let listed = some_children(random, count, style);
        both.list(Path::new(name), &listed, &none)?;
    }
    if seed.is_multiple_of(2) {
        let mut rows: Vec<Row> = both.model.rows().collect();
        rows.reverse(); // Rows may come in any order.
        both.blocks = Blocks::from_rows(rows).map_err(|why| format!("{why:?}"))?;
        both.changes = Some(0);
    }
    Ok(both)
}

/// Names that are there, and some beside them that may not be.
fn look_up(random: &mut Random, both: &Both, counts: &mut Counts) -> Result<(), String> {
    let entries = both.model.entries();
    for _ in 0..4 {
        let known = entries.keys().nth(random.below(entries.len().max(1)));
        let known = known.cloned().unwrap_or("none".into());
        let near = varied(random, known.file_name().unwrap_or(OsStr::new("")));
        for path in [known.with_file_name(near), known.join("a"), known] {
            let (given, expected) = (both.blocks.get(&path), entries.get(&path).copied());
            if given != expected {
                return Err(format!("{path:?} is {given:?} and not {expected:?}"));
            }
            counts.add("names looked up", 1);
        }
    }
    Ok(())
}

fn measure(both: &Both, counts: &mut Counts) {
    counts.most("entries", both.len());
    let list = &both.blocks.list;
    counts.most("blocks", list.len());
    let limits = Limits::USUAL;
    let is_filled_by_names = |bytes: usize, entries: usize| {
        bytes > limits.name_bytes / 2 && entries < limits.entries / 2
    };
    let filled = list
        .iter()
        .filter(|b| is_filled_by_names(b.name_bytes(), b.len()));
    counts.most("blocks filled by names", filled.count());
    let mut children = BTreeMap::<&Path, usize>::new();
    for path in both.model.entries().keys() {
        *children.entry(path.parent().unwrap_or(path)).or_default() += 1;
        let name = path.file_name().map_or(0, OsStr::len);
        counts.most("bytes of a name", name);
        counts.most("names in a path", path.components().count());
    }
    let most = children.values().max().copied().unwrap_or(0);
    counts.most("children of a folder", most);
}

/// Runs the seeds, some at the same time, and ends with the difference in the first of them.
fn run_all(extent: &Extent, threads: u64) -> Result<(), String> {
    let run_some = |first: u64| {
        let mut counts = Counts::default();
        for seed in extent.seeds.clone().filter(|seed| seed % threads == first) {
            run(seed, extent, &mut counts).map_err(|why| (seed, why))?;
        }
        Ok(counts)
    };
    let given: Vec<Result<Counts, (u64, String)>> = if threads == 1 {
        vec![run_some(0)] // On this thread, for which a fault may be on.
    } else {
        std::thread::scope(|scope| {
            let started: Vec<_> = (0..threads)
                .map(|first| scope.spawn(move || run_some(first)))
                .collect();
            let ended = started.into_iter().map(|thread| thread.join());
            let lost = |_| Err((0, "a thread of the check ended early".into()));
            ended.map(|given| given.unwrap_or_else(lost)).collect()
        })
    };
    let mut counts = Counts::default();
    let mut first: Option<(u64, String)> = None;
    for given in given {
        match given {
            Ok(some) => counts.take_in(some),
            Err(wrong) if first.as_ref().is_none_or(|first| wrong.0 < first.0) => {
                first = Some(wrong);
            }
            Err(_) => {}
        }
    }
    if let Some((_, why)) = first {
        return Err(why);
    }
    let (sums, most) = (&counts.sums, &counts.most);
    println!(
        "check at the usual limits, seeds {:?} of {} steps, no difference. Compared after \
         every step: the blocks near the change, the order of all entries, {} made-up questions by \
         one thread and in shares. After every {}th step and the last: every entry and {} \
         more questions in {THREADS:?} threads. In all {sums:?}; at most {most:?}",
        extent.seeds, extent.steps, extent.asked, extent.whole_every, extent.asked_whole,
    );
    Ok(())
}

/// What the gate runs, in some seconds.
const IN_THE_GATE: Extent = Extent {
    seeds: 1..=2,
    steps: 30,
    whole_every: 15,
    asked: 1,
    asked_whole: 4,
    full: 4000,
    children: 1800,
};

#[test]
fn the_blocks_agree_with_the_map_at_the_usual_limits() -> Result<(), String> {
    run_all(&IN_THE_GATE, 1)
}

/// What a fault is found by must be the comparison that is there for it.
#[track_caller]
fn assert_found(fault: Fault, by: &str) {
    let found = fault::with(fault, || run_all(&IN_THE_GATE, 1));
    println!("{fault:?} is found: {found:?}");
    assert!(found.is_err_and(|why| why.contains(by)), "{fault:?}");
}

#[test]
fn a_join_that_loses_an_entry_is_found() {
    assert_found(Fault::JoinLosesOne, ": an entry is ");
}

#[test]
fn an_odd_name_dropped_by_packing_is_found() {
    assert_found(Fault::PackingDropsOddName, ", packing some, ");
}

/// Which entry shows it first is not the same on every system, because the made-up names
/// are not: on Windows it is the largest size, cut to 4294967295, on Linux another. So
/// the size itself is not asked for, only that an entry's details were what differed.
#[test]
fn a_size_cut_to_32_bits_is_found() {
    assert_found(Fault::SizeCut, ": an entry is Some(Row ");
}

#[test]
fn a_snapshot_that_sees_a_later_change_is_found() {
    assert_found(Fault::SnapshotSeesChange, "a snapshot changed");
}

#[test]
fn shares_put_together_in_the_wrong_order_are_found() {
    assert_found(Fault::SharesReversed, " threads: row 0 is ");
}

#[test]
fn a_listing_that_forgets_the_second_block_is_found() {
    assert_found(Fault::SecondBlockForgotten, ": listing ");
}

/// On request, see `docs/verification.md`, section 2.
#[test]
#[ignore = "takes too long for the gate"]
fn the_blocks_agree_with_the_map_at_the_usual_limits_at_length() -> Result<(), String> {
    let (seeds, steps) = asked_for(100, 200)?;
    let extent = Extent {
        seeds,
        steps,
        whole_every: 10,
        asked: 2,
        asked_whole: 10,
        full: 20_000,
        children: 6000,
    };
    let threads = std::thread::available_parallelism().map_or(1, |count| count.get());
    run_all(&extent, (threads as u64 / 2).max(1))
}

/// Trees of 1 to 700 entries, put in as they are sorted and in no order, with one change
/// since the scan: only the bytes can make them loose, and both answers are met.
#[test]
fn a_small_tree_is_loose_when_the_rule_says_so() -> Result<(), String> {
    let mut counts = Counts::default();
    for is_sorted in [true, false] {
        let mut random = Random(9);
        let mut both = Both::new();
        for i in 0..700 {
            let i = if is_sorted {
                i
            } else {
                random.below(1_000_000)
            };
            let path = PathBuf::from(format!("file {i:07}.txt"));
            both.put(&path, some_entry(&mut random))?;
            both.end_scan()?;
            both.put(&path, some_entry(&mut random))?;
            both.compare_looseness(true, &mut counts)?;
        }
    }
    let of = |what| counts.sums.get(what).copied().unwrap_or(0);
    let loose = of("loose by the bytes alone");
    println!("{:?}", counts.sums);
    assert!((100..1200).contains(&loose), "{loose} were loose");
    Ok(())
}
