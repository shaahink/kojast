//! An engine that this window started: `kojast watch --root DIR --serve` as a child. It is
//! asked as any other, over its channel, and goes on without its window; one that is not to
//! stay is ended through the [`Stopper`] when the window lets go of it. What is held here is
//! the process and what it wrote to its error output.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use kojast::{Answered, Client, Report};

use super::look::is_of_another;
use super::stopper::{Held, Stopper};
use crate::format;
use crate::process::Probe;

/// How much of what an engine wrote to its error output is kept: the end of it.
const LAST_WORDS: usize = 4096;

/// What the library says of an engine that would show an administrator's names to ordinary
/// programs, and so does not serve (`objection` in `serve/windows.rs` of `kojast`). It has no
/// kind of its own for it, and what it advises is for who started the engine, not the window.
const ELEVATED: &str = "an engine that runs as administrator";

/// How long the window waits before it looks again for an engine that it has just started.
pub(super) const LOOK_AGAIN: Duration = Duration::from_millis(20);

/// What is said of an engine that was started and has not answered in its time.
pub(super) fn no_answer(why: &str) -> String {
    format!("The engine was started and does not answer: {why}.")
}

/// An engine of the window's own.
pub struct Own {
    stopper: Stopper,
    /// It goes on without the window.
    stays: bool,
    /// The end of what it wrote to its error output.
    said: Arc<Mutex<String>>,
}

impl Own {
    /// The command that starts an engine for `root`. Only its error output is read.
    fn command(program: &Path, root: &Path) -> Command {
        let mut command = Command::new(program);
        command.arg("watch").arg("--root").arg(root).arg("--serve");
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            // A program with a window that starts one for the console gets a console
            // window for it, unless it says CREATE_NO_WINDOW.
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        command
    }

    /// Starts an engine for `root`, which is not asked yet. `stays`: it goes on without the
    /// window. With it, the number of its process, and what its use is read from.
    pub(super) fn start(
        program: &Path,
        root: &Path,
        stopper: &Stopper,
        stays: bool,
    ) -> Result<(Self, u32, Option<Probe>), String> {
        let mut child = Self::command(program, root).spawn().map_err(|e| {
            format!(
                "the engine, {}, cannot be started: {e}",
                format::quoted(program)
            )
        })?;
        let Some(errors) = child.stderr.take() else {
            // Dropped: the error that it has ended already.
            drop(child.kill());
            return Err("the engine started without its error output".into());
        };
        let said = Arc::new(Mutex::new(String::new()));
        let heard = Arc::clone(&said);
        // Read to its end, or the engine would wait for room to write in. The thread ends
        // with the engine.
        let reader = thread::Builder::new().name("engine errors".into());
        let started = reader.spawn(move || {
            for line in BufReader::new(errors).lines().map_while(Result::ok) {
                let mut said = heard.lock().unwrap_or_else(PoisonError::into_inner);
                said.push_str(&line);
                said.push('\n');
                if said.len() > LAST_WORDS {
                    let from = said.len() - LAST_WORDS;
                    let cut = (from..said.len()).find(|at| said.is_char_boundary(*at));
                    said.drain(..cut.unwrap_or(from));
                }
            }
        });
        let process = child.id();
        // Dropped: why it cannot be asked. Then its memory is not shown, and is said to be unknown.
        let probe = Probe::of(&child).ok();
        stopper.hold(Held::Child(child), stays);
        let own = Own {
            stopper: stopper.clone(),
            stays,
            said,
        };
        match started {
            Ok(_) => Ok((own, process, probe)),
            Err(e) => Err(format!("a thread could not be started: {e}")),
        }
    }

    /// Waits until this engine, the process with the number `id`, answers `client`, `most` long.
    /// Only an answer that names this process is its own. The error is for a person: that it
    /// ended, that it is of another version of the protocol, or that it does not answer.
    pub(super) fn answers(
        &self,
        client: &Client,
        id: u32,
        most: Duration,
    ) -> Result<Answered<Report>, String> {
        let until = Instant::now() + most;
        loop {
            let asked = client.status(1).and_then(|said| Ok((said.read()?, said)));
            let is_of_another = asked.as_ref().is_err_and(|why| is_of_another(why.why()));
            let why = match asked {
                Ok((report, said)) if report.process() == Some(id) => return Ok(said),
                // This one is then about to end, and says so.
                Ok((report, _)) => match report.process() {
                    Some(_) => "another engine serves the folder".to_string(),
                    None => "what serves the folder does not name its process".to_string(),
                },
                Err(why) => why.to_string(),
            };
            if self.has_ended() {
                return Err(self.ended(&why));
            }
            if is_of_another {
                let build = "Build the window and the engine from the same sources";
                return Err(format!("The engine is of another version: {why}. {build}."));
            }
            if Instant::now() >= until {
                return Err(no_answer(&why));
            }
            thread::sleep(LOOK_AGAIN);
        }
    }

    /// Whether its process has ended.
    pub(super) fn has_ended(&self) -> bool {
        self.stopper.has_ended()
    }

    /// How the engine ended: what went wrong on this side, and its own last words.
    pub(super) fn ended(&self, how: &str) -> String {
        // Its last words may still be on their way.
        thread::sleep(Duration::from_millis(150));
        let said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        let said = said.trim();
        match said {
            "" => format!("The engine ended: {how}."),
            said if said.contains(ELEVATED) => format!(
                "The engine does not start with an administrator's rights: start Kojast without \
                 them. It said: {said}"
            ),
            said => format!("The engine ended: {how}. It said: {said}"),
        }
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        if !self.stays {
            self.stopper.end();
        }
        // One that stays is waited for only if it ends: else it goes on without the window.
        if self.has_ended() || self.stopper.is_told() {
            self.stopper.settle();
        }
    }
}

#[cfg(test)]
mod tests;
