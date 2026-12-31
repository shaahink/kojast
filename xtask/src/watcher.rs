//! A running `kojast watch`, seen from outside: it is started, asked and stopped as
//! any other program could do it. Its answers are read here and in `index_dump.rs`,
//! not with the product's own types.

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::Result;
use crate::fixture::Driver;
use crate::index_dump::{self, Dump};

/// `docs/matches.md`, decision 8.
pub const LIMIT: Duration = Duration::from_secs(30);

/// In shadow mode, which compares every entry after each change. Its questions do not wait for
/// that, so all of it can still be to do when the last is answered. On a busy machine 30 seconds
/// were too few for the changes of one seed.
pub const SHADOW_LIMIT: Duration = Duration::from_secs(300);

/// How often the status is asked for. It decides nothing: the marker does.
pub const PAUSE: Duration = Duration::from_millis(5);

/// The engine has ended because shadow mode has found a difference, which it has printed.
#[derive(Debug)]
pub struct Differs;

impl std::fmt::Display for Differs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the map and the blocks differ")
    }
}

impl std::error::Error for Differs {}

/// What `kojast` ends with then (`crates/kojast/src/main.rs`).
const DIFFERS: i32 = 4;

pub struct Watcher {
    child: Child,
    commands: Option<ChildStdin>,
    answers: Receiver<std::io::Result<String>>,
    markers: usize,
    /// For an answer, and until it is live or quiet.
    pub limit: Duration,
}

/// The answer to `status`, as far as it is used here.
#[derive(Clone, Debug)]
pub struct Status {
    pub state: String,
    pub pending: u64,
    pub marker: Option<String>,
    pub events: u64,
    pub lost: u64,
    /// The whole answer.
    pub text: String,
}

/// The index did not become quiet in time. A failure of the product, not of the test.
#[derive(Debug)]
pub struct NeverQuiet(pub Status);

/// More than a pipe and a reader's buffer hold together, on either system.
const FULL: usize = 1 << 20;

/// A `kojast watch` that cannot list its first folder yet: it writes its first line before
/// that, and nobody takes the line, because its output is a pipe that is full.
pub struct Held {
    watcher: Watcher,
    output: PipeReader,
    lines: Sender<std::io::Result<String>>,
}

impl Held {
    /// Asks two times for the status and lets the scan begin when the first of them is
    /// certain to have been read. It is answered at once, from the state before the scan
    /// (`crates/kojast/src/questions.rs`).
    pub fn ask_first(mut self) -> Result<Watcher> {
        let mut commands = self.watcher.commands.take().ok_or("kojast was stopped")?;
        // The program asks one line before it reads the next, so once most of the second
        // has been taken the first was asked. What follows the space means nothing.
        let lines = format!("status\nstatus {}\n", " ".repeat(FULL));
        let (send, written) = channel();
        thread::spawn(move || send.send(commands.write_all(lines.as_bytes()).map(|()| commands)));
        let written = written.recv_timeout(LIMIT);
        self.watcher.commands = Some(written.map_err(|_| "kojast watch does not read")??);
        self.release()
    }

    /// Takes the output, and returns when the program says that the root is watched, which
    /// is before it lists the first folder.
    fn release(self) -> Result<Watcher> {
        let Held {
            mut watcher,
            output,
            lines,
        } = self;
        thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                // The empty ones are ours, see `start_held`.
                if !line.as_ref().is_ok_and(String::is_empty) && lines.send(line).is_err() {
                    return;
                }
            }
        });
        let hello = watcher.answer()?;
        if !hello.starts_with(r#"{"watching":"#) {
            return Err(format!("kojast watch began with {hello:?}").into());
        }
        Ok(watcher)
    }
}

impl Watcher {
    /// Starts watching `root`. Returns when the program says that the root is watched,
    /// which is before it lists the first folder.
    #[cfg(test)]
    pub fn start(kojast: &Path, root: &Path, record: Option<&Path>) -> Result<Self> {
        let (output, out) = std::io::pipe()?;
        Watcher::spawn(&mut watch(kojast, root, record), output, out)?.release()
    }

    /// The same for a program built with [`index_dump::SHADOW`] and a large tree.
    pub fn start_near(kojast: &Path, root: &Path) -> Result<Self> {
        let (output, out) = std::io::pipe()?;
        let mut command = watch(kojast, root, None);
        command.env("KOJAST_SHADOW", "near");
        let mut watcher = Watcher::spawn(&mut command, output, out)?.release()?;
        watcher.limit = SHADOW_LIMIT;
        Ok(watcher)
    }

    /// Starts watching `root` and holds the first scan until [`Held::ask_first`].
    pub fn start_held(kojast: &Path, root: &Path, record: Option<&Path>) -> Result<Held> {
        let (mut output, out) = std::io::pipe()?;
        let mut filler = out.try_clone()?;
        // Ends when all of it is read, or with an error when nobody will read it.
        thread::spawn(move || filler.write_all(&vec![b'\n'; FULL]));
        // The first byte is there, so this write came before any of the program. The rest
        // of it fills the pipe, and there is no room before somebody reads on.
        output.read_exact(&mut [0])?;
        Watcher::spawn(&mut watch(kojast, root, record), output, out)
    }

    fn spawn(command: &mut Command, output: PipeReader, out: PipeWriter) -> Result<Held> {
        let mut child = command.stdin(Stdio::piped()).stdout(out).spawn()?;
        let commands = child.stdin.take();
        let (lines, answers) = channel();
        let watcher = Watcher {
            child,
            commands,
            answers,
            markers: 0,
            limit: LIMIT,
        };
        Ok(Held {
            watcher,
            output,
            lines,
        })
    }

    /// Sends a command without waiting. Answers come in the order of the commands.
    pub fn send(&mut self, command: &str) -> Result<()> {
        let commands = self.commands.as_mut().ok_or("kojast was stopped")?;
        let sent = commands.write_all(format!("{command}\n").as_bytes());
        sent.map_err(|e| self.why_it_ended(e.into()))
    }

    /// [`Differs`] if that is why the engine has ended, else `error`.
    fn why_it_ended(&mut self, error: Box<dyn std::error::Error>) -> Box<dyn std::error::Error> {
        let start = Instant::now();
        // Its output is closed a moment before it has ended.
        while start.elapsed() < LIMIT {
            match self.child.try_wait() {
                Ok(Some(status)) if status.code() == Some(DIFFERS) => return Differs.into(),
                Ok(None) => thread::sleep(PAUSE),
                Ok(Some(_)) | Err(_) => break,
            }
        }
        error
    }

    /// The next answer.
    pub fn answer(&mut self) -> Result<String> {
        match self.answers.recv_timeout(self.limit) {
            Ok(line) => Ok(line?),
            Err(RecvTimeoutError::Timeout) => Err("kojast watch does not answer".into()),
            Err(RecvTimeoutError::Disconnected) => {
                Err(self.why_it_ended("kojast watch has ended".into()))
            }
        }
    }

    /// The next answer, which must be one to `status`.
    pub fn status_answer(&mut self) -> Result<Status> {
        let text = self.answer()?;
        let value: Value = serde_json::from_str(&text)?;
        let read = || {
            Some(Status {
                state: value["state"].as_str()?.to_string(),
                pending: value["pending"].as_u64()?,
                marker: match &value["marker"] {
                    Value::Null => None,
                    marker => Some(marker.as_str()?.to_string()),
                },
                events: value["events"].as_u64()?,
                lost: value["lost"].as_u64()?,
                text: text.clone(),
            })
        };
        read().ok_or_else(|| format!("kojast watch gave the status {text}").into())
    }

    /// The next answer, which must be one to a search and not an error line. How many entries
    /// match.
    pub fn found(&mut self) -> Result<u64> {
        let text = self.answer()?;
        let total = serde_json::from_str::<Value>(&text)?["total"].as_u64();
        total.ok_or_else(|| format!("kojast watch gave no answer: {text}").into())
    }

    pub fn status(&mut self) -> Result<Status> {
        self.send("status")?;
        self.status_answer()
    }

    /// Waits until the index says it is live. This proves nothing about changes that
    /// are still on their way; [`Watcher::settle`] does.
    pub fn wait_until_live(&mut self) -> Result<std::result::Result<Status, NeverQuiet>> {
        let start = Instant::now();
        loop {
            let status = self.status()?;
            if status.state == "live" && status.pending == 0 {
                return Ok(Ok(status));
            }
            if start.elapsed() > self.limit {
                return Ok(Err(NeverQuiet(status)));
            }
            thread::sleep(PAUSE);
        }
    }

    /// Waits until every change made so far is in the index: "live with no pending
    /// changes" of `docs/matches.md`. Makes a marker file and waits until the feed has
    /// delivered it and nothing is left to do. If the feed lost events, the marker may
    /// be among them, and once the index is live again there is a new one. That works
    /// because the marker comes after every earlier change
    /// (`changes_by_several_threads_at_once_come_in_order_before_a_later_one`) and a feed
    /// recovers (`an_overflow_is_one_event_after_the_last_one_kept_and_the_feed_recovers`,
    /// `an_overflow_is_a_read_without_bytes_and_the_feed_recovers`).
    pub fn settle(
        &mut self,
        driver: &mut Driver,
    ) -> Result<std::result::Result<Status, NeverQuiet>> {
        let start = Instant::now();
        let mut lost = self.status()?.lost;
        let mut marker = self.make_marker(driver)?;
        loop {
            let status = self.status()?;
            let live = status.state == "live" && status.pending == 0;
            if live && status.marker.as_ref() == Some(&marker) {
                return Ok(Ok(status));
            }
            if start.elapsed() > self.limit {
                return Ok(Err(NeverQuiet(status)));
            }
            if live && status.lost > lost {
                lost = status.lost;
                marker = self.make_marker(driver)?;
            }
            thread::sleep(PAUSE);
        }
    }

    fn make_marker(&mut self, driver: &mut Driver) -> Result<String> {
        self.markers += 1;
        let marker = format!(".kojast-sync-{}", self.markers);
        driver.file(&marker, 0, None)?;
        Ok(marker)
    }

    /// Everything in the index.
    pub fn dump(&mut self) -> Result<Dump> {
        self.send(r#"{"search":"","limit":0,"problems":0}"#)?;
        index_dump::parse(self.answer()?.as_bytes())
    }

    #[cfg(all(test, target_os = "linux"))]
    pub fn process_id(&self) -> u32 {
        self.child.id()
    }

    /// Ends the program by ending its input. It must then stop without an error.
    pub fn stop(mut self) -> Result<()> {
        drop(self.commands.take());
        let status = self.child.wait()?;
        if status.code() == Some(DIFFERS) {
            return Err(Differs.into());
        }
        if !status.success() {
            return Err(format!("kojast watch ended with {status}").into());
        }
        Ok(())
    }
}

/// The command that watches `root`.
fn watch(kojast: &Path, root: &Path, record: Option<&Path>) -> Command {
    let mut command = Command::new(kojast);
    command.args(["watch", "--root"]).arg(root);
    command.env("KOJAST_SHADOW", "everything"); // Whatever the shell says.
    if let Some(file) = record {
        command.arg("--record-feed").arg(file);
    }
    command
}

impl Drop for Watcher {
    /// Only has work left if [`Watcher::stop`] was not reached.
    fn drop(&mut self) {
        if let Ok(Some(_)) = self.child.try_wait() {
            return;
        }
        if let Err(e) = self.child.kill().and_then(|()| self.child.wait()) {
            eprintln!("could not end kojast watch: {e}");
        }
    }
}
