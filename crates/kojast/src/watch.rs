//! `kojast watch`: keeps an index of one root in memory, true to the disk while it
//! changes, and answers questions about it. This file starts the parts and joins them.
//!
//! One thread waits for the feed, some list folders (`lister.rs`), one reads commands and
//! answers them and one writes the answers (`console.rs`), some attend to other programs
//! (`serve.rs`), some help with a search (`pool.rs`), and the one that called [`watch`] owns
//! the index (`engine.rs`).

use std::fs::File;
use std::io::{self, BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::SystemTime;

use kojast_core::fault;
use kojast_core::live::Live;

use crate::channel::system;
use crate::console::{converse, write_line};
use crate::engine::{Message, Root, Watcher};
use crate::feed::Feed;
use crate::lister::{Listers, usual_count};
use crate::protocol::{PROTOCOL, hello};
use crate::questions::Questions;
use crate::serve::{self, Complaints, Service};
use crate::snapshot::{Latest, Snapshot};
use crate::threads::{panic_text, start};
use crate::walk::folder_on_disk;
use crate::{Error, unix_seconds};

/// Indexes `root` and keeps the index true until `commands` ends.
///
/// First writes a line that begins with `{"watching": ROOT` to `out`, when no change can
/// be missed any more and before the first folder is listed. It also has the root as the
/// system resolves it, and the version of the protocol. Then answers each line of `commands` with
/// one line of JSON: `status`, or `search QUERY` with an answer of the same form as
/// the JSON of `kojast search` (`search` alone finds all). Both say how far the index
/// can be trusted at that moment, in the same fields: `status`, `state`, `reasons`,
/// `pending`, `unwatched_folders`, `refused_folders` and `failed_entries`.
///
/// `search` sends at most [`DEFAULT_LIMIT`](crate::DEFAULT_LIMIT) rows. `{"search":"QUERY","limit":N}` is the
/// same search with a limit of its own, 0 for all rows; `"view":"tidy"` or `"view":"all"`
/// in it names a [`View`](crate::View), else it is [`DEFAULT_VIEW`](crate::DEFAULT_VIEW); `"sort":"size"` names a [`Sort`](crate::Sort).
/// `"problems":N` is how many paths each of the last three lists may name, 0 for all, else
/// [`DEFAULT_PROBLEMS`](crate::DEFAULT_PROBLEMS); `{"status":true,"problems":N}` is `status` with such a number.
/// A line that is not understood is answered with `{"error": WHY}`, and so is a search with
/// more than 64 words, or one that took 5 seconds and was stopped.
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
    if fault::ANY {
        eprintln!("kojast: BUILT WITH A DELIBERATE FAULT in live.rs or the blocks");
    }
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
    let (mut feed, mut reader, mut whereabouts) = Feed::open(&root.disk)?;
    let (post, messages) = channel();
    let first = Snapshot::of(&Live::new());
    let latest = Arc::new(Latest::new(first, now, move || whereabouts.look()));
    let or_else = service.as_ref().map(|(service, _)| service.or_else.clone());
    // Dropped: nothing. Our own output has no bound.
    let or_else = or_else.unwrap_or_default();
    let known = Arc::clone(&latest);
    let questions = Questions::new(&root.shown, known, usual_count(), or_else, post.clone())?;
    let questions = Arc::new(questions);

    let (feed_post, known) = (post.clone(), Arc::clone(&latest));
    start(move || read_feed(|| reader.next(), record, &known, &feed_post))?;
    let list_post = post.clone();
    let listers = Listers::start(usual_count(), &root.disk, move |folder, point, listing| {
        let listed = Message::Listed(folder, point, listing);
        list_post.send(listed).is_ok()
    })?;
    let (send_out, later_out) = channel();
    if let Some(commands) = commands {
        let complaints = service.as_ref().map(|(_, complaints)| complaints.clone());
        converse(commands, later_out, &questions, &root.shown, move |how| {
            match (&complaints, how) {
                // Dropped: if nobody takes it, the owner has ended already.
                (None, how) => drop(post.send(Message::Ended(how))),
                (Some(complaints), Err(e)) => complaints.say(goes_on(&e)),
                (Some(_), Ok(())) => {}
            }
        })?;
    }

    // An error ends it: without that there is no feed.
    let watched = feed.watch(Path::new(""));
    watched.map_err(|e| Error::io("watch", &root.shown, e))?;
    let hello = hello(&root.shown, &root.disk, PROTOCOL)?;
    let mut watcher = Watcher::new(root, feed, listers, latest)?;
    if let (Some(place), Some((service, complaints))) = (&mut place, &service) {
        let listeners = std::mem::take(&mut place.listeners);
        serve::attend(listeners, &hello, &questions, service.bounds, complaints)?;
    }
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
    let ended = watcher.serve(&messages);
    // First: an error can have come of a difference.
    #[cfg(feature = "shadow-mode")]
    crate::shadow::agreed(&watcher.live)?;
    ended
}

/// The seconds since 1970. A time that is too far away to be counted is the last there is.
fn now() -> i64 {
    unix_seconds(SystemTime::now()).unwrap_or(i64::MAX)
}

/// What is said when our own input or output is lost and clients can still ask.
fn goes_on(error: &Error) -> String {
    format!("{error}; nothing more is answered there, but kojast search is")
}

/// Passes the feed on until it fails or nobody listens. Nothing is dropped if the
/// index falls behind; the queue grows instead. A panic ends the engine, as one of a lister
/// does: nobody else would read the changes, and no answer could say so.
pub(crate) fn read_feed(
    next: impl FnMut() -> io::Result<Vec<u8>>,
    record: Option<impl Write>,
    latest: &Latest,
    post: &Sender<Message>,
) {
    // Nothing it could leave half done is used again: this thread ends.
    let read = catch_unwind(AssertUnwindSafe(|| pass_on(next, record, latest, post)));
    if let Err(why) = read {
        let why = panic_text(why.as_ref());
        let why = Error::Worker(format!("it panicked while reading the changes: {why:?}"));
        // Dropped: or the owner has ended.
        let _ = post.send(Message::Ended(Err(why)));
        latest.end();
    }
}

fn pass_on(
    mut next: impl FnMut() -> io::Result<Vec<u8>>,
    mut record: Option<impl Write>,
    latest: &Latest,
    post: &Sender<Message>,
) {
    loop {
        let mut batch = next();
        // Before anything else, so that no answer overlooks it.
        latest.raise();
        if let (Ok(bytes), Some(file)) = (&batch, &mut record)
            && let Err(e) = file.write_all(bytes)
        {
            batch = Err(e);
        }
        let ended = batch.is_err();
        if post.send(Message::Feed(batch)).is_err() || ended {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// Issue 45, as a user can meet it: the folder above the root cannot be entered for a while.
    /// Every look at a path below it fails then, that at the root and those that events ask for,
    /// while a program that is in the root goes on. Nothing may stay lost when that has passed.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_changed_while_the_folder_above_the_root_was_shut_is_not_lost()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};
        const LIMIT: Duration = Duration::from_secs(30);

        let above = std::env::temp_dir().join(format!("kojast-above-{}", std::process::id()));
        let root = above.join("root");
        for folder in ["d/sub", "e"] {
            fs::create_dir_all(root.join(folder))?;
        }
        for file in ["a", "d/f", "d/sub/g", "e/h"] {
            fs::write(root.join(file), "x")?;
        }
        let (commands, mut ask) = io::pipe()?;
        let (answers, out) = io::pipe()?;
        let watched = root.clone();
        start(move || drop(watch(&watched, None, io::BufReader::new(commands), out)))?;
        let (send, lines) = channel();
        start(move || {
            let mut lines = io::BufReader::new(answers).lines();
            while lines.next().is_some_and(|line| send.send(line).is_ok()) {}
        })?;
        let mut answer =
            |question: &str| -> std::result::Result<String, Box<dyn std::error::Error>> {
                if !question.is_empty() {
                    writeln!(ask, "{question}")?;
                }
                let line = lines.recv_timeout(LIMIT);
                Ok(line.map_err(|e| format!("no answer to {question:?}: {e}"))??)
            };
        let hello = answer("")?;
        // The last answer, right or not.
        let mut until =
            |parts: &[&str]| -> std::result::Result<String, Box<dyn std::error::Error>> {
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

    /// The record notes how many batches were known to wait while it was written.
    #[test]
    fn a_batch_is_counted_before_it_is_recorded() {
        struct Notes(Arc<Latest>, Arc<Mutex<Vec<Option<usize>>>>);
        fn waiting(latest: &Latest) -> Option<usize> {
            latest.read().map(|reading| reading.unapplied)
        }
        impl io::Write for Notes {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                let noted = self.1.lock().map(|mut all| all.push(waiting(&self.0)));
                noted.map_err(|_| io::Error::other("a broken lock"))?;
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let first = Snapshot::of(&Live::new());
        let latest = Arc::new(Latest::new(first, || 0, || Ok(None)));
        let noted = Arc::new(Mutex::default());
        let record = Notes(Arc::clone(&latest), Arc::clone(&noted));
        let mut batches = [b"a batch".to_vec()].into_iter();
        let next = || batches.next().ok_or(io::ErrorKind::UnexpectedEof.into());
        let (post, _messages) = channel();
        read_feed(next, Some(record), &latest, &post);
        assert!(noted.lock().is_ok_and(|noted| *noted == [Some(1)]));
        assert_eq!(
            waiting(&latest),
            Some(2),
            "the batch, and the error at the end"
        );
    }
}
