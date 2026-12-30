//! The threads that list folders for `engine.rs`. They only read the disk: a finished
//! listing is handed over with the point it was asked for with, and `live.rs` decides
//! what of it still counts.
//!
//! Folders are taken in the order they were asked for and are finished in any order.
//! That is harmless, because a listing is only ever compared with the events for names
//! in its own folder since its own point (rule 4 of `live.rs`).

#[cfg(test)]
#[path = "../tests/denied/mod.rs"]
pub(crate) mod denied;

use std::any::Any;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use kojast_core::live::Listing;

use crate::Error;
use crate::threads::start;
use crate::walk::{is_gone, seen};

/// More threads than this are not started, however many the machine can run at once.
const MOST_LISTERS: usize = 8;

/// How many listings may be finished and not taken yet. A lister that has one more
/// waits with it.
const ROOM: usize = 64;

/// How many listers this machine should have.
pub fn usual_count() -> usize {
    // An error means that it cannot be told, and one lister is always right.
    thread::available_parallelism().map_or(1, |most| most.get().min(MOST_LISTERS))
}

/// They end when this is dropped or nobody wants their listings any more.
pub struct Listers {
    ask: Sender<(PathBuf, u64)>,
    /// To the thread that keeps what is not due yet, with the time from which it is.
    later: Sender<(Instant, (PathBuf, u64))>,
    /// Holds one thing for each listing that was handed over and not taken yet.
    room: Receiver<()>,
}

impl Listers {
    /// Starts `count` threads that list folders below `root`. Each calls `hand_over`
    /// with the folder, its point and the listing, and ends if that says `false`. A lister
    /// that panics hands over an error that names the folder, and ends: a panic is a
    /// mistake in this program, and nobody else would list that folder.
    pub fn start(
        count: usize,
        root: &Path,
        hand_over: impl Fn(PathBuf, u64, Result<Listing, Error>) -> bool + Clone + Send + 'static,
    ) -> Result<Self, Error> {
        Self::start_with(count, root, list, hand_over)
    }

    /// The same, with `list` to list the folder at a path.
    pub(crate) fn start_with(
        count: usize,
        root: &Path,
        list: impl Fn(&Path) -> Listing + Clone + Send + 'static,
        hand_over: impl Fn(PathBuf, u64, Result<Listing, Error>) -> bool + Clone + Send + 'static,
    ) -> Result<Self, Error> {
        let (ask, asked) = channel::<(PathBuf, u64)>();
        let asked = Arc::new(Mutex::new(asked));
        let (fill, room) = room();
        for _ in 0..count {
            let (asked, fill) = (Arc::clone(&asked), fill.clone());
            let (root, hand_over) = (root.to_path_buf(), hand_over.clone());
            let list = list.clone();
            // One waits for the next folder and the others wait for the lock.
            // Dropped: nobody asks any more, or a lister broke. All end, and `ask` says so.
            let next = move || asked.lock().ok()?.recv().ok();
            start(move || {
                while let Some((folder, point)) = next() {
                    let path = root.join(&folder);
                    // Nothing it could leave half done is used again: this thread ends.
                    let listing = catch_unwind(AssertUnwindSafe(|| list(&path)));
                    let listing = listing.map_err(|why| panicked(&path, why.as_ref()));
                    let ends = listing.is_err();
                    if fill.send(()).is_err() || !hand_over(folder, point, listing) || ends {
                        return;
                    }
                }
            })?;
        }
        let (later, kept) = channel();
        let due = ask.clone();
        start(move || pass_on_when_due(&kept, &due))?;
        Ok(Listers { ask, later, room })
    }

    /// As [`Listers::ask`], but it is listed only when `pause` has passed. No lister waits
    /// for that meanwhile.
    pub fn ask_later(&self, folder: PathBuf, point: u64, pause: Duration) -> Result<(), Error> {
        let kept = self.later.send((Instant::now() + pause, (folder, point)));
        kept.map_err(|_| Error::Worker("the listers ended".into()))
    }

    /// Asks for `folder` to be listed. Never waits.
    pub fn ask(&self, folder: PathBuf, point: u64) -> Result<(), Error> {
        let asked = self.ask.send((folder, point));
        asked.map_err(|_| Error::Worker("the listers ended".into()))
    }

    /// To be called once for each listing that was handed over, when it has been
    /// received: it makes room for another. Never waits.
    pub fn taken(&self) -> Result<(), Error> {
        let taken = self.room.recv();
        taken.map_err(|_| Error::Worker("the listers ended".into()))
    }
}

/// Keeps what comes until its time and passes it on then, the earliest first. Ends when
/// nothing more can come, and what is not due is then dropped.
fn pass_on_when_due(kept: &Receiver<(Instant, (PathBuf, u64))>, due: &Sender<(PathBuf, u64)>) {
    let mut waiting: BTreeMap<Instant, Vec<(PathBuf, u64)>> = BTreeMap::new();
    loop {
        let next = match waiting.first_key_value() {
            None => kept.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some((time, _)) => kept.recv_timeout(time.saturating_duration_since(Instant::now())),
        };
        match next {
            Ok((time, folder)) => waiting.entry(time).or_default().push(folder),
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                for folder in waiting.pop_first().into_iter().flat_map(|(_, f)| f) {
                    if due.send(folder).is_err() {
                        return; // The listers broke, and `ask` says so.
                    }
                }
            }
        }
    }
}

/// The error for a panic while `folder` was listed; its whole path, as the root has no other
/// name. `why` is what the panic carried, which is text unless somebody made it otherwise.
fn panicked(folder: &Path, why: &(dyn Any + Send)) -> Error {
    let text = why.downcast_ref::<String>().map(String::as_str);
    let text = text.or_else(|| why.downcast_ref::<&str>().copied());
    let why = text.unwrap_or("no reason given");
    Error::Worker(format!("it panicked while listing {folder:?}: {why:?}"))
}

/// Who fills it waits while there are [`ROOM`] things in it.
fn room() -> (SyncSender<()>, Receiver<()>) {
    sync_channel(ROOM)
}

/// The names in one folder. All or nothing, as in `walk.rs`.
///
/// On Windows size, time and kind come with the listing, and no file is opened. For a
/// file that is open for writing they can be old
/// (`the_listing_of_an_open_file_is_old_until_the_file_is_asked`), but then an event
/// about it is still to come
/// (`a_listing_that_is_old_about_a_file_is_followed_by_an_event`), and what an event
/// said is in the listing (`a_listing_after_the_last_event_of_a_name_is_final`). Under
/// the other names of a file with hard links they stay old
/// (`a_write_through_one_hard_link_is_reported_under_that_name_only`;
/// `docs/matches.md`, decision 5). That this is accepted is K27 in `docs/decisions.md`; to
/// ask for each entry again, put `look(&item.path())` in place of `seen(item.metadata())`.
///
/// On Linux a listing has no sizes and times, and `metadata` asks the system for them,
/// by the name in the folder that is being listed.
pub(crate) fn list(folder: &Path) -> Listing {
    let name = |item: io::Result<fs::DirEntry>| {
        let item = item?;
        Ok((item.file_name(), seen(item.metadata())))
    };
    let names = fs::read_dir(folder).and_then(|items| items.map(name).collect());
    match names {
        Ok(names) => Listing::Names(names),
        Err(e) if is_gone(&e) => Listing::Gone,
        Err(e) => not_listed(&e),
    }
}

/// What an error says about the folder that was to be listed. Only a refusal by access is
/// one (`a_folder_that_may_not_be_listed_says_permission_denied`).
fn not_listed(error: &io::Error) -> Listing {
    match error.kind() {
        io::ErrorKind::PermissionDenied => Listing::Refused(error.to_string()),
        _ => Listing::Failed(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::denied::Denied;
    use super::*;
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicU32, Ordering};

    use kojast_core::live::{Change, Event, Live, Look, Work};

    use crate::walk::{look, not_seen};
    use crate::{Entry, Kind};

    type TestResult = Result<(), Box<dyn std::error::Error>>;
    type Handed = (PathBuf, u64, Result<Listing, Error>);

    /// How long to wait for a listing that must come.
    const LIMIT: Duration = Duration::from_secs(30);

    /// A new folder, in the form the disk is read by. Removed when dropped.
    struct Temp(PathBuf);

    impl Temp {
        fn new() -> io::Result<Self> {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("kojast-lister-{}-{n}", std::process::id());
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

    /// Listers that hand over into a channel.
    fn listers(count: usize, root: &Path) -> Result<(Listers, Receiver<Handed>), Error> {
        let (send, handed) = channel();
        let listers = Listers::start(count, root, move |folder, point, listing| {
            send.send((folder, point, listing)).is_ok()
        })?;
        Ok((listers, handed))
    }

    /// What must be equal in two indexes of one tree: not the time of a folder
    /// (`docs/matches.md`, decision 2).
    fn compared(entries: &BTreeMap<PathBuf, Entry>) -> BTreeMap<&Path, Entry> {
        let without_folder_times = |(path, entry): (_, &Entry)| {
            let mut entry = *entry;
            if entry.kind == Kind::Folder {
                entry.modified = 0;
            }
            (PathBuf::as_path(path), entry)
        };
        entries.iter().map(without_folder_times).collect()
    }

    /// Asks for what `live` wants listed. Returns the folders.
    fn ask(live: &mut Live, listers: &Listers) -> Result<Vec<PathBuf>, Error> {
        let mut asked = Vec::new();
        while let Some(work) = live.next_work() {
            if let Work::List(folder, point) = work {
                asked.push(folder.clone());
                listers.ask(folder, point)?;
            }
        }
        Ok(asked)
    }

    /// K27 in `docs/decisions.md`. The size tells whether the file was asked, because of
    /// `the_listing_of_an_open_file_is_old_until_the_file_is_asked`.
    #[cfg(windows)]
    #[test]
    fn a_file_is_not_opened_when_its_folder_is_listed() -> TestResult {
        use std::io::Write;
        let temp = Temp::new()?;
        let mut file = fs::File::create_new(temp.0.join("open"))?;
        file.write_all(&[0; 5000])?;
        let Listing::Names(names) = list(&temp.0) else {
            return Err("not listed".into());
        };
        let [(name, kojast_core::live::Look::Entry(entry))] = names.as_slice() else {
            return Err(format!("{names:?}").into());
        };
        assert_eq!((name.to_str(), entry.kind), (Some("open"), Kind::File));
        assert_eq!(entry.size, Some(0), "the file was asked");
        drop(file);
        Ok(())
    }

    /// The first listings are held where they are handed over, so with fewer threads
    /// the last of them would never come.
    #[test]
    fn as_many_folders_are_listed_at_once_as_there_are_listers() -> TestResult {
        let temp = Temp::new()?;
        for count in [1, 2, 5] {
            let (send, handed) = channel();
            let (release, held) = channel::<()>();
            let held = Arc::new(Mutex::new(held));
            let listers = Listers::start(count, &temp.0, move |_, point, _| {
                let sent = send.send(point).is_ok();
                // An error once `release` is gone, which lets all of them go on.
                sent && held.lock().is_ok_and(|held| held.recv().is_err())
            })?;
            for point in 0..count as u64 {
                listers.ask(PathBuf::new(), point)?;
            }
            let mut points = BTreeSet::new();
            for _ in 0..count {
                let point = handed.recv_timeout(LIMIT);
                points.insert(point.map_err(|e| format!("{count} listers: {e}"))?);
            }
            assert_eq!(points.len(), count);
            drop(release);
        }
        Ok(())
    }

    /// With the refused folder among them, and compared with the plain walk.
    #[test]
    fn every_folder_is_handed_over_once_whatever_the_number_of_listers() -> TestResult {
        let temp = Temp::new()?;
        let mut folders = BTreeSet::from([PathBuf::new()]);
        for a in 0..20 {
            for b in 0..10 {
                for c in 0..15 {
                    let parts = [format!("a{a}"), format!("b{b}"), format!("c{c}")];
                    let folder: PathBuf = parts.iter().collect();
                    fs::create_dir_all(temp.0.join(&folder))?;
                    fs::write(temp.0.join(&folder).join("file"), &parts[2])?;
                    folders.extend(folder.ancestors().map(Path::to_path_buf));
                }
            }
        }
        assert_eq!(folders.len(), 1 + 20 + 200 + 3000);
        let refused: PathBuf = ["a3", "b4", "c5"].iter().collect();
        let _refused = Denied::listing(temp.0.join(&refused))?;
        let walked = crate::walk(&temp.0)?;
        assert_eq!(walked.entries.len(), 20 + 200 + 3000 + 2999);

        for count in [1, 2, 8] {
            let (listers, handed) = listers(count, &temp.0)?;
            let mut live = Live::new();
            let mut times = BTreeMap::new();
            ask(&mut live, &listers)?;
            while live.waiting() > 0 {
                let (folder, point, listing) = handed.recv_timeout(LIMIT)?;
                listers.taken()?;
                live.listed(&folder, point, listing?);
                *times.entry(folder).or_insert(0) += 1;
                ask(&mut live, &listers)?;
            }
            // When the listers have ended, nothing more can come.
            drop(listers);
            assert_eq!(handed.iter().count(), 0, "{count} listers");
            assert!(times.values().all(|times| *times == 1), "{count} listers");
            assert!(times.into_keys().eq(folders.iter().cloned()));
            assert!(
                compared(&live.entries) == compared(&walked.entries),
                "{count} listers"
            );
            assert!(live.refused.keys().eq([&refused]), "{:?}", live.refused);
            assert!(live.failed.is_empty(), "{:?}", live.failed);
        }
        Ok(())
    }

    /// Does what `live` wants, with a real feed. Returns the folders to be listed.
    #[cfg(any(target_os = "linux", windows))]
    fn follow(
        live: &mut Live,
        feed: &mut crate::feed::Feed,
        listers: &Listers,
    ) -> Result<Vec<PathBuf>, Error> {
        let mut asked = Vec::new();
        while let Some(work) = live.next_work() {
            let failed = |e| Error::io("watch", Path::new(""), e);
            match work {
                Work::Forget(folder) => feed.forget(&folder).map_err(failed)?,
                Work::List(folder, point) | Work::ListLater(folder, point, _) => {
                    feed.watch(&folder).map_err(failed)?;
                    asked.push(folder.clone());
                    listers.ask(folder, point)?;
                }
            }
        }
        Ok(asked)
    }

    /// C3 of phase three. On Linux both times of the root are set; Windows says nothing of
    /// that, and there a name like a short one is made in the root and deleted.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_touch_on_the_root_lists_one_folder() -> TestResult {
        let temp = Temp::new()?;
        fs::create_dir_all(temp.0.join("d").join("e"))?;
        let (mut feed, mut reader) = crate::feed::Feed::open(&temp.0)?;
        let (send, batches) = channel();
        start(move || while send.send(reader.next()).is_ok() {})?;
        let (listers, handed) = listers(2, &temp.0)?;
        let mut live = Live::new();
        let mut asked = follow(&mut live, &mut feed, &listers)?;
        let mut marker = false;
        let mut is_scan = true;
        while is_scan || !marker || live.waiting() > 0 {
            if live.waiting() > 0 {
                let (folder, point, listing) = handed.recv_timeout(LIMIT)?;
                listers.taken()?;
                live.listed(&folder, point, listing?);
                asked.extend(follow(&mut live, &mut feed, &listers)?);
                continue;
            }
            if is_scan {
                is_scan = false;
                asked.clear();
                #[cfg(windows)]
                {
                    fs::write(temp.0.join("x~1"), "")?;
                    fs::remove_file(temp.0.join("x~1"))?;
                }
                #[cfg(target_os = "linux")]
                {
                    let now = std::time::SystemTime::now();
                    let times = fs::FileTimes::new().set_accessed(now).set_modified(now);
                    fs::File::open(&temp.0)?.set_times(times)?;
                }
                fs::write(temp.0.join(".kojast-sync-1"), "")?;
            }
            let batch = batches.recv_timeout(LIMIT)??;
            let mut batch = batch.as_slice();
            loop {
                for event in feed.next_events(&mut batch)? {
                    live.apply(event, |path| look(&temp.0.join(path)));
                    asked.extend(follow(&mut live, &mut feed, &listers)?);
                }
                if batch.is_empty() {
                    break;
                }
            }
            marker = live.marker.is_some();
        }
        let asked = BTreeSet::from_iter(asked);
        assert_eq!(asked, BTreeSet::from([PathBuf::new()]));
        assert!(live.entries.contains_key(&Path::new("d").join("e")));
        Ok(())
    }

    /// Rule 4 of `live.rs`, with real listings held back by hand: all are read before the
    /// changes and handed over after them, the last folder first.
    #[test]
    fn listings_handed_over_late_and_out_of_order_lose_to_the_events_before() -> TestResult {
        const FOLDERS: usize = 20;
        let temp = Temp::new()?;
        for n in 0..FOLDERS {
            fs::create_dir(temp.0.join(format!("d{n}")))?;
            for name in ["stays", "goes", "grows"] {
                fs::write(temp.0.join(format!("d{n}")).join(name), "x")?;
            }
        }
        let (listers, handed) = listers(4, &temp.0)?;
        let mut live = Live::new();
        ask(&mut live, &listers)?;
        let (folder, point, listing) = handed.recv_timeout(LIMIT)?;
        listers.taken()?;
        live.listed(&folder, point, listing?);
        assert_eq!(ask(&mut live, &listers)?.len(), FOLDERS);
        let mut late = Vec::new();
        for _ in 0..FOLDERS {
            late.push(handed.recv_timeout(LIMIT)?);
            listers.taken()?;
        }

        for n in 0..FOLDERS {
            let folder = PathBuf::from(format!("d{n}"));
            fs::remove_file(temp.0.join(&folder).join("goes"))?;
            fs::write(temp.0.join(&folder).join("grows"), "xyz")?;
            fs::write(temp.0.join(&folder).join("comes"), "xy")?;
            for (name, change) in [
                ("goes", Change::Vanished),
                ("grows", Change::Edited),
                ("comes", Change::Appeared),
            ] {
                let event = Event::Name(folder.join(name), change);
                live.apply(event, |path| look(&temp.0.join(path)));
            }
        }
        late.sort_by(|a, b| b.0.cmp(&a.0));
        for (folder, point, listing) in late {
            live.listed(&folder, point, listing?);
        }
        assert_eq!(live.waiting(), 0);
        let walked = crate::walk(&temp.0)?;
        assert!(compared(&live.entries) == compared(&walked.entries));
        Ok(())
    }

    /// How many have been finished and not taken cannot be read off by waiting: a lister
    /// that waits for room looks like one that is slow. So the test ends them instead. When
    /// as many are handed over as there is room for and nothing more is taken, all of them
    /// have to be waiting for room or on their way there, and end without handing over.
    /// Listers that do not wait for room go on until everything asked for is handed over,
    /// since what was asked for stays in their queue. The end of the channel says that all
    /// have ended. Holding them in `hand_over` would not do: each then holds one listing,
    /// and they never come to the bound.
    #[test]
    fn finished_listings_do_not_pile_up() -> TestResult {
        let temp = Temp::new()?;
        for taken in [0, 1, ROOM + 1] {
            let (listers, handed) = listers(4, &temp.0)?;
            for point in 0..4 * ROOM as u64 {
                listers.ask(PathBuf::new(), point)?;
            }
            for _ in 0..ROOM {
                handed.recv_timeout(LIMIT)?.2?;
            }
            for _ in 0..taken {
                listers.taken()?;
                handed.recv_timeout(LIMIT)?.2?;
            }
            drop(listers);
            let more = handed.iter().count();
            assert_eq!(more, 0, "more than {ROOM} finished, {taken} taken");
        }
        Ok(())
    }

    /// `a_folder_that_may_not_be_listed_says_permission_denied`.
    #[test]
    fn only_a_refusal_by_access_is_a_refusal() {
        use io::ErrorKind::{Interrupted, Other, PermissionDenied, ResourceBusy, TimedOut};
        let refused = io::Error::from(PermissionDenied);
        assert!(matches!(not_listed(&refused), Listing::Refused(_)));
        assert!(matches!(not_seen(&refused), Look::Unreadable(_)));
        for kind in [Interrupted, Other, ResourceBusy, TimedOut] {
            let error = io::Error::from(kind);
            assert!(matches!(not_listed(&error), Listing::Failed(_)), "{kind}");
            assert!(matches!(not_seen(&error), Look::Failed(_)), "{kind}");
        }
    }

    /// An error that is no refusal and that an ordinary user can make: two long paths, one
    /// moved to the end of the other.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_with_too_long_a_path_is_not_refused() -> TestResult {
        let temp = Temp::new()?;
        let long = |first: &str| {
            let parts = std::iter::once(first.to_string());
            parts.chain((0..10).map(|_| "n".repeat(250)))
        };
        let (one, two) = (PathBuf::from_iter(long("a")), PathBuf::from_iter(long("b")));
        fs::create_dir_all(temp.0.join(&one))?;
        fs::create_dir_all(temp.0.join(&two))?;
        fs::rename(temp.0.join("b"), temp.0.join(&one).join("b"))?;
        let listing = list(&temp.0.join(one).join(two));
        assert!(matches!(listing, Listing::Failed(_)), "{listing:?}");
        Ok(())
    }

    /// With one lister, which has to list one folder while another waits for its time.
    #[test]
    fn a_folder_that_waits_does_not_hold_the_others() -> TestResult {
        let temp = Temp::new()?;
        let (listers, handed) = listers(1, &temp.0)?;
        let hour = Duration::from_secs(3600);
        listers.ask_later(PathBuf::new(), 1, hour)?;
        listers.ask_later(PathBuf::new(), 2, Duration::from_millis(1))?;
        assert_eq!(handed.recv_timeout(LIMIT)?.1, 2, "the later one came first");
        listers.ask(PathBuf::new(), 3)?;
        assert_eq!(handed.recv_timeout(LIMIT)?.1, 3);
        // What still waits is given up with the listers.
        drop(listers);
        assert_eq!(
            handed.recv_timeout(LIMIT).err(),
            Some(RecvTimeoutError::Disconnected)
        );
        Ok(())
    }

    /// The other half of the bound: how much room there is.
    #[test]
    fn there_is_room_for_so_many_listings_and_no_more() {
        let (fill, _room) = room();
        let filled = (0..10 * ROOM).take_while(|_| fill.try_send(()).is_ok());
        assert_eq!(filled.count(), ROOM);
    }
}
