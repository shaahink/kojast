//! What is open on the screen: the panel, the help, the note, and what Escape closes.

use std::time::{Duration, Instant};

use super::search;
use crate::engine::{PROBLEMS_NAMED, Wish};
use crate::format::Steady;
use crate::message::Effect;
use crate::model::{Engine, NOTE_STAYS, Results, Screen, Search};
use crate::pace::Attention;

/// How much of the window is seen: the engine's thread is told when that changes.
pub fn attention(open: &mut Screen, seen: Attention) -> Vec<Effect> {
    if seen == open.attention {
        return Vec::new();
    }
    open.attention = seen;
    vec![Effect::Ask(Wish::Attention(seen))]
}

/// The name's new share of the width that name and folder have together.
pub fn name_share(open: &mut Screen, share: f32) -> Vec<Effect> {
    open.name_share = share;
    Vec::new()
}

/// Escape closes the help; with no help open it empties the search box; with that empty
/// it closes the panel.
pub fn escape(
    sought: &mut Search,
    shown: &mut Results,
    engine: &mut Engine,
    open: &mut Screen,
    now: Instant,
) -> Vec<Effect> {
    if open.is_help_open {
        open.is_help_open = false;
        Vec::new()
    } else if !sought.text.is_empty() {
        search::text_changed(sought, shown, String::new(), now)
    } else if open.is_panel_open {
        panel_toggled(engine, open)
    } else {
        Vec::new()
    }
}

/// Opens or closes the panel about the index. While it is open the status names more of
/// the problems.
pub fn panel_toggled(engine: &mut Engine, open: &mut Screen) -> Vec<Effect> {
    open.is_panel_open = !open.is_panel_open;
    engine.names_all_problems = false;
    let most = if open.is_panel_open {
        PROBLEMS_NAMED
    } else {
        1
    };
    vec![Effect::Ask(Wish::Problems(most))]
}

/// Opens or closes the page of help.
pub fn help_toggled(open: &mut Screen) -> Vec<Effect> {
    open.is_help_open = !open.is_help_open;
    Vec::new()
}

/// The page of help was closed.
pub fn help_closed(open: &mut Screen) -> Vec<Effect> {
    open.is_help_open = false;
    Vec::new()
}

/// Every path of the engine's problems is wished for. Every status then carries every
/// path, so it is asked for only by a click.
pub fn all_problems_wished(engine: &mut Engine) -> Vec<Effect> {
    engine.names_all_problems = true;
    vec![Effect::Ask(Wish::Problems(0))]
}

/// Says something in the bar at the bottom, for a while.
pub fn said(open: &mut Screen, text: String, now: Instant) -> Vec<Effect> {
    open.note = Some((text, now));
    vec![Effect::RedrawAfter(NOTE_STAYS + Duration::from_millis(50))]
}

/// Something is selected in the search box, or no longer.
pub fn box_selects(open: &mut Screen, selects: bool) -> Vec<Effect> {
    open.box_selects = selects;
    Vec::new()
}

/// From here on what differs from run to run is drawn as a fixed word.
pub fn steady(open: &mut Screen) -> Vec<Effect> {
    open.steady = Steady(true);
    Vec::new()
}
