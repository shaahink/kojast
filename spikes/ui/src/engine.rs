//! `kojast watch` as a child, and what it says. One line in, one line out.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Deserialize;

pub struct Engine {
    _child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    /// What it wrote to stderr, to show when it stops.
    said: Arc<Mutex<String>>,
}

impl Engine {
    /// Starts `kojast watch` and waits for its first line, which names the root.
    pub fn start(program: &Path, root: &Path) -> Result<(Engine, PathBuf), String> {
        let mut command = Command::new(program);
        command.arg("watch").arg("--root").arg(root);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            // A window program that starts a console program gets a console window
            // for it, unless it says so. This is CREATE_NO_WINDOW.
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let mut child = command
            .spawn()
            .map_err(|e| format!("Cannot start the engine, {}: {e}", program.display()))?;
        let (Some(input), Some(output), Some(errors)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err("The engine started without its pipes.".into());
        };
        let said = Arc::new(Mutex::new(String::new()));
        let heard = Arc::clone(&said);
        thread::spawn(move || {
            for line in BufReader::new(errors).lines().map_while(Result::ok) {
                let mut said = heard.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                said.push_str(&line);
                said.push('\n');
            }
        });
        let mut engine = Engine {
            _child: child,
            input,
            output: BufReader::with_capacity(1 << 20, output),
            said,
        };
        #[derive(Deserialize)]
        struct Hello {
            watching: Shown,
        }
        let line = engine.answer()?;
        let hello: Hello = serde_json::from_slice(&line)
            .map_err(|e| format!("The engine's first line was not understood: {e}"))?;
        Ok((engine, hello.watching.exact()))
    }

    pub fn ask(&mut self, line: &str) -> Result<Vec<u8>, String> {
        let sent = writeln!(self.input, "{line}").and_then(|()| self.input.flush());
        if let Err(e) = sent {
            return Err(self.stopped(&e.to_string()));
        }
        self.answer()
    }

    pub fn status(&mut self) -> Result<Status, String> {
        let line = self.ask(r#"{"status":true,"problems":0}"#)?;
        serde_json::from_slice(&line).map_err(|e| format!("The engine's status was not understood: {e}"))
    }

    fn answer(&mut self) -> Result<Vec<u8>, String> {
        let mut line = Vec::new();
        match self.output.read_until(b'\n', &mut line) {
            Ok(0) => Err(self.stopped("its output ended")),
            Ok(_) => Ok(line),
            Err(e) => Err(self.stopped(&e.to_string())),
        }
    }

    fn stopped(&self, how: &str) -> String {
        thread::sleep(Duration::from_millis(150)); // Its last words may be on their way.
        let said = self.said.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        format!("The engine stopped: {how}. {}", said.trim())
    }
}

/// A path as the engine writes it: a string, or raw numbers if it is not Unicode.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Text(String),
    Bytes { bytes: Vec<u8> },
    Units { units: Vec<u16> },
}

/// A path to show, and the real one where showing loses something.
#[derive(Deserialize)]
#[serde(from = "Written")]
pub struct Shown {
    pub text: String,
    odd: Option<OsString>,
}

impl From<Written> for Shown {
    fn from(written: Written) -> Shown {
        let odd: OsString = match written {
            Written::Text(text) => return Shown { text, odd: None },
            #[cfg(windows)]
            Written::Units { units } => std::os::windows::ffi::OsStringExt::from_wide(&units),
            #[cfg(unix)]
            Written::Bytes { bytes } => std::os::unix::ffi::OsStringExt::from_vec(bytes),
            // Written on another kind of system; the engine never does that here.
            #[cfg(windows)]
            Written::Bytes { bytes } => String::from_utf8_lossy(&bytes).into_owned().into(),
            #[cfg(unix)]
            Written::Units { units } => String::from_utf16_lossy(&units).into(),
        };
        Shown {
            text: odd.to_string_lossy().into_owned(),
            odd: Some(odd),
        }
    }
}

impl Shown {
    pub fn exact(&self) -> PathBuf {
        self.odd.clone().map_or_else(|| PathBuf::from(&self.text), PathBuf::from)
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    File,
    Folder,
    Link,
    Other,
}

#[derive(Deserialize)]
pub struct Row {
    pub path: Shown,
    pub kind: Kind,
    pub size: Option<u64>,
    pub modified: i64,
}

#[derive(Deserialize)]
pub struct Problem {
    pub path: Shown,
    pub error: String,
}

/// A list that the engine cuts unless it is asked for all.
#[derive(Deserialize)]
pub struct Problems {
    pub first: Vec<Problem>,
}

/// The engine's reply to `status`.
#[derive(Deserialize)]
pub struct Status {
    pub state: String,
    pub pending: usize,
    pub events: u64,
    pub lost: u64,
    pub entries: usize,
    #[serde(rename = "unwatched_folders")]
    pub unwatched: Problems,
}
