//! `kojast watch`: keeps an index of one root in memory, true to the disk while it
//! changes, and answers questions about it. This file does the input and output that
//! `live.rs` asks for; the rules about what is newer than what are there.
//!
//! Four threads. One waits for the feed, one lists folders, one reads commands, and
//! the one that called [`watch`] owns the index. The first three only send messages,
//! which arrive in one queue, so batches of the feed are applied in order.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::SystemTime;

use serde::Serialize;
use serde_json::json;

use crate::feed::{Feed, Reader, is_spelled_so};
use crate::live::{Event, Listing, Live, Look, Work};
use crate::walk::{entry_of, folder_on_disk};
use crate::{Error, Index, Problem, Sort, exact_path, search, unix_seconds};

/// How far the index can be trusted at this moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum State {
    /// The first scan is not finished.
    Scanning,
    /// Some folders wait to be listed again, or events wait to be applied.
    Behind,
    /// Some folders cannot be watched, so changes in them are not seen.
    Degraded,
    /// Every change the feed has delivered is in the index.
    Live,
}

/// The answer to `status`.
#[derive(Serialize)]
struct Report {
    state: State,
    /// Folders waiting to be listed, and batches of events waiting to be applied.
    pending: usize,
    /// The last sync marker whose creation came through the feed.
    marker: Option<String>,
    /// Events applied so far.
    events: u64,
    /// How many times the feed lost events, each answered by a new scan.
    lost: u64,
    entries: usize,
    refused: usize,
    failed: usize,
    unwatched: Vec<Problem>,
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
/// one line of JSON: `status`, or `search QUERY` with the same answer as
/// `kojast search --json` (`search` alone lists all).
///
/// With `record`, the bytes of the feed are also written to that file, unchanged.
///
/// It is an error if the root goes away or the feed breaks: an index that can no
/// longer be kept true is not served.
pub fn watch(
    root: &Path,
    record: Option<File>,
    commands: impl BufRead + Send + 'static,
    out: &mut impl Write,
) -> Result<(), Error> {
    let root = Root {
        shown: std::path::absolute(root).map_err(|e| Error::io("resolve", root, e))?,
        disk: folder_on_disk(root)?,
    };
    let (feed, reader) = Feed::open(&root.disk)?;
    let (send, messages) = channel();
    let (ask, asked) = channel();
    let unapplied = Arc::new(AtomicUsize::new(0));

    let (feed_send, counter) = (send.clone(), Arc::clone(&unapplied));
    start(move || read_feed(reader, record, &counter, &feed_send))?;
    let (disk, list_send) = (root.disk.clone(), send.clone());
    start(move || list_folders(&disk, &asked, &list_send))?;
    start(move || read_commands(commands, &send))?;

    let mut watcher = Watcher {
        root,
        feed,
        live: Live::new(),
        ask,
        unapplied,
        started_at: unix_seconds(SystemTime::now())?,
        #[cfg(feature = "deliberate-fault-ignores-every-fiftieth-event")]
        fault: fault::Fault::new(),
    };
    watcher.serve(&messages, out)
}

struct Watcher {
    root: Root,
    feed: Feed,
    live: Live,
    ask: Sender<(PathBuf, u64)>,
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
                    let asked = self.ask.send((folder, point));
                    asked.map_err(|_| Error::Worker("the lister ended".into()))?;
                }
            }
        }
        Ok(())
    }

    fn command(&self, line: &str, out: &mut impl Write) -> Result<(), Error> {
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        match command {
            "status" => answer(out, &self.report()),
            "search" => {
                let now = unix_seconds(SystemTime::now())?;
                let index = self.index(now);
                answer(out, &search(&index, rest, Sort::Path, now))
            }
            _ => answer(
                out,
                &json!({"error": format!("unknown command {command:?}")}),
            ),
        }
    }

    fn report(&self) -> Report {
        let live = &self.live;
        let pending = live.waiting() + self.unapplied.load(Ordering::SeqCst);
        let state = if !live.scanned {
            State::Scanning
        } else if pending > 0 {
            State::Behind
        } else if !live.unwatched.is_empty() {
            State::Degraded
        } else {
            State::Live
        };
        let marker = live.marker.as_ref();
        Report {
            state,
            pending,
            marker: marker.map(|name| name.to_string_lossy().into_owned()),
            events: live.events,
            lost: live.lost,
            entries: live.entries.len(),
            refused: live.refused.len(),
            failed: live.failed.len(),
            unwatched: problems(&live.unwatched),
        }
    }

    /// The index as `search` takes it. It is as old as the start of the scan, until
    /// it is live.
    fn index(&self, now: i64) -> Index {
        let is_live = self.report().state == State::Live;
        Index {
            root: self.root.shown.clone(),
            taken_at: if is_live { now } else { self.started_at },
            refused: problems(&self.live.refused),
            failed: problems(&self.live.failed),
            entries: self.live.entries.clone(),
        }
    }

    fn broken(&self, doing: &'static str, error: io::Error) -> Error {
        Error::io(doing, &self.root.shown, error)
    }
}

#[derive(Serialize)]
struct Hello<'a> {
    #[serde(with = "exact_path")]
    watching: &'a Path,
}

fn answer(out: &mut impl Write, value: &impl Serialize) -> Result<(), Error> {
    let written = serde_json::to_writer(&mut *out, value).map_err(io::Error::from);
    let written = written.and_then(|()| out.write_all(b"\n"));
    let written = written.and_then(|()| out.flush());
    written.map_err(|e| Error::io("write to", Path::new("the output"), e))
}

fn problems(all: &BTreeMap<PathBuf, String>) -> Vec<Problem> {
    let problem = |(path, error): (&PathBuf, &String)| Problem {
        path: path.clone(),
        error: error.clone(),
    };
    all.iter().map(problem).collect()
}

fn start(work: impl FnOnce() + Send + 'static) -> Result<(), Error> {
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

fn list_folders(root: &Path, asked: &Receiver<(PathBuf, u64)>, send: &Sender<Message>) {
    for (folder, point) in asked {
        let listing = list(&root.join(&folder));
        if send.send(Message::Listed(folder, point, listing)).is_err() {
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

/// The names in one folder. All or nothing, as in `walk.rs`.
fn list(folder: &Path) -> Listing {
    let names = || -> io::Result<Vec<_>> {
        let mut names = Vec::new();
        for item in fs::read_dir(folder)? {
            let name = item?.file_name();
            let seen = look(&folder.join(&name));
            names.push((name, seen));
        }
        Ok(names)
    };
    match names() {
        Ok(names) => Listing::Names(names),
        Err(e) if is_gone(&e) => Listing::Gone,
        Err(e) => Listing::Refused(e.to_string()),
    }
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

/// What is at `path` now. That nothing is there is an answer and not a problem: by
/// the time an event or a name is followed up, the file may have gone again.
fn look(path: &Path) -> Look {
    let entry = fs::symlink_metadata(path).and_then(|meta| entry_of(&meta));
    match entry {
        Ok(entry) => Look::Entry(entry),
        Err(e) if is_gone(&e) => Look::Nothing,
        Err(e) => Look::Unreadable(e.to_string()),
    }
}

/// The path is not there, or something on the way to it is no longer a folder
/// (`a_path_that_leads_nowhere_is_not_found_or_not_a_folder`).
fn is_gone(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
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
