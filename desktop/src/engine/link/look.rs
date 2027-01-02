//! The look for an engine that serves a folder, and for whose it is.

use std::path::{Path, PathBuf};
use std::time::Instant;

use kojast::{Client, Why};

use super::own::LOOK_AGAIN;
use super::served::Served;
use super::{Engine, Found, PATIENCE, Places, TO_FIND, Whose, started};
use crate::format;
use crate::platform::process::Process;

/// Looks for an engine that serves `root`, and for those of Kojast's own: of one that answers
/// its process, if the record has it; else every one that was started for the folder and runs.
/// One of these may be on its way in another window, so it is waited for a while. So is an
/// answer: the system takes the place of an engine that was just ended away a moment later, and
/// until then it seems to be there and does not answer.
pub(super) fn look_for(
    root: &Path,
    folder: &Path,
    places: &Places,
) -> (Found, Option<(Served, Engine)>, Vec<Process>) {
    let until = Instant::now() + TO_FIND;
    loop {
        let (found, served, number) = look(root, folder);
        let record = places.record.as_deref();
        let noted = || record.map_or(Vec::new(), |record| started::living(record, root));
        let mut ours = noted();
        if found == Found::Answers {
            let is_it = |one: &Process| Some(one.id) == number;
            if let (Some(record), false) = (record, ours.iter().any(is_it)) {
                // It can answer before it is noted. The window that started it holds the record
                // from before its start until then, so after that window it is in it.
                // Dropped: the error. Then what is noted now counts.
                drop(started::hold(record));
                ours = noted();
            }
            ours.retain(is_it);
        }
        let may_come = match found {
            Found::None(_) => !ours.is_empty(),
            Found::Silent(_) => true,
            Found::Answers | Found::OfAnother(_) => false,
        };
        if !may_come || Instant::now() >= until {
            return (found, served, ours);
        }
        std::thread::sleep(LOOK_AGAIN);
    }
}

/// What the library says of an engine whose protocol is not this program's
/// (`Version::refused` in `client/reach.rs` of `kojast`): it has no kind of its own for it.
pub(super) const OF_ANOTHER: &str = " of the protocol and ";

/// Looks for an engine that serves `root`, by a question for its status: its first line names
/// the version of its program and of its protocol, and the answer the number of its process,
/// which is the last of the three.
fn look(root: &Path, folder: &Path) -> (Found, Option<(Served, Engine)>, Option<u32>) {
    let quoted = format::quoted(root);
    let mut number = None;
    let hello = match Client::new(folder, TO_FIND).root(root).status(1) {
        Ok(said) => {
            // Dropped: why it cannot be read. Then nobody knows whose it is.
            number = said.read().ok().and_then(|report| report.process());
            Some(said.engine().clone())
        }
        Err(unanswered) => {
            let found = match unanswered.why() {
                // It answers, which is what was asked.
                Why::Refused(_) => None,
                Why::NoEngine { .. } => Some(Found::None(format!(
                    "No engine serves {quoted}. Start one with: kojast watch --root DIR --serve"
                ))),
                why if why.to_string().contains(OF_ANOTHER) => Some(Found::OfAnother(format!(
                    "An engine of another version serves {quoted}: {why}."
                ))),
                why => Some(Found::Silent(format!(
                    "An engine serves {quoted} and could not be asked: {why}."
                ))),
            };
            if let Some(found) = found {
                return (found, None, None);
            }
            None
        }
    };
    let engine = Engine {
        root: std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()),
        whose: Whose::Served,
        note: None,
        protocol: hello.as_ref().map(|hello| hello.protocol()),
        version: hello.and_then(|hello| Some(hello.version()?.to_string())),
    };
    let served = Served::new(folder, root, PATIENCE);
    (Found::Answers, Some((served, engine)), number)
}

/// The folders that engines of this user serve now.
pub fn served_roots(places: &Places) -> Vec<PathBuf> {
    let Ok(folder) = &places.service else {
        return Vec::new();
    };
    // Of a folder that no engine serves, the one the engines are noted in, the library
    // says which others are served.
    let asked = Client::new(folder, TO_FIND).root(folder).status(1);
    match asked.as_ref().map_err(|unanswered| unanswered.why()) {
        Err(Why::NoEngine { served, .. } | Why::WhichRoot(served)) => served.clone(),
        Ok(_) | Err(_) => Vec::new(),
    }
}
