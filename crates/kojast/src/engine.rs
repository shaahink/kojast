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
use std::time::{Instant, SystemTime};

use crate::answer::{Query, Searched, search_trusting};
use crate::feed::{Feed, is_spelled_so};
use crate::inbox::{self, Inbox, Next};
use crate::lister::Listers;
use crate::live::{Event, Listing, Live, Look, Work};
use crate::protocol::{
    Answer, DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Following, Problems, Report, Request,
    Sort, State, StatusRequest, Trust, error_line, to_line,
};
use crate::walk::{is_gone, look};
use crate::{Error, Problem, fault, unix_seconds};

pub(crate) enum Message {
    /// A batch from the feed, or why there will be no more.
    Feed(io::Result<Vec<u8>>),
    Listed(PathBuf, u64, Listing),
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

/// Where the root is.
pub(crate) struct Root {
    /// As answers show it.
    pub shown: PathBuf,
    /// As the disk is read; see `folder_on_disk` in `walk.rs`.
    pub disk: PathBuf,
}

pub(crate) struct Watcher {
    root: Root,
    feed: Feed,
    live: Live,
    listers: Listers,
    /// Batches read from the feed and not applied yet.
    unapplied: Arc<AtomicUsize>,
    age: Age,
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
    ) -> Self {
        Watcher {
            root,
            feed,
            live: Live::new(),
            listers,
            unapplied,
            age: Age(started),
            #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
            fault: every_fiftieth::Fault::new(),
        }
    }

    /// Until an error, or until our own input has ended.
    pub fn serve(&mut self, mut inbox: Inbox<Message, Question>) -> Result<(), Error> {
        self.do_work()?;
        loop {
            let begin = Instant::now();
            match inbox.take() {
                Some(Next::Question(question)) => {
                    self.check_root()?;
                    let answer = self.answer(&question.line, question.bound)?;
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
                    self.listed(&folder, point, listing)?;
                }
                Some(Next::Message(Message::InputEnded(how))) => return how,
                None => {
                    // If it is live now, it is until something comes.
                    let state = trust(&self.live, self.unapplied(), 1).state;
                    let waited = inbox.wait();
                    waited.map_err(|_| Error::Worker("all of them ended".into()))?;
                    self.age.taken_at(state, unix_seconds(SystemTime::now())?);
                }
            }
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
                self.live.apply(event, |path| look_for(&disk.join(path)));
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
        self.live.listed(folder, point, listing);
        self.do_work()
    }

    fn watch(&mut self, folder: &Path) {
        if let Err(e) = self.feed.watch(folder)
            && !is_gone(&e)
        {
            self.live.not_watched(folder, e.to_string());
        }
    }

    /// Asks for news of the root that the feed does not deliver. An error if it is gone.
    fn check_root(&mut self) -> Result<(), Error> {
        let news = self.feed.check_root();
        if let Some(event) = news.map_err(|e| self.broken("keep watching", e))? {
            let disk = &self.root.disk;
            self.live.apply(event, |path| look_for(&disk.join(path)));
            self.do_work()?;
        }
        Ok(())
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
            }
        }
        Ok(())
    }

    /// The line that answers `line`, of at most `bound` bytes.
    fn answer(&mut self, line: &str, bound: usize) -> Result<Vec<u8>, Error> {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.starts_with('{') {
            let not_understood =
                |why: String| Ok(error_line(&format!("request not understood: {why}")));
            // Which form it is has to be known first, else no error could name the field
            // that is wrong.
            let form = serde_json::from_str::<serde_json::Value>(line);
            if form.is_ok_and(|form| form.get("status").is_some()) {
                return match serde_json::from_str::<StatusRequest>(line) {
                    Ok(request) if request.status => self.status(request.problems, bound),
                    Ok(_) => not_understood("status can only be true".into()),
                    Err(e) => not_understood(e.to_string()),
                };
            }
            return match serde_json::from_str::<Request>(line) {
                Ok(request) => {
                    let query = Query {
                        text: &request.search,
                        sort: request.sort,
                        limit: request.limit,
                        view: request.view,
                        problems: request.problems,
                    };
                    self.search(&query, bound)
                }
                Err(e) => not_understood(e.to_string()),
            };
        }
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        match command {
            "status" => self.status(DEFAULT_PROBLEMS, bound),
            "search" => {
                let query = Query {
                    text: rest,
                    sort: Sort::Path,
                    limit: DEFAULT_LIMIT,
                    view: DEFAULT_VIEW,
                    problems: DEFAULT_PROBLEMS,
                };
                self.search(&query, bound)
            }
            _ => Ok(error_line(&format!("unknown command {command:?}"))),
        }
    }

    fn status(&self, problems: usize, bound: usize) -> Result<Vec<u8>, Error> {
        to_line(&report(&self.live, self.unapplied(), problems), bound)
    }

    fn search(&mut self, query: &Query, bound: usize) -> Result<Vec<u8>, Error> {
        let trust = trust(&self.live, self.unapplied(), query.problems);
        let now = unix_seconds(SystemTime::now())?;
        let taken_at = self.age.taken_at(trust.state, now);
        let found = find(&self.live, trust, &self.root.shown, taken_at, query, now);
        to_line(&found, bound)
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
fn trust(live: &Live, unapplied: usize, most: usize) -> Trust {
    let following = Following {
        scanned: live.scanned,
        pending: live.waiting() + unapplied,
        unwatched: problems(&live.unwatched, most),
    };
    let refused = problems(&live.refused, most);
    Trust::judge(Some(following), refused, problems(&live.failed, most))
}

/// The answer to `status`.
fn report(live: &Live, unapplied: usize, most_problems: usize) -> Report {
    let marker = live.marker.as_ref();
    Report {
        trust: trust(live, unapplied, most_problems),
        marker: marker.map(|name| name.to_string_lossy().into_owned()),
        events: live.events,
        lost: live.lost,
        entries: live.entries.len(),
    }
}

/// The answer to `search`. It borrows from the index: nothing is applied until it is
/// turned into bytes.
fn find<'a>(
    live: &'a Live,
    trust: Trust,
    root: &'a Path,
    taken_at: i64,
    query: &Query,
    now: i64,
) -> Answer<'a> {
    let searched = Searched {
        root,
        taken_at,
        entries: &live.entries,
    };
    search_trusting(searched, trust, query, now)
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
        Err(e) => Look::Unreadable(e.to_string()),
    }
}

/// The deliberate fault described in `Cargo.toml`. Placed after the feed, so that it
/// is the same on every system.
#[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
mod every_fiftieth {
    use crate::live::Event;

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
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use serde_json::{Value, json};

    use super::{
        Age, Feed, Listers, Query, Root, Sort, State, Watcher, error_line, find, report, to_line,
        trust,
    };
    use crate::View;
    use crate::live::{Event, Listing, Live, Look, Work};
    use crate::threads::start;
    use crate::{Entry, Index, Kind, Reply, search};

    type TestResult = Result<(), Box<dyn Error>>;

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
            Work::Forget(_) => None,
        });
        let (path, point) = next.ok_or("nothing is to be listed")?;
        assert_eq!(path, PathBuf::from(folder));
        live.listed(&path, point, listing);
        Ok(())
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
        let trust = trust(live, unapplied, query.problems);
        let taken_at = Age(1).taken_at(trust.state, 9);
        let answer = find(live, trust, Path::new("r"), taken_at, &query, 9);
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
        live.apply(Event::Lost, |_| Look::Nothing);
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
        let mut watcher = Watcher::new(root, feed, listers, Arc::default(), 0);
        watcher.do_work()?;
        let (root, point, listing) = listed.recv_timeout(limit)?;
        watcher.listed(&root, point, listing)?;

        let (d, point, listing) = listed.recv_timeout(limit)?;
        assert_eq!(d, Path::new("d"));
        fs::write(disk.join("d").join("new"), "x")?;
        watcher.listed(&d, point, listing)?;
        // It comes after every earlier change.
        fs::write(disk.join(".kojast-sync-1"), "")?;
        while watcher.live.marker.is_none() {
            watcher.apply(&batches.recv_timeout(limit)??)?;
        }
        let is_found = watcher.live.entries.contains_key(&d.join("new"));
        fs::remove_dir_all(&folder)?;
        assert!(is_found, "{:?}", watcher.live.entries);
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
        let answer = find(&live, trust(&live, 0, 0), root, 1, &query, 9);
        let status = report(&live, 0, 0);
        for (line, value) in [
            (
                to_line(&answer, usize::MAX)?,
                serde_json::to_value(&answer)?,
            ),
            (
                to_line(&status, usize::MAX)?,
                serde_json::to_value(&status)?,
            ),
            (error_line(why), json!({ "error": why })),
        ] {
            let line = String::from_utf8(line)?;
            assert!(line.contains(r"\u202e"), "{line:?}");
            assert!(line.trim_end().is_ascii(), "{line:?}");
            assert!(!line.contains('\u{7f}'), "{line:?}");
            assert_eq!(serde_json::from_str::<Value>(&line)?, value);
        }
        let fits = to_line(&answer, usize::MAX)?.len() - 1;
        assert!(!to_line(&answer, fits)?.starts_with(b"{\"error\""));
        assert!(to_line(&answer, fits - 1)?.starts_with(b"{\"error\""));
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

        let trust = trust(&live, 2, query.problems);
        let answer = find(&live, trust, Path::new("r"), 1, &query, 9);
        let line = String::from_utf8(to_line(&answer, usize::MAX)?)?;
        let head = r#""status":"partial","state":"scanning","reasons":["scanning","degraded","denied","failed"],"pending":3"#;
        let expected = format!(
            r#"{{{head},"unwatched_folders":{unwatched},"root":"r","taken_at":1,"age_seconds":8,"refused_folders":{refused},"failed_entries":{failed},{found}"#
        );
        assert_eq!(line, expected.clone() + "\n");
        let reply: Reply = serde_json::from_str(&line)?;
        assert_eq!(reply.to_text(query.sort), answer.to_text(query.sort));

        let line = String::from_utf8(to_line(&report(&live, 2, 1), usize::MAX)?)?;
        let expected = format!(
            r#"{{{head},"unwatched_folders":{unwatched},"refused_folders":{refused},"failed_entries":{failed},"entries":2,"marker":"m","events":0,"lost":0}}"#
        );
        assert_eq!(line, expected + "\n");

        let saved = Index {
            root: "r".into(),
            taken_at: 1,
            refused: Vec::new(),
            failed: Vec::new(),
            entries: live.entries.clone(),
        };
        let mut line = Vec::new();
        search(&saved, &query, 9).write_json(&mut line)?;
        let none = r#"{"count":0,"first":[]}"#;
        let expected = format!(
            r#"{{"status":"complete","state":"saved","reasons":[],"pending":null,"unwatched_folders":null,"root":"r","taken_at":1,"age_seconds":8,"refused_folders":{none},"failed_entries":{none},{found}"#
        );
        assert_eq!(String::from_utf8(line)?, expected);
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
