//! What the engine said of itself: whether there is one, which, its status, and what the
//! window works out between two answers to `status`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::engine::{Seen, link};
use crate::health::Losses;

/// Where the window is with its engine.
#[derive(Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// No folder was named yet.
    #[default]
    Asking,
    /// An engine is being found or started.
    Connecting,
    /// An engine answers.
    Running,
    /// There is none, and this is why.
    Ended(String),
}

impl Phase {
    /// An engine answers or is on its way: there is a list, or there will be.
    pub fn has_engine(&self) -> bool {
        matches!(self, Phase::Connecting | Phase::Running)
    }
}

/// What the window works out between two answers to `status`.
#[derive(Default)]
pub struct Health {
    /// The entries and the moment of the status before, for the rate of the scan.
    pub before: Option<(u64, Instant)>,
    /// Entries a second, while the first scan runs.
    pub rate: Option<u64>,
    /// The losses of events, and how long the engine took to recover.
    pub losses: Losses,
    /// How much of one processor the engine used between the last two.
    pub engine_share: Option<(Duration, Duration)>,
    /// The same of the window.
    pub window_share: Option<(Duration, Duration)>,
}

/// What the engine said of itself.
#[derive(Default)]
pub struct Engine {
    /// Whether there is one.
    pub phase: Phase,
    /// The one that is waited for was started by another window.
    pub is_anothers: bool,
    /// The number of the last start: each start has one of its own, and so has its news.
    pub start: u64,
    /// Which engine answers.
    pub which: Option<link::Engine>,
    /// Its last answer to `status`.
    pub seen: Option<Box<Seen>>,
    /// Why the last question for it went without an answer, until one is answered.
    pub no_status: Option<String>,
    /// What was worked out from its answers.
    pub health: Health,
    /// It ended while rows of it were shown.
    pub lost_rows: bool,
    /// Every path of its problems was asked for.
    pub names_all_problems: bool,
    /// The starts of an engine that ended.
    pub restarts: Restarts,
    /// The folders that engines served when the window asked for one.
    pub served: Vec<PathBuf>,
}

/// How often in [`Restarts::WITHIN`] an engine that ended is started again.
const MOST_STARTS: usize = 5;

/// An engine that ended is started again by itself, after 1 s and then after twice as long
/// each time, up to a most.
#[derive(Default)]
pub struct Restarts {
    /// When it was started again, of late.
    pub starts: Vec<Instant>,
    /// When it is due to be.
    pub due: Option<Instant>,
}

impl Restarts {
    /// The time in which the starts are counted.
    const WITHIN: Duration = Duration::from_secs(600);

    /// An engine ended, or could not be started again: another start is due, unless there
    /// were too many.
    pub fn plan(&mut self, now: Instant) {
        let is_late = |at: &Instant| now.saturating_duration_since(*at) < Self::WITHIN;
        self.starts.retain(is_late);
        let pause = Duration::from_secs(1 << self.starts.len().min(MOST_STARTS));
        self.due = (self.starts.len() < MOST_STARTS).then(|| now + pause);
    }

    /// Whether a start is due; then it is made, and counted.
    pub fn take_due(&mut self, now: Instant) -> bool {
        let is_due = self.due.is_some_and(|due| due <= now);
        if is_due {
            self.starts.push(now);
            self.due = None;
        }
        is_due
    }

    /// Whether it has been started as often as it is.
    pub fn are_over(&self) -> bool {
        self.due.is_none() && self.starts.len() >= MOST_STARTS
    }
}
