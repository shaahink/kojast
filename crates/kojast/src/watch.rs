//! `kojast watch`: keeps an index of one root in memory, true to the disk while it
//! changes, and answers questions about it. This file does the input and output that
//! `live.rs` asks for; the rules about what is newer than what are there.
//!
//! One thread waits for the feed, some list folders (`lister.rs`), one reads commands,
//! and the one that called [`watch`] owns the index. All others only send messages,
//! which arrive in one queue, so batches of the feed are applied in order. Listings of
//! different folders arrive in any order; each has its own point in the feed.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufRead, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::answer::{
    DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Following, OUTPUT_BUFFER, Problems, Query,
    Searched, Trust, search_trusting,
};
use crate::feed::{Feed, Reader, is_spelled_so};
use crate::lister::{Listers, is_gone, look, usual_count};
use crate::live::{Event, Listing, Live, Look, Work};
use crate::walk::folder_on_disk;
use crate::{Answer, Error, Problem, Sort, State, View, exact_path, unix_seconds};

/// The answer to `status`.
#[derive(Serialize)]
struct Report {
    /// The same fields as in the answer to a search.
    #[serde(flatten)]
    trust: Trust,
    entries: usize,
    /// The last sync marker whose creation came through the feed.
    marker: Option<String>,
    /// Events applied so far.
    events: u64,
    /// How many times the feed lost events, each answered by a new scan.
    lost: u64,
}

/// A line of input that begins with `{`. A field that is unknown, missing or of the
/// wrong kind is an error, so that a misspelt limit is not passed over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    search: String,
    #[serde(default = "default_limit")]
    limit: usize,
    #[serde(default = "default_view")]
    view: View,
    #[serde(default = "default_sort")]
    sort: Sort,
    #[serde(default = "default_problems")]
    problems: usize,
}

/// The other form of such a line: one with a field `status`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusRequest {
    /// Must be true. It is there to say what is asked for.
    status: bool,
    #[serde(default = "default_problems")]
    problems: usize,
}

fn default_sort() -> Sort {
    Sort::Path
}

fn default_problems() -> usize {
    DEFAULT_PROBLEMS
}

fn default_limit() -> usize {
    DEFAULT_LIMIT
}

fn default_view() -> View {
    DEFAULT_VIEW
}

enum Message {
    /// A batch from the feed, or why there will be no more.
    Feed(io::Result<Vec<u8>>),
    Listed(PathBuf, u64, Listing),
    /// A line of input, `None` at its end.
    Command(io::Result<Option<String>>),
}

/// Where the root is.
struct Root {
    /// As answers show it.
    shown: PathBuf,
    /// As the disk is read; see [`folder_on_disk`].
    disk: PathBuf,
}

/// Indexes `root` and keeps the index true until `commands` ends.
///
/// First writes `{"watching": ROOT}` to `out`, when no change can be missed any more
/// and before the first folder is listed. Then answers each line of `commands` with
/// one line of JSON: `status`, or `search QUERY` with an answer of the same form as
/// that of `kojast search --json` (`search` alone finds all). Both say how far the index
/// can be trusted at that moment, in the same fields: `status`, `state`, `reasons`,
/// `pending`, `unwatched_folders`, `refused_folders` and `failed_entries`.
///
/// `search` sends at most [`DEFAULT_LIMIT`] rows. `{"search":"QUERY","limit":N}` is the
/// same search with a limit of its own, 0 for all rows; `"view":"tidy"` or `"view":"all"`
/// in it names a [`View`], else it is [`DEFAULT_VIEW`]; `"sort":"size"` names a [`Sort`].
/// `"problems":N` is how many paths each of the last three lists may name, 0 for all, else
/// [`DEFAULT_PROBLEMS`]; `{"status":true,"problems":N}` is `status` with such a number.
/// A line that is not understood is answered with `{"error": WHY}`.
///
/// With `record`, the bytes of the feed are also written to that file, unchanged.
///
/// It is an error if the root goes away or the feed breaks: an index that can no
/// longer be kept true is not served.
pub fn watch(
    root: &Path,
    record: Option<File>,
    commands: impl BufRead + Send + 'static,
    mut out: impl Write + Send + 'static,
) -> Result<(), Error> {
    let root = Root {
        shown: std::path::absolute(root).map_err(|e| Error::io("resolve", root, e))?,
        disk: folder_on_disk(root)?,
    };
    let (feed, reader) = Feed::open(&root.disk)?;
    let (send, messages) = channel();
    let unapplied = Arc::new(AtomicUsize::new(0));

    let (feed_send, counter) = (send.clone(), Arc::clone(&unapplied));
    start(move || read_feed(reader, record, &counter, &feed_send))?;
    let list_send = send.clone();
    let listers = Listers::start(usual_count(), &root.disk, move |folder, point, listing| {
        let sent = list_send.send(Message::Listed(folder, point, listing));
        sent.is_ok()
    })?;
    start(move || read_commands(commands, &send))?;

    let mut watcher = Watcher {
        root,
        feed,
        live: Live::new(),
        listers,
        unapplied,
        started_at: unix_seconds(SystemTime::now())?,
        #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
        fault: fault::Fault::new(),
    };
    watcher.serve(
        &messages,
        &mut BufWriter::with_capacity(OUTPUT_BUFFER, &mut out),
    )
}

struct Watcher {
    root: Root,
    feed: Feed,
    live: Live,
    listers: Listers,
    /// Batches read from the feed and not applied yet.
    unapplied: Arc<AtomicUsize>,
    started_at: i64,
    #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
    fault: fault::Fault,
}

impl Watcher {
    fn serve(&mut self, messages: &Receiver<Message>, out: &mut impl Write) -> Result<(), Error> {
        let hello = Hello {
            watching: &self.root.shown,
        };
        // The root is watched here, and an error ends it: without that there is no feed.
        let watched = self.feed.watch(Path::new(""));
        watched.map_err(|e| Error::io("watch", &self.root.shown, e))?;
        answer(out, &hello)?;
        self.do_work()?;
        for message in messages {
            match message {
                Message::Feed(batch) => {
                    if batch.is_err() {
                        self.check_root()?; // Says it better if the root is gone.
                    }
                    self.apply(&batch.map_err(|e| self.broken("read the changes of", e))?)?;
                    self.unapplied.fetch_sub(1, Ordering::SeqCst);
                }
                Message::Listed(folder, point, listing) => {
                    self.listers.taken()?;
                    self.live.listed(&folder, point, listing);
                    self.do_work()?;
                }
                Message::Command(line) => {
                    let line = line.map_err(|e| self.broken("read the commands for", e))?;
                    let Some(line) = line else {
                        return Ok(());
                    };
                    self.check_root()?;
                    self.command(&line, out)?;
                }
            }
            if self.live.root_is_gone {
                let gone = io::Error::from(io::ErrorKind::NotFound);
                return Err(self.broken("keep watching", gone));
            }
        }
        Err(Error::Worker("all of them ended".into()))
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
                    if let Err(e) = self.feed.watch(&folder)
                        && !is_gone(&e)
                    {
                        self.live.not_watched(&folder, e.to_string());
                    }
                    self.listers.ask(folder, point)?;
                }
            }
        }
        Ok(())
    }

    fn command(&self, line: &str, out: &mut impl Write) -> Result<(), Error> {
        if line.starts_with('{') {
            let not_understood =
                |why: String| json!({ "error": format!("request not understood: {why}") });
            // Which form it is has to be known first, else no error could name the field
            // that is wrong.
            let form = serde_json::from_str::<serde_json::Value>(line);
            if form.is_ok_and(|form| form.get("status").is_some()) {
                return match serde_json::from_str::<StatusRequest>(line) {
                    Ok(request) if request.status => self.status(request.problems, out),
                    Ok(_) => answer(out, &not_understood("status can only be true".into())),
                    Err(e) => answer(out, &not_understood(e.to_string())),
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
                    self.search(&query, out)
                }
                Err(e) => answer(out, &not_understood(e.to_string())),
            };
        }
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        match command {
            "status" => self.status(DEFAULT_PROBLEMS, out),
            "search" => {
                let query = Query {
                    text: rest,
                    sort: Sort::Path,
                    limit: DEFAULT_LIMIT,
                    view: DEFAULT_VIEW,
                    problems: DEFAULT_PROBLEMS,
                };
                self.search(&query, out)
            }
            _ => answer(
                out,
                &json!({"error": format!("unknown command {command:?}")}),
            ),
        }
    }

    fn status(&self, problems: usize, out: &mut impl Write) -> Result<(), Error> {
        let unapplied = self.unapplied.load(Ordering::SeqCst);
        answer(out, &report(&self.live, unapplied, problems))
    }

    fn search(&self, query: &Query, out: &mut impl Write) -> Result<(), Error> {
        let unapplied = self.unapplied.load(Ordering::SeqCst);
        let now = unix_seconds(SystemTime::now())?;
        let (root, started_at) = (&self.root.shown, self.started_at);
        let found = find(&self.live, unapplied, root, started_at, query, now);
        answer(out, &found)
    }

    fn broken(&self, doing: &'static str, error: io::Error) -> Error {
        Error::io(doing, &self.root.shown, error)
    }
}

/// STUB.
struct Age(i64);

impl Age {
    fn taken_at(&mut self, state: State, now: i64) -> i64 {
        if state == State::Live { now } else { self.0 }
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

/// The answer to `search`. The index is as old as the start of the scan, until it is
/// live. The answer borrows from it: nothing is applied until the answer is written.
fn find<'a>(
    live: &'a Live,
    unapplied: usize,
    root: &'a Path,
    started_at: i64,
    query: &Query,
    now: i64,
) -> Answer<'a> {
    let trust = trust(live, unapplied, query.problems);
    let searched = Searched {
        root,
        taken_at: if trust.state == State::Live {
            now
        } else {
            started_at
        },
        entries: &live.entries,
    };
    search_trusting(searched, trust, query, now)
}

#[derive(Serialize)]
struct Hello<'a> {
    #[serde(with = "exact_path")]
    watching: &'a Path,
}

/// Writes one line and sends it off. `out` has a buffer, see [`OUTPUT_BUFFER`].
fn answer(out: &mut impl Write, value: &impl Serialize) -> Result<(), Error> {
    let written = serde_json::to_writer(&mut *out, value).map_err(io::Error::from);
    let written = written.and_then(|()| out.write_all(b"\n"));
    let written = written.and_then(|()| out.flush());
    written.map_err(|e| Error::io("write to", Path::new("the output"), e))
}

fn problems(all: &BTreeMap<PathBuf, String>, most: usize) -> Problems {
    let problem = |(path, error): (&PathBuf, &String)| Problem {
        path: path.clone(),
        error: error.clone(),
    };
    Problems::of(all.iter().map(problem), most)
}

/// Starts a thread that ends by itself.
pub fn start(work: impl FnOnce() + Send + 'static) -> Result<(), Error> {
    let started = thread::Builder::new().spawn(work);
    started.map(drop).map_err(|e| Error::Worker(e.to_string()))
}

/// Passes the feed on until it fails or nobody listens. Nothing is dropped if the
/// index falls behind; the queue grows instead.
fn read_feed(
    mut reader: Reader,
    mut record: Option<File>,
    unapplied: &AtomicUsize,
    send: &Sender<Message>,
) {
    loop {
        let mut batch = reader.next();
        if let (Ok(bytes), Some(file)) = (&batch, &mut record)
            && let Err(e) = file.write_all(bytes)
        {
            batch = Err(e);
        }
        let ended = batch.is_err();
        unapplied.fetch_add(1, Ordering::SeqCst);
        if send.send(Message::Feed(batch)).is_err() || ended {
            return;
        }
    }
}

fn read_commands(commands: impl BufRead, send: &Sender<Message>) {
    for line in commands.lines() {
        let ended = line.is_err();
        if send.send(Message::Command(line.map(Some))).is_err() || ended {
            return;
        }
    }
    // If nobody listens, the watcher has ended already and has said why.
    drop(send.send(Message::Command(Ok(None))));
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
mod fault {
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
    use std::path::{Path, PathBuf};

    use serde_json::{Value, json};

    use super::{Age, Query, Sort, State, find, report};
    use crate::View;
    use crate::live::{Event, Listing, Live, Look, Work};
    use crate::{Entry, Kind};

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
        let answer = serde_json::to_value(find(live, unapplied, Path::new("r"), 1, &query, 9))?;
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
