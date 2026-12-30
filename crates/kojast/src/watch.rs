//! `kojast watch`: keeps an index of one root in memory, true to the disk while it
//! changes, and answers questions about it. This file does the input and output that
//! `live.rs` asks for; the rules about what is newer than what are there.
//!
//! One thread waits for the feed, some list folders (`lister.rs`), one reads commands and
//! one writes the answers, some attend to other programs (`serve.rs`), and the one that
//! called [`watch`] owns the index. All others only send messages, which arrive in one
//! queue, so batches of the feed are applied in order. Listings of different folders
//! arrive in any order; each has its own point in the feed.
//!
//! Questions do not stand in that queue: after each question the owner takes messages for
//! about as long as the question took (`inbox.rs`). So an answer can come before the events
//! that were there first. It then says `behind`, because those are counted before they are
//! sent. The owner makes an answer into bytes, since it borrows from the index, and never
//! waits for whoever asked.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Instant, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::answer::{
    DEFAULT_LIMIT, DEFAULT_PROBLEMS, DEFAULT_VIEW, Following, Problems, Query, Searched, Trust,
    search_trusting,
};
use crate::feed::{Feed, is_spelled_so};
use crate::inbox::{self, Inbox, Next};
use crate::lister::{Listers, is_gone, look, usual_count};
use crate::live::{Event, Listing, Live, Look, Work};
use crate::misleading::{escaped, write_json};
use crate::serve::{self, Complaints, NOT_TEXT, PROTOCOL, Service, system};
use crate::walk::folder_on_disk;
use crate::{Answer, Error, Problem, Sort, State, View, fault, unix_seconds};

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
    line: String,
    /// The largest answer, in bytes.
    bound: usize,
    /// For the answer, with the end of its line. If nobody waits for it any more, it is
    /// dropped.
    reply: Sender<Vec<u8>>,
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
struct Root {
    /// As answers show it.
    shown: PathBuf,
    /// As the disk is read; see [`folder_on_disk`].
    disk: PathBuf,
}

/// Indexes `root` and keeps the index true until `commands` ends.
///
/// First writes a line that begins with `{"watching": ROOT` to `out`, when no change can
/// be missed any more and before the first folder is listed. It also has the root as the
/// system resolves it, and the version of the protocol. Then answers each line of `commands` with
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
    out: impl Write + Send + 'static,
) -> Result<(), Error> {
    run(root, record, Some(commands), out, None)
}

/// As [`watch`], and lets other programs of this user ask as well, one line on each
/// connection. Its own input is a second way in, if there is any, and its end is not the
/// end: that is only an error, or the end of the program. If its input or output breaks,
/// or no client can be taken, it says so once on `errors` and goes on.
pub fn watch_and_serve(
    root: &Path,
    record: Option<File>,
    commands: Option<Box<dyn BufRead + Send>>,
    out: impl Write + Send + 'static,
    service: &Service,
    errors: impl Write + Send + 'static,
) -> Result<(), Error> {
    let complaints = Complaints::to(errors)?;
    run(root, record, commands, out, Some((service, complaints)))
}

fn run(
    root: &Path,
    record: Option<File>,
    commands: Option<impl BufRead + Send + 'static>,
    mut out: impl Write + Send + 'static,
    service: Option<(&Service, Complaints)>,
) -> Result<(), Error> {
    fault::say();
    let root = Root {
        shown: std::path::absolute(root).map_err(|e| Error::io("resolve", root, e))?,
        disk: folder_on_disk(root)?,
    };
    // First, so that a second engine does not begin to scan.
    let mut place = service
        .as_ref()
        .map(|(service, _)| {
            let user = system::this_user().map_err(|e| Error::Service(e.to_string()))?;
            let places = service.bounds.places;
            serve::claim(&service.folder, &root.shown, &root.disk, places, &user)
        })
        .transpose()?;
    let (feed, mut reader) = Feed::open(&root.disk)?;
    let (post, inbox) = Inbox::new();
    let unapplied = Arc::new(AtomicUsize::new(0));

    let (feed_post, counter) = (post.clone(), Arc::clone(&unapplied));
    start(move || read_feed(|| reader.next(), record, &counter, &feed_post))?;
    let list_post = post.clone();
    let listers = Listers::start(usual_count(), &root.disk, move |folder, point, listing| {
        list_post.send(Message::Listed(folder, point, listing))
    })?;
    let (send_out, later_out) = channel();
    if let Some(commands) = commands {
        let ending = post.clone();
        let complaints = service.as_ref().map(|(_, complaints)| complaints.clone());
        converse(commands, later_out, &post, &root.shown, move |how| {
            match (&complaints, how) {
                // Dropped: if nobody takes it, the owner has ended already.
                (None, how) => drop(ending.send(Message::InputEnded(how))),
                (Some(complaints), Err(e)) => complaints.say(goes_on(&e)),
                (Some(_), Ok(())) => {}
            }
        })?;
    }

    let mut watcher = Watcher {
        root,
        feed,
        live: Live::new(),
        listers,
        unapplied,
        age: Age(unix_seconds(SystemTime::now())?),
        #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
        fault: every_fiftieth::Fault::new(),
    };
    // The root is watched here, and an error ends it: without that there is no feed.
    let watched = watcher.feed.watch(Path::new(""));
    watched.map_err(|e| Error::io("watch", &watcher.root.shown, e))?;
    let hello = serve::hello(&watcher.root.shown, &watcher.root.disk, PROTOCOL)?;
    if let (Some(place), Some((service, complaints))) = (&mut place, &service) {
        let listeners = std::mem::take(&mut place.listeners);
        serve::attend(listeners, &hello, &post, service.bounds, complaints)?;
    }
    drop(post); // Those who still can send have their own.
    match (write_line(&mut out, &hello), &service) {
        // Dropped: nobody takes it if there is no input, or if that thread has ended.
        (Ok(()), _) => drop(send_out.send(out)),
        // Then our own input is not read either, since nothing could be answered.
        (Err(e), Some((_, complaints))) => {
            drop(send_out);
            complaints.say(goes_on(&e));
        }
        (Err(e), None) => return Err(e),
    }
    watcher.serve(inbox)
}

/// What is said when our own input or output is lost and clients can still ask.
fn goes_on(error: &Error) -> String {
    format!("{error}; nothing more is answered there, but kojast search is")
}

struct Watcher {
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
    fn serve(&mut self, mut inbox: Inbox<Message, Question>) -> Result<(), Error> {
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

/// Bytes in memory, up to a bound, with room for the end of the line. No more is reserved
/// than that.
struct Bounded {
    bytes: Vec<u8>,
    bound: usize,
    is_full: bool,
}

impl Write for Bounded {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.bound - self.bytes.len() {
            self.is_full = true;
            return Err(io::ErrorKind::OutOfMemory.into());
        }
        // Doubled as a `Vec` does it, but not beyond the bound and the end of the line.
        let needed = self.bytes.len() + bytes.len() + 1;
        if needed > self.bytes.capacity() {
            let most = self.bound.saturating_add(1);
            let room = needed.max(self.bytes.capacity() * 2).min(most);
            self.bytes.reserve_exact(room - self.bytes.len());
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// One line of JSON with its end. If it does not fit, the line is an error that says so,
/// and the rest of the value is not written: a cut answer could be taken for a whole one.
fn to_line(value: &impl Serialize, bound: usize) -> Result<Vec<u8>, Error> {
    let mut line = Bounded {
        bytes: Vec::new(),
        bound,
        is_full: false,
    };
    match write_json(&mut line, value) {
        Ok(()) => {
            line.bytes.push(b'\n');
            Ok(line.bytes)
        }
        Err(_) if line.is_full => Ok(error_line(&format!(
            "the answer would be larger than {bound} bytes; ask for less, with limit and \
             problems, or for all of it from a saved index, which has no such bound: \
             kojast index --root DIR, then kojast search QUERY --saved"
        ))),
        Err(e) => Err(Error::io("write", Path::new("an answer"), e.into())),
    }
}

pub(crate) fn error_line(why: &str) -> Vec<u8> {
    let line = json!({ "error": why }).to_string();
    format!("{}\n", escaped(&line)).into_bytes()
}

/// One write and one flush.
fn write_line(out: &mut impl Write, line: &[u8]) -> Result<(), Error> {
    let written = out.write_all(line).and_then(|()| out.flush());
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
    mut next: impl FnMut() -> io::Result<Vec<u8>>,
    mut record: Option<impl Write>,
    unapplied: &AtomicUsize,
    post: &Post,
) {
    loop {
        let mut batch = next();
        // Before anything else, so that no answer overlooks it.
        unapplied.fetch_add(1, Ordering::SeqCst);
        if let (Ok(bytes), Some(file)) = (&batch, &mut record)
            && let Err(e) = file.write_all(bytes)
        {
            batch = Err(e);
        }
        let ended = batch.is_err();
        if !post.send(Message::Feed(batch)) || ended {
            return;
        }
    }
}

/// Attends to our own input and output: one thread reads and asks, one writes. A line is
/// asked when the answer before it has been written, so a parent process that does not
/// read holds up only itself. It is read before that, so the first line can be asked
/// while the first line of output, after which `out` comes, is still held up. `ended` is
/// told once how it came to an end.
fn converse<W: Write + Send + 'static>(
    mut commands: impl BufRead + Send + 'static,
    out: Receiver<W>,
    post: &Post,
    root: &Path,
    ended: impl Fn(Result<(), Error>) + Clone + Send + 'static,
) -> Result<(), Error> {
    let (reply, answers) = channel::<Vec<u8>>();
    let (written, turns) = channel();
    let (reading, broken, root) = (post.clone(), ended.clone(), root.to_path_buf());
    start(move || {
        // An error means that nobody is left to be told anything.
        let Ok(mut out) = out.recv() else { return };
        for answer in answers {
            if let Err(e) = write_line(&mut out, &answer) {
                broken(Err(e));
                return;
            }
            if written.send(()).is_err() {
                return;
            }
        }
    })?;
    start(move || {
        let mut is_first = true;
        let how = loop {
            let mut line = Vec::new();
            let read = commands.read_until(b'\n', &mut line);
            // After the last line too: its answer is written before we say it is over. If
            // that failed, the other thread has said so.
            if !std::mem::take(&mut is_first) && turns.recv().is_err() {
                return;
            }
            match read {
                Err(e) => break Err(Error::io("read the commands for", &root, e)),
                Ok(0) => break Ok(()),
                Ok(_) => {}
            }
            if line.ends_with(b"\n") {
                line.pop();
            }
            let asked = match String::from_utf8(line) {
                Ok(line) => reading.ask(Question {
                    line,
                    bound: usize::MAX,
                    reply: reply.clone(),
                }),
                Err(_) => reply.send(error_line(NOT_TEXT)).is_ok(),
            };
            if !asked {
                return;
            }
        };
        ended(how);
    })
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
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use serde_json::{Value, json};

    use super::{
        Age, Feed, Inbox, Listers, Query, Root, Sort, State, Watcher, error_line, find, io,
        read_feed, report, start, to_line, trust,
    };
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
        let (feed, mut reader) = Feed::open(&disk)?;
        let (send, batches) = channel();
        start(move || while send.send(reader.next()).is_ok() {})?;
        let (send, listed) = channel();
        let listers = Listers::start(1, &disk, move |folder, point, listing| {
            send.send((folder, point, listing)).is_ok()
        })?;
        let mut watcher = Watcher {
            root: Root {
                shown: folder.clone(),
                disk: disk.clone(),
            },
            feed,
            live: Live::new(),
            listers,
            unapplied: Arc::new(AtomicUsize::new(0)),
            age: Age(0),
            #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
            fault: super::every_fiftieth::Fault::new(),
        };
        watcher.feed.watch(Path::new(""))?;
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

    /// The record notes how many batches were known to wait while it was written.
    #[test]
    fn a_batch_is_counted_before_it_is_recorded() {
        struct Notes(Arc<AtomicUsize>, Arc<AtomicUsize>);
        impl io::Write for Notes {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.1.store(self.0.load(SeqCst), SeqCst);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let (unapplied, noted) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let record = Notes(Arc::clone(&unapplied), Arc::clone(&noted));
        let mut batches = [b"a batch".to_vec()].into_iter();
        let next = || batches.next().ok_or(io::ErrorKind::UnexpectedEof.into());
        let (post, _inbox) = Inbox::new();
        read_feed(next, Some(record), &unapplied, &post);
        assert_eq!(noted.load(SeqCst), 1);
        assert_eq!(
            unapplied.load(SeqCst),
            2,
            "the batch, and the error at the end"
        );
    }

    /// Room is what is taken from the system, and eight answers can wait at once.
    #[test]
    fn an_answer_takes_no_more_room_than_its_bound() -> TestResult {
        let value = "x".repeat(30_000);
        let parts: Vec<_> = (0..100).map(|n| &value[..300 * n]).collect();
        let whole = to_line(&parts, usize::MAX)?;
        let line = to_line(&parts, whole.len() - 1)?;
        assert_eq!(line.len(), whole.len());
        assert!(line.capacity() <= whole.len(), "{}", line.capacity());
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
