//! `kojast watch`: keeps an index of one root in memory, true to the disk while it
//! changes, and answers questions about it. This file starts the parts and joins them.
//!
//! One thread waits for the feed, some list folders (`lister.rs`), one reads commands and
//! one writes the answers (`console.rs`), some attend to other programs (`serve.rs`), and
//! the one that called [`watch`] owns the index (`engine.rs`).

use std::fs::File;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::time::SystemTime;

use kojast_core::fault;

use crate::channel::system;
use crate::console::{converse, write_line};
use crate::engine::{Message, Post, Root, Watcher};
use crate::feed::Feed;
use crate::inbox::Inbox;
use crate::lister::{Listers, usual_count};
use crate::protocol::{PROTOCOL, hello};
use crate::serve::{self, Complaints, Service};
use crate::threads::start;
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
    let (mut feed, mut reader) = Feed::open(&root.disk)?;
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

    let started = unix_seconds(SystemTime::now())?;
    // An error ends it: without that there is no feed.
    let watched = feed.watch(Path::new(""));
    watched.map_err(|e| Error::io("watch", &root.shown, e))?;
    let hello = hello(&root.shown, &root.disk, PROTOCOL)?;
    let or_else = service.as_ref().map(|(service, _)| service.or_else.clone());
    // Dropped: nothing. Our own output has no bound.
    let or_else = or_else.unwrap_or_default();
    let mut watcher = Watcher::new(root, feed, listers, unapplied, started, or_else)?;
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
    let ended = watcher.serve(inbox);
    // First: an error can have come of a difference.
    #[cfg(feature = "shadow-mode")]
    crate::shadow::agreed(&watcher.live)?;
    ended
}

/// What is said when our own input or output is lost and clients can still ask.
fn goes_on(error: &Error) -> String {
    format!("{error}; nothing more is answered there, but kojast search is")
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

#[cfg(test)]
mod tests {
    use super::*;
    use Ordering::SeqCst;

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
}
