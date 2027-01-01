//! The two ways to an engine, and one question at a time over either.
//!
//! - **An engine that this window started:** `kojast watch --root DIR --serve` as a child,
//!   asked over its input and answered over its output, a line each. It serves others too
//!   and goes on without its window; `started.rs` has the record by which a later window
//!   knows it. With `--connect own`, or with no place for that record, it is started
//!   without `--serve` and ends with the window.
//! - **An engine that was there:** asked through the library, which makes a connection for
//!   each question and checks first that the engine belongs to this user.
//!
//! How the window chooses between them is in [`what_to_do`]. Kojast ends only an engine
//! that it started.

mod own;
mod served;
mod started;
mod stopper;
pub mod talk;

use std::path::{Path, PathBuf};
use std::time::Duration;

use kojast::NotAnswered;
pub use own::Own;
pub use served::Served;
use stopper::Held;
pub use stopper::Stopper;

use crate::args::Connect;
use crate::engine::answers::{self, Report, Said};
use crate::format;
use crate::platform::process::Process;
use crate::process::{Probe, Usage};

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
    /// Kojast's own, and this window started it.
    Own {
        /// The program that runs.
        program: PathBuf,
        /// The number of its process.
        process: u32,
        /// It serves, and goes on without the window.
        stays: bool,
    },
    /// Kojast's own: an earlier window started it.
    Earlier {
        /// The number of its process.
        process: u32,
    },
    /// Somebody else's: Kojast never ends it.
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

    /// What the engine's process uses, if it is Kojast's own and the system says.
    pub fn usage(&self) -> Option<Usage> {
        match self {
            // Dropped: why the system does not say. Then it is shown as unknown.
            Link::Own(own) => own.probe.as_ref()?.usage().ok(),
            Link::Served(served) => served.probe.as_ref()?.usage().ok(),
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

/// Where engines are found and noted.
#[derive(Clone, Debug)]
pub struct Places {
    /// The folder in which the engines of this user can be found, or why there is none.
    pub service: Result<PathBuf, String>,
    /// The record of those that Kojast started. Without one, the engine that a window
    /// starts ends with it: nobody could know it later as Kojast's own.
    pub record: Option<PathBuf>,
}

/// What a look for an engine that serves the folder has found.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Found {
    /// One that answers.
    Answers,
    /// One of another protocol, and the words that name both versions.
    OfAnother(String),
    /// One that cannot be asked, and why.
    Silent(String),
    /// None, in words.
    None(String),
}

/// What is done then.
#[derive(Debug, PartialEq, Eq)]
enum Then {
    /// The engine that was found is asked.
    Use,
    /// One is started.
    Start {
        /// The one that is there is Kojast's own, and is ended first.
        ends_other: bool,
        /// It serves, and goes on without the window.
        stays: bool,
        /// What the panel says of it.
        note: Option<String>,
    },
    /// No engine, and why.
    Refuse(String),
}

/// What is done with what was `found`, if the window may use an engine that serves.
/// `is_ours`: Kojast started the one that is there.
fn what_to_do(found: Found, is_ours: bool, connect: Connect) -> Then {
    let starts = |ends_other, stays, note| Then::Start {
        ends_other,
        stays,
        note,
    };
    match (found, is_ours) {
        (Found::Answers, _) => Then::Use,
        (Found::OfAnother(why) | Found::Silent(why) | Found::None(why), _)
            if connect == Connect::Running =>
        {
            Then::Refuse(why)
        }
        (Found::OfAnother(why) | Found::Silent(why), true) => {
            let note = format!("{why} An earlier window of Kojast had started it: it was ended.");
            starts(true, true, Some(note))
        }
        (Found::None(_), is_ours) => starts(is_ours, true, None),
        (Found::OfAnother(why), false) => Then::Refuse(format!(
            "{why} Kojast did not start it and does not end it: end it where it was started, \
             with Ctrl+C there, and start again."
        )),
        // A second one cannot serve the folder beside it.
        (Found::Silent(why), false) => {
            let note = format!("{why} So this window started one that ends with it.");
            starts(false, false, Some(note))
        }
    }
}

/// Finds or starts the engine for `start`. The error is for a person.
///
/// With [`Connect::Auto`] an engine that already serves the root is used, since a second
/// one would hold the whole index a second time; if none does, one is started that stays.
/// `stopper` is given the engine if it is Kojast's own.
pub fn connect(start: &Start, places: &Places, stopper: &Stopper) -> Result<Connected, String> {
    stopper.let_go();
    let root = &start.root;
    if let Err(e) = std::fs::read_dir(root) {
        return Err(format!(
            "{} is not a folder that can be searched: {e}",
            format::quoted(root)
        ));
    }
    if start.connect == Connect::Own {
        return start_one(start, places, stopper, false, None);
    }
    let ours = places.record.as_ref();
    let ours = ours.and_then(|record| started::living(record, root));
    let (found, served) = look(root, places);
    match (what_to_do(found, ours.is_some(), start.connect), served) {
        (Then::Use, Some(served)) => Ok(use_one(served, ours, stopper)),
        // Not so: what answers was found.
        (Then::Use, None) => Err("the engine was there and is not".into()),
        (Then::Refuse(why), _) => Err(why),
        (
            Then::Start {
                ends_other,
                stays,
                note,
            },
            _,
        ) => {
            if let (true, Some(process)) = (ends_other, ours) {
                stopper.hold(Held::Earlier(process), true);
                stopper.stop();
                stopper.let_go();
            }
            let stays = stays && places.record.is_some();
            start_one(start, places, stopper, stays, note)
        }
    }
}

/// An engine that answers, as the window uses it. `ours` is its process, if Kojast started
/// it: then it can be ended.
fn use_one(mut found: Connected, ours: Option<Process>, stopper: &Stopper) -> Connected {
    if let Some(process) = ours {
        found.engine.whose = Whose::Earlier {
            process: process.id,
        };
        if let Link::Served(served) = &mut found.link {
            // Dropped: why it cannot be asked. Then its memory is said to be unknown.
            served.probe = Probe::by(process.id).ok();
        }
        stopper.hold(Held::Earlier(process), true);
    }
    found
}

/// Starts an engine. One that stays is noted in the record.
fn start_one(
    start: &Start,
    places: &Places,
    stopper: &Stopper,
    stays: bool,
    mut note: Option<String>,
) -> Result<Connected, String> {
    let (mut own, process) = Own::start(&start.program, &start.root, stopper, stays)?;
    let hello = match own.greet(&start.program) {
        Ok(hello) => hello,
        Err(why) => {
            stopper.stop();
            drop(own);
            // Another may have taken the folder in this moment: then that one is asked.
            return match look(&start.root, places).1 {
                Some(served) if stays => Ok(use_one(served, None, stopper)),
                _ => Err(why),
            };
        }
    };
    if let (true, Some(record)) = (stays, &places.record) {
        let version = hello.version.clone();
        let noted = started::note(record, &start.root, process, version, hello.protocol);
        if let Err(e) = noted {
            note = Some(format!(
                "The engine could not be noted as Kojast's own ({e}): a later window will not \
                 end it."
            ));
        }
    }
    Ok(Connected {
        link: Link::Own(own),
        engine: Engine {
            root: hello.watching.0,
            whose: Whose::Own {
                program: start.program.clone(),
                process,
                stays,
            },
            note,
            version: hello.version,
            protocol: Some(hello.protocol),
        },
    })
}

/// What the library says of an engine whose protocol is not this program's
/// (`Version::refused` in `ask.rs` of `kojast`): it has no kind of its own for it.
const OF_ANOTHER: &str = " of the protocol and ";

/// Looks for an engine that serves `root`, by a question for its status, which names the
/// version of its program and of its protocol.
fn look(root: &Path, places: &Places) -> (Found, Option<Connected>) {
    let folder = match &places.service {
        Ok(folder) => folder.clone(),
        Err(why) => return (Found::Silent(why.clone()), None),
    };
    let served = Served {
        folder,
        root: root.to_path_buf(),
        probe: None,
    };
    let quoted = format::quoted(root);
    let none = |found| (found, None);
    let answer = match served.ask("status", TO_FIND) {
        Ok(answer) => answer,
        Err(Lost::Ended(_)) => {
            return none(Found::None(format!(
                "No engine serves {quoted}. Start one with: kojast watch --root DIR --serve"
            )));
        }
        Err(Lost::NotNow(why)) if why.contains(OF_ANOTHER) => {
            return none(Found::OfAnother(format!(
                "An engine of another version serves {quoted}: {why}."
            )));
        }
        Err(Lost::NotNow(why)) => {
            return none(Found::Silent(format!(
                "An engine serves {quoted} and could not be asked: {why}."
            )));
        }
    };
    // It answers, which is what was asked; what it says is read when it is asked next.
    let report = match answers::read::<Report>(&answer) {
        Ok(Said::Answer(report)) => Some(report),
        Ok(Said::Refused(_)) | Err(_) => None,
    };
    let engine = Engine {
        root: std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()),
        whose: Whose::Served,
        note: None,
        protocol: report.as_ref().and_then(|report| report.protocol),
        version: report.and_then(|report| report.version),
    };
    let link = Link::Served(served);
    (Found::Answers, Some(Connected { link, engine }))
}

/// The folders that engines of this user serve now.
pub fn served_roots(places: &Places) -> Vec<PathBuf> {
    let Ok(folder) = &places.service else {
        return Vec::new();
    };
    // Of a folder that no engine serves, the one the engines are noted in, the library
    // says which others are served.
    match kojast::ask(folder, Some(folder), "status", TO_FIND).answer {
        Err(NotAnswered::NoEngine { served, .. } | NotAnswered::WhichRoot(served)) => served,
        Ok(_) | Err(NotAnswered::Failed(_)) => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
