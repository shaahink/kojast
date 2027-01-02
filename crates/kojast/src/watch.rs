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
/// system resolves it, the version of the protocol and that of the program. Then answers each
/// line of `commands` with one line of JSON: `status`, or `search QUERY` with an answer of the same form as
/// the JSON of `kojast search` (`search` alone finds all). Both say how far the index
/// can be trusted at that moment, in the same fields: `status`, `state`, `reasons`,
/// `pending`, `unwatched_folders`, `refused_folders` and `failed_entries`. The answer to `status`
/// ends with the engine's `version` and `protocol`, as in the first line. The answer to a search
/// also says in `read`, before its rows, how the text was read: a part for each thing that it
/// named, as in `{"words":[...],"below":FOLDER,"endings":[...]}` ([`HowRead`](crate::HowRead) has
/// them all), and `{}` is a text that names nothing.
///
/// `search` sends at most [`DEFAULT_LIMIT`](crate::DEFAULT_LIMIT) rows. `{"search":"QUERY","limit":N}` is the
/// same search with a limit of its own, 0 for all rows; `"view":"tidy"` or `"view":"all"`
/// in it names a [`View`](crate::View), else it is [`DEFAULT_VIEW`](crate::DEFAULT_VIEW); `"sort":"size"` names a [`Sort`](crate::Sort).
/// `"problems":N` is how many paths each of the last three lists may name, 0 for all, else
/// [`DEFAULT_PROBLEMS`](crate::DEFAULT_PROBLEMS); `{"status":true,"problems":N}` is `status` with such a number.
/// A line that is not understood is answered with `{"error": WHY}`, and so is a search with
/// more than 64 words, one whose text holds something that is not built or a folder that is not there, or one that was stopped
/// because it took 5 seconds before the first byte of its answer. Rows are sent as they are
/// made, so **a line without its end is no answer**: something failed, or a client took over
/// 10 seconds to read. WHY is for people, and its words can change. Four errors also have a field `code`, for programs:
///
/// - `too_large`: the answer to a client is over 32 MB ([`Bounds::answer`](crate::Bounds)).
///   Asked again it is the same.
/// - `unsupported`: the text holds a sign, a word with a colon, a second folder or a part of a
///   path ([`NotBuilt`](crate::NotBuilt)), and WHY names it. Asked again it is the same. In
///   double quotes its letters are looked for, but for a folder.
/// - `not_in_index`: the text names a folder, and the index has none of that name. Beside it are
///   the `state` and the `status` of the index, as in an answer: while that is `partial` the
///   folder can still be there, and asked again it may be.
/// - `busy`: answers over 256 KB are prepared one at a time, and this one had to wait, however
///   short the wait, and was not ready within the 5 seconds. Asked again it may be. But one that needs 5 seconds
///   by itself never is, so ask again a few times at the most, and then for less.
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
    #[cfg(feature = "counts")]
    crate::counts::report(Arc::clone(&latest))?;
    let known = Arc::clone(&latest);
    let questions = Questions::new(&root, known, usual_count(), or_else, post.clone())?;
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

    // An error ends it: without that there is no feed. But for one that says that there is a
    // feed, which misses some changes: it comes again and is named when the root is listed.
    match feed.watch(Path::new("")) {
        Err(e) if e.kind() == io::ErrorKind::Unsupported => {}
        watched => watched.map_err(|e| Error::io("watch", &root.shown, e))?,
    }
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
