//! The thread that talks to the engine, so that the window never waits for it.
//!
//! The window sends wishes and gets news. Of several searches that were wished while one
//! was on its way, only the newest is asked. Between wishes the thread asks for the status,
//! as often as `pace.rs` says, and asks for the list again when the status shows that the
//! index has changed since the list was made. It ends when the window lets go of its end.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kojast::{Sort, View};

use crate::answers::{self, Code, Found, Refusal, Report, Said, State, Trust};
use crate::figures::Timing;
use crate::health::{ScanClock, Scanned};
use crate::link::{Connected, Engine, Link, Lost, Start};
use crate::listing::{Listing, Order, Step, settle};
use crate::pace::{self, Attention, Change};
use crate::process::{Probe, Usage};
use crate::query::{FIRST_ROWS, MOST_ROWS, Want, more_rows, one_line};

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

/// What the window wants of the thread.
#[derive(Debug)]
pub enum Wish {
    /// Let go of the engine, if there is one, and find or start the one for this.
    Start(Start),
    /// Show the list for this.
    Search(Asked),
    /// More rows of the list that is shown.
    More,
    /// The same list again, now.
    Again,
    /// How much of the window is seen.
    Attention(Attention),
    /// Name so many paths of each list of problems with the status; 0 names all.
    Problems(usize),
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
    /// How far the answer can be trusted.
    pub trust: Trust,
    /// The root, as the engine names it.
    pub root: PathBuf,
    /// The last moment at which the index is known to have been right.
    pub taken_at: i64,
    /// Seconds since then, when the answer was made.
    pub age_seconds: i64,
    /// What it took.
    pub timing: Timing,
    /// When it was ready.
    pub made: Instant,
    /// Whether the answer says how the engine read the text.
    pub says_how_read: bool,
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
    /// An answer to `status`.
    Status(Box<Seen>),
    /// A list.
    List(Box<List>),
    /// The engine did not answer this search, and says why. The list before it stays.
    Refused {
        /// The text that was searched for.
        text: String,
        /// The engine's words, and their kind if it names one.
        refusal: Refusal,
    },
    /// More rows were wanted and cannot be had; the list stays as it is.
    NoMore(String),
    /// A question went without an answer; the engine may still be there.
    Unanswered(String),
    /// There is no engine any more, or none could be had.
    Ended(String),
}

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

/// A file with one line for each list and for each time a list reached the display:
/// microseconds since 1970, what happened, and its numbers, separated by tabs. Without a
/// file nothing is written.
#[derive(Default)]
pub struct TimingLog(Option<Mutex<File>>);

impl TimingLog {
    /// Into a new file at `path`.
    pub fn create(path: &Path) -> std::io::Result<Self> {
        Ok(TimingLog(Some(Mutex::new(File::create_new(path)?))))
    }

    /// Writes one line; `text` is made only if there is a file.
    pub fn line(&self, text: impl FnOnce() -> String) {
        let Some(file) = &self.0 else { return };
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |since| since.as_micros());
        let mut file = file.lock().unwrap_or_else(PoisonError::into_inner);
        // Dropped: the error. A measurement that cannot be written is missing from the
        // file, which whoever reads it sees; the window goes on.
        drop(writeln!(file, "{now}\t{}", text()));
    }
}

/// The thread's side of the two channels, and what it needs besides.
pub struct Worker<C> {
    /// What the window wants.
    pub wishes: Receiver<Wish>,
    /// What the window is told.
    pub news: Sender<News>,
    /// Has the window look at the news.
    pub wake: Box<dyn Fn() + Send>,
    /// Finds or starts an engine: `link::connect`, or a test's own.
    pub connect: C,
    /// How often to ask unbidden.
    pub tempo: Tempo,
    /// Where the timings go, if anywhere.
    pub log: std::sync::Arc<TimingLog>,
}

/// An engine, and what the thread knows of it.
struct Session {
    link: Link,
    /// What the last answer said of the state.
    state: Option<State>,
    /// What the last status said, to tell whether the index has changed since.
    marker: Option<Marker>,
    next_status: Instant,
    /// For an engine of the window's own, which began with its first line.
    clock: Option<ScanClock>,
}

/// Events applied, entries held, and the state: if none of the three differs, no list
/// can have changed.
type Marker = (u64, u64, State);

/// The list that is wanted.
struct Wanted {
    asked: Asked,
    limit: usize,
    /// The limit before more rows were wanted, to go back to if they cannot be had.
    limit_before: usize,
}

/// What is known of the list that was made last.
struct Made {
    /// The state that the list's own answer gave.
    state: State,
    marker: Option<Marker>,
    at: Instant,
    cost: Duration,
    held: usize,
    total: u64,
}

/// What one turn of the loop has to do.
#[derive(Default)]
struct Turn {
    start: Option<Start>,
    list: Option<Cause>,
    status: bool,
}

impl<C: FnMut(&Start) -> Result<Connected, String>> Worker<C> {
    /// Runs until the window lets go of the wishes.
    pub fn run(mut self) {
        let mut session: Option<Session> = None;
        let mut wanted: Option<Wanted> = None;
        let mut made: Option<Made> = None;
        let (mut attention, mut problems, mut serial) = (Attention::Focused, 1, 0);
        let own = Probe::this();
        // Wishes that came while a search was asked again, in the order they came.
        let mut early: Vec<Wish> = Vec::new();
        loop {
            let wish = match &session {
                _ if !early.is_empty() => Ok(early.remove(0)),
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
                Err(RecvTimeoutError::Disconnected) => return,
            };
            // Whatever else was wished meanwhile: of each kind only the last counts.
            let waiting: Vec<Wish> = early.drain(..).chain(self.wishes.try_iter()).collect();
            for wish in first.into_iter().chain(waiting) {
                match wish {
                    Wish::Start(start) => turn.start = Some(start),
                    Wish::Search(asked) => {
                        wanted = Some(Wanted {
                            asked,
                            limit: FIRST_ROWS,
                            limit_before: FIRST_ROWS,
                        });
                        turn.list = Some(Cause::Key);
                    }
                    Wish::More => {
                        if let (Some(wanted), Some(made)) = (&mut wanted, &made)
                            && turn.list.is_none()
                            && let Some(limit) =
                                more_rows(made.held, wanted.limit, made.total as usize)
                        {
                            (wanted.limit_before, wanted.limit) = (wanted.limit, limit);
                            turn.list = Some(Cause::More);
                        }
                    }
                    Wish::Again => turn.list = turn.list.or(Some(Cause::Again)),
                    Wish::Attention(now) => {
                        // Seen again: what is shown is brought up to date at once.
                        turn.status |= attention == Attention::Hidden || now == Attention::Focused;
                        attention = now;
                    }
                    Wish::Problems(most) => (problems, turn.status) = (most, true),
                }
            }
            // With a new engine the status comes before the list, so that the list is known
            // to be as new as that status; after a key the list comes first.
            let status_first = turn.start.is_some();
            if let Some(start) = turn.start.take() {
                // The engine before is let go of first: its child ends, its place is free.
                session = None;
                made = None;
                match (self.connect)(&start) {
                    Ok(Connected { link, engine }) => {
                        let now = Instant::now();
                        let is_own = matches!(link, Link::Own(_));
                        session = Some(Session {
                            link,
                            state: None,
                            marker: None,
                            next_status: now,
                            clock: is_own.then(|| ScanClock::new(now)),
                        });
                        self.tell(News::Engine(engine));
                        turn.status = true;
                        turn.list = wanted.as_ref().map(|_| Cause::Again);
                    }
                    Err(why) => self.tell(News::Ended(why)),
                }
            }
            let Some(engine) = &mut session else { continue };
            let mut gone = None;
            if status_first {
                turn.status = false;
                gone = self.status(engine, problems, attention, &own).err();
            }
            if let (Some(cause), Some(wanted), None) = (turn.list, &mut wanted, &gone) {
                serial += 1;
                match self.list(engine, wanted, cause, serial, &mut early) {
                    Ok(now) => made = now.or(made),
                    Err(why) => gone = Some(why),
                }
            }
            if turn.status && gone.is_none() {
                match self.status(engine, problems, attention, &own) {
                    Ok(()) => {
                        let renews = made.as_ref().is_some_and(|made| {
                            let scan_is_over = made.state == State::Scanning
                                && engine.state.as_ref().is_some_and(|now| now != &made.state);
                            let change = match (scan_is_over, made.marker != engine.marker) {
                                (true, _) => Change::ScanOver,
                                (false, true) => Change::Index,
                                (false, false) => Change::None,
                            };
                            (self.tempo.renews)(change, made.at.elapsed(), made.cost, attention)
                        });
                        if let (true, Some(wanted)) = (renews, &mut wanted) {
                            serial += 1;
                            match self.list(engine, wanted, Cause::Renewed, serial, &mut early) {
                                Ok(now) => made = now.or(made),
                                Err(why) => gone = Some(why),
                            }
                        }
                    }
                    Err(why) => gone = Some(why),
                }
            }
            if let Some(why) = gone {
                session = None;
                self.tell(News::Ended(why));
            }
        }
    }

    fn tell(&self, news: News) {
        // Dropped: the error that nobody listens. Then the window has closed, and this
        // thread ends at its next look for a wish.
        drop(self.news.send(news));
        (self.wake)();
    }

    /// Asks for the status and tells it. The error is that the engine is gone.
    fn status(
        &self,
        engine: &mut Session,
        problems: usize,
        attention: Attention,
        own: &Probe,
    ) -> Result<(), String> {
        let line = match problems {
            1 => r#"{"problems":1,"status":true}"#.to_string(),
            most => format!(r#"{{"problems":{most},"status":true}}"#),
        };
        let asked = Instant::now();
        let answer = match engine.link.ask(&line) {
            Ok(answer) => answer,
            Err(Lost::Ended(why)) => return Err(why),
            Err(Lost::NotNow(why)) => {
                engine.next_status = Instant::now() + (self.tempo.status_every)(None, attention);
                self.tell(News::Unanswered(format!(
                    "No status from the engine: {why}"
                )));
                return Ok(());
            }
        };
        let at = Instant::now();
        let report = match answers::read::<Report>(&answer) {
            Ok(Said::Answer(report)) => report,
            Ok(Said::Refused(refusal)) => {
                let news = format!("The engine gave no status: {}", refusal.why);
                engine.next_status = at + (self.tempo.status_every)(None, attention);
                self.tell(News::Unanswered(news));
                return Ok(());
            }
            Err(why) => return Err(format!("The engine's status was not understood: {why}")),
        };
        let state = report.trust.state.clone();
        if let Some(clock) = &mut engine.clock {
            clock.saw(&state, asked, at);
        }
        engine.marker = Some((report.events, report.entries, state.clone()));
        engine.next_status = at + (self.tempo.status_every)(Some(&state), attention);
        engine.state = Some(state);
        self.tell(News::Status(Box::new(Seen {
            report,
            problems,
            at,
            engine: engine.link.usage(),
            // Dropped: why the system does not say. Then it is shown as unknown.
            window: own.usage().ok(),
            scanned: engine.clock.and_then(|clock| clock.scanned()),
        })));
        Ok(())
    }

    /// Whether a newer search, or another engine, was wished for meanwhile. What has come is
    /// kept in `early` for the next turn of the loop.
    fn is_overtaken(&self, early: &mut Vec<Wish>) -> bool {
        early.extend(self.wishes.try_iter());
        let overtakes = |wish: &Wish| matches!(wish, Wish::Search(_) | Wish::Start(_));
        early.iter().any(overtakes)
    }

    /// Asks for the list that is wanted and tells it, or tells why there is none. Gives
    /// what is to be known of a list that was told. The error is that the engine is gone.
    /// A search that the engine was too busy for is asked again, unless a newer one has
    /// been wished for meanwhile; such wishes are left in `early`.
    fn list(
        &self,
        engine: &mut Session,
        wanted: &mut Wanted,
        cause: Cause,
        serial: u64,
        early: &mut Vec<Wish>,
    ) -> Result<Option<Made>, String> {
        let asked = &wanted.asked;
        let order = asked.order;
        let mut want = Want {
            text: one_line(&asked.text),
            view: asked.view,
            sort: order.of_engine().unwrap_or(Sort::Path),
            limit: wanted.limit,
        };
        let began = Instant::now();
        let waited = match cause {
            Cause::Key => began.saturating_duration_since(asked.at),
            _ => Duration::ZERO,
        };
        let (mut round_trip, mut read, mut bytes) = (Duration::ZERO, Duration::ZERO, 0);
        // The answer to the first question, kept in case every match is asked for next
        // and cannot be had.
        let mut cut: Option<Found> = None;
        let mut asked_again = 0;
        let (found, too_many) = loop {
            let sent = Instant::now();
            let answer = match engine.link.ask(&want.line()) {
                Ok(answer) => answer,
                Err(Lost::Ended(why)) => return Err(why),
                Err(Lost::NotNow(why)) => {
                    self.tell(News::Unanswered(format!(
                        "No answer from the engine: {why}"
                    )));
                    return Ok(None);
                }
            };
            let answered = Instant::now();
            round_trip += answered - sent;
            bytes += answer.len();
            let said = answers::read::<Found>(&answer);
            drop(answer);
            read += answered.elapsed();
            let refusal = match said {
                Ok(Said::Answer(found)) => {
                    if let Some(clock) = &mut engine.clock {
                        clock.saw(&found.trust.state, sent, answered);
                    }
                    match settle(order, found.rows.len(), found.total) {
                        Step::Show => break (found, false),
                        Step::TooMany => break (found, true),
                        Step::AskAll if want.limit >= MOST_ROWS => break (found, true),
                        Step::AskAll => {
                            want.limit = MOST_ROWS;
                            cut = Some(found);
                            continue;
                        }
                    }
                }
                Ok(Said::Refused(refusal)) => refusal,
                Err(why) => {
                    let news = format!("The engine's answer was not understood: {why}");
                    self.tell(News::Unanswered(news));
                    return Ok(None);
                }
            };
            // What is done about a refusal is read from its code, never from its words.
            match (refusal.code, cut.take()) {
                (Some(Code::Busy), kept) if asked_again < BUSY_ASKS_AGAIN => {
                    if self.is_overtaken(early) {
                        return Ok(None);
                    }
                    (asked_again, cut) = (asked_again + 1, kept);
                }
                (Some(Code::TooLarge), Some(cut)) => break (cut, true),
                (Some(Code::TooLarge), None) if cause == Cause::More => {
                    wanted.limit = wanted.limit_before;
                    self.tell(News::NoMore(format!(
                        "The engine does not send {} rows at once: {}.",
                        crate::format::count(want.limit as u64),
                        refusal.why
                    )));
                    return Ok(None);
                }
                _ => {
                    let text = asked.text.clone();
                    self.tell(News::Refused { text, refusal });
                    return Ok(None);
                }
            }
        };
        let arranging = Instant::now();
        let Found {
            trust,
            root,
            taken_at,
            age_seconds,
            total,
            hidden,
            rows,
            says_how_read,
            ..
        } = found;
        let held = rows.len();
        let (listing, order) = match (order.of_engine(), too_many) {
            (None, false) => (Listing::arranged(rows, order), order),
            (None, true) => (Listing::as_sent(rows), Order::USUAL),
            (Some(_), _) => (Listing::as_sent(rows), order),
        };
        read += arranging.elapsed();
        let state = trust.state.clone();
        engine.state = Some(state.clone());
        let timing = Timing {
            waited,
            round_trip,
            read,
            bytes,
            rows: held,
            to_screen: None,
        };
        let made = Instant::now();
        self.log.line(|| {
            let micros = |time: Duration| time.as_micros();
            format!(
                "list\t{serial}\t{cause:?}\t{}\t{held}\t{total}\t{bytes}\t{}\t{}\t{}\t{}",
                want.limit,
                micros(waited),
                micros(round_trip),
                micros(read),
                asked.text
            )
        });
        self.tell(News::List(Box::new(List {
            serial,
            asked: asked.clone(),
            cause,
            listing,
            order,
            total,
            hidden,
            limit: want.limit,
            trust,
            root,
            taken_at,
            age_seconds,
            timing,
            made,
            says_how_read,
        })));
        Ok(Some(Made {
            state,
            marker: engine.marker.clone(),
            at: made,
            cost: round_trip + read,
            held,
            total,
        }))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::args::Connect;
    use crate::link::{Own, Talk, Whose};
    use crate::listing::By;
    use std::io::{BufRead, BufReader, Write};
    use std::sync::Arc;
    use std::sync::mpsc::{TryRecvError, channel};
    use std::thread;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// How long a test waits for a piece of news before it fails, naming itself.
    const LIMIT: Duration = Duration::from_secs(20);

    /// Asks as fast as a test wants its answers, and renews whenever something changed.
    const FAST: Tempo = Tempo {
        status_every: |_, _| Duration::from_millis(20),
        renews: |change, _, _, _| change != Change::None,
    };

    /// Never asks by itself within the length of a test, after the first status.
    const SLOW: Tempo = Tempo {
        status_every: |_, _| Duration::from_secs(3600),
        renews: |_, _, _, _| false,
    };

    fn start() -> Start {
        Start {
            root: "made up".into(),
            program: "kojast".into(),
            connect: Connect::Own,
        }
    }

    fn asked(text: &str, order: Order) -> Asked {
        Asked {
            text: text.into(),
            view: View::All,
            order,
            at: Instant::now(),
        }
    }

    /// A thread with a worker on it, to send wishes to and take news from.
    struct Window {
        wishes: Sender<Wish>,
        news: Receiver<News>,
        name: &'static str,
    }

    impl Window {
        /// `wishes` are there before the worker looks for the first time.
        fn open(
            name: &'static str,
            tempo: Tempo,
            wishes: Vec<Wish>,
            connect: impl FnMut(&Start) -> Result<Connected, String> + Send + 'static,
        ) -> Result<Self, std::io::Error> {
            let (wish, taken) = channel();
            let (tell, news) = channel();
            for first in wishes {
                // Dropped: nothing. The other end is held below.
                drop(wish.send(first));
            }
            let worker = Worker {
                wishes: taken,
                news: tell,
                wake: Box::new(|| {}),
                connect,
                tempo,
                log: Arc::default(),
            };
            thread::Builder::new().spawn(move || worker.run())?;
            Ok(Window {
                wishes: wish,
                news,
                name,
            })
        }

        fn wish(&self, wish: Wish) -> TestResult {
            Ok(self.wishes.send(wish).map_err(|_| "the worker has ended")?)
        }

        /// The first piece of news that `pick` takes, passing over the others.
        fn next<T>(&self, mut pick: impl FnMut(News) -> Option<T>) -> Result<T, String> {
            let until = Instant::now() + LIMIT;
            loop {
                let left = until.saturating_duration_since(Instant::now());
                let news = self.news.recv_timeout(left);
                let news =
                    news.map_err(|e| format!("{}: no such news in {LIMIT:?}: {e}", self.name))?;
                if let Some(found) = pick(news) {
                    return Ok(found);
                }
            }
        }

        fn list(&self) -> Result<Box<List>, String> {
            self.next(|news| match news {
                News::List(list) => Some(list),
                _ => None,
            })
        }

        fn status(&self) -> Result<Box<Seen>, String> {
            self.next(|news| match news {
                News::Status(seen) => Some(seen),
                _ => None,
            })
        }
    }

    const NONE: &str = r#"{"count":0,"first":[]}"#;

    /// The head that every answer of a live, complete engine has.
    fn trust() -> String {
        format!(
            r#""status":"complete","state":"live","reasons":[],"pending":0,"unwatched_folders":{NONE}"#
        )
    }

    fn status_line(events: u64) -> String {
        format!(
            r#"{{{},"refused_folders":{NONE},"failed_entries":{NONE},"entries":9,"marker":null,"events":{events},"lost":0}}"#,
            trust()
        )
    }

    /// An answer with `rows` made-up rows of `total`, by path: `f00000` and so on, each
    /// older and smaller than the one before.
    fn found_line(rows: usize, total: usize, limit: usize) -> String {
        let row = |at: usize| {
            let (size, modified) = (rows - at, 1000 - at as i64);
            format!(r#"{{"path":"f{at:05}","kind":"file","size":{size},"modified":{modified}}}"#)
        };
        let results: Vec<String> = (0..rows).map(row).collect();
        format!(
            r#"{{{},"root":"made up","taken_at":9,"age_seconds":0,"refused_folders":{NONE},"failed_entries":{NONE},"total":{total},"truncated":{},"limit":{limit},"view":"all","hidden":0,"results":[{}]}}"#,
            trust(),
            rows < total,
            results.join(",")
        )
    }

    /// The limit of a search line.
    fn limit_of(line: &str) -> usize {
        let value: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
        value["limit"].as_u64().unwrap_or(0) as usize
    }

    /// An engine that is a thread: it says its first line, then answers each line with
    /// what `reply` makes of it, and ends when that is `None` or its input ends. Every
    /// line it was asked goes to `lines`.
    fn fake(
        mut reply: impl FnMut(&str) -> Option<String> + Send + 'static,
        lines: Sender<String>,
    ) -> Result<Connected, String> {
        let io = |e: std::io::Error| e.to_string();
        let (their_input, our_end) = std::io::pipe().map_err(io)?;
        let (our_output, mut their_output) = std::io::pipe().map_err(io)?;
        let engine = move || -> std::io::Result<()> {
            for line in BufReader::new(their_input).lines() {
                let line = line?;
                // Dropped: nothing. A test that does not read them has let go.
                drop(lines.send(line.clone()));
                let Some(answer) = reply(&line) else { break };
                their_output.write_all(format!("{answer}\n").as_bytes())?;
            }
            Ok(())
        };
        // Dropped: how it ended. A test sees what it needs in the news.
        let spawned = thread::Builder::new().spawn(move || drop(engine()));
        spawned.map_err(io)?;
        Ok(Connected {
            link: Link::Own(Own::without_process(Talk::over(our_end, our_output))),
            engine: Engine {
                root: "made up".into(),
                whose: Whose::Served,
                note: None,
                version: None,
                protocol: None,
            },
        })
    }

    /// Answers `status`, and a search with as many rows as its limit allows of `total`.
    fn plain(total: usize) -> impl FnMut(&str) -> Option<String> + Send + 'static {
        move |line| {
            Some(match line.contains("\"search\"") {
                true => found_line(limit_of(line).min(total), total, limit_of(line)),
                false => status_line(0),
            })
        }
    }

    /// The head of an answer made during the first scan.
    fn scanning() -> String {
        format!(
            r#""status":"partial","state":"scanning","reasons":["scanning"],"pending":7,"unwatched_folders":{NONE}"#
        )
    }

    /// The library's engine on a thread, over a folder of made-up files.
    fn real(root: &Path) -> Result<Connected, String> {
        let io = |e: std::io::Error| e.to_string();
        let (their_input, our_end) = std::io::pipe().map_err(io)?;
        let (our_output, their_output) = std::io::pipe().map_err(io)?;
        let watched = root.to_path_buf();
        let spawned = thread::Builder::new().spawn(move || {
            // Dropped: how it ended. It ends when the worker lets go of its input.
            drop(kojast::watch(
                &watched,
                None,
                BufReader::new(their_input),
                their_output,
            ));
        });
        spawned.map_err(io)?;
        let mut own = Own::without_process(Talk::over(our_end, our_output));
        let hello = own.greet(Path::new("the library"))?;
        Ok(Connected {
            link: Link::Own(own),
            engine: Engine {
                root: hello.watching.0,
                whose: Whose::Served,
                note: None,
                version: hello.version,
                protocol: Some(hello.protocol),
            },
        })
    }

    /// A folder of its own for one test, removed when the test is over.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> std::io::Result<Self> {
            let path =
                std::env::temp_dir().join(format!("kojast-desktop-{name}-{}", std::process::id()));
            // Dropped: the error that there is none, left over from a run before.
            drop(std::fs::remove_dir_all(&path));
            std::fs::create_dir_all(&path)?;
            Ok(Folder(path))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            // Dropped: the error. A folder that stays is in the system's place for such.
            drop(std::fs::remove_dir_all(&self.0));
        }
    }

    /// The lines the window writes are understood by the engine as it is today, and the
    /// lines the engine writes are understood by the window.
    #[test]
    fn a_real_engine_answers_the_windows_questions() -> TestResult {
        let folder = Folder::new("real")?;
        let root = folder.0.clone();
        for file in [
            "alpha.txt",
            "Beta Report.txt",
            "sub/gamma report.rs",
            "node_modules/delta.js",
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().ok_or("no folder")?)?;
            std::fs::write(path, file)?;
        }
        let wishes = vec![Wish::Start(Start {
            root: root.clone(),
            ..start()
        })];
        let window = Window::open("real", FAST, wishes, move |start| real(&start.root))?;
        let engine = window.next(|news| match news {
            News::Engine(engine) => Some(engine),
            _ => None,
        })?;
        assert_eq!(engine.root, std::path::absolute(&root)?);
        // The library is built from the same sources as the window, and says so.
        assert_eq!(engine.version.as_deref(), Some(crate::VERSION));
        assert_eq!(engine.protocol, Some(kojast::PROTOCOL));
        // The six entries are there once the engine is live.
        let seen = window.next(|news| match news {
            News::Status(seen) if seen.report.trust.state == State::Live => Some(seen),
            _ => None,
        })?;
        assert_eq!(seen.report.entries, 6);
        assert_eq!(seen.report.version.as_deref(), Some(crate::VERSION));
        assert_eq!(seen.report.protocol, Some(kojast::PROTOCOL));
        assert_eq!(
            seen.report.trust.completeness,
            answers::Completeness::Complete
        );
        assert!(seen.scanned.is_some());
        assert!(seen.window.is_some_and(|usage| usage.resident > 0));

        let names = |list: &List| -> Vec<String> {
            let rows = (0..list.listing.len()).filter_map(|at| list.listing.row(at));
            rows.map(|row| crate::format::parts(&row.path).0).collect()
        };
        // Words in any order and any case; the rows by path.
        window.wish(Wish::Search(asked("REPORT", Order::USUAL)))?;
        let list = window.next(|news| match news {
            News::List(list) if list.asked.text == "REPORT" => Some(list),
            _ => None,
        })?;
        assert_eq!(names(&list), ["Beta Report.txt", "gamma report.rs"]);
        assert_eq!((list.total, list.hidden, list.order), (2, 0, Order::USUAL));
        assert_eq!(list.root, std::path::absolute(&root)?);
        assert_eq!(list.trust.state, State::Live);

        // A phrase.
        window.wish(Wish::Search(asked("\"a rep\"", Order::USUAL)))?;
        let list = window.next(|news| match news {
            News::List(list) if list.asked.text == "\"a rep\"" => Some(list),
            _ => None,
        })?;
        assert_eq!(names(&list), ["Beta Report.txt", "gamma report.rs"]);

        // The tidy view hides the folder of packages and what is in it, and counts both.
        let tidy = Asked {
            view: View::Tidy,
            ..asked(
                "",
                Order {
                    by: By::Name,
                    descending: true,
                },
            )
        };
        window.wish(Wish::Search(tidy))?;
        let list = window.next(|news| match news {
            News::List(list) if list.asked.view == View::Tidy => Some(list),
            _ => None,
        })?;
        assert_eq!((list.total, list.hidden), (4, 2));
        assert_eq!(
            names(&list),
            ["sub", "gamma report.rs", "Beta Report.txt", "alpha.txt"]
        );

        // By size it is the engine that orders.
        window.wish(Wish::Search(asked(
            "a",
            Order {
                by: By::Size,
                descending: true,
            },
        )))?;
        let list = window.next(|news| match news {
            News::List(list) if list.asked.text == "a" => Some(list),
            _ => None,
        })?;
        assert_eq!(
            names(&list),
            [
                "delta.js",
                "gamma report.rs",
                "Beta Report.txt",
                "alpha.txt"
            ]
        );
        Ok(())
    }

    #[test]
    fn of_several_searches_only_the_newest_is_asked() -> TestResult {
        let (lines, asked_lines) = channel();
        let wishes = vec![
            Wish::Start(start()),
            Wish::Search(asked("r", Order::USUAL)),
            Wish::Search(asked("re", Order::USUAL)),
            Wish::Search(asked("rep", Order::USUAL)),
        ];
        let mut lines = Some(lines);
        let window = Window::open("newest", SLOW, wishes, move |_| {
            fake(plain(3), lines.take().ok_or("started twice")?)
        })?;
        let list = window.list()?;
        assert_eq!(
            (list.asked.text.as_str(), list.cause),
            ("rep", Cause::Again)
        );
        assert_eq!(
            (list.listing.len(), list.total, list.limit),
            (3, 3, FIRST_ROWS)
        );
        let searches: Vec<String> = asked_lines
            .try_iter()
            .filter(|line| line.contains("search"))
            .collect();
        assert_eq!(
            searches,
            [r#"{"limit":200,"problems":1,"search":"rep","sort":"path","view":"all"}"#]
        );
        Ok(())
    }

    #[test]
    fn an_engine_that_ends_is_said_and_another_can_be_started() -> TestResult {
        let (lines, _asked_lines) = channel();
        let mut started = 0;
        let window = Window::open("ended", FAST, vec![Wish::Start(start())], move |_| {
            started += 1;
            let mut answered = 0;
            // The first engine ends at its third question; the second goes on.
            let ends = started == 1;
            let reply = move |_: &str| {
                answered += 1;
                (!ends || answered < 3).then(|| status_line(0))
            };
            fake(reply, lines.clone())
        })?;
        window.status()?;
        let why = window.next(|news| match news {
            News::Ended(why) => Some(why),
            _ => None,
        })?;
        assert!(
            why.starts_with("The engine ended: its output ended"),
            "{why}"
        );
        // Nothing is asked of an engine that is gone, and nothing more is told.
        thread::sleep(Duration::from_millis(100));
        assert!(matches!(window.news.try_recv(), Err(TryRecvError::Empty)));

        window.wish(Wish::Start(start()))?;
        window.next(|news| matches!(news, News::Engine(_)).then_some(()))?;
        window.status()?;
        window.status()?;
        window.status()?;
        Ok(())
    }

    #[test]
    fn a_search_the_engine_refuses_is_told_with_its_reason() -> TestResult {
        let (lines, _asked_lines) = channel();
        let wishes = vec![
            Wish::Start(start()),
            Wish::Search(asked("slow", Order::USUAL)),
        ];
        let window = Window::open("refused", SLOW, wishes, move |_| {
            let reply = |line: &str| {
                Some(match line.contains("\"search\"") {
                    true => r#"{"error":"the search was stopped after 5 seconds"}"#.to_string(),
                    false => status_line(0),
                })
            };
            fake(reply, lines.clone())
        })?;
        assert_eq!(window.status()?.problems, 1);
        let refused = window.next(|news| match news {
            News::Refused { text, refusal } => Some((text, refusal)),
            _ => None,
        })?;
        let stopped = Refusal {
            why: "the search was stopped after 5 seconds".into(),
            code: None,
        };
        assert_eq!(refused, ("slow".to_string(), stopped));
        // The engine is still asked.
        window.wish(Wish::Problems(5))?;
        assert_eq!(window.status()?.problems, 5);
        Ok(())
    }

    #[test]
    fn more_rows_are_the_same_question_with_ten_times_the_limit() -> TestResult {
        let (lines, _asked_lines) = channel();
        let wishes = vec![Wish::Start(start()), Wish::Search(asked("f", Order::USUAL))];
        let window = Window::open("more", SLOW, wishes, move |_| {
            // As an engine that sends at most some thousand rows at once.
            let reply = |line: &str| {
                let (limit, total) = (limit_of(line), 50_000);
                Some(match (line.contains("\"search\""), limit > 2000) {
                    (true, true) => r#"{"error":"the answer would be larger than 33554432 bytes; ask for less, with limit and problems","code":"too_large"}"#.to_string(),
                    (true, false) => found_line(limit.min(total), total, limit),
                    (false, _) => status_line(0),
                })
            };
            fake(reply, lines.clone())
        })?;
        let list = window.list()?;
        assert_eq!(
            (list.listing.len(), list.total, list.limit),
            (200, 50_000, 200)
        );
        window.wish(Wish::More)?;
        let list = window.list()?;
        assert_eq!(
            (list.listing.len(), list.cause, list.limit),
            (2000, Cause::More, 2000)
        );

        // The next ten times as many are too large an answer: the list stays, and why is said.
        window.wish(Wish::More)?;
        let why = window.next(|news| match news {
            News::NoMore(why) => Some(why),
            News::List(list) => Some(format!("a list of {} rows", list.listing.len())),
            _ => None,
        })?;
        assert!(
            why.starts_with("The engine does not send 20,000 rows at once"),
            "{why}"
        );
        // Asked again, the list is the one of 2,000 rows, not of 20,000.
        window.wish(Wish::Again)?;
        let list = window.list()?;
        assert_eq!(
            (list.listing.len(), list.cause, list.limit),
            (2000, Cause::Again, 2000)
        );
        Ok(())
    }

    #[test]
    fn an_order_of_the_windows_own_is_given_only_over_every_match() -> TestResult {
        let (lines, asked_lines) = channel();
        let oldest = Order {
            by: By::Modified,
            descending: false,
        };
        let wishes = vec![Wish::Start(start()), Wish::Search(asked("some", oldest))];
        let window = Window::open("own order", SLOW, wishes, move |_| {
            // 5,000 match "some" and 3,000,000 match "many".
            let reply = |line: &str| {
                let total = if line.contains("many") {
                    3_000_000
                } else {
                    5000
                };
                Some(match line.contains("\"search\"") {
                    true => found_line(limit_of(line).min(total), total, limit_of(line)),
                    false => status_line(0),
                })
            };
            fake(reply, lines.clone())
        })?;
        // All 5,000 are asked for, by path, and arranged: the oldest is the last by path.
        let list = window.list()?;
        assert_eq!((list.listing.len(), list.total), (5000, 5000));
        assert_eq!(list.order, oldest);
        let first = list.listing.row(0).map(|row| row.path.clone());
        assert_eq!(first, Some(PathBuf::from("f04999")));
        let limits: Vec<usize> = asked_lines
            .try_iter()
            .filter(|line| line.contains("search"))
            .map(|line| limit_of(&line))
            .collect();
        assert_eq!(limits, [FIRST_ROWS, MOST_ROWS]);

        // Of 3,000,000 the window holds the first 200 by path, shows them so and says so.
        window.wish(Wish::Search(asked("many", oldest)))?;
        let list = window.list()?;
        assert_eq!((list.listing.len(), list.total), (200, 3_000_000));
        assert_eq!(list.order, Order::USUAL);
        let first = list.listing.row(0).map(|row| row.path.clone());
        assert_eq!(first, Some(PathBuf::from("f00000")));
        Ok(())
    }

    #[test]
    fn the_list_is_made_again_when_the_status_shows_a_change() -> TestResult {
        let (lines, _asked_lines) = channel();
        let wishes = vec![Wish::Start(start()), Wish::Search(asked("f", Order::USUAL))];
        let window = Window::open("renewed", FAST, wishes, move |_| {
            // Each status says that one more event was applied.
            let mut events = 0;
            let reply = move |line: &str| {
                Some(match line.contains("\"search\"") {
                    true => found_line(3, 3, limit_of(line)),
                    false => {
                        events += 1;
                        status_line(events)
                    }
                })
            };
            fake(reply, lines.clone())
        })?;
        assert_eq!(window.list()?.cause, Cause::Again);
        let list = window.list()?;
        assert_eq!(
            (list.cause, list.asked.text.as_str()),
            (Cause::Renewed, "f")
        );
        // No key asked for it, so it did not wait for one.
        assert_eq!(list.timing.waited, Duration::ZERO);
        Ok(())
    }

    /// The first list of a window that starts its own engine is answered while the scan
    /// runs. With the usual pace it would stand for a second or more after the scan,
    /// short of names and called partial.
    #[test]
    fn a_list_of_the_first_scan_is_renewed_when_the_scan_is_over() -> TestResult {
        let (lines, _asked) = channel();
        let mut searches = 0;
        let engine = move |line: &str| {
            let is_search = line.contains("\"search\"");
            searches += usize::from(is_search);
            // The scan is over once the first search has been answered.
            let whole = found_line(3, 3, limit_of(line));
            Some(match (is_search, searches) {
                (true, 1) => found_line(1, 1, limit_of(line)).replace(&trust(), &scanning()),
                (true, _) => whole,
                (false, 0) => status_line(0).replace(&trust(), &scanning()),
                (false, _) => status_line(0),
            })
        };
        let tempo = Tempo {
            status_every: |_, _| Duration::from_millis(20),
            renews: pace::renews,
        };
        let wishes = vec![Wish::Start(start()), Wish::Search(asked("", Order::USUAL))];
        let window = Window::open("scan over", tempo, wishes, move |_| {
            fake(engine, lines.clone())
        })?;
        let first = window.list()?;
        assert_eq!(first.trust.state, State::Scanning);
        assert_eq!(first.listing.len(), 1);
        let renewed = window.list()?;
        assert_eq!(renewed.cause, Cause::Renewed);
        assert_eq!(renewed.trust.state, State::Live);
        assert_eq!(renewed.listing.len(), 3);
        let after = renewed.made.saturating_duration_since(first.made);
        assert!(
            after < Duration::from_millis(700),
            "renewed after {after:?}"
        );
        Ok(())
    }

    /// `busy` says that asking again can help (`docs/architecture.md`, section 7): the same
    /// question is asked three times more, and then the engine's words are told. Counted
    /// in questions, not in time.
    #[test]
    fn a_busy_answer_is_asked_again_and_then_said() -> TestResult {
        const BUSY: &str = r#"{"error":"other large answers came first","code":"busy"}"#;
        let (lines, asked_lines) = channel();
        let wishes = vec![Wish::Start(start()), Wish::Search(asked("e", Order::USUAL))];
        // Busy for the first six searches, and not after them.
        let mut searches = 0;
        let reply = move |line: &str| {
            let is_search = line.contains("\"search\"");
            searches += usize::from(is_search);
            Some(match (is_search, searches) {
                (true, ..=6) => BUSY.to_string(),
                (true, _) => found_line(3, 3, limit_of(line)),
                (false, _) => status_line(0),
            })
        };
        let mut reply = Some(reply);
        let window = Window::open("busy", SLOW, wishes, move |_| {
            fake(reply.take().ok_or("started twice")?, lines.clone())
        })?;
        let (text, refusal) = window.next(|news| match news {
            News::Refused { text, refusal } => Some((text, refusal)),
            _ => None,
        })?;
        assert_eq!(text, "e");
        assert_eq!(refusal.code, Some(Code::Busy));
        assert_eq!(refusal.why, "other large answers came first");
        let searches = |lines: &Receiver<String>| {
            let searches = lines.try_iter().filter(|line| line.contains("\"search\""));
            searches.count()
        };
        // Once, and three times more.
        assert_eq!(searches(&asked_lines), 1 + BUSY_ASKS_AGAIN);

        // Asked by hand, the engine is busy twice more and then answers: one list.
        window.wish(Wish::Again)?;
        let list = window.list()?;
        assert_eq!((list.listing.len(), list.cause), (3, Cause::Again));
        assert_eq!(searches(&asked_lines), 3);
        Ok(())
    }

    /// A code this window does not know changes nothing of what it does: the search is
    /// refused once, by the engine's words, and is not asked again.
    #[test]
    fn a_refusal_with_a_code_of_a_later_engine_is_told_once_by_its_words() -> TestResult {
        let (lines, asked_lines) = channel();
        let wishes = vec![
            Wish::Start(start()),
            Wish::Search(asked("ext:rs", Order::USUAL)),
        ];
        let window = Window::open("later", SLOW, wishes, move |_| {
            let reply = |line: &str| {
                Some(match line.contains("\"search\"") {
                    true => r#"{"error":"endings are not built","code":"unsupported"}"#.to_string(),
                    false => status_line(0),
                })
            };
            fake(reply, lines.clone())
        })?;
        let (text, refusal) = window.next(|news| match news {
            News::Refused { text, refusal } => Some((text, refusal)),
            _ => None,
        })?;
        assert_eq!((text.as_str(), refusal.code), ("ext:rs", None));
        assert_eq!(refusal.why, "endings are not built");
        let searches = asked_lines
            .try_iter()
            .filter(|line| line.contains("search"));
        assert_eq!(searches.count(), 1);
        Ok(())
    }

    /// A status as the thread would tell it, of a live index of 9 entries, with `usage` for
    /// both processes and a first scan of between 7 and 9 seconds.
    pub(crate) fn seen_of(usage: Usage) -> Result<Box<Seen>, String> {
        let report = match answers::read::<Report>(status_line(0).as_bytes())? {
            Said::Answer(report) => report,
            Said::Refused(refusal) => return Err(refusal.why),
        };
        Ok(Box::new(Seen {
            report,
            problems: PROBLEMS_NAMED,
            at: Instant::now(),
            engine: Some(usage),
            window: Some(usage),
            scanned: Some(Scanned {
                at_least: Duration::from_secs(7),
                at_most: Duration::from_secs(9),
            }),
        }))
    }

    /// A list of made-up rows as the thread would tell it, for the tests of what the window
    /// does with one: it answers `text`, holds `rows` of `total`, and a key asked for it.
    pub(crate) fn list_of(text: &str, rows: usize, total: usize) -> Result<Box<List>, String> {
        let line = found_line(rows, total, FIRST_ROWS);
        let found = match answers::read::<Found>(line.as_bytes())? {
            Said::Answer(found) => found,
            Said::Refused(refusal) => return Err(refusal.why),
        };
        let timing = Timing {
            waited: Duration::ZERO,
            round_trip: Duration::ZERO,
            read: Duration::ZERO,
            bytes: line.len(),
            rows,
            to_screen: None,
        };
        Ok(Box::new(List {
            serial: 1,
            asked: asked(text, Order::USUAL),
            cause: Cause::Key,
            listing: Listing::as_sent(found.rows),
            order: Order::USUAL,
            total: found.total,
            hidden: found.hidden,
            limit: FIRST_ROWS,
            trust: found.trust,
            root: found.root,
            taken_at: found.taken_at,
            age_seconds: found.age_seconds,
            timing,
            made: Instant::now(),
            says_how_read: found.says_how_read,
        }))
    }
}
