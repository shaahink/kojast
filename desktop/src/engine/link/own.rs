//! An engine of the window's own: `kojast watch --root DIR` as a child, asked over its
//! input and answered over its output, a line each. It ends when its input ends, so it
//! ends with the window, however the window ends.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::Lost;
use super::talk::Talk;
use crate::engine::answers::{self, Hello, Said};
use crate::format;
use crate::process::Probe;

/// How long an engine of the window's own gets to end by itself once its input has ended.
const TO_END: Duration = Duration::from_secs(2);

/// How much of what an engine wrote to its error output is kept: the end of it.
const LAST_WORDS: usize = 4096;

/// The child process of an engine of the window's own, held so that the window can end it
/// while the thread that talks to it waits for an answer.
#[derive(Clone, Default)]
pub struct Stopper(Arc<Mutex<Option<Child>>>);

impl Stopper {
    /// Ends the engine now, if there is one. Its output ends with it, which whoever waits
    /// for an answer takes as its end.
    pub fn stop(&self) {
        let mut child = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(child) = child.as_mut() {
            // Dropped: the error that it has ended already, which is what is wanted.
            drop(child.kill());
        }
    }

    /// Waits for the child to end by itself, and ends it if it has not after `patience`.
    fn settle(&self, patience: Duration) {
        let until = Instant::now() + patience;
        let mut child = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(mut child) = child.take() else {
            return;
        };
        while matches!(child.try_wait(), Ok(None)) {
            if Instant::now() >= until {
                // Dropped: the error that it has ended meanwhile.
                drop(child.kill());
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        // Dropped: how it ended. It is waited for so that nothing of it is left behind.
        drop(child.wait());
    }
}

/// An engine of the window's own.
pub struct Own {
    talk: Talk,
    stopper: Stopper,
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
            probe: None,
            said: Arc::default(),
        }
    }

    /// The command that starts an engine for `root`, with its three pipes.
    fn command(program: &Path, root: &Path) -> Command {
        let mut command = Command::new(program);
        command.arg("watch").arg("--root").arg(root);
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

    /// Starts `program watch --root root`, with nothing read from it yet.
    pub(super) fn start(
        program: &Path,
        root: &Path,
        stopper: &Stopper,
    ) -> Result<(Self, u32), String> {
        let mut child = Self::command(program, root).spawn().map_err(|e| {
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
        *stopper.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(child);
        let own = Own {
            talk: Talk::over(input, output),
            stopper: stopper.clone(),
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
        self.stopper.settle(TO_END);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An engine that says `line` first, and nothing after it.
    fn says(line: String) -> Own {
        let output = std::io::Cursor::new(format!("{line}\n").into_bytes());
        Own::without_process(Talk::over(std::io::sink(), output))
    }

    fn first_line(protocol: u32, version: &str) -> String {
        format!(r#"{{"watching":"made up","resolved":"made up","protocol":{protocol}{version}}}"#)
    }

    /// The window's number is the library's: an engine of the next one is not asked, and the
    /// message names both sides, each with its number and its version.
    #[test]
    fn an_engine_of_another_protocol_is_refused_with_both_numbers() {
        let other = kojast::PROTOCOL + 1;
        let program = Path::new("made up/kojast");
        let greeted = says(first_line(other, r#","version":"9.8.7""#)).greet(program);
        let why = greeted
            .map(|hello| hello.protocol)
            .err()
            .unwrap_or_default();
        let (theirs, ours) = why.split_once("; this window").unwrap_or_default();
        assert!(
            theirs.ends_with(&format!(
                "speaks version {other} of the protocol and is kojast 9.8.7"
            )),
            "{why}"
        );
        let this = format!(
            " speaks version {} and is kojast-desktop {}.",
            kojast::PROTOCOL,
            crate::VERSION
        );
        assert!(ours.starts_with(&this), "{why}");

        // One that does not name its version is named as such.
        let greeted = says(first_line(other, "")).greet(program);
        let why = greeted
            .map(|hello| hello.protocol)
            .err()
            .unwrap_or_default();
        assert!(
            why.contains("and does not name its version; this window"),
            "{why}"
        );

        // The same number is greeted, with its version or without.
        let greeted = says(first_line(kojast::PROTOCOL, r#","version":"9.8.7""#)).greet(program);
        assert_eq!(
            greeted.map(|hello| hello.version),
            Ok(Some("9.8.7".to_string()))
        );
        let greeted = says(first_line(kojast::PROTOCOL, "")).greet(program);
        assert_eq!(greeted.map(|hello| hello.version), Ok(None));
    }
}
