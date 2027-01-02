//! The sentences of the window that count something or say how far something holds: what
//! a list shows of what matches, in which order and by whom, what a state means, and why
//! an index is partial. Text out of numbers; no input or output.

use kojast::{Code, Reason, State, Status, Trust, View};

use crate::args::Connect;
use crate::engine::link::Whose;
use crate::engine::{Asked, Refusal};
use crate::format::{count, plain};
use crate::listing::Order;
use crate::model::{Engine, Phase, Search};
use crate::query::MOST_ROWS;

/// Whether the list on the screen can grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum More {
    /// Every match is held.
    AllHeld,
    /// More rows are asked for when the end of the list comes into view.
    AsScrolled,
    /// They are not asked for: the engine refused the search after these rows, or the next
    /// of them, or did not answer.
    Still,
    /// The window holds as many as it ever does.
    WindowFull,
    /// The engine does not send more at once.
    EngineRefuses,
}

/// What is on the screen of one answer.
#[derive(Clone, Copy, Debug)]
pub struct Shown<'a> {
    /// The text that was searched for.
    pub text: &'a str,
    /// How many match and are not hidden.
    pub total: u64,
    /// How many rows the window holds.
    pub held: usize,
    /// How many more match and are hidden by the view.
    pub hidden: u64,
    /// The order the rows are in.
    pub order: Order,
    /// The order that was chosen.
    pub chosen: Order,
    /// Whether the list can grow.
    pub more: More,
}

/// How many match, how many of them are in the list, and how many the view hides.
pub fn counts(shown: &Shown) -> String {
    let lists_all = shown.text.trim().is_empty();
    let mut text = match (shown.total, lists_all) {
        (0, true) => "No entries".to_string(),
        (0, false) => "No name matches".to_string(),
        (1, true) => "1 entry".to_string(),
        (1, false) => "1 name matches".to_string(),
        (total, true) => format!("{} entries", count(total)),
        (total, false) => format!("{} names match", count(total)),
    };
    if (shown.held as u64) < shown.total {
        text += &format!(" · the first {} are loaded", count(shown.held as u64));
        text += match shown.more {
            More::AllHeld => "",
            More::AsScrolled => ", more as you scroll",
            More::Still => ", and scrolling brings no more",
            More::WindowFull => ", and this window loads no more: narrow the search",
            More::EngineRefuses => ", and the engine sends no more at once",
        };
    }
    if shown.hidden > 0 {
        let hidden = count(shown.hidden);
        text += &match (shown.total, shown.hidden) {
            (0, 1) => " · 1 is hidden by the tidy view".to_string(),
            (0, _) => format!(" · {hidden} are hidden by the tidy view"),
            (_, 1) => " · 1 more is hidden by the tidy view".to_string(),
            (_, _) => format!(" · {hidden} more are hidden by the tidy view"),
        };
    }
    text
}

/// The order of the rows, and who gave it to them: the engine, or the window over every
/// match.
pub fn order(shown: &Shown) -> String {
    let says = shown.order.says();
    match shown.order.of_engine() {
        Some(_) => says.to_string(),
        None => format!(
            "{says}, arranged by this window over all {}",
            count(shown.total)
        ),
    }
}

/// Why the rows are not in the order that was chosen, if they are not.
pub fn not_arranged(shown: &Shown) -> Option<String> {
    (shown.order != shown.chosen).then(|| {
        format!(
            "Not {}: {} match, and this window arranges at most {} by itself. The engine \
             orders by path and by size only, so the list is {}.",
            shown.chosen.says(),
            count(shown.total),
            count(MOST_ROWS as u64),
            shown.order.says()
        )
    })
}

/// Whose rows a list holds while the engine has refused what is in the search box: those
/// of the text before it, which stay until an answer takes their place.
pub fn earlier(text: &str) -> String {
    match text.trim() {
        "" => "Rows of the empty search box, from before".to_string(),
        text => format!("Rows of the earlier text \"{}\"", plain(text)),
    }
}

/// The same of rows that `asked` asked for, by what of it is earlier: the text, or only the
/// view or the order. `None` if the search box and what is chosen ask for the same.
pub fn whose(asked: &Asked, sought: &Search) -> Option<String> {
    if asked.text != sought.text {
        return Some(earlier(&asked.text));
    }
    let view = match asked.view {
        View::Tidy => "Tidy",
        _ => "All",
    };
    match (asked.view == sought.view, asked.order == sought.order) {
        (true, true) => None,
        (true, false) => Some("Rows in the earlier order".into()),
        (false, true) => Some(format!("Rows of the earlier view, {view}")),
        (false, false) => Some(format!("Rows of the earlier view, {view}, and order")),
    }
}

/// What the hover of a refusal says of the rows below it: whether they are of the search that
/// was refused, from before, or of another.
pub fn rows_below(is_same: bool) -> &'static str {
    match is_same {
        true => "The rows below are of this search, as it was answered earlier.",
        false => {
            "The rows below are still those of the search before it. No more of them are \
             loaded, and they are not renewed when files change."
        }
    }
}

/// The engine's refusal of the search for `text`, in one line: its own words, and what the
/// window knows of their kind from the engine's code. `asked` is how many times the
/// question was asked.
pub fn refused(text: &str, refusal: &Refusal, asked: usize) -> String {
    let (text, why) = (plain(text), plain(&refusal.why));
    match refusal.code {
        Some(Code::Busy) => format!(
            "The engine was busy with other large answers and did not answer \"{text}\", \
             asked {asked} times: {why}."
        ),
        Some(Code::TooLarge) => format!(
            "The engine did not answer \"{text}\": {why}. The answer would have been larger \
             than an engine sends at once; a longer text matches fewer names."
        ),
        _ => format!("The engine did not answer \"{text}\": {why}."),
    }
}

/// A state in a word or two, and what it means for an answer.
pub fn state(state: State) -> (&'static str, &'static str) {
    match state {
        State::Scanning => (
            "First scan",
            "The engine is reading the folders for the first time: not everything is in \
             the index yet, and an answer can miss what it has not reached.",
        ),
        State::Behind => (
            "Catching up",
            "Changes on the disk, or folders to be listed again, wait to be applied: an \
             answer can be older than the disk.",
        ),
        State::Degraded => (
            "Degraded",
            "Some folders cannot be watched, so changes in them are not seen. Nothing else \
             waits.",
        ),
        State::Live => (
            "Live",
            "Every change the system has reported is in the index, and nothing waits.",
        ),
        State::Saved => (
            "Saved",
            "The index was loaded from a file and is followed by nobody: it is as the disk \
             was when the file was made.",
        ),
        _ => (
            "Unknown",
            "This window does not know this state; the engine is newer than it.",
        ),
    }
}

/// Whether anything may be missing, in a word.
pub fn status(status: Status) -> &'static str {
    match status {
        Status::Complete => "complete",
        _ => "partial",
    }
}

/// One of the engine's reasons for `partial`, as a sentence with its count.
pub fn reason<T>(reason: Reason, trust: &Trust<T>) -> String {
    let some = |number: usize, one: &str, many: &str| match number {
        1 => format!("1 {one}"),
        number => format!("{} {many}", count(number as u64)),
    };
    let waiting = || match trust.pending {
        Some(1) => "1 folder or batch of events waits".to_string(),
        Some(pending) => format!(
            "{} folders and batches of events wait",
            count(pending as u64)
        ),
        None => "nothing is known of what waits".to_string(),
    };
    let unwatched = trust.unwatched_folders.as_ref();
    let unwatched = unwatched.map_or(0, |list| list.count);
    match reason {
        Reason::Scanning => format!(
            "The first scan is not over, so names are still missing: {}.",
            waiting()
        ),
        Reason::Behind => format!("The index is behind the disk: {}.", waiting()),
        Reason::Degraded => format!(
            "{} cannot be watched; changes in them are not seen.",
            some(unwatched, "folder", "folders")
        ),
        Reason::Denied => format!(
            "{} may not be listed; what is in them is not in the index.",
            some(trust.refused_folders.count, "folder", "folders")
        ),
        Reason::Failed => format!(
            "{} could not be read.",
            some(trust.failed_entries.count, "entry", "entries")
        ),
        other => format!("{other:?} (a reason this window does not know)."),
    }
}

#[cfg(test)]
mod tests;

/// The state of the index in a few words, as its last status said it: `engine` has one.
pub fn index(engine: &Engine) -> Option<String> {
    let report = &engine.seen.as_ref()?.report;
    let trust = report.trust();
    let mut said = vec![state(trust.state).0.to_string()];
    said.push(status(trust.status).into());
    said.push(format!("{} entries", count(report.entries() as u64)));
    if let (State::Scanning, Some(rate)) = (trust.state, engine.health.rate) {
        said.push(format!("{} a second", count(rate)));
    }
    if let Some(pending) = trust.pending.filter(|pending| *pending > 0) {
        said.push(format!("{} waiting", count(pending as u64)));
    }
    if report.lost() > 0 {
        said.push(format!("{} losses of events", count(report.lost())));
    }
    Some(said.join(" · "))
}

/// Of a window that was to start an engine of its own and uses one that was there: the line
/// for it, and what else there is to know. `None` for every other.
pub fn not_started_here(sought: &Search, engine: &Engine) -> Option<[&'static str; 2]> {
    let wants_own = sought.started.as_ref()?.connect == Connect::Own;
    let is_earlier = matches!(engine.which.as_ref()?.whose, Whose::Earlier { .. });
    (wants_own && is_earlier).then_some([
        "This window did not start its engine: it uses one that Kojast had already started.",
        "So the folder was not scanned anew for this window, and the engine can be of another \
         build than the one this window would start. It goes on when this window closes; Quit \
         ends it, also for another window that uses it. For a new one, use \"Start the engine \
         again\" in the index panel, or start kojast-desktop --quit first.",
    ])
}

/// The line of the icon beside the clock: the state of the index, and whether Quit would
/// leave the engine.
pub fn in_a_line(engine: &Engine) -> String {
    let state = match (&engine.phase, index(engine)) {
        (Phase::Asking, _) => "No folder yet".into(),
        (Phase::Ended(_), _) if engine.restarts.due.is_some() => {
            "The engine ended and is started again".into()
        }
        (Phase::Ended(_), _) => "No engine".into(),
        (Phase::Running, Some(index)) => index,
        (Phase::Connecting | Phase::Running, _) => "Waiting for the engine".into(),
    };
    let whose = engine.which.as_ref().map(|engine| &engine.whose);
    match whose {
        Some(Whose::Served) => format!("Kojast: {state} · Quit leaves this engine running"),
        _ => format!("Kojast: {state}"),
    }
}
