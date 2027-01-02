//! The engine's side of the window: the thread that talks to the engine, so that the
//! window never waits for it, and what the two say to each other.
//!
//! The window sends wishes and gets news. Of several searches that were wished while one
//! was on its way, only the newest is asked. Between wishes the thread asks for the status,
//! as often as `pace.rs` says, and asks for the list again when the status shows that the
//! index has changed since the list was made. It ends when the window lets go of its end.
//!
//! | File | What |
//! |---|---|
//! | `link.rs`, `link/` | The way to an engine, through the library's client |
//! | `worker.rs` | The thread's loop: the wishes gathered, and what a turn does |
//! | `fetch.rs` | One list: the asking, the asking for every match, the arranging |
//! | `status.rs` | One status |
//! | `timing_log.rs` | The file of timings |

mod fetch;
pub mod link;
mod status;
#[cfg(test)]
pub(crate) mod tests;
mod timing_log;
mod worker;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use kojast::{Code, Report, Taken, Trust, View};

pub use timing_log::TimingLog;
pub use worker::Worker;

use crate::figures::Timing;
use crate::health::Scanned;
use crate::listing::{Listing, Order};
use crate::pace::Attention;
use crate::process::Usage;
use link::{Engine, Places, Start, Stopper};

/// How many paths of each list of problems the panel about the index names at first.
pub const PROBLEMS_NAMED: usize = 200;

/// How many times more a search is asked when the engine says `busy`: "a program asks again
/// a few times at the most" (`docs/architecture.md`, section 7).
pub const BUSY_ASKS_AGAIN: usize = 3;

/// What was typed and chosen, at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// The text in the search box.
    pub text: String,
    /// The view chosen.
    pub view: View,
    /// The order chosen.
    pub order: Order,
    /// The beginning of the frame that read the key.
    pub at: Instant,
}

impl Asked {
    /// Whether the other asks the same, whenever it was typed.
    pub fn is_the_search(&self, text: &str, view: View, order: Order) -> bool {
        (self.text.as_str(), self.view, self.order) == (text, view, order)
    }

    /// The same of another question.
    pub fn is_as(&self, other: &Asked) -> bool {
        self.is_the_search(&other.text, other.view, other.order)
    }
}

/// What the window wants of the thread.
#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    /// Let go of the engine, if there is one, and find or start the one for this. The number
    /// goes with all the news of it.
    Start(u64, Start),
    /// Show the list for this.
    Search(Asked),
    /// More rows of the list that is shown.
    More,
    /// The same list again, now.
    Again,
    /// From here on the first page of the list and no more: the window was put away.
    FirstPage,
    /// How much of the window is seen.
    Attention(Attention),
    /// Name so many paths of each list of problems with the status; 0 names all.
    Problems(usize),
    /// Name the folders that engines serve.
    Roots,
}

/// Why a list was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Something was typed or chosen.
    Key,
    /// More rows were wanted.
    More,
    /// It was asked for again by hand, or a new engine was started.
    Again,
    /// The index had changed.
    Renewed,
}

/// A question for a list that brought none: what was asked, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tried {
    /// What was to be answered.
    pub asked: Asked,
    /// Why it was asked: for the next rows of a list, or for a list.
    pub cause: Cause,
}

/// Why the engine gives no answer to a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// Its own words, for people.
    pub why: String,
    /// What kind of refusal it is, if the engine names one that the library knows.
    pub code: Option<Code>,
}

/// What becomes of the next rows of a list. It belongs to its list and goes with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Next {
    /// They are asked for when the end of the list comes into view.
    #[default]
    AsScrolled,
    /// They are asked for, once.
    Wished,
    /// That question was refused, or went without an answer: it is not asked again.
    NotHad,
    /// The engine does not send so many rows at once, and this is why.
    NotSent(String),
}

/// One answer to a search, ready to be shown.
#[derive(Debug)]
pub struct List {
    /// Counts the lists of this window, for the timing log.
    pub serial: u64,
    /// What it answers.
    pub asked: Asked,
    /// Why it was made.
    pub cause: Cause,
    /// The rows.
    pub listing: Listing,
    /// The order the rows are in: the one asked for, or by path if more match than the
    /// window arranges by itself.
    pub order: Order,
    /// How many match and are not hidden.
    pub total: u64,
    /// How many more match and are hidden by the view.
    pub hidden: u64,
    /// The limit the rows were asked with.
    pub limit: usize,
    /// The index it was read from, as the engine said it with the answer: how far it can be
    /// trusted, its root, and as of when.
    pub source: Trust<Taken>,
    /// What it took.
    pub timing: Timing,
    /// When it was ready.
    pub made: Instant,
    /// Its next rows: the thread leaves this to the window.
    pub next: Next,
}

/// One answer to `status`, with what the processes used at that moment.
#[derive(Debug)]
pub struct Seen {
    /// What the engine said.
    pub report: Report,
    /// How many paths of each list of problems were asked for; 0 for all.
    pub problems: usize,
    /// When the answer was there.
    pub at: Instant,
    /// What the engine's process uses, if it is the window's own.
    pub engine: Option<Usage>,
    /// What this process uses.
    pub window: Option<Usage>,
    /// How long the first scan took, once that is known; of the window's own engine only.
    pub scanned: Option<Scanned>,
}

/// What the thread tells the window.
#[derive(Debug)]
pub enum News {
    /// An engine was found or started.
    Engine(Engine),
    /// None answers yet. Whether it is one that another window started.
    Waits(bool),
    /// An answer to `status`.
    Status(Box<Seen>),
    /// A list.
    List(Box<List>),
    /// The engine did not answer this search, and says why. The list before it stays.
    Refused(Tried, Refusal),
    /// More rows were wanted and cannot be had; the list stays as it is.
    NoMore(String),
    /// A search went without an answer, and why; the engine may still be there.
    Unanswered(Tried, String),
    /// The same of a question for the status.
    NoStatus(String),
    /// The engine that answered is gone, and how.
    Ended(String),
    /// None could be had, and why.
    NoEngine(String),
    /// The folders that engines serve.
    Roots(Vec<PathBuf>),
}

/// What the window keeps of the thread that talks to the engine.
pub struct Thread {
    /// Where the window's wishes go. The thread ends when they end.
    pub wishes: Sender<Wish>,
    /// Where the thread's news comes from, each piece with the number of the start it is of.
    pub news: Receiver<(u64, News)>,
    /// Ends an engine of Kojast's own at once.
    pub stopper: Stopper,
    /// The thread itself, or why it could not be started.
    pub handle: std::io::Result<JoinHandle<()>>,
}

/// Starts the thread that talks to the engine. `wake` has the window look at the news,
/// and the timings go to `log`. `places` says where engines are found.
pub fn start(wake: Box<dyn Fn() + Send>, log: Arc<TimingLog>, places: Places) -> Thread {
    let (wish, wishes) = channel();
    let (tell, news) = channel();
    let stopper = Stopper::default();
    let (for_child, to_look) = (stopper.clone(), places.clone());
    let worker = Worker {
        wishes,
        news: tell,
        wake,
        connect: move |start: &Start, waits: &dyn Fn(bool)| {
            link::connect(start, &places, &for_child, waits)
        },
        roots: Box::new(move || link::served_roots(&to_look)),
        tempo: Default::default(),
        log,
        number: 0,
    };
    let thread = std::thread::Builder::new().name("engine".into());
    Thread {
        wishes: wish,
        news,
        stopper,
        handle: thread.spawn(move || worker.run()),
    }
}

/// Waits for the thread when the window closes and its wishes have ended. An engine that is
/// to end with the window is ended by the thread, or from here if that waits for an answer.
/// One that stays is left alone, and so is a thread that still waits for its answer, or for
/// one of an engine that is not Kojast's.
pub fn wait_for(thread: JoinHandle<()>, stopper: &Stopper) {
    wait_at_most(Duration::from_secs(3), thread, stopper);
}

fn wait_at_most(most: Duration, thread: JoinHandle<()>, stopper: &Stopper) {
    let ends = || {
        let until = Instant::now() + most;
        while !thread.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        thread.is_finished()
    };
    // With its engine ended nothing holds the thread up any more.
    if ends() || (!stopper.stays() && stopper.stop() && ends()) {
        // Dropped: that the thread panicked. The window is closing either way.
        drop(thread.join());
    }
}
