//! The thread that owns the index: takes what comes in, applies it, and answers questions.
//! It does the input and output that `live.rs` asks for; the rules about what is newer than
//! what are there. `watch.rs` starts it and everything that sends to it.
//!
//! All other threads only send messages, which arrive in one queue, so batches of the feed
//! are applied in order. Listings of different folders arrive in any order; each has its
//! own point in the feed.
//!
//! Questions do not stand in that queue: after each question the owner takes messages for
//! about as long as the question took (`inbox.rs`). So an answer can come before the events
//! that were there first. It then says `behind`, because those are counted before they are
//! sent. The owner makes an answer into bytes, since it borrows from the index, and never
//! waits for whoever asked.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use kojast_core::live::{Event, Listing, Live, Look, Work};
use kojast_core::{Stop, Stopped, Wanted, fault};

use crate::answer::search_trusting;
use crate::feed::{Feed, is_spelled_so};
use crate::inbox::{self, Inbox, Next};
use crate::lister::{Listers, usual_count};
use crate::pool::Pool;
use crate::protocol::{
    Following, Problems, Refusal, Report, Request, State, Taken, Trust, to_line,
};
#[cfg(feature = "shadow-mode")]
use crate::shadow;
use crate::walk::{is_gone, look, not_seen};
use crate::{Error, Problem, Query, unix_seconds};

pub(crate) enum Message {
    /// A batch from the feed, or why there will be no more.
    Feed(io::Result<Vec<u8>>),
    /// A listing of the folder, or that its lister panicked.
    Listed(PathBuf, u64, Result<Listing, Error>),
    /// Our own input has ended and all of it is answered, or it broke, or our output. Not
    /// sent by an engine that serves others.
    InputEnded(Result<(), Error>),
}

/// A line that wants an answer.
pub(crate) struct Question {
    pub line: String,
    /// The largest answer, in bytes.
    pub bound: usize,
    /// For the answer, with the end of its line. If nobody waits for it any more, it is
    /// dropped.
    pub reply: Sender<Vec<u8>>,
}

pub(crate) type Post = inbox::Post<Message, Question>;

/// Asks the owner of the index and waits for the answer. `None` if the owner is gone.
pub(crate) fn question(post: &Post, line: String, bound: usize) -> Option<Vec<u8>> {
    let (reply, answer) = channel();
    let asked = post.ask(Question { line, bound, reply });
    // Dropped: it can only mean that the owner is gone, which is what `None` says.
    asked.then(|| answer.recv().ok()).flatten()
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

/// How many blocks are packed in one step, for which a question may have to wait: about 10 ms
/// (`docs/decisions.md`, K62).
const PACKED_AT_ONCE: usize = 32;

/// How long a search may take (`docs/decisions.md`, K69). Nothing is applied meanwhile, and
/// nobody else is answered.
const SEARCH_PATIENCE: Duration = Duration::from_secs(5);

pub(crate) struct Watcher {
    root: Root,
    feed: Feed,
    pub live: Live,
    listers: Listers,
    /// As many as there are listers, with the thread that owns the index.
    searchers: Pool,
    /// Batches read from the feed and not applied yet.
    unapplied: Arc<AtomicUsize>,
    /// Since when the root is left alone, or when it was last asked for since then.
    root_alone_since: Option<Instant>,
    age: Age,
    /// [`SEARCH_PATIENCE`], but for a test.
    patience: Duration,
    /// Said when an answer is too large; see [`Refusal`](crate::protocol::Refusal).
    or_else: String,
    /// When a question has read the state and not begun to search.
    #[cfg(test)]
    amid_question: crate::snapshot::Hook,
    #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
    fault: every_fiftieth::Fault,
}

impl Watcher {
    /// Of a root that `feed` watches already, with nothing listed yet. `started` is when
    /// the scan began, in seconds, and `unapplied` counts what the feed has sent.
    pub fn new(
        root: Root,
        feed: Feed,
        listers: Listers,
        unapplied: Arc<AtomicUsize>,
        started: i64,
        or_else: String,
    ) -> Result<Self, Error> {
        #[cfg(not(feature = "shadow-mode"))]
        let live = Live::new();
        #[cfg(feature = "shadow-mode")]
        let live = shadow::live()?;
        Ok(Watcher {
            root,
            feed,
            live,
            listers,
            searchers: Pool::new(usual_count())?,
            unapplied,
            root_alone_since: None,
            age: Age(started),
            patience: SEARCH_PATIENCE,
            or_else,
            #[cfg(test)]
            amid_question: Default::default(),
            #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
            fault: every_fiftieth::Fault::new(),
        })
    }

    /// Until an error, or until our own input has ended.
    pub fn serve(&mut self, mut inbox: Inbox<Message, Question>) -> Result<(), Error> {
        self.do_work()?;
        loop {
            self.ask_for_root()?;
            let begin = Instant::now();
            match inbox.take() {
                Some(Next::Question(question)) => {
                    self.check_root()?;
                    let answer = self.answer(&question.line, question.bound)?;
                    #[cfg(feature = "shadow-mode")]
                    shadow::agreed(&self.live)?;
                    // Dropped: who does not wait for it any more has left.
                    drop(question.reply.send(answer));
                }
                Some(Next::Message(Message::Feed(batch))) => {
                    if batch.is_err() {
                        self.check_root()?; // Says it better if the root is gone.
                    }
                    self.apply(&batch.map_err(|e| self.broken("read the changes of", e))?)?;
                    self.unapplied.fetch_sub(1, Ordering::SeqCst);
                }
                Some(Next::Message(Message::Listed(folder, point, listing))) => {
                    self.listed(&folder, point, listing?)?;
                }
                Some(Next::Message(Message::InputEnded(how))) => return how,
                None => {
                    // Only now, so whatever comes waits for one step at the most, and an engine
                    // that has much to do does not look at every block each time (K124).
                    let is_packing = self.live.pack_some(PACKED_AT_ONCE)?;
                    // If it is live now, it is until something comes.
                    let state = trust(&self.live, self.unapplied(), 1, ()).state;
                    let root = self.root_alone_since.map(|_| ROOT_PAUSE);
                    let waited = inbox.wait(is_packing.then_some(Duration::ZERO).or(root));
                    waited.map_err(|_| Error::Worker("all of them ended".into()))?;
                    self.age.taken_at(state, unix_seconds(SystemTime::now())?);
                }
            }
            // In a check the owner is hardly ever idle, so it packs after each turn too.
            #[cfg(feature = "shadow-mode")]
            self.live
                .pack_some(PACKED_AT_ONCE)
                .map_err(Error::from)
                .and_then(|_| shadow::agreed(&self.live))?;
            // Nothing was in hand after a wait, and then this says nothing.
            inbox.took(begin.elapsed());
            if self.live.root_is_gone {
                let gone = io::Error::from(io::ErrorKind::NotFound);
                return Err(self.broken("keep watching", gone));
            }
        }
    }

    fn unapplied(&self) -> usize {
        self.unapplied.load(Ordering::SeqCst)
    }

    /// Applies one batch, record by record: watching or forgetting a folder because
    /// of one event decides what the next record means. An empty batch means something
    /// too, see `feed.rs`.
    fn apply(&mut self, mut batch: &[u8]) -> Result<(), Error> {
        loop {
            let events = self.feed.next_events(&mut batch);
            for event in events.map_err(|e| self.broken("understand the changes of", e))? {
                #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
                if self.fault.ignores(&event) {
                    continue;
                }
                // Another folder may have its path by now.
                let is_about_root = matches!(&event, Event::Name(path, _) if path == Path::new(""));
                let disk = &self.root.disk;
                self.live.apply(event, |path| look_for(&disk.join(path)))?;
                if is_about_root {
                    self.check_root()?; // Before its path is watched and listed again.
                }
                self.do_work()?;
            }
            if batch.is_empty() {
                return Ok(());
            }
        }
    }

    fn listed(&mut self, folder: &Path, point: u64, listing: Listing) -> Result<(), Error> {
        self.listers.taken()?;
        if fault::WATCHED_LAST {
            self.watch(folder);
        }
        self.live.listed(folder, point, listing)?;
        self.do_work()
    }

    fn watch(&mut self, folder: &Path) {
        if let Err(e) = self.try_watch(folder)
            && !is_gone(&e)
        {
            // One that is closed by now is not named.
            self.live.not_watched(folder, e.to_string());
        }
    }

    fn try_watch(&mut self, folder: &Path) -> io::Result<()> {
        #[cfg(test)]
        tests::fail_on_purpose(&self.root.disk, folder)?;
        self.feed.watch(folder)
    }

    /// Asks for news of the root that the feed does not deliver. An error if it is gone.
    fn check_root(&mut self) -> Result<(), Error> {
        let news = self.feed.check_root();
        if let Some(event) = news.map_err(|e| self.broken("keep watching", e))? {
            let disk = &self.root.disk;
            self.live.apply(event, |path| look_for(&disk.join(path)))?;
            self.do_work()?;
        }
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
        if self.live.root_is_open() && self.try_watch(Path::new("")).is_err() {
            return Ok(()); // Named already.
        }
        self.live.ask_for_root();
        self.do_work()
    }

    fn do_work(&mut self) -> Result<(), Error> {
        while let Some(work) = self.live.next_work() {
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
        Ok(())
    }

    /// The line that answers `line`, of at most `bound` bytes.
    fn answer(&mut self, line: &str, bound: usize) -> Result<Vec<u8>, Error> {
        #[cfg(feature = "shadow-mode")]
        if line == shadow::COMPARE {
            return Ok(shadow::compare(&self.live));
        }
        match Request::read(line) {
            Ok(Request::Search(request)) => self.search(&(&request).into(), bound),
            Ok(Request::Status(request)) => self.status(request.problems, bound),
            Err(refusal) => Ok(refusal.line()),
        }
    }

    fn status(&self, problems: usize, bound: usize) -> Result<Vec<u8>, Error> {
        let status = report(&self.live, self.unapplied(), problems);
        to_line(&status, bound, &self.or_else)
    }

    fn search(&mut self, query: &Query, bound: usize) -> Result<Vec<u8>, Error> {
        // Read once: the age must go by the same state as the one that is said.
        let unapplied = self.unapplied();
        let state = trust(&self.live, unapplied, 1, ()).state;
        let now = unix_seconds(SystemTime::now())?;
        let taken = Taken::at(&self.root.shown, self.age.taken_at(state, now), now);
        let trust = trust(&self.live, unapplied, query.problems, taken);
        #[cfg(test)]
        self.amid_question.call();
        let wanted = match Wanted::new(query) {
            Ok(wanted) => wanted,
            Err(why) => return Ok(Refusal::TooManyWords(why).line()),
        };
        let (begin, patience) = (Instant::now(), self.patience);
        let stop: Stop = Arc::new(move || begin.elapsed() >= patience);
        let index = self.live.index();
        match search_trusting(index, trust, query, &wanted, &self.searchers, &stop) {
            Ok(found) => to_line(&found, bound, &self.or_else),
            Err(Stopped::Asked) => Ok(Refusal::SearchStopped(patience.as_secs()).line()),
            // A thread of the search has failed, which ends the engine as with a lister.
            Err(why) => Err(Error::Search(why)),
        }
    }

    fn broken(&self, doing: &'static str, error: io::Error) -> Error {
        Error::io(doing, &self.root.shown, error)
    }
}

/// The last moment, in seconds, at which the index was live: then it had everything. At
/// first the start of the scan, before which nobody was looking.
struct Age(i64);

impl Age {
    /// How old an answer has to say it is that is given `now` in this state.
    fn taken_at(&mut self, state: State, now: i64) -> i64 {
        if state == State::Live {
            self.0 = now;
        }
        self.0
    }
}

/// How far the index can be trusted. `unapplied` batches of the feed wait to be applied.
/// Each list names `most` paths, or all if that is 0.
fn trust<T>(live: &Live, unapplied: usize, most: usize, taken: T) -> Trust<T> {
    let following = Following {
        scanned: live.scanned,
        pending: live.waiting() + unapplied,
        unwatched: problems(&live.unwatched, most),
    };
    let refused = problems(&live.refused, most);
    Trust::judge(
        Some(following),
        refused,
        problems(&live.failed, most),
        taken,
    )
}

/// The answer to `status`.
fn report(live: &Live, unapplied: usize, most_problems: usize) -> Report {
    let marker = live.marker.as_ref();
    Report {
        trust: trust(live, unapplied, most_problems, ()),
        marker: marker.map(|name| name.to_string_lossy().into_owned()),
        events: live.events,
        lost: live.lost,
        entries: live.index().len(),
    }
}

fn problems(all: &BTreeMap<PathBuf, String>, most: usize) -> Problems {
    let problem = |(path, error): (&PathBuf, &String)| Problem {
        path: path.clone(),
        error: error.clone(),
    };
    Problems::of(all.iter().map(problem), most)
}

/// What has the name `path` now. An event can give a name that is no longer the right
/// one and still leads to something; a listing cannot.
fn look_for(path: &Path) -> Look {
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
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    #[cfg(any(target_os = "linux", windows))]
    use std::sync::mpsc::Receiver;
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use kojast_core::Caller;
    use kojast_core::live::{Change, Event, Listing, Live, Look, Work};
    use serde_json::{Value, json};

    use super::{
        Age, Feed, Inbox, Listers, Message, Post, Query, Refusal, Root, State, Stop, Taken, Trust,
        Wanted, Watcher, question, report, search_trusting, to_line, trust,
    };
    use crate::protocol::{PROTOCOL, hello};
    use crate::threads::start;
    use crate::{Answer, Entry, Hints, Index, Kind, Reply, SavedIndex, Sort, View, search};

    type TestResult = Result<(), Box<dyn Error>>;

    /// The root of the one engine whose root cannot be watched, and how many more times.
    static NOT_WATCHED: Mutex<Option<(PathBuf, usize)>> = Mutex::new(None);

    /// An error if `folder` is the root of that engine. No system can be made to give one
    /// for a root that can be listed and that the test can put right again.
    pub fn fail_on_purpose(root: &Path, folder: &Path) -> std::io::Result<()> {
        if folder == Path::new("")
            && let Ok(mut not_watched) = NOT_WATCHED.lock()
            && let Some((of, times)) = not_watched.as_mut()
            && of.as_path() == root
            && *times > 0
        {
            *times -= 1;
            return Err(std::io::Error::other("on purpose"));
        }
        Ok(())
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
        let taken_at = Age(1).taken_at(trust(live, unapplied, 1, ()).state, 9);
        let taken = Taken::at(Path::new("r"), taken_at, 9);
        let trust = trust(live, unapplied, query.problems, taken);
        let answer = answer_of(live, trust, &query)?;
        let answer = serde_json::to_value(answer)?;
        let is_complete = reasons.is_empty();
        let expected = if is_complete { "complete" } else { "partial" };
        assert_eq!(answer["status"], expected, "{answer}");
        assert_eq!(answer["state"], state, "{answer}");
        assert_eq!(answer["reasons"], json!(reasons), "{answer}");
        assert_eq!(answer["results"].as_array().map(Vec::len), Some(found));
        let status = serde_json::to_value(report(live, unapplied, 10))?;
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
        let (mut feed, mut reader) = Feed::open(&disk)?;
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
        let mut watcher = Watcher::new(root, feed, listers, Arc::default(), 0, String::new())?;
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
        let (mut feed, mut reader) = Feed::open(&disk)?;
        start(move || while reader.next().is_ok() {})?;
        feed.watch(Path::new(""))?;
        let (post, inbox) = Inbox::new();
        let list_post = post.clone();
        let list = |path: &Path| {
            assert!(!path.ends_with("bad one"), "on purpose");
            crate::lister::list(path)
        };
        let hand_over =
            move |folder, point, listing| list_post.send(Message::Listed(folder, point, listing));
        let listers = Listers::start_with(2, &disk, list, hand_over)?;
        let root = Root {
            shown: folder.clone(),
            disk,
        };
        let mut watcher = Watcher::new(root, feed, listers, Arc::default(), 0, String::new())?;
        let (send, ended) = channel();
        start(move || drop(send.send(watcher.serve(inbox).map_err(|e| e.to_string()))))?;
        let ended = ended.recv_timeout(Duration::from_secs(30));
        drop(post); // Until here somebody could still send, so that is not why it ended.
        fs::remove_dir_all(&folder)?;
        let error = ended.map_err(|e| format!("the engine goes on: {e}"))?.err();
        let error = error.ok_or("no error")?;
        assert!(
            error.contains("bad one") && error.contains("on purpose"),
            "{error}"
        );
        Ok(())
    }

    /// K74. The index cannot say where such an entry is, so no answer could be right. No
    /// system lists a name with a separator in it; a mistake in this program could. K88: nor one
    /// that is longer than a block.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn an_entry_that_has_no_place_in_the_index_ends_the_engine() -> TestResult {
        for (name, why) in [("nowhere/x", "nowhere"), (&"x".repeat(60_001), "too long")] {
            let name = OsString::from(name);
            let list = move |_: &Path| Listing::Names(vec![(name.clone(), seen(Kind::File))]);
            let (folder, _post, ended) = engine_until_it_ends("kojast-misfit", list, |_| {})?;
            let ended = ended.recv_timeout(Duration::from_secs(10));
            fs::remove_dir_all(&folder)?;
            let error = ended.map_err(|e| format!("the engine goes on: {e}"))?.err();
            let error = error.ok_or("no error")?;
            assert!(error.contains(why), "{:.200}", error);
        }
        Ok(())
    }

    #[cfg(any(target_os = "linux", windows))]
    fn engine_without_events(
        name: &str,
        list: impl Fn(&Path) -> Listing + Clone + Send + 'static,
        prepare: impl FnOnce(&mut Watcher),
    ) -> Result<(PathBuf, Post), Box<dyn Error>> {
        let (folder, post, _) = engine_until_it_ends(name, list, prepare)?;
        Ok((folder, post))
    }

    /// How an engine ended.
    type How = Result<(), String>;

    /// An engine over a new folder that holds the folder `d`, and how it ends. No event
    /// reaches it. `prepare` is called before it starts.
    #[cfg(any(target_os = "linux", windows))]
    fn engine_until_it_ends(
        name: &str,
        list: impl Fn(&Path) -> Listing + Clone + Send + 'static,
        prepare: impl FnOnce(&mut Watcher),
    ) -> Result<(PathBuf, Post, Receiver<How>), Box<dyn Error>> {
        let folder = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        fs::create_dir_all(folder.join("d"))?;
        let disk = fs::canonicalize(&folder)?;
        let (mut feed, mut reader) = Feed::open(&disk)?;
        start(move || while reader.next().is_ok() {})?;
        feed.watch(Path::new(""))?;
        let (post, inbox) = Inbox::new();
        let list_post = post.clone();
        let hand_over =
            move |folder, point, listing| list_post.send(Message::Listed(folder, point, listing));
        let listers = Listers::start_with(1, &disk, list, hand_over)?;
        let root = Root {
            shown: folder.clone(),
            disk,
        };
        let mut watcher = Watcher::new(root, feed, listers, Arc::default(), 0, String::new())?;
        prepare(&mut watcher);
        let (send, ended) = channel();
        start(move || drop(send.send(watcher.serve(inbox).map_err(|e| e.to_string()))))?;
        Ok((folder, post, ended))
    }

    /// K69. The answer says so and has no rows, and the next question is answered.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_search_that_takes_too_long_is_an_error_line_and_the_engine_goes_on() -> TestResult {
        let prepare = |watcher: &mut Watcher| watcher.patience = Duration::ZERO;
        let list = crate::lister::list;
        let (folder, post) = engine_without_events("kojast-slow-search", list, prepare)?;
        let live = wait_for(&post, "live");
        let mut answers = [r#"{"search":"d"}"#, r#"{"search":"","view":"tidy"}"#]
            .map(|line| question(&post, line.into(), usize::MAX));
        let after = wait_for(&post, "live");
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
        let prepare = |watcher: &mut Watcher| {
            watcher.amid_question.set(move || {
                let _ = held.send(()); // The test may have ended.
                drop(may_go_on.lock().map(|may| may.recv_timeout(2 * limit)));
            });
        };
        let (folder, post) = engine_without_events("kojast-held-question", list, prepare)?;
        let (send, answers) = channel();
        let (asking, waiting) = (post.clone(), send.clone());
        let line = r#"{"search":"","problems":1}"#.to_string();
        start(move || {
            let answer = question(&asking, line, usize::MAX);
            drop(send.send(answer.ok_or_else(|| "the engine ended".to_string())));
        })?;
        is_held.recv_timeout(limit)?;
        list_d.send(())?;
        start(move || {
            let settled = wait_for(&post, "live").map_err(|e| e.to_string());
            drop(waiting.send(settled.map(|status| status.to_string().into_bytes())));
        })?;
        let settled = answers.recv_timeout(limit);
        go_on.send(())?;
        let held = answers.recv_timeout(limit);
        fs::remove_dir_all(&folder)?;
        settled.map_err(|_| "the held question holds up the engine")??;
        let held: Value = serde_json::from_slice(&held??)?;
        assert_eq!(
            (&held["state"], &held["total"]),
            (&json!("scanning"), &json!(1))
        );
        Ok(())
    }

    /// An engine that is not started, over an empty folder, whose index has the folder `d` with
    /// 40,000 files and was changed as often as it has entries, so it is loose: some 80 blocks.
    #[cfg(any(target_os = "linux", windows))]
    fn loose_engine(name: &str) -> Result<(PathBuf, Watcher), Box<dyn Error>> {
        let folder = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        fs::create_dir_all(&folder)?;
        let disk = fs::canonicalize(&folder)?;
        let (feed, _) = Feed::open(&disk)?;
        let listers = Listers::start_with(1, &disk, |_| Listing::Gone, |_, _, _| true)?;
        let root = Root {
            shown: folder.clone(),
            disk,
        };
        let mut watcher = Watcher::new(root, feed, listers, Arc::default(), 0, String::new())?;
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
        Ok((folder, watcher))
    }

    /// A change of the index and a question fall between every two steps.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn answers_are_right_between_the_steps_of_packing() -> TestResult {
        let (folder, mut watcher) = loose_engine("kojast-steps")?;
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
            for (text, sort) in [("file", "path"), ("\"e 39\"", "path"), ("", "size")] {
                let line = json!({"search": text, "sort": sort, "limit": 0, "view": "all"});
                let answer = watcher.answer(&line.to_string(), usize::MAX)?;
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
        let (folder, mut watcher) = loose_engine("kojast-loose")?;
        let was_loose = watcher.live.index().is_loose();
        let limit = Instant::now() + Duration::from_secs(30);
        let mut found = Vec::new();
        while found.is_empty() || watcher.live.index().is_loose() && Instant::now() < limit {
            let (post, inbox) = Inbox::new();
            let (send, answers) = channel();
            start(move || {
                let line = r#"{"search":"file 3999","limit":3}"#.into();
                drop(send.send(question(&post, line, usize::MAX)));
                post.send(Message::InputEnded(Ok(())));
            })?;
            watcher.serve(inbox)?;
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
    fn wait_for(post: &Post, state: &str) -> Result<Value, Box<dyn Error>> {
        let limit = Instant::now() + Duration::from_secs(30);
        loop {
            let line = "status".to_string();
            let answer = question(post, line, usize::MAX).ok_or("the engine ended")?;
            let answer: Value = serde_json::from_slice(&answer)?;
            if answer["state"] == state {
                return Ok(answer);
            }
            if Instant::now() > limit {
                return Err(format!("not {state}: {answer}").into());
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
        let (folder, post) = engine_without_events("kojast-root-given-up", list, |_| {})?;
        let named = wait_for(&post, "degraded")?;
        assert_eq!(named["unwatched_folders"]["count"], 1, "{named}");
        is_failing.store(false, Ordering::SeqCst);
        let healthy = wait_for(&post, "live");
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
        let (folder, post) = engine_without_events("kojast-silent-root", list, |_| {})?;
        let fifth = listed.recv_timeout(Duration::from_secs(30));
        let healthy = fifth.is_ok().then(|| wait_for(&post, "live"));
        fs::remove_dir_all(&folder)?;
        let healthy = healthy.ok_or("the owner slept on")??;
        assert_eq!(healthy["entries"], 1, "{healthy}");
        Ok(())
    }

    /// The root could not be watched and was listed all the same, so it was not given up.
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn a_root_that_could_not_be_watched_is_live_when_it_can_be() -> TestResult {
        let prepare = |watcher: &mut Watcher| {
            watcher.live.not_watched(Path::new(""), "on purpose".into());
        };
        let name = "kojast-unwatched-root";
        let (folder, post) = engine_without_events(name, crate::lister::list, prepare)?;
        let healthy = wait_for(&post, "live");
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
        let prepare = |watcher: &mut Watcher| {
            if let Ok(mut not_watched) = NOT_WATCHED.lock() {
                *not_watched = Some((watcher.root.disk.clone(), 3));
            }
        };
        let (folder, post) = engine_without_events("kojast-no-root-watch", list, prepare)?;
        let healthy = wait_for(&post, "live");
        fs::remove_dir_all(&folder)?;
        assert_eq!(healthy?["entries"], 1);
        let is_d: Vec<bool> = listed.try_iter().map(|path| path.ends_with("d")).collect();
        assert_eq!(is_d, [false, true, false, true], "the root and `d`, twice");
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
        let trust = trust(&live, 0, 0, Taken::at(root, 1, 9));
        let answer = answer_of(&live, trust, &query)?;
        let status = report(&live, 0, 0);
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

    /// The bytes of version 1 of the protocol, the order of the fields included, and the
    /// client makes the same text of them as the engine would.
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
            r#""total":1,"truncated":false,"limit":1,"view":"tidy","hidden":0,"results":[{row}]}}"#
        );

        let taken = Taken::at(Path::new("r"), 1, 9);
        let trust = trust(&live, 2, query.problems, taken);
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

        let line = String::from_utf8(to_line(&report(&live, 2, 1), usize::MAX, "")?)?;
        let expected = format!(
            r#"{{{head},"unwatched_folders":{unwatched},"refused_folders":{refused},"failed_entries":{failed},"entries":2,"marker":"m","events":0,"lost":0}}"#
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
        let trust_of = |taken| trust(&live, 0, query.problems, taken);
        let trust = trust_of(Taken::at(Path::new(&odd), 9, 9));
        let answer = answer_of(&live, trust, &query)?;
        let line = String::from_utf8(to_line(&answer, usize::MAX, "")?)?;
        let none = r#"{"count":0,"first":[]}"#;
        let head = format!(
            r#""status":"complete","state":"live","reasons":[],"pending":0,"unwatched_folders":{none}"#
        );
        let escaped = r#"{"path":"a\u202e\u0001\u007f\"","kind":"file","size":5,"modified":-1}"#;
        let expected = format!(
            r#"{{{head},"root":{odd_json},"taken_at":9,"age_seconds":0,"refused_folders":{none},"failed_entries":{none},"total":2,"truncated":false,"limit":0,"view":"all","hidden":0,"results":[{escaped},{{"path":{odd_json},"kind":"link","size":null,"modified":7}}]}}"#
        );
        assert_eq!(line, expected + "\n");
        let reply: Reply = serde_json::from_str(&line)?;
        let hints = Hints::default();
        assert_eq!(
            reply.to_text(query.sort, hints),
            answer.to_text(query.sort, hints)
        );

        let line = String::from_utf8(to_line(&report(&live, 0, 0), usize::MAX, "")?)?;
        let expected = format!(
            r#"{{{head},"refused_folders":{none},"failed_entries":{none},"entries":2,"marker":null,"events":0,"lost":0}}"#
        );
        assert_eq!(line, expected + "\n");

        let line = String::from_utf8(hello(
            Path::new("a\u{202e}\u{1}"),
            Path::new(&odd),
            PROTOCOL,
        )?)?;
        let expected =
            format!(r#"{{"watching":"a\u202e\u0001","resolved":{odd_json},"protocol":1}}"#);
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

    /// An index was as the disk is at the last moment at which it was live, and it has
    /// not become older than that.
    #[test]
    fn an_answer_is_as_old_as_the_last_moment_the_index_was_live() {
        let mut age = Age(100);
        assert_eq!(age.taken_at(State::Scanning, 105), 100);
        assert_eq!(age.taken_at(State::Live, 110), 110);
        assert_eq!(age.taken_at(State::Live, 5000), 5000);
        assert_eq!(age.taken_at(State::Behind, 5003), 5000);
        assert_eq!(age.taken_at(State::Degraded, 5004), 5000);
        assert_eq!(age.taken_at(State::Live, 5005), 5005);
        // Folders never watched: nobody knows what happened there since the start.
        let mut age = Age(100);
        assert_eq!(age.taken_at(State::Degraded, 105), 100);
    }
}
