//! Keeping the index true while the disk changes. Data in, decisions out: this file
//! reads no files and starts no threads. `engine.rs` does the reading it asks for,
//! and a `feed` reports the events.
//!
//! # The ordering rule
//!
//! 1. **An event is a hint, not a fact.** It says that a name may mean something
//!    else now. What goes into the index is what is on the disk when the event is
//!    applied, never what the event claims. Nothing there means: no entry. By the
//!    time an event arrives the disk is as it says, or newer
//!    (`what_an_event_says_is_already_so_on_the_disk`).
//! 2. **Events are applied one at a time, in the order of the feed.** If the disk
//!    changes again after we looked, that change has an event of its own, later in
//!    the feed, and we look again. Whoever makes the changes, they come in their order
//!    (`changes_by_several_threads_at_once_come_in_order_before_a_later_one`). Events
//!    may be joined, but not with one that was read already
//!    (`equal_events_in_a_row_are_joined_until_they_are_read`,
//!    `a_look_at_the_last_event_of_a_file_sees_its_final_size_and_time`). And looking
//!    makes no events without end (`looking_at_files_and_folders_is_not_reported`,
//!    `looking_again_at_what_has_not_changed_is_not_reported`).
//! 3. **A folder is watched first and listed second**, so a change is either in the
//!    listing or in the feed after it, or both.
//! 4. **A listing has a point in the feed: the moment it was asked for. It loses to
//!    any later event for that folder, name by name.** A listing read before a
//!    delete but applied after it therefore cannot bring the file back: the listing
//!    says nothing about names an event has touched since that point. Names no event
//!    touched are taken from the listing, and names it does not have are removed: a
//!    name that nothing happened to is in every listing
//!    (`a_listing_during_changes_has_every_name_that_did_not_change`). In the same way,
//!    a listing that says the folder may not be listed loses to any later event about
//!    the folder itself: on Windows that event can be the only sign that it may be
//!    listed again, and the folder is then asked for once more. A refusal also loses to
//!    a later `Touched` or `Unsure` of a folder above it, because access to that one
//!    decides too; not to an `Edited` one, or each file made in a folder on Windows,
//!    which edits it, would have all that waits below asked for twice. **An error that
//!    is neither "gone" nor a refusal is no listing:** it says nothing about any name.
//!    What is known stays, and the folder is asked for again, at a new point, three
//!    times at the most. Then it is given up: closed with all below, as after a refusal,
//!    but with its entries kept, and named. It is asked for once more by each event
//!    about it and each touch of a folder above it, and in full after a loss and, one
//!    time until it is listed, by the next listing of any folder that succeeds. For the
//!    root there may be none of these, as nothing below it is open, so it is asked for
//!    again and again (`ask_for_root`), and so is one that was refused or is not watched. The same error for the details of one name: what
//!    is known of it stays, it is named, and its folder is listed again once, later.
//!    That listing, or an event, has its details and ends the naming, or it stays named.
//!    An event whose look failed knows nothing that is newer than a listing. So if its
//!    folder awaits one, which skips the name, a later one follows, and if a folder is gone
//!    whose own look had failed, its parent is listed: no event is still to come.
//! 5. **A name that may now be another folder is read again with all below it.**
//!    Listings of it that are still on their way are void, and its watches are given
//!    up and made anew, because a moved folder changes the path of every watch below.
//!    The same is done from the root after the feed has lost events.
//! 6. **A folder that is still the same is listed again by itself.** Its watch and all
//!    below it stay. A listed child that is known as a folder is not read again: had it
//!    become another one, its name would have an event of its own (rules 1 and 2). What
//!    could not be read or watched below it is asked for again, because the reason may
//!    have been this folder. Not so a folder without a watch for good: the table of watches is
//!    full, or its file system does not report every change. It stays named, and for a name that
//!    fails in it, it is listed by itself as well. A folder that is not open, or that was touched
//!    and has no watch itself, is read again by rule 5 instead: there is nothing to keep, or it
//!    can have changed without a word. If a listing of it is awaited, that is done after it.
//!    After a reading by rule 5 the children are not open, so a listing by this rule does not
//!    make that reading less deep.
//! 7. **What has failed is asked for again when a look above it succeeds, once for each
//!    failure.** The cause may be above it, even above the root, and no event says that it has
//!    passed. This is so for a name, a listing and a watch, whether refused or not, and whoever
//!    made the look. A look at the root that begins after the failure is enough
//!    (`root_is_seen`), so whoever does the reading makes one after each failure (`has_doubt`).
//!    A folder whose listing is on its way waits for that, so that its watch and its listing are
//!    asked for as one. What fails again then has a reason of its own, and stands, also through
//!    `Edited` events, or a program that goes on writing there would keep the index behind. Only
//!    if such an event has the new listing skip the name, one more follows. It is
//!    a new failure after any other event, or if a look above it had failed since: when that one succeeds, all that
//!    is named below is asked for, as after a touch. For the root that failed this comes as a
//!    `Touched`, whoever looked. A folder without a watch for good is no such failure. A name
//!    whose later listing was dropped, because a folder above is read in depth, has not had its
//!    new try: if it fails in that reading, that is a new failure.

#[cfg(test)]
mod check;

use std::collections::btree_map::Entry as MapEntry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::keys::{below, directly_in};
use crate::{Entry, Index, Kind, Misfit, ProblemsByPath, fault};

/// Names directly in the root that start with this are sync markers: a test makes
/// one and waits until the feed has delivered it (`docs/matches.md`, decision 8).
/// They are ordinary entries otherwise.
const MARKER: &str = ".kojast-sync-";

/// How long to wait before a folder whose listing failed is asked for again, each time.
const PAUSES: [Duration; 3] = [
    Duration::from_millis(50),
    Duration::from_millis(250),
    Duration::from_millis(1000),
];

/// What a feed can say. Paths are relative to the root; the root itself is empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Something happened to this name.
    Name(PathBuf, Change),
    /// Any number of events, anywhere under the root, are missing at this point.
    Lost,
}

/// What happened to a name. The kinds differ only in how much is read again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// It was made here or moved here. A folder is read again with all below it.
    Appeared,
    /// It was deleted or moved away. If a folder is there again, as `Appeared`.
    Vanished,
    /// It may be another folder, or one that can or cannot be listed now. As
    /// `Appeared`, but no proof that a sync marker was created.
    Unsure,
    /// It is a folder and still the same one, but its times or access changed, or
    /// something happened to a name in it and nobody can tell which.
    Touched,
    /// Contents, size or time changed. A known folder is not read again.
    Edited,
}

/// What is on the disk under one name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    /// Nothing is there.
    Nothing,
    /// This is there.
    Entry(Entry),
    /// Something is there, but its details may not be read.
    Unreadable(String),
    /// An error that says nothing about what is there: what is known stays.
    Failed(String),
}

/// What came of listing a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listing {
    /// The names in it, and what is under each.
    Names(Vec<(OsString, Look)>),
    /// There is no such folder now.
    Gone,
    /// It may not be listed.
    Refused(String),
    /// An error that says nothing about the folder.
    Failed(String),
}

/// What has to be done outside, in this order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Work {
    /// Stop watching this one folder.
    Forget(PathBuf),
    /// Watch this folder, then list it, and give the listing back with this point.
    List(PathBuf, u64),
    /// The same, but list it only when this time has passed. Watch it at once.
    ListLater(PathBuf, u64, Duration),
}

/// A folder that is being watched.
struct Open {
    /// The point in the feed its listing belongs to.
    point: u64,
    /// Until the listing is applied: the names that events have touched since. The listing
    /// skips them, because their events brought newer facts. That is so only if the look
    /// succeeded. One that failed brought none, so it must also set `later`, or nothing would
    /// ever say what is there.
    waiting: Option<BTreeSet<OsString>>,
    /// An event about the folder itself came while its listing was awaited. A refusal does
    /// not stand then.
    touched: bool,
    /// The point of its last touch, or 0. A refusal of a folder below that was asked for
    /// before it does not stand either. That folder looks here, so that a touch need not
    /// look at all that is open below.
    last_touch: u64,
    /// The folder was touched while its listing was awaited: one more is to follow.
    once_more: bool,
    /// It was not listed since it was opened, so nobody knows what is in it.
    is_new: bool,
    later: Later,
    tries: Tries,
}

/// The listing of a folder that follows, after a pause, when the details of a name in it could
/// not be read. There is one at a time, however many names fail.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Later {
    No,
    /// It is the one that is awaited.
    Awaited,
    /// It is to be asked for when the awaited one has come.
    Owed,
}

/// How often a folder has failed to be listed. Rule 4.
#[derive(Clone, Copy, Default)]
struct Tries {
    /// Since it was last listed or given up.
    failed: u8,
    /// It was given up before, and has had the round that follows a listing that succeeds.
    is_last_round: bool,
}

/// What can fail of one path. One says nothing of the others.
#[derive(Clone, Copy)]
enum Part {
    Details,
    Listing,
    Watch,
    /// Not a failure of its own: a listing that was to have the details skipped the name, so one
    /// more was asked for. Only among what was asked for again.
    Skipped,
}

/// Paths, and which parts of each have failed.
#[derive(Default)]
struct Failures(BTreeMap<PathBuf, [bool; 4]>);

impl Failures {
    fn has(&self, path: &Path, part: Part) -> bool {
        self.0.get(path).is_some_and(|parts| parts[part as usize])
    }

    fn add(&mut self, path: &Path, part: Part) {
        self.0.entry(path.to_path_buf()).or_default()[part as usize] = true;
    }

    fn remove(&mut self, path: &Path, part: Part) {
        if let Some(parts) = self.0.get_mut(path) {
            parts[part as usize] = false;
            if *parts == [false; 4] {
                self.0.remove(path);
            }
        }
    }

    /// Forgets `path` and all below it.
    fn forget(&mut self, path: &Path) {
        for path in below(&self.0, path) {
            self.0.remove(&path);
        }
    }

    /// Forgets all below `path`, but not `path`.
    fn forget_below(&mut self, path: &Path) {
        let own = self.0.remove(path);
        self.forget(path);
        self.0.extend(own.map(|parts| (path.to_path_buf(), parts)));
    }
}

/// The index of one root, and what is still to be done to make it true.
#[derive(Default)]
pub struct Live {
    index: Index,
    /// Folders that may not be listed, and why.
    pub refused: ProblemsByPath,
    /// What else could not be read, and why.
    pub failed: ProblemsByPath,
    /// Folders whose changes are not seen, or that were given up with something known below
    /// them, which may be old by now. While there is one, nothing is live.
    pub unwatched: ProblemsByPath,
    /// How many times the feed has lost events.
    pub lost: u64,
    /// How many events have been applied.
    pub events: u64,
    /// The last sync marker whose creation came through the feed.
    pub marker: Option<OsString>,
    /// The root itself is no longer there.
    pub root_is_gone: bool,
    /// Why the root was in `unwatched` when it was last asked for anew, until it is listed.
    root_was_named: Option<String>,
    /// The first scan is over: at some moment every folder had been listed, or could not be. One
    /// may have waited to be listed again, or a name that goes on failing would keep it from ending.
    pub scanned: bool,
    open: BTreeMap<PathBuf, Open>,
    /// Folders that were given up. Each is in `unwatched`, or in `failed` if nothing is
    /// known below it. None is in `open`. With [`Tries::is_last_round`].
    given_up: BTreeMap<PathBuf, bool>,
    /// Those of `unwatched` whose watch failed for a reason that may pass, or that were touched
    /// since. The others were given up, or have no watch for good.
    watch_failed: Failures,
    /// Those that are asked for once more when a listing succeeds, and perhaps some that
    /// are no longer given up.
    owed: BTreeSet<PathBuf>,
    /// Rule 7: what has failed and was not asked for again since.
    to_ask: Failures,
    /// Rule 7: what was asked for again, until it succeeds. If it fails now, that stands.
    asked_again: Failures,
    /// Something has failed since [`Live::has_doubt`] was last called.
    has_doubt: bool,
    /// The point of the last listing that was given out by [`Live::next_work`].
    given_out: u64,
    /// How many folders in `open` wait for their listing.
    waiting: usize,
    /// How many folders in `open` are new.
    unlisted: usize,
    /// Goes up with every event and every listing asked for, so it orders them.
    point: u64,
    work: VecDeque<Work>,
}

impl Live {
    /// An empty index that asks for its root to be listed.
    pub fn new() -> Self {
        Live::over(Index::default())
    }

    /// The same with this index, which is empty and says what holds the entries.
    pub fn over(index: Index) -> Self {
        let mut live = Live {
            index,
            ..Live::default()
        };
        live.read_again(Path::new(""));
        live
    }

    /// Every entry, by path relative to the root.
    pub fn index(&self) -> &Index {
        &self.index
    }

    /// The next thing to do outside, if any.
    pub fn next_work(&mut self) -> Option<Work> {
        let next = self.work.pop_front();
        if let Some(Work::List(_, point) | Work::ListLater(_, point, _)) = &next {
            self.given_out = *point;
        }
        next
    }

    /// How many folders wait to be listed.
    pub fn waiting(&self) -> usize {
        self.waiting
    }

    /// Whether there is an entry at `path` that every event until now was applied to: its folder
    /// was listed since it was opened, as it is anew after a loss, and no look at it has failed.
    pub fn is_settled(&self, path: &Path) -> bool {
        let folder = path.parent().and_then(|folder| self.open.get(folder));
        folder.is_some_and(|open| !open.is_new)
            && !self.failed.contains_key(path)
            && self.index.get(path).is_some()
    }

    /// Applies the next event of the feed. `look` reads one path from the disk; it
    /// is called now, after the event was received (rule 1). An error means that the index
    /// cannot be true any more.
    pub fn apply(&mut self, event: Event, look: impl FnOnce(&Path) -> Look) -> Result<(), Misfit> {
        self.apply_one(event, look)?;
        // An event can take away the last folder that was not listed; no listing follows then.
        self.see_if_scanned()
    }

    fn apply_one(&mut self, event: Event, look: impl FnOnce(&Path) -> Look) -> Result<(), Misfit> {
        self.point += 1;
        self.events += 1;
        let (path, change) = match event {
            Event::Name(path, change) => (path, change),
            Event::Lost => {
                self.lost += 1;
                self.given_up.clear(); // All of it is read as if for the first time.
                self.starts_anew(Path::new(""));
                self.read_again(Path::new(""));
                return Ok(());
            }
        };
        let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
            match change {
                Change::Edited => {}
                Change::Touched => self.touch(Path::new("")),
                _ => {
                    self.starts_anew(Path::new(""));
                    self.read_again(Path::new(""));
                }
            }
            return Ok(());
        };
        if let Some(itself) = self.open.get_mut(&path) {
            itself.touched = itself.waiting.is_some(); // Rule 4, for a refusal.
        }
        // A folder that is not open is unknown, refused, or about to be read again.
        // In the last case it will be listed after this moment and so after the
        // change; in the others nothing below it belongs in the index.
        let Some(open) = self.open.get_mut(folder) else {
            return Ok(());
        };
        if let Some(touched) = &mut open.waiting
            && !fault::LISTING_WINS
        {
            touched.insert(name.to_os_string()); // Rule 4. If the look fails, see below.
        }
        let is_marker = name.as_encoded_bytes().starts_with(MARKER.as_bytes());
        if is_marker && change == Change::Appeared && folder.as_os_str().is_empty() {
            self.marker = Some(name.to_os_string());
        }
        let was_open = self.open.contains_key(&path);
        let again = !matches!(change, Change::Edited | Change::Touched);
        if change != Change::Edited {
            self.starts_anew(&path);
        }
        let standing = self.standing(&path);
        let seen = look(&path);
        let is_awaited = |open: &Open| open.waiting.is_some();
        let is_unseen = matches!(seen, Look::Failed(_) | Look::Unreadable(_));
        let has_failed = matches!(seen, Look::Failed(_)) && !fault::PASSING_IS_REFUSAL;
        let is_new_error = self.put(&path, seen, again)?;
        if is_unseen {
            self.stand_again(&path, standing);
            self.has_failed(&path, Part::Details);
            // Rule 7: the awaited listing was the new try, and skips the name now. One more, and
            // not one for each event.
            if standing == [true, false] && self.open.get(folder).is_some_and(is_awaited) {
                self.asked_again.add(&path, Part::Skipped);
                self.list_later(folder);
            }
        }
        // If it was not open, it is by now, and read again (rule 5).
        if change == Change::Touched && was_open && self.open.contains_key(&path) {
            self.touch(&path);
        }
        // While a listing is awaited, that one skips the name, so an old error counts too.
        if is_new_error || has_failed && self.open.get(folder).is_some_and(is_awaited) {
            self.list_later(folder);
        }
        Ok(())
    }

    /// Rule 6. `folder` is the same as before, but its times or access changed, or one of
    /// its names.
    fn touch(&mut self, folder: &Path) {
        if fault::TOUCH_IS_NOTHING {
            return;
        }
        if !fault::REFUSAL_BELOW_STANDS {
            self.ask_for_what_was_refused_below(folder);
        }
        // What waited for a look is asked for now: all that is named, and `folder` itself.
        self.to_ask.forget_below(folder);
        let is_awaited = |open: &Open| open.waiting.is_some();
        let is_unwatched = self.unwatched.contains_key(folder);
        if is_unwatched && !self.open.get(folder).is_some_and(is_awaited) {
            self.read_again(folder); // Names in it can have changed without an event.
            return;
        }
        if is_unwatched {
            // The same once the listing has come: the watch was refused before this touch.
            self.watch_failed.add(folder, Part::Watch);
        }
        self.list_again(folder);
    }

    /// The reason may have been `folder`, which has changed, or can be seen again.
    fn ask_for_what_was_refused_below(&mut self, folder: &Path) {
        self.starts_anew(folder);
        let is_below = |path: &PathBuf| path != folder;
        if let Some(open) = self.open.get_mut(folder) {
            open.last_touch = self.point;
        }
        let mut shut = below(&self.refused, folder);
        shut.extend(below(&self.watch_failed.0, folder));
        shut.extend(below(&self.given_up, folder));
        shut.sort();
        let mut last: Option<PathBuf> = None;
        for path in shut.into_iter().filter(is_below) {
            // With one of them all below it is read again.
            if last.as_ref().is_none_or(|last| !path.starts_with(last)) {
                self.read_again(&path);
                last = Some(path);
            }
        }
        let failed = below(&self.failed, folder);
        let folders = failed.iter().filter_map(|path| path.parent());
        for path in folders.collect::<BTreeSet<_>>() {
            // If it is not open, it is about to be read or nothing below it is known.
            if path.starts_with(folder) && path != folder && self.open.contains_key(path) {
                self.list_again(path);
            }
        }
    }

    /// Rule 7: `part` of `path` has failed. If it was asked for again already, that stands. For
    /// the root there is `ask_for_root`.
    fn has_failed(&mut self, path: &Path, part: Part) {
        self.has_doubt = true;
        if !path.as_os_str().is_empty() && !self.asked_again.has(path, part) {
            self.to_ask.add(path, part);
        }
    }

    fn has_succeeded(&mut self, path: &Path, part: Part) {
        self.to_ask.remove(path, part);
        self.asked_again.remove(path, part);
        if matches!(part, Part::Details) {
            self.asked_again.remove(path, Part::Skipped);
        }
    }

    /// Whether the details of `path` were asked for again, and whether that was skipped. For who
    /// has the path forgotten because it has no entry now: see `stand_again`.
    fn standing(&self, path: &Path) -> [bool; 2] {
        [Part::Details, Part::Skipped].map(|part| self.asked_again.has(path, part))
    }

    fn stand_again(&mut self, path: &Path, standing: [bool; 2]) {
        for (part, stands) in [Part::Details, Part::Skipped].into_iter().zip(standing) {
            if stands {
                self.asked_again.add(path, part);
            }
        }
    }

    /// Something has changed at `path`, so what fails there or below it from now on is a new
    /// failure.
    fn starts_anew(&mut self, path: &Path) {
        self.asked_again.forget(path);
    }

    /// Whether something has failed since this was last asked. Then the root is to be looked at,
    /// and before any more work is taken: what is not given out by then need not be asked twice.
    pub fn has_doubt(&mut self) -> bool {
        std::mem::take(&mut self.has_doubt)
    }

    /// Rule 7: a look at the root has succeeded that began after all that failed until now.
    pub fn root_is_seen(&mut self) {
        let to_ask = std::mem::take(&mut self.to_ask).0;
        let mut last: Option<&Path> = None;
        for (path, parts) in &to_ask {
            let [_, listing, watch, _] = *parts;
            // With one of them all below it is read again.
            let is_asked = last.is_some_and(|last| path.starts_with(last));
            let is_folder = (listing || watch) && !is_asked;
            if is_folder && self.is_on_its_way(path) {
                self.to_ask
                    .0
                    .insert(path.clone(), [false, listing, watch, false]);
            }
            for part in [Part::Details, Part::Listing, Part::Watch] {
                if parts[part as usize] && !self.to_ask.has(path, part) {
                    self.asked_again.add(path, part);
                }
            }
            if !is_folder || self.to_ask.0.contains_key(path) {
                continue;
            }
            // Else it is no longer known, or waits for one above it.
            let is_known = self.open.contains_key(path)
                || self.refused.contains_key(path)
                || self.unwatched.contains_key(path)
                || self.given_up.contains_key(path);
            if is_known && !self.is_still_to_be_read(path, None) {
                self.read_again(path);
                last = Some(path);
            }
        }
        for (path, _) in to_ask.iter().filter(|(_, [details, ..])| *details) {
            let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
                continue;
            };
            if !self.open.contains_key(folder) {
                self.starts_anew(path); // A folder above is read again, and at once.
            } else if !self.is_still_to_be_read(folder, Some(name)) {
                self.list_later(folder);
            }
        }
    }

    /// Whether a listing of `folder` was given out and has not come.
    fn is_on_its_way(&self, folder: &Path) -> bool {
        let is_given_out = |open: &Open| open.waiting.is_some() && open.point <= self.given_out;
        self.open.get(folder).is_some_and(is_given_out)
    }

    /// Whether a listing of `folder` was asked for and not given out, so that it will be read
    /// after now; and if there is a `name`, whether it will count for that.
    fn is_still_to_be_read(&self, folder: &Path, name: Option<&OsStr>) -> bool {
        let Some(open) = self.open.get(folder) else {
            return false;
        };
        let counts = |touched: &BTreeSet<OsString>| name.is_none_or(|name| !touched.contains(name));
        open.point > self.given_out && open.waiting.as_ref().is_some_and(counts)
    }

    /// Asks for `folder` to be listed and nothing below it; if a listing is awaited, once
    /// more after that. For one that is not open or may be watched now, the whole of it is read.
    fn list_again(&mut self, folder: &Path) {
        match self.open.get_mut(folder) {
            Some(open) if open.waiting.is_some() => {
                (open.touched, open.once_more) = (true, true);
            }
            Some(_) if !self.watch_failed.has(folder, Part::Watch) => {
                self.ask(folder, Tries::default(), None, Later::No);
            }
            _ => self.read_again(folder),
        }
    }

    /// For a name in `folder` whose details could not be read: a listing has them again,
    /// unless the cause is still there. Always after a pause, so that the cause has time to
    /// pass and names that go on failing do not have the folder listed without a break.
    fn list_later(&mut self, folder: &Path) {
        let Some(open) = self.open.get_mut(folder) else {
            return; // It is about to be read, or nothing below it is known.
        };
        if open.waiting.is_some() {
            open.later = Later::Owed;
            return;
        }
        if self.watch_failed.has(folder, Part::Watch) {
            self.close(folder); // To be watched again too, and read in depth.
        }
        let pause = PAUSES.last().copied();
        self.ask(folder, Tries::default(), pause, Later::Awaited);
    }

    /// What a new listing of a folder owes if it takes the place of the last one.
    fn still_owed(open: Option<&Open>) -> Later {
        match open.map(|open| open.later) {
            None | Some(Later::No) => Later::No,
            Some(Later::Awaited | Later::Owed) => Later::Owed,
        }
    }

    /// Applies the listing of `folder` that was asked for at `point`. An error is one as for
    /// [`apply`](Live::apply).
    pub fn listed(&mut self, folder: &Path, point: u64, listing: Listing) -> Result<(), Misfit> {
        let Some(open) = self.open.get_mut(folder) else {
            return Ok(()); // Rule 5: no longer wanted.
        };
        if open.point != point && !fault::VOID_COUNTS {
            return Ok(()); // Rule 5: a newer listing has been asked for.
        }
        let Some(touched) = open.waiting.take() else {
            return Ok(());
        };
        let (is_touched, once_more) = (open.touched, open.once_more);
        let tries = open.tries;
        self.waiting -= 1;
        let listing = match listing {
            Listing::Failed(why) if fault::PASSING_IS_REFUSAL => Listing::Refused(why),
            listing => listing,
        };
        match listing {
            Listing::Names(names) => {
                if folder.as_os_str().is_empty() {
                    self.root_was_named = None;
                }
                open.tries = Tries::default();
                self.unlisted -= usize::from(std::mem::take(&mut open.is_new));
                let is_owed = std::mem::replace(&mut open.later, Later::No) == Later::Owed;
                let has_new_errors = self.reconcile(folder, &touched, names)?;
                self.has_succeeded(folder, Part::Listing);
                match self.unwatched.contains_key(folder) {
                    false => self.has_succeeded(folder, Part::Watch),
                    // It may have waited for this listing.
                    true => self.has_doubt |= self.to_ask.has(folder, Part::Watch),
                }
                if tries.failed > 0 {
                    self.ask_for_what_was_refused_below(folder); // Rule 7.
                }
                if is_owed || has_new_errors {
                    self.list_later(folder); // It does for a touch as well.
                } else if once_more {
                    self.list_again(folder);
                }
                self.ask_for_what_was_given_up();
            }
            Listing::Gone if folder.as_os_str().is_empty() => self.root_is_gone = true,
            Listing::Gone => {
                // The event that says what is there now is still on its way, unless its look
                // has failed. Then only a listing of the parent can say it.
                let has_failed = self.failed.contains_key(folder);
                self.remove(folder);
                if let Some(parent) = folder.parent().filter(|_| has_failed) {
                    self.list_later(parent);
                }
            }
            // Rule 4: it may be listable since that event. Another refusal with no
            // event before it stands, so this does not go on without end.
            Listing::Refused(_) if is_touched || self.is_touched_above(folder, point) => {
                self.read_again(folder);
            }
            Listing::Failed(why) => self.not_listed(folder, tries, &why),
            Listing::Refused(why) => {
                self.close(folder);
                for name in self.index.clear_below(folder) {
                    self.forget(&folder.join(name));
                }
                // Names without an entry. What is wrong with its own details still is.
                for path in below(&self.failed, folder) {
                    if path != folder {
                        self.failed.remove(&path);
                    }
                }
                self.to_ask.forget_below(folder);
                self.asked_again.forget_below(folder);
                self.has_failed(folder, Part::Listing);
                self.refused.insert(folder.to_path_buf(), why.clone());
                if folder.as_os_str().is_empty() {
                    // No parent will report that it can be listed again.
                    self.unwatched.insert(PathBuf::new(), why);
                }
            }
        }
        self.see_if_scanned()
    }

    /// The end of the first scan, if this is it. The depths in the index are checked first, so
    /// that no index with a wrong one is ever called live (`docs/decisions.md`, K74).
    fn see_if_scanned(&mut self) -> Result<(), Misfit> {
        if !self.scanned && self.unlisted == 0 {
            self.index.scan_is_over()?;
            self.scanned = true;
        }
        Ok(())
    }

    /// Packs so many blocks if the index is loose, or is being packed. Whether more is to be
    /// done. An error is one as for [`apply`](Live::apply).
    pub fn pack_some(&mut self, blocks: usize) -> Result<bool, Misfit> {
        Ok(self.index.is_loose() && !self.index.pack_some(blocks)?)
    }

    /// Whether a folder above `folder` was touched after `point`.
    fn is_touched_above(&self, folder: &Path, point: u64) -> bool {
        let above = folder.ancestors().skip(1);
        above
            .filter_map(|path| self.open.get(path))
            .any(|open| open.last_touch > point)
    }

    /// Rule 4: the listing of `folder` failed, and that says nothing about it.
    fn not_listed(&mut self, folder: &Path, mut tries: Tries, why: &str) {
        tries.failed += 1;
        self.has_doubt = true;
        if usize::from(tries.failed) <= PAUSES.len() {
            let later = Self::still_owed(self.open.get(folder));
            if self.watch_failed.has(folder, Part::Watch) {
                self.close(folder); // To be watched again too, and read in depth.
            }
            self.ask(folder, tries, pause_after(tries.failed), later);
            return;
        }
        self.close(folder);
        let why = format!("could not be listed, asked {} times: {why}", tries.failed);
        // No parent will report that the root can be listed again. And an error of its own
        // details stays in `failed`: that it can be listed again will not end that one.
        let is_failed = self.failed.contains_key(folder);
        let named = match self.index.has_below(folder) || is_failed || folder.as_os_str().is_empty()
        {
            true => &mut self.unwatched,
            false => &mut self.failed,
        };
        named.insert(folder.to_path_buf(), why);
        self.has_failed(folder, Part::Listing);
        self.given_up
            .insert(folder.to_path_buf(), tries.is_last_round);
        if !tries.is_last_round {
            self.owed.insert(folder.to_path_buf());
        }
    }

    /// A listing has succeeded, so whatever made others fail may have passed.
    fn ask_for_what_was_given_up(&mut self) {
        for folder in std::mem::take(&mut self.owed) {
            if self.given_up.contains_key(&folder) {
                self.read_again(&folder);
                if let Some(open) = self.open.get_mut(&folder) {
                    open.tries = Tries {
                        failed: 0,
                        is_last_round: true,
                    };
                }
            }
        }
    }

    /// Whether the root is not watched, for whatever reason, and no listing of it is awaited.
    /// Then no event can have it asked for, and if it was not listed, nothing below it is
    /// open and no other listing can.
    pub fn root_is_left_alone(&self) -> bool {
        let root = Path::new("");
        let is_awaited = self.open.get(root).is_some_and(|it| it.waiting.is_some());
        self.unwatched.contains_key(root) && !is_awaited
    }

    /// Why the root was named in `unwatched`, while it is asked for anew and is not named there:
    /// nobody knows yet whether that has passed. Only for those who are told of it.
    pub fn root_is_tried(&self) -> Option<&str> {
        let is_named = self.unwatched.contains_key(Path::new(""));
        self.root_was_named.as_deref().filter(|_| !is_named)
    }

    /// Whether the root was listed, so that only its watch can be missing.
    pub fn root_is_open(&self) -> bool {
        self.open.contains_key(Path::new(""))
    }

    /// Asks for the root anew if it is left alone. To be called now and then while it is.
    pub fn ask_for_root(&mut self) {
        if self.root_is_left_alone() {
            self.read_again(Path::new(""));
        }
    }

    /// `folder` could not be watched. Ignored, and then this says `false`, if the folder is not
    /// open: it was closed since it was to be watched, so nobody would end the naming, and
    /// what is read of it may have no folder in the index any more.
    pub fn not_watched(&mut self, folder: &Path, why: String) -> bool {
        let is_open = self.open.contains_key(folder);
        if is_open {
            self.unwatched.insert(folder.to_path_buf(), why);
        }
        is_open
    }

    /// The watch of `folder`, which was just said to be missing, failed for a reason that may
    /// have passed when a look above it succeeds (rule 7).
    pub fn watch_has_failed(&mut self, folder: &Path) {
        self.watch_failed.add(folder, Part::Watch);
        self.has_failed(folder, Part::Watch);
    }

    /// Makes the names directly in `folder` those of its listing, except the ones
    /// touched by later events (rule 4). Whether an error came with one that had none.
    fn reconcile(
        &mut self,
        folder: &Path,
        touched: &BTreeSet<OsString>,
        names: Vec<(OsString, Look)>,
    ) -> Result<bool, Misfit> {
        let (mut listed, mut errors) = (BTreeMap::new(), Vec::new());
        // A name that is there twice has what was seen last.
        let names = BTreeMap::from_iter(names).into_iter();
        for (name, look) in names.filter(|(name, _)| !touched.contains(name)) {
            match look {
                Look::Nothing => {}
                Look::Entry(entry) => drop(listed.insert(name, entry)), // Dropped: it is new.
                error => errors.push((name, error)),
            }
        }
        let is_passing =
            |look: &Look| matches!(look, Look::Failed(_)) && !fault::PASSING_IS_REFUSAL;
        let passing = errors.iter().filter(|(_, look)| is_passing(look));
        let failed = passing.map(|(name, _)| name.clone()).collect();
        // Rule 7. What follows forgets a name that has no entry any more.
        let paths = errors.iter().map(|(name, _)| folder.join(name));
        let standing: Vec<_> = paths.map(|path| self.standing(&path)).collect();
        for name in self.index.set_children(folder, &listed, touched, &failed)? {
            self.forget(&folder.join(name));
        }
        // An old error stands if the listing says nothing of the name, or the same again. The
        // name may have no entry, so the index does not know it, and did not say that it went.
        let mut seen_again = Vec::new();
        for path in directly_in(&self.failed, folder) {
            match path.file_name() {
                Some(name) if touched.contains(name) || failed.contains(name) => {}
                Some(name) if listed.contains_key(name) => {
                    self.failed.remove(&path);
                    self.has_succeeded(&path, Part::Details);
                    let is_folder = listed.get(name).is_some_and(|it| it.kind == Kind::Folder);
                    if is_folder && self.open.contains_key(&path) {
                        seen_again.push(path);
                    }
                }
                _ => self.forget(&path),
            }
        }
        let mut has_new_errors = false;
        for ((name, error), standing) in errors.into_iter().zip(standing) {
            let path = folder.join(name);
            has_new_errors |= self.put(&path, error, false)?;
            self.stand_again(&path, standing);
            self.has_failed(&path, Part::Details);
        }
        let folders = listed.iter().filter(|(_, it)| it.kind == Kind::Folder);
        for path in folders.map(|(name, _)| folder.join(name)) {
            if !self.open.contains_key(&path) {
                self.read_again(&path);
            }
        }
        for path in seen_again {
            self.ask_for_what_was_refused_below(&path); // Rule 7.
        }
        Ok(has_new_errors)
    }

    /// Makes the index say what was seen at `path`. With `again`, a folder there is
    /// read again even if it is known. Whether that was an error that may pass, and
    /// nothing was wrong with `path` before.
    fn put(&mut self, path: &Path, seen: Look, again: bool) -> Result<bool, Misfit> {
        let is_folder = |entry: Option<Entry>| entry.is_some_and(|it| it.kind == Kind::Folder);
        match seen {
            Look::Nothing => self.remove(path),
            // Rule 4, for the details of one entry: what was known of it stays, and all that
            // is below it.
            Look::Failed(why) if !fault::PASSING_IS_REFUSAL => {
                // If its listing was given up, that may be all that `failed` says of it.
                let is_only_listing =
                    self.given_up.contains_key(path) && !self.unwatched.contains_key(path);
                let is_new = is_only_listing || !self.failed.contains_key(path);
                let is_shut = again || !self.open.contains_key(path);
                if is_shut && is_folder(self.index.get(path)) {
                    self.read_again(path);
                }
                self.failed.insert(path.to_path_buf(), why);
                return Ok(is_new);
            }
            Look::Unreadable(why) | Look::Failed(why) => {
                self.remove(path);
                self.failed.insert(path.to_path_buf(), why);
            }
            Look::Entry(entry) => {
                let was = self.index.put(path, entry)?;
                let is_seen_again = self.failed.contains_key(path);
                self.failed.remove(path);
                self.has_succeeded(path, Part::Details);
                if entry.kind != Kind::Folder && is_folder(was) {
                    self.forget(path);
                }
                let again = again && !fault::NOT_READ_AGAIN;
                if entry.kind == Kind::Folder && (again || !self.open.contains_key(path)) {
                    self.read_again(path);
                } else if entry.kind == Kind::Folder && is_seen_again {
                    self.ask_for_what_was_refused_below(path); // Rule 7.
                }
            }
        }
        Ok(false)
    }

    /// Removes `path` and everything below it.
    fn remove(&mut self, path: &Path) {
        self.index.remove(path);
        self.forget(path);
    }

    /// `path` is no folder any more, or not there: nothing is known or asked about it and all
    /// below it. The index has been told.
    fn forget(&mut self, path: &Path) {
        self.close(path);
        for problems in [&mut self.refused, &mut self.failed] {
            for path in below(problems, path) {
                problems.remove(&path);
            }
        }
        self.to_ask.forget(path);
        self.asked_again.forget(path);
    }

    /// Asks for `folder` to be watched and listed anew (rule 5). What is known below
    /// it stays until the listings correct it, and nothing is live before that.
    fn read_again(&mut self, folder: &Path) {
        // Not set back, or a folder that is touched in a loop would never be given up.
        let given_up = self.given_up.get(folder).copied();
        let is_unwatched = self.unwatched.contains_key(folder);
        let open = self.close(folder);
        let later = Self::still_owed(open.as_ref());
        let mut tries = open.map_or(Tries::default(), |open| open.tries);
        let mut pause = pause_after(tries.failed);
        if let Some(is_last_round) = given_up {
            // Once and at once. With four tries for each event, a folder that fails for good
            // where much happens would keep the index behind.
            tries = Tries {
                failed: u8::try_from(PAUSES.len()).unwrap_or(u8::MAX),
                is_last_round,
            };
            pause = None;
            if !is_unwatched {
                self.failed.remove(folder);
            }
        }
        self.refused.remove(folder);
        self.ask(folder, tries, pause, later);
    }

    /// Asks for a listing of `folder`, which must not wait for one, at a new point.
    fn ask(&mut self, folder: &Path, tries: Tries, pause: Option<Duration>, later: Later) {
        self.point += 1;
        let mut open = Open {
            point: self.point,
            waiting: Some(BTreeSet::new()),
            touched: false,
            last_touch: 0,
            once_more: false,
            is_new: true,
            later,
            tries,
        };
        // One search of `open` for both, as this is done for each folder of a scan.
        match self.open.entry(folder.to_path_buf()) {
            MapEntry::Vacant(place) => {
                self.unlisted += 1;
                place.insert(open);
            }
            MapEntry::Occupied(mut place) => {
                (open.last_touch, open.is_new) = (place.get().last_touch, place.get().is_new);
                place.insert(open);
            }
        }
        self.waiting += 1;
        let folder = folder.to_path_buf();
        self.work.push_back(match pause {
            None => Work::List(folder, self.point),
            Some(pause) => Work::ListLater(folder, self.point, pause),
        });
    }

    /// Gives up the watches of `folder` and all below it, and voids their listings. Nothing
    /// there is named as unwatched any more: whoever closes it says what is so now.
    /// Returns what was known of `folder` itself, so that a scan need not search for it again.
    fn close(&mut self, folder: &Path) -> Option<Open> {
        let mut own = None;
        for path in below(&self.open, folder) {
            if let Some(open) = self.open.remove(&path) {
                self.waiting -= usize::from(open.waiting.is_some());
                self.unlisted -= usize::from(open.is_new);
                if open.later != Later::No {
                    // Rule 7: the names it was for have not had their new try.
                    for name in directly_in(&self.failed, &path) {
                        self.asked_again.remove(&name, Part::Details);
                        self.asked_again.remove(&name, Part::Skipped);
                    }
                }
                if path == folder {
                    own = Some(open);
                }
            }
            self.work.push_back(Work::Forget(path));
        }
        for path in below(&self.unwatched, folder) {
            if path.as_os_str().is_empty() {
                self.root_was_named = self.unwatched.get(&path).cloned();
            }
            self.unwatched.remove(&path);
        }
        self.watch_failed.forget(folder);
        for path in below(&self.given_up, folder) {
            self.given_up.remove(&path);
        }
        own
    }
}

/// How long to wait before a folder that has failed so many times is asked for again.
fn pause_after(failed: u8) -> Option<Duration> {
    usize::from(failed)
        .checked_sub(1)
        .and_then(|nth| PAUSES.get(nth))
        .copied()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::keys::VISITS;

    impl Live {
        #[track_caller]
        fn take_event(&mut self, event: Event, look: impl FnOnce(&Path) -> Look) {
            assert_eq!(self.apply(event, look), Ok(()));
        }

        #[track_caller]
        fn take_listing(&mut self, folder: &Path, point: u64, listing: Listing) {
            assert_eq!(self.listed(folder, point, listing), Ok(()));
        }
    }

    /// For the check of the blocks: this index after a listing of `folder`, and all else that
    /// the rule did. Everything in the folder was refused before, which shows what it forgets.
    pub fn reconciled(
        index: Index,
        folder: &Path,
        touched: &BTreeSet<OsString>,
        names: &[(OsString, Look)],
    ) -> Result<(Index, String), Misfit> {
        let paths = index.rows().map(|row| row.path);
        let inside = paths.filter(|path| path.parent() == Some(folder));
        let mut refused = ProblemsByPath::default();
        inside.for_each(|path| refused.insert(path, "no".into()));
        let mut live = Live {
            refused,
            index,
            ..Live::default()
        };
        let is_new = live.reconcile(folder, touched, names.to_vec())?;
        let (refused, failed, work) = (live.refused, live.failed, live.work);
        let rest = format!("{is_new}, refused {refused:?}, failed {failed:?}, {work:?}");
        Ok((live.index, rest))
    }

    /// The visits since this was last called.
    fn visits() -> usize {
        VISITS.with(Cell::take)
    }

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
        live.take_event(Event::Name(system(path), change), |_| now);
    }

    fn system(path: &str) -> PathBuf {
        path.split('/').collect()
    }

    /// Takes all the work; returns the points of the listings asked for.
    fn asked(live: &mut Live) -> BTreeMap<PathBuf, u64> {
        let mut lists = BTreeMap::new();
        while let Some(work) = live.next_work() {
            match work {
                Work::List(folder, point) | Work::ListLater(folder, point, _) => {
                    lists.insert(folder, point);
                }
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
        live.index.rows().map(|row| shown(&row.path)).collect()
    }

    /// An index whose root was listed and held `listing`.
    fn live_with(listing: &[(&str, Look)]) -> Live {
        let mut live = Live::new();
        let root = point(&mut live, "");
        live.take_listing(Path::new(""), root, names(listing));
        live
    }

    /// [`live_with`], over the map and over the blocks.
    fn both_with(listing: &[(&str, Look)]) -> Result<[Live; 2], Misfit> {
        let over = |index| {
            let mut live = Live::over(index);
            fill(&mut live, "", names(listing));
            live
        };
        Ok(Index::both(Vec::new())?.map(over))
    }

    /// No folder may stay named as refused that is not there. The loss makes every listing before
    /// it void, so only that of the folder above can say it.
    #[test]
    fn a_refused_folder_that_vanished_during_a_loss_is_not_named() -> Result<(), Misfit> {
        for mut live in both_with(&[("d", folder())])? {
            fill(&mut live, "d", Listing::Refused("no".into()));
            assert_eq!(live.refused.len(), 1);
            live.take_event(Event::Lost, |_| Look::Nothing);
            fill(&mut live, "", names(&[]));
            assert!(live.refused.is_empty() && live.waiting() == 0);
            assert_eq!(paths(&live), [""; 0]);
        }
        Ok(())
    }

    /// X35, fourth point: what was refused below it is not in the index any more.
    #[test]
    fn a_refusal_ends_the_naming_of_what_was_refused_below() -> Result<(), Misfit> {
        for mut live in both_with(&[("d", folder())])? {
            fill(&mut live, "d", names(&[("e", folder())]));
            fill(&mut live, "d/e", names(&[("f", folder())]));
            fill(&mut live, "d/e/f", Listing::Refused("no".into()));
            live.take_event(Event::Name("d".into(), Change::Unsure), |_| folder());
            fill(&mut live, "d", Listing::Refused("no".into()));
            assert_eq!(live.refused.keys().collect::<Vec<_>>(), [Path::new("d")]);
            assert_eq!((paths(&live), live.waiting()), (vec!["d".into()], 0));
        }
        Ok(())
    }

    /// A name that is made again while the folder is read can be in its listing twice.
    #[test]
    fn the_last_that_a_listing_says_of_a_name_counts() -> Result<(), Misfit> {
        let unreadable = || Look::Unreadable("no".into());
        for (last, failed) in [(Look::Nothing, 0), (unreadable(), 1)] {
            for mut live in both_with(&[("d", folder())])? {
                let twice = [("x", file(1)), ("e", folder())];
                let then = [("x", last.clone()), ("e", last.clone()), ("y", file(2))];
                fill(&mut live, "d", names(&[&twice[..], &then].concat()));
                assert_eq!(paths(&live), ["d", "d/y"]);
                assert_eq!((live.failed.len(), live.waiting()), (2 * failed, 0));
                // And the other way round.
                live.take_event(Event::Lost, |_| Look::Nothing);
                fill(&mut live, "", names(&[("d", folder())]));
                fill(
                    &mut live,
                    "d",
                    names(&[("x", last.clone()), ("x", file(1))]),
                );
                assert_eq!(paths(&live), ["d", "d/x"]);
                assert!(live.failed.is_empty());
            }
        }
        Ok(())
    }

    /// X35, third point: such a name is in no index, so only `failed` knows of it.
    #[test]
    fn a_failed_name_without_an_entry_goes_when_a_listing_lacks_it() -> Result<(), Misfit> {
        for failed in [Look::Failed("no".into()), Look::Unreadable("no".into())] {
            for mut live in both_with(&[("gone", failed.clone()), ("now", failed)])? {
                assert_eq!((live.failed.len(), live.index.len()), (2, 0));
                live.take_event(Event::Lost, |_| Look::Nothing);
                fill(&mut live, "", names(&[("now", file(1))]));
                assert!(live.failed.is_empty(), "{:?}", live.failed);
                assert_eq!(paths(&live), ["now"]);
            }
        }
        Ok(())
    }

    /// Such a folder was closed, or was never known. Named all the same it would be read again
    /// by the next touch above it, and what is in it has no folder in the index: the only way
    /// found to a [`Misfit`] on a disk without odd names.
    #[test]
    fn a_folder_that_is_not_open_is_not_named_as_unwatched() -> Result<(), Misfit> {
        for mut live in both_with(&[("d", folder())])? {
            fill(&mut live, "d", names(&[]));
            assert!(!live.not_watched(&system("gone/x"), "no".into()));
            assert!(live.unwatched.is_empty(), "{:?}", live.unwatched);
            event(&mut live, "", Change::Touched, folder());
            assert_eq!(lists(&mut live), [""]);
            assert!(live.not_watched(&system("d"), "no".into()));
            assert_eq!(live.unwatched.len(), 1);
        }
        Ok(())
    }

    /// Nothing else would say that it is gone, so the index would never be live again. It is
    /// made by hand: no way to it is known.
    #[test]
    fn a_name_without_an_entry_is_forgotten_whole_when_a_listing_lacks_it() -> Result<(), Misfit> {
        for is_open in [false, true] {
            for mut live in both_with(&[("x", Look::Failed("no".into()))])? {
                match is_open {
                    true => live.read_again(Path::new("x")),
                    false => live.unwatched.insert("x".into(), "no".into()),
                }
                fill(&mut live, "", names(&[]));
                assert!(live.failed.is_empty(), "{:?}", live.failed);
                assert!(live.unwatched.is_empty(), "{:?}", live.unwatched);
                assert_eq!(live.waiting(), 0, "open: {is_open}");
            }
        }
        Ok(())
    }

    /// X35, fifth point. No disk has such a name, but the blocks can say of it that it is too
    /// long, so it shows that an event passes a misfit on as a listing does.
    #[test]
    fn a_misfit_is_passed_on() -> Result<(), Misfit> {
        let [_, mut live] = both_with(&[])?;
        let long = "n".repeat(70_000);
        let event = Event::Name(long.clone().into(), Change::Appeared);
        let too_long = Err(Misfit::TooLong(long.into()));
        assert_eq!(live.apply(event, |_| file(1)), too_long);
        for mut live in both_with(&[("d", folder())])? {
            let d = point(&mut live, "d");
            let given = live.listed("d".as_ref(), d, names(&[("a/b", file(1))]));
            let path = Path::new("d").join("a/b");
            assert_eq!(given, Err(Misfit::NoFolder(path)));
        }
        Ok(())
    }

    /// Everything asked for, as it is.
    fn work(live: &mut Live) -> Vec<Work> {
        std::iter::from_fn(|| live.next_work()).collect()
    }

    /// The folders asked to be listed, in order.
    fn lists(live: &mut Live) -> Vec<String> {
        asked(live)
            .keys()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    /// Lists `path`, which must be asked for.
    #[track_caller]
    fn fill(live: &mut Live, path: &str, listing: Listing) {
        let point = point(live, path);
        assert!(point > 0, "{path:?} is not asked for");
        live.take_listing(&system(path), point, listing);
    }

    /// `d` with the file `x` and the folder `e`, which has the file `y`; all listed.
    fn tree() -> Live {
        let mut live = live_with(&[("d", folder())]);
        fill(&mut live, "d", names(&[("e", folder()), ("x", file(1))]));
        fill(&mut live, "d/e", names(&[("y", file(1))]));
        assert_eq!((live.waiting(), work(&mut live)), (0, vec![]));
        live
    }

    #[test]
    fn a_touched_folder_is_listed_again_by_itself() {
        for (path, listing) in [
            ("d", names(&[("e", folder()), ("x", file(1))])),
            ("", names(&[("d", folder())])),
        ] {
            let mut live = tree();
            event(&mut live, path, Change::Touched, folder());
            let work = work(&mut live);
            let point = live.point;
            assert_eq!(work, [Work::List(system(path), point)]);
            assert_eq!(live.waiting(), 1);
            live.take_listing(&system(path), point, listing);
            assert_eq!((live.next_work(), live.waiting()), (None, 0));
            assert_eq!(paths(&live), ["d", "d/e", "d/e/y", "d/x"]);
        }
    }

    #[test]
    fn a_new_listing_sends_on_only_what_changed() {
        let mut live = tree();
        event(&mut live, "d", Change::Touched, folder());
        let now = names(&[("e", folder()), ("new", folder())]);
        fill(&mut live, "d", now);
        assert_eq!(lists(&mut live), ["d/new"]);
        assert_eq!(paths(&live), ["d", "d/e", "d/e/y", "d/new"]);

        let mut live = tree();
        event(&mut live, "d", Change::Touched, folder());
        fill(&mut live, "d", names(&[("e", file(1))]));
        assert_eq!(work(&mut live), [Work::Forget(system("d/e"))]);
        assert_eq!(paths(&live), ["d", "d/e"]);
    }

    /// So that a folder touched in a loop has one listing on its way and not one for each
    /// touch. What is on its way may have been read before the last of them.
    #[test]
    fn a_touch_while_a_listing_is_awaited_asks_once_more() {
        for path in ["d", ""] {
            let listing = || match path {
                "" => names(&[("d", folder())]),
                _ => names(&[("e", folder()), ("x", file(1))]),
            };
            let mut live = tree();
            event(&mut live, path, Change::Touched, folder());
            let first = point(&mut live, path);
            for _ in 0..3 {
                event(&mut live, path, Change::Touched, folder());
            }
            assert_eq!(work(&mut live), []);
            live.take_listing(&system(path), first, listing());
            assert_eq!(live.waiting(), 1);
            fill(&mut live, path, listing());
            assert_eq!((live.waiting(), live.next_work()), (0, None));
            assert_eq!(paths(&live), ["d", "d/e", "d/e/y", "d/x"]);
        }
    }

    /// A touch comes with every name made in the root, so its cost must not grow with the
    /// index. Only the one listing that follows many touches looks at all of it: at each path in
    /// the map, and in the blocks at no path, which is why they count nothing here.
    #[test]
    fn a_touch_looks_at_nothing_below_that_was_not_refused() -> Result<(), Misfit> {
        const FOLDERS: usize = 1000;
        let all: Vec<String> = (0..FOLDERS).map(|i| format!("d{i}")).collect();
        let root: Vec<_> = all.iter().map(|name| (name.as_str(), folder())).collect();
        for (mut live, by_listing) in both_with(&root)?.into_iter().zip([FOLDERS, 0]) {
            for (path, point) in asked(&mut live) {
                live.take_listing(&path, point, names(&[]));
            }
            assert_eq!(live.waiting(), 0);
            visits();
            for _ in 0..FOLDERS {
                event(&mut live, "", Change::Touched, folder());
            }
            assert_eq!(visits(), 0);
            fill(&mut live, "", names(&root));
            assert_eq!(visits(), by_listing, "once by the listing");
            fill(&mut live, "", names(&root));
            assert_eq!((visits(), live.waiting()), (by_listing, 0));

            // One that waits is found all the same.
            event(&mut live, "d7", Change::Unsure, folder());
            let d7 = point(&mut live, "d7");
            visits();
            for _ in 0..FOLDERS {
                event(&mut live, "", Change::Touched, folder());
            }
            assert_eq!(visits(), 0);
            live.take_listing(Path::new("d7"), d7, Listing::Refused("no".into()));
            assert!(lists(&mut live).contains(&"d7".into()));
            assert!(live.refused.is_empty(), "{:?}", live.refused);
        }
        Ok(())
    }

    /// The folder that was touched may itself have been listed again meanwhile, or failed.
    #[test]
    fn a_touch_counts_for_what_waits_below_until_it_is_listed() {
        for listing in [names(&[("e", folder())]), failed()] {
            let mut live = tree();
            event(&mut live, "d/e", Change::Unsure, folder());
            let e = point(&mut live, "d/e");
            event(&mut live, "d", Change::Touched, folder());
            fill(&mut live, "d", listing);
            live.take_listing(&system("d/e"), e, Listing::Refused("no".into()));
            assert!(lists(&mut live).contains(&"d/e".into()));
            // What is asked for after the touch is refused.
            let e = live.open[&system("d/e")].point;
            live.take_listing(&system("d/e"), e, Listing::Refused("no".into()));
            assert_eq!(live.refused.len(), 1);
        }
    }

    #[test]
    fn a_touch_leaves_a_deep_reading_deep() {
        let mut live = tree();
        event(&mut live, "d", Change::Unsure, folder());
        event(&mut live, "d", Change::Touched, folder());
        fill(&mut live, "d", names(&[("e", folder())]));
        assert!(lists(&mut live).contains(&"d/e".into()));
    }

    /// `f` is refused because `d` may not be entered, and only `d` has an event when that
    /// is over. The same for a name whose details could not be read, and for a watch.
    #[test]
    fn what_was_refused_below_a_touched_folder_is_asked_again() {
        let refused = || Listing::Refused("no".into());
        let with_f = || {
            let mut live = tree();
            event(&mut live, "d/e/f", Change::Appeared, folder());
            live
        };
        let mut live = with_f();
        fill(&mut live, "d/e/f", refused());
        event(&mut live, "d", Change::Touched, folder());
        assert_eq!(lists(&mut live), ["d", "d/e/f"]);

        // The refusal is still on its way.
        let mut live = with_f();
        let f = point(&mut live, "d/e/f");
        event(&mut live, "d", Change::Touched, folder());
        assert_eq!(lists(&mut live), ["d"]);
        live.take_listing(&system("d/e/f"), f, refused());
        assert_eq!(lists(&mut live), ["d/e/f"]);

        let mut live = tree();
        let bad = Look::Unreadable("no".into());
        event(&mut live, "d/e/y", Change::Edited, bad);
        event(&mut live, "d", Change::Touched, folder());
        assert_eq!(lists(&mut live), ["d", "d/e"]);

        let mut live = tree();
        live.not_watched(&system("d/e"), "no".into());
        live.watch_has_failed(&system("d/e"));
        event(&mut live, "d", Change::Touched, folder());
        assert_eq!(lists(&mut live), ["d", "d/e"]);
        assert!(live.unwatched.is_empty(), "{:?}", live.unwatched);
    }

    /// No event may come of `d` when a cause in it has passed: that a look at it succeeds after one
    /// that failed is the sign. An event or a listing can have made the look, or it is listed.
    #[test]
    fn what_failed_below_is_asked_for_when_a_look_above_it_succeeds_again() {
        let error = || Look::Failed("no".into());
        let good = || names(&[("d", folder())]);
        let inside = || names(&[("e", folder()), ("x", file(1))]);
        let heal: [fn(&mut Live, Look, Listing, Listing); 3] = [
            |live, error, _, _| {
                event(live, "d", Change::Edited, error);
                event(live, "d", Change::Edited, folder());
            },
            |live, error, good, _| {
                event(live, "d", Change::Edited, error);
                fill(live, "", good);
            },
            |live, error, _, inside| {
                event(live, "d/x", Change::Edited, error);
                fill(live, "d", failed());
                fill(live, "d", inside);
            },
        ];
        for (nth, heal) in heal.into_iter().enumerate() {
            let mut live = tree();
            event(&mut live, "d/e/y", Change::Edited, error());
            fill(&mut live, "d/e", names(&[("y", error())]));
            assert_eq!((lists(&mut live), live.failed.len()), (vec![], 1));
            heal(&mut live, error(), good(), inside());
            assert!(lists(&mut live).contains(&"d/e".into()), "{nth}");
        }
    }

    /// Gives the listing that `path` waits for, whether or not the work was taken.
    #[track_caller]
    fn give(live: &mut Live, path: &str, listing: Listing) {
        let point = live.open.get(&system(path)).map(|open| open.point);
        live.take_listing(&system(path), point.unwrap_or(0), listing);
    }

    /// The names in `d` of [`tree`], and `more`.
    fn in_d(more: &[(&str, Look)]) -> Listing {
        names(&[&[("e", folder()), ("x", file(1))], more].concat())
    }

    /// Something that can fail in [`tree`]: the event that has it asked for, how it fails when it
    /// is asked for, and the folder that is listed to ask for it.
    type Failing = (fn(&mut Live), fn(&mut Live), &'static str);

    const FAILING: [Failing; 5] = [
        (read_e, |live| give(live, "d/e", refused()), "d/e"),
        (
            read_e,
            |live| {
                while live.waiting() > 0 {
                    give(live, "d/e", failed());
                }
            },
            "d/e",
        ),
        (
            read_e,
            |live| {
                assert!(live.not_watched(&system("d/e"), "no".into()));
                live.watch_has_failed(&system("d/e"));
                give(live, "d/e", names(&[("y", file(1))]));
            },
            "d/e",
        ),
        (
            |live| event(live, "d", Change::Touched, folder()),
            |live| give(live, "d", in_d(&[("y", Look::Unreadable("no".into()))])),
            "d",
        ),
        (
            |live| event(live, "d/x", Change::Appeared, Look::Failed("no".into())),
            |live| give(live, "d", in_d(&[("x", Look::Failed("no".into()))])),
            "d",
        ),
    ];

    fn read_e(live: &mut Live) {
        event(live, "d/e", Change::Unsure, folder());
    }

    fn refused() -> Listing {
        Listing::Refused("no".into())
    }

    fn named(live: &Live) -> usize {
        live.refused.len() + live.failed.len() + live.unwatched.len()
    }

    /// Rule 7. Once for each failure: what fails again stands, until something happens there that
    /// is more than an edit.
    #[test]
    fn what_failed_is_asked_for_once_more_when_the_root_is_seen() {
        for (nth, (ask, fail, asked_by)) in FAILING.into_iter().enumerate() {
            let mut live = tree();
            for round in ["first", "after an event"] {
                ask(&mut live);
                fail(&mut live);
                work(&mut live);
                assert!(live.has_doubt() && !live.has_doubt(), "{nth}, {round}");
                live.root_is_seen();
                assert_eq!(lists(&mut live), [asked_by], "{nth}, {round}");
                fail(&mut live);
                assert!(
                    live.has_doubt(),
                    "{nth}, {round}: a new outage can have begun"
                );
                live.root_is_seen();
                assert_eq!(lists(&mut live), [""; 0], "{nth}, {round}");
                assert_eq!((named(&live), live.waiting()), (1, 0), "{nth}, {round}");
            }
        }
    }

    /// The touch is what follows an outage that an answer has seen. The first that fails again is a
    /// doubt, and the look then must not have the others asked for twice.
    #[test]
    fn what_a_touch_asks_for_is_not_asked_for_again_with_the_next_doubt() {
        for touched in ["", "d"] {
            let mut live = tree();
            event(&mut live, "d/f", Change::Appeared, folder());
            read_e(&mut live);
            for path in ["d/e", "d/f"] {
                give(&mut live, path, refused());
            }
            event(
                &mut live,
                "d/x",
                Change::Edited,
                Look::Unreadable("no".into()),
            );
            work(&mut live);
            event(&mut live, touched, Change::Touched, folder());
            assert!(lists(&mut live).contains(&"d/f".into()), "{touched:?}");
            give(&mut live, "d/e", refused());
            live.root_is_seen();
            assert_eq!(lists(&mut live), ["d/e"], "{touched:?}");
            give(&mut live, "d", in_d(&[("f", folder())]));
            assert_eq!(lists(&mut live), [""; 0], "{touched:?}: `x` was asked for");
        }
    }

    /// The disk that refuses a folder refuses its watch too. That is one failure, and while the
    /// listing is on its way nobody knows the whole of it.
    #[test]
    fn a_missing_watch_waits_for_the_listing_that_is_on_its_way() {
        let mut live = tree();
        read_e(&mut live);
        for expected in [vec!["d/e"], vec![]] {
            work(&mut live);
            live.not_watched(&system("d/e"), "no".into());
            live.watch_has_failed(&system("d/e"));
            assert!(live.has_doubt());
            live.root_is_seen();
            assert_eq!(lists(&mut live), [""; 0]);
            give(&mut live, "d/e", refused());
            assert!(live.has_doubt());
            live.root_is_seen();
            let e = live.open.get(&system("d/e")).map(|open| open.point);
            assert_eq!(lists(&mut live), expected);
            assert_eq!(e.is_some(), !expected.is_empty());
        }

        let mut live = tree();
        read_e(&mut live);
        work(&mut live);
        live.not_watched(&system("d/e"), "no".into());
        live.watch_has_failed(&system("d/e"));
        assert!(live.has_doubt());
        live.root_is_seen();
        give(&mut live, "d/e", names(&[("y", file(1))]));
        assert!(live.has_doubt(), "nobody would look again");
    }

    /// Or a program that goes on writing to such a file keeps the engine behind. A folder is read
    /// again for its event, as on Windows that can be the only sign that it can be listed now.
    #[test]
    fn an_edit_of_what_stands_has_nothing_more_asked_for() {
        let refuse: [(&str, Look, &str); 3] = [
            ("d/x", Look::Unreadable("no".into()), "d"),
            ("d/x", Look::Failed("no".into()), "d"),
            ("d/e", folder(), "d/e"),
        ];
        let mut wrong = Vec::new();
        for (nth, (name, look, asked_by)) in refuse.into_iter().enumerate() {
            let mut live = tree();
            let again = || match asked_by {
                "d" => in_d(&[("x", look.clone())]),
                _ => refused(),
            };
            event(&mut live, name, Change::Unsure, look.clone());
            for _ in 0..2 {
                if live.waiting() > 0 {
                    give(&mut live, asked_by, again());
                }
                live.root_is_seen();
                work(&mut live);
            }
            assert_eq!((named(&live), live.waiting()), (1, 0), "{nth}");
            for _ in 0..3 {
                event(&mut live, name, Change::Edited, look.clone());
                if asked_by == "d/e" {
                    assert_eq!(lists(&mut live), ["d/e"]);
                    give(&mut live, "d/e", refused());
                }
                live.root_is_seen();
                if !lists(&mut live).is_empty() {
                    wrong.push(nth);
                }
            }
            assert_eq!(named(&live), 1, "{nth}");
        }
        assert_eq!(wrong, [0; 0]);
    }

    /// The name is refused, and then its folder, which says nothing of the name any more. Both are
    /// well after that, so what fails in the next outage is new.
    #[test]
    fn a_name_that_was_refused_with_its_folder_is_asked_for_in_a_later_outage() {
        let bad = || Look::Unreadable("no".into());
        // Another name has the folder listed, without an event about `x`.
        let list_d = |live: &mut Live, listing: Listing| {
            event(live, "d/z", Change::Appeared, Look::Failed("no".into()));
            event(live, "d/z", Change::Vanished, Look::Nothing);
            give(live, "d", listing);
            work(live);
        };
        for stood_before in [false, true] {
            let mut live = tree();
            if stood_before {
                list_d(&mut live, in_d(&[("x", bad())]));
                live.root_is_seen();
                give(&mut live, "d", in_d(&[("x", bad())]));
            } else {
                event(&mut live, "d/x", Change::Edited, bad());
            }
            list_d(&mut live, refused());
            live.root_is_seen();
            give(&mut live, "d", in_d(&[]));
            give(&mut live, "d/e", names(&[("y", file(1))]));
            work(&mut live);
            assert_eq!((named(&live), live.waiting()), (0, 0));

            list_d(&mut live, in_d(&[("x", bad())]));
            live.root_is_seen();
            assert_eq!(lists(&mut live), ["d"], "{stood_before}");
        }
    }

    /// A listing that succeeds after one that failed has what is below asked for, but not what
    /// failed in itself: that still waits for a look.
    #[test]
    fn what_fails_in_the_listing_that_heals_a_folder_is_asked_for() {
        let mut live = tree();
        event(&mut live, "d", Change::Touched, folder());
        give(&mut live, "d", failed());
        give(
            &mut live,
            "d",
            in_d(&[("y", Look::Unreadable("no".into()))]),
        );
        work(&mut live);
        live.root_is_seen();
        assert_eq!(lists(&mut live), ["d"]);
    }

    /// The one new try of `d/x` is the listing that `d` waits for. That skips it if an edit came
    /// meanwhile, whose look failed too, so the try was thrown away.
    #[test]
    fn a_name_that_its_new_listing_skipped_is_listed_once_more() {
        let bad = || Look::Unreadable("no".into());
        let mut live = tree();
        event(&mut live, "d/x", Change::Edited, bad());
        live.root_is_seen();
        work(&mut live);
        for _ in 0..3 {
            event(&mut live, "d/x", Change::Edited, bad());
            live.root_is_seen();
        }
        give(&mut live, "d", in_d(&[]));
        assert_eq!(lists(&mut live), ["d"], "`d/x` was skipped");
        give(&mut live, "d", in_d(&[]));
        assert_eq!((named(&live), live.waiting()), (0, 0));
        assert!(paths(&live).contains(&"d/x".into()));
    }

    /// Or programs that go on writing keep the engine behind. Two names take turns here: each
    /// listing skips one and reads the other.
    #[test]
    fn names_that_are_always_refused_and_edited_come_to_rest() {
        let bad = || Look::Unreadable("no".into());
        let mut live = tree();
        for name in ["d/x", "d/y"] {
            event(&mut live, name, Change::Appeared, bad());
        }
        live.root_is_seen();
        let mut count = 0;
        while live.waiting() > 0 && count < 100 {
            work(&mut live);
            let name = ["d/x", "d/y"][count % 2];
            event(&mut live, name, Change::Edited, bad());
            live.root_is_seen();
            give(&mut live, "d", in_d(&[("x", bad()), ("y", bad())]));
            live.root_is_seen();
            count += 1;
        }
        assert!(count <= 4, "{count}");
        assert_eq!(named(&live), 2);
    }

    /// What stands is asked for with all else then, and what comes of that is new.
    #[test]
    fn what_stands_is_new_after_a_touch_above_it_or_a_look_that_succeeds_again() {
        let above: [fn(&mut Live); 2] = [
            |live| event(live, "", Change::Touched, folder()),
            |live| {
                event(live, "d", Change::Edited, Look::Failed("no".into()));
                event(live, "d", Change::Edited, folder());
            },
        ];
        for (nth, above) in above.into_iter().enumerate() {
            let mut live = tree();
            read_e(&mut live);
            for _ in 0..2 {
                give(&mut live, "d/e", refused());
                live.root_is_seen();
            }
            work(&mut live);
            assert_eq!(live.waiting(), 0, "it stands");
            above(&mut live);
            work(&mut live);
            give(&mut live, "d/e", refused());
            live.root_is_seen();
            assert_eq!(lists(&mut live), ["d/e"], "{nth}");
        }
    }

    /// Nor does an old failure make a new one stand if it had succeeded between them. No event is
    /// about what fails here: another name has its folder listed.
    #[test]
    fn what_fails_after_it_had_succeeded_is_asked_for_again() {
        let list_for = |live: &mut Live, name: &str, listing: Listing| {
            event(live, name, Change::Edited, Look::Failed("no".into()));
            event(live, name, Change::Edited, file(1));
            let path = Path::new(name).parent().map(|path| path.to_string_lossy());
            give(live, &path.unwrap_or_default().replace('\\', "/"), listing);
            work(live);
        };
        let bad = || in_d(&[("y", Look::Unreadable("no".into()))]);
        let mut live = tree();
        list_for(&mut live, "d/x", bad());
        live.root_is_seen();
        give(&mut live, "d", bad());
        list_for(&mut live, "d/x", in_d(&[("y", file(1))]));
        list_for(&mut live, "d/x", bad());
        live.root_is_seen();
        assert_eq!(lists(&mut live), ["d"]);

        let mut live = tree();
        read_e(&mut live);
        give(&mut live, "d/e", refused());
        live.root_is_seen();
        give(&mut live, "d/e", names(&[("y", file(1))]));
        work(&mut live);
        list_for(&mut live, "d/e/y", refused());
        live.root_is_seen();
        assert_eq!(lists(&mut live), ["d/e"]);
    }

    /// A folder has its reasons by themselves: that its watch stands as missing says nothing of
    /// a refusal.
    #[test]
    fn a_folder_that_fails_in_another_way_is_asked_for_again() {
        let mut live = tree();
        read_e(&mut live);
        let unwatch = |live: &mut Live| {
            live.not_watched(&system("d/e"), "no".into());
            live.watch_has_failed(&system("d/e"));
        };
        unwatch(&mut live);
        give(&mut live, "d/e", names(&[("y", file(1))]));
        live.root_is_seen();
        work(&mut live);
        unwatch(&mut live);
        give(&mut live, "d/e", refused());
        live.root_is_seen();
        assert_eq!(lists(&mut live), ["d/e"]);
    }

    /// What was asked for and not given out will be read after the look, so it is not asked twice.
    /// Nor is what is below a folder that is read again. A listing that skips the name is not enough.
    #[test]
    fn what_will_be_read_after_the_look_is_not_asked_for_twice() {
        let error = || Look::Failed("no".into());
        let mut live = tree();
        event(&mut live, "d/x", Change::Edited, error());
        live.root_is_seen();
        assert_eq!((work(&mut live).len(), live.waiting()), (1, 1));
        give(&mut live, "d", in_d(&[]));
        assert_eq!((work(&mut live), named(&live)), (vec![], 0));

        for is_given_out in [false, true] {
            let mut live = tree();
            event(&mut live, "d", Change::Touched, folder());
            if is_given_out {
                work(&mut live);
            }
            event(
                &mut live,
                "d/x",
                Change::Edited,
                Look::Unreadable("no".into()),
            );
            live.root_is_seen();
            give(&mut live, "d", in_d(&[]));
            assert_eq!(lists(&mut live), ["d"], "{is_given_out}");
            give(&mut live, "d", in_d(&[]));
            assert_eq!((named(&live), live.waiting()), (0, 0), "{is_given_out}");
        }

        let mut live = tree();
        event(&mut live, "d/e/f", Change::Appeared, folder());
        give(&mut live, "d/e/f", refused());
        for folder in ["d", "d/e"] {
            live.not_watched(&system(folder), "no".into());
            live.watch_has_failed(&system(folder));
        }
        work(&mut live);
        live.root_is_seen();
        assert_eq!(lists(&mut live), ["d"]);

        // It waits for `d`, which is read in depth.
        let mut live = tree();
        live.not_watched(&system("d/e"), "no".into());
        live.watch_has_failed(&system("d/e"));
        event(&mut live, "d", Change::Unsure, folder());
        live.root_is_seen();
        assert_eq!(lists(&mut live), ["d"]);
    }

    /// The outage may be over before a folder is given up, so the first failure is a doubt.
    #[test]
    fn a_folder_that_will_be_tried_again_is_a_doubt_already() {
        let mut live = tree();
        read_e(&mut live);
        give(&mut live, "d/e", failed());
        assert!(live.has_doubt());
        live.root_is_seen();
        assert_eq!((named(&live), live.waiting()), (0, 1));
    }

    /// It may not be there any more, and what is read of it would have no folder in the index.
    #[test]
    fn what_is_no_longer_known_is_not_asked_for() {
        for (nth, (ask, fail, _)) in FAILING.into_iter().enumerate() {
            let mut live = tree();
            ask(&mut live);
            fail(&mut live);
            event(&mut live, "d", Change::Vanished, Look::Nothing);
            work(&mut live);
            live.root_is_seen();
            // The root may wait for a listing, as what is in it has failed.
            assert!(
                !lists(&mut live).iter().any(|path| path.starts_with('d')),
                "{nth}"
            );
        }
        let mut live = tree();
        event(
            &mut live,
            "d/x",
            Change::Edited,
            Look::Unreadable("no".into()),
        );
        event(&mut live, "d/x", Change::Vanished, Look::Nothing);
        live.root_is_seen();
        assert_eq!((lists(&mut live), live.waiting()), (vec![], 0));
    }

    /// Issue 49. That the table of watches is full, or that a file system does not report every
    /// change, says nothing of a folder above. With few watches a touch read most of a tree again.
    #[test]
    fn a_touch_leaves_alone_what_has_no_watch_for_good() {
        type Above = (fn(&mut Live), &'static str);
        let above: [Above; 4] = [
            (|live| event(live, "d", Change::Touched, folder()), "d"),
            (|live| event(live, "", Change::Touched, folder()), ""),
            (
                |live| {
                    event(live, "d", Change::Edited, Look::Failed("no".into()));
                    event(live, "d", Change::Edited, folder());
                },
                "",
            ),
            (
                |live| {
                    event(live, "d", Change::Touched, folder());
                    give(live, "d", failed());
                    give(live, "d", in_d(&[]));
                },
                "d",
            ),
        ];
        for (nth, (above, asked_by)) in above.into_iter().enumerate() {
            let mut live = tree();
            assert!(live.not_watched(&system("d/e"), "full".into()));
            above(&mut live);
            assert_eq!(lists(&mut live), [asked_by], "{nth}");
            assert_eq!(live.unwatched.len(), 1, "{nth}: it is still not watched");

            // One in it whose watch failed for a reason that may have passed is not left alone.
            let mut live = tree();
            event(&mut live, "d/e/f", Change::Appeared, folder());
            give(&mut live, "d/e/f", names(&[]));
            work(&mut live);
            for path in ["d/e", "d/e/f"] {
                assert!(live.not_watched(&system(path), "no".into()));
            }
            live.watch_has_failed(&system("d/e/f"));
            above(&mut live);
            assert_eq!(lists(&mut live), [asked_by, "d/e/f"], "{nth}");
            assert_eq!(live.unwatched.len(), 1, "{nth}");
        }
    }

    /// Names in it can have changed without an event, and something has happened to it.
    #[test]
    fn a_touched_folder_that_has_no_watch_itself_is_read_in_depth() {
        for path in ["d", ""] {
            let mut live = tree();
            assert!(live.not_watched(&system(path), "full".into()));
            event(&mut live, path, Change::Touched, folder());
            assert_eq!(lists(&mut live), [path]);
            if path.is_empty() {
                give(&mut live, "", names(&[("d", folder())]));
            }
            give(&mut live, "d", in_d(&[]));
            assert_eq!(lists(&mut live).last(), Some(&"d/e".to_string()));
        }
    }

    /// On a network drive such a file had all that is below its folder closed and read again, each
    /// second if it went on, and with each touch above.
    #[test]
    fn a_name_that_fails_in_a_folder_without_a_watch_has_only_that_folder_listed() {
        let bad = || Look::Failed("no".into());
        let last = PAUSES[PAUSES.len() - 1];
        let mut live = tree();
        assert!(live.not_watched(&system("d"), "full".into()));
        event(&mut live, "d/x", Change::Edited, bad());
        let later = Work::ListLater("d".into(), live.point, last);
        assert_eq!(work(&mut live), [later]);
        // Nor if that listing fails.
        give(&mut live, "d", failed());
        let again = Work::ListLater("d".into(), live.point, PAUSES[0]);
        assert_eq!(work(&mut live), [again]);
        for _ in 0..2 {
            give(&mut live, "d", in_d(&[("x", bad())]));
            work(&mut live);
        }
        assert_eq!((live.waiting(), live.failed.len()), (0, 1));

        // The second touch comes while the listing is awaited, so one more follows.
        for _ in 0..2 {
            event(&mut live, "", Change::Touched, folder());
        }
        let is_forgotten = |work: &Work| matches!(work, Work::Forget(_));
        for path in ["", "d"] {
            for _ in 0..2 {
                assert!(!work(&mut live).iter().any(is_forgotten), "{path:?}");
                let listing = match path {
                    "" => names(&[("d", folder())]),
                    _ => in_d(&[("x", bad())]),
                };
                give(&mut live, path, listing);
            }
        }
        assert_eq!((work(&mut live), live.waiting()), (vec![], 0));
        assert_eq!((live.failed.len(), live.unwatched.len()), (1, 1));
        assert_eq!(paths(&live), ["d", "d/e", "d/e/y", "d/x"]);
    }

    /// Issue 131. The feed says once that the reason has gone, and that can come while the listing
    /// that was asked for with the refused watch is awaited. It counts too if that one fails.
    #[test]
    fn a_folder_without_a_watch_that_is_touched_while_it_is_listed_is_watched_again() {
        for first in [in_d(&[]), failed()] {
            let mut live = tree();
            event(&mut live, "d", Change::Unsure, folder());
            work(&mut live);
            assert!(live.not_watched(&system("d"), "a file is mounted in it".into()));
            event(&mut live, "d", Change::Touched, folder());
            give(&mut live, "d", first);
            let of_d = |work: &Work| matches!(work, Work::Forget(path) if *path == system("d"));
            assert!(work(&mut live).iter().any(of_d), "not watched again");
            give(&mut live, "d", in_d(&[]));
            fill(&mut live, "d/e", names(&[("y", file(1))]));
            assert_eq!((live.waiting(), work(&mut live)), (0, vec![]));
            assert_eq!(live.unwatched.len(), 0);
            assert_eq!(paths(&live), ["d", "d/e", "d/e/y", "d/x"]);
        }
    }

    /// Issue 50. All else is indexed, so the scan is over, and the index is behind and not
    /// scanning. The same for a folder that is touched without a break.
    #[test]
    fn a_name_that_goes_on_failing_does_not_keep_the_first_scan_from_ending() {
        let bad = || Look::Failed("no".into());
        for (is_watched, is_touched) in [(true, false), (false, false), (true, true)] {
            let mut live = live_with(&[("d", folder())]);
            if !is_watched {
                assert!(live.not_watched(&system("d"), "full".into()));
            }
            for _ in 0..5 {
                match is_touched {
                    true => event(&mut live, "d", Change::Touched, folder()),
                    false => event(&mut live, "d/x", Change::Edited, bad()),
                }
                work(&mut live);
                give(&mut live, "d", in_d(&[("x", bad())]));
                work(&mut live);
                give(&mut live, "d/e", names(&[("y", file(1))]));
            }
            let case = format!("watched: {is_watched}, touched: {is_touched}");
            assert!(live.waiting() > 0, "{case}: it goes on");
            assert!(paths(&live).contains(&"d/e/y".into()), "{case}");
            assert!(live.failed.contains_key(&system("d/x")), "{case}");
            assert!(live.scanned, "{case}");
        }
    }

    /// The other side of it: what is known of such a folder is not all, or nothing.
    #[test]
    fn a_folder_that_was_never_listed_keeps_the_first_scan_going() {
        let bad = || Look::Failed("no".into());
        let meanwhile: [fn(&mut Live); 5] = [
            |live| event(live, "d", Change::Touched, folder()),
            |live| give(live, "d/e", failed()),
            // Its folder is closed for this, and with it `d/e`.
            |live| {
                assert!(live.not_watched(&system("d"), "no".into()));
                live.watch_has_failed(&system("d"));
                event(live, "d/x", Change::Edited, Look::Failed("no".into()));
            },
            |live| event(live, "d", Change::Unsure, folder()),
            |live| {
                live.take_event(Event::Lost, |_| Look::Nothing);
                give(live, "", names(&[("d", folder())]));
            },
        ];
        for (nth, meanwhile) in meanwhile.into_iter().enumerate() {
            let mut live = live_with(&[("d", folder())]);
            give(&mut live, "d", in_d(&[]));
            meanwhile(&mut live);
            for _ in 0..3 {
                event(&mut live, "d/x", Change::Edited, bad());
                give(&mut live, "d", in_d(&[]));
                assert!(!live.scanned, "{nth}");
            }
            for _ in 0..5 {
                give(&mut live, "d/e", names(&[]));
                give(&mut live, "d", in_d(&[]));
            }
            assert_eq!((live.scanned, live.waiting()), (true, 0), "{nth}");
        }
    }

    /// Issue 58. A folder above is read in depth while `d` is to be listed later for a name in it.
    /// That listing of `d` comes at once, so the cause has had no time to pass.
    #[test]
    fn a_name_whose_later_listing_was_dropped_is_asked_for_once_more() {
        let bad = || Look::Failed("no".into());
        let fail_x = |live: &mut Live| {
            event(live, "d/x", Change::Edited, Look::Failed("no".into()));
            live.root_is_seen();
        };
        for route in ["the root", "a watch", "given up"] {
            let mut live = tree();
            let (path, name) = match route {
                "a watch" => ("d/e", "y"),
                _ => ("d", "x"),
            };
            match route {
                "the root" => {
                    fail_x(&mut live);
                    assert!(live.not_watched(Path::new(""), "no".into()));
                    live.ask_for_root();
                    give(&mut live, "", names(&[("d", folder())]));
                }
                "a watch" => {
                    event(&mut live, "d/e/y", Change::Edited, bad());
                    assert!(live.not_watched(&system("d"), "no".into()));
                    live.watch_has_failed(&system("d"));
                    live.root_is_seen();
                    give(&mut live, "d", in_d(&[]));
                }
                _ => {
                    fail_x(&mut live);
                    for _ in 0..4 {
                        give(&mut live, "d", failed());
                    }
                    assert!(live.unwatched.contains_key(&system("d")));
                    event(&mut live, "new", Change::Appeared, folder());
                    give(&mut live, "new", names(&[]));
                }
            }
            let listing = || match path {
                "d" => in_d(&[(name, bad())]),
                _ => names(&[(name, bad())]),
            };
            give(&mut live, path, listing());
            if path == "d" {
                give(&mut live, "d/e", names(&[("y", file(1))]));
            }
            work(&mut live);
            live.root_is_seen();
            let last = PAUSES[PAUSES.len() - 1];
            let later = Work::ListLater(system(path), live.point, last);
            assert_eq!(work(&mut live), [later], "{route}");
            // Once, and then it stands.
            give(&mut live, path, listing());
            live.root_is_seen();
            assert_eq!((work(&mut live), live.waiting()), (vec![], 0), "{route}");
            assert_eq!(named(&live), 1, "{route}");
        }
    }

    #[test]
    fn a_touched_folder_that_is_not_open_is_read_in_depth() {
        for path in ["d", ""] {
            let mut live = tree();
            event(&mut live, path, Change::Unsure, folder());
            fill(&mut live, path, Listing::Refused("no".into()));
            work(&mut live);
            event(&mut live, path, Change::Touched, folder());
            assert_eq!(lists(&mut live), [path]);
            assert_eq!((live.refused.len(), live.unwatched.len()), (0, 0));
        }
    }

    /// Nor does it make a refusal of what is below untrue: on Windows each file made in a
    /// folder edits it.
    #[test]
    fn an_edit_asks_for_no_listing() {
        let mut live = tree();
        event(&mut live, "d/e/f", Change::Appeared, folder());
        let f = point(&mut live, "d/e/f");
        for (path, now) in [("d", folder()), ("d/x", file(2)), ("d/e", folder())] {
            event(&mut live, path, Change::Edited, now);
        }
        live.take_listing(&system("d/e/f"), f, Listing::Refused("no".into()));
        assert_eq!((lists(&mut live), live.waiting()), (vec![], 0));
        assert_eq!(live.refused.len(), 1);
    }

    /// A change came under a name that leads nowhere now, so its folder is `Unsure`.
    #[test]
    fn a_change_below_a_name_nobody_knows_is_found_by_reading_below() {
        let mut live = tree();
        event(&mut live, "", Change::Unsure, folder());
        fill(&mut live, "", names(&[("d", folder())]));
        fill(&mut live, "d", names(&[("e", folder())]));
        fill(&mut live, "d/e", names(&[("y", file(1)), ("new", file(1))]));
        assert_eq!(paths(&live), ["d", "d/e", "d/e/new", "d/e/y"]);
    }

    fn failed() -> Listing {
        Listing::Failed("no".into())
    }

    /// Lets `path` be asked for and fail until it is given up. How many listings it took.
    fn fail_until_given_up(live: &mut Live, path: &str) -> usize {
        let mut count = 0;
        while live.waiting() > 0 && count < 100 {
            fill(live, path, failed());
            count += 1;
        }
        count
    }

    /// As [`tree`], but `d/e` was given up after it had been listed once.
    fn tree_without_e() -> Live {
        let mut live = tree();
        event(&mut live, "d/e", Change::Unsure, folder());
        fail_until_given_up(&mut live, "d/e");
        assert_eq!(live.unwatched.keys().collect::<Vec<_>>(), [&system("d/e")]);
        assert_eq!((live.waiting(), live.failed.len()), (0, 0));
        live
    }

    /// C4 of phase three.
    #[test]
    fn an_error_that_passes_keeps_what_is_below() {
        let mut live = tree();
        event(&mut live, "d", Change::Unsure, folder());
        fill(&mut live, "d", failed());
        assert_eq!(paths(&live), ["d", "d/e", "d/e/y", "d/x"]);
        assert_eq!((live.refused.len(), live.waiting()), (0, 1));
        // What happens while it waits counts, as for any listing.
        event(&mut live, "d/x", Change::Vanished, Look::Nothing);
        fill(&mut live, "d", names(&[("e", folder())]));
        assert_eq!(lists(&mut live), ["d/e"]);
        assert_eq!(paths(&live), ["d", "d/e", "d/e/y"]);
        assert!(live.unwatched.is_empty() && live.failed.is_empty());
    }

    #[test]
    fn an_error_that_stays_is_asked_four_times_and_named() {
        for path in ["d", ""] {
            let mut live = tree();
            event(&mut live, path, Change::Unsure, folder());
            assert_eq!(fail_until_given_up(&mut live, path), 4);
            assert_eq!(paths(&live), ["d", "d/e", "d/e/y", "d/x"]);
            let named: Vec<_> = live.unwatched.iter().collect();
            let why = "could not be listed, asked 4 times: no".to_string();
            assert_eq!(named, [(&system(path), &why)]);
            assert!(live.refused.is_empty() && live.failed.is_empty());
        }
    }

    /// No event can say that the cause has passed, and no other listing can succeed.
    #[test]
    fn a_root_given_up_is_asked_for_until_it_can_be_listed() {
        let mut live = tree();
        event(&mut live, "", Change::Touched, folder());
        assert_eq!(fail_until_given_up(&mut live, ""), 4);
        assert!(live.root_is_left_alone());
        for _ in 0..3 {
            live.ask_for_root();
            assert!(fail_until_given_up(&mut live, "") > 0);
            assert!(live.root_is_left_alone() && live.unwatched.len() == 1);
        }
        live.ask_for_root();
        assert!(!live.root_is_left_alone());
        live.ask_for_root(); // It is asked for already.
        fill(&mut live, "", names(&[("d", folder())]));
        fill(&mut live, "d", names(&[("new", file(1))]));
        assert_eq!((live.waiting(), live.next_work()), (0, None));
        assert!(live.unwatched.is_empty() && live.failed.is_empty());
        assert_eq!(paths(&live), ["d", "d/new"]);
    }

    /// Nor can an event say so of a root that was refused or is not watched, though it was
    /// listed. It is not asked for twice at a time.
    #[test]
    fn a_root_that_is_not_watched_is_asked_for_whatever_the_reason() {
        let tries: [(Listing, bool); 3] = [
            (Listing::Refused("no".into()), true),
            (names(&[("d", folder())]), false),
            (Listing::Refused("no".into()), false),
        ];
        let mut live = tree();
        event(&mut live, "", Change::Unsure, folder());
        for (listing, is_watched) in tries {
            if !is_watched {
                live.not_watched(Path::new(""), "full".into());
            }
            live.ask_for_root();
            assert_eq!(live.waiting(), 1, "it is awaited already");
            fill(&mut live, "", listing);
            if live.waiting() > 0 {
                fill(&mut live, "d", names(&[]));
            }
            assert_eq!((live.waiting(), live.unwatched.len()), (0, 1));
            live.ask_for_root();
            assert_eq!(live.waiting(), 1, "nothing else would ask");
        }
        fill(&mut live, "", names(&[("new", file(1))]));
        assert!(live.unwatched.is_empty() && live.refused.is_empty());
        live.ask_for_root();
        assert_eq!((paths(&live), live.waiting()), (vec!["new".into()], 0));
    }

    /// Each pause is longer than the one before, so that a cause has time to pass.
    #[test]
    fn a_folder_that_failed_is_asked_for_later_and_later() {
        let mut live = tree();
        event(&mut live, "d", Change::Touched, folder());
        let mut pauses = Vec::new();
        for _ in 0..4 {
            for work in work(&mut live) {
                if let Work::ListLater(_, _, pause) = work {
                    pauses.push(pause);
                }
            }
            live.take_listing(&system("d"), live.point, failed());
        }
        assert_eq!(pauses.len(), 3);
        assert!(pauses.is_sorted_by(|a, b| a < b), "{pauses:?}");
    }

    #[test]
    fn an_event_asks_anew_for_a_folder_given_up() {
        for (path, change) in [
            ("d/e", Change::Edited),
            ("d/e", Change::Touched),
            ("d", Change::Touched),
            ("", Change::Touched),
        ] {
            let mut live = tree_without_e();
            event(&mut live, path, change, folder());
            let points = asked(&mut live);
            let e = points.get(&system("d/e")).copied().unwrap_or(0);
            live.take_listing(&system("d/e"), e, names(&[("new", file(1))]));
            assert!(live.unwatched.is_empty(), "{path:?} {:?}", live.unwatched);
            assert_eq!(paths(&live), ["d", "d/e", "d/e/new", "d/x"]);
        }
    }

    /// Nor does its going leave the index degraded.
    #[test]
    fn a_folder_given_up_that_goes_is_no_longer_named() {
        for path in ["d/e", "d"] {
            let mut live = tree_without_e();
            event(&mut live, path, Change::Vanished, Look::Nothing);
            assert!(live.unwatched.is_empty(), "{path:?} {:?}", live.unwatched);
        }
        let mut live = tree_without_e();
        event(&mut live, "d", Change::Unsure, folder());
        fill(&mut live, "d", Listing::Refused("no".into()));
        assert!(live.unwatched.is_empty(), "{:?}", live.unwatched);
        // And nothing asks for it any more.
        event(&mut live, "new", Change::Appeared, folder());
        fill(&mut live, "new", names(&[]));
        assert_eq!((lists(&mut live), live.waiting()), (vec![], 0));
    }

    #[test]
    fn a_listing_that_succeeds_asks_once_more_for_what_was_given_up() {
        let mut live = tree_without_e();
        let succeed = |live: &mut Live, name: &str| {
            event(live, name, Change::Appeared, folder());
            fill(live, name, names(&[]));
        };
        succeed(&mut live, "one");
        assert_eq!(fail_until_given_up(&mut live, "d/e"), 4);
        assert_eq!(live.unwatched.len(), 1);
        succeed(&mut live, "two");
        assert_eq!((lists(&mut live), live.waiting()), (vec![], 0));
        // An event of its own does not give it another round of four.
        event(&mut live, "d/e", Change::Edited, folder());
        fail_until_given_up(&mut live, "d/e");
        succeed(&mut live, "three");
        assert_eq!((lists(&mut live), live.waiting()), (vec![], 0));
        // Only that it was listed does, or a loss.
        event(&mut live, "d/e", Change::Edited, folder());
        fill(&mut live, "d/e", names(&[]));
        assert!(live.unwatched.is_empty(), "{:?}", live.unwatched);
        event(&mut live, "d/e", Change::Touched, folder());
        assert_eq!(fail_until_given_up(&mut live, "d/e"), 4);
        succeed(&mut live, "four");
        assert_eq!(fail_until_given_up(&mut live, "d/e"), 4);
        live.take_event(Event::Lost, |_| Look::Nothing);
        fill(&mut live, "", names(&[("d", folder())]));
        fill(&mut live, "d", names(&[("e", folder())]));
        assert_eq!(fail_until_given_up(&mut live, "d/e"), 4);
    }

    /// Or a folder that fails for good in a busy place would keep the index behind.
    #[test]
    fn an_event_about_a_folder_given_up_asks_once_and_at_once() {
        for (path, change) in [
            ("d/e", Change::Edited),
            ("d/e", Change::Unsure),
            ("d/e", Change::Touched),
        ] {
            let mut live = tree_without_e();
            for _ in 0..3 {
                event(&mut live, path, change, folder());
                let point = live.point;
                assert!(work(&mut live).contains(&Work::List(system("d/e"), point)));
                live.take_listing(&system("d/e"), point, failed());
                assert_eq!((live.waiting(), live.unwatched.len()), (0, 1));
            }
        }
        for above in ["d", ""] {
            let mut live = tree_without_e();
            event(&mut live, above, Change::Touched, folder());
            let e = point(&mut live, "d/e");
            live.take_listing(&system("d/e"), e, failed());
            assert_eq!((live.waiting(), live.unwatched.len()), (1, 1), "{above:?}");
        }
        let mut live = tree();
        event(&mut live, "", Change::Touched, folder());
        fail_until_given_up(&mut live, "");
        live.ask_for_root();
        assert_eq!(fail_until_given_up(&mut live, ""), 1);
    }

    #[test]
    fn touches_do_not_keep_a_failing_folder_from_being_named() {
        let mut live = tree();
        event(&mut live, "d", Change::Touched, folder());
        for _ in 0..4 {
            let d = point(&mut live, "d");
            event(&mut live, "d", Change::Touched, folder());
            live.take_listing(&system("d"), d, failed());
        }
        assert_eq!(live.waiting(), 0);
        assert_eq!(live.unwatched.keys().collect::<Vec<_>>(), [&system("d")]);
        // The same if each has it read again.
        let mut live = tree();
        for _ in 0..4 {
            event(&mut live, "d", Change::Unsure, folder());
            fill(&mut live, "d", failed());
        }
        assert_eq!((live.waiting(), live.unwatched.len()), (0, 1));
    }

    #[test]
    fn a_folder_given_up_with_nothing_below_leaves_the_index_live() {
        let mut live = tree();
        event(&mut live, "new", Change::Appeared, folder());
        assert_eq!(fail_until_given_up(&mut live, "new"), 4);
        assert_eq!((live.unwatched.len(), live.waiting()), (0, 0));
        let named: Vec<_> = live.failed.iter().collect();
        let why = "could not be listed, asked 4 times: no".to_string();
        assert_eq!(named, [(&system("new"), &why)]);
        assert!(live.index.get(&system("new")).is_some());
        event(&mut live, "", Change::Touched, folder());
        assert!(lists(&mut live).contains(&"new".into()));
        assert!(live.failed.is_empty(), "{:?}", live.failed);
    }

    /// The other half of C4: the details of the folder, and not its names.
    #[test]
    fn a_passing_error_on_a_known_folder_keeps_what_is_below() {
        let all = ["d", "d/e", "d/e/y", "d/x"];
        let error = || Look::Failed("no".into());
        let mut live = tree();
        event(&mut live, "d", Change::Edited, error());
        assert_eq!(
            (paths(&live), live.failed.len()),
            (all.map(String::from).to_vec(), 1)
        );
        assert_eq!(lists(&mut live), [""]);
        event(&mut live, "d", Change::Edited, folder());
        assert!(live.failed.is_empty(), "{:?}", live.failed);

        // It may be another folder, so it is read again.
        event(&mut live, "d", Change::Appeared, error());
        assert!(lists(&mut live).contains(&"d".into()));
        // And if its parent was read in depth, it is not followed until it is.
        let mut live = tree();
        event(&mut live, "d", Change::Unsure, folder());
        fill(&mut live, "d", names(&[("e", error()), ("x", file(1))]));
        assert_eq!(lists(&mut live), ["d", "d/e"]);
        assert_eq!(paths(&live), all);

        // A refusal of the details is another thing.
        let mut live = tree();
        event(
            &mut live,
            "d",
            Change::Edited,
            Look::Unreadable("no".into()),
        );
        assert_eq!(paths(&live), Vec::<String>::new());
    }

    /// The same for a file, which has no listing of its own to be asked for. The one of its
    /// folder is asked for once, later, however often the error comes back.
    #[test]
    fn a_passing_error_on_a_file_keeps_it_and_lists_its_folder_once() {
        let error = || Look::Failed("no".into());
        let mut live = tree();
        event(&mut live, "d/x", Change::Edited, error());
        assert!(paths(&live).contains(&"d/x".into()));
        assert_eq!(live.failed.keys().collect::<Vec<_>>(), [&system("d/x")]);
        let point = live.point;
        let last = PAUSES[PAUSES.len() - 1];
        assert_eq!(work(&mut live), [Work::ListLater("d".into(), point, last)]);
        // It has passed.
        let good = || names(&[("e", folder()), ("x", file(7))]);
        live.take_listing(Path::new("d"), point, good());
        assert_eq!((live.failed.len(), live.waiting()), (0, 0));
        assert_eq!(
            live.index.get(&system("d/x")).and_then(|it| it.size),
            Some(7)
        );

        // It has not, and then it stays named, whatever happens to it.
        event(&mut live, "d/x", Change::Edited, error());
        fill(&mut live, "d", names(&[("e", folder()), ("x", error())]));
        event(&mut live, "d/x", Change::Edited, error());
        assert_eq!((lists(&mut live), live.waiting()), (vec![], 0));
        assert_eq!((live.failed.len(), paths(&live).len()), (1, 4));

        // In a listing, and of a name that is not known.
        let mut live = tree();
        event(&mut live, "d", Change::Touched, folder());
        let bad = || names(&[("e", folder()), ("new", error()), ("x", error())]);
        fill(&mut live, "d", bad());
        assert_eq!((live.failed.len(), paths(&live).len()), (2, 4));
        fill(&mut live, "d", bad());
        assert_eq!((lists(&mut live), live.waiting()), (vec![], 0));

        // While the folder waits for its listing, which may have been read before.
        event(&mut live, "d", Change::Touched, folder());
        event(&mut live, "d/other", Change::Appeared, error());
        fill(&mut live, "d", good());
        assert!(!live.failed.contains_key(&system("d/x")));
        assert!(live.failed.contains_key(&system("d/other")));
        fill(&mut live, "d", good());
        assert_eq!((live.failed.len(), live.waiting()), (0, 0));
    }

    /// One write to a file is several events on Linux, and each look can fail. None of them
    /// has brought anything that a listing would have to give way to.
    #[test]
    fn a_name_whose_looks_failed_is_had_when_the_error_has_passed() {
        for events in 1..=3 {
            let mut live = tree();
            for _ in 0..events {
                event(&mut live, "d/x", Change::Edited, Look::Failed("no".into()));
            }
            let mut count = 0;
            while live.waiting() > 0 && count < 10 {
                fill(&mut live, "d", names(&[("e", folder()), ("x", file(7))]));
                count += 1;
            }
            assert_eq!((live.failed.len(), live.waiting()), (0, 0), "{events}");
            assert_eq!(
                live.index.get(&system("d/x")).and_then(|it| it.size),
                Some(7),
                "{events}"
            );
        }
    }

    /// A folder is replaced by a file, and both looks fail. Then no event is still to come
    /// that says what is there, whichever listing comes first and whatever was named before.
    #[test]
    fn a_file_in_the_place_of_a_folder_is_found_though_every_look_failed() {
        let error = || Look::Failed("no".into());
        for (is_named, root_first) in [(false, true), (false, false), (true, true), (true, false)] {
            let mut live = tree();
            if is_named {
                event(&mut live, "d", Change::Edited, error());
                fill(&mut live, "", names(&[("d", error())]));
                assert_eq!((live.failed.len(), live.waiting()), (1, 0));
            }
            event(&mut live, "d", Change::Vanished, error());
            event(&mut live, "d", Change::Appeared, error());
            let mut count = 0;
            while live.waiting() > 0 && count < 10 {
                let mut all: Vec<_> = asked(&mut live).into_iter().collect();
                if !root_first {
                    all.reverse();
                }
                for (path, point) in all {
                    let listing = match path.as_os_str().is_empty() {
                        true => names(&[("d", file(3))]),
                        false => Listing::Gone,
                    };
                    live.take_listing(&path, point, listing);
                }
                count += 1;
            }
            assert_eq!(live.waiting(), 0);
            assert!(live.failed.is_empty(), "{:?}", live.failed);
            let kind = live.index.get(Path::new("d")).map(|entry| entry.kind);
            assert_eq!(kind, Some(Kind::File), "{is_named} {root_first}");
        }
    }

    /// Names that go on failing have their folder listed at a pace, and one listing of it
    /// at a time.
    #[test]
    fn names_that_fail_while_their_folder_waits_ask_for_one_later_listing() {
        let error = || Look::Failed("no".into());
        let bad = || {
            names(&[
                ("e", folder()),
                ("x", file(1)),
                ("a", error()),
                ("b", error()),
            ])
        };
        let last = PAUSES[PAUSES.len() - 1];
        let listings = |live: &mut Live| -> Vec<Work> {
            let mut all = work(live);
            all.retain(|work| !matches!(work, Work::Forget(_)));
            all
        };
        // First for a folder that waits because of another such name, then of a touch.
        for (path, change, look) in [
            ("d/a", Change::Appeared, error()),
            ("d", Change::Touched, folder()),
        ] {
            for is_watched in [true, false] {
                let mut live = tree();
                event(&mut live, path, change, look.clone());
                if !is_watched {
                    live.not_watched(Path::new("d"), "full".into());
                }
                let point = live.point;
                assert_eq!(listings(&mut live).len(), 1);
                for name in ["d/a", "d/b", "d/a", "d/b"] {
                    event(&mut live, name, Change::Edited, error());
                }
                assert_eq!((listings(&mut live), live.waiting()), (vec![], 1));
                live.take_listing(Path::new("d"), point, bad());
                let later = Work::ListLater("d".into(), live.point, last);
                assert_eq!(listings(&mut live), [later], "{path} {is_watched}");
                // Once is enough while nothing happens.
                live.take_listing(Path::new("d"), live.point, bad());
                let again = listings(&mut live);
                assert!(!again.iter().any(|work| match work {
                    Work::List(path, _) | Work::ListLater(path, ..) => path == Path::new("d"),
                    Work::Forget(_) => false,
                }));
                assert_eq!(live.failed.len(), 2);
            }
        }
    }

    /// The later listing is still owed if the one before it is asked for anew or fails.
    #[test]
    fn a_later_listing_is_not_forgotten_when_the_folder_is_read_again() {
        let error = || Look::Failed("no".into());
        let last = PAUSES[PAUSES.len() - 1];
        for fails in [false, true] {
            let mut live = tree();
            event(&mut live, "d/x", Change::Edited, error());
            match fails {
                true => fill(&mut live, "d", failed()),
                false => event(&mut live, "d", Change::Unsure, folder()),
            }
            fill(&mut live, "d", names(&[("x", error())]));
            let later = Work::ListLater("d".into(), live.point, last);
            assert!(work(&mut live).contains(&later), "{fails}");
        }
    }

    /// Both are wrong with it, and that it can be listed again says nothing of its details.
    #[test]
    fn a_folder_given_up_stays_named_for_its_details() {
        let error = || Look::Failed("no".into());
        let mut live = live_with(&[("d", folder())]);
        fill(&mut live, "d", names(&[]));
        event(&mut live, "d", Change::Edited, error());
        fill(&mut live, "", names(&[("d", error())]));
        event(&mut live, "d", Change::Unsure, error());
        assert_eq!(fail_until_given_up(&mut live, "d"), 4);
        event(&mut live, "", Change::Touched, folder());
        fill(&mut live, "d", names(&[]));
        assert_eq!(live.failed.get(Path::new("d")), Some(&"no".to_string()));

        // Nor does a refusal say anything of them.
        event(&mut live, "d", Change::Unsure, error());
        fill(&mut live, "d", Listing::Refused("closed".into()));
        assert_eq!(live.failed.get(Path::new("d")), Some(&"no".to_string()));

        // And if only its listing was wrong, an error of its details is a new one.
        let mut live = live_with(&[("d", folder())]);
        assert_eq!(fail_until_given_up(&mut live, "d"), 4);
        event(&mut live, "d", Change::Edited, error());
        assert!(lists(&mut live).contains(&String::new()));
    }

    /// Neither its details nor its listing can be had. Each listing of its parent has it
    /// asked for, and that must not have the parent listed again, for ever.
    #[test]
    fn a_folder_that_fails_in_both_ways_comes_to_rest() {
        let error = || Look::Failed("no".into());
        for inside in [names(&[("x", file(1))]), names(&[])] {
            let mut live = live_with(&[("d", folder())]);
            fill(&mut live, "d", inside);
            event(&mut live, "d", Change::Appeared, error());
            let mut count = 0;
            while live.waiting() > 0 && count < 100 {
                for (path, point) in asked(&mut live) {
                    let listing = match path.as_os_str().is_empty() {
                        true => names(&[("d", error())]),
                        false => failed(),
                    };
                    live.take_listing(&path, point, listing);
                    count += 1;
                }
            }
            assert!(count < 20, "{count}");
            assert!(live.failed.contains_key(Path::new("d")));
        }
    }

    #[test]
    fn a_listing_loses_to_a_later_delete() {
        let mut live = Live::new();
        let root = point(&mut live, "");
        event(&mut live, "a", Change::Vanished, Look::Nothing);
        live.take_listing(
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
        live.take_listing(Path::new(""), root, names(&[("edited", file(1))]));
        assert_eq!(paths(&live), ["edited", "new"]);
        assert_eq!(
            live.index.get(Path::new("edited")).and_then(|it| it.size),
            Some(9)
        );
    }

    #[test]
    fn a_listing_wins_over_what_was_known_before_it() {
        let mut live = live_with(&[("gone", file(1)), ("d", folder())]);
        let d = point(&mut live, "d");
        live.take_listing(Path::new("d"), d, names(&[("x", file(1))]));
        live.take_event(Event::Lost, |_| Look::Nothing);
        assert_eq!((live.lost, live.waiting()), (1, 1), "not live after a loss");
        let root = point(&mut live, "");
        live.take_listing(Path::new(""), root, names(&[("new", file(1))]));
        assert_eq!(paths(&live), ["new"]);
        assert_eq!(live.waiting(), 0);
    }

    #[test]
    fn after_a_loss_every_known_folder_is_read_again() {
        let mut live = live_with(&[("d", folder())]);
        let d = point(&mut live, "d");
        live.take_listing(Path::new("d"), d, names(&[("x", file(1))]));
        live.take_event(Event::Lost, |_| Look::Nothing);
        let root = point(&mut live, "");
        // An edit of a folder that is about to be read again must not hide it.
        event(&mut live, "d", Change::Edited, folder());
        live.take_listing(Path::new(""), root, names(&[("d", folder())]));
        let d = point(&mut live, "d");
        live.take_listing(Path::new("d"), d, names(&[]));
        assert_eq!(paths(&live), ["d"]);
    }

    #[test]
    fn a_listing_of_a_folder_that_was_replaced_is_void() {
        let mut live = live_with(&[("d", folder())]);
        let old = point(&mut live, "d");
        event(&mut live, "d", Change::Vanished, folder());
        let new = point(&mut live, "d");
        assert!(new > old);
        live.take_listing(Path::new("d"), old, names(&[("stale", file(1))]));
        assert_eq!((paths(&live), live.waiting()), (vec!["d".into()], 1));
        live.take_listing(Path::new("d"), new, names(&[("fresh", file(1))]));
        assert_eq!(paths(&live), ["d", "d/fresh"]);
    }

    #[test]
    fn a_folder_that_leaves_takes_everything_below_it() {
        let mut live = live_with(&[("d", folder()), ("d-not-below", file(1))]);
        let d = point(&mut live, "d");
        live.take_listing(Path::new("d"), d, names(&[("e", folder())]));
        let e = point(&mut live, "d/e");
        event(&mut live, "d", Change::Vanished, Look::Nothing);
        let forgotten: Vec<Work> = std::iter::from_fn(|| live.next_work()).collect();
        assert_eq!(
            forgotten,
            [Work::Forget("d".into()), Work::Forget(system("d/e"))]
        );
        live.take_listing(&system("d/e"), e, names(&[("late", file(1))]));
        event(&mut live, "d/e/late", Change::Edited, file(1));
        assert_eq!(paths(&live), ["d-not-below"]);
        assert_eq!(live.waiting(), 0);
    }

    /// Windows Server 2025 reports a renamed folder as modified as well. That must not
    /// void the listing that the new name asked for, nor ask for another.
    #[test]
    fn an_edit_after_a_folder_rename_changes_nothing() {
        let mut live = live_with(&[("d", folder())]);
        let d = point(&mut live, "d");
        live.take_listing(Path::new("d"), d, names(&[("x", file(1))]));
        event(&mut live, "d", Change::Vanished, Look::Nothing);
        event(&mut live, "moved", Change::Appeared, folder());
        event(&mut live, "moved", Change::Edited, folder());
        let moved = point(&mut live, "moved");
        live.take_listing(Path::new("moved"), moved, names(&[("x", file(1))]));
        assert_eq!(paths(&live), ["moved", "moved/x"]);
        // The same if it comes only after the listing.
        event(&mut live, "moved", Change::Edited, folder());
        assert_eq!(paths(&live), ["moved", "moved/x"]);
        assert_eq!((live.waiting(), live.next_work()), (0, None));
    }

    /// Windows reports a change of access as an edit of the folder. A listing that was
    /// refused before that edit and comes after it says nothing about the folder now.
    #[test]
    fn a_refusal_loses_to_a_later_edit_of_the_folder() {
        let mut live = live_with(&[("d", folder())]);
        let old = point(&mut live, "d");
        event(&mut live, "d", Change::Edited, folder());
        live.take_listing(Path::new("d"), old, Listing::Refused("no".into()));
        assert!(live.refused.is_empty(), "it may be listable now");
        let new = point(&mut live, "d");
        assert!(new > old, "it is asked for again");
        assert_eq!(live.waiting(), 1);
        // With no event since it was asked for, a refusal stands.
        live.take_listing(Path::new("d"), new, Listing::Refused("no".into()));
        assert_eq!(live.refused.keys().collect::<Vec<_>>(), [Path::new("d")]);
        assert_eq!(live.waiting(), 0);
    }

    /// The only folder the first scan still waits for can go before its listing comes.
    /// No other listing may follow, so the scan has to be over at that moment.
    #[test]
    fn the_first_scan_is_over_when_the_last_folder_it_waits_for_goes() {
        let mut live = live_with(&[("d", folder())]);
        let d = point(&mut live, "d");
        assert!(!live.scanned);
        event(&mut live, "d", Change::Vanished, Look::Nothing);
        assert_eq!(live.waiting(), 0);
        assert!(live.scanned, "nothing waits to be listed");
        live.take_listing(Path::new("d"), d, Listing::Gone);
        assert!(live.scanned);
    }

    /// K74. Nothing is called scanned, and so no answer `complete`, before the depths are right:
    /// here `a/b` is in a file. The scan can end with a listing and with an event.
    #[test]
    fn an_index_with_a_wrong_depth_does_not_end_the_first_scan() {
        for by_event in [false, true] {
            let mut live = Live::over(crate::blocks::tests::with_wrong_depth().into());
            let root = point(&mut live, "");
            let mut given = Ok(());
            if by_event {
                live.take_listing(
                    Path::new(""),
                    root,
                    names(&[("a", file(1)), ("d", folder())]),
                );
                given = live.apply(Event::Name("d".into(), Change::Vanished), |_| Look::Nothing);
            } else {
                given = given.and(live.listed(Path::new(""), root, names(&[("a", file(1))])));
            }
            assert_eq!(given, Err(Misfit::NoFolder(system("a/b"))), "{by_event}");
            assert!(!live.scanned);
        }
    }

    /// Events that the feed lost during the first scan do not end it.
    #[test]
    fn a_loss_during_the_first_scan_does_not_end_it() {
        let mut live = Live::new();
        live.take_event(Event::Lost, |_| Look::Nothing);
        assert_eq!((live.scanned, live.waiting()), (false, 1));
    }

    #[test]
    fn a_folder_that_becomes_something_else_is_emptied() {
        let mut live = live_with(&[("d", folder())]);
        let d = point(&mut live, "d");
        live.take_listing(Path::new("d"), d, names(&[("x", file(1))]));
        event(&mut live, "d", Change::Appeared, file(3));
        assert_eq!(paths(&live), ["d"]);
    }

    #[test]
    fn nothing_stays_or_arrives_below_a_refused_folder() {
        let mut live = live_with(&[("d", folder())]);
        let d = point(&mut live, "d");
        live.take_listing(Path::new("d"), d, names(&[("x", file(1))]));
        event(&mut live, "d", Change::Unsure, folder());
        let d = point(&mut live, "d");
        live.take_listing(Path::new("d"), d, Listing::Refused("no".into()));
        event(&mut live, "d/y", Change::Appeared, file(1));
        assert_eq!(paths(&live), ["d"]);
        assert_eq!(live.refused.len(), 1);
        // Access comes back.
        event(&mut live, "d", Change::Unsure, folder());
        let d = point(&mut live, "d");
        live.take_listing(Path::new("d"), d, names(&[("x", file(1))]));
        assert_eq!(paths(&live), ["d", "d/x"]);
        assert!(live.refused.is_empty());
    }

    #[test]
    fn a_root_that_can_be_listed_again_is_no_longer_unwatched() {
        let mut live = live_with(&[("a", file(1))]);
        event(&mut live, "", Change::Unsure, Look::Nothing);
        let root = point(&mut live, "");
        live.take_listing(Path::new(""), root, Listing::Refused("no".into()));
        assert_eq!((live.unwatched.len(), paths(&live).len()), (1, 0));
        event(&mut live, "", Change::Unsure, Look::Nothing);
        let root = point(&mut live, "");
        live.take_listing(Path::new(""), root, names(&[("a", file(1))]));
        assert_eq!((live.unwatched.len(), paths(&live).len()), (0, 1));
    }

    #[test]
    fn an_unreadable_entry_is_a_problem_until_it_is_read_or_gone() {
        let bad = || Look::Unreadable("no".into());
        let mut live = live_with(&[("a", bad()), ("b", bad())]);
        assert_eq!((live.failed.len(), live.index.len()), (2, 0));
        event(&mut live, "a", Change::Edited, file(1));
        event(&mut live, "b", Change::Vanished, Look::Nothing);
        assert_eq!((live.failed.len(), live.index.len()), (0, 1));
    }

    #[test]
    fn only_a_created_event_in_the_root_proves_a_marker() {
        let mut live = live_with(&[(".kojast-sync-1", file(0)), ("d", folder())]);
        let d = point(&mut live, "d");
        live.take_listing(Path::new("d"), d, names(&[]));
        event(&mut live, ".kojast-sync-1", Change::Edited, file(0));
        event(&mut live, "d/.kojast-sync-1", Change::Appeared, file(0));
        assert_eq!(live.marker, None);
        event(&mut live, ".kojast-sync-2", Change::Appeared, file(0));
        assert_eq!(live.marker, Some(".kojast-sync-2".into()));
        assert!(live.index.get(Path::new(".kojast-sync-2")).is_some());
    }

    #[test]
    fn a_root_that_is_gone_is_said_and_its_entries_stay() {
        let mut live = live_with(&[("a", file(1))]);
        event(&mut live, "", Change::Unsure, Look::Nothing);
        let root = point(&mut live, "");
        live.take_listing(Path::new(""), root, Listing::Gone);
        assert!(live.root_is_gone);
        assert_eq!(paths(&live), ["a"]);
    }
}
