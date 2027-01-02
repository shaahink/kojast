//! The thread that talks to the engine, so that the window never waits for it.
//!
//! The window sends wishes and gets news. Of several searches that were wished while one
//! was on its way, only the newest is asked. Between wishes the thread asks for the status,
//! as often as `pace.rs` says, and asks for the list again when the status shows that the
//! index has changed since the list was made. It ends when the window lets go of its end.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use kojast::State;

use super::link::{Connected, Link, Start, Whose};
use super::{Asked, Cause, News, TimingLog, Wish};
use crate::health::ScanClock;
use crate::pace::{self, Attention, Change};
use crate::process::Probe;
use crate::query::{FIRST_ROWS, more_rows};

/// How often the thread asks by itself: the functions of `pace.rs`, or faster ones for a
/// test.
#[derive(Clone, Copy)]
pub struct Tempo {
    /// See [`pace::status_every`].
    pub status_every: fn(Option<&State>, Attention) -> Duration,
    /// See [`pace::renews`].
    pub renews: fn(Change, Duration, Duration, Attention) -> bool,
}

impl Default for Tempo {
    fn default() -> Self {
        Tempo {
            status_every: pace::status_every,
            renews: pace::renews,
        }
    }
}

/// The thread's side of the two channels, and what it needs besides.
pub struct Worker<C> {
    /// What the window wants.
    pub wishes: Receiver<Wish>,
    /// What the window is told, each piece with the number of the start it is of.
    pub news: Sender<(u64, News)>,
    /// Has the window look at the news.
    pub wake: Box<dyn Fn() + Send>,
    /// Finds or starts an engine: `link::connect`, or a test's own. It tells what it is given
    /// whether it waits for one of another window.
    pub connect: C,
    /// Looks for the folders that engines serve.
    pub roots: Box<dyn Fn() -> Vec<std::path::PathBuf> + Send>,
    /// How often to ask unbidden.
    pub tempo: Tempo,
    /// Where the timings go, if anywhere.
    pub log: std::sync::Arc<TimingLog>,
    /// The number of the start that the thread is at; 0 before the first.
    pub number: u64,
}

/// An engine, and what the thread knows of it.
pub(super) struct Session {
    pub(super) link: Link,
    /// What the last answer said of the state.
    pub(super) state: Option<State>,
    /// What the last status said, to tell whether the index has changed since.
    pub(super) marker: Option<Marker>,
    pub(super) next_status: Instant,
    /// For an engine of the window's own, which began when it first answered.
    pub(super) clock: Option<ScanClock>,
}

/// Events applied, entries held, and the state: if none of the three differs, no list
/// can have changed.
type Marker = (u64, usize, State);

/// The list that is wanted.
pub(super) struct Wanted {
    pub(super) asked: Asked,
    pub(super) limit: usize,
    /// The limit before more rows were wanted, to go back to if they cannot be had.
    pub(super) limit_before: usize,
    /// The engine refused it the last time it was asked, and not for being busy, which passes:
    /// it is asked again only by hand.
    pub(super) is_refused: bool,
}

impl Wanted {
    /// Whether the list that was made last is one of this search, and not of one before it.
    fn has(&self, made: &Made) -> bool {
        let Asked {
            text, view, order, ..
        } = &self.asked;
        made.asked.is_the_search(text, *view, *order)
    }
}

/// What is known of the list that was made last.
pub(super) struct Made {
    /// What it answers.
    pub(super) asked: Asked,
    /// The state that the list's own answer gave.
    pub(super) state: State,
    pub(super) marker: Option<Marker>,
    pub(super) at: Instant,
    pub(super) cost: Duration,
    pub(super) held: usize,
    pub(super) total: u64,
}

/// What one turn of the loop has to do.
#[derive(Default)]
struct Turn {
    start: Option<(u64, Start)>,
    list: Option<Cause>,
    status: bool,
    roots: bool,
}

impl Turn {
    /// Takes one wish into the turn. Of each kind only the last counts.
    fn take(&mut self, wish: Wish, held: &mut Held) {
        match wish {
            Wish::Start(number, start) => self.start = Some((number, start)),
            Wish::Search(asked) => {
                held.wanted = Some(Wanted {
                    asked,
                    limit: FIRST_ROWS,
                    limit_before: FIRST_ROWS,
                    is_refused: false,
                });
                self.list = Some(Cause::Key);
            }
            Wish::More => {
                // Of the list on the screen: while that is one of an earlier search, the
                // question would be for other rows than those that are scrolled.
                if let (Some(wanted), Some(made)) = (&mut held.wanted, &held.made)
                    && self.list.is_none()
                    && wanted.has(made)
                    && let Some(limit) = more_rows(made.held, wanted.limit, made.total as usize)
                {
                    (wanted.limit_before, wanted.limit) = (wanted.limit, limit);
                    self.list = Some(Cause::More);
                }
            }
            Wish::FirstPage => {
                if let Some(wanted) = &mut held.wanted {
                    (wanted.limit, wanted.limit_before) = (FIRST_ROWS, FIRST_ROWS);
                }
            }
            Wish::Again => self.list = self.list.or(Some(Cause::Again)),
            Wish::Attention(now) => {
                // Seen again: what is shown is brought up to date at once.
                self.status |= held.attention == Attention::Hidden || now == Attention::Focused;
                held.attention = now;
            }
            Wish::Roots => self.roots = true,
            Wish::Problems(most) => (held.problems, self.status) = (most, true),
        }
    }
}

/// What the thread holds from one turn of its loop to the next.
struct Held {
    session: Option<Session>,
    wanted: Option<Wanted>,
    made: Option<Made>,
    attention: Attention,
    /// How many paths of each list of problems a status asks for.
    problems: usize,
    /// The number of the list that was asked for last.
    serial: u64,
    /// This process, to ask what it uses.
    own: Probe,
    /// Wishes that came while a search was asked again, in the order they came.
    early: Vec<Wish>,
}

impl<C: Fn(&Start, &dyn Fn(bool)) -> Result<Connected, String>> Worker<C> {
    /// Runs until the window lets go of the wishes.
    pub fn run(mut self) {
        let mut held = Held {
            session: None,
            wanted: None,
            made: None,
            attention: Attention::Focused,
            problems: 1,
            serial: 0,
            own: Probe::this(),
            early: Vec::new(),
        };
        while let Some(turn) = self.gather(&mut held) {
            self.take_turn(turn, &mut held);
        }
    }

    /// Waits for a wish, or for the time of the next status, and gathers with it whatever
    /// else was wished meanwhile. `None` once the window has let go of the wishes.
    fn gather(&self, held: &mut Held) -> Option<Turn> {
        let wish = match &held.session {
            _ if !held.early.is_empty() => Ok(held.early.remove(0)),
            Some(session) => {
                let wait = session
                    .next_status
                    .saturating_duration_since(Instant::now());
                self.wishes.recv_timeout(wait)
            }
            None => self
                .wishes
                .recv()
                .map_err(|_| RecvTimeoutError::Disconnected),
        };
        let mut turn = Turn::default();
        let first = match wish {
            Ok(wish) => Some(wish),
            Err(RecvTimeoutError::Timeout) => {
                turn.status = true;
                None
            }
            Err(RecvTimeoutError::Disconnected) => return None,
        };
        // Whatever else was wished meanwhile: of each kind only the last counts.
        let early = held.early.drain(..);
        let waiting: Vec<Wish> = early.chain(self.wishes.try_iter()).collect();
        for wish in first.into_iter().chain(waiting) {
            turn.take(wish, held);
        }
        Some(turn)
    }

    /// Lets go of the engine before, and finds or starts the one that is wished for.
    fn start(&mut self, start: &Start, turn: &mut Turn, held: &mut Held) {
        // The engine before is let go of first: its child ends, its place is free.
        held.session = None;
        held.made = None;
        match (self.connect)(start, &|is| self.tell(News::Waits(is))) {
            Ok(Connected { link, engine }) => {
                let now = Instant::now();
                let is_own = matches!(engine.whose, Whose::Own { .. });
                held.session = Some(Session {
                    link,
                    state: None,
                    marker: None,
                    next_status: now,
                    clock: is_own.then(|| ScanClock::new(now)),
                });
                self.tell(News::Engine(engine));
                turn.status = true;
                turn.list = held.wanted.as_ref().map(|_| Cause::Again);
            }
            Err(why) => self.tell(News::NoEngine(why)),
        }
    }

    /// Does what one turn has to do: another engine, the list, the status, and the list
    /// again if the status shows that it is due.
    fn take_turn(&mut self, mut turn: Turn, held: &mut Held) {
        // With a new engine the status comes before the list, so that the list is known
        // to be as new as that status; after a key the list comes first.
        let status_first = turn.start.is_some();
        if turn.roots {
            self.tell(News::Roots((self.roots)()));
        }
        if let Some((number, start)) = turn.start.take() {
            self.number = number;
            self.start(&start, &mut turn, held);
        }
        let Some(engine) = &mut held.session else {
            return;
        };
        let mut gone = None;
        if status_first {
            turn.status = false;
            let status = self.status(engine, held.problems, held.attention, &held.own);
            gone = status.err();
        }
        if let (Some(cause), Some(wanted), None) = (turn.list, &mut held.wanted, &gone) {
            held.serial += 1;
            match self.list(engine, wanted, cause, held.serial, &mut held.early) {
                Ok(now) => held.made = now.or(held.made.take()),
                Err(why) => gone = Some(why),
            }
        }
        if turn.status && gone.is_none() {
            let status = self.status(engine, held.problems, held.attention, &held.own);
            gone = status.err();
            // The rows that stay after a refusal are a still picture of an earlier search. What
            // may be asked for is the answer that a busy engine owes.
            let wanted = held.wanted.as_ref();
            let is_still = |made: &Made| wanted.is_some_and(|w| w.is_refused && !w.has(made));
            let made = held.made.as_ref().filter(|_| gone.is_none());
            let made = made.filter(|made| !is_still(made));
            let renews = made.is_some_and(|made| self.renews(made, engine, held.attention));
            if let (true, Some(wanted)) = (renews, &mut held.wanted) {
                held.serial += 1;
                match self.list(engine, wanted, Cause::Renewed, held.serial, &mut held.early) {
                    Ok(now) => held.made = now.or(held.made.take()),
                    Err(why) => gone = Some(why),
                }
            }
        }
        if let Some(why) = gone {
            held.session = None;
            self.tell(News::Ended(why));
        }
    }

    /// Whether the list that was made last is asked for again after a status: the index has
    /// changed since, or its first scan is over, and the pace allows it.
    fn renews(&self, made: &Made, engine: &Session, attention: Attention) -> bool {
        let scan_is_over = made.state == State::Scanning
            && engine.state.as_ref().is_some_and(|now| now != &made.state);
        let change = match (scan_is_over, made.marker != engine.marker) {
            (true, _) => Change::ScanOver,
            (false, true) => Change::Index,
            (false, false) => Change::None,
        };
        (self.tempo.renews)(change, made.at.elapsed(), made.cost, attention)
    }

    /// Tells the window, and has it look.
    pub(super) fn tell(&self, news: News) {
        // Dropped: the error that nobody listens. Then the window has closed, and this
        // thread ends at its next look for a wish.
        drop(self.news.send((self.number, news)));
        (self.wake)();
    }
}
