//! The way to an engine, and one question at a time over it. Every engine is asked through
//! the library's typed client, whoever started it (`served.rs`):
//!
//! - **An engine that this window started:** `kojast watch --root DIR --serve` as a child
//!   (`own.rs`). It serves others too and goes on without its window; `started.rs` has the
//!   record by which another window knows it. With `--connect own`, or with no place for that
//!   record, the window ends it when it closes.
//! - **An engine that was there.**
//!
//! How the window chooses between them is in [`what_to_do`]. Kojast ends only an engine
//! that it started. Whose an engine is, is told by the number of its process, which it names
//! itself: it is Kojast's own if the record has a living process with that number.

mod look;
mod own;
mod served;
mod started;
mod stopper;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use kojast::{Client, Question, Reply, Report};
use look::look_for;
pub use look::served_roots;
use own::Own;
pub use served::Served;
use stopper::Held;
pub use stopper::{Stopper, end_left};

use crate::args::Connect;
use crate::engine::Refusal;
use crate::format;
use crate::platform::process::Process;
use crate::process::{Probe, Usage};

/// How long the window waits for the answer of an engine. The engine gives a
/// client 5 seconds to ask, and gives a search up when 5 seconds have passed before the
/// first byte of its answer, its wait for other large answers included. Then it sends the
/// rows as it makes them, and in all waits 10 seconds for a client that is not reading
/// (`SEARCH_PATIENCE` in `questions.rs` and `Bounds` in `serve.rs` of `kojast`). The making
/// of the rows has no bound of the engine's, so this one is the window's own: what takes
/// longer is said to have gone without an answer, and can be asked again. An answer
/// without the end of its line is none, and the library says so.
const PATIENCE: Duration = Duration::from_secs(20);

/// How long an engine that was started gets until it answers: from the window that started
/// it, and from every other one that finds it in the record.
pub const TO_SERVE: Duration = Duration::from_secs(20);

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
    /// The engine gave an error in place of an answer.
    Refused(Refusal),
}

/// What to connect to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// The folder to search.
    pub root: PathBuf,
    /// The engine's program, for an engine of the window's own.
    pub program: PathBuf,
    /// Which of the two engines.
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
        /// It goes on without the window.
        stays: bool,
    },
    /// Kojast's own: another window started it, which may have ended.
    Earlier {
        /// The number of its process.
        process: u32,
    },
    /// Somebody else's: Kojast never ends it.
    Served,
}

/// An answer, read.
pub struct Answer<T> {
    /// What it holds.
    pub holds: T,
    /// How long its line was, in bytes.
    pub bytes: usize,
    /// When all of it was there, before it was read.
    pub came: Instant,
}

/// Who asks an engine, and waits for each answer until a deadline of its own.
pub trait Asks {
    /// Asks for a list.
    fn search(&mut self, question: &Question) -> Result<Answer<Reply>, Lost>;

    /// Asks how the index stands, with so many paths of each list of problems; 0 for all.
    fn status(&mut self, problems: usize) -> Result<Answer<Report>, Lost>;

    /// What the engine's process uses, if it is Kojast's own and the system says.
    fn usage(&self) -> Option<Usage>;
}

/// A way to an engine.
pub type Link = Box<dyn Asks + Send>;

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
    /// [`TO_SERVE`], or less for a test.
    pub to_serve: Duration,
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
        /// What the panel says of it.
        note: Option<String>,
    },
    /// No engine, and why.
    Refuse(String),
}

/// Why there is no engine beside one that serves the folder and that the window may not use.
const TAKEN: &str = "An engine already serves this folder, and Kojast has no note that it \
    started it: this window neither uses it nor ends it, and no second one can serve the folder. \
    End it where it was started, with Ctrl+C there or by closing the window that it belongs to, \
    and start again; or start with --connect auto, which uses it.";

/// What is done with what was `found`. `is_ours`: Kojast started the one that is there. To
/// have an engine of its own, a window uses one that is Kojast's own as well: to end it could
/// take it from a window that uses it.
fn what_to_do(found: Found, is_ours: bool, connect: Connect) -> Then {
    let starts = |ends_other, note| Then::Start { ends_other, note };
    match (found, is_ours) {
        (Found::Answers, false) if connect == Connect::Own => Then::Refuse(TAKEN.into()),
        (Found::Answers, _) => Then::Use,
        (Found::OfAnother(why) | Found::Silent(why) | Found::None(why), _)
            if connect == Connect::Running =>
        {
            Then::Refuse(why)
        }
        (Found::OfAnother(why) | Found::Silent(why), true) => {
            let note = format!("{why} An earlier window of Kojast had started it: it was ended.");
            starts(true, Some(note))
        }
        (Found::None(_), _) => starts(false, None),
        // A second one cannot serve the folder beside it.
        (Found::OfAnother(why) | Found::Silent(why), false) => Then::Refuse(format!(
            "{why} Kojast did not start it and does not end it: end it where it was started, \
             with Ctrl+C there, and start again."
        )),
    }
}

/// Finds or starts the engine for `start`. The error is for a person.
///
/// An engine that already serves the root is used, since a second one cannot serve it: any
/// with [`Connect::Auto`], and with [`Connect::Own`] one of Kojast's own. If none does, one is
/// started, which with [`Connect::Auto`] stays.
/// `stopper` is given the engine if it is Kojast's own, and was told that a look begins
/// ([`Stopper::begin`]). `waits` is told whether
/// what is waited for is an engine on its way in another window.
pub fn connect(
    start: &Start,
    places: &Places,
    stopper: &Stopper,
    waits: &dyn Fn(bool),
) -> Result<Connected, String> {
    stopper.let_go();
    let root = &start.root;
    if let Err(e) = std::fs::read_dir(root) {
        return Err(format!(
            "{} is not a folder that can be searched: {e}",
            format::quoted(root)
        ));
    }
    let folder = places.service.as_ref();
    let folder = folder.map_err(|why| {
        format!("An engine is asked through a folder of your own, and there is none: {why}.")
    })?;
    let (found, served, ours) = look_for(start, folder, places, stopper, waits)?;
    match (what_to_do(found, !ours.is_empty(), start.connect), served) {
        (Then::Use, Some(served)) => Ok(use_one(served, ours, stopper)),
        // Not so: what answers was found.
        (Then::Use, None) => Err("the engine was there and is not".into()),
        (Then::Refuse(why), _) => Err(why),
        (Then::Start { ends_other, note }, _) => {
            stopper.end_each(ours.into_iter().filter(|_| ends_other));
            start_one(start, folder, places, stopper, waits, note)
        }
    }
}

/// An engine that answers, as the window uses it. `ours` has its process, if Kojast started
/// it: then it can be ended.
fn use_one(
    (mut served, mut engine): (Served, Engine),
    ours: Vec<Process>,
    stopper: &Stopper,
) -> Connected {
    if let Some(process) = ours.into_iter().next() {
        engine.whose = Whose::Earlier {
            process: process.id,
        };
        // Dropped: why it cannot be asked. Then its memory is said to be unknown.
        served.probe = Probe::by(process.id).ok();
        stopper.hold(Held::Earlier(process), true);
    }
    Connected {
        link: Box::new(served),
        engine,
    }
}

/// Starts an engine, and notes it in the record if there is one: at once, since the window can
/// be ended from outside before it answers, and again with its version. It stays unless the
/// window is to have one of its own, or nobody could know it later.
fn start_one(
    start: &Start,
    folder: &Path,
    places: &Places,
    stopper: &Stopper,
    waits: &dyn Fn(bool),
    mut note: Option<String>,
) -> Result<Connected, String> {
    waits(false);
    let (root, program) = (&start.root, &start.program);
    let stays = start.connect != Connect::Own && places.record.is_some();
    let record = places.record.as_deref();
    // Dropped, here and for the note: the error. It is noted again below, and said if that
    // fails too. Held from before the start, so that whoever finds the engine finds its note.
    let held = record.and_then(|record| started::hold(record).ok());
    let (own, process, probe) = Own::start(program, root, stopper, stays)?;
    drop(held.map(|held| held.note(root, process, None, kojast::PROTOCOL)));
    let client = Client::new(folder, TO_FIND).root(root);
    let said = match own.answers(&client, process, places.to_serve) {
        Ok(said) => said,
        Err(why) => {
            stopper.let_go();
            drop(own);
            // Dropped: the error. An entry of an engine that has ended names none.
            drop(record.map(|record| started::hold(record)?.forget_ended()));
            // Another may have taken the folder in this moment: then that one is asked, if
            // somebody can know whose it is.
            let (found, served, ours) = look_for(start, folder, places, stopper, waits)?;
            return match (what_to_do(found, !ours.is_empty(), start.connect), served) {
                (Then::Use, Some(served)) if record.is_some() => Ok(use_one(served, ours, stopper)),
                (_, Some(_)) => Err(TAKEN.into()),
                (_, None) => Err(why),
            };
        }
    };
    let hello = said.engine();
    let version = hello.version().map(String::from);
    let noted = record.map_or(Ok(()), |record| {
        started::note(record, root, process, version.clone(), hello.protocol())
    });
    if let Err(e) = noted {
        note = Some(format!(
            "The engine could not be noted as Kojast's own ({e}): a later window will not end it."
        ));
    }
    // By the root on the disk a question finds the engine without asking the disk.
    let mut served = Served::new(folder, hello.resolved(), PATIENCE);
    (served.probe, served.own) = (probe, Some(own));
    Ok(Connected {
        link: Box::new(served),
        engine: Engine {
            root: hello.watching().to_path_buf(),
            whose: Whose::Own {
                program: program.clone(),
                process,
                stays,
            },
            note,
            version,
            protocol: Some(hello.protocol()),
        },
    })
}

#[cfg(test)]
mod tests;
