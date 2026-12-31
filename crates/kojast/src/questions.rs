//! Answering questions, each on the thread of whoever asked: a client's place, or the reader of
//! the engine's own input. An answer is made from the latest snapshot (`snapshot.rs`), so the
//! thread that owns the index knows nothing of it and goes on with the changes meanwhile. It
//! is told only of what a question finds out: news of the root, and a failure in this program.
//!
//! **A large answer** is counted before it is made. If the counts of its rows and problems
//! alone say that it is over the bound, not one row is made. The others are made one at a time,
//! so that eight clients who ask for everything do not hold it eight times. Who had to wait for
//! that begins again when it has the turn, so its answer is no older than one that did not wait.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use kojast_core::{Caller, Stop, Stopped, Wanted};

use crate::answer::search_trusting;
use crate::engine::Message;
use crate::pool::Pool;
use crate::protocol::{
    LEAST_ROW, Line, Refusal, Request, StatusRequest, Taken, Written, length_of, line_of,
};
use crate::snapshot::{Latest, Reading};
use crate::{Error, Query};

/// How long a search may take, with the making of its rows (`docs/decisions.md`, K69). A debug
/// build makes rows some ten times slower, and its tests ask for the largest answer there is.
const SEARCH_PATIENCE: Duration = Duration::from_secs(if cfg!(debug_assertions) { 30 } else { 5 });

/// An answer of more bytes than this is large (`docs/decisions.md`, K82).
const LARGE: usize = 256 << 10;

/// What [`Stop`] points to.
type AskToStop = dyn Fn() -> bool + Send + Sync;

/// The turn to make a large answer. One has it at a time, and it goes on in the order in which
/// it was asked for: else who has just had it could take it again and again.
#[derive(Default)]
struct Turns {
    line: Mutex<InLine>,
    moved: Condvar,
}

#[derive(Default)]
struct InLine {
    /// The first has the turn, and the others wait.
    numbers: VecDeque<u64>,
    next: u64,
}

/// Given back when this is dropped, so also after an error, a panic or for a client that
/// has left meanwhile.
struct Turn<'a> {
    of: &'a Turns,
    /// Somebody was before it, so it had less than the patience for itself.
    has_waited: bool,
}

impl Turns {
    /// Waits for it so long at the most.
    fn take(&self, patience: Duration) -> Option<Turn<'_>> {
        // Nothing that can panic is done with the lock held, so a broken one says nothing.
        let mut line = self.line.lock().unwrap_or_else(PoisonError::into_inner);
        let number = line.next;
        line.next += 1;
        let has_waited = !line.numbers.is_empty();
        line.numbers.push_back(number);
        let is_not_first = |line: &mut InLine| line.numbers.front() != Some(&number);
        let waited = self.moved.wait_timeout_while(line, patience, is_not_first);
        let (mut line, waited) = waited.unwrap_or_else(PoisonError::into_inner);
        if waited.timed_out() {
            line.numbers.retain(|other| *other != number);
            return None;
        }
        Some(Turn {
            of: self,
            has_waited,
        })
    }
}

#[cfg(test)]
impl Questions {
    /// The turn, for a test elsewhere that makes others wait for it.
    pub fn hold_the_turn(&self) -> Option<impl Sized + '_> {
        self.turns.take(Duration::ZERO)
    }

    /// How many have the turn or wait for it.
    pub fn in_line(&self) -> usize {
        let line = self.turns.line.lock();
        line.unwrap_or_else(PoisonError::into_inner).numbers.len()
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let line = self.of.line.lock();
        line.unwrap_or_else(PoisonError::into_inner)
            .numbers
            .pop_front();
        self.of.moved.notify_all();
    }
}

/// What one question has used so far.
#[derive(Default)]
struct Spent<'a> {
    /// When its search began. The patience is counted from there, also if it begins again.
    begin: Option<Instant>,
    /// To make a large answer. Kept until the answer is made.
    turn: Option<Turn<'a>>,
}

impl Spent<'_> {
    fn begin(&mut self) -> Instant {
        *self.begin.get_or_insert_with(Instant::now)
    }

    fn has_waited(&self) -> bool {
        self.turn.as_ref().is_some_and(|turn| turn.has_waited)
    }
}

/// All that an answer needs, for any number of threads at once.
pub(crate) struct Questions {
    /// The root as answers show it.
    root: PathBuf,
    latest: Arc<Latest>,
    searchers: Pool,
    turns: Turns,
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
            turns: Turns::default(),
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
        let mut spent = Spent::default();
        loop {
            // What fails here is that the owner is gone, and `read` then says so.
            self.latest
                .look_at_root(|news| self.owner.send(Message::Root(news)).is_ok());
            let Some(reading) = self.latest.read() else {
                return Ok(None);
            };
            #[cfg(feature = "shadow-mode")]
            if spent.turn.is_none()
                && let Some(counts) = self.compared(line, reading.is_catching_up())
            {
                return Ok(Some(counts));
            }
            let answer = match Request::read(line) {
                Ok(Request::Search(request)) => {
                    self.search(&reading, &(&request).into(), bound, &mut spent)?
                }
                Ok(Request::Status(request)) => {
                    self.status(&reading, &request, bound, &mut spent)?
                }
                Err(refusal) => Some(refusal.line()),
            };
            // Changes can have come while it waited. To read only their count again is not
            // enough: they can be applied by now, and what was found before lacks them.
            if answer.is_some() {
                return Ok(answer);
            }
        }
    }

    /// `None` if it has waited for its turn and is to begin again, which is so once at the most.
    fn search<'a>(
        &'a self,
        reading: &Reading,
        query: &Query,
        bound: usize,
        spent: &mut Spent<'a>,
    ) -> Result<Option<Vec<u8>>, Error> {
        #[cfg(test)]
        self.amid_question.call();
        let taken = Taken::at(&self.root, reading.taken_at, reading.now);
        let snapshot = &reading.snapshot;
        // Its lists are filled when it is known that they fit; here they only count.
        let trust = snapshot.trust(reading.unapplied, 1, taken.clone());
        let wanted = match Wanted::new(query) {
            Ok(wanted) => wanted,
            Err(why) => return Ok(Some(Refusal::TooManyWords(why).line())),
        };
        let stop = self.stop(spent.begin());
        let index = &snapshot.index;
        let found = match reading.is_catching_up() {
            true => search_trusting(index, trust, query, &wanted, &Caller, &stop),
            false => search_trusting(index, trust, query, &wanted, &self.searchers, &stop),
        };
        let mut found = match found {
            Ok(found) => found,
            Err(Stopped::Asked) => return Ok(Some(self.stopped(spent))),
            Err(why) => return Err(Error::Search(why)),
        };
        let rows = match query.limit {
            0 => found.total,
            limit => found.total.min(limit),
        };
        let least = rows * LEAST_ROW + found.trust.least_of_problems(query.problems);
        let answer = || {
            found.trust = snapshot.trust(reading.unapplied, query.problems, taken);
            found
        };
        self.line(answer, least, bound, spent, &*stop)
    }

    /// As [`Questions::search`].
    fn status<'a>(
        &'a self,
        reading: &Reading,
        request: &StatusRequest,
        bound: usize,
        spent: &mut Spent<'a>,
    ) -> Result<Option<Vec<u8>>, Error> {
        let report = |problems| reading.snapshot.report(reading.unapplied, problems);
        let least = report(1).trust.least_of_problems(request.problems);
        let report = || report(request.problems);
        self.line(report, least, bound, spent, &|| false)
    }

    /// The line for an `answer` that takes `least` bytes or more, or the error in its place.
    /// Up to [`LARGE`] it is just made. `None` as in [`Questions::search`].
    fn line<'a, T: Line + Send>(
        &'a self,
        answer: impl FnOnce() -> T + Send,
        least: usize,
        bound: usize,
        spent: &mut Spent<'a>,
        stop: &AskToStop,
    ) -> Result<Option<Vec<u8>>, Error> {
        if least > bound {
            return Ok(Some(self.too_large(bound)));
        }
        if least > LARGE {
            return self.large_line(answer, bound, spent, stop);
        }
        let answer = answer();
        match line_of(&answer, bound.min(LARGE), 0, stop)? {
            Written::TooLarge if bound > LARGE => {
                self.large_line(move || answer, bound, spent, stop)
            }
            line => Ok(Some(self.or_error(line, bound, spent))),
        }
    }

    /// Waits for the turn, counts the line, and makes it if it is within the bound, in no more
    /// room than it needs. On a thread of its own: the allocator of Linux gives each thread a
    /// part of the memory and keeps there what was given back, so eight clients would hold it
    /// eight times all the same. The part of a thread that has ended goes to the next.
    fn large_line<'a, T: Line>(
        &'a self,
        answer: impl FnOnce() -> T + Send,
        bound: usize,
        spent: &mut Spent<'a>,
        stop: &AskToStop,
    ) -> Result<Option<Vec<u8>>, Error> {
        if spent.turn.is_none() {
            let patience = self.patience.saturating_sub(spent.begin().elapsed());
            spent.turn = self.turns.take(patience);
            if spent.turn.is_none() {
                return Ok(Some(self.busy()));
            }
            if spent.has_waited() {
                return Ok(None);
            }
        }
        let mut answer = Some(answer);
        let mut make = || -> Result<_, Error> {
            // What comes next can be a sort, which is not stopped.
            let Some(answer) = answer.take().filter(|_| !stop()) else {
                return Ok(Written::Stopped);
            };
            let answer = answer();
            Ok(match length_of(&answer, bound, stop)? {
                Written::Whole(length) => line_of(&answer, length, length + 1, stop)?,
                Written::TooLarge => Written::TooLarge,
                Written::Stopped => Written::Stopped,
            })
        };
        let made = thread::scope(|scope| {
            let maker = thread::Builder::new().spawn_scoped(scope, &mut make);
            maker.ok().map(|maker| maker.join()) // Dropped: this thread makes it then.
        });
        let line = match made {
            Some(Ok(line)) => line,
            Some(Err(panic)) => resume_unwind(panic),
            None => make(),
        };
        Ok(Some(self.or_error(line?, bound, spent)))
    }

    fn or_error(&self, line: Written<Vec<u8>>, bound: usize, spent: &Spent) -> Vec<u8> {
        match line {
            Written::Whole(line) => line,
            Written::TooLarge => self.too_large(bound),
            Written::Stopped => self.stopped(spent),
        }
    }

    fn too_large(&self, bound: usize) -> Vec<u8> {
        let or_else = self.or_else.clone();
        Refusal::AnswerTooLarge { bound, or_else }.line()
    }

    fn stopped(&self, spent: &Spent) -> Vec<u8> {
        match spent.has_waited() {
            // The wait took of its time, so asked again it may well be made.
            true => self.busy(),
            false => Refusal::SearchStopped(self.patience.as_secs()).line(),
        }
    }

    fn busy(&self) -> Vec<u8> {
        Refusal::Busy(self.patience.as_secs()).line()
    }

    /// Says that it is enough when a search that began then has had its time.
    fn stop(&self, begin: Instant) -> Stop {
        let patience = self.patience;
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
    use crate::protocol::{ROWS_MADE, to_line};
    use crate::snapshot::Snapshot;
    use crate::{Entry, Kind};

    type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

    /// Longer than any wait here takes, and short enough for a test that waits in vain to end.
    const LIMIT: Duration = Duration::from_secs(120);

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
        let latest = Latest::new(snapshot_about(names_in)?, || 1, || Ok(None));
        let (owner, messages) = channel();
        let or_else = String::new();
        let questions = Questions::new(Path::new("r"), Arc::new(latest), 2, or_else, owner)?;
        Ok((questions, messages))
    }

    fn snapshot_about<T: Iterator<Item = (OsString, Look)>>(
        names_in: impl Fn(&Path) -> T,
    ) -> Fallible<Snapshot> {
        let mut live = Live::new();
        while let Some(work) = live.next_work() {
            if let Work::List(folder, point) = work {
                let names = names_in(&folder).collect();
                live.listed(&folder, point, Listing::Names(names))?;
            }
        }
        Ok(Snapshot::of(&live))
    }

    /// Issue 51. Nothing has to be made to know that 20,000 rows are more than this.
    #[test]
    fn an_answer_far_over_the_bound_is_refused_before_a_row_is_made() -> Fallible<()> {
        let (questions, _messages) = questions()?;
        // Whoever makes one on another thread needs it, and would be told that others are busy.
        let _turn = questions.turns.take(LIMIT);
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

    /// To the byte, on both sides of [`LARGE`], whether the count of the rows says it already
    /// or not. What is made is the same with any bound.
    #[test]
    fn an_answer_of_exactly_the_bound_is_sent_and_one_byte_more_is_not() -> Fallible<()> {
        let (questions, _messages) = questions()?;
        for limit in [1, 4000, 5000, 0] {
            for sort in ["path", "size"] {
                let line = format!(r#"{{"search":"file","limit":{limit},"sort":"{sort}"}}"#);
                let whole = questions.answer(&line, usize::MAX).ok_or("no answer")?;
                let rows = serde_json::from_slice::<Value>(&whole)?["results"].take();
                let expected = if limit == 0 { 20_000 } else { limit };
                assert_eq!(rows.as_array().map(Vec::len), Some(expected), "{line}");
                let length = whole.len() - 1;
                assert_eq!(questions.answer(&line, length).as_ref(), Some(&whole));
                if length > LARGE {
                    assert_eq!(whole.capacity(), whole.len(), "more room than it needs");
                }
                let refused = questions.answer(&line, length - 1).ok_or("no answer")?;
                let refused: Value = serde_json::from_slice(&refused)?;
                assert_eq!(refused["code"], "too_large", "{line}");
            }
        }
        Ok(())
    }

    /// Its count says nothing, so this is found out while it is written.
    #[test]
    fn one_row_longer_than_a_large_answer_is_sent_whole() -> Fallible<()> {
        let name = "n".repeat(50_000);
        let folder = Entry {
            kind: Kind::Folder,
            size: None,
            modified: 0,
        };
        let (questions, _messages) = questions_about(|above| {
            let depth = above.components().count();
            let next = match depth {
                7 => file(1),
                _ => Look::Entry(folder),
            };
            (depth < 8)
                .then(|| (format!("{depth}{name}").into(), next))
                .into_iter()
        })?;
        let line = r#"{"search":"7n"}"#;
        let answer = questions.answer(line, 32 << 20).ok_or("no answer")?;
        assert!(answer.len() > LARGE + 100_000, "{}", answer.len());
        let answer: Value = serde_json::from_slice(&answer)?;
        let path: PathBuf = (0..8).map(|depth| format!("{depth}{name}")).collect();
        assert_eq!(answer["results"][0]["path"], serde_json::json!(path));
        assert_eq!(answer["total"], 1);
        for bound in [1000, LARGE, LARGE + 1] {
            let refused = questions.answer(line, bound).ok_or("no answer")?;
            let refused: Value = serde_json::from_slice(&refused)?;
            assert_eq!(refused["code"], "too_large");
        }
        Ok(())
    }

    /// About 20,000 entries that failed: a large answer whose time is not that of a search, so
    /// without any patience it shows only whether the turn was free.
    fn questions_about_problems() -> Fallible<Questions> {
        let mut live = Live::new();
        for n in 0..20_000 {
            live.failed
                .insert(format!("failed {n}").into(), "no".into());
        }
        let latest = Latest::new(Snapshot::of(&live), || 1, || Ok(None));
        // Nobody reads the messages: there are none.
        let owner = channel().0;
        let mut questions =
            Questions::new(Path::new("r"), Arc::new(latest), 1, String::new(), owner)?;
        questions.patience = Duration::ZERO;
        Ok(questions)
    }

    const ALL_PROBLEMS: &str = r#"{"status":true,"problems":0}"#;

    fn field(answer: Option<Vec<u8>>, name: &str) -> Fallible<Value> {
        let answer = answer.ok_or("the engine ended")?;
        Ok(serde_json::from_slice::<Value>(&answer)?[name].take())
    }

    #[test]
    fn who_gets_no_turn_is_told_by_a_code_and_a_small_answer_needs_none() -> Fallible<()> {
        let questions = questions_about_problems()?;
        let turn = questions.turns.take(LIMIT);
        assert_eq!(
            field(questions.answer(ALL_PROBLEMS, usize::MAX), "code")?,
            "busy"
        );
        let count =
            field(questions.answer("status", usize::MAX), "failed_entries")?["count"].take();
        assert_eq!(count, 20_000);
        // It would be refused in any case, so it does not wait for that.
        let refused = questions.answer(ALL_PROBLEMS, 400_000);
        assert_eq!(field(refused, "code")?, "too_large");
        drop(turn);
        let list = field(questions.answer(ALL_PROBLEMS, usize::MAX), "failed_entries")?;
        assert_eq!(list["first"].as_array().map(Vec::len), Some(20_000));
        Ok(())
    }

    /// Its time went into the waiting, so to ask again can help, and a program is told so. Who
    /// did not wait is told that the search was stopped.
    #[test]
    fn who_gets_the_turn_too_late_is_told_by_the_same_code() -> Fallible<()> {
        let mut questions = questions_about_problems()?;
        questions.patience = LIMIT;
        let reading = questions.latest.read().ok_or("no state")?;
        // With its turn the time is over.
        let ask = || {
            let mut spent = Spent::default();
            let mut line = || {
                let report = || reading.snapshot.report(reading.unapplied, 0);
                questions.line(report, LARGE + 1, usize::MAX, &mut spent, &|| true)
            };
            // As `make`: who has waited begins again.
            let made = line().and_then(|made| made.map_or_else(&mut line, |made| Ok(Some(made))));
            made.map_err(|e| e.to_string())
        };
        let turn = questions.turns.take(LIMIT);
        let late = thread::scope(|scope| {
            let late = scope.spawn(ask);
            while questions.in_line() < 2 && !late.is_finished() {
                thread::yield_now();
            }
            drop(turn);
            late.join()
        });
        let late = late.map_err(|_| "a panic")??;
        assert_eq!(field(late, "code")?, "busy");
        assert_eq!(field(ask()?, "code")?, Value::Null);
        Ok(())
    }

    /// The answer to `line`, which waits for its turn until `meanwhile` is done, and how long
    /// it took from then.
    fn after_a_wait(
        questions: &Questions,
        line: &str,
        meanwhile: impl FnOnce(),
    ) -> Fallible<(Vec<u8>, Duration)> {
        let turn = questions.turns.take(LIMIT);
        let (answer, took) = thread::scope(|scope| {
            let late = scope.spawn(|| questions.answer(line, usize::MAX));
            while questions.in_line() < 2 && !late.is_finished() {
                thread::yield_now();
            }
            meanwhile();
            let begin = Instant::now();
            drop(turn);
            (late.join(), begin.elapsed())
        });
        Ok((answer.map_err(|_| "a panic")?.ok_or("no answer")?, took))
    }

    const EVERY_FILE: &str = r#"{"search":"file","limit":0}"#;

    /// Issue 102. It is sent long after the change is known, so it must not say `live`.
    #[test]
    fn an_answer_that_waited_knows_of_a_change_that_came_meanwhile() -> Fallible<()> {
        let (mut questions, _messages) = questions()?;
        questions.patience = LIMIT;
        let (answer, _) = after_a_wait(&questions, EVERY_FILE, || questions.latest.raise())?;
        let answer: Value = serde_json::from_slice(&answer)?;
        let status = field(questions.answer("status", usize::MAX), "state")?;
        assert_eq!(status, "behind");
        assert_eq!((&answer["state"], &answer["pending"]), (&status, &1.into()));
        Ok(())
    }

    /// Issue 102. By then the index is live again, and the rows found before the wait are not
    /// what it holds: to read only the state again would call them `live`.
    #[test]
    fn an_answer_that_waited_has_what_was_applied_meanwhile() -> Fallible<()> {
        let (mut questions, _messages) = questions()?;
        questions.patience = LIMIT;
        let next =
            snapshot_about(|_| (0..20_001).map(|n| (format!("file {n:05}").into(), file(1))))?;
        let (answer, _) = after_a_wait(&questions, EVERY_FILE, || {
            questions.latest.raise();
            assert!(questions.latest.publish(next, 1));
        })?;
        let answer: Value = serde_json::from_slice(&answer)?;
        assert_eq!(
            (&answer["state"], &answer["total"]),
            (&"live".into(), &20_001.into())
        );
        Ok(())
    }

    /// After an answer, a refusal that needed the count, and a panic the turn is free, and it
    /// goes to who waits for it, also if that one's client has left: nobody reads its answer.
    #[test]
    fn a_turn_is_always_given_back() -> Fallible<()> {
        let mut questions = questions_about_problems()?;
        let is_free = |questions: &Questions| questions.turns.take(Duration::ZERO).is_some();
        // Less than it takes and more than its count says.
        let refused = questions.answer(ALL_PROBLEMS, 500_000);
        assert_eq!(field(refused, "code")?, "too_large");
        assert!(is_free(&questions));
        let panics = catch_unwind(AssertUnwindSafe(|| {
            let _turn = questions.turns.take(LIMIT);
            assert!(is_free(&questions), "on purpose");
        }));
        assert!(panics.is_err() && is_free(&questions));

        questions.patience = LIMIT;
        let turn = questions.turns.take(LIMIT);
        let done = AtomicUsize::new(0);
        thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| {
                    drop(questions.answer(ALL_PROBLEMS, usize::MAX));
                    done.fetch_add(1, Ordering::SeqCst);
                });
            }
            assert_eq!(done.load(Ordering::SeqCst), 0);
            drop(turn);
        });
        assert_eq!(done.load(Ordering::SeqCst), 3);
        assert!(is_free(&questions));
        Ok(())
    }

    /// Where it is made, on the thread of its own. The panic goes on to who asked, with its
    /// words, and ends the engine there (`a_panic_on_the_thread_that_asks_ends_the_engine`).
    #[test]
    fn a_panic_while_a_large_answer_is_made_gives_back_the_turn() -> Fallible<()> {
        let questions = questions_about_problems()?;
        let reading = questions.latest.read().ok_or("no state")?;
        let is_right = std::env::args().count() == 0; // Never.
        let asker = thread::current().id();
        let panics = || {
            assert_ne!(thread::current().id(), asker, "not on a thread of its own");
            assert!(is_right, "on purpose");
            reading.snapshot.report(reading.unapplied, 0)
        };
        let made = catch_unwind(AssertUnwindSafe(|| {
            let mut spent = Spent::default();
            let line = questions.line(panics, LARGE + 1, usize::MAX, &mut spent, &|| false);
            line.is_ok()
        }));
        let panic = made.err().ok_or("no panic")?;
        assert_eq!(panic.downcast_ref(), Some(&"on purpose"));
        assert_eq!(questions.in_line(), 0);
        let list = field(questions.answer(ALL_PROBLEMS, usize::MAX), "failed_entries")?;
        assert_eq!(list["first"].as_array().map(Vec::len), Some(20_000));
        Ok(())
    }

    /// Also past one who has given up.
    #[test]
    fn turns_are_had_in_the_order_they_were_asked_for() -> Fallible<()> {
        let turns = Turns::default();
        let waiting =
            || -> Fallible<usize> { Ok(turns.line.lock().map_err(|_| "a panic")?.numbers.len()) };
        let had = Mutex::new(Vec::new());
        let first = turns.take(LIMIT);
        thread::scope(|scope| -> Fallible<()> {
            for n in 0..5 {
                let (turns, had) = (&turns, &had);
                scope.spawn(move || {
                    let turn = turns.take(LIMIT);
                    if turn.is_some() {
                        had.lock().unwrap_or_else(PoisonError::into_inner).push(n);
                    }
                    drop(turn);
                });
                while waiting()? < n + 2 {
                    thread::yield_now();
                }
                assert!(turns.take(Duration::ZERO).is_none());
            }
            drop(first);
            Ok(())
        })?;
        assert_eq!(*had.lock().map_err(|_| "a panic")?, [0, 1, 2, 3, 4]);
        assert_eq!(waiting()?, 0);
        Ok(())
    }

    /// Times and bytes on the tree of X69, printed and judged by nobody.
    #[test]
    #[ignore = "measures and judges nothing"]
    fn every_row_in_numbers() -> Fallible<()> {
        let (questions, _messages) = made_up(200_000)?;
        for sort in ["size", "path"] {
            let line = format!(r#"{{"search":"e","limit":0,"sort":"{sort}"}}"#);
            let mut times = Vec::new();
            let mut length = 0;
            for _ in 0..21 {
                let begin = Instant::now();
                length = questions
                    .answer(&line, 32 << 20)
                    .map_or(0, |line| line.len());
                times.push(begin.elapsed().as_millis());
            }
            times.sort_unstable();
            println!(
                "by {sort}: {length} bytes, ms {} {} {}",
                times[0], times[10], times[20]
            );
            // What who has waited does twice: all but the making of the rows.
            let one = line.replace(r#""limit":0"#, r#""limit":1"#);
            let mut times = Vec::new();
            for _ in 0..21 {
                let begin = Instant::now();
                drop(questions.answer(&one, 32 << 20));
                times.push(begin.elapsed().as_micros());
            }
            times.sort_unstable();
            println!(
                "by {sort}, one row: us {} {} {}",
                times[0], times[10], times[20]
            );
            // With the second search of who has waited, from the moment it has the turn.
            let mut times = Vec::new();
            for _ in 0..21 {
                times.push(after_a_wait(&questions, &line, || ())?.1.as_millis());
            }
            times.sort_unstable();
            println!(
                "by {sort}, after a wait: ms {} {} {}",
                times[0], times[10], times[20]
            );
        }
        for clients in [0, 1, 8] {
            for sort in ["path", "size"] {
                let (held, length) = held(200_000, clients, sort)?;
                println!("{clients} clients by {sort}: {held} bytes held, {length} in an answer");
            }
        }
        Ok(())
    }

    /// X71, X135. The rows go out as they are made, so most of them are never held together.
    /// Each count is of a process of its own, which makes the same index and nothing else, so
    /// what is over the first is held by the answer.
    #[test]
    fn an_answer_with_every_row_holds_less_than_half_of_it() -> Fallible<()> {
        for sort in ["path", "size"] {
            let rest = held(100_000, 0, sort)?.0;
            let (one, length) = held(100_000, 1, sort)?;
            let one = one.saturating_sub(rest);
            assert!(length > 8 << 20, "{length} bytes, so nothing was seen");
            assert!(one <= length / 2, "by {sort}: {one} held of {length} bytes");
        }
        Ok(())
    }

    /// X72, X-W26d1-1. None of the eight reads on before all have had the first of their answer, so
    /// what each holds for a slow reader is held at one time.
    #[test]
    fn eight_clients_that_read_slowly_hold_no_more_than_two_answers() -> Fallible<()> {
        let rest = held(100_000, 0, "size")?.0;
        let (eight, length) = held(100_000, 8, "size")?;
        let eight = eight.saturating_sub(rest);
        assert!(length > 8 << 20, "{length} bytes, so nothing was seen");
        assert!(
            eight <= 2 * length,
            "{eight} held for answers of {length} bytes"
        );
        Ok(())
    }

    /// The most that a process holds at any time, in bytes, which makes an index of so many
    /// `files` and has it asked for every row by so many `clients` at once; and the length of
    /// one answer.
    fn held(files: usize, clients: usize, sort: &str) -> Fallible<(u64, u64)> {
        let this = std::env::current_exe()?;
        let name = "questions::tests::many_ask_for_every_row";
        let output = Command::new(this)
            .args(["--exact", name, "--ignored", "--nocapture"])
            .env("KOJAST_TEST_FILES", files.to_string())
            .env("KOJAST_TEST_CLIENTS", clients.to_string())
            .env("KOJAST_TEST_SORT", sort)
            .output()?;
        let said = String::from_utf8_lossy(&output.stdout);
        let number = |what| -> Fallible<u64> {
            let number = said.split(what).nth(1).and_then(|s| s.split(';').next());
            let number = number.ok_or_else(|| format!("{output:?}"))?;
            Ok(number.trim().parse()?)
        };
        Ok((number("held ")?, number("length ")?))
    }

    #[test]
    #[ignore = "the child of the tests before, which say how many files and clients"]
    fn many_ask_for_every_row() -> Fallible<()> {
        let number = |name| -> Fallible<usize> { Ok(std::env::var(name)?.parse()?) };
        let clients = number("KOJAST_TEST_CLIENTS")?;
        let sort = std::env::var("KOJAST_TEST_SORT")?;
        let line = format!(r#"{{"search":"e","limit":0,"sort":"{sort}"}}"#);
        let mut questions = made_up(number("KOJAST_TEST_FILES")?)?.0;
        questions.patience = LIMIT;
        let all_there = std::sync::Barrier::new(clients);
        let (begun, length) = (AtomicUsize::new(0), AtomicUsize::new(0));
        thread::scope(|scope| {
            for _ in 0..clients {
                scope.spawn(|| {
                    all_there.wait();
                    let (mut sent, mut end) = (0, Vec::new());
                    let answered = send(&questions, &line, 32 << 20, &mut |bytes| {
                        if sent == 0 {
                            assert!(bytes.starts_with(b"{\"status\""));
                            begun.fetch_add(1, Ordering::SeqCst);
                            let begin = Instant::now();
                            while begun.load(Ordering::SeqCst) < clients {
                                assert!(begin.elapsed() < LIMIT, "one waits for another");
                                thread::sleep(Duration::from_millis(1));
                            }
                        }
                        sent += bytes.len();
                        end = bytes[bytes.len().saturating_sub(3)..].to_vec();
                        Ok(())
                    });
                    // The places of an engine do not end after an answer either.
                    all_there.wait();
                    assert!(matches!(answered, Some(Ok(()))) && end.ends_with(b"\n"));
                    length.store(sent, Ordering::SeqCst);
                });
            }
        });
        let length = length.load(Ordering::SeqCst);
        println!("held {}; length {length};", most_held()?);
        Ok(())
    }

    /// Has `line` answered, and what goes to the client in one piece given to `to`.
    fn send(
        questions: &Questions,
        line: &str,
        bound: usize,
        to: &mut dyn FnMut(&[u8]) -> std::io::Result<()>,
    ) -> Option<std::io::Result<()>> {
        questions.answer(line, bound).map(|answer| to(&answer))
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
            assert_eq!(line_of(&found, usize::MAX, 0, &third)?, Written::Stopped);
            assert_eq!(asked.load(Ordering::SeqCst), 3, "not asked again");
            // And while they are counted.
            asked.store(0, Ordering::SeqCst);
            assert_eq!(length_of(&found, usize::MAX, &third)?, Written::Stopped);
            assert_eq!(asked.load(Ordering::SeqCst), 3, "not asked again");
            // The rows are written the short way, and the line is the same.
            let whole = line_of(&found, usize::MAX, 0, &|| false)?;
            assert_eq!(whole, Written::Whole(to_line(&found, usize::MAX, "")?));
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
        let answer = thread::spawn(move || asks.answer("search file", usize::MAX)).join();
        assert!(answer.is_ok_and(|answer| answer.is_none()));
        assert!(matches!(messages.try_recv(), Ok(Message::Ended(Err(_)))));
        assert!(questions.answer("status", usize::MAX).is_none());
        Ok(())
    }
}
