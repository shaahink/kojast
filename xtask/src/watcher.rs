//! A running `kojast watch`, seen from outside: it is started, asked and stopped as
//! any other program could do it. Its answers are read here and in `index_dump.rs`,
//! not with the product's own types.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::Result;
use crate::fixture::Driver;
use crate::index_dump::{self, Dump};

/// `docs/matches.md`, decision 8.
pub const LIMIT: Duration = Duration::from_secs(30);

/// How often the status is asked for. It decides nothing: the marker does.
pub const PAUSE: Duration = Duration::from_millis(5);

pub struct Watcher {
    child: Child,
    commands: Option<ChildStdin>,
    answers: Receiver<std::io::Result<String>>,
    markers: usize,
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

impl Watcher {
    /// Starts watching `root`. Returns when the program says that the root is watched,
    /// which is before it lists the first folder.
    pub fn start(kojast: &Path, root: &Path, record: Option<&Path>) -> Result<Self> {
        let mut command = Command::new(kojast);
        command.args(["watch", "--root"]).arg(root);
        if let Some(file) = record {
            command.arg("--record-feed").arg(file);
        }
        let command = command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = command.spawn()?;
        let commands = child.stdin.take();
        let output = child.stdout.take().ok_or("kojast has no output")?;
        let (send, answers) = channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                if send.send(line).is_err() {
                    return;
                }
            }
        });
        let watcher = Watcher {
            child,
            commands,
            answers,
            markers: 0,
        };
        let hello = watcher.answer()?;
        if !hello.starts_with(r#"{"watching":"#) {
            return Err(format!("kojast watch began with {hello:?}").into());
        }
        Ok(watcher)
    }

    /// Sends a command without waiting. Answers come in the order of the commands.
    pub fn send(&mut self, command: &str) -> Result<()> {
        let commands = self.commands.as_mut().ok_or("kojast was stopped")?;
        Ok(commands.write_all(format!("{command}\n").as_bytes())?)
    }

    /// The next answer.
    pub fn answer(&self) -> Result<String> {
        match self.answers.recv_timeout(LIMIT) {
            Ok(line) => Ok(line?),
            Err(RecvTimeoutError::Timeout) => Err("kojast watch does not answer".into()),
            Err(RecvTimeoutError::Disconnected) => Err("kojast watch has ended".into()),
        }
    }

    /// The next answer, which must be one to `status`.
    pub fn status_answer(&self) -> Result<Status> {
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
            if start.elapsed() > LIMIT {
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
            if start.elapsed() > LIMIT {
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
        if !status.success() {
            return Err(format!("kojast watch ended with {status}").into());
        }
        Ok(())
    }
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
