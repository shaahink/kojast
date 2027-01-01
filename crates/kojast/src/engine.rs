//! The thread that owns the index: takes what comes in, applies it, and publishes the state
//! that questions are answered from. It does the input and output that `live.rs` asks for; the
//! rules about what is newer than what are there. `watch.rs` starts it and everything that
//! sends to it.
//!
//! All other threads only send messages, which arrive in one queue, so batches of the feed
//! are applied in order. Listings of different folders arrive in any order; each has its
//! own point in the feed.
//!
//! Questions do not come here (`questions.rs`). They read the latest snapshot, which is
//! published when nothing waits, and every 20 ms while something does (`snapshot.rs`). Until
//! then their answers say `behind`, because a change is counted before it is sent here.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kojast_core::fault;
use kojast_core::live::{Event, Listing, Live, Look, Work};

use crate::Error;
use crate::Kind;
use crate::feed::{Feed, Held, ROOT_CAN_BE_AWAY, is_spelled_so};
use crate::lister::Listers;
#[cfg(feature = "shadow-mode")]
use crate::pool::Pool;
#[cfg(feature = "shadow-mode")]
use crate::shadow;
use crate::snapshot::{Latest, Snapshot};
use crate::walk::{is_gone, look, not_seen};

pub(crate) enum Message {
    /// A batch from the feed, or why there will be no more.
    Feed(io::Result<Vec<u8>>),
    /// A listing of the folder, or that its lister panicked.
    Listed(PathBuf, u64, Result<Listing, Error>),
    /// News of the root that a question has met, or that the root is gone.
    Root(io::Result<Event>),
    /// The engine is to end: our own input has ended and all of it is answered, or it broke,
    /// or our output, all of which an engine that serves others does not say; or a question
    /// has met a mistake in this program.
    Ended(Result<(), Error>),
    /// Both indexes are to be asked this too. The sender is for what has been compared, if
    /// that was the question. True if the answer is searched for by one thread.
    #[cfg(feature = "shadow-mode")]
    Compare(String, bool, std::sync::mpsc::Sender<Vec<u8>>),
}

/// How long a root that is not watched is left alone before it is asked for again. As the
/// longest pause in `live.rs`: one listing in a second costs next to nothing, and an index
/// that is no longer right should not wait longer than that once it can be put right.
const ROOT_PAUSE: Duration = Duration::from_secs(1);

/// Where the root is.
pub(crate) struct Root {
    /// As answers show it.
    pub shown: PathBuf,
    /// As the disk is read; see `folder_on_disk` in `walk.rs`.
    pub disk: PathBuf,
}

/// How many blocks are packed in one step, for which a change may have to wait: about 10 ms
/// (`docs/decisions.md`, K62).
const PACKED_AT_ONCE: usize = 32;

/// How long changes that were applied may wait to be published while more come in
/// (`docs/decisions.md`, K68).
const PUBLISHING_PAUSE: Duration = Duration::from_millis(20);

/// The root, held open from the first "not found" that needs it until the next publishing. So one
/// opening does for all that is not found in between, as when a whole tree is removed.
#[derive(Default)]
struct Holder {
    held: Option<Held>,
    #[cfg(all(test, target_os = "linux"))]
    openings: usize,
    #[cfg(all(test, target_os = "linux"))]
    at_opening: tests::AtOpening,
}

impl Holder {
    /// An error if the root is not there, is another folder, or cannot be reached.
    fn hold(&mut self, feed: &Feed) -> io::Result<&Held> {
        let held = match self.held.take() {
            Some(held) => held,
            None => {
                #[cfg(all(test, target_os = "linux"))]
                self.at_opening.call(false);
                let held = feed.hold()?;
                #[cfg(all(test, target_os = "linux"))]
                {
                    self.openings += 1;
                    self.at_opening.call(true);
                }
                held
            }
        };
        Ok(self.held.insert(held))
    }

    /// What has the name `path` now. That nothing has it is said only if the root was there: what
    /// is looked for while it is away has failed, and rule 7 of `live.rs` does the rest.
    fn look_for(&mut self, feed: &Feed, root: &Path, path: &Path) -> Look {
        if self.held.is_none() {
            let seen = look_at(&root.join(path));
            if seen != Look::Nothing || !ROOT_CAN_BE_AWAY {
                return seen;
            }
        }
        match self.hold(feed) {
            Ok(held) => look_at(&held.at(path)),
            Err(e) => Look::Failed(e.to_string()),
        }
    }
}

pub(crate) struct Watcher {
    root: Root,
    feed: Feed,
    holder: Holder,
    pub live: Live,
    listers: Listers,
    latest: Arc<Latest>,
    /// How many of the changes counted in `latest` are applied and not published yet.
    applied: usize,
    published_at: Instant,
    /// When the first scan began, by both clocks, and how long it took, in milliseconds, once
    /// a state with everything listed was published. For `status`.
    scan: (Option<i64>, Instant, Option<u64>),
    /// Since when the root is left alone, or when it was last asked for since then.
    root_alone_since: Option<Instant>,
    /// For what is asked of both indexes.
    #[cfg(feature = "shadow-mode")]
    searchers: Pool,
    #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
    fault: every_fiftieth::Fault,
}

/// No question is answered from an index that nobody keeps true any more.
impl Drop for Watcher {
    fn drop(&mut self) {
        self.latest.end();
    }
}

impl Watcher {
    /// Of a root that `feed` watches already, with nothing listed yet. Questions are
    /// answered from what it publishes in `latest`.
    pub fn new(
        root: Root,
        feed: Feed,
        listers: Listers,
        latest: Arc<Latest>,
    ) -> Result<Self, Error> {
        #[cfg(not(feature = "shadow-mode"))]
        let live = Live::new();
        #[cfg(feature = "shadow-mode")]
        let live = shadow::live()?;
        // Dropped: a clock that is set before 1970. Then `status` names no time.
        let began = SystemTime::now().duration_since(UNIX_EPOCH).ok();
        // Dropped: seconds beyond what the number holds, with the same end.
        let began = began.and_then(|began| i64::try_from(began.as_secs()).ok());
        Ok(Watcher {
            root,
            feed,
            holder: Holder::default(),
            live,
            listers,
            latest,
            applied: 0,
            published_at: Instant::now(),
            scan: (began, Instant::now(), None),
            root_alone_since: None,
            #[cfg(feature = "shadow-mode")]
            searchers: Pool::new(crate::lister::usual_count())?,
            #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
            fault: every_fiftieth::Fault::new(),
        })
    }

    /// Until an error, or until our own input has ended.
    pub fn serve(&mut self, messages: &Receiver<Message>) -> Result<(), Error> {
        self.do_work()?;
        let mut goes_on = true;
        loop {
            self.ask_for_root()?;
            let message = match messages.try_recv() {
                Ok(message) => Some(message),
                Err(TryRecvError::Disconnected) => return Err(all_ended()),
                // Whoever ended it has sent the reason before that.
                Err(TryRecvError::Empty) if !goes_on => {
                    return Err(Error::Worker("a lock was left broken".into()));
                }
                Err(TryRecvError::Empty) => {
                    // Only now, so whatever comes waits for one step at the most, and an engine
                    // that has much to do does not look at every block each time (K124).
                    let is_packing = self.live.pack_some(PACKED_AT_ONCE)?;
                    goes_on = self.publish()?;
                    match is_packing || !goes_on {
                        true => None,
                        false => self.wait(messages)?,
                    }
                }
            };
            match message {
                None => {}
                Some(Message::Feed(batch)) => {
                    if batch.is_err() {
                        self.check_root()?; // Says it better if the root is gone.
                    }
                    self.apply(&batch.map_err(|e| self.broken("read the changes of", e))?)?;
                    self.applied += 1;
                }
                Some(Message::Listed(folder, point, listing)) => {
                    self.listed(&folder, point, listing?)?;
                }
                Some(Message::Root(news)) => self.news_of_root(news)?,
                Some(Message::Ended(how)) => return how,
                #[cfg(feature = "shadow-mode")]
                Some(Message::Compare(line, by_one, reply)) => {
                    let searchers = (!by_one).then_some(&self.searchers);
                    shadow::ask_both(&self.live, &line, searchers, &reply);
                }
            }
            // In a check the owner is hardly ever idle, so it packs after each turn too. No
            // state is published before it was compared.
            #[cfg(feature = "shadow-mode")]
            self.live
                .pack_some(PACKED_AT_ONCE)
                .map_err(Error::from)
                .and_then(|_| shadow::agreed(&self.live))?;
            if self.live.root_is_gone {
                let gone = io::Error::from(io::ErrorKind::NotFound);
                return Err(self.broken("keep watching", gone));
            }
            if self.published_at.elapsed() >= PUBLISHING_PAUSE {
                goes_on = self.publish()?;
            }
        }
    }

    /// The next message; nothing if it is time to ask for the root again.
    fn wait(&self, messages: &Receiver<Message>) -> Result<Option<Message>, Error> {
        let received = match self.root_alone_since {
            None => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(_) => messages.recv_timeout(ROOT_PAUSE),
        };
        match received {
            Ok(message) => Ok(Some(message)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(all_ended()),
        }
    }

    /// Lets questions see the index as it is now. False if the engine is to end, for a reason
    /// that is among the messages.
    fn publish(&mut self) -> Result<bool, Error> {
        // What the feed finds only now can be missing in a state that nothing is awaited for.
        while self.live.waiting() == 0 {
            let events = self.feed.look_again();
            if events.as_ref().is_ok_and(Vec::is_empty) {
                break;
            }
            self.apply_all(events)?;
            #[cfg(feature = "shadow-mode")]
            shadow::agreed(&self.live)?;
        }
        self.holder.held = None;
        let applied = std::mem::take(&mut self.applied);
        let mut snapshot = Snapshot::of(&self.live);
        if self.live.scanned && self.scan.2.is_none() {
            let took = self.scan.1.elapsed().as_millis();
            self.scan.2 = Some(u64::try_from(took).unwrap_or(u64::MAX));
        }
        snapshot.scan = (self.scan.0, self.scan.2);
        let goes_on = self.latest.publish(snapshot, applied);
        self.published_at = Instant::now();
        if !goes_on {
            self.check_root()?; // If that is why, not many messages later.
        }
        Ok(goes_on)
    }

    /// Applies one batch, record by record: watching or forgetting a folder because
    /// of one event decides what the next record means. An empty batch means something
    /// too, see `feed.rs`.
    fn apply(&mut self, mut batch: &[u8]) -> Result<(), Error> {
        loop {
            let live = &self.live;
            let events = self
                .feed
                .next_events(&mut batch, &|path| live.is_settled(path));
            self.apply_all(events)?;
            if batch.is_empty() {
                return Ok(());
            }
        }
    }

    fn apply_all(&mut self, events: io::Result<Vec<Event>>) -> Result<(), Error> {
        for event in events.map_err(|e| self.broken("understand the changes of", e))? {
            #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
            if self.fault.ignores(&event) {
                continue;
            }
            // Another folder may have its path by now.
            let is_about_root = matches!(&event, Event::Name(path, _) if path == Path::new(""));
            self.apply_one(event)?;
            if is_about_root {
                self.check_root()?; // Before its path is watched and listed again.
            }
            self.do_work()?;
        }
        Ok(())
    }

    fn apply_one(&mut self, event: Event) -> Result<(), Error> {
        let (holder, feed, disk) = (&mut self.holder, &self.feed, &self.root.disk);
        let applied = self
            .live
            .apply(event, |path| holder.look_for(feed, disk, path));
        Ok(applied?)
    }

    fn listed(&mut self, folder: &Path, point: u64, listing: Listing) -> Result<(), Error> {
        self.listers.taken()?;
        // The look that followed news of the root may be the one that failed.
        if folder == Path::new("") && self.latest.last_look_failed() {
            self.check_root()?;
        }
        if fault::WATCHED_LAST {
            self.watch(folder);
        }
        let listing = match listing {
            Listing::Gone if ROOT_CAN_BE_AWAY => self.not_found(folder),
            listing => listing,
        };
        self.live.listed(folder, point, listing)?;
        self.do_work()
    }

    /// What it means that `folder` was not found when it was to be listed. If it is there, the root
    /// was away, or it was made anew. It is listed again then, as after any passing error.
    fn not_found(&mut self, folder: &Path) -> Listing {
        let seen = match self.holder.hold(&self.feed) {
            Ok(held) => look(&held.at(folder)),
            Err(e) => Look::Failed(e.to_string()),
        };
        match seen {
            Look::Entry(entry) if entry.kind == Kind::Folder => {
                Listing::Failed("it was not found for a moment".into())
            }
            Look::Nothing | Look::Entry(_) => Listing::Gone,
            Look::Unreadable(why) | Look::Failed(why) => Listing::Failed(why),
        }
    }

    /// Rule 7 of `live.rs`: if something has failed, the cause may be above the root. If a look at
    /// it succeeds now, that has passed, and what failed is asked for again. If not, the next look
    /// that succeeds has all asked for that is named, whoever makes it.
    fn look_above(&mut self) -> Result<(), Error> {
        if !self.live.has_doubt() || self.latest.last_look_failed() {
            return Ok(());
        }
        if let Some(news) = self.latest.look_at_root(|news| news) {
            self.take_news(news)?;
        }
        // If another thread has looked since, its look came after the failure too.
        if !self.latest.last_look_failed() {
            self.live.root_is_seen();
        }
        Ok(())
    }

    fn watch(&mut self, folder: &Path) {
        let mut tried = self.try_watch(folder);
        if ROOT_CAN_BE_AWAY && tried.as_ref().is_err_and(is_gone) {
            tried = match self.holder.hold(&self.feed) {
                Ok(held) => match self.feed.watch_in(held, folder) {
                    Err(e) if is_gone(&e) => return, // It is the folder that is gone.
                    tried => tried,
                },
                Err(e) => Err(e),
            };
        }
        if let Err(e) = tried {
            self.not_watched(folder, &e);
        }
    }

    /// One that is closed by now is not named. A full table says nothing of the folder, and with few
    /// watches all the tree would be listed twice for it. Nor does it pass that the file system of
    /// a folder does not report every change.
    fn not_watched(&mut self, folder: &Path, error: &io::Error) {
        let is_named = self.live.not_watched(folder, error.to_string());
        let stands = [io::ErrorKind::StorageFull, io::ErrorKind::Unsupported];
        if is_named && !stands.contains(&error.kind()) {
            self.live.watch_has_failed(folder);
        }
    }

    fn try_watch(&mut self, folder: &Path) -> io::Result<()> {
        #[cfg(test)]
        tests::fail_on_purpose(&self.root.disk, folder)?;
        self.feed.watch(folder)
    }

    /// Asks for news of the root that the feed does not deliver. An error if it is gone.
    fn check_root(&mut self) -> Result<(), Error> {
        match self.latest.look_at_root(|news| news) {
            Some(news) => self.news_of_root(news),
            None => Ok(()),
        }
    }

    /// Of a look by this thread or another. It was counted.
    fn news_of_root(&mut self, news: io::Result<Event>) -> Result<(), Error> {
        self.take_news(news)?;
        self.do_work()
    }

    fn take_news(&mut self, news: io::Result<Event>) -> Result<(), Error> {
        let event = news.map_err(|e| self.broken("keep watching", e))?;
        self.apply_one(event)?;
        self.applied += 1;
        Ok(())
    }

    /// While the root is not watched: has it read again when [`ROOT_PAUSE`] has passed. Asked
    /// at every turn, so neither silence nor many messages can keep it from being done.
    fn ask_for_root(&mut self) -> Result<(), Error> {
        if !self.live.root_is_left_alone() {
            self.root_alone_since = None;
            return Ok(());
        }
        let now = Instant::now();
        let since = self.root_alone_since.get_or_insert(now);
        if now.duration_since(*since) < ROOT_PAUSE {
            return Ok(());
        }
        *since = now;
        // Names in it may have changed unseen, so once it is watched, all of it is read in
        // depth. That is too much for each second, so the watch is tried by itself first.
        let root = Path::new("");
        if self.live.root_is_open()
            && let Err(e) = self.try_watch(root)
        {
            let why = e.to_string();
            // Watched, as far as that goes there, and named for something else: that has passed.
            let is_back = e.kind() == io::ErrorKind::Unsupported
                && self.live.unwatched.get(root) != Some(&why);
            if !is_back {
                self.live.not_watched(root, why); // So that the next try can tell.
                return Ok(());
            }
        }
        self.live.ask_for_root();
        self.do_work()
    }

    fn do_work(&mut self) -> Result<(), Error> {
        loop {
            self.look_above()?;
            let Some(work) = self.live.next_work() else {
                return Ok(());
            };
            match work {
                Work::Forget(folder) => {
                    let forgotten = self.feed.forget(&folder);
                    forgotten.map_err(|e| Error::io("stop watching", &folder, e))?;
                }
                Work::List(folder, point) => {
                    // Rule 3 of `live.rs`: first watch, then list.
                    if !fault::WATCHED_LAST {
                        self.watch(&folder);
                    }
                    self.listers.ask(folder, point)?;
                }
                Work::ListLater(folder, point, pause) => {
                    self.watch(&folder);
                    self.listers.ask_later(folder, point, pause)?;
                }
            }
        }
    }

    fn broken(&self, doing: &'static str, error: io::Error) -> Error {
        Error::io(doing, &self.root.shown, error)
    }
}

fn all_ended() -> Error {
    Error::Worker("all of them ended".into())
}

/// What has the name `path` now. An event can give a name that is no longer the right
/// one and still leads to something; a listing cannot.
fn look_at(path: &Path) -> Look {
    match is_spelled_so(path) {
        Ok(true) => look(path),
        Ok(false) => Look::Nothing,
        Err(e) if is_gone(&e) => Look::Nothing,
        Err(e) => not_seen(&e),
    }
}

/// The deliberate fault described in `Cargo.toml`. Placed after the feed, so that it
/// is the same on every system.
#[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
mod every_fiftieth {
    use kojast_core::live::Event;

    const _: () = assert!(
        option_env!("KOJAST_ALLOW_DELIBERATE_FAULT").is_some(),
        "this feature breaks Kojast on purpose; see crates/kojast/Cargo.toml"
    );

    pub struct Fault {
        events: u64,
    }

    impl Fault {
        pub fn new() -> Self {
            eprintln!("kojast: BUILT WITH A DELIBERATE FAULT: every fiftieth event is ignored");
            Fault { events: 0 }
        }

        pub fn ignores(&mut self, event: &Event) -> bool {
            self.events += 1;
            let ignored = self.events % 50 == 0;
            let what = if ignored { "IGNORED" } else { "applied" };
            eprintln!("kojast: {what} event {}: {event:?}", self.events);
            ignored
        }
    }
}

/// What answers admit. The states are made by hand, step by step, so each is certain.
#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::ffi::OsString;
    use std::fs;
    use std::io::ErrorKind;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
    #[cfg(any(target_os = "linux", windows))]
    use std::sync::mpsc::Receiver;
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use kojast_core::live::{Change, Event, Listing, Live, Look, Work};
    use kojast_core::{Caller, Stop, Wanted};
    use serde_json::{Value, json};

    use super::{Feed, Latest, Listers, Message, Root, Snapshot, Watcher};
    use crate::answer::search_trusting;
    use crate::feed::Place;
    use crate::lister::usual_count;
    use crate::protocol::{PROTOCOL, Refusal, Taken, Trust, hello, to_line};
    use crate::questions::Questions;
    use crate::threads::start;
    use crate::{Answer, Entry, Hints, Index, Kind, Query, Reply, SavedIndex, Sort, View, search};

    type TestResult = Result<(), Box<dyn Error>>;

    /// The folders, as the disk is read, that cannot be watched, and how many more times.
    static NOT_WATCHED: Mutex<Vec<(PathBuf, usize)>> = Mutex::new(Vec::new());

    /// An error if `folder` is one of them. No system can be made to give one for a root that
    /// can be listed and that the test can put right again.
    pub fn fail_on_purpose(root: &Path, folder: &Path) -> std::io::Result<()> {
        let folder = root.join(folder);
        if let Ok(mut not_watched) = NOT_WATCHED.lock()
            && let Some((_, times)) = not_watched.iter_mut().find(|(of, _)| *of == folder)
            && *times > 0
        {
            *times -= 1;
            return Err(std::io::Error::other("on purpose"));
        }
        Ok(())
    }

    fn let_watches_fail(folder: &Path, times: usize) {
        if let Ok(mut not_watched) = NOT_WATCHED.lock() {
            not_watched.push((folder.to_path_buf(), times));
        }
    }

    /// The roots, as the disk is read, of the engines whose look at the root fails now, with an
    /// error that says nothing about it. On Linux a folder above the root that is shut gives one, see
    /// `what_changed_while_the_folder_above_the_root_was_shut_is_not_lost`. Here each step is held.
    static LOOK_FAILS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

    fn may_look(root: &Path) -> std::io::Result<()> {
        let failing = LOOK_FAILS.lock();
        match failing.is_ok_and(|failing| failing.iter().any(|one| one == root)) {
            true => Err(std::io::Error::other("on purpose")),
            false => Ok(()),
        }
    }

    fn let_looks_fail(root: &Path, fail: bool) {
        if let Ok(mut failing) = LOOK_FAILS.lock() {
            failing.retain(|one| one != root);
            failing.extend(fail.then(|| root.to_path_buf()));
        }
    }

    fn seen(kind: Kind) -> Look {
        Look::Entry(Entry {
            kind,
            size: None,
            modified: 0,
        })
    }

    /// Gives the listing of the folder that is next to be listed, which must be `folder`.
    fn list(live: &mut Live, folder: &str, listing: Listing) -> TestResult {
        let next = std::iter::from_fn(|| live.next_work()).find_map(|work| match work {
            Work::List(folder, point) => Some((folder, point)),
            _ => None,
        });
        let (path, point) = next.ok_or("nothing is to be listed")?;
        assert_eq!(path, PathBuf::from(folder));
        live.listed(&path, point, listing)?;
        Ok(())
    }

    fn answer_of<'a>(
        live: &'a Live,
        trust: Trust<Taken>,
        query: &Query,
    ) -> Result<Answer<'a>, String> {
        let wanted = Wanted::new(query).map_err(|e| e.to_string())?;
        let go_on: Stop = Arc::new(|| false);
        let found = search_trusting(live.index(), trust, query, &wanted, &Caller, &go_on);
        found.map_err(|e| e.to_string())
    }

    /// The root holds the file `a` and these folders, which are not listed yet.
    fn root_listed(folders: &[&str]) -> Result<Live, Box<dyn Error>> {
        let mut live = Live::new();
        let mut names = vec![("a".into(), seen(Kind::File))];
        names.extend(folders.iter().map(|f| (f.into(), seen(Kind::Folder))));
        list(&mut live, "", Listing::Names(names))?;
        Ok(live)
    }

    /// Searches with `unapplied` batches waiting, and checks what the answer says of
    /// itself. The `status` line must say the same.
    #[track_caller]
    fn assert_says(
        (live, unapplied, query): (&Live, usize, &str),
        state: &str,
        reasons: &[&str],
        found: usize,
    ) -> Result<Value, Box<dyn Error>> {
        let query = Query {
            text: query,
            sort: Sort::Path,
            limit: 0,
            view: View::All,
            problems: 10,
        };
        // It began at 1, and it is 9 now. The changes that wait have come in between.
        let time = Arc::new(AtomicI64::new(1));
        let clock = Arc::clone(&time);
        let clock = move || clock.load(Ordering::SeqCst);
        let latest = Latest::new(Snapshot::of(live), clock, || Ok(None));
        (0..unapplied).for_each(|_| latest.raise());
        time.store(9, Ordering::SeqCst);
        let reading = latest.read().ok_or("it is over")?;
        let taken = Taken::at(Path::new("r"), reading.taken_at, reading.now);
        let snapshot = &reading.snapshot;
        let trust = snapshot.trust(reading.unapplied, query.problems, taken);
        let answer = answer_of(live, trust, &query)?;
        let answer = serde_json::to_value(answer)?;
        let is_complete = reasons.is_empty();
        let expected = if is_complete { "complete" } else { "partial" };
        assert_eq!(answer["status"], expected, "{answer}");
        assert_eq!(answer["state"], state, "{answer}");
        assert_eq!(answer["reasons"], json!(reasons), "{answer}");
        assert_eq!(answer["results"].as_array().map(Vec::len), Some(found));
        let status = serde_json::to_value(snapshot.report(unapplied, 10))?;
        for field in [
            "status",
            "state",
            "reasons",
            "pending",
            "unwatched_folders",
            "refused_folders",
            "failed_entries",
        ] {
            assert!(answer.get(field).is_some(), "no {field}");
            assert_eq!(answer.get(field), status.get(field), "{field}");
        }
        Ok(answer)
    }

    #[test]
    fn a_search_during_the_first_scan_is_partial_whatever_it_finds() -> TestResult {
        let nothing_listed = Live::new();
        assert_says((&nothing_listed, 0, ""), "scanning", &["scanning"], 0)?;

        let live = root_listed(&["d"])?;
        for (query, found) in [("a", 1), ("in d", 0)] {
            let answer = assert_says((&live, 0, query), "scanning", &["scanning"], found)?;
            assert_eq!(answer["pending"], 1);
            assert_eq!(
                answer["unwatched_folders"],
                json!({"count": 0, "first": []})
            );
            assert_eq!(answer["taken_at"], 1, "as old as the scan");
        }
        Ok(())
    }

    #[test]
    fn a_search_of_a_live_index_with_no_problem_is_complete() -> TestResult {
        let mut live = root_listed(&["d"])?;
        list(&mut live, "d", Listing::Names(Vec::new()))?;
        for (query, found) in [("a", 1), ("in d", 0)] {
            let answer = assert_says((&live, 0, query), "live", &[], found)?;
            assert_eq!(answer["pending"], 0);
            assert_eq!(answer["taken_at"], 9);
        }
        Ok(())
    }

    #[test]
    fn a_search_with_changes_still_to_apply_is_behind() -> TestResult {
        let mut live = root_listed(&[])?;
        let answer = assert_says((&live, 2, "a"), "behind", &["behind"], 1)?;
        assert_eq!(answer["pending"], 2);
        live.apply(Event::Lost, |_| Look::Nothing)?;
        assert_says((&live, 0, "a"), "behind", &["behind"], 1)?;
        Ok(())
    }

    #[test]
    fn a_search_while_a_folder_is_unwatched_is_degraded_and_names_it() -> TestResult {
        let mut live = root_listed(&["d"])?;
        live.not_watched(Path::new("d"), "no more watches".into());
        list(&mut live, "d", Listing::Names(Vec::new()))?;
        for (query, found) in [("a", 1), ("in d", 0)] {
            let answer = assert_says((&live, 0, query), "degraded", &["degraded"], found)?;
            let first = json!([{"path": "d", "error": "no more watches"}]);
            let unwatched = json!({"count": 1, "first": first});
            assert_eq!(answer["unwatched_folders"], unwatched);
        }
        Ok(())
    }

    #[test]
    fn a_refused_folder_and_an_unreadable_entry_are_reasons_of_their_own() -> TestResult {
        let mut live = root_listed(&["d"])?;
        list(&mut live, "d", Listing::Refused("no".into()))?;
        assert_says((&live, 0, "a"), "live", &["denied"], 1)?;

        let mut live = Live::new();
        let unreadable = Look::Unreadable("no".into());
        list(
            &mut live,
            "",
            Listing::Names(vec![("a".into(), unreadable)]),
        )?;
        assert_says((&live, 0, "a"), "live", &["failed"], 0)?;
        Ok(())
    }

    #[test]
    fn every_reason_that_applies_is_given() -> TestResult {
        let mut live = root_listed(&["refused", "unseen"])?;
        list(&mut live, "refused", Listing::Refused("no".into()))?;
        live.not_watched(Path::new("unseen"), "no".into());
        live.failed.insert("b".into(), "no".into());
        let reasons = ["scanning", "degraded", "denied", "failed"];
        assert_says((&live, 3, "a"), "scanning", &reasons, 1)?;

        list(&mut live, "unseen", Listing::Names(Vec::new()))?;
        let reasons = ["behind", "degraded", "denied", "failed"];
        assert_says((&live, 3, "a"), "behind", &reasons, 1)?;
        let reasons = ["degraded", "denied", "failed"];
        assert_says((&live, 0, "a"), "degraded", &reasons, 1)?;
        Ok(())
    }

    /// Rule 3 of `live.rs`, on the real disk: a file made after its folder was listed and
    /// before that listing is applied. The listing is held in hand meanwhile, so the event
    /// is the only one that knows the file, and it comes only if the folder was watched
    /// before it was listed. On Windows the whole root is watched at once.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_file_made_between_a_listing_and_its_use_is_found() -> TestResult {
        let limit = Duration::from_secs(30);
        let name = format!("kojast-rule-3-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(folder.join("d"))?;
        let disk = fs::canonicalize(&folder)?;
        let (mut feed, mut reader, place) = Feed::open(&disk)?;
        let (send, batches) = channel();
        start(move || while send.send(reader.next()).is_ok() {})?;
        let (send, listed) = channel();
        let listers = Listers::start(1, &disk, move |folder, point, listing| {
            send.send((folder, point, listing)).is_ok()
        })?;
        feed.watch(Path::new(""))?;
        let root = Root {
            shown: folder.clone(),
            disk: disk.clone(),
        };
        let (mut watcher, _) = watcher_of(root, feed, listers, place, channel().0)?;
        watcher.do_work()?;
        let (root, point, listing) = listed.recv_timeout(limit)?;
        watcher.listed(&root, point, listing?)?;

        let (d, point, listing) = listed.recv_timeout(limit)?;
        assert_eq!(d, Path::new("d"));
        fs::write(disk.join("d").join("new"), "x")?;
        watcher.listed(&d, point, listing?)?;
        // It comes after every earlier change.
        fs::write(disk.join(".kojast-sync-1"), "")?;
        while watcher.live.marker.is_none() {
            watcher.apply(&batches.recv_timeout(limit)??)?;
        }
        let is_found = watcher
            .live
            .index()
            .rows()
            .any(|row| row.path == d.join("new"));
        fs::remove_dir_all(&folder)?;
        assert!(is_found, "{} entries", watcher.live.index().len());
        Ok(())
    }

    /// R16 of phase three. Its folder would otherwise wait for ever, and nothing would say
    /// why. The second lister shows that the others do not cover it up.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_lister_that_panics_ends_the_engine_and_names_the_folder() -> TestResult {
        let name = format!("kojast-panic-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(folder.join("bad one"))?;
        fs::create_dir_all(folder.join("good"))?;
        let disk = fs::canonicalize(&folder)?;
        let (mut feed, mut reader, place) = Feed::open(&disk)?;
        start(move || while reader.next().is_ok() {})?;
        feed.watch(Path::new(""))?;
        let (post, messages) = channel();
        let list_post = post.clone();
        let list = |path: &Path| {
            assert!(!path.ends_with("bad one"), "on purpose");
            crate::lister::list(path)
        };
        let hand_over = move |folder, point, listing| {
            let listed = Message::Listed(folder, point, listing);
            list_post.send(listed).is_ok()
        };
        let listers = Listers::start_with(2, &disk, list, hand_over)?;
        let root = Root {
            shown: folder.clone(),
            disk,
        };
        // It has a sender, so nobody being left to send is not why it ended.
        let (mut watcher, _) = watcher_of(root, feed, listers, place, post)?;
        let (send, ended) = channel();
        start(move || drop(send.send(watcher.serve(&messages).map_err(|e| e.to_string()))))?;
        let ended = ended.recv_timeout(Duration::from_secs(30));
        fs::remove_dir_all(&folder)?;
        let error = ended.map_err(|e| format!("the engine goes on: {e}"))?.err();
        let error = error.ok_or("no error")?;
        assert!(
            error.contains("bad one") && error.contains("on purpose"),
            "{error}"
        );
        Ok(())
    }

    /// A name that is not one name on this system has no place in the index (K74). A disk that
    /// another system wrote can hold one, so it is named as failed and the rest is indexed. K88:
    /// one that is longer than a block still ends the engine.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn an_entry_that_has_no_place_in_the_index_ends_the_engine() -> TestResult {
        let odd = ["a:b", r"a\b", "file:stream", "a/b", ".."];
        let names = odd.map(|name| (OsString::from(name), seen(Kind::File)));
        // Only the root of this engine holds a `d`. Nothing in `c:x` may be asked for.
        let list = move |path: &Path| match path.join("d").is_dir() {
            true => {
                let folders = ["c:x", "d"].map(|name| (OsString::from(name), seen(Kind::Folder)));
                Listing::Names([&names[..], &folders].concat())
            }
            false => Listing::Names(Vec::new()),
        };
        let (folder, questions) = engine_without_events("kojast-odd-name", list, |_, _| {})?;
        let answer = wait_for(&questions, "live");
        fs::remove_dir_all(&folder)?;
        let answer = answer?;
        // On Linux the others are names like any other.
        let failed = match cfg!(windows) {
            true => &["a:b", r"a\b", "file:stream", "a/b", "..", "c:x"][..],
            false => &["a/b", ".."],
        };
        assert_eq!(answer["status"], "partial", "{answer}");
        assert_eq!(answer["entries"], json!(7 - failed.len()), "{answer}");
        let problems = &answer["failed_entries"];
        assert_eq!(problems["count"], json!(failed.len()), "{answer}");
        for name in failed {
            let says = |problem: &Value| {
                let why = problem["error"].as_str();
                why.is_some_and(|why| why.contains(&format!("{name:?}")))
            };
            let first = problems["first"].as_array().ok_or("no list")?;
            assert!(first.iter().any(says), "{name}: {answer}");
        }

        let name = OsString::from("x".repeat(60_001));
        let list = move |_: &Path| Listing::Names(vec![(name.clone(), seen(Kind::File))]);
        let (folder, _, ended) = engine_until_it_ends("kojast-misfit", list, |_, _| {})?;
        let ended = ended.recv_timeout(Duration::from_secs(10));
        fs::remove_dir_all(&folder)?;
        let error = ended.map_err(|e| format!("the engine goes on: {e}"))?.err();
        let error = error.ok_or("no error")?;
        assert!(error.contains("too long"), "{:.200}", error);
        Ok(())
    }

    /// An engine that is not started, and what answers from it and posts to `owner`.
    #[cfg(any(target_os = "linux", windows))]
    fn watcher_of(
        root: Root,
        feed: Feed,
        listers: Listers,
        mut place: Place,
        owner: Sender<Message>,
    ) -> Result<(Watcher, Questions), crate::Error> {
        let first = Snapshot::of(&Live::new());
        let disk = root.disk.clone();
        let look = move || may_look(&disk).and_then(|()| place.look());
        let latest = Arc::new(Latest::new(first, || 0, look));
        let known = Arc::clone(&latest);
        let questions = Questions::new(&root.shown, known, usual_count(), String::new(), owner)?;
        Ok((Watcher::new(root, feed, listers, latest)?, questions))
    }

    #[cfg(any(target_os = "linux", windows))]
    fn engine_without_events(
        name: &str,
        list: impl Fn(&Path) -> Listing + Clone + Send + 'static,
        prepare: impl FnOnce(&mut Watcher, &mut Questions),
    ) -> Result<(PathBuf, Arc<Questions>), Box<dyn Error>> {
        let (folder, questions, _) = engine_until_it_ends(name, list, prepare)?;
        Ok((folder, questions))
    }

    /// How an engine ended.
    type How = Result<(), String>;

    type Started = (PathBuf, Arc<Questions>, Receiver<How>);

    /// An engine over a new folder that holds the folder `d`, and how it ends. No event
    /// reaches it. `prepare` is called before it starts.
    #[cfg(any(target_os = "linux", windows))]
    fn engine_until_it_ends(
        name: &str,
        list: impl Fn(&Path) -> Listing + Clone + Send + 'static,
        prepare: impl FnOnce(&mut Watcher, &mut Questions),
    ) -> Result<Started, Box<dyn Error>> {
        let folder = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        fs::create_dir_all(folder.join("d"))?;
        let disk = fs::canonicalize(&folder)?;
        let (mut feed, mut reader, place) = Feed::open(&disk)?;
        start(move || while reader.next().is_ok() {})?;
        feed.watch(Path::new(""))?;
        let (post, messages) = channel();
        let list_post = post.clone();
        let hand_over = move |folder, point, listing| {
            let listed = Message::Listed(folder, point, listing);
            list_post.send(listed).is_ok()
        };
        let listers = Listers::start_with(1, &disk, list, hand_over)?;
        let root = Root {
            shown: folder.clone(),
            disk,
        };
        let (mut watcher, mut questions) = watcher_of(root, feed, listers, place, post)?;
        prepare(&mut watcher, &mut questions);
        let (send, ended) = channel();
        start(move || drop(send.send(watcher.serve(&messages).map_err(|e| e.to_string()))))?;
        Ok((folder, Arc::new(questions), ended))
    }

    /// K69. The answer says so and has no rows, and the next question is answered.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_search_that_takes_too_long_is_an_error_line_and_the_engine_goes_on() -> TestResult {
        let prepare =
            |_: &mut Watcher, questions: &mut Questions| questions.patience = Duration::ZERO;
        let list = crate::lister::list;
        let (folder, questions) = engine_without_events("kojast-slow-search", list, prepare)?;
        let live = wait_for(&questions, "live");
        let mut answers = [r#"{"search":"d"}"#, r#"{"search":"","view":"tidy"}"#]
            .map(|line| questions.answer(line, usize::MAX));
        let after = wait_for(&questions, "live");
        fs::remove_dir_all(&folder)?;
        live?;
        for answer in answers.iter_mut() {
            let answer = String::from_utf8(answer.take().ok_or("the engine ended")?)?;
            let expected = r#"{"error":"the search was stopped after 0 seconds"}"#;
            assert_eq!(answer, format!("{expected}\n"));
        }
        assert_eq!(after?["entries"], 1);
        Ok(())
    }

    /// A question is held after it has read the state, while `d` waits to be listed. Then `d`
    /// is listed, and another question must see that it was.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_question_that_is_held_does_not_hold_up_the_changes() -> TestResult {
        let limit = Duration::from_secs(30);
        let (list_d, may_list) = channel::<()>();
        let may_list = Mutex::new(may_list);
        let may_list = Arc::new(may_list);
        let list = move |path: &Path| {
            if path.ends_with("d") {
                drop(may_list.lock().map(|may| may.recv_timeout(limit))); // Or in the end.
            }
            crate::lister::list(path)
        };
        let ((held, is_held), (go_on, may_go_on)) = (channel(), channel::<()>());
        let may_go_on = Mutex::new(may_go_on);
        let prepare = |_: &mut Watcher, questions: &mut Questions| {
            questions.amid_question.set(move || {
                let _ = held.send(()); // The test may have ended.
                drop(may_go_on.lock().map(|may| may.recv_timeout(2 * limit)));
            });
        };
        let (folder, questions) = engine_without_events("kojast-held-question", list, prepare)?;
        let (send, answers) = channel();
        let (asking, waiting) = (Arc::clone(&questions), send.clone());
        start(move || {
            let answer = asking.answer(r#"{"search":"","problems":1}"#, usize::MAX);
            drop(send.send(answer.ok_or_else(|| "the engine ended".to_string())));
        })?;
        is_held.recv_timeout(limit)?;
        list_d.send(())?;
        start(move || {
            let settled = wait_for(&questions, "live").map_err(|e| e.to_string());
            drop(waiting.send(settled.map(|status| status.to_string().into_bytes())));
        })?;
        let settled = answers.recv_timeout(limit);
        go_on.send(())?;
        let held = answers.recv_timeout(limit);
        fs::remove_dir_all(&folder)?;
        settled.map_err(|_| "the held question holds up the engine")??;
        let held = json_of(Some(held??))?;
        assert_eq!(held["state"], "scanning", "as it was when it was asked");
        Ok(())
    }

    fn json_of(answer: Option<Vec<u8>>) -> Result<Value, Box<dyn Error>> {
        Ok(serde_json::from_slice(&answer.ok_or("no answer")?)?)
    }

    /// What this task must never break: a file is made on the real disk, and from the moment
    /// that its batch is known no answer is `complete` before the file is in it. The owner is
    /// this thread, so each step is held for as long as it is looked at.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_change_that_is_known_and_not_published_makes_every_answer_behind() -> TestResult {
        let limit = Duration::from_secs(30);
        let folder = std::env::temp_dir().join(format!("kojast-known-{}", std::process::id()));
        fs::create_dir_all(&folder)?;
        let disk = fs::canonicalize(&folder)?;
        let (mut feed, mut reader, mut place) = Feed::open(&disk)?;
        let (send, listed) = channel();
        let listers = Listers::start(1, &disk, move |folder, point, listing| {
            send.send((folder, point, listing)).is_ok()
        })?;
        let (send, batches) = channel();
        let root = Root {
            shown: folder.clone(),
            disk: disk.clone(),
        };
        let first = Snapshot::of(&Live::new());
        let latest = Arc::new(Latest::new(first, || 0, move || place.look()));
        let known = Arc::clone(&latest);
        start(move || {
            crate::watch::read_feed(|| reader.next(), None::<fs::File>, &known, &send);
        })?;
        feed.watch(Path::new(""))?;
        let asks = Arc::clone(&latest);
        let questions = Questions::new(&folder, asks, 2, String::new(), channel().0)?;
        let mut watcher = Watcher::new(root, feed, listers, latest)?;
        let says = || -> Result<(String, String, u64, u64), Box<dyn Error>> {
            // The system can give one more batch between two questions. Only this thread takes
            // any off the count, so if it is the same before and after, it was so all the time.
            let status = || json_of(questions.answer("status", usize::MAX));
            let too_late = Instant::now() + limit;
            let mut before = status()?;
            let (answer, status) = loop {
                let answer = json_of(questions.answer("search new", usize::MAX))?;
                let after = status()?;
                if before["pending"] == after["pending"] {
                    break (answer, after);
                }
                if Instant::now() > too_late {
                    return Err("a_change_that_is_known: batches come without end".into());
                }
                before = after;
            };
            assert_eq!(answer["state"], status["state"]);
            assert_eq!(answer["pending"], status["pending"]);
            let text = |name: &str| answer[name].as_str().unwrap_or("").to_string();
            let number = |name: &str| answer[name].as_u64().unwrap_or(u64::MAX);
            Ok((
                text("status"),
                text("state"),
                number("pending"),
                number("total"),
            ))
        };
        let expect = |status: &str, state: &str, pending, total| {
            (status.to_string(), state.to_string(), pending, total)
        };

        watcher.do_work()?;
        let (path, point, listing) = listed.recv_timeout(limit)?;
        watcher.listed(&path, point, listing?)?;
        assert_eq!(says()?, expect("partial", "scanning", 1, 0));
        assert!(watcher.publish()?);
        assert_eq!(says()?, expect("complete", "live", 0, 0));

        fs::write(disk.join("new"), "")?;
        let mut waiting = Vec::new();
        // One batch at the least; the system may give more, and then each counts.
        waiting.push(batches.recv_timeout(limit)?);
        let known = says()?;
        assert_eq!((&*known.0, &*known.1, known.3), ("partial", "behind", 0));
        assert!(known.2 >= 1);
        while watcher.live.index().len() == 0 {
            let message = waiting
                .pop()
                .map_or_else(|| batches.recv_timeout(limit), Ok)?;
            let Message::Feed(batch) = message else {
                return Err("no batch".into());
            };
            watcher.apply(&batch?)?;
            watcher.applied += 1;
            // Applied, and answers cannot see it yet.
            let applied = says()?;
            assert_eq!((&*applied.1, applied.3), ("behind", 0));
        }
        assert!(watcher.publish()?);
        let after = says()?;
        fs::remove_dir_all(&folder)?;
        // Of one change the system can give another batch at any moment.
        let is_whole = after == expect("complete", "live", 0, 1);
        assert!(is_whole || after.1 == "behind" && after.3 == 1, "{after:?}");
        Ok(())
    }

    /// Each asks for other things and more than once, so they are at it at the same time.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn eight_who_ask_at_once_get_what_one_gets() -> TestResult {
        let (folder, _watcher, questions, ..) = loose_engine("kojast-eight")?;
        let lines: Vec<String> = ["file", "9", "\"e 39\"", "", "new", "zz", "e 1 2", "0 0"]
            .iter()
            .enumerate()
            .map(|(n, text)| {
                let sort = ["path", "size"][n % 2];
                json!({"search": text, "sort": sort, "limit": 500 * n}).to_string()
            })
            .collect();
        let ask = |questions: &Questions, line: &str| questions.answer(line, usize::MAX);
        let alone: Vec<_> = lines.iter().map(|l| ask(&questions, l)).collect();
        assert!(alone.iter().all(Option::is_some));
        let (send, answers) = channel();
        let together = Arc::new(std::sync::Barrier::new(lines.len()));
        for first in 0..lines.len() {
            let (send, together) = (send.clone(), Arc::clone(&together));
            let (questions, lines) = (Arc::clone(&questions), lines.clone());
            start(move || {
                together.wait();
                for n in (0..3 * lines.len()).map(|n| (first + n) % lines.len()) {
                    drop(send.send((n, questions.answer(&lines[n], usize::MAX))));
                }
            })?;
        }
        for _ in 0..3 * lines.len() * lines.len() {
            let (n, answer) = answers.recv_timeout(Duration::from_secs(60))?;
            assert!(answer == alone[n], "{}", lines[n]);
        }
        fs::remove_dir_all(&folder)?;
        Ok(())
    }

    type Loose = (
        PathBuf,
        Watcher,
        Arc<Questions>,
        Sender<Message>,
        Receiver<Message>,
    );

    /// An engine that is not started, over an empty folder, whose index has the folder `d` with
    /// 40,000 files and was changed as often as it has entries, so it is loose: some 80 blocks.
    #[cfg(any(target_os = "linux", windows))]
    fn loose_engine(name: &str) -> Result<Loose, Box<dyn Error>> {
        let folder = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        fs::create_dir_all(&folder)?;
        let disk = fs::canonicalize(&folder)?;
        let (feed, _, place) = Feed::open(&disk)?;
        let listers = Listers::start_with(1, &disk, |_| Listing::Gone, |_, _, _| true)?;
        let root = Root {
            shown: folder.clone(),
            disk,
        };
        let (owner, messages) = channel();
        let (mut watcher, questions) = watcher_of(root, feed, listers, place, owner.clone())?;
        let file = |size| {
            Look::Entry(Entry {
                kind: Kind::File,
                size: Some(size),
                modified: 0,
            })
        };
        let files = |size| (0..40_000).map(move |n| (format!("file {n:05}").into(), file(size)));
        list(
            &mut watcher.live,
            "",
            Listing::Names(vec![("d".into(), seen(Kind::Folder))]),
        )?;
        list(&mut watcher.live, "d", Listing::Names(files(1).collect()))?;
        assert!(watcher.live.scanned && !watcher.live.index().is_loose());
        watcher
            .live
            .apply(Event::Name("d".into(), Change::Touched), |_| {
                seen(Kind::Folder)
            })?;
        list(&mut watcher.live, "d", Listing::Names(files(2).collect()))?;
        for size in [3, 4] {
            let new = Event::Name(Path::new("d").join("new"), Change::Appeared);
            watcher.live.apply(new, |_| file(size))?;
        }
        assert!(watcher.publish()?);
        Ok((folder, watcher, Arc::new(questions), owner, messages))
    }

    /// A program that uses the library can still hold what answers when the owner has ended.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn nothing_is_answered_once_the_owner_is_gone() -> TestResult {
        let (folder, watcher, questions, ..) = loose_engine("kojast-owner-gone")?;
        let before = questions.answer("status", usize::MAX);
        drop(watcher);
        let after = questions.answer("status", usize::MAX);
        fs::remove_dir_all(&folder)?;
        assert!(before.is_some() && after.is_none());
        Ok(())
    }

    /// K68. All messages are there from the start, so it is never idle, and the last one ends it.
    /// Nothing was published for 20 ms, so the first change is, before the second is taken.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn changes_are_published_while_more_wait() -> TestResult {
        let (folder, mut watcher, _questions, owner, messages) = loose_engine("kojast-busy")?;
        for name in ["d", "e"] {
            watcher.latest.raise();
            let news = Event::Name(name.into(), Change::Vanished);
            owner.send(Message::Root(Ok(news)))?;
        }
        owner.send(Message::Ended(Ok(())))?;
        let long_ago = Instant::now().checked_sub(super::PUBLISHING_PAUSE);
        watcher.published_at = long_ago.ok_or("the system has only just started")?;
        watcher.serve(&messages)?;
        let reading = watcher.latest.read();
        fs::remove_dir_all(&folder)?;
        let reading = reading.ok_or("it is over")?;
        // None, if 20 ms went by with the second.
        assert!(reading.unapplied < 2, "nothing was published");
        assert_eq!(reading.snapshot.index.len(), 0);
        Ok(())
    }

    /// A change of the index and a question fall between every two steps.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn answers_are_right_between_the_steps_of_packing() -> TestResult {
        let (folder, mut watcher, questions, ..) = loose_engine("kojast-steps")?;
        let mut left = Vec::new();
        let mut is_packing = true;
        while is_packing {
            is_packing = watcher.live.pack_some(super::PACKED_AT_ONCE)?;
            // From both ends, so before and after the place where packing goes on.
            for n in [left.len(), 39_999 - left.len()] {
                let gone = Path::new("d").join(format!("file {n:05}"));
                let gone = Event::Name(gone, Change::Vanished);
                watcher.live.apply(gone, |_| Look::Nothing)?;
            }
            assert!(watcher.publish()?);
            for (text, sort) in [("file", "path"), ("\"e 39\"", "path"), ("", "size")] {
                let line = json!({"search": text, "sort": sort, "limit": 0, "view": "all"});
                let answer = questions.answer(&line.to_string(), usize::MAX);
                let answer = answer.ok_or("no answer")?;
                let answer: Value = serde_json::from_slice(&answer)?;
                let rows = answer["results"].as_array().ok_or("no rows")?;
                let first = rows.first().ok_or("nothing found")?;
                let gone = left.len() + 1;
                let expected = match text {
                    "file" => (40_000 - 2 * gone, format!("file {gone:05}")),
                    "" => (40_002 - 2 * gone, "new".into()),
                    _ => (1000 - gone, "file 39000".into()),
                };
                assert_eq!(answer["status"], "complete");
                assert_eq!(first["path"], json!(Path::new("d").join(expected.1)));
                assert_eq!(
                    (rows.len(), &answer["total"]),
                    (expected.0, &json!(expected.0))
                );
            }
            left.push(watcher.live.index().is_loose());
            assert!(left.len() < 100, "packing does not end");
        }
        fs::remove_dir_all(&folder)?;
        assert!(left.len() > 2 && left.pop() == Some(false), "{left:?}");
        assert!(left.iter().all(|is| *is), "{left:?}");
        Ok(())
    }

    /// K61, K62. The engine is asked and stopped again and again, as only its owner can say
    /// whether it is still loose.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_loose_index_is_packed_when_nothing_else_is_to_be_done() -> TestResult {
        let (folder, mut watcher, questions, owner, messages) = loose_engine("kojast-loose")?;
        let was_loose = watcher.live.index().is_loose();
        let limit = Instant::now() + Duration::from_secs(30);
        let mut found = Vec::new();
        while found.is_empty() || watcher.live.index().is_loose() && Instant::now() < limit {
            let (questions, owner) = (Arc::clone(&questions), owner.clone());
            let (send, answers) = channel();
            start(move || {
                let line = r#"{"search":"file 3999","limit":3}"#;
                drop(send.send(questions.answer(line, usize::MAX)));
                drop(owner.send(Message::Ended(Ok(()))));
            })?;
            watcher.serve(&messages)?;
            let answer = answers.recv()?.ok_or("no answer")?;
            let mut answer: Value = serde_json::from_slice(&answer)?;
            found.push((answer["total"].take(), answer["results"].take()));
        }
        let is_loose = watcher.live.index().is_loose();
        fs::remove_dir_all(&folder)?;
        assert!(was_loose && !is_loose, "{was_loose}, {is_loose}");
        assert_eq!(found[0].0, 14);
        assert!(found.iter().all(|one| *one == found[0]));
        Ok(())
    }

    /// Asks for the status until the state is `state`, for 30 seconds at the most.
    #[cfg(any(target_os = "linux", windows))]
    fn wait_for(questions: &Questions, state: &str) -> Result<Value, Box<dyn Error>> {
        wait_until(questions, state, |answer| answer["state"] == state)
    }

    /// The same until the status is what is `wanted`, as `is_so` can tell.
    #[cfg(any(target_os = "linux", windows))]
    fn wait_until(
        questions: &Questions,
        wanted: &str,
        is_so: impl Fn(&Value) -> bool,
    ) -> Result<Value, Box<dyn Error>> {
        let limit = Instant::now() + Duration::from_secs(30);
        loop {
            let answer = questions.answer("status", usize::MAX);
            let answer = answer.ok_or("the engine ended")?;
            let answer: Value = serde_json::from_slice(&answer)?;
            if is_so(&answer) {
                return Ok(answer);
            }
            if Instant::now() > limit {
                return Err(format!("not {wanted}: {answer}").into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// With no event, and on a disk that is healthy again.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_root_that_was_given_up_is_live_again_when_the_cause_has_passed() -> TestResult {
        let is_failing = Arc::new(AtomicBool::new(true));
        let fails = Arc::clone(&is_failing);
        let list = move |path: &Path| match fails.load(Ordering::SeqCst) {
            true => Listing::Failed("on purpose".into()),
            false => crate::lister::list(path),
        };
        let (folder, questions) = engine_without_events("kojast-root-given-up", list, |_, _| {})?;
        let named = wait_for(&questions, "degraded")?;
        assert_eq!(named["unwatched_folders"]["count"], 1, "{named}");
        is_failing.store(false, Ordering::SeqCst);
        let healthy = wait_for(&questions, "live");
        fs::remove_dir_all(&folder)?;
        let healthy = healthy?;
        assert_eq!(
            (&healthy["status"], &healthy["entries"]),
            (&json!("complete"), &json!(1))
        );
        Ok(())
    }

    /// Nobody asks anything and nothing arrives, so the owner has to wake by itself. The
    /// first round of four fails and only that waking can bring a fifth listing. The test
    /// takes the 1.3 seconds of the round and the second after it: the real pauses are what
    /// is tested, and it waits for the listing and not for a time.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_root_that_was_given_up_is_asked_for_though_nothing_comes() -> TestResult {
        let (send, listed) = channel();
        let count = Arc::new(AtomicUsize::new(0));
        let list = move |path: &Path| {
            if count.fetch_add(1, Ordering::SeqCst) < 4 {
                return Listing::Failed("on purpose".into());
            }
            drop(send.send(path.to_path_buf())); // The test may have ended.
            crate::lister::list(path)
        };
        let (folder, questions) = engine_without_events("kojast-silent-root", list, |_, _| {})?;
        let fifth = listed.recv_timeout(Duration::from_secs(30));
        let healthy = fifth.is_ok().then(|| wait_for(&questions, "live"));
        fs::remove_dir_all(&folder)?;
        let healthy = healthy.ok_or("the owner slept on")??;
        assert_eq!(healthy["entries"], 1, "{healthy}");
        Ok(())
    }

    /// The root could not be watched and was listed all the same, so it was not given up.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_root_that_could_not_be_watched_is_live_when_it_can_be() -> TestResult {
        let prepare = |watcher: &mut Watcher, _: &mut Questions| {
            watcher.live.not_watched(Path::new(""), "on purpose".into());
        };
        let name = "kojast-unwatched-root";
        let (folder, questions) = engine_without_events(name, crate::lister::list, prepare)?;
        let healthy = wait_for(&questions, "live");
        fs::remove_dir_all(&folder)?;
        assert_eq!(healthy?["entries"], 1);
        Ok(())
    }

    /// Watching the root fails for the scan and for the next two tries, a second apart. Those
    /// must not have the tree listed. The first that succeeds has it listed once more, and
    /// only that makes the index live, so all listings are counted by then.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_root_that_still_cannot_be_watched_does_not_have_the_tree_listed() -> TestResult {
        let (send, listed) = channel();
        let list = move |path: &Path| {
            drop(send.send(path.to_path_buf())); // The test may have ended.
            crate::lister::list(path)
        };
        let prepare = |watcher: &mut Watcher, _: &mut Questions| {
            let_watches_fail(&watcher.root.disk, 3);
        };
        let (folder, questions) = engine_without_events("kojast-no-root-watch", list, prepare)?;
        let healthy = wait_for(&questions, "live");
        fs::remove_dir_all(&folder)?;
        assert_eq!(healthy?["entries"], 1);
        let is_d: Vec<bool> = listed.try_iter().map(|path| path.ends_with("d")).collect();
        assert_eq!(is_d, [false, true, false, true], "the root and `d`, twice");
        Ok(())
    }

    /// Issue 45. The look fails once. All that could have the tree listed is tried by hand,
    /// so no listing is still to come when they are counted.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn one_look_at_the_root_that_fails_has_nothing_listed() -> TestResult {
        let (folder, mut watcher, questions, _owner, messages) = loose_engine("kojast-one-look")?;
        let disk = watcher.root.disk.clone();
        let status = || json_of(questions.answer("status", usize::MAX));
        let before = status()?;
        while watcher.live.next_work().is_some() {} // Of the lists that were given by hand.
        let_looks_fail(&disk, true);
        let failed = status();
        // What the owner does at its next turn, and at one more when the pause has passed.
        let mut turns = vec![watcher.ask_for_root(), watcher.publish().map(drop)];
        let long_ago = Instant::now().checked_sub(super::ROOT_PAUSE);
        watcher.root_alone_since = Some(long_ago.ok_or("the system has only just started")?);
        turns.push(watcher.ask_for_root());
        let still = status();
        let_looks_fail(&disk, false);
        let healed = status();
        fs::remove_dir_all(&folder)?;

        assert_eq!(before["status"], "complete");
        let named = json!({"count": 1, "first": [{"path": "", "error": "on purpose"}]});
        for failed in [failed?, still?] {
            assert_eq!(failed["status"], "partial", "{failed}");
            assert_eq!(failed["state"], "degraded", "{failed}");
            assert_eq!(failed["unwatched_folders"], named, "{failed}");
        }
        assert_eq!(healed?, before);
        assert!(turns.iter().all(Result::is_ok), "{turns:?}");
        assert_eq!(
            (watcher.live.waiting(), watcher.live.next_work()),
            (0, None)
        );
        assert!(messages.try_recv().is_err(), "the owner has nothing to do");
        Ok(())
    }

    /// An answer about a root that cannot be listed for now has the whole tree listed, so such
    /// an error must not be taken for a refusal. No system can be made to give one.
    #[cfg(windows)]
    #[test]
    fn only_a_refusal_or_nothing_there_says_that_the_root_cannot_be_listed() -> TestResult {
        use std::io::{Error, ErrorKind};
        assert!(Place::is_listable(Ok(()))?);
        for kind in [ErrorKind::PermissionDenied, ErrorKind::NotFound] {
            assert!(!Place::is_listable(Err::<(), _>(kind.into()))?);
        }
        assert!(Place::is_listable(Err::<(), _>(Error::other("on purpose"))).is_err());
        Ok(())
    }

    /// The look fails, and it works again when another folder has the root's path. Only that
    /// ends the engine.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn another_folder_in_the_place_of_the_root_ends_it_after_a_look_that_failed() -> TestResult {
        let (list, prepare) = (crate::lister::list, |_: &mut Watcher, _: &mut Questions| {});
        let (folder, questions, ended) = engine_until_it_ends("kojast-other-root", list, prepare)?;
        let live = wait_for(&questions, "live");
        let disk = fs::canonicalize(&folder)?;
        let_looks_fail(&disk, true);
        let failed = questions.answer("status", usize::MAX);
        let moved = folder.with_extension("moved");
        fs::rename(&folder, &moved)?;
        fs::create_dir(&folder)?;
        let_looks_fail(&disk, false);
        let after = questions.answer("status", usize::MAX);
        let ended = ended.recv_timeout(Duration::from_secs(30));
        fs::remove_dir_all(&folder)?;
        fs::remove_dir_all(&moved)?;
        live?;
        assert_eq!(json_of(failed)?["state"], "degraded");
        assert!(after.is_none(), "answered from another folder");
        let error = ended.map_err(|e| format!("the engine goes on: {e}"))?.err();
        assert!(error.ok_or("no error")?.contains("keep watching"));
        Ok(())
    }

    /// The feed says something of the root, and the look that follows fails. Nobody asks anything,
    /// so the owner itself has to find out that another folder is there by now.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_root_that_was_replaced_is_noticed_though_nobody_asks_and_a_look_failed() -> TestResult {
        let (folder, mut watcher, ..) = loose_engine("kojast-unasked-root")?;
        let disk = watcher.root.disk.clone();
        while watcher.live.next_work().is_some() {} // Of the lists that were given by hand.
        let news = Event::Name(PathBuf::new(), Change::Unsure);
        watcher.live.apply(news, |_| Look::Nothing)?;
        let_looks_fail(&disk, true);
        let failed = watcher.check_root().map_err(|e| e.to_string());
        let moved = folder.with_extension("moved");
        fs::rename(&folder, &moved)?;
        fs::create_dir(&folder)?;
        let_looks_fail(&disk, false);
        let point = std::iter::from_fn(|| watcher.live.next_work()).find_map(|work| match work {
            Work::List(_, point) => Some(point),
            _ => None,
        });
        let point = point.ok_or("the root is not asked for")?;
        watcher.listers.ask(PathBuf::new(), point)?;
        let listed = watcher.listed(Path::new(""), point, Listing::Names(Vec::new()));
        fs::remove_dir_all(&folder)?;
        fs::remove_dir_all(&moved)?;
        assert_eq!(failed, Ok(()));
        let error = listed.err().ok_or("the other folder was indexed")?;
        assert!(error.to_string().contains("keep watching"), "{error}");
        Ok(())
    }

    #[cfg(target_os = "linux")]
    type Line = Result<String, Box<dyn Error>>;

    /// A whole engine over `root`, as `kojast watch` starts it. Gives its answer to a question, or
    /// its next line if that is empty: the first is what it says of itself. Once it has ended, the
    /// error says why.
    #[cfg(target_os = "linux")]
    fn whole_engine(root: &Path) -> Result<impl FnMut(&str) -> Line + use<>, Box<dyn Error>> {
        use std::io::{self, BufRead, Write};
        let (commands, mut ask) = io::pipe()?;
        let (answers, out) = io::pipe()?;
        let watched = root.to_path_buf();
        let (send, lines) = channel();
        let last = send.clone();
        start(move || {
            let commands = io::BufReader::new(commands);
            let ended = crate::watch::watch(&watched, None, commands, out);
            let how = ended.err().map_or("no error".into(), |e| e.to_string());
            drop(last.send(Err(io::Error::other(how)))); // The test may have ended.
        })?;
        start(move || {
            let mut lines = io::BufReader::new(answers).lines();
            while lines.next().is_some_and(|line| send.send(line).is_ok()) {}
        })?;
        Ok(move |question: &str| {
            let asked = match question {
                "" => Ok(()),
                question => writeln!(ask, "{question}"),
            };
            match lines.recv_timeout(Duration::from_secs(30)) {
                Ok(line) => Ok(line?),
                Err(e) => Err(format!("no answer to {question:?}: {e}, {asked:?}").into()),
            }
        })
    }

    /// Issue 99, as its reader showed it: the folder above the root is moved away and back while
    /// nobody asks, and a program that is in the root goes on meanwhile. No event tells of such a
    /// move. Either the engine has met it and ended, and said that the root was gone, or what it
    /// says is `complete` has all that is on the disk.
    #[cfg(target_os = "linux")]
    #[test]
    fn nothing_is_lost_while_the_folder_above_the_root_was_moved_away_and_back() -> TestResult {
        use std::process::{Command, Stdio};
        let above = std::env::temp_dir().join(format!("kojast-away-{}", std::process::id()));
        let (root, away) = (above.join("root"), above.with_extension("moved"));
        fs::create_dir_all(root.join("d/sub"))?;
        for file in ["a", "d/f", "d/sub/g"] {
            fs::write(root.join(file), "x")?;
        }
        let mut answer = whole_engine(&root)?;
        answer("")?;
        // The first answer that says it is complete, right or not.
        let mut complete = || -> Result<Value, Box<dyn Error>> {
            let limit = Instant::now() + Duration::from_secs(30);
            loop {
                let status: Value = serde_json::from_str(&answer("status")?)?;
                if status["status"] == "complete" {
                    return Ok(status);
                }
                if Instant::now() > limit {
                    return Err(format!("not complete: {status}").into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let before = complete()?;
        let mut inside = Command::new("sh")
            .args(["-c", "read go; echo x >> a; : > n1; touch d"])
            .current_dir(&root)
            .stdin(Stdio::piped())
            .spawn()?;
        fs::rename(&above, &away)?;
        let told = inside
            .stdin
            .take()
            .map(|mut input| std::io::Write::write_all(&mut input, b"go\n"));
        let changed = inside.wait();
        // Nobody may ask, so nobody can tell when all of it is applied. Too short a time could
        // only make this green where it should be red.
        std::thread::sleep(Duration::from_secs(1));
        fs::rename(&away, &above)?;
        let after = complete();
        fs::write(root.join("d/later"), "x")?;
        // Until its event is read the answer before it still stands.
        let limit = Instant::now() + Duration::from_secs(10);
        let mut later = complete();
        while later.as_ref().is_ok_and(|it| it["entries"] != 7) && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(5));
            later = complete();
        }
        fs::remove_dir_all(&above)?;
        told.ok_or("no input")??;
        assert!(changed?.success());
        assert_eq!(before["entries"], 5, "{before}");
        let after = match after {
            Err(e) if e.to_string().contains("keep watching") => return Ok(()),
            after => after?,
        };
        assert_eq!(after["entries"], 6, "{after}");
        let later = later?;
        assert_eq!(later["entries"], 7, "{later}");
        Ok(())
    }

    /// Issue 103: a folder is to be watched while the folder above the root is away, and is listed
    /// when that is back. It has its entries then. If it has no watch, that must be said, or
    /// what happens in it must be seen.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_that_was_to_be_watched_while_the_root_was_away_is_watched_or_named() -> TestResult {
        let above = std::env::temp_dir().join(format!("kojast-unseen-{}", std::process::id()));
        let away = above.with_extension("moved");
        fs::create_dir_all(above.join("root").join("d"))?;
        let disk = fs::canonicalize(above.join("root"))?;
        fs::write(disk.join("a"), "x")?;
        let (feed, mut reader, place) = Feed::open(&disk)?;
        let (send, batches) = channel();
        start(move || while send.send(reader.next()).is_ok() {})?;
        let listers = Listers::start_with(1, &disk, |_| Listing::Gone, |_, _, _| true)?;
        let root = Root {
            shown: disk.clone(),
            disk: disk.clone(),
        };
        let (owner, _messages) = channel();
        let (mut watcher, questions) = watcher_of(root, feed, listers, place, owner)?;
        watcher.do_work()?; // Watches the root. Its listing is given by hand.
        watcher.live = root_listed(&["d"])?;
        let point = std::iter::from_fn(|| watcher.live.next_work()).find_map(|work| match work {
            Work::List(folder, point) if folder == Path::new("d") => Some(point),
            _ => None,
        });
        let point = point.ok_or("`d` is not asked for")?;

        fs::rename(&above, &away)?;
        watcher.watch(Path::new("d"));
        fs::rename(&away, &above)?;
        watcher.listers.ask("d".into(), point)?;
        watcher.listed(Path::new("d"), point, crate::lister::list(&disk.join("d")))?;
        assert!(watcher.publish()?);
        let status = json_of(questions.answer("status", usize::MAX))?;
        fs::write(disk.join("d").join("new"), "x")?;
        let batch = batches.recv_timeout(Duration::from_secs(5));
        fs::remove_dir_all(&above)?;
        let is_named = status["unwatched_folders"]["count"] != 0 || status["state"] != "live";
        assert!(batch.is_ok() || is_named, "missed for good: {status}");
        Ok(())
    }

    /// Something to do just before the root is opened, and just after that.
    #[cfg(target_os = "linux")]
    #[derive(Default)]
    pub struct AtOpening(Option<Box<dyn FnMut(bool) + Send>>);

    #[cfg(target_os = "linux")]
    impl AtOpening {
        pub fn call(&mut self, is_open: bool) {
            if let Some(what) = &mut self.0 {
                what(is_open);
            }
        }
    }

    #[cfg(target_os = "linux")]
    type Listed = (PathBuf, u64, Result<Listing, crate::Error>);

    /// An engine that is stepped by hand, over the root of the same name in the folder `above`. The
    /// root holds the file `a` and the folder `d`, and was listed and watched. Its listers say of
    /// every folder that it is gone. With what reads its feed.
    #[cfg(target_os = "linux")]
    struct Stepped {
        above: PathBuf,
        away: PathBuf,
        root: PathBuf,
        watcher: Watcher,
        questions: Questions,
        next: Box<dyn FnMut() -> std::io::Result<Vec<u8>>>,
        listed: Receiver<Listed>,
    }

    #[cfg(target_os = "linux")]
    impl Stepped {
        fn new(name: &str) -> Result<Self, Box<dyn Error>> {
            Self::over(name, None)
        }

        /// With the file `table` in `above` as the table of mounts, if it is given.
        fn over(name: &str, table: Option<&str>) -> Result<Self, Box<dyn Error>> {
            let name = format!("kojast-{name}-{}", std::process::id());
            let above = fs::canonicalize(std::env::temp_dir())?.join(name);
            let root = above.join("root");
            fs::create_dir_all(root.join("d"))?;
            fs::write(root.join("a"), "x")?;
            let (feed, mut reader, place) = match table {
                None => Feed::open(&root)?,
                Some(text) => {
                    fs::write(above.join("table"), text)?;
                    let table = fs::File::open(above.join("table"))?;
                    Feed::open_with(&root, table.try_clone()?, table.into())?
                }
            };
            let (send, listed) = channel();
            let hand_over =
                move |folder, point, listing| send.send((folder, point, listing)).is_ok();
            let listers = Listers::start_with(1, &root, |_| Listing::Gone, hand_over)?;
            let both = Root {
                shown: root.clone(),
                disk: root.clone(),
            };
            let (watcher, questions) = watcher_of(both, feed, listers, place, channel().0)?;
            let mut stepped = Stepped {
                away: above.with_extension("moved"),
                above,
                root,
                watcher,
                questions,
                next: Box::new(move || reader.next()),
                listed,
            };
            stepped.watcher.do_work()?;
            stepped.list("")?;
            Ok(stepped)
        }

        /// The point of the listing that is asked for next, which must be of `folder`.
        fn point_of(&self, folder: &str) -> Result<u64, Box<dyn Error>> {
            let (listed, point, _) = self.listed.recv_timeout(Duration::from_secs(30))?;
            assert_eq!(listed, Path::new(folder));
            Ok(point)
        }

        /// Gives the true listing of `folder`.
        fn list(&mut self, folder: &str) -> TestResult {
            let point = self.point_of(folder)?;
            let listing = crate::lister::list(&self.root.join(folder));
            Ok(self.watcher.listed(Path::new(folder), point, listing)?)
        }

        /// The root is away until it is next opened, is there for that moment only, and is away
        /// again until the test puts it back.
        fn be_back_for_a_moment(&mut self) -> TestResult {
            fs::rename(&self.above, &self.away)?;
            let (above, away) = (self.above.clone(), self.away.clone());
            let mut is_over = false;
            self.watcher.holder.at_opening = AtOpening(Some(Box::new(move |is_open| {
                if is_over {
                    return;
                }
                is_over = is_open;
                let (from, to) = if is_open {
                    (&above, &away)
                } else {
                    (&away, &above)
                };
                assert!(fs::rename(from, to).is_ok());
            })));
            Ok(())
        }

        fn status(&mut self) -> Result<Value, Box<dyn Error>> {
            self.watcher.publish()?;
            json_of(self.questions.answer("status", usize::MAX))
        }
    }

    #[cfg(target_os = "linux")]
    impl Drop for Stepped {
        fn drop(&mut self) {
            for folder in [&self.above, &self.away] {
                drop(fs::remove_dir_all(folder)); // Often only one is there.
            }
        }
    }

    /// The rename of a folder can have moved what is mounted below it, and nothing marks the table
    /// of mounts then. So it is read before anybody is told that nothing is awaited.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_the_feed_finds_only_when_it_is_asked_is_in_what_is_published() -> TestResult {
        let of_root = "21 1 8:1 / / rw - ext4 /dev/a rw\n";
        let mut stepped = Stepped::over("asked", Some(of_root))?;
        let root = stepped.root.clone();
        stepped.list("d")?;
        fs::rename(root.join("d"), root.join("e"))?;
        while stepped.watcher.live.waiting() == 0 {
            let batch = (stepped.next)()?;
            stepped.watcher.apply(&batch)?;
        }
        stepped.list("e")?;
        // The event that says this is not read, as if it were on its way.
        fs::write(root.join("a"), "longer")?;
        let a = root.join("a");
        let of_a = format!("30 21 0:45 /f {} rw - tmpfs a rw\n", a.display());
        fs::write(stepped.above.join("table"), format!("{of_root}{of_a}"))?;
        assert!(stepped.watcher.publish()?);
        let found = json_of(stepped.questions.answer("search a", usize::MAX))?;
        assert_eq!(found["results"][0]["size"], 6, "{found}");
        Ok(())
    }

    /// The root is away when a name in it is looked for, and still when that is checked. The
    /// engine ends and says so, with the words of any look at the root.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_that_is_not_found_because_the_root_is_away_ends_the_engine() -> TestResult {
        use std::io::Write;
        let mut it = Stepped::new("ends")?;
        it.list("d")?;
        assert_eq!(it.status()?["status"], "complete");
        let mut a = fs::OpenOptions::new()
            .append(true)
            .open(it.root.join("a"))?;
        fs::rename(&it.above, &it.away)?;
        a.write_all(b"more")?;
        let batch = (it.next)()?;
        let ended = it.watcher.apply(&batch).err().ok_or("it goes on")?;
        assert!(ended.to_string().contains("keep watching"), "{ended}");
        // The same for a listing.
        let mut it = Stepped::new("ends-listing")?;
        let point = it.point_of("d")?;
        fs::rename(&it.above, &it.away)?;
        let ended = it.watcher.listed(Path::new("d"), point, Listing::Gone);
        let ended = ended.err().ok_or("it goes on")?;
        assert!(ended.to_string().contains("keep watching"), "{ended}");
        // And for a watch, when the owner has its next look.
        let mut it = Stepped::new("ends-watch")?;
        fs::rename(&it.above, &it.away)?;
        it.watcher.watch(Path::new("d"));
        let ended = it.watcher.do_work().err().ok_or("it goes on")?;
        assert!(ended.to_string().contains("keep watching"), "{ended}");
        Ok(())
    }

    /// Another folder has the path of the root, and `a` is not in it. That says nothing of `a`.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_that_is_not_found_in_another_folder_ends_the_engine() -> TestResult {
        use std::io::Write;
        let mut it = Stepped::new("other")?;
        it.list("d")?;
        it.status()?;
        let mut a = fs::OpenOptions::new()
            .append(true)
            .open(it.root.join("a"))?;
        fs::rename(&it.above, &it.away)?;
        fs::create_dir_all(&it.root)?;
        a.write_all(b"more")?;
        let batch = (it.next)()?;
        let ended = it.watcher.apply(&batch).err().ok_or("it goes on")?;
        assert!(ended.to_string().contains("keep watching"), "{ended}");
        Ok(())
    }

    /// The root is away when a name is looked for, back when that is checked, and away again
    /// right after. The name is there all the time.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_is_found_through_a_root_that_is_back_for_a_moment_only() -> TestResult {
        use std::io::Write;
        let mut it = Stepped::new("moment")?;
        it.list("d")?;
        let before = it.status()?;
        let mut a = fs::OpenOptions::new()
            .append(true)
            .open(it.root.join("a"))?;
        it.be_back_for_a_moment()?;
        a.write_all(b"more")?;
        let batch = (it.next)()?;
        it.watcher.apply(&batch)?;
        fs::rename(&it.away, &it.above)?;
        let after = it.status()?;
        assert_eq!(after["entries"], 2, "{after}");
        assert_eq!(
            (&after["status"], &after["failed_entries"]),
            (&before["status"], &before["failed_entries"])
        );
        let size = it
            .watcher
            .live
            .index()
            .rows()
            .find(|row| row.path == Path::new("a"));
        assert_eq!(size.and_then(|row| row.entry.size), Some(5));
        assert_eq!(it.watcher.holder.openings, 1);
        Ok(())
    }

    /// The same for a folder that is to be listed.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_that_was_not_found_for_a_moment_is_listed_again() -> TestResult {
        let mut it = Stepped::new("again")?;
        fs::write(it.root.join("d/f"), "x")?;
        let point = it.point_of("d")?;
        it.be_back_for_a_moment()?;
        let listing = it.watcher.not_found(Path::new("d"));
        fs::rename(&it.away, &it.above)?;
        assert!(matches!(listing, Listing::Failed(_)), "{listing:?}");
        it.watcher.listed(Path::new("d"), point, listing)?;
        assert_eq!(it.status()?["entries"], 2, "`d` was taken for gone");
        it.list("d")?;
        let status = it.status()?;
        assert_eq!(
            (&status["entries"], &status["status"]),
            (&json!(3), &json!("complete")),
            "{status}"
        );
        // One that is gone, or is a file now, is no such case.
        fs::remove_dir_all(it.root.join("d"))?;
        assert_eq!(it.watcher.not_found(Path::new("d")), Listing::Gone);
        fs::write(it.root.join("d"), "x")?;
        assert_eq!(it.watcher.not_found(Path::new("d")), Listing::Gone);
        Ok(())
    }

    /// The same for a folder that is to be watched. What happens in it is seen then.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_is_watched_through_a_root_that_is_back_for_a_moment_only() -> TestResult {
        let mut it = Stepped::new("watched")?;
        it.list("d")?;
        it.watcher.feed.forget(Path::new("d"))?;
        it.be_back_for_a_moment()?;
        it.watcher.watch(Path::new("d"));
        fs::rename(&it.away, &it.above)?;
        assert_eq!(it.status()?["status"], "complete");
        fs::write(it.root.join("d/f"), "x")?;
        fs::write(it.root.join(".kojast-sync-1"), "")?;
        while it.watcher.live.marker.is_none() {
            let batch = (it.next)()?;
            it.watcher.apply(&batch)?;
        }
        let status = it.status()?;
        assert_eq!(status["entries"], 4, "{status}");
        Ok(())
    }

    /// Nothing is held for longer than it is needed, and a tree that goes does not have the root
    /// opened for each folder in it.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_root_is_opened_once_for_a_thousand_folders_that_are_gone() -> TestResult {
        const FOLDERS: usize = 1000;
        let mut it = Stepped::new("thousand")?;
        let d = it.root.join("d");
        (0..FOLDERS).try_for_each(|n| fs::create_dir(d.join(format!("{n}"))))?;
        it.list("d")?;
        it.status()?;
        // Half of them are gone when they are to be listed, the others later.
        for n in (1..FOLDERS).step_by(2) {
            fs::remove_dir(d.join(format!("{n}")))?;
        }
        for _ in 0..FOLDERS {
            let (folder, point, _) = it.listed.recv_timeout(Duration::from_secs(30))?;
            let listing = crate::lister::list(&it.root.join(&folder));
            it.watcher.listed(&folder, point, listing)?;
        }
        assert_eq!(it.watcher.live.index().len(), 2 + FOLDERS / 2);
        assert_eq!(it.watcher.holder.openings, 1, "for the listings");
        fs::remove_dir_all(&d)?;
        it.status()?;
        assert!(
            it.watcher.holder.held.is_none(),
            "held while nothing is done"
        );
        fs::write(it.root.join(".kojast-sync-1"), "")?;
        while it.watcher.live.marker.is_none() {
            let batch = (it.next)()?;
            it.watcher.apply(&batch)?;
        }
        assert_eq!(it.watcher.holder.openings, 2, "and for the looks");
        let status = it.status()?;
        assert_eq!(
            (&status["entries"], &status["status"]),
            (&json!(2), &json!("complete")),
            "{status}"
        );
        Ok(())
    }

    /// X128. No share is made: this one is not there, and the system says so with 53 or 67. The
    /// folder is known, so what it holds must not be taken for nothing.
    #[cfg(windows)]
    #[test]
    fn a_folder_on_a_share_that_cannot_be_reached_is_named() -> TestResult {
        let list = |path: &Path| match path.ends_with("d") {
            true => crate::lister::list(Path::new(r"\\127.0.0.1\no-such-share-of-kojast\d")),
            false => crate::lister::list(path),
        };
        let (folder, questions) = engine_without_events("kojast-share", list, |_, _| {})?;
        let named = wait_until(&questions, "`d` is named", |status| {
            status["failed_entries"]["count"] == 1
        });
        fs::remove_dir_all(&folder)?;
        let named = named?;
        assert_eq!(named["status"], "partial", "{named}");
        assert_eq!(named["reasons"], json!(["failed"]), "{named}");
        let first = &named["failed_entries"]["first"][0];
        assert_eq!(first["path"], "d", "{named}");
        let error = first["error"].to_string();
        assert!(
            error.contains("os error 53") || error.contains("os error 67"),
            "{error}"
        );
        Ok(())
    }

    /// Issue 45, as a user can meet it: the folder above the root cannot be entered for a while.
    /// Every look at a path below it fails then, that at the root and those that events ask for,
    /// while a program that is in the root goes on. Nothing may stay lost when that has passed.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_changed_while_the_folder_above_the_root_was_shut_is_not_lost() -> TestResult {
        use std::io::{self, Write};
        use std::os::unix::fs::PermissionsExt;
        use std::process::{Command, Stdio};
        const LIMIT: Duration = Duration::from_secs(30);

        let above = std::env::temp_dir().join(format!("kojast-above-{}", std::process::id()));
        let root = above.join("root");
        for folder in ["d/sub", "e"] {
            fs::create_dir_all(root.join(folder))?;
        }
        for file in ["a", "d/f", "d/sub/g", "e/h"] {
            fs::write(root.join(file), "x")?;
        }
        let mut answer = whole_engine(&root)?;
        let hello = answer("")?;
        // The last answer, right or not.
        let mut until = |parts: &[&str]| -> Result<String, Box<dyn Error>> {
            let begin = Instant::now();
            loop {
                let status = answer("status")?;
                let is_so = parts.iter().all(|part| status.contains(part));
                if is_so || begin.elapsed() > LIMIT {
                    return Ok(status);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let whole = |entries: &'static str| [r#""status":"complete""#, entries];

        let mut inside = Command::new("sh")
            .args([
                "-c",
                "read go; : > passing; rm passing; echo x >> a; chmod 700 d",
            ])
            .current_dir(&root)
            .stdin(Stdio::piped())
            .spawn()?;
        let before = until(&whole(r#""entries":7,"#))?;
        let shut = |mode| fs::set_permissions(&above, fs::Permissions::from_mode(mode));
        shut(0)?;
        let look = fs::metadata(&root).map_err(|e| e.kind());
        let told = inside.stdin.take().map(|mut input| writeln!(input, "go"));
        let changed = inside.wait();
        // Until the last of the changes is applied: the look at `d` has failed too.
        let during = until(&[r#"{"path":"d","#, r#""unwatched_folders":{"count":1,"#]);
        shut(0o700)?;
        let healed = until(&whole(r#""entries":7,"#));
        fs::write(root.join("d/later"), "x")?;
        let later = until(&whole(r#""entries":8,"#));
        fs::remove_dir_all(&above)?;

        assert!(hello.starts_with(r#"{"watching":"#), "{hello}");
        assert!(before.contains(r#""entries":7,"#), "{before}");
        let refused = io::ErrorKind::PermissionDenied;
        assert_eq!(
            look.err(),
            Some(refused),
            "this user can enter a folder that is shut"
        );
        told.ok_or("no input")??;
        assert!(changed?.success());
        let during = during?;
        assert!(during.contains(r#"{"path":"d","#), "{during}");
        for (status, entries) in [(healed?, r#""entries":7,"#), (later?, r#""entries":8,"#)] {
            let is_whole = whole(entries).iter().all(|part| status.contains(part));
            assert!(is_whole, "still lost: {status}");
        }
        Ok(())
    }

    /// The folder above the root is shut, a file changes, and the folder is opened again before
    /// anybody asks. The owner has seen the look at the file fail, so the first who asks must not
    /// be told that all is applied.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_was_lost_while_nobody_asked_is_asked_for_again() -> TestResult {
        use std::os::unix::fs::PermissionsExt;
        let above = std::env::temp_dir().join(format!("kojast-shut-{}", std::process::id()));
        fs::create_dir_all(above.join("root"))?;
        let disk = fs::canonicalize(above.join("root"))?;
        fs::write(disk.join("a"), "x")?;
        let mut file = fs::OpenOptions::new().append(true).open(disk.join("a"))?;
        let (feed, mut reader, place) = Feed::open(&disk)?;
        let (send, batches) = channel();
        start(move || while send.send(reader.next()).is_ok() {})?;
        let listers = Listers::start_with(1, &disk, |_| Listing::Gone, |_, _, _| true)?;
        let root = Root {
            shown: disk.clone(),
            disk: disk.clone(),
        };
        let (owner, messages) = channel();
        let (mut watcher, questions) = watcher_of(root, feed, listers, place, owner)?;
        watcher.do_work()?; // Watches the root. Its listing is given by hand.
        watcher.live = root_listed(&[])?;
        assert!(watcher.publish()?);
        let status = || json_of(questions.answer("status", usize::MAX));
        assert_eq!(status()?["status"], "complete");

        let shut = |mode| fs::set_permissions(&above, fs::Permissions::from_mode(mode));
        shut(0)?;
        let written = std::io::Write::write_all(&mut file, b"more");
        drop(file);
        let limit = Instant::now() + Duration::from_secs(30);
        let mut applied = Ok(());
        while !watcher.live.failed.contains_key(Path::new("a")) && Instant::now() < limit {
            if let Ok(Ok(batch)) = batches.recv_timeout(Duration::from_secs(1)) {
                watcher.latest.raise();
                applied = applied.and(watcher.apply(&batch).map_err(|e| e.to_string()));
                watcher.applied += 1;
            }
        }
        shut(0o700)?;
        written?;
        applied?;
        assert!(watcher.publish()?);
        assert!(watcher.live.failed.contains_key(Path::new("a")));
        let healed = status()?;
        fs::remove_dir_all(&above)?;
        assert_eq!(healed["state"], "behind", "{healed}");
        let touched = Event::Name(PathBuf::new(), Change::Touched);
        let news = messages.try_recv().map_err(|_| "the owner is not told")?;
        assert!(matches!(news, Message::Root(Ok(event)) if event == touched));
        Ok(())
    }

    /// The same for a folder that cannot be listed: the look that tells comes at once, by the
    /// owner, and not with the next question.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn the_root_is_looked_at_when_a_folder_cannot_be_listed() -> TestResult {
        let (folder, mut watcher, ..) = loose_engine("kojast-unlisted")?;
        while watcher.live.next_work().is_some() {} // Of the lists that were given by hand.
        let news = Event::Name("d".into(), Change::Touched);
        watcher.live.apply(news, |_| seen(Kind::Folder))?;
        let point = std::iter::from_fn(|| watcher.live.next_work()).find_map(|work| match work {
            Work::List(_, point) => Some(point),
            _ => None,
        });
        let point = point.ok_or("it is not asked for")?;
        watcher.listers.ask("d".into(), point)?;
        let_looks_fail(&watcher.root.disk, true);
        let listed = watcher.listed(Path::new("d"), point, Listing::Refused("no".into()));
        let has_looked = watcher.latest.last_look_failed();
        let_looks_fail(&watcher.root.disk, false);
        fs::remove_dir_all(&folder)?;
        listed?;
        assert!(
            has_looked,
            "nobody knows that the cause may be above the root"
        );
        Ok(())
    }

    /// The root with the folder `d` and the file `d/f` in it.
    #[cfg(any(target_os = "linux", windows))]
    fn is_whole(answer: &Value) -> bool {
        answer["status"] == "complete" && answer["entries"] == 2
    }

    #[cfg(any(target_os = "linux", windows))]
    fn put_f(watcher: &Watcher) {
        assert!(fs::write(watcher.root.disk.join("d").join("f"), "x").is_ok());
    }

    /// Issue 45, X-W30b-4, made up: the outage is over before the owner looks at the root, so no
    /// look at it ever fails.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_folder_refused_in_an_outage_that_nobody_saw_is_asked_for_again() -> TestResult {
        let count = Arc::new(AtomicUsize::new(0));
        let list = move |path: &Path| {
            let is_first = path.ends_with("d") && count.fetch_add(1, Ordering::SeqCst) == 0;
            match is_first {
                true => Listing::Refused("on purpose".into()),
                false => crate::lister::list(path),
            }
        };
        let prepare = |watcher: &mut Watcher, _: &mut Questions| put_f(watcher);
        let (folder, questions) = engine_without_events("kojast-refused-once", list, prepare)?;
        let healed = wait_until(&questions, "whole", is_whole);
        fs::remove_dir_all(&folder)?;
        healed.map(drop)
    }

    /// Issue 45, X-W30b-5, made up: only the watch of a folder fails, and its listing succeeds.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_watch_that_failed_in_an_outage_is_tried_again() -> TestResult {
        let prepare = |watcher: &mut Watcher, _: &mut Questions| {
            put_f(watcher);
            let_watches_fail(&watcher.root.disk.join("d"), 1);
        };
        let list = crate::lister::list;
        let (folder, questions) = engine_without_events("kojast-unwatched-d", list, prepare)?;
        let healed = wait_until(&questions, "whole", is_whole);
        fs::remove_dir_all(&folder)?;
        healed.map(drop)
    }

    /// Issue 45, X-W30b-6, made up: a name fails inside a listing that succeeds, once refused,
    /// and once with an error that lasts for the later listing too, while a look at the root would
    /// fail. Nobody asks before that has passed.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_name_that_failed_in_a_listing_is_asked_for_again_after_the_outage() -> TestResult {
        let mut wrong = Vec::new();
        for (name, times) in [("kojast-refused-f", 1), ("kojast-failed-f", 2)] {
            let (send, listed) = channel();
            let count = Arc::new(AtomicUsize::new(0));
            let list = move |path: &Path| {
                let root = path.parent().unwrap_or(path);
                let nth = match path.ends_with("d") {
                    true => count.fetch_add(1, Ordering::SeqCst) + 1,
                    false => return crate::lister::list(path),
                };
                if nth > times {
                    return crate::lister::list(path);
                }
                let_looks_fail(root, times > 1 && nth < times);
                if nth == times {
                    drop(send.send(path.to_path_buf())); // The test may have ended.
                }
                let error = match times {
                    1 => Look::Unreadable("on purpose".into()),
                    _ => Look::Failed("on purpose".into()),
                };
                Listing::Names(vec![("f".into(), error)])
            };
            let prepare = |watcher: &mut Watcher, _: &mut Questions| put_f(watcher);
            let (folder, questions) = engine_without_events(name, list, prepare)?;
            let last = listed.recv_timeout(Duration::from_secs(30));
            let healed = wait_until(&questions, "whole", is_whole);
            fs::remove_dir_all(&folder)?;
            last?;
            wrong.extend(healed.err().map(|e| format!("{name}: {e}")));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        Ok(())
    }

    /// It says nothing of the folder, and with few watches the tree would be listed twice for it.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_folder_without_a_watch_because_the_table_is_full_is_not_listed_again() -> TestResult {
        let (folder, mut watcher, ..) = loose_engine("kojast-full")?;
        while watcher.live.next_work().is_some() {} // Of the lists that were given by hand.
        let news = Event::Name("d".into(), Change::Touched);
        let mut left = Vec::new();
        for kind in [ErrorKind::StorageFull, ErrorKind::PermissionDenied] {
            watcher.live.apply(news.clone(), |_| seen(Kind::Folder))?;
            watcher.not_watched(Path::new("d"), &kind.into());
            list(&mut watcher.live, "d", Listing::Names(Vec::new()))?;
            left.push(watcher.live.has_doubt());
        }
        fs::remove_dir_all(&folder)?;
        assert_eq!(left, [false, true]);
        Ok(())
    }

    /// Its watch is there, and that it does not report every change does not pass. With a made-up
    /// listing of `/`, so that nothing of the machine is walked.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_that_does_not_report_every_change_is_named_and_read_once() -> TestResult {
        let count = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&count);
        let list = move |path: &Path| {
            let is_root = path == Path::new("/");
            counted.fetch_add(usize::from(!is_root), Ordering::SeqCst);
            let name = if is_root { "proc" } else { "in it" };
            let kind = if is_root { Kind::Folder } else { Kind::File };
            Listing::Names(vec![(name.into(), seen(kind))])
        };
        let root = Root {
            shown: "/".into(),
            disk: "/".into(),
        };
        let (mut feed, _reader, place) = Feed::open(&root.disk)?;
        feed.watch(Path::new(""))?;
        let (post, messages) = channel();
        let list_post = post.clone();
        let listers = Listers::start_with(1, &root.disk, list, move |folder, point, listing| {
            let listed = Message::Listed(folder, point, listing);
            list_post.send(listed).is_ok()
        })?;
        let (mut watcher, questions) = watcher_of(root, feed, listers, place, post)?;
        start(move || drop(watcher.serve(&messages)))?;
        // Each question looks at the root, with success.
        for _ in 0..20 {
            let named = wait_until(&questions, "read", |answer| {
                answer["pending"] == 0 && answer["entries"] == 2
            })?;
            assert_eq!(named["status"], "partial", "{named}");
            let first = &named["unwatched_folders"]["first"];
            assert_eq!(first[0]["path"], "proc", "{named}");
            let why = first[0]["error"].as_str().ok_or("no reason")?;
            assert!(why.starts_with("on another file system (proc)"), "{why}");
        }
        assert_eq!(count.load(Ordering::SeqCst), 1);
        Ok(())
    }

    /// Its watch is tried each second, as it is always named. One try that fails can end the watch,
    /// and what changed until the next good one was not reported, so then all is read again, once.
    /// While the watch holds, nothing is. Each turn is made by hand, with a made-up listing.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_root_that_does_not_report_every_change_is_read_again_after_its_watch_was_lost()
    -> TestResult {
        let root = Root {
            shown: "/proc/sys/fs/inotify".into(),
            disk: "/proc/sys/fs/inotify".into(),
        };
        let disk = root.disk.clone();
        let (mut feed, _reader, place) = Feed::open(&disk)?;
        assert!(feed.watch(Path::new("")).is_err());
        let (post, messages) = channel();
        let list_post = post.clone();
        let list = |_: &Path| Listing::Names(vec![("f".into(), seen(Kind::File))]);
        let listers = Listers::start_with(1, &disk, list, move |folder, point, listing| {
            let listed = Message::Listed(folder, point, listing);
            list_post.send(listed).is_ok()
        })?;
        let (mut watcher, _questions) = watcher_of(root, feed, listers, place, post)?;
        // The scan, then the turns at which the watch is tried.
        let mut turns = Vec::new();
        for fails in [None, Some(false), Some(true), Some(false), Some(false)] {
            if fails == Some(true) {
                let_watches_fail(&disk, 1);
            }
            if fails.is_none() {
                watcher.do_work()?;
            } else {
                let long_ago = Instant::now().checked_sub(super::ROOT_PAUSE);
                watcher.root_alone_since =
                    Some(long_ago.ok_or("the system has only just started")?);
                watcher.ask_for_root()?;
            }
            let mut read = 0;
            while watcher.live.waiting() > 0 {
                let message = messages.recv_timeout(Duration::from_secs(30))?;
                if let Message::Listed(folder, point, listing) = message {
                    read += 1;
                    watcher.listed(&folder, point, listing?)?;
                }
            }
            let why = watcher.live.unwatched.get(Path::new(""));
            let why = why.ok_or("it is not named")?;
            // Up to the kind, and without the rest of the sentence.
            turns.push((read, why.split(',').next().unwrap_or_default().to_string()));
        }
        let kind = "on another file system (proc)";
        let expected = [
            (1, kind),
            (0, kind),
            (0, "on purpose"),
            (1, kind),
            (0, kind),
        ];
        let expected = expected.map(|(read, why)| (read, why.to_string()));
        assert_eq!(turns, expected);
        Ok(())
    }

    /// What is refused for a reason of its own is asked for once more, refused again and stands.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_folder_that_is_always_refused_is_asked_for_twice_and_stands() -> TestResult {
        let count = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&count);
        let list = move |path: &Path| {
            if path.ends_with("d") {
                counted.fetch_add(1, Ordering::SeqCst);
                return Listing::Refused("on purpose".into());
            }
            crate::lister::list(path)
        };
        let (folder, questions) = engine_without_events("kojast-refused-d", list, |_, _| {})?;
        let is_twice = |answer: &Value| {
            let is_named = answer["refused_folders"]["count"] == 1;
            is_named && answer["pending"] == 0 && count.load(Ordering::SeqCst) == 2
        };
        let named = wait_until(&questions, "refused twice", is_twice);
        // Each question looks at the root, with success.
        let after: Vec<_> = (0..20)
            .map(|_| wait_for(&questions, "live").map(|it| it["refused_folders"]["count"].clone()))
            .collect();
        fs::remove_dir_all(&folder)?;
        assert_eq!(named?["status"], "partial");
        for after in after {
            assert_eq!(after?, 1);
        }
        assert_eq!(count.load(Ordering::SeqCst), 2);
        Ok(())
    }

    /// On a real disk, where the watch of such a folder fails as well as its listing. Both are asked
    /// for again as one.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_that_the_disk_always_refuses_is_listed_twice() -> TestResult {
        use std::os::unix::fs::PermissionsExt;
        let count = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&count);
        let list = move |path: &Path| {
            counted.fetch_add(usize::from(path.ends_with("d")), Ordering::SeqCst);
            crate::lister::list(path)
        };
        let shut = |d: &Path, mode| fs::set_permissions(d, fs::Permissions::from_mode(mode));
        let prepare = |watcher: &mut Watcher, _: &mut Questions| {
            assert!(shut(&watcher.root.disk.join("d"), 0).is_ok());
        };
        let (folder, questions) = engine_without_events("kojast-shut-d", list, prepare)?;
        let is_settled = |answer: &Value| {
            let is_named = answer["refused_folders"]["count"] == 1;
            is_named && answer["pending"] == 0 && count.load(Ordering::SeqCst) >= 2
        };
        let named = wait_until(&questions, "refused again", is_settled);
        // What is asked for has been counted by then, or waits, and so is pending.
        std::thread::sleep(Duration::from_millis(100));
        let after = wait_until(&questions, "refused again", is_settled);
        shut(&folder.join("d"), 0o700)?;
        fs::remove_dir_all(&folder)?;
        named?;
        after?;
        assert_eq!(count.load(Ordering::SeqCst), 2);
        Ok(())
    }

    /// X-W30b-4 and X-W30b-5 on a real disk: the folder above the root is shut while `d` is
    /// listed, or only while it is to be watched. It is open again before anybody looks at the
    /// root, or the owner alone can have seen it shut.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_failed_while_the_folder_above_the_root_was_shut_for_a_moment_is_had() -> TestResult {
        use std::os::unix::fs::PermissionsExt;
        fn shut(above: Option<&Path>, mode: u32) {
            let mode = fs::Permissions::from_mode(mode);
            assert!(above.is_some_and(|above| fs::set_permissions(above, mode).is_ok()));
        }
        let mut wrong = Vec::new();
        for only_watch in [false, true] {
            let (send, listed) = channel();
            let (roots, ds) = (AtomicUsize::new(0), AtomicUsize::new(0));
            let counts = Arc::new((roots, ds));
            let list = move |path: &Path| {
                if !path.ends_with("d") {
                    let listing = crate::lister::list(path);
                    if only_watch && counts.0.fetch_add(1, Ordering::SeqCst) == 0 {
                        shut(path.parent(), 0);
                    }
                    return listing;
                }
                let above = path.parent().and_then(Path::parent);
                if counts.1.fetch_add(1, Ordering::SeqCst) > 0 {
                    return crate::lister::list(path);
                }
                if only_watch {
                    shut(above, 0o700);
                    let listing = crate::lister::list(path);
                    drop(send.send(listing.clone()));
                    return listing;
                }
                shut(above, 0);
                let listing = crate::lister::list(path);
                shut(above, 0o700);
                drop(send.send(listing.clone()));
                listing
            };
            let prepare = |watcher: &mut Watcher, _: &mut Questions| put_f(watcher);
            let name = format!("kojast-moment-{only_watch}-{}/root", std::process::id());
            let (folder, questions) = engine_without_events(&name, list, prepare)?;
            let first = listed.recv_timeout(Duration::from_secs(30));
            shut(folder.parent(), 0o700);
            let healed = wait_until(&questions, "whole", is_whole);
            fs::remove_dir_all(folder.parent().ok_or("no folder above")?)?;
            let is_as_meant = match first? {
                Listing::Names(_) => only_watch,
                Listing::Refused(_) => !only_watch,
                _ => false,
            };
            assert!(is_as_meant, "only the watch: {only_watch}");
            wrong.extend(
                healed
                    .err()
                    .map(|e| format!("only the watch: {only_watch}: {e}")),
            );
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        Ok(())
    }

    /// A name that the system cannot hold and the root are named in one answer, each for its own
    /// reason. That the root is seen again says nothing of the name.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_name_that_cannot_be_held_stays_named_when_the_root_is_seen_again() -> TestResult {
        let list = |path: &Path| match path.ends_with("d") {
            true => Listing::Names(vec![("a/b".into(), seen(Kind::File))]),
            false => crate::lister::list(path),
        };
        let (folder, questions) = engine_without_events("kojast-odd-and-root", list, |_, _| {})?;
        let disk = fs::canonicalize(&folder)?;
        let is_settled = |answer: &Value| answer["state"] == "live" && answer["pending"] == 0;
        let before = wait_until(&questions, "settled", is_settled);
        let_looks_fail(&disk, true);
        let during = json_of(questions.answer("status", usize::MAX));
        let_looks_fail(&disk, false);
        let after = wait_until(&questions, "settled", is_settled);
        fs::remove_dir_all(&folder)?;
        let (before, during, after) = (before?, during?, after?);
        assert_eq!(before["failed_entries"]["count"], 1, "{before}");
        assert_eq!(during["unwatched_folders"]["first"][0]["path"], "");
        for (answer, roots) in [(&before, 0), (&during, 1), (&after, 0)] {
            assert_eq!(answer["status"], "partial", "{answer}");
            assert_eq!(answer["failed_entries"], before["failed_entries"]);
            assert_eq!(answer["unwatched_folders"]["count"], roots, "{answer}");
        }
        Ok(())
    }

    /// A root that was deleted while its folder is still held open.
    #[cfg(windows)]
    #[test]
    fn a_look_at_a_root_that_was_deleted_says_that_it_is_gone() -> TestResult {
        let folder = std::env::temp_dir().join(format!("kojast-deleted-{}", std::process::id()));
        fs::create_dir_all(&folder)?;
        let (_feed, _reader, mut place) = Feed::open(&fs::canonicalize(&folder)?)?;
        fs::remove_dir(&folder)?;
        let error = place.look().err().ok_or("it is still there")?;
        assert!(crate::walk::is_gone(&error), "{error:?}");
        Ok(())
    }

    /// Issue 57. Whatever has it asked for anew, it is named until it is listed, and not after
    /// that.
    #[test]
    fn a_root_that_is_tried_again_stays_named_until_it_is_listed() -> TestResult {
        let again: [fn(&mut Live) -> TestResult; 2] = [
            |live| {
                live.ask_for_root();
                Ok(())
            },
            |live| Ok(live.apply(Event::Lost, |_| Look::Nothing)?),
        ];
        let named = |answer: &Value| answer["unwatched_folders"]["first"][0]["error"].clone();
        for again in again {
            let mut live = root_listed(&[])?;
            live.not_watched(Path::new(""), "full".into());
            assert_says((&live, 0, "a"), "degraded", &["degraded"], 1)?;
            again(&mut live)?;
            let reasons = ["behind", "degraded"];
            let tried = assert_says((&live, 0, "a"), "behind", &reasons, 1)?;
            assert_eq!(named(&tried), "full");
            // It fails, and is asked for once more after a pause.
            let point = std::iter::from_fn(|| live.next_work()).find_map(|work| match work {
                Work::List(_, point) => Some(point),
                _ => None,
            });
            live.listed(
                Path::new(""),
                point.ok_or("not asked for")?,
                Listing::Failed("no".into()),
            )?;
            let tried = assert_says((&live, 0, "a"), "behind", &reasons, 1)?;
            assert_eq!(named(&tried), "full");
            let point = std::iter::from_fn(|| live.next_work()).find_map(|work| match work {
                Work::ListLater(_, point, _) => Some(point),
                _ => None,
            });
            let names = Listing::Names(vec![("a".into(), seen(Kind::File))]);
            live.listed(Path::new(""), point.ok_or("not asked for")?, names)?;
            assert_says((&live, 0, "a"), "live", &[], 1)?;
            // It was watched all the time by now, so an old reason would be a wrong one.
            live.apply(Event::Lost, |_| Look::Nothing)?;
            assert_says((&live, 0, "a"), "behind", &["behind"], 1)?;
        }
        Ok(())
    }

    /// Issue 42. Nobody else would read the changes, and no answer could say so.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_panic_of_the_thread_that_reads_the_feed_ends_the_engine() -> TestResult {
        let (folder, mut watcher, questions, owner, messages) = loose_engine("kojast-feed-panic")?;
        let latest = Arc::clone(&watcher.latest);
        let is_right = std::env::args().count() == 0; // Never.
        let next = move || {
            assert!(is_right, "on purpose");
            Ok(Vec::new())
        };
        let reads = std::thread::spawn(move || {
            crate::watch::read_feed(next, None::<fs::File>, &latest, &owner);
        });
        drop(reads.join()); // Dropped: a panic that nobody caught, which the answer shows.
        let answer = questions.answer("status", usize::MAX);
        fs::remove_dir_all(&folder)?;
        let answer = answer.map(|line| String::from_utf8_lossy(&line).into_owned());
        assert_eq!(answer, None, "answered though nobody reads the changes");
        let ended = watcher.serve(&messages).map_err(|e| e.to_string());
        let error = ended.err().ok_or("no error")?;
        assert!(
            error.contains("reading the changes") && error.contains("on purpose"),
            "{error}"
        );
        Ok(())
    }

    /// Every list of paths, the root, the marker and an error that repeats a request. The
    /// bound is for the line as it is sent.
    #[test]
    fn a_line_shows_no_character_that_misleads_and_keeps_the_value() -> TestResult {
        let mut live = root_listed(&["x\u{202e}y"])?;
        let (path, why) = ("a\u{2066}\u{9b}b", "no\u{202e}\u{7f}");
        live.unwatched.insert(path.into(), why.into());
        live.refused.insert(path.into(), why.into());
        live.failed.insert(path.into(), why.into());
        live.marker = Some(path.into());
        let query = Query {
            text: "",
            sort: Sort::Path,
            limit: 0,
            view: View::All,
            problems: 0,
        };
        let root = Path::new("r\u{200f}");
        let snapshot = Snapshot::of(&live);
        let trust = snapshot.trust(0, 0, Taken::at(root, 1, 9));
        let answer = answer_of(&live, trust, &query)?;
        let status = snapshot.report(0, 0);
        let refusal = Refusal::NotUnderstood(why.into());
        for (line, value) in [
            (
                to_line(&answer, usize::MAX, "")?,
                serde_json::to_value(&answer)?,
            ),
            (
                to_line(&status, usize::MAX, "")?,
                serde_json::to_value(&status)?,
            ),
            (refusal.line(), json!({ "error": refusal.to_string() })),
        ] {
            let line = String::from_utf8(line)?;
            assert!(line.contains(r"\u202e"), "{line:?}");
            assert!(line.trim_end().is_ascii(), "{line:?}");
            assert!(!line.contains('\u{7f}'), "{line:?}");
            assert_eq!(serde_json::from_str::<Value>(&line)?, value);
        }
        let fits = to_line(&answer, usize::MAX, "")?.len() - 1;
        assert!(!to_line(&answer, fits, "")?.starts_with(b"{\"error\""));
        assert!(to_line(&answer, fits - 1, "")?.starts_with(b"{\"error\""));
        Ok(())
    }

    /// The bytes of the protocol, the order of the fields included, and the client makes the
    /// same text of them as the engine would. They are those of version 1 with what version
    /// 2 adds: its number, and `read` before the rows.
    #[test]
    fn each_answer_is_byte_for_byte_that_of_version_1() -> TestResult {
        let mut live = root_listed(&["d"])?;
        live.not_watched(Path::new("d"), "full".into());
        live.refused.insert("d".into(), "no".into());
        live.failed.insert("e".into(), "odd".into());
        live.marker = Some("m".into());
        let query = Query {
            text: "a",
            sort: Sort::Path,
            limit: 1,
            view: View::Tidy,
            problems: 1,
        };
        let one = |path: &str, why: &str| {
            format!(r#"{{"count":1,"first":[{{"path":"{path}","error":"{why}"}}]}}"#)
        };
        let (unwatched, refused, failed) = (one("d", "full"), one("d", "no"), one("e", "odd"));
        let row = r#"{"path":"a","kind":"file","size":null,"modified":0}"#;
        let found = format!(
            r#""total":1,"truncated":false,"limit":1,"view":"tidy","hidden":0,"read":{{"words":["a"]}},"results":[{row}]}}"#
        );

        let taken = Taken::at(Path::new("r"), 1, 9);
        let mut snapshot = Snapshot::of(&live);
        // Since DK-E6 a status names the process and the times of the scan, after the rest.
        snapshot.scan = (Some(5), Some(6));
        let trust = snapshot.trust(2, query.problems, taken);
        let answer = answer_of(&live, trust, &query)?;
        let line = String::from_utf8(to_line(&answer, usize::MAX, "")?)?;
        let head = r#""status":"partial","state":"scanning","reasons":["scanning","degraded","denied","failed"],"pending":3"#;
        let expected = format!(
            r#"{{{head},"unwatched_folders":{unwatched},"root":"r","taken_at":1,"age_seconds":8,"refused_folders":{refused},"failed_entries":{failed},{found}"#
        );
        assert_eq!(line, expected.clone() + "\n");
        let reply: Reply = serde_json::from_str(&line)?;
        let hints = Hints::default();
        assert_eq!(
            reply.to_text(query.sort, hints),
            answer.to_text(query.sort, hints)
        );

        let line = String::from_utf8(to_line(&snapshot.report(2, 1), usize::MAX, "")?)?;
        let expected = format!(
            r#"{{{head},"unwatched_folders":{unwatched},"refused_folders":{refused},"failed_entries":{failed},"entries":2,"marker":"m","events":0,"lost":0,"version":"{}","protocol":2,"process":{},"scan_began":5,"scan_ms":6}}"#,
            env!("CARGO_PKG_VERSION"),
            std::process::id()
        );
        assert_eq!(line, expected + "\n");

        let saved = SavedIndex {
            root: "r".into(),
            taken_at: 1,
            refused: Vec::new(),
            failed: Vec::new(),
            entries: Index::from_rows(live.index().rows().collect())?,
        };
        let mut line = Vec::new();
        search(&saved, &query, 9)?.write_json(&mut line)?;
        let none = r#"{"count":0,"first":[]}"#;
        let expected = format!(
            r#"{{"status":"complete","state":"saved","reasons":[],"pending":null,"unwatched_folders":null,"root":"r","taken_at":1,"age_seconds":8,"refused_folders":{none},"failed_entries":{none},{found}"#
        );
        assert_eq!(String::from_utf8(line)?, expected);
        Ok(())
    }

    /// A name that is not valid Unicode, and its JSON.
    fn odd() -> (OsString, &'static str) {
        #[cfg(unix)]
        return (
            std::os::unix::ffi::OsStringExt::from_vec(vec![b'b', 0xFF]),
            r#"{"bytes":[98,255]}"#,
        );
        #[cfg(windows)]
        return (
            std::os::windows::ffi::OsStringExt::from_wide(&[0x62, 0xD800]),
            r#"{"units":[98,55296]}"#,
        );
    }

    /// As above, for the names that JSON cannot hold as they are, for an engine that has
    /// nothing to warn of, and for its first line.
    #[test]
    fn odd_names_and_a_complete_answer_are_byte_for_byte_those_of_version_1() -> TestResult {
        let (odd, odd_json) = odd();
        let mut live = Live::new();
        let entry = |kind, size, modified| {
            Look::Entry(Entry {
                kind,
                size,
                modified,
            })
        };
        let names = vec![
            (
                "a\u{202e}\u{1}\u{7f}\"".into(),
                entry(Kind::File, Some(5), -1),
            ),
            (odd.clone(), entry(Kind::Link, None, 7)),
        ];
        list(&mut live, "", Listing::Names(names))?;
        let query = Query {
            text: "",
            sort: Sort::Path,
            limit: 0,
            view: View::All,
            problems: 0,
        };
        let snapshot = Snapshot::of(&live);
        let trust = snapshot.trust(0, query.problems, Taken::at(Path::new(&odd), 9, 9));
        let answer = answer_of(&live, trust, &query)?;
        let line = String::from_utf8(to_line(&answer, usize::MAX, "")?)?;
        let none = r#"{"count":0,"first":[]}"#;
        let head = format!(
            r#""status":"complete","state":"live","reasons":[],"pending":0,"unwatched_folders":{none}"#
        );
        let escaped = r#"{"path":"a\u202e\u0001\u007f\"","kind":"file","size":5,"modified":-1}"#;
        let expected = format!(
            r#"{{{head},"root":{odd_json},"taken_at":9,"age_seconds":0,"refused_folders":{none},"failed_entries":{none},"total":2,"truncated":false,"limit":0,"view":"all","hidden":0,"read":{{}},"results":[{escaped},{{"path":{odd_json},"kind":"link","size":null,"modified":7}}]}}"#
        );
        assert_eq!(line, expected + "\n");
        let reply: Reply = serde_json::from_str(&line)?;
        let hints = Hints::default();
        assert_eq!(
            reply.to_text(query.sort, hints),
            answer.to_text(query.sort, hints)
        );

        let line = String::from_utf8(to_line(&snapshot.report(0, 0), usize::MAX, "")?)?;
        let expected = format!(
            r#"{{{head},"refused_folders":{none},"failed_entries":{none},"entries":2,"marker":null,"events":0,"lost":0,"version":"{}","protocol":2,"process":{}}}"#,
            env!("CARGO_PKG_VERSION"),
            std::process::id()
        );
        assert_eq!(line, expected + "\n");

        let line = String::from_utf8(hello(
            Path::new("a\u{202e}\u{1}"),
            Path::new(&odd),
            PROTOCOL,
        )?)?;
        let expected = format!(
            r#"{{"watching":"a\u202e\u0001","resolved":{odd_json},"protocol":2,"version":"{}"}}"#,
            env!("CARGO_PKG_VERSION")
        );
        assert_eq!(line, expected + "\n");
        Ok(())
    }

    /// All are counted and the first ten are named, in each of the three lists.
    #[test]
    fn a_long_list_of_problems_is_counted_and_cut() -> TestResult {
        let mut live = root_listed(&[])?;
        let names: Vec<String> = (10..21).map(|n| n.to_string()).collect();
        for name in &names {
            live.unwatched.insert(name.into(), "no".into());
            live.refused.insert(name.into(), "no".into());
            live.failed.insert(name.into(), "no".into());
        }
        let reasons = ["degraded", "denied", "failed"];
        let answer = assert_says((&live, 0, "a"), "degraded", &reasons, 1)?;
        for list in ["unwatched_folders", "refused_folders", "failed_entries"] {
            let first = answer[list]["first"].as_array().ok_or("no list")?;
            let first: Vec<_> = first.iter().filter_map(|p| p["path"].as_str()).collect();
            assert_eq!(answer[list]["count"], 11, "{list}");
            assert_eq!(first, names[..10], "{list}");
        }
        Ok(())
    }
}
