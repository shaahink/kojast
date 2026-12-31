//! Answering questions, each on the thread of whoever asked: a client's place, or the reader of
//! the engine's own input. An answer is made from the latest snapshot (`snapshot.rs`), so the
//! thread that owns the index knows nothing of it and goes on with the changes meanwhile. It
//! is told only of what a question finds out: news of the root, and a failure in this program.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use kojast_core::{Caller, Stop, Stopped, Wanted};

use crate::answer::search_trusting;
use crate::engine::Message;
use crate::pool::Pool;
use crate::protocol::{Refusal, Request, Taken, to_line, to_line_until};
use crate::snapshot::{Latest, Reading};
use crate::{Error, Query};

/// How long a search may take, with the making of its rows (`docs/decisions.md`, K69). A debug
/// build makes rows some ten times slower, and its tests ask for the largest answer there is.
const SEARCH_PATIENCE: Duration = Duration::from_secs(if cfg!(debug_assertions) { 30 } else { 5 });

/// All that an answer needs, for any number of threads at once.
pub(crate) struct Questions {
    /// The root as answers show it.
    root: PathBuf,
    latest: Arc<Latest>,
    searchers: Pool,
    /// [`SEARCH_PATIENCE`], but for a test.
    pub patience: Duration,
    /// Said when an answer is too large; see [`Refusal`].
    or_else: String,
    owner: Sender<Message>,
    /// When a search has read the state and not begun.
    #[cfg(test)]
    pub amid_question: crate::snapshot::Hook,
    #[cfg(test)]
    stops_with_a_panic: bool,
}

impl Questions {
    /// About `root`, searched by as many threads as `searchers`, with the one that asks.
    pub fn new(
        root: &Path,
        latest: Arc<Latest>,
        searchers: usize,
        or_else: String,
        owner: Sender<Message>,
    ) -> Result<Self, Error> {
        Ok(Questions {
            root: root.to_path_buf(),
            latest,
            searchers: Pool::new(searchers)?,
            patience: SEARCH_PATIENCE,
            or_else,
            owner,
            #[cfg(test)]
            amid_question: Default::default(),
            #[cfg(test)]
            stops_with_a_panic: false,
        })
    }

    /// The line that answers `line`, of at most `bound` bytes, with its end. `None` if the
    /// engine ends, so whoever waits is to be left without an answer.
    pub fn answer(&self, line: &str, bound: usize) -> Option<Vec<u8>> {
        // Nothing that a panic leaves half done is used again.
        let made = catch_unwind(AssertUnwindSafe(|| self.make(line, bound)));
        // The panic has printed its text.
        let failed = |_| Err(Error::Worker("an answer could not be made".into()));
        match made.unwrap_or_else(failed) {
            Ok(answer) => answer,
            // It ends the engine, as when a lister fails.
            Err(e) => {
                let _ = self.owner.send(Message::Ended(Err(e))); // Dropped: or it has ended.
                self.latest.end();
                None
            }
        }
    }

    fn make(&self, line: &str, bound: usize) -> Result<Option<Vec<u8>>, Error> {
        // What fails here is that the owner is gone, and `read` then says so.
        self.latest
            .look_at_root(|news| self.owner.send(Message::Root(news)).is_ok());
        let Some(reading) = self.latest.read() else {
            return Ok(None);
        };
        #[cfg(feature = "shadow-mode")]
        if let Some(counts) = self.compared(line, reading.is_catching_up()) {
            return Ok(Some(counts));
        }
        let answer = match Request::read(line) {
            Ok(Request::Search(request)) => self.search(&reading, &(&request).into(), bound),
            Ok(Request::Status(request)) => {
                let report = reading.snapshot.report(reading.unapplied, request.problems);
                to_line(&report, bound, &self.or_else)
            }
            Err(refusal) => Ok(refusal.line()),
        };
        answer.map(Some)
    }

    fn search(&self, reading: &Reading, query: &Query, bound: usize) -> Result<Vec<u8>, Error> {
        #[cfg(test)]
        self.amid_question.call();
        let taken = Taken::at(&self.root, reading.taken_at, reading.now);
        let snapshot = &reading.snapshot;
        let trust = snapshot.trust(reading.unapplied, query.problems, taken);
        let wanted = match Wanted::new(query) {
            Ok(wanted) => wanted,
            Err(why) => return Ok(Refusal::TooManyWords(why).line()),
        };
        let stop = self.stop();
        let index = &snapshot.index;
        let found = match reading.is_catching_up() {
            true => search_trusting(index, trust, query, &wanted, &Caller, &stop),
            false => search_trusting(index, trust, query, &wanted, &self.searchers, &stop),
        };
        let line = match found {
            Ok(found) => to_line_until(&found, bound, &self.or_else, &*stop)?,
            Err(Stopped::Asked) => None,
            Err(why) => return Err(Error::Search(why)),
        };
        Ok(line.unwrap_or_else(|| Refusal::SearchStopped(self.patience.as_secs()).line()))
    }

    /// Says that it is enough when a search that begins now has had its time.
    fn stop(&self) -> Stop {
        let (begin, patience) = (Instant::now(), self.patience);
        #[cfg(test)]
        let panics = self.stops_with_a_panic;
        Arc::new(move || {
            #[cfg(test)]
            assert!(!panics, "on purpose");
            begin.elapsed() >= patience
        })
    }

    /// Has the owner ask both of its indexes for what `line` searches, without waiting for it.
    /// Gives an answer only if the line was for the comparison itself.
    #[cfg(feature = "shadow-mode")]
    fn compared(&self, line: &str, by_one: bool) -> Option<Vec<u8>> {
        let (reply, compared) = std::sync::mpsc::channel();
        let asked = self
            .owner
            .send(Message::Compare(line.into(), by_one, reply));
        let is_waited_for = asked.is_ok() && line == crate::shadow::COMPARE;
        // Dropped: the owner is gone, and the next `read` says so.
        is_waited_for.then(|| compared.recv().ok()).flatten()
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::process::Command;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, channel};

    use kojast_core::live::{Listing, Live, Look, Work};

    use serde_json::Value;

    use super::*;
    use crate::protocol::ROWS_MADE;
    use crate::snapshot::Snapshot;
    use crate::{Entry, Kind};

    type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

    const HOUR: Duration = Duration::from_secs(3600);

    fn file(size: u64) -> Look {
        Look::Entry(Entry {
            kind: Kind::File,
            size: Some(size),
            modified: 0,
        })
    }

    /// About a root with 20,000 files, searched by two threads, for an owner that is not there.
    fn questions() -> Fallible<(Questions, Receiver<Message>)> {
        questions_about(|_| (0..20_000).map(|n| (format!("file {n:05}").into(), file(1))))
    }

    /// The same, about a root whose folders have these names in them.
    fn questions_about<T: Iterator<Item = (OsString, Look)>>(
        names_in: impl Fn(&Path) -> T,
    ) -> Fallible<(Questions, Receiver<Message>)> {
        let mut live = Live::new();
        while let Some(work) = live.next_work() {
            if let Work::List(folder, point) = work {
                let names = names_in(&folder).collect();
                live.listed(&folder, point, Listing::Names(names))?;
            }
        }
        let latest = Latest::new(Snapshot::of(&live), || 1, || Ok(None));
        let (owner, messages) = channel();
        let or_else = String::new();
        let questions = Questions::new(Path::new("r"), Arc::new(latest), 2, or_else, owner)?;
        Ok((questions, messages))
    }

    /// Issue 51. Nothing has to be made to know that 20,000 rows are more than this.
    #[test]
    fn an_answer_far_over_the_bound_is_refused_before_a_row_is_made() -> Fallible<()> {
        let (questions, _messages) = questions()?;
        for sort in ["path", "size"] {
            ROWS_MADE.set(0);
            let line = format!(r#"{{"search":"file","limit":0,"sort":"{sort}"}}"#);
            let answer = questions.answer(&line, 500_000).ok_or("no answer")?;
            let answer: Value = serde_json::from_slice(&answer)?;
            assert_eq!(ROWS_MADE.get(), 0, "{sort}");
            assert_eq!(answer["code"], "too_large", "{sort}");
            let words = answer["error"].as_str().unwrap_or("none");
            assert!(words.contains("larger than 500000 bytes"), "{words}");
        }
        Ok(())
    }

    /// X72. Each in a process of its own, which makes the same index and nothing else, so what
    /// is over the first is held by the answers.
    #[test]
    fn eight_large_answers_at_once_hold_no_more_than_two() -> Fallible<()> {
        let [rest, one, eight] = [0, 1, 8].map(|clients| held(60_000, clients));
        let (rest, one, eight) = (rest?, one?, eight?);
        let (one, eight) = (one.saturating_sub(rest), eight.saturating_sub(rest));
        assert!(one > 1 << 20, "one held {one} bytes, so nothing was seen");
        assert!(eight <= 2 * one, "one held {one} bytes, eight {eight}");
        Ok(())
    }

    /// The most that a process holds at any time, in bytes, which makes an index of so many
    /// `files` and has it asked for every row by so many `clients` at once.
    fn held(files: usize, clients: usize) -> Fallible<u64> {
        let this = std::env::current_exe()?;
        let name = "questions::tests::many_ask_for_every_row";
        let output = Command::new(this)
            .args(["--exact", name, "--ignored", "--nocapture"])
            .env("KOJAST_TEST_FILES", files.to_string())
            .env("KOJAST_TEST_CLIENTS", clients.to_string())
            .output()?;
        let said = String::from_utf8_lossy(&output.stdout);
        let held = said.split("held ").nth(1).and_then(|s| s.split(';').next());
        let held = held.ok_or_else(|| format!("{output:?}"))?;
        Ok(held.trim().parse()?)
    }

    #[test]
    #[ignore = "the child of the test before, which says how many files and clients"]
    fn many_ask_for_every_row() -> Fallible<()> {
        let number = |name| -> Fallible<usize> { Ok(std::env::var(name)?.parse()?) };
        let clients = number("KOJAST_TEST_CLIENTS")?;
        let mut questions = made_up(number("KOJAST_TEST_FILES")?)?.0;
        questions.patience = HOUR;
        let all_there = std::sync::Barrier::new(clients);
        std::thread::scope(|scope| {
            for _ in 0..clients {
                scope.spawn(|| {
                    all_there.wait();
                    let line = r#"{"search":"e","limit":0,"sort":"size"}"#;
                    let answer = questions.answer(line, 32 << 20);
                    assert!(answer.is_some_and(|line| line.starts_with(b"{\"status\"")));
                });
            }
        });
        println!("held {};", most_held()?);
        Ok(())
    }

    /// In folders of 500, so that making it takes little more than it holds.
    fn made_up(files: usize) -> Fallible<(Questions, Receiver<Message>)> {
        let folder = Entry {
            kind: Kind::Folder,
            size: None,
            modified: 0,
        };
        questions_about(|above| {
            let (count, is_root) = match above.as_os_str().is_empty() {
                true => (files / 500, true),
                false => (500, false),
            };
            (0..count).map(move |n| match is_root {
                true => (
                    format!("folder with a name {n:05}").into(),
                    Look::Entry(folder),
                ),
                false => {
                    let size = n as u64 * 7919 % 10_007;
                    (
                        format!("File with a longer name {n:05}.txt").into(),
                        file(size),
                    )
                }
            })
        })
    }

    /// By this process, as the system counted it.
    fn most_held() -> Fallible<u64> {
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            let most = status.split("VmHWM:").nth(1).ok_or("no VmHWM")?;
            let most = most.split_whitespace().next().ok_or("no number")?;
            return Ok(most.parse::<u64>()? * 1024);
        }
        let (id, what) = (std::process::id(), "PeakPagedMemorySize64");
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(format!("(Get-Process -Id {id}).{what}"))
            .output()?;
        Ok(String::from_utf8(output.stdout)?.trim().parse()?)
    }

    /// X52. The entries are looked at before the first row is written, so the time is over
    /// while the rows are made. Both orders make them one by one.
    #[test]
    fn a_search_is_stopped_while_its_rows_are_made() -> Fallible<()> {
        let (questions, _messages) = questions()?;
        let reading = questions.latest.read().ok_or("it is over")?;
        let index = &reading.snapshot.index;
        for sort in [crate::Sort::Path, crate::Sort::Size] {
            let query = Query {
                text: "file",
                sort,
                limit: 0,
                view: crate::View::All,
                problems: 0,
            };
            let wanted = Wanted::new(&query).map_err(|e| e.to_string())?;
            let taken = Taken::at(Path::new("r"), 1, 1);
            let trust = reading.snapshot.trust(0, 0, taken);
            let go_on: Stop = Arc::new(|| false);
            let found =
                search_trusting(index, trust, &query, &wanted, &questions.searchers, &go_on);
            let found = found.map_err(|e| e.to_string())?;
            let asked = AtomicUsize::new(0);
            let third = || asked.fetch_add(1, Ordering::SeqCst) == 2;
            assert!(to_line_until(&found, usize::MAX, "", &third)?.is_none());
            assert_eq!(asked.load(Ordering::SeqCst), 3, "not asked again");
            let whole = to_line_until(&found, usize::MAX, "", &|| false)?;
            assert_eq!(whole, Some(to_line(&found, usize::MAX, "")?));
        }
        Ok(())
    }

    /// K116. The owner is told why, and nobody gets an answer after that.
    #[test]
    fn a_search_that_fails_ends_the_engine() -> Fallible<()> {
        let (mut questions, messages) = questions()?;
        // As in the tests of the pool: a share that panics is lost.
        questions.stops_with_a_panic = true;
        assert!(questions.answer("search file", usize::MAX).is_none());
        assert!(questions.answer("status", usize::MAX).is_none());
        let failed = messages.try_iter().map(|message| match message {
            Message::Ended(Err(e)) => e.to_string(),
            _ => "something else".into(),
        });
        let failed: Vec<_> = failed.collect();
        assert_eq!(failed, [Stopped::ShareLost.to_string()]);
        Ok(())
    }

    /// K142. Told apart by what a panic inside the search becomes: on the thread that asks it is
    /// one there, while a pool loses the share, on whichever thread.
    #[test]
    fn a_search_has_no_help_while_a_change_waits() -> Fallible<()> {
        for (waiting, expected) in [
            (0, "did not finish its part"),
            (1, "an answer could not be made"),
        ] {
            let (mut questions, messages) = questions()?;
            questions.stops_with_a_panic = true;
            (0..waiting).for_each(|_| questions.latest.raise());
            assert!(questions.answer("search file", usize::MAX).is_none());
            let Ok(Message::Ended(Err(error))) = messages.try_recv() else {
                return Err("no error".into());
            };
            assert!(error.to_string().contains(expected), "{waiting}: {error}");
        }
        Ok(())
    }

    /// As when the owner made the answers. Else one place for clients after the other would
    /// be lost, and the engine's own input, without a word.
    #[test]
    fn a_panic_on_the_thread_that_asks_ends_the_engine() -> Fallible<()> {
        let (questions, messages) = questions()?;
        let is_right = messages.try_recv().is_ok(); // Never.
        let panics = move || assert!(is_right, "on purpose");
        questions.amid_question.set(panics);
        let questions = Arc::new(questions);
        let asks = Arc::clone(&questions);
        let answer = std::thread::spawn(move || asks.answer("search file", usize::MAX)).join();
        assert!(answer.is_ok_and(|answer| answer.is_none()));
        assert!(matches!(messages.try_recv(), Ok(Message::Ended(Err(_)))));
        assert!(questions.answer("status", usize::MAX).is_none());
        Ok(())
    }
}
