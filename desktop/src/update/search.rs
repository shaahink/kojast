//! What is typed and chosen, and the wishes for an engine and for a list that follow.

use std::time::Instant;

use kojast::View;

use crate::engine::link::Start;
use crate::engine::{Asked, Wish};
use crate::listing::By;
use crate::message::Effect;
use crate::model::{Engine, Health, Last, Phase, Restarts, Results, Screen, Search};

/// Wishes for the list of what is typed and chosen now, if an engine was wished for. `now`
/// is the beginning of the frame that read the key.
pub fn ask(sought: &Search, shown: &mut Results, now: Instant) -> Vec<Effect> {
    if sought.started.is_none() {
        return Vec::new();
    }
    shown.waiting.since = Some(now);
    vec![Effect::Ask(Wish::Search(Asked {
        text: sought.text.clone(),
        view: sought.view,
        order: sought.order,
        at: now,
    }))]
}

/// The search box holds another text.
pub fn text_changed(
    sought: &mut Search,
    shown: &mut Results,
    text: String,
    now: Instant,
) -> Vec<Effect> {
    if text == sought.text {
        return Vec::new();
    }
    sought.text = text;
    ask(sought, shown, now)
}

/// The field for the folder holds another text.
pub fn root_changed(sought: &mut Search, text: String) -> Vec<Effect> {
    sought.root_text = text;
    Vec::new()
}

/// Finds or starts the engine for the folder in its field, and asks it for the list of
/// what is in the search box.
pub fn start(
    sought: &mut Search,
    shown: &mut Results,
    engine: &mut Engine,
    open: &mut Screen,
    now: Instant,
) -> Vec<Effect> {
    let root = sought.root_text.trim();
    if root.is_empty() {
        return Vec::new();
    }
    let start = Start {
        root: sought.whole(root),
        program: sought.program.clone(),
        connect: sought.connect,
    };
    open.message = None;
    engine.restarts = Restarts::default();
    sought.started = Some(start.clone());
    begin(start, sought, shown, engine, now)
}

/// Wishes for the engine, in place of the one there was, and for the list of what is in the
/// search box.
pub fn begin(
    start: Start,
    sought: &Search,
    shown: &mut Results,
    engine: &mut Engine,
    now: Instant,
) -> Vec<Effect> {
    (engine.phase, engine.is_anothers) = (Phase::Connecting, false);
    engine.start += 1;
    (engine.which, engine.seen, engine.no_status) = (None, None, None);
    (shown.list, shown.last) = (None, Last::default());
    engine.health = Health::default();
    // An engine of our own that does not answer is ended first, since the thread may be
    // waiting for it.
    let mut effects = vec![
        Effect::StopEngine,
        Effect::Ask(Wish::Start(engine.start, start)),
    ];
    effects.extend(ask(sought, shown, now));
    effects
}

/// The view was chosen.
pub fn view_chosen(
    sought: &mut Search,
    shown: &mut Results,
    view: View,
    now: Instant,
) -> Vec<Effect> {
    if view == sought.view {
        return Vec::new();
    }
    sought.view = view;
    ask(sought, shown, now)
}

/// The other of the two views.
pub fn view_toggled(sought: &mut Search, shown: &mut Results, now: Instant) -> Vec<Effect> {
    let other = if sought.view == View::Tidy {
        View::All
    } else {
        View::Tidy
    };
    view_chosen(sought, shown, other, now)
}

/// A column was chosen, as a click on its title does: its order, or that order turned if
/// the rows are in it already.
pub fn column_chosen(
    sought: &mut Search,
    shown: &mut Results,
    by: By,
    now: Instant,
) -> Vec<Effect> {
    // What the rows are in counts, not what was chosen before and could not be given.
    let rows_are_in = shown.list.as_ref().map_or(sought.order, |list| list.order);
    let order = rows_are_in.chosen(by);
    if order == sought.order {
        return Vec::new();
    }
    sought.order = order;
    ask(sought, shown, now)
}

/// The list is asked for again.
pub fn again() -> Vec<Effect> {
    vec![Effect::Ask(Wish::Again)]
}
