//! The thread that talks to the engine, so that the window never waits for it.
//!
//! It takes the newest wish and drops the ones it overtook, sorts off the window's
//! thread, and asks for the status once a second. When the disk has changed since the
//! list was made, it makes the list again: seldom if the search is dear, and not at
//! all while the last one has not been looked at.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::engine::{Engine, Problem, Row, Status};
use crate::top::{self, By, Top};

/// A timing log for measurements, written only if `KOJAST_UI_LOG` names a file. One
/// line per happening: microseconds since 1970, what, and its numbers, with tabs.
pub struct Log(Option<Mutex<File>>);

impl Log {
    pub fn open() -> Log {
        let file = std::env::var_os("KOJAST_UI_LOG").and_then(|path| File::create(path).ok());
        Log(file.map(Mutex::new))
    }

    pub fn line(&self, text: impl FnOnce() -> String) {
        let Some(file) = &self.0 else { return };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_micros());
        let mut file = file.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        // A measurement that cannot be written is only missing; the window goes on.
        drop(writeln!(file, "{now}\t{}", text()));
    }
}

pub enum Ask {
    Search(String),
    Sort(By, bool),
}

/// One answer of the engine: its first rows in the order the window asked for.
pub struct Listing {
    /// Counts the lists, for the log.
    pub serial: u64,
    pub query: String,
    pub rows: Arc<Vec<Row>>,
    /// The rows in the order to show them.
    pub order: Vec<u32>,
    /// How many rows the engine sent; the rest were counted and let go.
    pub matches: usize,
    pub refused: Arc<Vec<Problem>>,
    pub failed: Arc<Vec<Problem>>,
    /// From sending the search to having the whole answer.
    pub engine: Duration,
    /// The size of that answer.
    pub bytes: usize,
    /// From the wish to this list, with reading and sorting.
    pub total: Duration,
    /// Made again because the disk changed, not because something was typed.
    pub quiet: bool,
}

pub enum News {
    Root(PathBuf),
    Listing(Listing),
    State(Status),
    Stopped(String),
}

pub struct Worker {
    pub engine: PathBuf,
    pub root: PathBuf,
    pub asks: Receiver<Ask>,
    pub news: Sender<News>,
    /// Goes up with every frame the window paints.
    pub frames: Arc<AtomicU64>,
    pub wake: Box<dyn Fn() + Send>,
    pub log: Arc<Log>,
}

impl Worker {
    pub fn run(self) {
        if let Err(message) = self.serve() {
            self.tell(News::Stopped(message));
        }
    }

    fn tell(&self, news: News) {
        // If nobody listens the window has closed, and so will this thread.
        drop(self.news.send(news));
        (self.wake)();
    }

    fn serve(&self) -> Result<(), String> {
        let (mut engine, root) = Engine::start(&self.engine, &self.root)?;
        self.tell(News::Root(root));

        let (mut by, mut down) = (By::Name, false);
        let mut query = String::new();
        let mut rows: Arc<Vec<Row>> = Arc::default();
        let mut matches = 0;
        let mut problems: (Arc<Vec<Problem>>, Arc<Vec<Problem>>) = Default::default();
        let (mut engine_time, mut bytes, mut total_time) = (Duration::ZERO, 0, Duration::ZERO);
        // What the status said when the list was made, and when and at which frame.
        let mut then: Option<(u64, usize, String)> = None;
        let (mut made, mut shown_at) = (Instant::now(), 0);
        let mut search = Some(false); // Whether quietly. The first list is asked for here.
        let mut sort = false;
        let mut serial = 0;

        loop {
            if search.is_none() && !sort {
                match self.asks.recv_timeout(Duration::from_secs(1)) {
                    Ok(Ask::Search(text)) => (query, search) = (text, Some(false)),
                    Ok(Ask::Sort(how, way)) => (by, down, sort) = (how, way, true),
                    Err(RecvTimeoutError::Timeout) => {
                        let status = engine.status()?;
                        let now = (status.events, status.entries, status.state.clone());
                        let changed = then.as_ref().is_some_and(|then| *then != now);
                        self.log.line(|| format!("status\t{}\t{}\t{}\t{}", now.2, now.1, now.0, status.pending));
                        self.tell(News::State(status));
                        let seen = self.frames.load(Ordering::Relaxed) > shown_at;
                        let rested = made.elapsed() > (total_time * 5).max(Duration::from_secs(2));
                        if changed && seen && rested {
                            search = Some(true);
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                }
            }
            // Whatever else was wished meanwhile: only the last of each kind counts.
            for ask in self.asks.try_iter() {
                match ask {
                    Ask::Search(text) => (query, search) = (text, Some(false)),
                    Ask::Sort(how, way) => (by, down, sort) = (how, way, true),
                }
            }
            let mut asked = search.take();
            if asked.is_none() && !std::mem::take(&mut sort) {
                continue;
            }
            sort = false;
            // Another order of rows that were not all kept needs the engine again.
            if asked.is_none() && rows.len() < matches {
                asked = Some(false);
            }
            let started = Instant::now();
            let order = if asked.is_some() {
                // A line break pasted in separates words, as a space does.
                let clean: String = query.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
                let line = engine.ask(&serde_json::json!({"search": clean, "limit": 0, "problems": 0}).to_string())?;
                (engine_time, bytes) = (started.elapsed(), line.len());
                let status = engine.status()?;
                let mut first = Top::new(by, down);
                let trouble = top::read(&line, &mut first)
                    .map_err(|e| format!("The engine's answer was not understood: {e}"))?;
                drop(line);
                let (kept, all) = first.finish();
                (rows, matches) = (Arc::new(kept), all);
                problems = (Arc::new(trouble.refused), Arc::new(trouble.failed));
                then = Some((status.events, status.entries, status.state.clone()));
                self.tell(News::State(status));
                (0..rows.len() as u32).collect()
            } else {
                top::order(&rows, by, down)
            };
            total_time = started.elapsed();
            serial += 1;
            self.log.line(|| {
                let (engine, total) = (engine_time.as_micros(), total_time.as_micros());
                let (kept, quiet) = (rows.len(), asked == Some(true));
                format!("listing\t{serial}\t{query}\t{matches}\t{kept}\t{engine}\t{total}\t{bytes}\t{quiet}\t{}", asked.is_some())
            });
            made = Instant::now();
            shown_at = self.frames.load(Ordering::Relaxed);
            self.tell(News::Listing(Listing {
                serial,
                query: query.clone(),
                rows: Arc::clone(&rows),
                order,
                matches,
                refused: Arc::clone(&problems.0),
                failed: Arc::clone(&problems.1),
                engine: engine_time,
                bytes,
                total: total_time,
                quiet: asked == Some(true),
            }));
        }
    }
}
