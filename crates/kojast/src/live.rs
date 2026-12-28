//! Keeping the index true while the disk changes. Data in, decisions out: this file
//! reads no files and starts no threads. `watch.rs` does the reading it asks for,
//! and a `feed` reports the events.
//!
//! # The ordering rule
//!
//! 1. **An event is a hint, not a fact.** It says that a name may mean something
//!    else now. What goes into the index is what is on the disk when the event is
//!    applied, never what the event claims. Nothing there means: no entry.
//! 2. **Events are applied one at a time, in the order of the feed.** If the disk
//!    changes again after we looked, that change has an event of its own, later in
//!    the feed, and we look again.
//! 3. **A folder is watched first and listed second**, so a change is either in the
//!    listing or in the feed after it, or both.
//! 4. **A listing has a point in the feed: the moment it was asked for. It loses to
//!    any later event for that folder, name by name.** A listing read before a
//!    delete but applied after it therefore cannot bring the file back: the listing
//!    says nothing about names an event has touched since that point. Names no event
//!    touched are taken from the listing, and names it does not have are removed.
//! 5. **A name that may now be another folder is read again with all below it.**
//!    Listings of it that are still on their way are void, and its watches are given
//!    up and made anew, because a moved folder changes the path of every watch below.
//!    The same is done from the root after the feed has lost events.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::ops::Bound;
use std::path::{Path, PathBuf};

use crate::{Entry, Kind};

/// Names directly in the root that start with this are sync markers: a test makes
/// one and waits until the feed has delivered it (`docs/matches.md`, decision 8).
/// They are ordinary entries otherwise.
const MARKER: &str = ".kojast-sync-";

/// What a feed can say. Paths are relative to the root; the root itself is empty.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "only the Linux feed is built so far")
)]
pub enum Event {
    /// Something happened to this name.
    Name(PathBuf, Change),
    /// Any number of events, anywhere under the root, are missing at this point.
    Lost,
}

/// What happened to a name. The kinds differ only in how much is read again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "only the Linux feed is built so far")
)]
pub enum Change {
    /// It was made here or moved here. A folder is read again with all below it.
    Appeared,
    /// It was deleted or moved away. If a folder is there again, as `Appeared`.
    Vanished,
    /// It may be another folder, or one that can or cannot be listed now. As
    /// `Appeared`, but no proof that a sync marker was created.
    Unsure,
    /// Contents, size or time changed. A known folder is not read again.
    Edited,
}

/// What is on the disk under one name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    Nothing,
    Entry(Entry),
    /// Something is there, but its details cannot be read.
    Unreadable(String),
}

/// What came of listing a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listing {
    Names(Vec<(OsString, Look)>),
    /// There is no such folder now.
    Gone,
    Refused(String),
}

/// What has to be done outside, in this order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Work {
    /// Stop watching this one folder.
    Forget(PathBuf),
    /// Watch this folder, then list it, and give the listing back with this point.
    List(PathBuf, u64),
}

/// A folder that is being watched.
struct Open {
    /// The point in the feed its listing belongs to.
    point: u64,
    /// Until the listing is applied: the names that events have touched since.
    waiting: Option<BTreeSet<OsString>>,
}

/// The index of one root, and what is still to be done to make it true.
#[derive(Default)]
pub struct Live {
    pub entries: BTreeMap<PathBuf, Entry>,
    pub refused: BTreeMap<PathBuf, String>,
    pub failed: BTreeMap<PathBuf, String>,
    /// Folders whose changes are not seen. While there is one, nothing is live.
    pub unwatched: BTreeMap<PathBuf, String>,
    /// How many times the feed has lost events.
    pub lost: u64,
    /// How many events have been applied.
    pub events: u64,
    /// The last sync marker whose creation came through the feed.
    pub marker: Option<OsString>,
    /// The root itself is no longer there.
    pub root_is_gone: bool,
    /// The first scan is over: at some moment no folder was waiting to be listed.
    pub scanned: bool,
    open: BTreeMap<PathBuf, Open>,
    /// How many folders in `open` wait for their listing.
    waiting: usize,
    /// Goes up with every event and every listing asked for, so it orders them.
    point: u64,
    work: VecDeque<Work>,
}

/// A stand-in: applies whatever arrives, whenever it arrives.
impl Live {
    pub fn new() -> Self {
        let mut live = Live::default();
        live.read_again(Path::new(""));
        live
    }

    pub fn next_work(&mut self) -> Option<Work> {
        self.work.pop_front()
    }

    pub fn waiting(&self) -> usize {
        self.waiting
    }

    pub fn apply(&mut self, event: Event, look: impl FnOnce(&Path) -> Look) {
        if let Event::Name(path, _) = event {
            let seen = look(&path);
            self.put(path, seen);
        }
    }

    pub fn listed(&mut self, folder: &Path, _point: u64, listing: Listing) {
        if let Listing::Names(names) = listing {
            for (name, look) in names {
                self.put(folder.join(name), look);
            }
        }
    }

    fn put(&mut self, path: PathBuf, seen: Look) {
        match seen {
            Look::Entry(entry) => {
                if entry.kind == Kind::Folder {
                    self.read_again(&path);
                }
                self.entries.insert(path, entry);
            }
            _ => drop(self.entries.remove(&path)),
        }
    }

    fn read_again(&mut self, folder: &Path) {
        self.point += 1;
        self.work.push_back(Work::List(folder.into(), self.point));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(size: u64) -> Look {
        Look::Entry(Entry {
            kind: Kind::File,
            size: Some(size),
            modified: 0,
        })
    }

    fn folder() -> Look {
        Look::Entry(Entry {
            kind: Kind::Folder,
            size: None,
            modified: 0,
        })
    }

    fn names(names: &[(&str, Look)]) -> Listing {
        let names = names.iter().map(|(n, look)| ((*n).into(), look.clone()));
        Listing::Names(names.collect())
    }

    fn event(live: &mut Live, path: &str, change: Change, now: Look) {
        live.apply(Event::Name(system(path), change), |_| now);
    }

    fn system(path: &str) -> PathBuf {
        path.split('/').collect()
    }

    /// Takes all the work; returns the points of the listings asked for.
    fn asked(live: &mut Live) -> BTreeMap<PathBuf, u64> {
        let mut lists = BTreeMap::new();
        while let Some(work) = live.next_work() {
            match work {
                Work::List(folder, point) => drop(lists.insert(folder, point)),
                Work::Forget(folder) => drop(lists.remove(&folder)),
            }
        }
        lists
    }

    fn point(live: &mut Live, path: &str) -> u64 {
        asked(live).get(&system(path)).copied().unwrap_or(0)
    }

    fn paths(live: &Live) -> Vec<String> {
        let shown = |p: &PathBuf| p.to_string_lossy().replace('\\', "/");
        live.entries.keys().map(shown).collect()
    }

    /// An index whose root was listed and held `listing`.
    fn live_with(listing: &[(&str, Look)]) -> Live {
        let mut live = Live::new();
        let root = point(&mut live, "");
        live.listed(Path::new(""), root, names(listing));
        live
    }

    #[test]
    fn a_listing_loses_to_a_later_delete() {
        let mut live = Live::new();
        let root = point(&mut live, "");
        event(&mut live, "a", Change::Vanished, Look::Nothing);
        live.listed(
            Path::new(""),
            root,
            names(&[("a", file(1)), ("b", file(1))]),
        );
        assert_eq!(paths(&live), ["b"]);
        assert_eq!(live.waiting(), 0);
    }

    #[test]
    fn a_listing_loses_to_a_later_create_and_a_later_edit() {
        let mut live = Live::new();
        let root = point(&mut live, "");
        event(&mut live, "new", Change::Appeared, file(1));
        event(&mut live, "edited", Change::Edited, file(9));
        live.listed(Path::new(""), root, names(&[("edited", file(1))]));
        assert_eq!(paths(&live), ["edited", "new"]);
        assert_eq!(live.entries[Path::new("edited")].size, Some(9));
    }

    #[test]
    fn a_listing_wins_over_what_was_known_before_it() {
        let mut live = live_with(&[("gone", file(1)), ("d", folder())]);
        let d = point(&mut live, "d");
        live.listed(Path::new("d"), d, names(&[("x", file(1))]));
        live.apply(Event::Lost, |_| Look::Nothing);
        assert_eq!((live.lost, live.waiting()), (1, 1), "not live after a loss");
        let root = point(&mut live, "");
        live.listed(Path::new(""), root, names(&[("new", file(1))]));
        assert_eq!(paths(&live), ["new"]);
        assert_eq!(live.waiting(), 0);
    }

    #[test]
    fn after_a_loss_every_known_folder_is_read_again() {
        let mut live = live_with(&[("d", folder())]);
        let d = point(&mut live, "d");
        live.listed(Path::new("d"), d, names(&[("x", file(1))]));
        live.apply(Event::Lost, |_| Look::Nothing);
        let root = point(&mut live, "");
        // An edit of a folder that is about to be read again must not hide it.
        event(&mut live, "d", Change::Edited, folder());
        live.listed(Path::new(""), root, names(&[("d", folder())]));
        let d = point(&mut live, "d");
        live.listed(Path::new("d"), d, names(&[]));
        assert_eq!(paths(&live), ["d"]);
    }

    #[test]
    fn a_listing_of_a_folder_that_was_replaced_is_void() {
        let mut live = live_with(&[("d", folder())]);
        let old = point(&mut live, "d");
        event(&mut live, "d", Change::Vanished, folder());
        let new = point(&mut live, "d");
        assert!(new > old);
        live.listed(Path::new("d"), old, names(&[("stale", file(1))]));
        assert_eq!((paths(&live), live.waiting()), (vec!["d".into()], 1));
        live.listed(Path::new("d"), new, names(&[("fresh", file(1))]));
        assert_eq!(paths(&live), ["d", "d/fresh"]);
    }

    #[test]
    fn a_folder_that_leaves_takes_everything_below_it() {
        let mut live = live_with(&[("d", folder()), ("d-not-below", file(1))]);
        let d = point(&mut live, "d");
        live.listed(Path::new("d"), d, names(&[("e", folder())]));
        let e = point(&mut live, "d/e");
        event(&mut live, "d", Change::Vanished, Look::Nothing);
        let forgotten: Vec<Work> = std::iter::from_fn(|| live.next_work()).collect();
        assert_eq!(
            forgotten,
            [Work::Forget("d".into()), Work::Forget(system("d/e"))]
        );
        live.listed(&system("d/e"), e, names(&[("late", file(1))]));
        event(&mut live, "d/e/late", Change::Edited, file(1));
        assert_eq!(paths(&live), ["d-not-below"]);
        assert_eq!(live.waiting(), 0);
    }

    #[test]
    fn a_folder_that_becomes_something_else_is_emptied() {
        let mut live = live_with(&[("d", folder())]);
        let d = point(&mut live, "d");
        live.listed(Path::new("d"), d, names(&[("x", file(1))]));
        event(&mut live, "d", Change::Appeared, file(3));
        assert_eq!(paths(&live), ["d"]);
    }

    #[test]
    fn nothing_stays_or_arrives_below_a_refused_folder() {
        let mut live = live_with(&[("d", folder())]);
        let d = point(&mut live, "d");
        live.listed(Path::new("d"), d, names(&[("x", file(1))]));
        event(&mut live, "d", Change::Unsure, folder());
        let d = point(&mut live, "d");
        live.listed(Path::new("d"), d, Listing::Refused("no".into()));
        event(&mut live, "d/y", Change::Appeared, file(1));
        assert_eq!(paths(&live), ["d"]);
        assert_eq!(live.refused.len(), 1);
        // Access comes back.
        event(&mut live, "d", Change::Unsure, folder());
        let d = point(&mut live, "d");
        live.listed(Path::new("d"), d, names(&[("x", file(1))]));
        assert_eq!(paths(&live), ["d", "d/x"]);
        assert!(live.refused.is_empty());
    }

    #[test]
    fn an_unreadable_entry_is_a_problem_until_it_is_read_or_gone() {
        let bad = || Look::Unreadable("no".into());
        let mut live = live_with(&[("a", bad()), ("b", bad())]);
        assert_eq!((live.failed.len(), live.entries.len()), (2, 0));
        event(&mut live, "a", Change::Edited, file(1));
        event(&mut live, "b", Change::Vanished, Look::Nothing);
        assert_eq!((live.failed.len(), live.entries.len()), (0, 1));
    }

    #[test]
    fn only_a_created_event_in_the_root_proves_a_marker() {
        let mut live = live_with(&[(".kojast-sync-1", file(0)), ("d", folder())]);
        let d = point(&mut live, "d");
        live.listed(Path::new("d"), d, names(&[]));
        event(&mut live, ".kojast-sync-1", Change::Edited, file(0));
        event(&mut live, "d/.kojast-sync-1", Change::Appeared, file(0));
        assert_eq!(live.marker, None);
        event(&mut live, ".kojast-sync-2", Change::Appeared, file(0));
        assert_eq!(live.marker, Some(".kojast-sync-2".into()));
        assert!(live.entries.contains_key(Path::new(".kojast-sync-2")));
    }

    #[test]
    fn a_root_that_is_gone_is_said_and_its_entries_stay() {
        let mut live = live_with(&[("a", file(1))]);
        event(&mut live, "", Change::Unsure, Look::Nothing);
        let root = point(&mut live, "");
        live.listed(Path::new(""), root, Listing::Gone);
        assert!(live.root_is_gone);
        assert_eq!(paths(&live), ["a"]);
    }
}
