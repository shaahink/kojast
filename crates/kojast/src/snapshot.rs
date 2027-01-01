//! What answers are made from: the last state that the owner of the index has published, and
//! what is known to have come since. Both are asked for in one hold of a lock, so an answer
//! cannot say `complete` of a snapshot that lacks a change the engine knows of.
//!
//! A change is known from the moment its batch is read from the feed ([`Latest::raise`]) or a
//! look at the root finds it. It counts as unapplied until a snapshot that has it is published.
//!
//! A look at the root that fails with an error that says nothing about it ends nothing. The
//! root is then among the unwatched folders of every answer until a look succeeds. Its cause can
//! have made looks below the root fail too, and no event says that it has passed. So the look
//! that succeeds is then news, if there is anything that it could put right.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use kojast_core::live::{Change, Event, Live};
use kojast_core::{Index, Problem, ProblemsByPath};

use crate::protocol::{Following, PROTOCOL, Problems, Report, State, Trust, VERSION};
use crate::walk::is_gone;

/// The index at one moment, and all else that an answer says of it. It costs little to make:
/// the entries and the lists are shared with the owner until it changes them.
pub(crate) struct Snapshot {
    pub index: Index,
    scanned: bool,
    /// Folders that wait to be listed.
    waiting: usize,
    unwatched: ProblemsByPath,
    refused: ProblemsByPath,
    failed: ProblemsByPath,
    marker: Option<String>,
    events: u64,
    lost: u64,
    /// When the engine's first scan began, in seconds since 1970, and how long it took, in
    /// milliseconds. Not known from a [`Live`]: the owner says both (`engine.rs`).
    pub scan: (Option<i64>, Option<u64>),
}

impl Snapshot {
    pub fn of(live: &Live) -> Self {
        let marker = live.marker.as_ref();
        let mut unwatched = live.unwatched.clone();
        if let Some(why) = live.root_is_tried() {
            unwatched.insert(PathBuf::new(), why.to_string());
        }
        Snapshot {
            index: live.index().snapshot(),
            scanned: live.scanned,
            waiting: live.waiting(),
            unwatched,
            refused: live.refused.clone(),
            failed: live.failed.clone(),
            marker: marker.map(|name| name.to_string_lossy().into_owned()),
            events: live.events,
            lost: live.lost,
            scan: (None, None),
        }
    }

    /// The same while the last look at the root failed, and `why`.
    fn without_root(&self, why: &str) -> Self {
        let mut unwatched = self.unwatched.clone();
        unwatched.insert(PathBuf::new(), why.to_string());
        Snapshot {
            index: self.index.snapshot(),
            unwatched,
            refused: self.refused.clone(),
            failed: self.failed.clone(),
            marker: self.marker.clone(),
            ..*self
        }
    }

    /// How far it can be trusted while `unapplied` batches of the feed are not in it. Each
    /// list names `most` paths, or all if that is 0.
    pub fn trust<T>(&self, unapplied: usize, most: usize, taken: T) -> Trust<T> {
        let following = Following {
            scanned: self.scanned,
            pending: self.waiting + unapplied,
            unwatched: problems(&self.unwatched, most),
        };
        let refused = problems(&self.refused, most);
        let failed = problems(&self.failed, most);
        Trust::judge(Some(following), refused, failed, taken)
    }

    /// The answer to `status`.
    pub fn report(&self, unapplied: usize, most_problems: usize) -> Report {
        Report {
            trust: self.trust(unapplied, most_problems, ()),
            marker: self.marker.clone(),
            events: self.events,
            lost: self.lost,
            entries: self.index.len(),
            version: Some(VERSION.into()),
            protocol: Some(PROTOCOL),
            process: Some(std::process::id()),
            scan_began: self.scan.0,
            scan_ms: self.scan.1,
        }
    }
}

fn problems(all: &ProblemsByPath, most: usize) -> Problems {
    let problem = |(path, error): (&PathBuf, &String)| Problem {
        path: path.clone(),
        error: error.clone(),
    };
    Problems::of(all.iter().map(problem), most)
}

/// Asks the system for news of the root that the feed does not deliver. An error as for a path
/// that leads nowhere means that the root is gone or is another folder; any other says nothing
/// about it.
type LookAtRoot = Box<dyn FnMut() -> io::Result<Option<Event>> + Send>;

/// The latest snapshot, for all threads.
pub(crate) struct Latest {
    /// Held over the look, the count of what it found and the message about that. Otherwise
    /// one thread takes the news, and another sees none and says `complete`.
    root: Mutex<LookAtRoot>,
    held: Mutex<Held>,
    /// The seconds since 1970. Read under the lock, so no time is before one that was kept.
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    #[cfg(test)]
    amid_publishing: Hook,
    #[cfg(test)]
    after_look: Hook,
}

/// What must be seen and changed together.
struct Held {
    snapshot: Arc<Snapshot>,
    /// Batches and news of the root that are known and not in the snapshot.
    unapplied: usize,
    /// The last moment at which the index was live, before the first of those: then it had
    /// everything. At first the start of the engine, before which nobody was looking.
    live_at: i64,
    /// Why the last look at the root failed, if it did. Kept here and not by the owner, so that
    /// no answer comes between the look and the naming.
    look_failed: Option<String>,
    /// Whether anything can have been looked at below the root since the last look at it that
    /// succeeded. Not since the first that failed: nobody may have asked before that.
    may_have_missed: bool,
    /// The engine ends, so nothing is answered any more.
    is_over: bool,
}

/// What one answer is made from.
pub(crate) struct Reading {
    pub snapshot: Arc<Snapshot>,
    pub unapplied: usize,
    /// The last moment at which the index was live, and the present one.
    pub taken_at: i64,
    pub now: i64,
}

impl Reading {
    /// Whether changes wait to be applied. Then the other processors are for whoever applies
    /// them, and a search has one thread (`docs/decisions.md`, K142).
    pub fn is_catching_up(&self) -> bool {
        let state = self.snapshot.trust(self.unapplied, 1, ()).state;
        matches!(state, State::Scanning | State::Behind)
    }
}

impl Held {
    fn is_live(&self) -> bool {
        let state = self.snapshot.trust(self.unapplied, 1, ()).state;
        self.look_failed.is_none() && state == State::Live
    }

    /// Whether nothing waits to be looked at, as far as anybody but the owner can tell. The root
    /// is asked for again while it is unwatched.
    fn is_settled(&self) -> bool {
        let snapshot = &self.snapshot;
        let is_quiet = self.unapplied == 0 && snapshot.waiting == 0 && snapshot.scanned;
        is_quiet && !snapshot.unwatched.contains_key(Path::new(""))
    }

    /// Whether the cause of the failed looks at the root can have lost anything below it. What
    /// is lost is named, but what is not published yet may be too.
    fn has_missed(&self) -> bool {
        let named = [
            &self.snapshot.failed,
            &self.snapshot.refused,
            &self.snapshot.unwatched,
        ];
        let is_named = named.iter().any(|problems| !problems.is_empty());
        self.may_have_missed && (is_named || !self.is_settled())
    }

    /// To be called before something becomes known that ends being live.
    fn keep_time(&mut self, now: i64) {
        if self.is_live() {
            self.live_at = now;
        }
    }
}

impl Latest {
    pub fn new(
        first: Snapshot,
        clock: impl Fn() -> i64 + Send + Sync + 'static,
        root: impl FnMut() -> io::Result<Option<Event>> + Send + 'static,
    ) -> Self {
        let mut held = Held {
            snapshot: Arc::new(first),
            unapplied: 0,
            live_at: clock(),
            look_failed: None,
            may_have_missed: false,
            is_over: false,
        };
        held.may_have_missed = !held.is_settled();
        Latest {
            root: Mutex::new(Box::new(root)),
            held: Mutex::new(held),
            clock: Box::new(clock),
            #[cfg(test)]
            amid_publishing: Hook::default(),
            #[cfg(test)]
            after_look: Hook::default(),
        }
    }

    /// A thread that panicked with the lock may have left half of a change, so it is over.
    fn lock(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(|broken| {
            let mut held = broken.into_inner();
            held.is_over = true;
            held
        })
    }

    /// One more change is known. To be called before the owner is told of it.
    pub fn raise(&self) {
        let mut held = self.lock();
        held.keep_time((self.clock)());
        held.unapplied += 1;
        held.may_have_missed = true;
    }

    /// Keeps why the latest look at the root failed.
    fn look_failed(&self, why: String) {
        let mut held = self.lock();
        held.keep_time((self.clock)());
        held.look_failed = Some(why);
    }

    /// The latest look at the root succeeded and found `news`, if any. Gives the news there is
    /// for the owner, which is counted as in [`Latest::raise`]. In one hold, so nothing is live
    /// between. If it is the first after one that failed, and something can be lost, the root
    /// counts as touched: that has it listed, and what failed below it. A folder that is not
    /// watched is read with all below it.
    fn look_succeeded(&self, news: Option<Event>) -> Option<Event> {
        let mut held = self.lock();
        let has_missed = held.look_failed.is_some() && held.has_missed();
        let touched = || Event::Name(PathBuf::new(), Change::Touched);
        let news = news.or_else(|| has_missed.then(touched));
        if news.is_some() {
            held.keep_time((self.clock)());
            held.unapplied += 1;
        }
        held.look_failed = None;
        held.may_have_missed = !held.is_settled();
        news
    }

    /// Whether the last look at the root said nothing about it.
    pub fn last_look_failed(&self) -> bool {
        self.lock().look_failed.is_some()
    }

    /// For the owner: from now on this is the latest, and it has `applied` more of what was
    /// counted. False if the engine is to end; then a message says why.
    pub fn publish(&self, snapshot: Snapshot, applied: usize) -> bool {
        let snapshot = Arc::new(snapshot);
        let mut held = self.lock();
        let before = std::mem::replace(&mut held.snapshot, snapshot);
        #[cfg(test)]
        self.amid_publishing.call();
        held.unapplied -= applied;
        let goes_on = !held.is_over;
        drop(held);
        drop(before); // If nobody reads it any more this takes a moment, so not under the lock.
        goes_on
    }

    /// `None` if the engine ends.
    pub fn read(&self) -> Option<Reading> {
        let held = self.lock();
        let now = (self.clock)();
        (!held.is_over).then(|| Reading {
            snapshot: match &held.look_failed {
                None => Arc::clone(&held.snapshot),
                Some(why) => Arc::new(held.snapshot.without_root(why)),
            },
            unapplied: held.unapplied,
            taken_at: if held.is_live() { now } else { held.live_at },
            now,
        })
    }

    /// To be done before each answer. News is counted and given to `tell`, which hands it to
    /// the owner. So is the error if the root is gone, and nothing is answered from now on. After
    /// any other error there is nothing to tell: the root is named, and the next answer, which
    /// looks again, takes that back if it can.
    pub fn look_at_root<T>(&self, tell: impl FnOnce(io::Result<Event>) -> T) -> Option<T> {
        let mut root = self.root.lock(); // To the end of this function.
        let gone = match &mut root {
            Ok(look) => match look() {
                Ok(news) => {
                    #[cfg(test)]
                    self.after_look.call();
                    return self.look_succeeded(news).map(|event| tell(Ok(event)));
                }
                Err(e) if !is_gone(&e) => {
                    #[cfg(test)]
                    self.after_look.call();
                    self.look_failed(e.to_string());
                    return None;
                }
                Err(e) => e,
            },
            Err(_) => io::Error::other("a thread failed while it looked"),
        };
        let told = tell(Err(gone));
        self.end();
        Some(told)
    }

    /// Nothing is answered any more. The owner must be told why before that, or be the one
    /// that calls this.
    pub fn end(&self) {
        self.lock().is_over = true;
    }
}

/// Something that a test does in the middle of a function.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Hook(std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>);

#[cfg(test)]
impl Hook {
    pub fn set(&self, what: impl Fn() + Send + Sync + 'static) {
        assert!(self.0.set(Box::new(what)).is_ok(), "only once");
    }

    pub fn call(&self) {
        if let Some(what) = self.0.get() {
            what();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Weak;
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

    use kojast_core::live::{Listing, Work};

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// The index of an empty root that is listed, or is not yet.
    fn snapshot(is_listed: bool) -> Result<Snapshot, Box<dyn std::error::Error>> {
        let mut live = Live::new();
        if is_listed && let Some(Work::List(root, point)) = live.next_work() {
            live.listed(&root, point, Listing::Names(Vec::new()))?;
        }
        Ok(Snapshot::of(&live))
    }

    fn latest(clock: impl Fn() -> i64 + Send + Sync + 'static) -> Result<Latest, String> {
        let first = snapshot(true).map_err(|e| e.to_string())?;
        Ok(Latest::new(first, clock, || Ok(None)))
    }

    /// Whether the hook that `find` names was reached, and `is_held` said true there each time.
    fn found_held(
        latest: Latest,
        find: impl Fn(&Latest) -> &Hook,
        is_held: impl Fn(&Latest) -> bool + Send + Sync + 'static,
        act: impl FnOnce(&Latest),
    ) -> bool {
        let latest = Arc::new(latest);
        let was_held = Arc::new(AtomicBool::new(false));
        let (weak, found): (Weak<Latest>, _) = (Arc::downgrade(&latest), Arc::clone(&was_held));
        find(&latest).set(move || {
            let is_held = weak.upgrade().is_some_and(|latest| is_held(&latest));
            found.store(is_held, Ordering::SeqCst);
        });
        act(&latest);
        was_held.load(Ordering::SeqCst)
    }

    /// Were the snapshot stored and the count lowered one by one, an answer between the two
    /// would be wrong, whichever comes first.
    #[test]
    fn a_snapshot_is_stored_and_the_count_lowered_in_one_hold() -> TestResult {
        let next = snapshot(true)?;
        let is_held = found_held(
            latest(|| 1)?,
            |latest| &latest.amid_publishing,
            |latest| latest.held.try_lock().is_err(),
            |latest| {
                latest.raise();
                assert!(latest.publish(next, 1));
            },
        );
        assert!(is_held, "others can read between the two");
        Ok(())
    }

    /// Else the next to look sees no news, reads a count without it and says `complete`.
    #[test]
    fn the_root_is_looked_at_and_the_count_raised_in_one_hold() -> TestResult {
        let mut news = Some(Event::Name(PathBuf::new(), Change::Unsure));
        let latest = Latest::new(snapshot(true)?, || 1, move || Ok(news.take()));
        let is_held = found_held(
            latest,
            |latest| &latest.after_look,
            |latest| latest.root.try_lock().is_err(),
            |latest| {
                let count = || latest.read().map(|reading| reading.unapplied);
                // The count is up before the owner is told.
                assert_eq!(latest.look_at_root(|_| count()), Some(Some(1)));
                assert_eq!(latest.look_at_root(|_| ()), None);
                assert_eq!(count(), Some(1));
            },
        );
        assert!(is_held, "others can look between the two");
        Ok(())
    }

    #[test]
    fn the_first_answer_that_is_behind_after_an_idle_hour_is_not_an_hour_old() -> TestResult {
        let time = Arc::new(AtomicI64::new(100));
        let clock = Arc::clone(&time);
        let latest = latest(move || clock.load(Ordering::SeqCst))?;
        time.store(3700, Ordering::SeqCst);
        latest.raise();
        time.store(3702, Ordering::SeqCst);
        latest.raise(); // It is not live any more, so this says nothing of when it was.
        let reading = latest.read().ok_or("it is over")?;
        assert_eq!((reading.taken_at, reading.now), (3700, 3702));
        Ok(())
    }

    /// An index was as the disk is at the last moment at which it was live, and it has not
    /// become older than that. Before the first such moment nobody knows.
    #[test]
    fn an_answer_is_as_old_as_the_last_moment_the_index_was_live() -> TestResult {
        let time = Arc::new(AtomicI64::new(100));
        let clock = Arc::clone(&time);
        let clock = move || clock.load(Ordering::SeqCst);
        let latest = Latest::new(snapshot(false)?, clock, || Ok(None));
        let at = |now| {
            time.store(now, Ordering::SeqCst);
            latest.read().map(|reading| reading.taken_at)
        };
        assert_eq!(at(105), Some(100));
        latest.raise();
        assert!(latest.publish(snapshot(false)?, 1));
        assert_eq!(at(107), Some(100));
        assert!(latest.publish(snapshot(true)?, 0));
        assert_eq!((at(110), at(5000)), (Some(110), Some(5000)));
        latest.raise();
        assert_eq!(at(5003), Some(5000));
        assert!(latest.publish(snapshot(true)?, 1));
        assert_eq!(at(5005), Some(5005));
        latest.raise();
        let mut unwatched = snapshot(true)?;
        unwatched.unwatched.insert("d".into(), "no".into());
        assert!(latest.publish(unwatched, 1));
        assert_eq!(at(5009), Some(5005));
        Ok(())
    }

    /// Of two changes that are known one is in the snapshot, and then both.
    #[test]
    fn a_snapshot_that_lacks_a_known_change_is_never_live() -> TestResult {
        let latest = latest(|| 1)?;
        let state = || {
            let reading = latest.read()?;
            let trust = reading.snapshot.trust(reading.unapplied, 1, ());
            Some((trust.state, trust.reasons.is_empty(), trust.pending))
        };
        let live = Some((State::Live, true, Some(0)));
        assert_eq!(state(), live);
        latest.raise();
        latest.raise();
        assert_eq!(state(), Some((State::Behind, false, Some(2))));
        assert!(latest.publish(snapshot(true)?, 1));
        assert_eq!(state(), Some((State::Behind, false, Some(1))));
        assert!(latest.publish(snapshot(true)?, 1));
        assert_eq!(state(), live);
        Ok(())
    }

    /// Not even one that was asked before the owner knows of it.
    #[test]
    fn once_the_root_is_gone_nothing_is_read_any_more() -> TestResult {
        let gone = || Err(io::ErrorKind::NotFound.into());
        let latest = Latest::new(snapshot(true)?, || 1, gone);
        assert!(latest.read().is_some());
        let told = latest.look_at_root(|news| (news.is_err(), latest.read().is_some()));
        assert_eq!(
            told,
            Some((true, true)),
            "told first, so it is not for nothing"
        );
        assert!(latest.read().is_none());
        assert!(!latest.publish(snapshot(true)?, 0));
        Ok(())
    }

    /// X128: a share with the root on it that cannot be reached now. The root is named, and nothing
    /// ends.
    #[test]
    fn a_root_on_a_share_that_cannot_be_reached_is_named() -> TestResult {
        for code in [53, 67] {
            let look = move || Err(io::Error::from_raw_os_error(code));
            let latest = Latest::new(snapshot(true)?, || 1, look);
            assert!(
                latest.look_at_root(|_| ()).is_none(),
                "{code} ends the engine"
            );
            let reading = latest.read().ok_or("it is over")?;
            let trust = reading.snapshot.trust(reading.unapplied, 0, ());
            assert_eq!(trust.state, State::Degraded);
            let named = trust.unwatched_folders.ok_or("nothing is named")?.first;
            assert_eq!(
                named.first().map(|it| it.path.clone()),
                Some(PathBuf::new())
            );
        }
        Ok(())
    }

    /// What the looks at the root find, one after the other.
    fn looks(
        found: Vec<io::Result<Option<Event>>>,
    ) -> impl FnMut() -> io::Result<Option<Event>> + Send {
        let mut found = found.into_iter();
        move || found.next().unwrap_or(Ok(None))
    }

    /// A look that failed says nothing about the root, so nothing ends. The answer names the root
    /// from then on, whatever is published, until a look succeeds; if it finds news, those are
    /// known by then. It ends only when the root is gone.
    #[test]
    fn a_root_is_named_from_a_look_that_failed_to_the_next_that_succeeds() -> TestResult {
        let news = || Event::Name(PathBuf::new(), Change::Unsure);
        let failed = || Err(io::Error::other("on purpose"));
        let looks = looks(vec![
            failed(),
            Err(io::ErrorKind::PermissionDenied.into()),
            Ok(None),
            failed(),
            Ok(Some(news())),
            failed(),
            Err(io::ErrorKind::NotFound.into()),
        ]);
        let time = Arc::new(AtomicI64::new(5));
        let clock = Arc::clone(&time);
        let clock = move || clock.load(Ordering::SeqCst);
        let latest = Latest::new(snapshot(true)?, clock, looks);
        let says = |latest: &Latest| {
            let reading = latest.read()?;
            let trust = reading.snapshot.trust(reading.unapplied, 0, ());
            let named = trust.unwatched_folders?.first;
            let named: Vec<_> = named.into_iter().map(|p| (p.path, p.error)).collect();
            Some((trust.state, named, reading.taken_at))
        };
        let on_purpose = || vec![(PathBuf::new(), "on purpose".to_string())];
        let told = |latest: &Latest| latest.look_at_root(|news| news.is_ok());

        assert_eq!(told(&latest), None, "the owner has nothing to do");
        time.store(8, Ordering::SeqCst);
        assert_eq!(says(&latest), Some((State::Degraded, on_purpose(), 5)));
        assert!(latest.publish(snapshot(true)?, 0));
        assert_eq!(says(&latest), Some((State::Degraded, on_purpose(), 5)));
        assert_eq!(told(&latest), None);
        let refused = says(&latest).ok_or("it is over")?;
        assert_eq!(
            (refused.0, refused.1.len(), refused.2),
            (State::Degraded, 1, 5)
        );
        assert_ne!(
            refused.1,
            on_purpose(),
            "the reason is that of the last look"
        );
        assert_eq!(told(&latest), None);
        assert_eq!(says(&latest), Some((State::Live, vec![], 8)));

        assert_eq!(told(&latest), None);
        assert_eq!(told(&latest), Some(true));
        assert_eq!(says(&latest), Some((State::Behind, vec![], 8)));
        assert!(latest.publish(snapshot(true)?, 1));

        assert_eq!(told(&latest), None);
        assert_eq!(told(&latest), Some(false));
        assert_eq!(says(&latest), None);
        Ok(())
    }

    /// The age is counted from the news, though the index was live and nobody asked for an hour.
    #[test]
    fn news_of_the_root_after_an_idle_hour_is_not_an_hour_old() -> TestResult {
        let time = Arc::new(AtomicI64::new(100));
        let clock = Arc::clone(&time);
        let news = Event::Name(PathBuf::new(), Change::Unsure);
        let clock = move || clock.load(Ordering::SeqCst);
        let latest = Latest::new(snapshot(true)?, clock, looks(vec![Ok(Some(news))]));
        time.store(3700, Ordering::SeqCst);
        assert_eq!(latest.look_at_root(|_| ()), Some(()));
        time.store(3702, Ordering::SeqCst);
        let reading = latest.read().ok_or("it is over")?;
        assert_eq!((reading.taken_at, reading.now), (3700, 3702));
        Ok(())
    }

    /// What makes a look at the root fail makes the looks below it fail too. So the root is
    /// touched when it has healed, but only if something can have failed since the last look
    /// that succeeded, whichever came first, the change or the look.
    #[test]
    fn a_root_that_heals_is_touched_if_something_may_be_lost() -> TestResult {
        let touched = Event::Name(PathBuf::new(), Change::Touched);
        let with_failed = || -> Result<Snapshot, Box<dyn std::error::Error>> {
            let mut snapshot = snapshot(true)?;
            snapshot.failed.insert("a".into(), "no".into());
            Ok(snapshot)
        };
        // Whether a name failed long ago, whether a change comes before the look that fails or
        // after it, whether it is published, and whether it failed.
        for (is_old, before, after, is_published, fails, expected) in [
            (false, false, false, false, false, None),
            (true, false, false, false, false, None),
            (false, true, false, true, false, None),
            (false, true, false, true, true, Some(&touched)),
            (false, false, true, true, true, Some(&touched)),
            (false, true, false, false, false, Some(&touched)),
            (false, false, true, false, false, Some(&touched)),
        ] {
            let failed = Err(io::Error::other("on purpose"));
            let looks = looks(vec![Ok(None), failed]);
            let first = if is_old {
                with_failed()?
            } else {
                snapshot(true)?
            };
            // A change before the last look that succeeds says nothing of what comes later.
            let latest = Latest::new(snapshot(true)?, || 1, looks);
            latest.raise();
            assert!(latest.publish(first, 1));
            let look = || latest.look_at_root(|news| news.ok()).flatten();
            assert_eq!(look(), None);
            if before {
                latest.raise();
            }
            assert_eq!(look(), None);
            if after {
                latest.raise();
            }
            if is_published {
                let next = if fails {
                    with_failed()?
                } else {
                    snapshot(true)?
                };
                assert!(latest.publish(next, 1));
            }
            let case = (is_old, before, after, is_published, fails);
            assert_eq!(look().as_ref(), expected, "{case:?}");
            let unapplied = latest.read().map(|reading| reading.unapplied);
            let waits = usize::from(!is_published && (before || after));
            assert_eq!(unapplied, Some(waits + usize::from(expected.is_some())));
        }
        Ok(())
    }

    /// Else the next to look finds the root well, and then this one names it with nobody to
    /// take that back.
    #[test]
    fn a_look_that_failed_is_kept_in_the_hold_of_the_look() -> TestResult {
        let looks = looks(vec![Err(io::Error::other("on purpose"))]);
        let is_held = found_held(
            Latest::new(snapshot(true)?, || 1, looks),
            |latest| &latest.after_look,
            |latest| latest.root.try_lock().is_err(),
            |latest| assert_eq!(latest.look_at_root(|_| ()), None),
        );
        assert!(is_held, "others can look between the two");
        Ok(())
    }

    #[test]
    fn once_a_thread_has_failed_with_a_lock_nothing_is_read_any_more() -> TestResult {
        let is_right = std::env::args().count() == 0; // Never.
        let latest = Arc::new(latest(|| 1)?);
        latest
            .amid_publishing
            .set(move || assert!(is_right, "on purpose"));
        let (other, next) = (Arc::clone(&latest), snapshot(true)?);
        let failed = std::thread::spawn(move || other.publish(next, 0)).join();
        assert!(failed.is_err() && latest.read().is_none());

        let looks = move || {
            assert!(is_right, "on purpose");
            Ok(None)
        };
        let latest = Arc::new(Latest::new(snapshot(true)?, || 1, looks));
        let other = Arc::clone(&latest);
        let failed = std::thread::spawn(move || other.look_at_root(|_| ()).is_some()).join();
        assert!(failed.is_err() && latest.read().is_some());
        assert_eq!(latest.look_at_root(|news| news.is_err()), Some(true));
        assert!(latest.read().is_none());
        Ok(())
    }

    /// The lists are made from this one place, in every answer.
    #[test]
    fn a_snapshot_stands_still_while_the_index_changes() -> TestResult {
        let mut live = Live::new();
        live.failed.insert("a".into(), "no".into());
        let then = Snapshot::of(&live);
        live.failed.remove(Path::new("a"));
        assert_eq!(then.trust(0, 0, ()).failed_entries.count, 1);
        assert_eq!(Snapshot::of(&live).trust(0, 0, ()).failed_entries.count, 0);
        Ok(())
    }
}
