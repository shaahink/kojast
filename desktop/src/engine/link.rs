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

mod own;
mod served;
pub mod talk;

use std::path::{Path, PathBuf};
use std::time::Duration;

pub use own::{Own, Stopper};
pub use served::Served;

use crate::args::Connect;
use crate::engine::answers::{self, Report, Said};
use crate::format;
use crate::process::Usage;

/// How long the window waits for the answer of an engine that serves. The engine gives a
/// client 5 seconds to ask, and gives a search up when 5 seconds have passed before the
/// first byte of its answer, its wait for other large answers included. Then it sends the
/// rows as it makes them, and in all waits 10 seconds for a client that is not reading
/// (`SEARCH_PATIENCE` in `questions.rs` and `Bounds` in `serve.rs` of `kojast`). The making
/// of the rows has no bound of the engine's, so this one is the window's own: what takes
/// longer is said to have gone without an answer, and can be asked again. An answer
/// without the end of its line is none, and the library says so.
const PATIENCE: Duration = Duration::from_secs(20);

/// The engine's program where no option names it: beside this program, else on the PATH.
pub fn beside_this_program() -> PathBuf {
    let name = format!("kojast{}", std::env::consts::EXE_SUFFIX);
    // Dropped: why this program's own path is not known. Then the PATH is searched.
    let beside = std::env::current_exe().ok();
    let beside = beside.and_then(|program| Some(program.parent()?.join(&name)));
    beside.filter(|path| path.is_file()).unwrap_or(name.into())
}

/// How long the first look for an engine that serves may take.
const TO_FIND: Duration = Duration::from_secs(3);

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
