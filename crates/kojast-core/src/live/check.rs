//! The live rules against a disk made of data, on which random things happen: names come, go and
//! change, folders are shut, looks, listings and watches fail and are well again without a word,
//! events are lost, and listings are read at one moment and arrive at a later one. After every
//! step the disk says what the index and its state may be.
//!
//! As on Linux: each folder has a watch of its own, and only one with a watch has events.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{Change, Event, Listing, Live, Look, Work};
use crate::blocks::random::Random;
use crate::{Entry, Index, Kind, Misfit};

/// What a look, a listing or a watch meets.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fails {
    No,
    Refused,
    Passing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Watch {
    Good,
    /// For a reason that may pass.
    Fails,
    /// There is no room for it.
    Full,
    /// It is there, and what others change has no event.
    Deaf,
}

#[derive(Clone)]
struct Node {
    /// Another one for each thing that is made.
    id: u64,
    entry: Entry,
    is_shut: bool,
    look: Fails,
    listing: Fails,
    watch: Watch,
}

/// An event that was not applied yet.
enum Said {
    Lost,
    Name(PathBuf, Change),
    /// The times or the access of a folder have changed, see [`World::apply_next`].
    Folder(PathBuf),
}

/// A listing that was asked for.
struct Asked {
    folder: PathBuf,
    point: u64,
    /// What it says, once it was read.
    read: Option<Listing>,
}

struct World {
    live: Live,
    random: Random,
    disk: BTreeMap<PathBuf, Node>,
    ids: u64,
    /// Watched folders, and which one was there then.
    watches: BTreeMap<PathBuf, u64>,
    events: VecDeque<Said>,
    asked: Vec<Asked>,
    /// The folders that the rules have open, and the point that counts for each, if one is
    /// awaited; from the work alone. And which were listed since they were opened.
    awaited: BTreeMap<PathBuf, Option<u64>>,
    listed: BTreeSet<PathBuf>,
    is_scan_over: bool,
}

const ROOT: &str = "";

impl World {
    fn new(seed: u64) -> Result<Self, Misfit> {
        let [map, blocks] = Index::both(Vec::new())?;
        let index = if seed.is_multiple_of(4) { map } else { blocks };
        let mut world = World {
            live: Live::over(index),
            random: Random(seed),
            disk: BTreeMap::new(),
            ids: 0,
            watches: BTreeMap::new(),
            events: VecDeque::new(),
            asked: Vec::new(),
            awaited: BTreeMap::new(),
            listed: BTreeSet::new(),
            is_scan_over: false,
        };
        world.make(Path::new(ROOT), Kind::Folder);
        for _ in 0..12 {
            world.change_disk();
        }
        world.events.clear(); // Nothing was watched.
        world.do_work();
        Ok(world)
    }

    fn make(&mut self, path: &Path, kind: Kind) {
        self.ids += 1;
        let entry = Entry {
            kind,
            size: (kind == Kind::File).then_some(self.ids),
            modified: 0,
        };
        let node = Node {
            id: self.ids,
            entry,
            is_shut: false,
            look: Fails::No,
            listing: Fails::No,
            // Not the root: it is asked for each second, and that is the engine's.
            watch: match self.ids > 1 && self.random.once_in(12) {
                true => Watch::Deaf,
                false => Watch::Good,
            },
        };
        self.disk.insert(path.to_path_buf(), node);
    }

    fn is_shut_above(&self, path: &Path) -> bool {
        let mut above = path.ancestors().skip(1);
        above.any(|it| self.disk.get(it).is_some_and(|node| node.is_shut))
    }

    /// The feed says it if the folder that `path` is in is watched.
    fn say(&mut self, path: &Path, change: Option<Change>) {
        let is_heard = |folder: &Path| {
            let id = self.disk.get(folder).map(|node| node.id);
            id.is_some() && self.watches.get(folder).copied() == id
        };
        let is_own = change.is_none() && is_heard(path);
        if is_own || path.parent().is_some_and(is_heard) {
            let path = path.to_path_buf();
            self.events.push_back(match change {
                Some(change) => Said::Name(path, change),
                None => Said::Folder(path),
            });
        }
    }

    /// The path of something that is there, but not the root.
    fn any(&mut self, kind: Option<Kind>) -> Option<PathBuf> {
        let is_right = |node: &Node| kind.is_none_or(|kind| node.entry.kind == kind);
        let all = self.disk.iter().skip(1).filter(|(_, node)| is_right(node));
        let all: Vec<_> = all.map(|(path, _)| path.clone()).collect();
        (!all.is_empty()).then(|| self.random.pick(&all).clone())
    }

    fn remove(&mut self, path: &Path) {
        self.disk.retain(|it, _| !it.starts_with(path));
    }

    fn change_disk(&mut self) {
        match self.random.below(16) {
            0..=5 => self.make_one(),
            6 | 7 => {
                if let Some(path) = self.any(None) {
                    self.say(&path, Some(Change::Vanished));
                    self.remove(&path);
                }
            }
            8..=10 => {
                if let Some(path) = self.any(Some(Kind::File)) {
                    self.ids += 1;
                    let size = Some(self.ids);
                    let is_heard = !self.is_deaf(&path) || self.random.once_in(2);
                    if let Some(node) = self.disk.get_mut(&path) {
                        node.entry.size = size;
                    }
                    if is_heard {
                        self.say(&path, Some(Change::Edited));
                    }
                }
            }
            11 | 12 => {
                if let Some(path) = self.any(Some(Kind::Folder)) {
                    let is_shut = self.random.once_in(2);
                    if let Some(node) = self.disk.get_mut(&path) {
                        node.is_shut = is_shut; // Or only touched, if it was so.
                    }
                    self.say(&path, None);
                }
            }
            13 => self.say(Path::new(ROOT), None),
            14 => self.fail_one(),
            _ => {
                if self.random.once_in(4) {
                    self.events.clear();
                    self.events.push_back(Said::Lost);
                }
            }
        }
    }

    fn is_deaf(&self, path: &Path) -> bool {
        let folder = path.parent().and_then(|folder| self.disk.get(folder));
        folder.is_some_and(|node| node.watch == Watch::Deaf)
    }

    /// Something in a folder, in place of what is there. A folder can come with names in it, of
    /// which nothing is said.
    fn make_one(&mut self) {
        let folder = match self.random.once_in(4) {
            true => None,
            false => self.any(Some(Kind::Folder)),
        };
        let folder = folder.unwrap_or(PathBuf::from(ROOT));
        if folder.components().count() > 2 {
            return;
        }
        let path = folder.join(self.random.pick(&["a", "b", "c", "d"]));
        if self.disk.contains_key(&path) {
            self.say(&path, Some(Change::Vanished));
            self.remove(&path);
        }
        let kind = *self.random.pick(&[Kind::File, Kind::Folder]);
        self.make(&path, kind);
        if kind == Kind::Folder {
            for name in ["a", "b"] {
                if self.random.once_in(2) {
                    self.make(&path.join(name), Kind::File);
                }
            }
        }
        self.say(&path, Some(Change::Appeared));
    }

    /// Nothing is ever said of this.
    fn fail_one(&mut self) {
        let look = *self
            .random
            .pick(&[Fails::No, Fails::Refused, Fails::Passing]);
        let watch = *self.random.pick(&[Watch::Good, Watch::Fails, Watch::Full]);
        let which = self.random.below(3);
        let kind = (which > 0).then_some(Kind::Folder);
        if let Some(node) = self.any(kind).and_then(|path| self.disk.get_mut(&path)) {
            match which {
                0 => node.look = look,
                1 => node.listing = look,
                _ if node.watch == Watch::Deaf => {} // What it is on does not change.
                _ => node.watch = watch,
            }
        }
    }

    fn look(&self, path: &Path) -> Look {
        if self.is_shut_above(path) {
            return Look::Unreadable("shut".into());
        }
        match self.disk.get(path) {
            None => Look::Nothing,
            Some(node) => match node.look {
                Fails::No => Look::Entry(node.entry),
                Fails::Refused => Look::Unreadable("no".into()),
                Fails::Passing => Look::Failed("no".into()),
            },
        }
    }

    fn list(&self, folder: &Path) -> Listing {
        if self.is_shut_above(folder) {
            return Listing::Refused("shut".into());
        }
        let Some(node) = self.disk.get(folder) else {
            return Listing::Gone;
        };
        match node.listing {
            _ if node.entry.kind != Kind::Folder => Listing::Gone,
            _ if node.is_shut => Listing::Refused("shut".into()),
            Fails::Refused => Listing::Refused("no".into()),
            Fails::Passing => Listing::Failed("no".into()),
            Fails::No => {
                let inside = self.disk.keys().filter(|it| it.parent() == Some(folder));
                let name = |path: &PathBuf| path.file_name().map(OsString::from);
                let names = inside.filter_map(|path| Some((name(path)?, self.look(path))));
                Listing::Names(names.collect())
            }
        }
    }

    fn watch(&mut self, folder: &Path) {
        let Some(node) = self.disk.get(folder) else {
            return; // Its event is still to come.
        };
        let is_watched = self.watches.get(folder) == Some(&node.id);
        let is_refused = node.is_shut || self.is_shut_above(folder);
        let (id, watch) = (node.id, node.watch);
        if is_refused || watch == Watch::Fails {
            if self.live.not_watched(folder, "no".into()) {
                self.live.watch_has_failed(folder);
            }
            return;
        }
        if watch != Watch::Full || is_watched {
            self.watches.insert(folder.to_path_buf(), id);
        }
        if watch == Watch::Deaf || watch == Watch::Full && !is_watched {
            self.live.not_watched(folder, "for good".into());
        }
    }

    /// As the engine does it: a look at the root after each failure, before more work is taken.
    fn do_work(&mut self) {
        loop {
            if self.live.has_doubt() {
                self.live.root_is_seen();
            }
            match self.live.next_work() {
                None => return,
                Some(Work::Forget(folder)) => {
                    self.watches.remove(&folder);
                    self.awaited.remove(&folder);
                    self.listed.remove(&folder);
                }
                Some(Work::List(folder, point) | Work::ListLater(folder, point, _)) => {
                    self.watch(&folder);
                    self.awaited.insert(folder.clone(), Some(point));
                    self.asked.push(Asked {
                        folder,
                        point,
                        read: None,
                    });
                }
            }
        }
    }

    fn apply_next(&mut self) -> Result<(), Misfit> {
        let event = match self.events.pop_front() {
            None => return Ok(()),
            Some(Said::Lost) => Event::Lost,
            Some(Said::Name(path, change)) => Event::Name(path, change),
            Some(Said::Folder(path)) => {
                // As `touched` in the feed of Linux: is it the folder that is watched?
                let can_be_watched = |it: &&Node| !it.is_shut && it.watch != Watch::Fails;
                let node = self.disk.get(&path).filter(can_be_watched);
                let is_same = node.is_some_and(|it| self.watches.get(&path) == Some(&it.id));
                let change = match is_same && !self.is_shut_above(&path) {
                    true => Change::Touched,
                    false => Change::Unsure,
                };
                Event::Name(path, change)
            }
        };
        let seen = match &event {
            Event::Name(path, _) => self.look(path),
            Event::Lost => Look::Nothing,
        };
        self.live.apply(event, |_| seen)?;
        self.after();
        Ok(())
    }

    /// Reads a listing that was asked for, or gives one that was read.
    fn go_on_with_a_listing(&mut self) -> Result<(), Misfit> {
        if self.asked.is_empty() {
            return Ok(());
        }
        let nth = self.random.below(self.asked.len());
        if self.asked[nth].read.is_none() {
            let listing = self.list(&self.asked[nth].folder);
            self.asked[nth].read = Some(listing);
            return Ok(());
        }
        let asked = self.asked.swap_remove(nth);
        let Some(listing) = asked.read else {
            return Ok(());
        };
        if self.awaited.get(&asked.folder) == Some(&Some(asked.point)) {
            self.awaited.insert(asked.folder.clone(), None);
            if matches!(listing, Listing::Names(_)) {
                self.listed.insert(asked.folder.clone());
            }
        }
        self.live.listed(&asked.folder, asked.point, listing)?;
        self.after();
        Ok(())
    }

    /// The scan can end with an event or a listing, and before the look at the root that follows.
    fn after(&mut self) {
        let known = self.awaited.keys();
        let mut known: BTreeMap<_, _> = known.map(|it| (it, self.listed.contains(it))).collect();
        for work in &self.live.work {
            match work {
                Work::Forget(folder) => {
                    known.remove(folder);
                }
                Work::List(folder, _) | Work::ListLater(folder, ..) => {
                    known.entry(folder).or_insert(false);
                }
            }
        }
        self.is_scan_over |= known.values().all(|is_listed| *is_listed);
        self.do_work();
    }

    fn is_quiet(&self) -> bool {
        self.events.is_empty() && self.awaited.values().all(Option::is_none)
    }

    /// What an engine would say.
    fn is_complete(&self) -> bool {
        let live = &self.live;
        let is_named =
            !(live.refused.is_empty() && live.failed.is_empty() && live.unwatched.is_empty());
        live.scanned && self.events.is_empty() && live.waiting() == 0 && !is_named
    }

    /// Whether the index may be wrong at `path`: it or a folder above it is named, or waits.
    fn is_excused(&self, path: &Path) -> bool {
        path.ancestors().any(|it| {
            self.live.refused.contains_key(it)
                || self.live.failed.contains_key(it)
                || self.live.unwatched.contains_key(it)
                || self.awaited.get(it).is_some_and(Option::is_some)
        })
    }

    /// The paths at which the index is not as the disk, or where a change would not be seen.
    fn wrong(&self) -> BTreeSet<PathBuf> {
        let rows = self.live.index().rows();
        let index: BTreeMap<_, _> = rows.map(|row| (row.path, row.entry)).collect();
        let is_wrong = |path: &&PathBuf| {
            let node = self.disk.get(*path);
            let is_same = path.as_os_str().is_empty()
                || index.get(*path).copied() == node.map(|node| node.entry);
            let is_unseen = node.is_some_and(|node| {
                node.entry.kind == Kind::Folder && self.watches.get(*path) != Some(&node.id)
                    || node.watch == Watch::Deaf
                        && node.entry.kind == Kind::Folder
                        && !self.live.unwatched.contains_key(path)
            });
            !is_same || is_unseen
        };
        let all = self.disk.keys().chain(index.keys());
        all.filter(is_wrong).cloned().collect()
    }

    /// What must be so after every step.
    fn check(&self) -> Result<(), String> {
        let (live, awaited) = (&self.live, self.awaited.values().flatten().count());
        if live.waiting() != awaited {
            return Err(format!("{} wait and not {awaited}", live.waiting()));
        }
        if live.scanned != self.is_scan_over {
            return Err(format!("the first scan is over: {}", self.is_scan_over));
        }
        let wrong = self.wrong();
        if self.is_complete() && !wrong.is_empty() {
            return Err(format!("complete and live, and wrong at {wrong:?}"));
        }
        let unsaid = wrong.iter().find(|path| !self.is_excused(path));
        match unsaid.filter(|_| self.events.is_empty()) {
            Some(path) => Err(format!("nothing is said of {}", path.display())),
            None => Ok(()),
        }
    }

    /// All that can pass has passed, and the folder above the root is well again.
    fn heal(&mut self) {
        for node in self.disk.values_mut() {
            (node.look, node.listing, node.is_shut) = (Fails::No, Fails::No, false);
            if node.watch == Watch::Fails {
                node.watch = Watch::Good;
            }
        }
        let touched = Said::Name(PathBuf::new(), Change::Touched);
        self.events.push_back(touched);
    }

    /// After [`World::heal`], when nothing is left to do: only folders without a watch for good
    /// are named, and only below them is anything old.
    fn check_healed(&self) -> Result<(), String> {
        let live = &self.live;
        if !(live.refused.is_empty() && live.failed.is_empty()) {
            return Err(format!("still named: {:?} {:?}", live.refused, live.failed));
        }
        let is_named = |path: &Path| live.unwatched.contains_key(path);
        let is_below_one = |path: &Path| path.ancestors().skip(1).any(is_named);
        for path in live.unwatched.keys().filter(|path| !is_below_one(path)) {
            let watch = self.disk.get(path).map(|node| node.watch);
            // It may have been full when it was watched, and have room now.
            if watch.is_none() {
                return Err(format!("{} is not there and named", path.display()));
            }
        }
        let is_right = live.unwatched.is_empty() == self.is_complete();
        let wrong = self.wrong();
        match wrong.iter().find(|path| !path.ancestors().any(is_named)) {
            Some(path) => Err(format!("still wrong at {}", path.display())),
            None if !is_right => Err("not complete, and nothing is named".into()),
            None => Ok(()),
        }
    }
}

/// How many steps ended so, over all seeds.
#[derive(Debug, Default)]
struct Met {
    complete: usize,
    /// Complete but for folders that have no watch for good.
    only_degraded: usize,
    /// The index was wrong, no event waited, and it was said.
    excused: usize,
    /// The first scan was over while a folder waited.
    over_and_waiting: usize,
    healed_whole: usize,
}

impl Met {
    fn add(&mut self, world: &World) {
        let live = &world.live;
        let is_waiting = live.waiting() > 0;
        let is_named = !(live.refused.is_empty() && live.failed.is_empty());
        let has_event = !world.events.is_empty();
        self.complete += usize::from(world.is_complete());
        let is_degraded = !live.unwatched.is_empty() && live.scanned;
        self.only_degraded += usize::from(is_degraded && !is_named && !is_waiting && !has_event);
        self.excused += usize::from(!has_event && !world.wrong().is_empty());
        self.over_and_waiting += usize::from(live.scanned && is_waiting);
    }

    fn is_all(&self, seeds: usize) -> bool {
        let all = [
            self.complete,
            self.only_degraded,
            self.excused,
            self.over_and_waiting,
            self.healed_whole,
        ];
        all.into_iter().all(|count| count >= seeds / 4)
    }
}

fn run(seed: u64, steps: usize, met: &mut Met) -> Result<(), String> {
    let misfit = |e: Misfit| format!("{e:?}");
    let mut world = World::new(seed).map_err(misfit)?;
    for round in 0..3 {
        for step in 0..steps {
            let at = |why: String| format!("seed {seed}, round {round}, step {step}: {why}");
            match world.random.below(6) {
                0 | 1 => world.change_disk(),
                2 | 3 => world.apply_next().map_err(misfit)?,
                _ => world.go_on_with_a_listing().map_err(misfit)?,
            }
            world.check().map_err(at)?;
            met.add(&world);
        }
        world.heal();
        for count in 0.. {
            if world.is_quiet() {
                break;
            }
            let at = |why| format!("seed {seed}, round {round}, healing {count}: {why}");
            match world.events.is_empty() {
                true => world.go_on_with_a_listing().map_err(misfit)?,
                false => world.apply_next().map_err(misfit)?,
            }
            world.check().map_err(at)?;
            if count > 10_000 {
                return Err(at("it does not come to rest".into()));
            }
        }
        let at = |why: String| format!("seed {seed}, round {round}, healed: {why}");
        world.check_healed().map_err(at)?;
        met.healed_whole += usize::from(world.is_complete());
    }
    Ok(())
}

/// `KOJAST_CHECK_SEEDS` and `KOJAST_CHECK_STEPS` give other numbers.
#[test]
fn whatever_happens_the_index_is_right_or_says_where_it_may_not_be() -> Result<(), String> {
    let number = |name: &str, usual: usize| match std::env::var(name) {
        Ok(text) => text.parse().map_err(|why| format!("{name}: {why}")),
        Err(_) => Ok(usual),
    };
    let seeds = number("KOJAST_CHECK_SEEDS", 300)?;
    let steps = number("KOJAST_CHECK_STEPS", 80)?;
    let (mut met, mut wrong) = (Met::default(), Vec::new());
    for seed in 0..seeds as u64 {
        wrong.extend(run(seed, steps, &mut met).err());
    }
    println!("{seeds} seeds of 3 times {steps} steps met {met:?}");
    let first = &wrong[..wrong.len().min(5)];
    assert!(wrong.is_empty(), "{} are wrong: {first:#?}", wrong.len());
    // Or the check could be green because nothing it is about ever came up.
    assert!(met.is_all(seeds), "{met:?} in {seeds} seeds");
    Ok(())
}
