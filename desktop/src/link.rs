//! The two ways to an engine, and one question at a time over either.
//!
//! - **An engine of the window's own:** `kojast watch --root DIR` as a child, asked over
//!   its input and answered over its output, a line each. It ends when its input ends,
//!   so it ends with the window, however the window ends.
//! - **An engine that serves:** one that somebody started with `kojast watch --serve`,
//!   asked through the library, which makes a connection for each question and checks
//!   first that the engine belongs to this user. The window leaves it running.
//!
//! How the window chooses between them is in [`connect`].

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use kojast::NotAnswered;

use crate::answers::{self, Hello, Report, Said};
use crate::args::Connect;
use crate::format;
use crate::process::{Probe, Usage};

/// How long a question to an engine that serves may take. The engine gives a search up
/// after 5 seconds, its wait for other large answers included, and gives a client 5 to ask
/// and 10 to read the answer (`SEARCH_PATIENCE` and `Bounds` in `kojast`).
const PATIENCE: Duration = Duration::from_secs(20);

/// How long the first look for an engine that serves may take.
const TO_FIND: Duration = Duration::from_secs(3);

/// How long an engine of the window's own gets to end by itself once its input has ended.
const TO_END: Duration = Duration::from_secs(2);

/// How much of what an engine wrote to its error output is kept: the end of it.
const LAST_WORDS: usize = 4096;

/// Why a question has no answer.
#[derive(Debug, PartialEq, Eq)]
pub enum Lost {
    /// The engine is gone, and this is how.
    Ended(String),
    /// This question was not answered; the engine may still be there.
    NotNow(String),
}

/// What to connect to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// The folder to search.
    pub root: PathBuf,
    /// The engine's program, for an engine of the window's own.
    pub program: PathBuf,
    /// Which of the two ways.
    pub connect: Connect,
}

/// Which engine answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Engine {
    /// The root as the engine shows it, or as it was asked for.
    pub root: PathBuf,
    /// Whose engine it is.
    pub whose: Whose,
    /// What else there is to say of how it was found.
    pub note: Option<String>,
    /// The version of its program, if it says it: an engine before 0.2.0 does not.
    pub version: Option<String>,
    /// The version of the protocol it says it speaks. It is this window's, or the engine
    /// would not be asked.
    pub protocol: Option<u32>,
}

/// Whose engine it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whose {
    /// The window's own, a child that ends with it.
    Own {
        /// The program that runs.
        program: PathBuf,
        /// The number of its process.
        process: u32,
    },
    /// Somebody else's, which serves and stays.
    Served,
}

/// Lines to an engine and from it.
pub struct Talk {
    /// `None` once it is closed, which tells the engine to end.
    input: Option<Box<dyn Write + Send>>,
    output: Box<dyn BufRead + Send>,
}

impl Talk {
    /// Over these two. The engine at the other end has not been read from yet.
    pub fn over(input: impl Write + Send + 'static, output: impl Read + Send + 'static) -> Self {
        Talk {
            input: Some(Box::new(input)),
            // An answer of some hundred rows is read in one piece.
            output: Box::new(BufReader::with_capacity(256 << 10, output)),
        }
    }

    fn send(&mut self, line: &str) -> std::io::Result<()> {
        let input = self.input.as_mut().ok_or(std::io::ErrorKind::BrokenPipe)?;
        input.write_all(line.as_bytes())?;
        input.write_all(b"\n")?;
        input.flush()
    }

    /// The next line, with its end. Without that the engine ended before it had said all.
    fn line(&mut self) -> Result<Vec<u8>, String> {
        let mut line = Vec::new();
        match self.output.read_until(b'\n', &mut line) {
            Ok(_) if line.ends_with(b"\n") => Ok(line),
            Ok(0) => Err("its output ended".into()),
            Ok(_) => Err("its output ended in the middle of a line".into()),
            Err(e) => Err(format!("its output could not be read: {e}")),
        }
    }
}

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
    probe: Option<Probe>,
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

    /// Starts `program watch --root root`, with nothing read from it yet.
    fn start(program: &Path, root: &Path, stopper: &Stopper) -> Result<(Self, u32), String> {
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
        let mut child = command.spawn().map_err(|e| {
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

    fn ask(&mut self, line: &str) -> Result<Vec<u8>, Lost> {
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

/// An engine that somebody else started and that serves its root.
pub struct Served {
    /// Where the engines of this user are found.
    folder: PathBuf,
    root: PathBuf,
}

impl Served {
    fn ask(&self, line: &str, patience: Duration) -> Result<Vec<u8>, Lost> {
        let asked = kojast::ask(&self.folder, Some(&self.root), line, patience);
        asked.answer.map_err(|why| match why {
            NotAnswered::NoEngine { .. } => Lost::Ended(format!(
                "The engine that served {} is gone; it was not started by this window.",
                format::quoted(&self.root)
            )),
            why => Lost::NotNow(why.to_string()),
        })
    }
}

/// A way to an engine.
pub enum Link {
    /// To one of the window's own.
    Own(Own),
    /// To one that serves.
    Served(Served),
}

impl Link {
    /// Sends one line and returns the line that answers it, with its end.
    pub fn ask(&mut self, line: &str) -> Result<Vec<u8>, Lost> {
        match self {
            Link::Own(own) => own.ask(line),
            Link::Served(served) => served.ask(line, PATIENCE),
        }
    }

    /// What the engine's process uses, if it is the window's own and the system says.
    pub fn usage(&self) -> Option<Usage> {
        match self {
            // Dropped: why the system does not say. Then it is shown as unknown.
            Link::Own(own) => own.probe.as_ref()?.usage().ok(),
            Link::Served(_) => None,
        }
    }
}

/// A link, and what is known of the engine at its end.
pub struct Connected {
    /// The way to it.
    pub link: Link,
    /// Which engine it is.
    pub engine: Engine,
}

/// Finds or starts the engine for `start`. The error is for a person.
///
/// With [`Connect::Auto`] an engine that already serves the root is used, since a second
/// one would hold the whole index a second time; if none does, or it cannot be asked, one
/// is started. `stopper` is given the child, if one is started.
pub fn connect(start: &Start, stopper: &Stopper) -> Result<Connected, String> {
    let root = &start.root;
    if let Err(e) = std::fs::read_dir(root) {
        return Err(format!(
            "{} is not a folder that can be searched: {e}",
            format::quoted(root)
        ));
    }
    let mut note = None;
    if start.connect != Connect::Own {
        match serving(root) {
            Ok((served, version, protocol)) => {
                return Ok(Connected {
                    link: Link::Served(served),
                    engine: Engine {
                        root: std::path::absolute(root).unwrap_or_else(|_| root.clone()),
                        whose: Whose::Served,
                        note: None,
                        version,
                        protocol,
                    },
                });
            }
            Err(why) if start.connect == Connect::Running => return Err(why),
            Err(why) if why.starts_with(NONE_SERVES) => {}
            Err(why) => note = Some(format!("{why} So this window started its own.")),
        }
    }
    let (mut own, process) = Own::start(&start.program, root, stopper)?;
    let hello = own.greet(&start.program)?;
    Ok(Connected {
        link: Link::Own(own),
        engine: Engine {
            root: hello.watching.0,
            whose: Whose::Own {
                program: start.program.clone(),
                process,
            },
            note,
            version: hello.version,
            protocol: Some(hello.protocol),
        },
    })
}

/// How the error of [`serving`] begins when no engine serves the root.
const NONE_SERVES: &str = "No engine serves";

/// The engine that serves `root`, if one answers a question for its status, with the
/// version of its program and of its protocol as that answer names them.
fn serving(root: &Path) -> Result<(Served, Option<String>, Option<u32>), String> {
    let folder = kojast::service_folder().map_err(|e| e.to_string())?;
    let served = Served {
        folder,
        root: root.to_path_buf(),
    };
    match served.ask("status", TO_FIND) {
        Ok(answer) => match answers::read::<Report>(&answer) {
            Ok(Said::Answer(report)) => Ok((served, report.version, report.protocol)),
            // It answers, which is what was asked; what it says is read when it is asked next.
            Ok(Said::Refused(_)) | Err(_) => Ok((served, None, None)),
        },
        Err(Lost::Ended(_)) => Err(format!(
            "{NONE_SERVES} {}. Start one with: kojast watch --root DIR --serve",
            format::quoted(root)
        )),
        Err(Lost::NotNow(why)) => Err(format!(
            "An engine serves {} and could not be asked: {why}.",
            format::quoted(root)
        )),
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
