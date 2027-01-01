//! The Windows feed: `ReadDirectoryChangesW`. One handle on the root covers everything
//! below it, so single folders are neither watched nor forgotten.
//!
//! The thread that has the [`Reader`] waits in one overlapped read after another. It is
//! overlapped only because a plain read cannot say when it has begun, and nothing is
//! captured before that. A thread that waits is otherwise enough: commands, listings
//! and the index have threads of their own, and nobody has to stop the wait, because
//! `kojast watch` ends as a program and the system then ends the read.
//!
//! Test names in comments are in `tests/windows_facts.rs`. Every one of them asserts,
//! on the real system, the behaviour relied on where it is named. The system calls are
//! in `windows_calls.rs`; everything here is safe code.
//!
//! The feed also names what is in folders that the user cannot list
//! (`names_below_a_folder_that_cannot_be_listed_are_reported`). Those names are passed
//! on, and `live.rs` drops them.

#[path = "windows_calls.rs"]
mod calls;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use kojast_core::live::{Change, Event, Listing, Look};
use windows_sys::Win32::Foundation::ERROR_NOTIFY_ENUM_DIR;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ACTION_ADDED, FILE_ACTION_MODIFIED, FILE_ACTION_REMOVED, FILE_ACTION_RENAMED_NEW_NAME,
    FILE_ACTION_RENAMED_OLD_NAME,
};

use crate::lister::{list, with_stand_ins};
use crate::walk::{is_gone, look};
use crate::{Error, Kind};
use calls::{Changes, heeds_case, id_of, open_to_ask, path_of};

/// Bytes that one read can return, and so also what the system keeps between two reads
/// (`what_is_kept_between_reads_has_the_size_of_the_first_read`).
const ROOM: u32 = 64 * 1024;

/// Bytes in a record before its name: three numbers of four bytes
/// (`a_read_gives_whole_records_and_the_last_ends_with_its_name`).
const HEAD: usize = 12;

pub struct Feed {
    root: PathBuf,
    /// Says when the first read has been issued. `None` once it has.
    begun: Option<Receiver<io::Result<()>>>,
    /// Short names that need not look like one. The system gives them in capitals
    /// (`a_change_through_a_short_name_is_reported_under_the_short_name`). By name alone: it stays
    /// when the folders above it are renamed, and a file made in place of another gets its short
    /// name without a word (`a_short_name_passes_to_the_next_file_and_leaves_an_open_one`). So
    /// none is ever taken out. Few are set by hand, but real names in capitals that are given by a
    /// rename are in here too. If there are `MOST_NAMES`, each name that can be set counts as one.
    known_short: BTreeSet<OsString>,
    /// Of the names that may be short ones, those that a change was reported below since the last
    /// loss, after which all is read again. If there are `MOST_NAMES`, each name counts as one.
    gone_through: BTreeSet<OsString>,
    /// The name in the last record, if that was the first half of a rename.
    renamed: Option<OsString>,
    /// What each name that may be a short one led to when it was last looked up, and its id, as
    /// something else can get the same name. Dropped when the name goes or what it led to does,
    /// all of it after a loss, and at any time without harm: see `old_in`.
    led_to: BTreeMap<PathBuf, (OsString, u64)>,
    /// Folders in which a short name went, or one of `there`, since `look_again` was last called.
    shortened: BTreeMap<PathBuf, Shortened>,
    /// Folders in which something new was reported and that were there when the disk was asked,
    /// so that it is not asked for each new file. No guess about later: `forget_what_went`.
    there: BTreeSet<PathBuf>,
    /// How many times the disk was asked whether a folder is there.
    #[cfg(test)]
    folders_asked: std::cell::Cell<usize>,
    /// How many times a file was asked whether its folder is right about it.
    #[cfg(test)]
    asked: std::cell::Cell<usize>,
    /// Files that go between the listing of their folder and the question to them.
    #[cfg(test)]
    going: std::cell::RefCell<Vec<PathBuf>>,
    /// How many names were looked up on the disk.
    #[cfg(test)]
    looked_up: std::cell::Cell<usize>,
}

/// What is to be done about a folder in which short names went: see `Feed::look_again`.
#[derive(Default)]
struct Shortened {
    /// Whether all below it is to be read, and not the folder alone.
    in_depth: bool,
    /// What the names had led to.
    files: BTreeSet<OsString>,
    /// Whether nobody knows that of one of them.
    ask_all: bool,
}

/// How many are kept in `Feed::led_to`. Names whose folder went stay in it.
const MOST_LED_TO: usize = 256;

/// How many are kept in `Feed::known_short`, and in `Feed::gone_through`.
const MOST_NAMES: usize = 1024;

/// How many are kept in `Feed::there`. Each name that goes is looked for among them.
const MOST_THERE: usize = 256;

/// Where the root is.
pub struct Place {
    root: PathBuf,
    /// The watched folder itself, wherever it is now. Not the handle that is read from,
    /// which must have no other use.
    folder: File,
    /// Whether the root could be listed when that was last asked.
    listable: bool,
}

pub struct Reader {
    changes: Changes,
    begun: Option<Sender<io::Result<()>>>,
}

/// While the root is open, and `Place` has it open, no folder above it can be moved
/// (`a_folder_cannot_be_renamed_while_something_below_it_is_open`). So "not found" is about
/// the name.
pub const ROOT_CAN_BE_AWAY: bool = false;

/// Not needed here, see [`ROOT_CAN_BE_AWAY`].
pub struct Held(PathBuf);

impl Held {
    pub fn at(&self, path: &Path) -> PathBuf {
        self.0.join(path)
    }
}

impl Feed {
    pub fn open(root: &Path) -> Result<(Self, Reader, Place), Error> {
        let failed = |e| Error::io("watch", root, e);
        let mut place = Place {
            root: root.to_path_buf(),
            folder: open_to_ask(root).map_err(failed)?,
            listable: true,
        };
        let changes = Changes::of(root).map_err(failed)?;
        let (begin, begun) = channel();
        let feed = Feed {
            root: root.to_path_buf(),
            begun: Some(begun),
            known_short: BTreeSet::new(),
            gone_through: BTreeSet::new(),
            renamed: None,
            led_to: BTreeMap::new(),
            shortened: BTreeMap::new(),
            there: BTreeSet::new(),
            #[cfg(test)]
            folders_asked: Default::default(),
            #[cfg(test)]
            asked: Default::default(),
            #[cfg(test)]
            going: Default::default(),
            #[cfg(test)]
            looked_up: Default::default(),
        };
        // `place` was opened first and is still there, so both are the same folder.
        place.look().map_err(failed)?;
        let reader = Reader {
            changes,
            begun: Some(begin),
        };
        Ok((feed, reader, place))
    }

    /// The first time, waits until the reader has issued its first read: only then are
    /// changes captured (`capture_begins_with_the_first_read_and_not_with_opening`),
    /// and from then on also between reads
    /// (`changes_between_two_reads_are_kept_in_order_across_folders`).
    pub fn watch(&mut self, _folder: &Path) -> io::Result<()> {
        match self.begun.take() {
            None => Ok(()),
            Some(begun) => {
                let ended = |_| io::Error::other("the reader of changes ended");
                begun.recv().map_err(ended)?
            }
        }
    }

    pub fn hold(&self) -> io::Result<Held> {
        Ok(Held(self.root.clone()))
    }

    pub fn watch_in(&mut self, _root: &Held, folder: &Path) -> io::Result<()> {
        self.watch(folder)
    }

    pub fn forget(&mut self, _folder: &Path) -> io::Result<()> {
        Ok(())
    }

    /// `is_settled` is `Live::is_settled`.
    pub fn next_events(
        &mut self,
        batch: &mut &[u8],
        is_settled: &dyn Fn(&Path) -> bool,
    ) -> io::Result<Vec<Event>> {
        if batch.is_empty() {
            // `an_overflow_is_a_read_without_bytes_and_the_feed_recovers`
            self.renamed = None;
            self.led_to.clear();
            self.gone_through.clear();
            self.there.clear();
            return Ok(vec![Event::Lost]);
        }
        let record = Record::take(batch)?;
        // A rename is two records, and for a folder some systems then report the new name
        // as modified (`a_rename_in_a_folder_is_an_old_and_a_new_name`). A move removes and
        // adds (`a_move_to_another_folder_is_removed_and_added`). Neither is put together
        // again: each name is looked at. What was added can still turn into a link
        // (`a_new_junction_is_reported_as_added_and_then_modified`).
        let change = match record.action {
            FILE_ACTION_ADDED | FILE_ACTION_RENAMED_NEW_NAME => Change::Appeared,
            FILE_ACTION_REMOVED | FILE_ACTION_RENAMED_OLD_NAME => Change::Vanished,
            FILE_ACTION_MODIFIED => Change::Edited,
            _ => Change::Unsure, // Not known, so assume the most.
        };
        if record.action == FILE_ACTION_RENAMED_NEW_NAME {
            self.note_if_set_by_hand(&record.name);
        }
        let is_old = record.action == FILE_ACTION_RENAMED_OLD_NAME;
        let name = self.with_its_folders(&record.name);
        let event = name.and_then(|name| self.event(&name, true, change, is_settled));
        // If that name leads nowhere, what had it has left, and has a record of its own for that
        // with its folders as they are. A listing in its place can bring an old size of another
        // file, see `look_again`. But a file that went can have no other record than this
        // (`a_file_made_anew_that_its_own_handle_deletes_is_reported_in_capitals_alone`).
        let is_found = |event: &Event| match event {
            Event::Name(_, Change::Touched) => change == Change::Vanished,
            Event::Name(_, found) => *found == change,
            Event::Lost => true,
        };
        // An event that is not taken leaves its traces in the feed. Those of a removal do all that
        // its event would, but the record as it came would have each file asked once more.
        let event = event.filter(is_found);
        let event = event.or_else(|| self.event(&record.name, false, change, is_settled));
        let mut events = Vec::from_iter(event);
        if change == Change::Vanished {
            self.forget_what_led_to(&events);
        }
        match change {
            Change::Appeared => {
                let event = events.pop();
                events.extend(event.map(|event| self.where_there_is_a_folder(event)));
            }
            Change::Edited => {}
            _ => events.iter().for_each(|event| self.forget_what_went(event)),
        }
        self.renamed = is_old.then_some(record.name);
        Ok(events)
    }

    /// The next file can get the short name of one that went under its long name, and no record
    /// says so. That one can come back under its long name, and is then there without the short
    /// one.
    fn forget_what_led_to(&mut self, events: &[Event]) {
        if let [Event::Name(path, _)] = events {
            self.led_to.retain(|short, (real, _)| {
                short.parent() != path.parent() || Some(&**real) != path.file_name()
            });
        }
    }

    /// The files of which `folder` says something else than they do. One that is gone by then is
    /// none of them: the listing that follows says so, and until then its record needs the entry
    /// to be told by.
    fn old_in(&self, folder: &Path) -> Vec<OsString> {
        let full = self.root.join(folder);
        let Listing::Names(names) = list(&full) else {
            return Vec::new();
        };
        #[cfg(test)]
        for path in self.going.take() {
            drop(fs::remove_file(path));
        }
        // An odd name is no entry here, and must not be joined to a path.
        let mut names = with_stand_ins(names);
        names.retain(|(name, listed)| match listed {
            Look::Entry(it) if it.kind != Kind::Folder => {
                #[cfg(test)]
                self.asked.set(self.asked.get() + 1);
                let now = look(&full.join(name));
                now != Look::Nothing && now != *listed
            }
            _ => false,
        });
        names.into_iter().map(|(name, _)| name).collect()
    }

    /// A short name that is set is a new name after the old short one, or after none, and always
    /// in capitals (`a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set`). What
    /// is on the disk is not asked: by now the name can be gone, or something else's. A rename
    /// from one such name to another looks the same, and then that name costs more than it must.
    fn note_if_set_by_hand(&mut self, name: &OsStr) {
        let (name, old) = (Path::new(name), self.renamed.as_deref().map(Path::new));
        let is_rename = old.is_some_and(|old| old.parent() == name.parent() && !can_be_set(old));
        if can_be_set(name) && !is_rename && self.known_short.len() < MOST_NAMES {
            self.known_short
                .extend(name.file_name().map(OsStr::to_os_string));
        }
    }

    /// Says a record as an event about names as they are on the disk. A record can hold
    /// short names, like `ALONGF~1.TEX`
    /// (`a_change_through_a_short_name_is_reported_under_the_short_name`). Nothing if the
    /// index has no place for what it is about.
    ///
    /// If the folders in `name` were in capitals, and `with_its_folders` corrected them, what it
    /// is about was made anew, and is no folder
    /// (`a_file_made_anew_under_its_short_name_is_reported_with_its_folders_in_capitals`).
    fn event(
        &mut self,
        name: &OsStr,
        is_corrected: bool,
        change: Change,
        is_settled: &dyn Fn(&Path) -> bool,
    ) -> Option<Event> {
        let units: Vec<u16> = name.encode_wide().collect();
        let parts = units.split(|unit| *unit == u16::from(b'\\'));
        let mut path = PathBuf::new();
        let mut parts = parts.map(OsString::from_wide).peekable();
        while let Some(part) = parts.next() {
            let is_last = parts.peek().is_none();
            if !is_one_name(&part) {
                // The folder's listing gives it a name that it can have here, names it as
                // failed, and says when it is gone. Nothing below it is indexed, and what is
                // written in it changes nothing.
                let is_told = is_last && change != Change::Edited;
                return is_told.then_some(Event::Name(path, Change::Touched));
            }
            if !self.is_perhaps_short(&part) {
                path.push(part);
                continue;
            }
            if !is_last && self.gone_through.len() < MOST_NAMES {
                self.gone_through.insert(part.clone());
            }
            let whole = path.join(&part);
            let now = self.real_name(&whole);
            if is_last && change == Change::Vanished {
                // What the name still leads to is not what has lost it. Nor is it known who did if
                // the file that had it is gone too: that lost it without a record, and this one is
                // about another.
                let was = self.led_to.remove(&whole);
                let was = was.filter(|was| !now.as_ref().is_ok_and(|now| now == was));
                let is_there = |was: &(OsString, u64)| {
                    let there = self.real_name(&path.join(&was.0));
                    there.is_ok_and(|there| there == *was)
                };
                let was = was.filter(|was| was.0 == part || is_there(was));
                // It was a real name if it was seen as one, or if the index has it as an entry and
                // nothing has it now. Then this is an event like any other. A look for a short name
                // can have found a new real one ahead of its record; but each that is found, and is
                // not gone without a record, is taken for one record at the most, and the short
                // name has a record too, so one is left over that finds none.
                let is_real = match &was {
                    Some((name, _)) => *name == part,
                    None => is_settled(&whole) && now.is_err_and(|e| is_gone(&e)),
                };
                if is_real {
                    path = whole;
                    break;
                }
                // Nobody can tell which name in that folder it was, and what has it now has an
                // event of its own. The folder's listing says what is gone (rule 6 of
                // `live.rs`), and has what was changed under this name when something else had
                // it already, which was looked at in its place. This says nothing about the
                // folder itself, and what replaces that has an event of its own too. But what was
                // changed below another folder that had the name only reading all of it finds.
                let gone = self.shortened.entry(path.clone()).or_default();
                // What is made anew is no folder, and a reading in depth can bring an old size of a
                // file below this one, which is not asked.
                gone.in_depth |= !is_corrected
                    && (self.gone_through.contains(&part) || self.gone_through.len() >= MOST_NAMES);
                // With such an entry, this may be about that, and what was seen to have the name
                // can have lost it to another without a record. Then the next one is not about it.
                // Nor is one in capitals about what another record has seen to have the name.
                gone.ask_all |= is_corrected || was.is_none() || is_settled(&whole);
                gone.files.extend(was.map(|(name, _)| name));
                // The rest is kept back, see `look_again`. A listing comes after the reads that
                // are there already, so all of them come before the files are asked. And each
                // such record has one that follows it: what it was about can still be an entry,
                // which would be believed for the next one, and is gone before the files are
                // asked.
                return Some(Event::Name(path, Change::Touched));
            }
            match now {
                // If the short name has gone to something else since the change, then what
                // had it has an event of its own for that, or the short name has, as above.
                Ok((real, id)) => {
                    // With an entry, only that one is asked when the name goes, and not the others
                    // in the folder that are losing theirs. So none is made that need not be.
                    if !is_corrected {
                        if self.led_to.len() >= MOST_LED_TO {
                            self.led_to.pop_first();
                        }
                        self.led_to.insert(whole, (real.clone(), id));
                    }
                    path.push(real);
                }
                Err(e) if is_last && is_gone(&e) => {
                    return Some(Event::Name(path, Change::Touched));
                }
                // It may still be there, or the change was below it. Then only reading all
                // of the folder finds it.
                Err(_) => return Some(Event::Name(path, Change::Unsure)),
            }
        }
        // `a_change_of_access_is_a_modified_folder_but_not_for_the_root`: a folder that
        // was refused is read again by any event; one that is refused now needs this.
        if change == Change::Edited && self.is_refused(&path) {
            return Some(Event::Name(path, Change::Unsure));
        }
        Some(Event::Name(path, change))
    }

    /// Whether a name can be a short one, by its form or by what was reported.
    fn is_perhaps_short(&self, name: &OsStr) -> bool {
        let is_known = self.known_short.contains(name)
            || self.known_short.len() >= MOST_NAMES && can_be_set(Path::new(name));
        is_known || may_be_short(name)
    }

    /// The name of a record with the folders in it spelled as on the disk, if they are all in
    /// capitals and a short name follows them. Then their own names can have small letters
    /// (`a_file_made_anew_under_its_short_name_is_reported_with_its_folders_in_capitals`). The
    /// short names stay, see `event`. So does a folder in capitals with none after it: issue 157.
    ///
    /// None if the record is to be taken as it is: one of the folders is in one that heeds case,
    /// where the name can be that of several (`a_folder_that_heeds_case_is_reported_in_capitals_too`,
    /// issue 158), or the disk does not say, or it says that all are spelled so. If a folder has
    /// gone, that has an event of its own.
    fn with_its_folders(&self, name: &OsStr) -> Option<OsString> {
        let units: Vec<u16> = name.encode_wide().collect();
        let parts = units.split(|unit| *unit == u16::from(b'\\'));
        let mut parts = Vec::from_iter(parts.map(OsString::from_wide));
        let last_short = parts.iter().rposition(|part| self.is_perhaps_short(part))?;
        let above_it = &parts[..last_short];
        if above_it.iter().any(|it| has_small(it))
            || above_it.iter().all(|it| self.is_perhaps_short(it))
        {
            return None;
        }
        let folders = parts.len() - 1;
        let mut path = self.root.clone();
        for part in parts.iter_mut().take(folders.min(last_short + 1)) {
            let heeds = open_to_ask(&path).and_then(|folder| heeds_case(&folder));
            // Dropped: why the disk does not say. Then all is as if it had not been asked.
            if heeds.ok()? {
                return None;
            }
            path.push(&*part);
            if !self.is_perhaps_short(part) {
                // Dropped: the same.
                *part = self.real_name(&path).ok()?.0;
            }
        }
        // A folder that is in capitals on the disk is so in every record, whatever that is about.
        Some(parts.join(OsStr::new("\\"))).filter(|corrected| corrected != name)
    }

    /// The same event, about something new, or a touch of the nearest folder there is above it
    /// if the disk has none where it should be. Then that folder has gone since, which has an
    /// event of its own; or it never was one, and the name has a backslash in it, which only
    /// the listing of the folder it is in can tell. Of what is gone nothing is said here: at the
    /// worst its name stays failed, and a deleted tree would have a listing for all in it.
    fn where_there_is_a_folder(&mut self, event: Event) -> Event {
        let Event::Name(path, change) = &event else {
            return event;
        };
        let is_new = *change == Change::Appeared;
        // Any other is about names in the folder itself.
        let folder = if is_new {
            path.parent()
        } else {
            Some(path.as_path())
        };
        let folder = folder.unwrap_or(Path::new(""));
        if folder.as_os_str().is_empty() || self.there.contains(folder) {
            return event;
        }
        let mut above = folder.ancestors();
        match above.find(|path| path.as_os_str().is_empty() || self.is_folder(path)) {
            Some(there) if there != folder => Event::Name(there.into(), Change::Touched),
            _ => {
                if self.there.len() >= MOST_THERE {
                    self.there.pop_first();
                }
                self.there.insert(folder.to_path_buf());
                event
            }
        }
    }

    /// Takes out of `there` what may have gone, by the event about a name that went. A folder
    /// goes before anything else can have its name, and the feed says so in that order.
    ///
    /// If it was in there, the folder above it is to be listed too. A name such as `a\b` that
    /// was reported while there was a folder `a` was taken for a name in that one, and with `a`
    /// gone nothing else would say what it was. That is kept back, see `look_again`: one listing
    /// does for all that went until then, and what goes while it is awaited has another.
    fn forget_what_went(&mut self, event: &Event) {
        let Event::Name(path, change) = event else {
            return;
        };
        let was_there = *change == Change::Vanished && self.there.contains(path);
        // Else it had a short name, or is not known: any folder in `path` may be the one.
        let is_itself = *change == Change::Vanished;
        let went = |folder: &PathBuf| folder.starts_with(path) && (is_itself || folder != path);
        self.there.retain(|folder| !went(folder));
        if let Some(above) = path.parent().filter(|_| was_there) {
            self.shortened.entry(above.into()).or_default();
        }
    }

    /// Any error that does not say "gone" says nothing.
    fn is_folder(&self, path: &Path) -> bool {
        #[cfg(test)]
        self.folders_asked.set(self.folders_asked.get() + 1);
        let there = fs::symlink_metadata(self.root.join(path));
        there.map_or_else(|e| !is_gone(&e), |there| there.is_dir())
    }

    /// How `path` is spelled on the disk, or why that cannot be found out. That
    /// others have it open does not matter
    /// (`a_file_that_is_open_for_one_program_alone_can_be_asked_about`).
    fn real_name(&self, path: &Path) -> io::Result<(OsString, u64)> {
        #[cfg(test)]
        self.looked_up.set(self.looked_up.get() + 1);
        let file = open_to_ask(&self.root.join(path))?;
        let real = path_of(&file)?;
        let name = real.file_name().map(OsStr::to_os_string);
        let name = name.ok_or_else(|| io::Error::other("it has no name"))?;
        Ok((name, id_of(&file)?))
    }

    fn is_refused(&self, path: &Path) -> bool {
        let listed = fs::read_dir(self.root.join(path));
        listed.is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
    }

    /// While a short name is being taken away, its folder has an old size and time of the file,
    /// and nothing is reported when that is over
    /// (`a_folder_is_wrong_about_a_file_while_its_short_name_is_taken_away`). So the file is
    /// looked at after the folder is read anew. If nobody knows which one it was, all are asked
    /// first, and those that say something else are it; if none does, that is over, and a
    /// listing from now on is right. That is dear, so it is done once for all names that went
    /// until nothing is awaited, and not for each read. A folder comes before what is in it.
    pub fn look_again(&mut self) -> io::Result<Vec<Event>> {
        let mut events = Vec::new();
        for (folder, mut gone) in std::mem::take(&mut self.shortened) {
            if gone.ask_all {
                gone.files.extend(self.old_in(&folder));
            }
            let change = match gone.in_depth {
                true => Change::Unsure,
                false => Change::Touched,
            };
            let edited = |name| Event::Name(folder.join(name), Change::Edited);
            events.push(Event::Name(folder.clone(), change));
            events.extend(gone.files.into_iter().map(edited));
        }
        Ok(events)
    }
}

impl Place {
    /// The feed says nothing when the root is moved or its access changes
    /// (`a_root_that_moves_is_not_reported_but_its_handle_knows_the_new_path`,
    /// `a_change_of_access_is_a_modified_folder_but_not_for_the_root`), so it is asked.
    /// If the root is deleted the feed ends, and this then says why
    /// (`a_root_that_is_deleted_ends_the_read_with_an_error`). Any error but "gone" says
    /// nothing about the root.
    pub fn look(&mut self) -> io::Result<Option<Event>> {
        match path_of(&self.folder) {
            Ok(path) if path == self.root => {}
            Ok(_) => return Err(io::ErrorKind::NotFound.into()),
            // A folder that was deleted may have no path to give.
            Err(e) => {
                return Err(fs::symlink_metadata(&self.root)
                    .err()
                    .filter(is_gone)
                    .unwrap_or(e));
            }
        }
        let listable = Self::is_listable(fs::read_dir(&self.root))?;
        let changed = std::mem::replace(&mut self.listable, listable) != listable;
        Ok(changed.then(|| Event::Name(PathBuf::new(), Change::Unsure)))
    }

    /// Whether the root can be listed, by what came of asking. Why not is found and kept by the
    /// listing that follows a change. An error that says nothing about it is no change: the
    /// whole tree would be listed for it.
    pub fn is_listable<T>(asked: io::Result<T>) -> io::Result<bool> {
        match asked {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied || is_gone(&e) => Ok(false),
            Err(e) => Err(e),
        }
    }
}

/// Whether what is at `path` has exactly that name. Windows also finds it by its short
/// name and in any other case, so after a rename from `a` to `A` there still seems to
/// be an `a` (`names_have_the_case_that_is_on_the_disk`,
/// `the_path_of_an_open_file_is_spelled_as_on_the_disk`).
pub fn is_spelled_so(path: &Path) -> io::Result<bool> {
    match open_to_ask(path).and_then(|file| path_of(&file)) {
        Ok(real) => Ok(real.file_name() == path.file_name()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(e),
        // It cannot be opened even to ask. Its folder may still name it
        // (`a_file_that_cannot_be_opened_even_to_ask_is_named_by_its_folder`).
        Err(e) => {
            for item in fs::read_dir(path.parent().ok_or(e)?)? {
                if Some(item?.file_name().as_os_str()) == path.file_name() {
                    return Ok(true);
                }
            }
            Ok(false)
        }
    }
}

/// Whether a name has the form of the short names that Windows makes: `~` and a number at
/// the end of the first part (`a_short_name_made_by_the_system_has_a_tilde_and_a_number`). One
/// set by hand can look different, see [`can_be_set`].
fn may_be_short(name: &OsStr) -> bool {
    let units: Vec<u16> = name.encode_wide().collect();
    let first = units.split(|unit| *unit == u16::from(b'.')).next();
    let first = first.unwrap_or(&[]);
    let is_digit = |unit: &u16| (u16::from(b'0')..=u16::from(b'9')).contains(unit);
    let digits = first.iter().rev().take_while(|unit| is_digit(unit)).count();
    let before = first[..first.len() - digits].last();
    is_of_short_form(&units) && digits > 0 && before == Some(&u16::from(b'~'))
}

/// Eight units and an extension of three.
fn is_of_short_form(name: &[u16]) -> bool {
    let mut parts = name
        .split(|unit| *unit == u16::from(b'.'))
        .map(<[u16]>::len);
    let (first, extension) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    first <= 8 && extension <= 3 && parts.next().is_none()
}

/// Whether the last name in `path` is as Windows reports a short name that was set by hand.
fn can_be_set(path: &Path) -> bool {
    path.file_name().is_some_and(|name| {
        let units: Vec<u16> = name.encode_wide().collect();
        is_of_short_form(&units) && !has_small(name)
    })
}

/// Whether a name is surely not in capitals. Letters other than these are not looked at.
fn has_small(name: &OsStr) -> bool {
    let small = u16::from(b'a')..=u16::from(b'z');
    name.encode_wide().any(|unit| small.contains(&unit))
}

/// By the rule of the listings, so that both take the same names for odd ones.
fn is_one_name(name: &OsStr) -> bool {
    let kept = with_stand_ins(vec![(name.to_os_string(), Look::Nothing)]);
    kept.iter().all(|(kept, _)| kept == name)
}

impl Reader {
    /// Waits for changes. An empty batch means that some were lost, also when a single
    /// one was too long (`a_change_that_does_not_fit_the_waiting_read_is_an_overflow`), and
    /// whichever way the system says so.
    pub fn next(&mut self) -> io::Result<Vec<u8>> {
        let begun = self.begun.take();
        let read = self.changes.read(ROOM, begun.clone());
        self.heard(read, begun)
    }

    /// What came of a read. `begun` is there if it was the first. The second form of a loss is
    /// by Microsoft's description of the call only: no drive at hand has shown it.
    fn heard(
        &mut self,
        read: io::Result<Vec<u8>>,
        begun: Option<Sender<io::Result<()>>>,
    ) -> io::Result<Vec<u8>> {
        // Dropped: nothing. This constant fits.
        let lost = i32::try_from(ERROR_NOTIFY_ENUM_DIR).ok();
        if read.as_ref().is_err_and(|e| e.raw_os_error() == lost) {
            self.begun = begun; // Perhaps it was not heard yet. Twice does no harm.
            return Ok(Vec::new());
        }
        if let (Err(e), Some(begun)) = (&read, begun) {
            let same = e.raw_os_error().map(io::Error::from_raw_os_error);
            // Dropped: heard only if the read never began; the error itself is returned.
            let _ = begun.send(Err(same.unwrap_or_else(|| e.kind().into())));
        }
        read
    }
}

/// One `FILE_NOTIFY_INFORMATION`: the distance to the next one, the action and the
/// length of the name, four bytes each, then the name in 16-bit units, as they are on
/// the disk (`odd_names_are_reported_unchanged`).
struct Record {
    action: u32,
    name: OsString,
}

impl Record {
    /// Takes the first record off `batch`. Bytes that do not fit are an error.
    fn take(batch: &mut &[u8]) -> io::Result<Self> {
        Self::split(batch).ok_or_else(|| io::Error::other("Windows gave a broken record"))
    }

    fn split(batch: &mut &[u8]) -> Option<Self> {
        let (head, after) = batch.split_at_checked(HEAD)?;
        // Dropped: nothing. Four bytes always fit.
        let number = |at: usize| Some(u32::from_ne_bytes(head.get(at..at + 4)?.try_into().ok()?));
        // Dropped: why it does not fit. `take` returns an error for it.
        let next = usize::try_from(number(0)?).ok()?;
        // Dropped: the same.
        let length = usize::try_from(number(8)?).ok()?;
        let (name, _) = after.split_at_checked(length)?;
        if length == 0 || length % 2 != 0 {
            return None;
        }
        // The last record has no next one and ends with its name.
        let end = if next == 0 { HEAD + length } else { next };
        if end < HEAD + length {
            return None;
        }
        let rest = batch.get(end..)?;
        // A next one that is not there.
        if next != 0 && rest.is_empty() {
            return None;
        }
        *batch = rest;
        let units = name
            .as_chunks()
            .0
            .iter()
            .map(|unit| u16::from_ne_bytes(*unit));
        Some(Record {
            action: number(4)?,
            name: OsString::from_wide(&units.collect::<Vec<_>>()),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use kojast_core::live::{Live, Work};

    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;

    use super::calls::{begin_to_strip, delete_by, rename_by, strip_by, to_rename_by};
    use super::*;
    use crate::Row;
    use crate::denied::Denied;
    use crate::walk::not_seen;

    fn record(next: u32, action: u32, name: &str) -> Vec<u8> {
        let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_ne_bytes).collect();
        let length = u32::try_from(units.len()).unwrap_or(0);
        let numbers = [next, action, length].map(u32::to_ne_bytes);
        [numbers.concat(), units].concat()
    }

    #[test]
    fn a_broken_record_is_an_error_and_never_skipped() {
        let mut whole = record(20, FILE_ACTION_ADDED, "abc");
        whole.extend([0, 0]);
        whole.extend(record(0, FILE_ACTION_REMOVED, "d"));
        for length in (1..20).chain([20]) {
            assert!(Record::take(&mut &whole[..length]).is_err(), "{length}");
        }
        for (next, name) in [(16, "abc"), (4, "a"), (400, "a"), (0, "")] {
            let broken = record(next, FILE_ACTION_ADDED, name);
            assert!(
                Record::take(&mut broken.as_slice()).is_err(),
                "{next} {name}"
            );
        }
        let mut batch = whole.as_slice();
        for expected in [(FILE_ACTION_ADDED, "abc"), (FILE_ACTION_REMOVED, "d")] {
            let record = Record::take(&mut batch).ok();
            let record = record.map(|r| (r.action, r.name));
            assert_eq!(record, Some((expected.0, expected.1.into())));
        }
        assert!(batch.is_empty());
    }

    #[test]
    fn only_names_of_the_short_form_are_taken_for_short_names() {
        for short in ["ALONGF~1.TEX", "a~1", "AB12C3~1", "ALONG~12.T", "~1"] {
            assert!(may_be_short(short.as_ref()), "{short}");
        }
        for not in [
            "file~",
            "~$doc.docx",
            "a~b",
            "toolong~1",
            "a~1.text",
            "a~1.b.c",
            "a1",
            "",
        ] {
            assert!(!may_be_short(not.as_ref()), "{not}");
        }
    }

    /// Only the last part of a path may be missing: a change below a part that is not
    /// found can be in a folder that is still there under its long name.
    #[test]
    fn a_short_name_that_is_gone_touches_its_folder() -> Result<(), Box<dyn std::error::Error>> {
        let name = format!("kojast-short-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        fs::create_dir_all(root.join("d").join("shut~1"))?;
        let root = fs::canonicalize(root)?;
        let (mut feed, ..) = Feed::open(&root)?;
        let shut = Denied::rights(root.join("d").join("shut~1"), "F")?;
        let mut wrong = Vec::new();
        for (name, change, folder, expected) in [
            ("x~1", Change::Appeared, "", Change::Touched),
            (r"d\x~1", Change::Edited, "d", Change::Touched),
            (r"x~1\f", Change::Appeared, "", Change::Unsure),
            (r"d\A~1\b\c", Change::Edited, "d", Change::Unsure),
        ] {
            let event = feed.event(name.as_ref(), false, change, &|_| false);
            if event != Some(Event::Name(folder.into(), expected)) {
                wrong.push((name, event));
            }
        }
        let is_shut = feed.real_name(Path::new(r"d\shut~1")).is_err();
        let event = feed.event(r"d\shut~1".as_ref(), false, Change::Edited, &|_| false);
        drop(shut);
        fs::remove_dir_all(&root)?;
        assert!(wrong.is_empty(), "{wrong:?}");
        assert!(is_shut, "it can be asked");
        assert_eq!(event, Some(Event::Name("d".into(), Change::Unsure)));
        Ok(())
    }

    /// Not a folder, so the system refuses the first read. The reason must come out
    /// where the start of the feed is waited for, and the wait must end.
    #[test]
    fn a_feed_that_cannot_begin_says_why() -> Result<(), Box<dyn std::error::Error>> {
        let root = fs::canonicalize(std::env::current_exe()?)?;
        let (mut feed, mut reader, _) = Feed::open(&root)?;
        let read = std::thread::spawn(move || reader.next().map_err(|e| e.raw_os_error()));
        let watched = feed.watch(Path::new("")).map_err(|e| e.raw_os_error());
        let read = read.join().map_err(|_| "the reader panicked")?;
        assert!(matches!(watched, Err(Some(_))), "{watched:?}");
        assert_eq!(read.err(), watched.err());
        Ok(())
    }

    /// The start-up of `watch.rs`: the scan begins when `watch` has returned, so any
    /// change after that must come through the feed.
    #[test]
    fn a_change_right_after_watch_has_returned_is_seen() -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("kojast-feed-{}", std::process::id()));
        fs::create_dir(&root)?;
        let mut missed = 0;
        for n in 0..100 {
            let (mut feed, mut reader, _) = Feed::open(&fs::canonicalize(&root)?)?;
            let (send, batches) = channel();
            std::thread::spawn(move || send.send(reader.next().is_ok()));
            feed.watch(Path::new(""))?;
            fs::create_dir(root.join(n.to_string()))?;
            let limit = std::time::Duration::from_secs(5);
            missed += usize::from(batches.recv_timeout(limit) != Ok(true));
            if missed > 0 {
                break;
            }
        }
        fs::remove_dir_all(&root)?;
        assert_eq!(missed, 0);
        Ok(())
    }

    /// A real session, recorded by `cargo xtask churn --record`; its `manifest.txt`
    /// says how. The parser must take it apart without a remainder and find the
    /// marker last.
    #[test]
    fn a_recorded_session_is_read_to_its_last_byte() -> Result<(), Box<dyn std::error::Error>> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/windows");
        let feed = folder.join("feed.bin");
        let bytes = fs::read(&feed)?;
        let manifest = fs::read_to_string(folder.join("manifest.txt"))?;
        let hash = std::process::Command::new("certutil")
            .arg("-hashfile")
            .arg(&feed)
            .arg("SHA256")
            .output()?;
        let hash = String::from_utf8_lossy(&hash.stdout).into_owned();
        let hash = hash.lines().nth(1).ok_or("no hash")?;
        assert_eq!(hash.len(), 64);
        assert!(manifest.contains(hash), "feed.bin is not the recorded one");

        let mut batch = bytes.as_slice();
        let mut records = Vec::new();
        while !batch.is_empty() {
            records.push(Record::take(&mut batch)?);
        }
        assert!(records.len() > 200);
        for action in [
            FILE_ACTION_ADDED,
            FILE_ACTION_REMOVED,
            FILE_ACTION_MODIFIED,
            FILE_ACTION_RENAMED_OLD_NAME,
            FILE_ACTION_RENAMED_NEW_NAME,
        ] {
            assert!(records.iter().any(|r| r.action == action), "{action}");
        }
        assert!(records.iter().all(|r| (1..=5).contains(&r.action)));
        let added = |r: &&Record| r.action == FILE_ACTION_ADDED;
        let last = records.iter().rev().find(added).ok_or("no added")?;
        assert_eq!(last.name, ".kojast-sync-1");
        Ok(())
    }

    /// X-W30a-3 and X-W30a-1. No program of this system can make such a name, so the records
    /// are made by hand and given to the feed as bytes, which is all it ever gets. The listing
    /// is what `lister.rs` makes of a disk that has the name.
    #[test]
    fn a_name_that_is_not_one_here_and_comes_by_an_event_is_failed() -> TestResult {
        let mut held = Held::new()?;
        held.catch_up()?;
        fs::create_dir(held.root.join("d"))?;
        held.catch_up()?;
        for (folder, odd) in [
            ("", "a:b"),
            ("d", "a:b"),
            ("d", "file:stream"),
            ("d", "a/b"),
        ] {
            let name = match folder {
                "" => odd.to_string(),
                folder => format!(r"{folder}\{odd}"),
            };
            let has_it = || vec![(odd.into(), look(&held.root.join("d")))];
            let has_it = Listing::Names(with_stand_ins(has_it()));
            let is_gone = Listing::Names(Vec::new());
            let live = &mut held.live;
            for (action, listing, failed) in [
                (FILE_ACTION_ADDED, has_it.clone(), 1),
                (FILE_ACTION_RENAMED_OLD_NAME, is_gone.clone(), 0),
                (FILE_ACTION_RENAMED_NEW_NAME, has_it, 1),
                (FILE_ACTION_REMOVED, is_gone, 0),
            ] {
                let bytes = record(0, action, &name);
                for event in held.feed.next_events(&mut bytes.as_slice(), &|_| false)? {
                    live.apply(event, |path| look_for(&held.root.join(path)))?;
                }
                let mut asked = Vec::new();
                while let Some(work) = live.next_work() {
                    if let Work::List(of, point) = work {
                        live.listed(&of, point, listing.clone())?;
                        asked.push(of);
                    }
                }
                assert_eq!(asked, [Path::new(folder)], "{name}, {action}");
                assert_eq!(live.failed.keys().count(), failed, "{name}, {action}");
            }
        }
        Ok(())
    }

    /// X-W45-2. A record of the file `a\b` cannot be told from one of `b` in the folder `a`. But
    /// there is no such folder, or no folder of that name, so what is above it is listed.
    #[test]
    fn a_name_with_a_backslash_that_comes_by_an_event_is_failed() -> TestResult {
        for (folder, odd) in [
            ("", r"a\b"),
            ("", r"a\b\c"),
            ("", r"a\b:c"),
            ("", r"a\B~1"),
            ("", r"file\b"),
            ("d", r"a\b"),
        ] {
            let mut held = Held::new()?;
            fs::create_dir(held.root.join("d"))?;
            fs::write(held.root.join("file"), "")?;
            held.catch_up()?;
            let name = match folder {
                "" => odd.to_string(),
                folder => format!(r"{folder}\{odd}"),
            };
            for action in [FILE_ACTION_ADDED, FILE_ACTION_RENAMED_NEW_NAME] {
                let bytes = record(0, action, &name);
                for event in held.feed.next_events(&mut bytes.as_slice(), &|_| false)? {
                    let root = &held.root;
                    held.live.apply(event, |path| look_for(&root.join(path)))?;
                }
                let mut asked = Vec::new();
                while let Some(work) = held.live.next_work() {
                    if let Work::List(of, point) = work {
                        let Listing::Names(mut names) = list(&held.root.join(&of)) else {
                            return Err("not listed".into());
                        };
                        names.push((odd.into(), look(&held.root.join("file"))));
                        let listing = Listing::Names(with_stand_ins(names));
                        held.live.listed(&of, point, listing)?;
                        asked.push(of);
                    }
                }
                assert_eq!(asked, [Path::new(folder)], "{name}, {action}");
                assert_eq!(held.live.failed.keys().count(), 1, "{name}, {action}");
            }
        }
        Ok(())
    }

    /// Every record in a batch of its own, as they come when the reader keeps up.
    #[test]
    fn new_files_do_not_have_the_disk_asked_for_their_folder_each_time() -> TestResult {
        for folders in [1, 200] {
            let temp = Temp::new()?;
            let (mut feed, ..) = Feed::open(&temp.0)?;
            for folder in 0..folders {
                fs::create_dir(temp.0.join(folder.to_string()))?;
            }
            for file in 0..20_000 {
                let name = format!(r"{}\new {file}", file % folders);
                let bytes = record(0, FILE_ACTION_ADDED, &name);
                let events = feed.next_events(&mut bytes.as_slice(), &|_| false)?;
                assert_eq!(events, [Event::Name(name.into(), Change::Appeared)]);
            }
            assert_eq!(feed.folders_asked.get(), folders);
        }
        Ok(())
    }

    /// What is remembered of a folder ends with the record that it went, whichever way it is
    /// named there: the next name that begins with it is no name in it.
    #[test]
    fn a_folder_that_has_gone_is_not_taken_for_one_that_is_there() -> TestResult {
        let (removed, renamed) = (FILE_ACTION_REMOVED, FILE_ACTION_RENAMED_OLD_NAME);
        let has_the_root_listed = |event: &Event| {
            let changes = [Change::Touched, Change::Unsure];
            changes
                .map(|change| Event::Name(PathBuf::new(), change))
                .contains(event)
        };
        // The last is a real name that looks like a short one. It goes as itself if the index
        // has it, and else as one that nobody knows.
        for (real, gone, is_settled) in [
            ("a long folder", "a long folder", false),
            ("a long folder", "ALONGF~1", false),
            ("REAL~1", "REAL~1", false),
            ("REAL~1", "REAL~1", true),
        ] {
            for (by, below) in [
                (removed, ""),
                (removed, r"\below"),
                (renamed, ""),
                (renamed, r"\below"),
            ] {
                let temp = Temp::new()?;
                let (mut feed, ..) = Feed::open(&temp.0)?;
                let name = format!(r"{real}{below}\b");
                fs::create_dir_all(temp.0.join(format!("{real}{below}")))?;
                let mut say = |action, name: &str| {
                    let bytes = record(0, action, name);
                    let mut said = feed.next_events(&mut bytes.as_slice(), &|_| is_settled)?;
                    said.extend(feed.look_again()?);
                    io::Result::Ok(said)
                };
                let there = [Event::Name(name.clone().into(), Change::Appeared)];
                assert_eq!(say(FILE_ACTION_ADDED, &name)?, there);
                fs::remove_dir_all(temp.0.join(real))?;
                let said = say(by, gone)?;
                let case = format!("{gone}, {by}, {is_settled}");
                assert!(
                    said.iter().any(has_the_root_listed) || !below.is_empty(),
                    "{case}: {said:?}"
                );
                let said = say(FILE_ACTION_ADDED, &name)?;
                assert!(
                    said.len() == 1 && has_the_root_listed(&said[0]),
                    "{case}: {said:?}"
                );
            }
        }
        Ok(())
    }

    /// A folder that is remembered, and then the name `a\b` beside it. The records are read
    /// late, when all of it has happened, or in one batch; they are the same.
    #[test]
    fn a_remembered_folder_hides_no_name_with_a_backslash() -> TestResult {
        const NEW: u32 = FILE_ACTION_ADDED;
        const GONE: u32 = FILE_ACTION_REMOVED;
        let away = [
            (FILE_ACTION_RENAMED_OLD_NAME, "top"),
            (FILE_ACTION_RENAMED_NEW_NAME, "other"),
        ];
        /// The remembered folder, what is reported then, and the odd name if it comes last.
        type Case<'a> = (&'a str, &'a [(u32, &'a str)], &'a str);
        let cases: [Case; 4] = [
            // It goes with a folder above it, which alone is named.
            (r"top\a", &away, r"top\a\b"),
            // A file takes its place.
            ("a", &[(GONE, "a"), (NEW, "a")], r"a\b"),
            // The name comes when the folder has gone and the record of that has come.
            ("a", &[(GONE, "a")], r"a\b"),
            // The name comes first: only the folder's end can tell.
            ("a", &[(NEW, r"a\b"), (GONE, "a")], ""),
        ];
        for (folder, records, odd) in cases {
            let temp = Temp::new()?;
            let (mut feed, ..) = Feed::open(&temp.0)?;
            fs::create_dir_all(temp.0.join(folder))?;
            let mut say = |action, name: &str| {
                let bytes = record(0, action, name);
                let mut said = feed.next_events(&mut bytes.as_slice(), &|_| false)?;
                said.extend(feed.look_again()?);
                io::Result::Ok(said)
            };
            say(NEW, &format!(r"{folder}\new"))?;
            match folder {
                "a" => fs::remove_dir(temp.0.join("a"))?,
                _ => fs::rename(temp.0.join("top"), temp.0.join("other"))?,
            }
            if records.contains(&(NEW, "a")) {
                fs::write(temp.0.join("a"), "")?;
            }
            let mut said = Vec::new();
            for (action, name) in records {
                said = say(*action, name)?;
            }
            if !odd.is_empty() {
                said = say(NEW, odd)?;
            }
            let touched = Event::Name(PathBuf::new(), Change::Touched);
            assert_eq!(said.last(), Some(&touched), "{records:?}, {odd}");
        }
        Ok(())
    }

    /// The records that were lost can have said that the folder went.
    #[test]
    fn a_folder_is_not_remembered_after_a_loss() -> TestResult {
        let temp = Temp::new()?;
        let (mut feed, ..) = Feed::open(&temp.0)?;
        fs::create_dir(temp.0.join("a"))?;
        let new = record(0, FILE_ACTION_ADDED, r"a\new");
        feed.next_events(&mut new.as_slice(), &|_| false)?;
        assert_eq!(feed.there.len(), 1);
        fs::remove_dir(temp.0.join("a"))?;
        feed.next_events(&mut [].as_slice(), &|_| false)?;
        let odd = record(0, FILE_ACTION_ADDED, r"a\b");
        let events = feed.next_events(&mut odd.as_slice(), &|_| false)?;
        assert_eq!(events, [Event::Name(PathBuf::new(), Change::Touched)]);
        Ok(())
    }

    /// The next one can have its short name, and no record says so.
    #[test]
    fn a_remembered_folder_that_goes_is_not_what_its_short_name_led_to() -> TestResult {
        let temp = Temp::new()?;
        let (mut feed, ..) = Feed::open(&temp.0)?;
        fs::create_dir(temp.0.join("a long folder"))?;
        let new = record(0, FILE_ACTION_ADDED, r"ALONGF~1\new");
        feed.next_events(&mut new.as_slice(), &|_| false)?;
        assert_eq!((feed.there.len(), feed.led_to.len()), (1, 1));
        let gone = record(0, FILE_ACTION_RENAMED_OLD_NAME, "a long folder");
        let events = feed.next_events(&mut gone.as_slice(), &|_| false)?;
        assert_eq!((events.len(), feed.look_again()?.len()), (1, 1));
        assert_eq!((feed.there.len(), feed.led_to.len()), (0, 0));
        Ok(())
    }

    /// One more than are remembered: one is asked for again, and none is believed for it.
    #[test]
    fn no_more_folders_are_remembered_than_the_most() -> TestResult {
        let temp = Temp::new()?;
        let (mut feed, ..) = Feed::open(&temp.0)?;
        let names = Vec::from_iter((0..=MOST_THERE).map(|n| format!("d{n:03}")));
        let mut say = |action, name: &str| {
            let events = feed.next_events(&mut record(0, action, name).as_slice(), &|_| false);
            events.map(|events| (events, feed.there.len(), feed.folders_asked.get()))
        };
        for (n, name) in names.iter().enumerate() {
            fs::create_dir(temp.0.join(name))?;
            let (_, kept, asked) = say(FILE_ACTION_ADDED, &format!(r"{name}\new"))?;
            assert_eq!((kept, asked), (MOST_THERE.min(n + 1), n + 1));
        }
        let (_, _, asked) = say(FILE_ACTION_ADDED, r"d256\more")?;
        assert_eq!(asked, MOST_THERE + 1, "the last is remembered");
        for name in &names {
            fs::remove_dir(temp.0.join(name))?;
        }
        // The first is not remembered any more, so the disk is asked.
        let (events, ..) = say(FILE_ACTION_ADDED, r"d000\b")?;
        assert_eq!(events, [Event::Name(PathBuf::new(), Change::Touched)]);
        for name in &names {
            say(FILE_ACTION_REMOVED, name)?;
            let (events, ..) = say(FILE_ACTION_ADDED, &format!(r"{name}\b"))?;
            assert_eq!(events, [Event::Name(PathBuf::new(), Change::Touched)]);
        }
        Ok(())
    }

    /// Each listing that is asked for has come before the next folder goes, so none of them is
    /// spared because one is awaited.
    #[test]
    fn remembered_folders_that_end_in_a_row_have_the_one_above_listed_once() -> TestResult {
        const FOLDERS: usize = 200;
        let mut held = Held::new()?;
        for n in 0..FOLDERS {
            fs::create_dir(held.root.join(format!("d{n}")))?;
            fs::write(held.root.join(format!(r"d{n}\new")), "")?;
        }
        held.catch_up()?;
        assert_eq!(held.feed.there.len(), FOLDERS);
        held.listings = 0;
        for n in 0..FOLDERS {
            fs::remove_dir_all(held.root.join(format!("d{n}")))?;
            held.apply(&record(0, FILE_ACTION_REMOVED, &format!(r"d{n}\new")))?;
            held.apply(&record(0, FILE_ACTION_REMOVED, &format!("d{n}")))?;
        }
        held.settle()?;
        assert_eq!(held.listings, 1);
        Ok(())
    }

    /// A listing that is read before a folder goes cannot tell what a name was that came while the
    /// folder was there. So the end of each has one that is asked for later, and only one is
    /// awaited at a time.
    #[test]
    fn a_folder_that_ends_while_the_one_above_is_listed_has_it_listed_once_more() -> TestResult {
        let mut held = Held::new()?;
        for folder in ["a", "c", "e"] {
            fs::create_dir(held.root.join(folder))?;
            fs::write(held.root.join(folder).join("new"), "")?;
        }
        held.catch_up()?;
        // The records of this are given by hand, with one for the file `c\b`, which comes while
        // there is a folder `c` and is there from then on.
        let odd = look(&held.root.join("a").join("new"));
        let root = held.root.clone();
        let read = |has_odd: bool| -> Result<Listing, Box<dyn std::error::Error>> {
            let Listing::Names(mut names) = list(&root) else {
                return Err("not listed".into());
            };
            names.extend(has_odd.then(|| (r"c\b".into(), odd.clone())));
            Ok(Listing::Names(with_stand_ins(names)))
        };
        // Nothing is listed but by hand.
        held.is_slow = true;
        let awaited = |held: &mut Held| -> Result<Vec<u64>, Box<dyn std::error::Error>> {
            let mut points = Vec::new();
            for event in match held.live.waiting() {
                0 => held.feed.look_again()?,
                _ => Vec::new(), // As the engine, which asks only if nothing is awaited.
            } {
                held.live.apply(event, |path| look_for(&root.join(path)))?;
            }
            while let Some(work) = held.live.next_work() {
                if let Work::List(_, point) = work {
                    points.push(point);
                }
            }
            Ok(points)
        };
        fs::remove_dir_all(held.root.join("a"))?;
        held.apply(&record(0, FILE_ACTION_REMOVED, "a"))?;
        let first = awaited(&mut held)?;
        assert_eq!(first.len(), 1);
        let before = read(false)?;
        held.apply(&record(0, FILE_ACTION_ADDED, r"c\b"))?;
        for folder in ["c", "e"] {
            fs::remove_dir_all(held.root.join(folder))?;
            held.apply(&record(0, FILE_ACTION_REMOVED, folder))?;
            assert!(awaited(&mut held)?.is_empty(), "one at a time");
        }
        held.live.listed(Path::new(""), first[0], before)?;
        assert_eq!(held.live.failed.keys().count(), 0, "it was read too early");
        let second = awaited(&mut held)?;
        assert_eq!(second.len(), 1, "one for both");
        held.live.listed(Path::new(""), second[0], read(true)?)?;
        assert_eq!(held.live.failed.keys().count(), 1);
        assert!(awaited(&mut held)?.is_empty());
        Ok(())
    }

    /// Or the folder above would be listed for each new name in such a folder, and the name be
    /// dropped.
    #[test]
    fn a_folder_that_cannot_be_asked_about_is_not_taken_for_one_that_has_gone() -> TestResult {
        let temp = Temp::new()?;
        let (mut feed, ..) = Feed::open(&temp.0)?;
        let folder = Path::new("d").join("shut");
        fs::create_dir_all(temp.0.join(&folder))?;
        // Both, as Windows else answers from the folder above.
        let shut = Denied::rights(temp.0.join(&folder), "F")?;
        let above = Denied::rights(temp.0.join("d"), "F")?;
        let asked = fs::symlink_metadata(temp.0.join(&folder)).map_err(|e| e.kind());
        let new = record(0, FILE_ACTION_ADDED, r"d\shut\new");
        let events = feed.next_events(&mut new.as_slice(), &|_| false);
        drop(above); // First, or the one below cannot be reached.
        drop(shut);
        assert_eq!(asked.err(), Some(io::ErrorKind::PermissionDenied));
        let itself = folder.join("new");
        assert_eq!(events?, [Event::Name(itself, Change::Appeared)]);
        Ok(())
    }

    /// The other form of a loss. No drive at hand reports it, so the reader is given the error
    /// in place of what a read gave. The first read may be the one that has it: whoever waits
    /// for the feed to begin goes on waiting for the next.
    #[test]
    fn a_loss_that_comes_as_an_error_is_a_loss_and_not_the_end() -> TestResult {
        let temp = Temp::new()?;
        let (mut feed, mut reader, _) = Feed::open(&temp.0)?;
        let code = i32::try_from(ERROR_NOTIFY_ENUM_DIR)?;
        let begun = reader.begun.take();
        let batch = reader.heard(Err(io::Error::from_raw_os_error(code)), begun)?;
        assert_eq!(
            feed.next_events(&mut batch.as_slice(), &|_| false)?,
            [Event::Lost]
        );
        std::thread::spawn(move || reader.next());
        feed.watch(Path::new(""))?;
        Ok(())
    }

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// How long to wait for what must come.
    const LIMIT: Duration = Duration::from_secs(30);

    /// A new folder, in the form the disk is read by. Removed when dropped.
    struct Temp(PathBuf);

    impl Temp {
        fn new() -> io::Result<Self> {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("kojast-held-{}-{n}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir(&folder)?;
            Ok(Temp(fs::canonicalize(folder)?))
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            if let Err(e) = fs::remove_dir_all(&self.0) {
                eprintln!("could not remove {:?}: {e}", self.0);
            }
        }
    }

    /// As in `engine.rs`.
    fn look_for(path: &Path) -> Look {
        match is_spelled_so(path) {
            Ok(true) => look(path),
            Ok(false) => Look::Nothing,
            Err(e) if is_gone(&e) => Look::Nothing,
            Err(e) => not_seen(&e),
        }
    }

    /// An index of a real folder that is kept true only when it is told to catch up: all that
    /// was done until then is on the disk before the first event about it is looked at.
    struct Held {
        feed: Feed,
        batches: Receiver<io::Result<Vec<u8>>>,
        live: Live,
        markers: u32,
        /// Whether listings are made at the end only, and not after each event.
        is_slow: bool,
        /// How many listings were made.
        listings: usize,
        root: PathBuf,
        _temp: Temp,
    }

    impl Held {
        fn new() -> Result<Self, Box<dyn std::error::Error>> {
            let temp = Temp::new()?;
            let (mut feed, mut reader, _) = Feed::open(&temp.0)?;
            let (send, batches) = channel();
            std::thread::spawn(move || while send.send(reader.next()).is_ok() {});
            feed.watch(Path::new(""))?;
            Ok(Held {
                feed,
                batches,
                live: Live::new(),
                markers: 0,
                is_slow: false,
                listings: 0,
                root: temp.0.clone(),
                _temp: temp,
            })
        }

        fn catch_up(&mut self) -> TestResult {
            self.markers += 1;
            let marker = OsString::from(format!(".kojast-sync-{}", self.markers));
            fs::write(self.root.join(&marker), "")?;
            self.list()?;
            while self.live.marker.as_ref() != Some(&marker) {
                let batch = self.batches.recv_timeout(LIMIT)??;
                self.apply(&batch)?;
                if !self.is_slow {
                    self.settle()?;
                }
            }
            self.settle()
        }

        /// As the engine before it shows a state.
        fn settle(&mut self) -> TestResult {
            loop {
                self.list()?;
                let events = self.feed.look_again()?;
                if events.is_empty() {
                    return Ok(());
                }
                for event in events {
                    let root = &self.root;
                    self.live.apply(event, |path| look_for(&root.join(path)))?;
                }
            }
        }

        fn apply(&mut self, mut batch: &[u8]) -> TestResult {
            loop {
                let live = &self.live;
                let events = self
                    .feed
                    .next_events(&mut batch, &|path| live.is_settled(path))?;
                for event in events {
                    let root = &self.root;
                    self.live.apply(event, |path| look_for(&root.join(path)))?;
                    if !self.is_slow {
                        self.list()?;
                    }
                }
                if batch.is_empty() {
                    return Ok(());
                }
            }
        }

        fn list(&mut self) -> TestResult {
            while let Some(work) = self.live.next_work() {
                if let Work::List(folder, point) | Work::ListLater(folder, point, _) = work {
                    let listing = list(&self.root.join(&folder));
                    self.listings += 1;
                    self.live.listed(&folder, point, listing)?;
                }
            }
            Ok(())
        }

        /// What the index has and the disk has not, or the other way round.
        fn wrong(&self) -> Result<Vec<Row>, Box<dyn std::error::Error>> {
            let without_folder_times = |mut row: Row| {
                if row.entry.kind == Kind::Folder {
                    row.entry.modified = 0;
                }
                row
            };
            let walked = crate::walk(&self.root)?;
            let known: Vec<_> = self.live.index().rows().map(without_folder_times).collect();
            let there: Vec<_> = walked.entries.rows().map(without_folder_times).collect();
            let mut wrong = known.clone();
            wrong.retain(|row| !there.contains(row));
            wrong.extend(there.into_iter().filter(|row| !known.contains(row)));
            Ok(wrong)
        }

        /// One step, `verb name other`, with `_` for a space in a name. Whether it could be
        /// done: a random one often cannot.
        fn step(&mut self, step: &str) -> Result<bool, Box<dyn std::error::Error>> {
            let step = step.replace('/', r"\");
            let mut words = step.split(' ').map(|word| word.replace('_', " "));
            let mut word = || words.next().unwrap_or_default();
            let (verb, name, other) = (word(), word(), word());
            let path = self.root.join(name);
            let done = match verb.as_str() {
                "short" => {
                    let mut fsutil = std::process::Command::new("fsutil");
                    let fsutil = fsutil.args(["file", "setshortname"]).arg(path).arg(other);
                    return Ok(fsutil.output()?.status.success());
                }
                "write" => fs::write(path, "x".repeat(other.parse()?)),
                "delete" => fs::remove_file(path),
                "folder" => fs::create_dir(path),
                "clear" => fs::remove_dir_all(path),
                "move" => fs::rename(path, self.root.join(other)),
                "look" => return self.catch_up().map(|()| true),
                // At what one read has given, if there is one.
                "glance" => match self.batches.try_recv() {
                    Ok(batch) => return self.apply(&batch?).map(|()| true),
                    Err(_) => return Ok(false),
                },
                _ => return Err(step.into()),
            };
            Ok(done.is_ok())
        }
    }

    const BEFORE: &str = "write one_long_name 1, write two_long_name 1, \
         folder a_long_folder, folder b_long_folder, look";

    /// X29. The steps are done before the first of them is looked at, so what a name leads to
    /// is not what it led to when the change was made.
    #[test]
    fn a_short_name_that_has_gone_elsewhere_hides_no_change() -> TestResult {
        for steps in [
            "short one_long_name OTHER, write other 5",
            "short one_long_name OTHER, write OTHER 5, short one_long_name ",
            "short one_long_name OTHER, write OTHER 5, short one_long_name THIRD",
            "short one_long_name OTHER, write OTHER 5, short one_long_name , write OTHER 7",
            "short one_long_name OTHER, write OTHER 5, short one_long_name , \
             short two_long_name OTHER, write OTHER 7",
            "short one_long_name OTHER, delete OTHER, write OTHER 7",
            "short a_long_folder OTHER, write OTHER/new 5",
            "short a_long_folder OTHER, write OTHER/new 5, short a_long_folder ",
            "short a_long_folder OTHER, write OTHER/new 5, short a_long_folder , \
             short b_long_folder OTHER, write OTHER/new 7",
            "short a_long_folder OTHER, write OTHER/new 5, short a_long_folder , folder OTHER",
            "short a_long_folder OTHER, write OTHER/new 5, short a_long_folder , write OTHER 7",
            "write ALONGF~1/new 5, short a_long_folder , short b_long_folder ALONGF~1",
            "write ONELON~1 5, short one_long_name , write ONELON~1 7",
            // The system gives a new file the short name of the one it takes the place of.
            "short one_long_name OTHER, look, delete one_long_name, write one_long_name 1, \
             look, write OTHER 5",
        ] {
            // The second time what comes first is looked at at once: a listing that follows it
            // would else have all the rest too.
            for steps in [steps.to_string(), steps.replacen(", ", ", look, ", 1)] {
                let mut held = Held::new()?;
                for step in BEFORE.split(", ").chain(steps.split(", ")) {
                    assert!(held.step(step.trim_start())?, "{step:?} of {steps:?}");
                }
                held.catch_up()?;
                let wrong = held.wrong()?;
                assert!(wrong.is_empty(), "{steps}: {wrong:?}");
            }
        }
        Ok(())
    }

    /// The change is reported under the short name, which is a long one when it is looked at.
    #[test]
    fn a_short_name_that_is_a_long_one_now_hides_no_change_below() -> TestResult {
        for last in ["folder ALONGF~1", "write ALONGF~1 7"] {
            let mut held = Held::new()?;
            let steps = "write ALONGF~1/new 5, short a_long_folder ";
            for step in BEFORE.split(", ").chain(steps.split(", ")).chain([last]) {
                assert!(held.step(step.trim_start())?, "{step:?}");
            }
            held.catch_up()?;
            let wrong = held.wrong()?;
            assert!(wrong.is_empty(), "{last}: {wrong:?}");
        }
        Ok(())
    }

    /// The name is still being taken away when the folder is listed, which then has an old size
    /// (`a_folder_is_wrong_about_a_file_while_its_short_name_is_taken_away`), and nothing is
    /// reported when that is over.
    #[test]
    fn a_file_keeps_its_size_while_its_short_name_is_taken_away() -> TestResult {
        for (folder, short) in [("", "OTHER"), ("", "ALONGN~1"), (r"d", "OTHER")] {
            for by in ["a long name", short] {
                for is_looked_at_before in [false, true] {
                    let mut held = Held::new()?;
                    fs::create_dir(held.root.join("d"))?;
                    let name = format!("{folder}a long name");
                    let long = held.root.join(&name);
                    fs::write(&long, "")?;
                    if short == "OTHER" {
                        let step = format!("short {} OTHER", name.replace(' ', "_"));
                        assert!(held.step(&step)?);
                    }
                    held.catch_up()?;
                    fs::write(held.root.join(format!("{folder}{by}")), "12345")?;
                    if is_looked_at_before {
                        held.catch_up()?;
                    }
                    let stripping = begin_to_strip(&long)?;
                    held.catch_up()?;
                    drop(stripping);
                    held.catch_up()?;
                    let wrong = held.wrong()?;
                    let case = format!("{name}, {short}, by {by}, {is_looked_at_before}");
                    assert!(wrong.is_empty(), "{case}: {wrong:?}");
                }
            }
        }
        Ok(())
    }

    /// The same when the folder already waits for a listing, as another name went just before:
    /// one more follows that, and is not to have the last word.
    #[test]
    fn a_listing_that_was_asked_for_before_does_not_bring_an_old_size() -> TestResult {
        let mut held = Held::new()?;
        for name in ["a long name", "some other name"] {
            fs::write(held.root.join(name), "")?;
        }
        held.catch_up()?;
        held.is_slow = true;
        let long = held.root.join("a long name");
        fs::write(&long, "12345")?;
        drop(begin_to_strip(&held.root.join("some other name"))?);
        let stripping = begin_to_strip(&long)?;
        held.catch_up()?;
        drop(stripping);
        held.catch_up()?;
        let wrong = held.wrong()?;
        assert!(wrong.is_empty(), "{wrong:?}");
        Ok(())
    }

    /// Each file of the folder is asked then, so it is done once for all that a read gave,
    /// before the folder is to be listed, and not if the name was looked up before.
    #[test]
    fn the_files_are_asked_once_for_all_short_names_that_went() -> TestResult {
        let temp = Temp::new()?;
        let (mut feed, ..) = Feed::open(&temp.0)?;
        let long = temp.0.join("a long name");
        fs::write(&long, "")?;
        fs::write(&long, "12345")?;
        let stripping = begin_to_strip(&long)?;
        let touched = Event::Name(PathBuf::new(), Change::Touched);
        let edited = |name: &str| Event::Name(name.into(), Change::Edited);
        let length = u32::try_from(record(0, 0, "GONE~1").len())?;
        let two = [
            record(length, FILE_ACTION_REMOVED, "GONE~1"),
            record(0, FILE_ACTION_REMOVED, "GONE~2"),
        ];
        let mut two: &[u8] = &two.concat();
        let first = feed.next_events(&mut two, &|_| false)?;
        assert_eq!(
            first,
            std::slice::from_ref(&touched),
            "the rest is kept back"
        );
        let next = feed.next_events(&mut two, &|_| false)?;
        assert_eq!(next, std::slice::from_ref(&touched));
        assert_eq!(feed.look_again()?, [touched.clone(), edited("a long name")]);
        assert_eq!(feed.look_again()?, []);
        let other = record(0, FILE_ACTION_MODIFIED, "other");
        assert_eq!(
            feed.next_events(&mut other.as_slice(), &|_| false)?,
            [edited("other")]
        );
        fs::write(temp.0.join("1"), "")?;
        fs::write(temp.0.join("x~1"), "")?;
        // Real names of that form, which were seen to be that. Something can have them again.
        for name in ["1", "x~1"] {
            for is_made_again in [false, true] {
                let path = temp.0.join(name);
                fs::write(&path, "")?;
                let new = record(0, FILE_ACTION_RENAMED_NEW_NAME, name);
                feed.next_events(&mut new.as_slice(), &|_| false)?;
                fs::rename(&path, temp.0.join(format!("away {name} {is_made_again}")))?;
                if is_made_again {
                    fs::write(&path, "")?;
                }
                let gone = record(0, FILE_ACTION_REMOVED, name);
                let said = feed.next_events(&mut gone.as_slice(), &|_| false)?;
                assert_eq!(said, [Event::Name(name.into(), Change::Vanished)]);
            }
        }
        drop(stripping);
        let gone = record(0, FILE_ACTION_REMOVED, "GONE~1");
        assert_eq!(
            feed.next_events(&mut gone.as_slice(), &|_| false)?,
            std::slice::from_ref(&touched)
        );
        assert_eq!(feed.look_again()?, [touched]);
        Ok(())
    }

    /// X-W45-7. The system gives the short name to the next file when the one that had it goes
    /// under its long name, and no record says so. What is done is looked at as soon as it is
    /// done. In the second the file comes back. In the last two it goes under the short name of its folder, which is gone, or
    /// another folder's name, when that is looked at.
    #[test]
    fn a_short_name_that_the_next_file_got_leaves_no_old_size() -> TestResult {
        for (folder, steps) in [
            ("", "delete a_long_name"),
            (
                "",
                "move a_long_name other, look, write a_long_name_two 1, look, \
                 move other a_long_name",
            ),
            ("", "move a_long_name some_other_name"),
            ("d/", "delete d/a_long_name"),
            ("d/", "move d/a_long_name a_long_name"),
            ("d/", "move d e, look, folder d"),
            (
                "a_long_folder/",
                "delete ALONGF~1/a_long_name, short a_long_folder ",
            ),
            (
                "a_long_folder/",
                "delete ALONGF~1/a_long_name, short a_long_folder , folder ALONGF~1",
            ),
        ] {
            let mut held = Held::new()?;
            let before = format!(
                "folder d, folder a_long_folder, write {folder}a_long_name 1, look, \
                 write {folder}ALONGN~1 2, look"
            );
            let after = format!(
                "look, write {folder}a_long_name_two 0, look, \
                 write {folder}a_long_name_two 5, look"
            );
            let all = [before.as_str(), steps, after.as_str()].join(", ");
            for step in all.split(", ") {
                assert!(held.step(step)?, "{step:?} of {all:?}");
            }
            let folder = folder.replace('_', " ").replace('/', "");
            let long = held.root.join(folder).join("a long name two");
            let short = long.with_file_name("ALONGN~1");
            assert_eq!(path_of(&open_to_ask(&short)?)?, long, "{steps}");
            let stripping = begin_to_strip(&long)?;
            held.catch_up()?;
            drop(stripping);
            held.catch_up()?;
            let wrong = held.wrong()?;
            assert!(wrong.is_empty(), "{steps}: {wrong:?}");
        }
        Ok(())
    }

    /// X-W45-8. The folder is listed after the first record of a read, while the short name is
    /// still being taken away. That is over when the last one is looked at, and only then is
    /// what was listed applied. The second name was set by hand and is gone when that is looked
    /// at.
    #[test]
    fn a_listing_made_before_the_files_were_asked_does_not_bring_an_old_size() -> TestResult {
        let of_the_system = [(FILE_ACTION_REMOVED, "ALONGN~1")];
        let by_hand = [
            (FILE_ACTION_RENAMED_NEW_NAME, "OTHER"),
            (FILE_ACTION_REMOVED, "OTHER"),
        ];
        for said in [&of_the_system[..], &by_hand] {
            let mut held = Held::new()?;
            let long = held.root.join("a long name");
            fs::write(&long, "")?;
            fs::write(held.root.join("something"), "")?;
            fs::write(&long, "12345")?;
            held.catch_up()?;
            assert!(held.wrong()?.is_empty());

            let mut stripping = Some(begin_to_strip(&long)?);
            let mut records = Vec::new();
            for (action, name) in said {
                let length = u32::try_from(record(0, 0, name).len())?;
                records.extend(record(length, *action, name));
            }
            records.extend(record(0, FILE_ACTION_MODIFIED, "something"));
            let mut batch = records.as_slice();
            let mut listings = Vec::new();
            while !batch.is_empty() {
                for event in held.feed.next_events(&mut batch, &|_| false)? {
                    let root = &held.root;
                    held.live.apply(event, |path| look_for(&root.join(path)))?;
                    while let Some(work) = held.live.next_work() {
                        if let Work::List(folder, point) = work {
                            let listing = list(&held.root.join(&folder));
                            listings.push((folder, point, listing));
                        }
                    }
                }
                drop(stripping.take());
            }
            for (folder, point, listing) in listings {
                held.live.listed(&folder, point, listing)?;
            }
            held.settle()?;
            let wrong = held.wrong()?;
            assert!(wrong.is_empty(), "{said:?}: {wrong:?}");
        }
        Ok(())
    }

    /// The one that was seen to have the short name loses it without a record, as it goes under
    /// its long name. The records are given by hand, so that each look comes when it must.
    #[test]
    fn a_file_that_went_with_the_short_name_does_not_stand_for_another() -> TestResult {
        const SHORT: &str = "ALONGN~1";
        const REMOVED: u32 = FILE_ACTION_REMOVED;
        const MODIFIED: u32 = FILE_ACTION_MODIFIED;
        let records = |said: &[(u32, &str)]| -> Result<Vec<u8>, std::num::TryFromIntError> {
            let mut records = Vec::new();
            for (n, (action, name)) in said.iter().enumerate() {
                let length = match n + 1 == said.len() {
                    true => 0,
                    false => u32::try_from(record(0, 0, name).len())?,
                };
                records.extend(record(length, *action, name));
            }
            Ok(records)
        };
        let mut all_wrong = Vec::new();
        for order in ["a real one first", "it got it later", "it was made anew"] {
            let is_real_first = order == "a real one first";
            let mut held = Held::new()?;
            let [short, one, two] =
                [SHORT, "a long name", "a long name two"].map(|name| held.root.join(name));
            fs::write(if is_real_first { &short } else { &one }, "")?;
            held.catch_up()?;
            let stripping;
            let rest = if is_real_first {
                // A real file has the name first. The next one is seen to have it, and is gone.
                fs::remove_file(&short)?;
                fs::write(&one, "")?;
                assert_eq!(held.feed.real_name(Path::new(SHORT))?.0, "a long name");
                held.apply(&records(&[(MODIFIED, SHORT)])?)?;
                fs::remove_file(&one)?;
                fs::write(&two, "")?;
                fs::write(&two, "12345")?;
                assert_eq!(held.feed.real_name(Path::new(SHORT))?.0, "a long name two");
                stripping = begin_to_strip(&two)?;
                records(&[
                    (REMOVED, SHORT),
                    (REMOVED, "a long name"),
                    (MODIFIED, "a long name two"),
                    (REMOVED, SHORT),
                ])?
            } else {
                // The one that is seen to have the name got it after the other had lost it.
                fs::write(&short, "12345")?;
                stripping = begin_to_strip(&one)?;
                fs::write(&two, "")?;
                assert_eq!(held.feed.real_name(Path::new(SHORT))?.0, "a long name two");
                held.apply(&records(&[(MODIFIED, SHORT)])?)?;
                fs::remove_file(&two)?;
                if order == "it was made anew" {
                    fs::write(&two, "")?;
                }
                records(&[(REMOVED, SHORT), (REMOVED, "a long name two")])?
            };
            held.apply(&rest)?;
            held.settle()?;
            drop(stripping);
            let wrong = held.wrong()?;
            all_wrong.extend(wrong.into_iter().map(|row| (order, row)));
        }
        assert!(all_wrong.is_empty(), "{all_wrong:?}");
        Ok(())
    }

    #[test]
    fn a_short_name_that_was_looked_up_has_no_other_file_asked() -> TestResult {
        let mut held = Held::new()?;
        for step in [
            "write one_long_name 1",
            "write two_long_name 1",
            "write ONELON~1 5",
            "look",
        ] {
            assert!(held.step(step)?, "{step}");
        }
        held.feed.asked.take();
        assert!(held.step("short one_long_name ")? && held.step("look")?);
        assert_eq!(held.feed.asked.take(), 0);
        assert!(held.wrong()?.is_empty());
        Ok(())
    }

    /// Pictures of a camera. By the records of a rename such a name can be a short one that was
    /// set by hand, but the index has it, so it is a real one. Some at a time, so that no change
    /// is lost.
    #[test]
    fn real_names_in_capitals_that_go_have_no_folder_listed_and_no_file_asked() -> TestResult {
        const FILES: usize = 5000;
        let mut held = Held::new()?;
        let root = held.root.clone();
        let at = |name: &str, n: &usize| root.join(format!("{name}{n:04}.JPG"));
        let all = Vec::from_iter(0..FILES);
        for some in all.chunks(250) {
            for n in some {
                fs::write(at("IMG_", n), "")?;
            }
            held.catch_up()?;
            for n in some {
                fs::rename(at("IMG_", n), at("SEA_", n))?;
            }
            held.catch_up()?;
        }
        (held.listings, _) = (0, held.feed.asked.take());
        held.feed.looked_up.take();
        for some in all.chunks(250) {
            for n in some {
                fs::remove_file(at("SEA_", n))?;
            }
            held.catch_up()?;
        }
        assert!(held.wrong()?.is_empty());
        assert_eq!((held.listings, held.feed.asked.take()), (0, 0));
        assert_eq!(held.feed.looked_up.take(), FILES, "one question for each");
        Ok(())
    }

    /// The file `one long name` has the short name `OTHER` after `steps`, is written, and loses
    /// the name; then comes `last`. All that is looked at while the name is still being taken
    /// away.
    fn leaves_no_old_size(steps: &str, last: &str) -> TestResult {
        for by in ["one_long_name", "OTHER"] {
            let mut held = Held::new()?;
            let write = format!("write {by} 5");
            let steps = BEFORE.split(", ").chain(steps.split(", "));
            for step in steps.chain([write.as_str()]) {
                assert!(held.step(step.trim_start())?, "{step:?}");
            }
            let stripping = begin_to_strip(&held.root.join("one long name"))?;
            for step in last.split(", ") {
                assert!(held.step(step)?, "{step:?}");
            }
            held.catch_up()?;
            drop(stripping);
            held.catch_up()?;
            let wrong = held.wrong()?;
            assert!(wrong.is_empty(), "{by}, {last}: {wrong:?}");
        }
        Ok(())
    }

    /// The index still has the real name when the records come.
    #[test]
    fn a_real_name_that_goes_and_comes_as_a_short_one() -> TestResult {
        for (steps, last) in [
            (
                "write OTHER 1, look, delete OTHER, short one_long_name OTHER",
                "look",
            ),
            (
                "folder OTHER, look, clear OTHER, short one_long_name OTHER",
                "look",
            ),
        ] {
            leaves_no_old_size(steps, last)?;
        }
        Ok(())
    }

    /// A look for the short name finds the real one, ahead of its record.
    #[test]
    fn a_short_name_that_goes_and_comes_as_a_real_one() -> TestResult {
        for (steps, last) in [
            ("short one_long_name OTHER", "write OTHER 7"),
            ("short one_long_name OTHER, look", "write OTHER 7"),
            ("short one_long_name OTHER", "folder OTHER"),
            (
                "short one_long_name OTHER",
                "write OTHER 7, glance, delete OTHER",
            ),
            (
                "short one_long_name OTHER",
                "write OTHER 7, glance, delete OTHER, write OTHER 8",
            ),
        ] {
            leaves_no_old_size(steps, last)?;
        }
        Ok(())
    }

    /// It is given to another file before the first record is looked at.
    #[test]
    fn a_short_name_that_goes_and_comes_as_another_files() -> TestResult {
        for (steps, last) in [
            ("short one_long_name OTHER", "short two_long_name OTHER"),
            (
                "short one_long_name OTHER, look",
                "short two_long_name OTHER",
            ),
        ] {
            leaves_no_old_size(steps, last)?;
        }
        Ok(())
    }

    /// The index has `other`, and the records say `OTHER`.
    #[test]
    fn a_real_name_in_small_letters_is_not_the_short_one() -> TestResult {
        let steps = "write other 1, look, delete other, short one_long_name OTHER";
        leaves_no_old_size(steps, "look")?;

        // A look for the short name finds the real one ahead of its record, and it is gone by the
        // time of that. An append has one record only, so no other brings the size.
        let mut held = Held::new()?;
        for step in ["write one_long_name 1", "short one_long_name OTHER", "look"] {
            assert!(held.step(step)?, "{step}");
        }
        let mut file = fs::File::options()
            .append(true)
            .open(held.root.join("OTHER"))?;
        std::io::Write::write_all(&mut file, b"2345")?;
        drop(file);
        let stripping = begin_to_strip(&held.root.join("one long name"))?;
        assert!(held.step("write other 7")?);
        held.apply(&record(0, FILE_ACTION_MODIFIED, "OTHER"))?;
        assert!(held.step("delete other")?);
        for (action, name) in [
            (FILE_ACTION_REMOVED, "OTHER"),
            (FILE_ACTION_ADDED, "other"),
            (FILE_ACTION_MODIFIED, "other"),
            (FILE_ACTION_REMOVED, "other"),
        ] {
            held.apply(&record(0, action, name))?;
        }
        held.settle()?;
        drop(stripping);
        let wrong = held.wrong()?;
        assert!(wrong.is_empty(), "{wrong:?}");
        Ok(())
    }

    /// After a loss the index still has the real name, which is a short one by now. Before the
    /// first listing it has none at all.
    #[test]
    fn an_entry_is_not_trusted_after_a_loss_or_before_the_first_listing() -> TestResult {
        for is_lost in [false, true] {
            let mut held = Held::new()?;
            fs::write(held.root.join("OTHER"), "")?;
            if is_lost {
                held.catch_up()?;
                assert!(held.live.is_settled(Path::new("OTHER")));
            }
            fs::remove_file(held.root.join("OTHER"))?;
            assert!(held.step("write one_long_name 0")?);
            assert!(held.step("short one_long_name OTHER")?);
            assert!(held.step("write one_long_name 5")?);
            let stripping = begin_to_strip(&held.root.join("one long name"))?;
            held.is_slow = true;
            if is_lost {
                held.live.apply(Event::Lost, |_| Look::Nothing)?;
            }
            held.feed.known_short.insert("OTHER".into());
            assert!(!held.live.is_settled(Path::new("OTHER")));
            let gone = record(0, FILE_ACTION_REMOVED, "OTHER");
            let live = &held.live;
            held.feed
                .next_events(&mut gone.as_slice(), &|path| live.is_settled(path))?;
            let said = held.feed.look_again()?;
            let edited = Event::Name("one long name".into(), Change::Edited);
            assert!(said.contains(&edited), "{is_lost}: {said:?}");
            drop(stripping);
        }
        Ok(())
    }

    /// A real name went when another file had got it as its short one, so nobody knew what the
    /// record was about, and the index still has it. Then that file loses it.
    #[test]
    fn what_a_name_that_went_left_in_the_index_is_not_believed() -> TestResult {
        let other = Path::new("OTHER");
        for has_look_failed in [false, true] {
            let mut held = Held::new()?;
            for name in ["OTHER", "one long name"] {
                fs::write(held.root.join(name), "")?;
            }
            held.catch_up()?;
            held.is_slow = true;
            held.feed.known_short.insert("OTHER".into());
            assert!(held.live.is_settled(other));
            fs::remove_file(held.root.join("OTHER"))?;
            let gone = record(0, FILE_ACTION_REMOVED, "OTHER");
            if has_look_failed {
                // It is known for a real one, but it stays, as the look says nothing.
                let live = &held.live;
                let events = held
                    .feed
                    .next_events(&mut gone.as_slice(), &|path| live.is_settled(path))?;
                assert_eq!(events, [Event::Name(other.into(), Change::Vanished)]);
                for event in events {
                    held.live.apply(event, |_| Look::Failed("busy".into()))?;
                }
                assert!(held.live.index().rows().any(|row| row.path == other));
                assert!(held.step("short one_long_name OTHER")?);
                assert!(held.step("write OTHER 5")?);
            } else {
                // Another name went just before, and the folder was listed for that.
                held.apply(&record(0, FILE_ACTION_REMOVED, "GONE~1"))?;
                held.list()?;
                fs::write(held.root.join("OTHER"), "")?;
                held.live
                    .apply(Event::Name(other.into(), Change::Appeared), |_| {
                        look(&held.root.join("OTHER"))
                    })?;
                fs::remove_file(held.root.join("OTHER"))?;
                assert!(held.step("short one_long_name OTHER")?);
                assert!(held.step("write OTHER 5")?);
                held.apply(&gone)?;
                held.list()?;
                for event in held.feed.look_again()? {
                    let root = &held.root;
                    held.live.apply(event, |path| look_for(&root.join(path)))?;
                }
            }
            let stripping = begin_to_strip(&held.root.join("one long name"))?;
            held.apply(&gone)?;
            held.settle()?;
            drop(stripping);
            let wrong = held.wrong()?;
            assert!(wrong.is_empty(), "{has_look_failed}: {wrong:?}");
        }
        Ok(())
    }

    /// After a loss no folder is believed before it is listed again, however deep, and a name
    /// whose details a listing did not have is not either.
    #[test]
    fn a_folder_is_believed_once_it_was_listed_and_a_name_if_its_details_are_known() -> TestResult {
        let mut held = Held::new()?;
        fs::create_dir_all(held.root.join("d").join("e"))?;
        let all = ["OTHER", r"d\OTHER", r"d\e\OTHER"].map(Path::new);
        for path in all {
            fs::write(held.root.join(path), "")?;
        }
        held.catch_up()?;
        let believed = |held: &Held| all.map(|path| held.live.is_settled(path));
        assert_eq!(believed(&held), [true; 3]);
        held.live.apply(Event::Lost, |_| Look::Nothing)?;
        assert_eq!(believed(&held), [false; 3]);
        for depth in 1..=3 {
            let work = std::iter::from_fn(|| held.live.next_work());
            let listed = work.filter_map(|work| match work {
                Work::List(folder, point) => Some((folder, point)),
                _ => None,
            });
            for (folder, point) in Vec::from_iter(listed) {
                let listing = list(&held.root.join(&folder));
                held.live.listed(&folder, point, listing)?;
            }
            assert_eq!(believed(&held), [depth > 0, depth > 1, depth > 2]);
        }
        let touched = Event::Name("d".into(), Change::Touched);
        held.live.apply(touched, |_| look(&held.root.join("d")))?;
        assert_eq!(believed(&held), [true; 3], "it only waits for one more");
        while let Some(work) = held.live.next_work() {
            if let Work::List(folder, point) = work {
                let failed = Look::Failed("busy".into());
                let names = vec![
                    ("OTHER".into(), failed),
                    ("e".into(), look(&held.root.join(r"d\e"))),
                ];
                held.live.listed(&folder, point, Listing::Names(names))?;
                break;
            }
        }
        assert_eq!(
            believed(&held),
            [true, false, true],
            "its details are not known"
        );
        Ok(())
    }

    /// Another folder comes in the place of one that had a real file of that name.
    #[test]
    fn a_folder_in_the_place_of_another_is_not_believed_for_it() -> TestResult {
        for is_slow in [false, true] {
            let mut held = Held::new()?;
            for step in [
                "folder d",
                "folder e",
                "write d/OTHER 1",
                "write e/one_long_name 1",
                "short e/one_long_name OTHER",
                "look",
                "move d f",
                "move e d",
                "write d/OTHER 5",
            ] {
                assert!(held.step(step)?, "{step}");
            }
            held.is_slow = is_slow;
            let stripping = begin_to_strip(&held.root.join("d").join("one long name"))?;
            held.catch_up()?;
            drop(stripping);
            let wrong = held.wrong()?;
            assert!(wrong.is_empty(), "{is_slow}: {wrong:?}");
        }
        Ok(())
    }

    /// Each rename among names in capitals adds one. When no more fit, a name that was set by hand
    /// is still followed, and a real one costs a question and nothing else.
    #[test]
    fn many_names_that_can_be_set_count_as_all() -> TestResult {
        let mut held = Held::new()?;
        for name in ["one long name", "REAL"] {
            fs::write(held.root.join(name), "")?;
        }
        held.catch_up()?;
        for n in 0..MOST_NAMES + 2 {
            let new = record(0, FILE_ACTION_RENAMED_NEW_NAME, &format!("N{n}"));
            held.feed.next_events(&mut new.as_slice(), &|_| false)?;
        }
        assert_eq!(held.feed.known_short.len(), MOST_NAMES);
        for step in [
            "short one_long_name OTHER",
            "look",
            "write OTHER 5",
            "delete REAL",
        ] {
            assert!(held.step(step)?, "{step}");
        }
        assert!(!held.feed.known_short.contains(OsStr::new("OTHER")));
        held.feed.asked.take();
        held.catch_up()?;
        assert_eq!(held.feed.asked.take(), 0);
        let stripping = begin_to_strip(&held.root.join("one long name"))?;
        held.catch_up()?;
        drop(stripping);
        let wrong = held.wrong()?;
        assert!(wrong.is_empty(), "{wrong:?}");
        Ok(())
    }

    #[test]
    fn many_names_that_were_gone_through_count_as_all() -> TestResult {
        let temp = Temp::new()?;
        let (mut feed, ..) = Feed::open(&temp.0)?;
        for n in 0..MOST_NAMES + 2 {
            let below = record(0, FILE_ACTION_MODIFIED, &format!(r"{n}~1\in"));
            feed.next_events(&mut below.as_slice(), &|_| false)?;
        }
        assert_eq!(feed.gone_through.len(), MOST_NAMES);
        for (is_lost, change) in [(false, Change::Unsure), (true, Change::Touched)] {
            if is_lost {
                feed.next_events(&mut [].as_slice(), &|_| false)?;
            }
            let gone = record(0, FILE_ACTION_REMOVED, "GONE~1");
            feed.next_events(&mut gone.as_slice(), &|_| false)?;
            assert_eq!(feed.look_again()?, [Event::Name(PathBuf::new(), change)]);
        }
        Ok(())
    }

    /// As pictures do that were renamed while this ran, when more were renamed after them than are
    /// remembered. The folder waits for a listing from the first record on, and the reads that
    /// follow are all there before that is made.
    #[test]
    fn a_folder_that_waits_has_each_file_asked_once_for_all_names_that_go() -> TestResult {
        const FILES: usize = 300;
        const OTHERS: usize = 20;
        let (edited, removed) = (FILE_ACTION_MODIFIED, FILE_ACTION_REMOVED);
        let mut asked = Vec::new();
        for (action, first) in [(edited, "SEA_0000.JPG"), (removed, "ALONGN~1")] {
            let mut held = Held::new()?;
            let root = held.root.clone();
            fs::write(root.join("a long name"), "")?;
            for n in 1..OTHERS {
                fs::write(root.join(format!("another long name {n}")), "")?;
            }
            for n in 0..FILES {
                fs::write(root.join(format!("IMG_{n:04}.JPG")), "")?;
            }
            held.catch_up()?;
            let new = Vec::from_iter((0..FILES).map(|n| format!("SEA_{n:04}.JPG")));
            for (n, new) in new.iter().enumerate() {
                fs::rename(root.join(format!("IMG_{n:04}.JPG")), root.join(new))?;
            }
            held.catch_up()?;
            held.feed.led_to.clear();
            held.feed.asked.take();

            fs::write(root.join("a long name"), "12345")?;
            let stripping = begin_to_strip(&root.join("a long name"))?;
            for new in &new {
                fs::remove_file(root.join(new))?;
            }
            held.is_slow = true;
            held.apply(&record(0, action, first))?;
            for new in &new {
                held.apply(&record(0, removed, new))?;
            }
            assert!(held.live.waiting() > 0, "it is behind");
            held.settle()?;
            asked.push((held.feed.asked.take(), fs::read_dir(&root)?.count()));
            drop(stripping);
            if action == removed {
                let wrong = held.wrong()?;
                assert!(wrong.is_empty(), "{wrong:?}");
            }
        }
        let once_at_most = |(asked, files): &(usize, usize)| asked <= files;
        assert!(
            asked.iter().all(once_at_most),
            "questions, files left: {asked:?}"
        );
        Ok(())
    }

    /// Asking all files of a big folder takes seconds, and more names go meanwhile. If those had
    /// them asked again, the index would be behind for as long as names go.
    #[test]
    fn names_that_go_while_the_files_are_asked_have_them_not_asked_again() -> TestResult {
        const FILES: usize = 20;
        let mut all_rounds = Vec::new();
        // The second time the folder is wrong about a file when all are asked, the third time
        // each goes while they are.
        for (is_open, is_going) in [(false, false), (true, false), (false, true)] {
            let mut held = Held::new()?;
            let root = held.root.clone();
            fs::write(root.join("a long name"), "")?;
            let at = |name: &str, n| root.join(format!("{name}{n:04}.JPG"));
            for n in 0..FILES {
                fs::write(at("IMG_", n), "")?;
            }
            held.catch_up()?;
            for n in 0..FILES {
                fs::rename(at("IMG_", n), at("SEA_", n))?;
            }
            held.catch_up()?;
            held.feed.led_to.clear();
            held.feed.asked.take();
            fs::write(root.join("a long name"), "12345")?;
            let mut stripping = Some(begin_to_strip(&root.join("a long name"))?);
            if !is_open {
                stripping = None;
            }
            held.apply(&record(0, FILE_ACTION_REMOVED, "ALONGN~1"))?;
            let mut rounds = 0;
            for n in 0..FILES {
                held.list()?;
                if is_going {
                    held.feed.going.replace(vec![at("SEA_", n)]);
                }
                let events = held.feed.look_again()?;
                held.feed.going.take();
                rounds += usize::from(held.feed.asked.take() > 0);
                for event in events {
                    held.live.apply(event, |path| look_for(&root.join(path)))?;
                }
                // Before the folder is listed again.
                if at("SEA_", n).exists() {
                    fs::remove_file(at("SEA_", n))?;
                }
                let name = format!("SEA_{n:04}.JPG");
                held.is_slow = true;
                held.apply(&record(0, FILE_ACTION_REMOVED, &name))?;
            }
            held.settle()?;
            rounds += usize::from(held.feed.asked.take() > 0);
            drop(stripping);
            let wrong = held.wrong()?;
            assert!(wrong.is_empty(), "{wrong:?}");
            all_rounds.push(rounds);
        }
        assert_eq!(all_rounds, [1, 1, 1], "times that all were asked");
        Ok(())
    }

    /// Its record was used up before, or never comes.
    #[test]
    fn a_file_that_goes_while_it_is_asked_does_not_stay() -> TestResult {
        let mut held = Held::new()?;
        let gone = held.root.join("SEA.JPG");
        fs::write(&gone, "")?;
        held.catch_up()?;
        held.apply(&record(0, FILE_ACTION_REMOVED, "GONE~1"))?;
        held.feed.going.replace(vec![gone.clone()]);
        held.settle()?;
        assert!(!gone.exists() && held.feed.asked.take() > 0);
        let wrong = held.wrong()?;
        assert!(wrong.is_empty(), "{wrong:?}");
        Ok(())
    }

    /// A real name went, and the file that has got it as its short one since loses it without a
    /// record to a third one. Then it is there and explains the record of the real one, which
    /// the index still has when the record of the third one comes.
    #[test]
    fn a_name_that_went_and_is_still_in_the_index_hides_no_old_size() -> TestResult {
        for aside in ["aside", r"d\aside"] {
            let mut held = Held::new()?;
            let [real, one, two] =
                ["ALONGN~1", "a long name", "a long name two"].map(|name| held.root.join(name));
            fs::create_dir(held.root.join("d"))?;
            fs::write(&real, "")?;
            held.catch_up()?;
            held.is_slow = true;
            fs::remove_file(&real)?;
            fs::write(&one, "")?;
            // What was written in the real one is looked at only now.
            held.apply(&record(0, FILE_ACTION_MODIFIED, "ALONGN~1"))?;
            assert_eq!(held.feed.led_to.len(), 1);
            fs::rename(&one, held.root.join(aside))?;
            fs::write(&two, "")?;
            fs::rename(held.root.join(aside), &one)?;
            fs::write(&two, "12345")?;
            let stripping = begin_to_strip(&two)?;
            held.catch_up()?;
            drop(stripping);
            let wrong = held.wrong()?;
            assert!(wrong.is_empty(), "{aside}: {wrong:?}");
        }
        Ok(())
    }

    /// #128. Windows gives the new file its old long name and reports all folders above it in
    /// capitals (`a_file_made_anew_under_its_short_name_is_reported_with_its_folders_in_capitals`).
    /// What was done is looked at before the file is made anew, or the listing for the name that
    /// went would have it.
    #[test]
    fn a_file_saved_anew_through_a_short_path_is_not_lost() -> TestResult {
        for (real, by) in [
            ("d", "d"),
            ("Sub_Folder", "Sub_Folder"),
            ("\u{e9}t\u{e9}", "\u{e9}t\u{e9}"),
            ("d/in", "d/in"),
            ("a_long_folder", "ALONGF~1"),
            ("a_long_folder/in", "ALONGF~1/in"),
            ("d/a_long_folder/in", "d/ALONGF~1/in"),
        ] {
            for (short, goes) in [
                ("ALONGN~1", "delete"),
                ("ALONGN~1", "move"),
                ("OTHER", "delete"),
            ] {
                let case = format!("{by}/{short}, {goes}");
                let held = until_it_has_its_old_name(&[real], &case, |held| {
                    if short == "OTHER" {
                        assert!(held.step(&format!("short {real}/a_long_name OTHER"))?);
                    }
                    for step in [
                        "look",
                        &format!("{goes} {by}/{short} {by}/backup"),
                        "look",
                        &format!("write {by}/{short} 5"),
                        "look",
                    ] {
                        assert!(held.step(step)?, "{step}");
                    }
                    Ok(())
                })?;
                let wrong = held.wrong()?;
                assert!(wrong.is_empty(), "{case}: {wrong:?}");
            }
        }
        Ok(())
    }

    /// Does `save` to the file `a long name` in each of `folders`, until Windows has given the new
    /// files that name. It forgets the name when many other files go meanwhile, and then there is
    /// nothing to see. The folder `cs` heeds case.
    fn until_it_has_its_old_name(
        folders: &[&str],
        case: &str,
        save: impl Fn(&mut Held) -> TestResult,
    ) -> Result<Held, Box<dyn std::error::Error>> {
        for _ in 0..50 {
            let mut held = Held::new()?;
            let cs = held.root.join("cs");
            let mut all = Vec::new();
            for folder in folders {
                if folder.starts_with("cs/") && !cs.exists() {
                    fs::create_dir(&cs)?;
                    heed_case(&cs)?;
                }
                let folder = folder.replace('_', " ").replace('/', r"\");
                fs::create_dir_all(held.root.join(&folder))?;
                all.push(held.root.join(folder).join("a long name"));
            }
            for long in &all {
                fs::write(long, "x")?;
            }
            held.catch_up()?;
            save(&mut held)?;
            if all.iter().all(|long| long.exists()) {
                return Ok(held);
            }
        }
        Err(format!("{case}: Windows never gave the old name back").into())
    }

    /// It is found by asking for its folder and for itself, and nothing is listed.
    #[test]
    fn a_folder_in_capitals_is_asked_for_and_not_listed() -> TestResult {
        for folder in ["d", "d/in", "Sub_Folder"] {
            let held = until_it_has_its_old_name(&[folder], folder, |held| {
                assert!(held.step(&format!("delete {folder}/ALONGN~1"))? && held.step("look")?);
                held.feed.asked.take();
                held.listings = 0;
                assert!(held.step(&format!("write {folder}/ALONGN~1 5"))? && held.step("look")?);
                Ok(())
            })?;
            assert!(held.wrong()?.is_empty(), "{folder}");
            assert_eq!((held.listings, held.feed.asked.take()), (0, 0), "{folder}");
        }
        Ok(())
    }

    /// The short name of another file is being taken away, so a listing of `d` has an old size of
    /// that. What was made anew, or the folder it is in, has left when it is looked at; or the
    /// handle that made it deletes it, and then the record of that is in capitals too and the only
    /// one.
    #[test]
    fn a_file_made_anew_that_has_left_has_its_folder_not_listed() -> TestResult {
        let mut all_wrong = Vec::new();
        for (folder, by, goes) in [
            ("d", "d", "renamed"),
            ("d", "d", "deleted"),
            (r"d\a long folder", r"d\ALONGF~1", "its folder renamed"),
            (r"d\a long folder", r"d\ALONGF~1", "its folder deleted"),
            ("d", "d", "deleted by its own handle"),
            ("d", "d", "deleted by its own handle when looked at"),
        ] {
            let mut is_seen = false;
            // Windows can forget the old name, and then there is nothing to see.
            for _ in 0..50 {
                let mut held = Held::new()?;
                let (folder, by) = (held.root.join(folder), held.root.join(by));
                fs::create_dir_all(&folder)?;
                let (long, other) = (
                    folder.join("a long name"),
                    held.root.join(r"d\some other name"),
                );
                fs::write(&long, "")?;
                fs::write(&other, "")?;
                held.catch_up()?;
                fs::write(&other, "12345")?;
                fs::remove_file(by.join("ALONGN~1"))?;
                held.catch_up()?;
                assert!(held.wrong()?.is_empty());
                let stripping = begin_to_strip(&other)?;
                held.catch_up()?;

                let mut making = fs::OpenOptions::new();
                making.write(true).create_new(true);
                if goes.contains("own handle") {
                    making.custom_flags(FILE_FLAG_DELETE_ON_CLOSE);
                }
                let mut made = making.open(by.join("ALONGN~1"))?;
                io::Write::write_all(&mut made, b"123")?;
                is_seen = long.exists();
                if goes.ends_with("looked at") {
                    held.catch_up()?;
                }
                drop(made);
                match goes {
                    _ if !is_seen => continue,
                    "renamed" => fs::rename(&long, folder.join("backup of it"))?,
                    "deleted" => fs::remove_file(&long)?,
                    "its folder renamed" => fs::rename(&folder, held.root.join("e"))?,
                    "its folder deleted" => fs::remove_dir_all(&folder)?,
                    _ => assert!(!long.exists()),
                }
                held.catch_up()?;
                drop(stripping);
                let wrong = held.wrong()?.into_iter();
                all_wrong.extend(wrong.map(|row| (goes, row)));
                break;
            }
            assert!(is_seen, "{goes}: Windows never gave the old name back");
        }
        assert!(all_wrong.is_empty(), "{all_wrong:?}");
        Ok(())
    }

    /// Makes `a long name` in `folder`, which `by` leads to, anew under its short name, while
    /// the short names of `others` are being taken away, so that a listing has old sizes of those.
    /// Then does `then`, with the handle that made the file, and gives what is wrong when all are
    /// done. If `through`, something was written through a folder of the same short name.
    fn beside_a_strip(
        (folder, by, others): (&str, &str, &[&str]),
        (through, is_looked_at): (bool, bool),
        then: impl Fn(&mut Held, File, &Path) -> Result<Option<File>, Box<dyn std::error::Error>>,
    ) -> Result<Vec<Row>, Box<dyn std::error::Error>> {
        // Windows can forget the old name, and then there is nothing to see.
        for _ in 0..50 {
            let mut held = Held::new()?;
            let folder = held.root.join(folder);
            let others = Vec::from_iter(others.iter().map(|other| held.root.join(other)));
            let long = folder.join("a long name");
            let short = held.root.join(by).join("ALONGN~1");
            let all = || others.iter().chain([&long]);
            for file in all() {
                fs::create_dir_all(file.parent().ok_or("no folder")?)?;
                fs::write(file, "")?;
            }
            if through {
                fs::create_dir_all(held.root.join("x").join("a long name"))?;
            }
            held.catch_up()?;
            if through {
                fs::write(held.root.join("x").join("ALONGN~1").join("new"), "")?;
            }
            for file in &others {
                fs::write(file, "12345")?;
            }
            fs::remove_file(folder.join("ALONGN~1"))?;
            held.catch_up()?;
            assert!(held.wrong()?.is_empty());
            let strips = others.iter().map(|file| begin_to_strip(file));
            let strips = strips.collect::<io::Result<Vec<_>>>()?;
            held.catch_up()?;

            let mut made = to_rename_by().create_new(true).open(&short)?;
            io::Write::write_all(&mut made, b"123")?;
            if !long.exists() {
                continue;
            }
            if is_looked_at {
                held.catch_up()?;
            }
            let still_open = then(&mut held, made, &long)?;
            held.catch_up()?;
            drop((strips, still_open));
            held.catch_up()?;
            return held.wrong();
        }
        Err("Windows never gave the old name back".into())
    }

    /// The handle that made a file deletes or renames it, and the one record of that has the short
    /// name. Elsewhere that is the name of a folder that something was written through. But what
    /// has its folders in capitals was no folder, so nothing below it has changed.
    #[test]
    fn a_removal_in_capitals_has_no_folder_read_in_depth() -> TestResult {
        let mut all_wrong = Vec::new();
        for goes in ["deleted", "renamed"] {
            for through in [false, true] {
                for is_looked_at in [false, true] {
                    let others = ("d", "d", &[r"d\sub\some other long name"][..]);
                    let wrong = beside_a_strip(others, (through, is_looked_at), |_, made, long| {
                        match goes {
                            "deleted" => delete_by(&made)?,
                            _ => rename_by(&made, &long.with_file_name("backup of it"))?,
                        }
                        drop(made);
                        Ok(None)
                    });
                    all_wrong.extend(
                        wrong?
                            .into_iter()
                            .map(|row| (goes, through, is_looked_at, row)),
                    );
                }
            }
        }
        assert!(all_wrong.is_empty(), "{all_wrong:?}");
        Ok(())
    }

    /// What was made anew loses its short name, by whatever handle, while others in its folder are
    /// losing theirs. That folder is listed for it, so all files in it are to be asked.
    #[test]
    fn all_files_are_asked_when_what_was_made_anew_loses_its_short_name() -> TestResult {
        let one = &[r"d\some other long name"][..];
        let three = &[
            r"d\some other long name",
            r"d\more of these",
            r"d\and one more",
        ][..];
        let mut all_wrong = Vec::new();
        for others in [one, three] {
            for by in [
                "the maker",
                "another",
                "another, when the maker has closed",
                "the maker, after a write through the long name",
                "another, after a write through the long name",
            ] {
                let wrong =
                    beside_a_strip(("d", "d", others), (false, true), |held, made, long| {
                        if by.ends_with("long name") {
                            fs::write(long, "1234")?;
                        }
                        held.catch_up()?;
                        let mut made = Some(made);
                        if by.ends_with("closed") {
                            made = None;
                            held.catch_up()?;
                        }
                        let other = match &made {
                            Some(made) if by.starts_with("the maker") => {
                                strip_by(made)?;
                                None
                            }
                            _ => Some(begin_to_strip(long)?),
                        };
                        held.catch_up()?;
                        drop(made);
                        Ok(other)
                    });
                all_wrong.extend(wrong?.into_iter().map(|row| (by, others.len(), row)));
            }
        }
        // The same for a folder that a record in capitals has gone through.
        let inside = (r"d\a long folder", r"d\ALONGF~1", one);
        let wrong = beside_a_strip(inside, (false, true), |_, made, long| {
            drop(made);
            let folder = long.parent().ok_or("no folder")?;
            Ok(Some(begin_to_strip(folder)?))
        });
        all_wrong.extend(wrong?.into_iter().map(|row| ("its folder", 1, row)));
        // Something else has written through the short name, which has led to the file since. When
        // the record that it went is looked at, the file is back, and the short name is another's.
        for others in [one, three] {
            let wrong = beside_a_strip(("d", "d", others), (false, true), |held, made, long| {
                fs::write(long.with_file_name("ALONGN~1"), "1234")?;
                held.catch_up()?;
                rename_by(&made, &long.with_file_name("backup of it"))?;
                fs::write(long.with_file_name("a long name too"), "")?;
                rename_by(&made, long)?;
                Ok(None)
            });
            all_wrong.extend(wrong?.into_iter().map(|row| ("back", others.len(), row)));
        }
        assert!(all_wrong.is_empty(), "{all_wrong:?}");
        Ok(())
    }

    /// #204. Something was written through the short name of `a long name`, so the feed has seen what
    /// that leads to. When the name goes, the folder is listed while others in it are losing theirs,
    /// and has old sizes of those.
    #[test]
    fn a_short_name_that_was_looked_up_hides_no_old_size_of_another_file() -> TestResult {
        let mut all_wrong = Vec::new();
        for (folder, others) in [("", 1), ("", 3), ("d", 1), ("d", 3)] {
            let mut held = Held::new()?;
            let at = held.root.join(folder);
            fs::create_dir_all(&at)?;
            let long = at.join("a long name");
            let names = (0..others).map(|n| at.join(format!("some other long name {n}")));
            let names = Vec::from_iter(names);
            for file in names.iter().chain([&long]) {
                fs::write(file, "")?;
            }
            held.catch_up()?;
            for file in &names {
                fs::write(file, "12345")?;
            }
            let strips = names.iter().map(|file| begin_to_strip(file));
            let strips = strips.collect::<io::Result<Vec<_>>>()?;
            held.catch_up()?;

            fs::write(at.join("ALONGN~1"), "123")?;
            held.catch_up()?;
            let strip = begin_to_strip(&long)?;
            held.catch_up()?;
            drop((strips, strip));
            held.catch_up()?;
            let wrong = held.wrong()?.into_iter();
            all_wrong.extend(wrong.map(|row| (folder, others, row)));
        }
        assert!(all_wrong.is_empty(), "{all_wrong:?}");
        Ok(())
    }

    /// #206, in one round. `d\ALONGN~1` was written and is being deleted: for as long as a handle is
    /// open, Windows refuses to open it. Then all of `d` is read in depth, while a file below it is
    /// losing its short name, and nobody asks that one.
    #[test]
    fn a_file_that_is_being_deleted_brings_no_old_size_of_one_further_down() -> TestResult {
        let mut held = Held::new()?;
        let short = held.root.join(r"d\ALONGN~1");
        let other = held.root.join(r"d\sub\some other long name");
        fs::create_dir_all(held.root.join(r"d\sub"))?;
        fs::write(short.with_file_name("a long name"), "")?;
        fs::write(&other, "")?;
        held.catch_up()?;
        fs::write(&other, "12345")?;
        let strip = begin_to_strip(&other)?;
        held.catch_up()?;

        fs::write(&short, "123")?;
        let deleting = to_rename_by().open(&short)?;
        delete_by(&deleting)?;
        held.catch_up()?;
        drop(deleting);
        held.catch_up()?;
        drop(strip);
        held.catch_up()?;
        let wrong = held.wrong()?;
        assert!(wrong.is_empty(), "{wrong:?}");
        Ok(())
    }

    /// The same record, taken as it came as well, would have them asked through `D` once more.
    #[test]
    fn a_removal_in_capitals_has_each_file_asked_once() -> TestResult {
        for _ in 0..50 {
            let mut held = Held::new()?;
            let d = held.root.join("d");
            fs::create_dir(&d)?;
            for name in ["a long name", "b", "c"] {
                fs::write(d.join(name), "")?;
            }
            held.catch_up()?;
            fs::remove_file(d.join("ALONGN~1"))?;
            held.catch_up()?;
            let made = to_rename_by().create_new(true).open(d.join("ALONGN~1"))?;
            // Else Windows has forgotten the old name, and there is nothing to see.
            if d.join("a long name").exists() {
                held.catch_up()?;
                held.feed.asked.take();
                delete_by(&made)?;
                drop(made);
                held.catch_up()?;
                assert_eq!(held.feed.asked.take(), 2, "the two that are left");
                assert!(held.wrong()?.is_empty());
                return Ok(());
            }
        }
        Err("Windows never gave the old name back".into())
    }

    /// The record means `D`, which has left, and case is not heeded any more: `d` has that name.
    #[test]
    fn a_folder_that_heeds_case_no_more_is_not_listed_for_one_that_has_left() -> TestResult {
        let mut held = Held::new()?;
        let sw = held.root.join("sw");
        fs::create_dir(&sw)?;
        heed_case(&sw)?;
        for folder in ["d", "D"] {
            fs::create_dir(sw.join(folder))?;
        }
        let other = sw.join("d").join("some other name");
        fs::write(&other, "")?;
        held.catch_up()?;
        fs::write(&other, "12345")?;
        held.catch_up()?;
        assert!(held.wrong()?.is_empty());
        let stripping = begin_to_strip(&other)?;
        held.catch_up()?;
        fs::remove_dir(sw.join("D"))?;
        set_case(&sw, "disable")?;
        // By hand, as the system gives it only while it remembers the old name.
        held.apply(&record(0, FILE_ACTION_MODIFIED, r"SW\D\ALONGN~1"))?;
        held.catch_up()?;
        drop(stripping);
        let wrong = held.wrong()?;
        assert!(wrong.is_empty(), "{wrong:?}");
        Ok(())
    }

    /// Two folders that differ only in case, and in one of them the short name of a file is being
    /// taken away. A listing has an old size of that file, so none may be made for what goes on in
    /// the other folder, not even if the same short name leads to a folder here.
    #[test]
    fn a_folder_of_the_same_short_name_in_another_case_is_not_read() -> TestResult {
        let mut all_wrong = Vec::new();
        for (meant, other) in [("SRC", "src"), ("src", "SRC")] {
            for what in ["file", "folder", "renamed"] {
                let mut held = Held::new()?;
                let work = held.root.join("WORK");
                fs::create_dir(&work)?;
                heed_case(&work)?;
                fs::create_dir(work.join(meant))?;
                let beside = work.join(other).join("a long name");
                fs::create_dir_all(&beside)?;
                let long = beside.join("some long name");
                fs::write(&long, "")?;
                held.catch_up()?;
                fs::write(&long, "12345")?;
                held.catch_up()?;
                assert!(held.wrong()?.is_empty());
                let stripping = begin_to_strip(&long)?;
                held.catch_up()?;

                let short = work.join(meant).join("ALONGN~1");
                match what {
                    "file" => fs::write(short, "")?,
                    "folder" => fs::create_dir(short)?,
                    _ => {
                        fs::write(work.join(meant).join("x"), "")?;
                        fs::rename(work.join(meant).join("x"), short)?;
                    }
                }
                held.catch_up()?;
                drop(stripping);
                let wrong = held.wrong()?.into_iter();
                // What is made under a short name can be lost here: issue 158.
                let old = wrong.filter(|row| format!("{row:?}").contains("some long name"));
                all_wrong.extend(old.map(|row| (meant, what, row)));
            }
        }
        assert!(all_wrong.is_empty(), "{all_wrong:?}");
        Ok(())
    }

    /// The same when the folder that was meant has left before its record is looked at.
    #[test]
    fn a_folder_that_has_left_does_not_have_one_of_another_case_read() -> TestResult {
        let mut all_wrong = Vec::new();
        for (meant, other) in [("d", "D"), ("D", "d")] {
            for goes in ["renamed", "removed"] {
                let mut held = Held::new()?;
                let cs = held.root.join("cs");
                fs::create_dir(&cs)?;
                heed_case(&cs)?;
                for folder in [meant, other] {
                    fs::create_dir(cs.join(folder))?;
                    fs::write(cs.join(folder).join("a long name"), "")?;
                }
                held.catch_up()?;
                let long = cs.join(other).join("a long name");
                fs::write(&long, "12345")?;
                fs::remove_file(cs.join(meant).join("a long name"))?;
                held.catch_up()?;
                assert!(held.wrong()?.is_empty());
                let stripping = begin_to_strip(&long)?;
                held.catch_up()?;

                match goes {
                    "renamed" => fs::rename(cs.join(meant), cs.join("e"))?,
                    _ => fs::remove_dir(cs.join(meant))?,
                }
                // By hand, as the system gives it only while it remembers the old name.
                held.apply(&record(0, FILE_ACTION_MODIFIED, r"CS\D\ALONGN~1"))?;
                held.catch_up()?;
                drop(stripping);
                let wrong = held.wrong()?.into_iter();
                all_wrong.extend(wrong.map(|row| (meant, goes, row)));
            }
        }
        assert!(all_wrong.is_empty(), "{all_wrong:?}");
        Ok(())
    }

    /// Where case is heeded, a record about a folder whose name has no small letter is about that
    /// folder as well, whatever else it can mean: the file whose short name goes is asked.
    #[test]
    fn a_short_name_that_goes_where_case_is_heeded_leaves_no_old_size() -> TestResult {
        let mut all_wrong = Vec::new();
        let folders = [
            ("SRC", ""),
            ("2024", ""),
            ("\u{43f}\u{430}\u{43f}\u{43a}\u{430}", ""),
            ("SRC", "src"),
            ("src", "SRC"),
        ];
        let both = |it: (_, _)| [("cs", it), ("WORK", it)];
        for (heeds, (folder, beside)) in folders.into_iter().flat_map(both) {
            let mut held = Held::new()?;
            let cs = held.root.join(heeds);
            fs::create_dir(&cs)?;
            heed_case(&cs)?;
            for name in [folder, beside].iter().filter(|name| !name.is_empty()) {
                fs::create_dir(cs.join(name))?;
            }
            let long = cs.join(folder).join("a long name");
            fs::write(&long, "")?;
            held.catch_up()?;
            fs::write(&long, "12345")?;
            held.catch_up()?;
            assert!(held.wrong()?.is_empty());
            let stripping = begin_to_strip(&long)?;
            held.catch_up()?;
            drop(stripping);
            held.catch_up()?;
            let wrong = held.wrong()?;
            all_wrong.extend(wrong.into_iter().map(|row| (heeds, folder, beside, row)));
        }
        assert!(all_wrong.is_empty(), "{all_wrong:?}");
        Ok(())
    }

    /// Has a folder take names that differ only in case for two names, as `fsutil` does without
    /// admin rights.
    fn heed_case(folder: &Path) -> TestResult {
        set_case(folder, "enable")
    }

    fn set_case(folder: &Path, to: &str) -> TestResult {
        let mut fsutil = std::process::Command::new("fsutil");
        let set = fsutil.args(["file", "setCaseSensitiveInfo"]).arg(folder);
        let output = set.arg(to).output()?;
        assert!(output.status.success(), "{output:?}");
        Ok(())
    }

    /// Where a folder in capitals can be another one, or nobody can tell, the record is taken as it
    /// came, for all folders in it. So it goes the way of any other, and no more is known or owed.
    #[test]
    fn a_record_is_as_it_came_where_case_is_heeded_or_nobody_can_tell() -> TestResult {
        let mut held = Held::new()?;
        for folder in ["cs", "a shut folder", "open", "SRC"] {
            fs::create_dir(held.root.join(folder))?;
        }
        heed_case(&held.root.join("cs"))?;
        for folder in [
            "cs/d",
            "cs/SRC",
            "cs/2024",
            "cs/d/in",
            "cs/a~1",
            "cs/set",
            "a shut folder/in",
            "open/in",
            "open/set",
        ] {
            fs::create_dir(held.root.join(folder))?;
        }
        held.feed.known_short.insert("SET".into());
        let _shut = Denied::rights(held.root.join("a shut folder"), "F")?;
        for (name, expected) in [
            (r"OPEN\IN\ALONGN~1", Some(r"open\in\ALONGN~1")),
            (r"CS\ALONGN~1", Some(r"cs\ALONGN~1")),
            // Case is heeded there.
            (r"CS\D\ALONGN~1", None),
            (r"CS\SRC\ALONGN~1", None),
            (r"CS\2024\ALONGN~1", None),
            (r"CS\D\IN\ALONGN~1", None),
            // Not even by a name that can be a short one, by its form or as it was reported.
            (r"CS\A~1\ALONGN~1", None),
            (r"CS\A~1\new", None),
            (r"CS\SET\ALONGN~1", None),
            (r"OPEN\SET\ALONGN~1", Some(r"open\SET\ALONGN~1")),
            // Nobody may ask whether it is, and then the folder itself would say its name.
            (r"ASHUTF~1\IN\ALONGN~1", None),
            // It has gone.
            (r"OPEN\GONE\ALONGN~1", None),
            // These are spelled as they are, or nobody knows (issue 157).
            (r"open\in\ALONGN~1", None),
            (r"OPEN\IN", None),
            // Another spelling could lead to `in`, which is not what has this name.
            (r"OPEN\IN.\ALONGN~1", None),
            (r"OPEN\IN \ALONGN~1", None),
            // There is nothing to correct.
            (r"SRC\ALONGN~1", None),
            (r"ALONGF~1\ALONGN~1", None),
        ] {
            let found = held.feed.with_its_folders(name.as_ref());
            assert_eq!(found.as_deref(), expected.map(OsStr::new), "{name}");
        }
        let asked = open_to_ask(&held.root.join("ASHUTF~1"));
        assert!(asked.is_err(), "the question is refused");
        let itself = held.feed.real_name(r"ASHUTF~1\IN".as_ref())?;
        assert_eq!(itself.0, "in");

        // One that leads nowhere is as it came too. In a folder that is in capitals on the disk
        // that is its right name.
        for (name, expected) in [(r"SRC\X~1", "SRC"), (r"OPEN\X~1", "OPEN")] {
            let bytes = record(0, FILE_ACTION_MODIFIED, name);
            let said = held.feed.next_events(&mut bytes.as_slice(), &|_| false)?;
            assert_eq!(said, [Event::Name(expected.into(), Change::Touched)]);
        }
        Ok(())
    }

    /// The index holds nothing below it, or it has an event about its access still to come. So
    /// what goes on below it has nothing read, however much that is.
    #[test]
    fn a_refused_folder_in_capitals_has_nothing_read() -> TestResult {
        for folder in ["d", "D", "cs/D"] {
            let mut shut = None;
            let mut held = until_it_has_its_old_name(&[folder], folder, |held| {
                assert!(held.step(&format!("delete {folder}/ALONGN~1"))? && held.step("look")?);
                assert!(held.step(&format!("write {folder}/ALONGN~1 5"))?);
                Ok(())
            })?;
            let at = held.root.join(folder.replace('/', r"\"));
            shut.replace(Denied::rights(&at, "F")?);
            held.catch_up()?;
            assert!(list(&at) != Listing::Gone && fs::read_dir(&at).is_err());
            let while_shut = held.wrong()?;
            held.listings = 0;
            for name in ["ALONGN~1", r"IN\ALONGN~1"] {
                let name = format!(r"{}\{name}", folder.to_uppercase().replace('/', r"\"));
                held.apply(&record(0, FILE_ACTION_MODIFIED, &name))?;
                held.settle()?;
            }
            let listings = held.listings;
            drop(shut);
            held.catch_up()?;
            let wrong = held.wrong()?;
            assert!(while_shut.is_empty(), "{folder}: {while_shut:?}");
            assert!(wrong.is_empty(), "{folder}: {wrong:?}");
            assert_eq!(listings, 0, "{folder}");
        }
        Ok(())
    }

    /// It has an event of its own for that, so nothing is read for it but, as for any other new
    /// name whose folder is gone, the nearest folder there is, once.
    #[test]
    fn a_folder_in_capitals_that_has_gone_has_nothing_read() -> TestResult {
        let mut held = Held::new()?;
        fs::create_dir(held.root.join("e"))?;
        held.catch_up()?;
        held.listings = 0;
        for action in [FILE_ACTION_ADDED, FILE_ACTION_MODIFIED, FILE_ACTION_REMOVED] {
            held.apply(&record(0, action, r"D\IN\ALONGN~1"))?;
            held.settle()?;
        }
        assert_eq!(held.listings, 1);
        assert!(held.wrong()?.is_empty());
        Ok(())
    }

    #[test]
    fn no_more_short_names_are_remembered_than_the_most() -> TestResult {
        let temp = Temp::new()?;
        let (mut feed, ..) = Feed::open(&temp.0)?;
        for n in 0..=MOST_LED_TO {
            let name = format!("{n}~1");
            fs::write(temp.0.join(&name), "")?;
            feed.next_events(&mut record(0, FILE_ACTION_ADDED, &name).as_slice(), &|_| {
                false
            })?;
            assert_eq!(feed.led_to.len(), MOST_LED_TO.min(n + 1));
        }
        let last = format!("{MOST_LED_TO}~1");
        assert!(feed.led_to.contains_key(Path::new(&last)), "the last");
        feed.next_events(
            &mut record(0, FILE_ACTION_REMOVED, &last).as_slice(),
            &|_| false,
        )?;
        assert_eq!(feed.led_to.len(), MOST_LED_TO - 1, "one that went");
        assert_eq!(
            feed.next_events(&mut [].as_slice(), &|_| false)?,
            [Event::Lost]
        );
        assert!(feed.led_to.is_empty(), "after a loss");
        Ok(())
    }

    /// The same in orders that nobody thought of, and with looks between the steps.
    #[test]
    fn short_names_set_and_taken_away_in_any_order_hide_no_change() -> TestResult {
        for seed in 0..40 {
            let mut state = seed * 7919 + 1;
            let mut below = |most: u64| {
                state = state * 48271 % 2_147_483_647;
                state % most
            };
            let mut held = Held::new()?;
            for step in BEFORE.split(", ") {
                assert!(held.step(step.trim_start())?, "{step}");
            }
            let mut done = Vec::new();
            for size in 2..18 {
                let long = [
                    "one_long_name",
                    "two_long_name",
                    "a_long_folder",
                    "b_long_folder",
                ];
                let long = long[usize::try_from(below(4))?];
                let short = ["OTHER", "Other", "ABC~1", "T.TXT"][usize::try_from(below(4))?];
                let step = match below(18) {
                    0..4 => format!("short {long} {short}"),
                    4..6 => format!("short {long} "),
                    6..8 => format!("write {short} {size}"),
                    8..10 => format!("write {short}/new {size}"),
                    10 => format!("delete {short}"),
                    11 => format!("clear {short}"),
                    12 => format!("folder {short}"),
                    13 => format!("move {short} {long}"),
                    14 => format!("move {long} {short}"),
                    15 => "look".to_string(),
                    _ => "glance".to_string(),
                };
                if held.step(&step)? {
                    done.push(step);
                }
            }
            held.catch_up()?;
            let wrong = held.wrong()?;
            assert!(wrong.is_empty(), "{seed}, {}: {wrong:?}", done.join(", "));
        }
        Ok(())
    }
}
