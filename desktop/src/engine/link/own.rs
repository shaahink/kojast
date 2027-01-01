//! An engine that this window started: `kojast watch --root DIR` as a child, asked over its
//! input and answered over its output, a line each. It ends when its input ends, and so
//! with the window, however the window ends; but one that is to stay is started with
//! `--serve`, goes on without its window, and is ended through the [`Stopper`].

use std::cell::Cell;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use super::Lost;
use super::stopper::{Held, Stopper};
use super::talk::Talk;
use crate::engine::answers::{self, Hello, Said};
use crate::format;
use crate::process::Probe;

/// How much of what an engine wrote to its error output is kept: the end of it.
const LAST_WORDS: usize = 4096;

/// An engine of the window's own.
pub struct Own {
    talk: Talk,
    stopper: Stopper,
    /// It serves, and does not end with its input.
    stays: bool,
    /// It was found to have ended.
    has_ended: Cell<bool>,
    pub(super) probe: Option<Probe>,
    /// The end of what it wrote to its error output.
    said: Arc<Mutex<String>>,
}

impl Own {
    /// An engine that is talked to over `talk` and is no process of its own: for tests,
    /// which run the library's engine on a thread.
    #[cfg(test)]
    pub fn without_process(talk: Talk) -> Self {
        Own {
            talk,
            stopper: Stopper::default(),
            stays: false,
            has_ended: Cell::new(false),
            probe: None,
            said: Arc::default(),
        }
    }

    /// The command that starts an engine for `root`, with its three pipes.
    fn command(program: &Path, root: &Path, stays: bool) -> Command {
        let mut command = Command::new(program);
        command.arg("watch").arg("--root").arg(root);
        command.args(stays.then_some("--serve"));
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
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

    /// Starts `program watch --root root`, with nothing read from it yet. `stays`: it
    /// serves, and goes on without the window.
    pub(super) fn start(
        program: &Path,
        root: &Path,
        stopper: &Stopper,
        stays: bool,
    ) -> Result<(Self, u32), String> {
        let mut child = Self::command(program, root, stays).spawn().map_err(|e| {
            format!(
                "the engine, {}, cannot be started: {e}",
                format::quoted(program)
            )
        })?;
        let (Some(input), Some(output), Some(errors)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            // Dropped: the error that it has ended already.
            drop(child.kill());
            return Err("the engine started without its pipes".into());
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
            talk: Talk::over(input, output),
            stopper: stopper.clone(),
            stays,
            has_ended: Cell::new(false),
            probe,
            said,
        };
        match started {
            Ok(_) => Ok((own, process)),
            Err(e) => Err(format!("a thread could not be started: {e}")),
        }
    }

    /// Reads the engine's first line. An error, for a person, if it is none or is of
    /// another version of the protocol; `program` is named in it.
    pub fn greet(&mut self, program: &Path) -> Result<Hello, String> {
        let line = self.talk.line().map_err(|how| match self.ended(&how) {
            Lost::Ended(why) | Lost::NotNow(why) => why,
        })?;
        let hello = match answers::read::<Hello>(&line) {
            Ok(Said::Answer(hello)) => hello,
            Ok(Said::Refused(refusal)) => {
                return Err(format!("The engine began with an error: {}", refusal.why));
            }
            Err(why) => return Err(format!("The engine's first line was not understood: {why}")),
        };
        if hello.protocol != kojast::PROTOCOL {
            return Err(another_protocol(program, &hello));
        }
        Ok(hello)
    }

    /// How the engine ended: what went wrong on this side, and its own last words.
    fn ended(&self, how: &str) -> Lost {
        self.has_ended.set(true);
        // Its last words may still be on their way.
        thread::sleep(Duration::from_millis(150));
        let said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        let said = said.trim();
        Lost::Ended(match said {
            "" => format!("The engine ended: {how}."),
            said => format!("The engine ended: {how}. It said: {said}"),
        })
    }

    pub(super) fn ask(&mut self, line: &str) -> Result<Vec<u8>, Lost> {
        if let Err(e) = self.talk.send(line) {
            return Err(self.ended(&format!("it takes no more questions ({e})")));
        }
        self.talk.line().map_err(|how| self.ended(&how))
    }
}

/// Why an engine of another protocol is not asked: both numbers and both versions. The
/// window's number is the library's, so it is that of the `kojast` it was built with.
fn another_protocol(program: &Path, hello: &Hello) -> String {
    let theirs = match &hello.version {
        Some(version) => format!("is kojast {}", format::plain(version)),
        None => "does not name its version".into(),
    };
    format!(
        "The engine {} speaks version {} of the protocol and {theirs}; this window speaks \
         version {} and is kojast-desktop {}. Build both from the same sources.",
        format::quoted(program),
        hello.protocol,
        kojast::PROTOCOL,
        crate::VERSION
    )
}

impl Drop for Own {
    fn drop(&mut self) {
        // Its input ends, which is how it is told to end.
        self.talk.input = None;
        // One that stays is waited for only if it ends: else it goes on without the window.
        if !self.stays || self.has_ended.get() || self.stopper.is_told() {
            self.stopper.settle();
        }
    }
}

#[cfg(test)]
mod tests;
