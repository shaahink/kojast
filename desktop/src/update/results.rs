//! The list on the screen: which row is picked, what is done with a row, when more rows
//! are asked for, and when a list has reached the display.

use std::path::Path;
use std::time::Instant;

use crate::engine::{List, Wish};
use crate::format;
use crate::message::{Act, Effect, Move};
use crate::model::{Results, Screen, Scroll, Search};
use crate::query;

/// How near the end of the loaded rows the view must come for more to be asked for.
const NEAR_THE_END: usize = 40;

/// A frame began. The frame before it drew a list for the first time and has been given
/// to the display since: that is when its rows were on the screen.
pub fn frame_began(shown: &mut Results, now: Instant) -> Vec<Effect> {
    let Some((serial, key_at)) = shown.waiting.drawn.take() else {
        return Vec::new();
    };
    let took = now.saturating_duration_since(key_at);
    shown.figures.shown_after(took);
    vec![Effect::Log(format!(
        "shown\t{serial}\t{}",
        took.as_micros()
    ))]
}

/// A frame was drawn. If it drew a list for the first time, the next frame says so.
pub fn frame_drawn(shown: &mut Results) -> Vec<Effect> {
    let Some(first) = shown.waiting.first_drawn.take() else {
        return Vec::new();
    };
    shown.waiting.drawn = Some(first);
    vec![Effect::Redraw]
}

/// More rows are asked for, whatever is in view: a script does so.
pub fn more_wished() -> Vec<Effect> {
    vec![Effect::Ask(Wish::More)]
}

/// Moves the picked row, and brings it into view. With no row picked, a step picks the
/// first.
pub fn moved(shown: &mut Results, to: Move) -> Vec<Effect> {
    let rows = shown.list.as_ref().map(|list| list.listing.len());
    let Some(last) = rows.and_then(|rows| rows.checked_sub(1)) else {
        return Vec::new();
    };
    let to = match (to, shown.picked) {
        (Move::First, _) => Some(0),
        (Move::Last, _) => Some(last),
        (Move::By(0), _) => None,
        (Move::By(_), None) => Some(0),
        (Move::By(step), Some(at)) => Some(at.saturating_add_signed(step).min(last)),
    };
    if to.is_some() {
        (shown.picked, shown.scroll.bring) = (to, to);
    }
    Vec::new()
}

/// A row was clicked.
pub fn picked(shown: &mut Results, at: usize) -> Vec<Effect> {
    shown.picked = Some(at);
    Vec::new()
}

/// Does something with the row at `at`, which is then the picked one, or with the picked
/// row. Opening is left to the shell, which says so if it cannot; what is copied is said
/// here.
pub fn act(
    sought: &Search,
    shown: &mut Results,
    open: &mut Screen,
    act: Act,
    at: Option<usize>,
    now: Instant,
) -> Vec<Effect> {
    if at.is_some() {
        shown.picked = at;
    }
    // With none picked, the first is opened: but not the first of an earlier text, whose
    // rows are still there while the answer to this one is on its way.
    let is_answered = |list: &List| sought.is_answered_by(list);
    if act == Act::Open && shown.picked.is_none() && shown.list.as_deref().is_some_and(is_answered)
    {
        shown.picked = Some(0);
    }
    let (Some(list), Some(at)) = (&shown.list, shown.picked) else {
        return Vec::new();
    };
    let Some(row) = list.listing.row(at) else {
        return Vec::new();
    };
    let path = list.source.taken.root.join(&row.path);
    let written = |path: &Path| format::plain(&path.to_string_lossy()).into_owned();
    let (copied, said) = match act {
        Act::Open => return vec![Effect::Open(path)],
        Act::Reveal => return vec![Effect::Reveal(path)],
        Act::CopyPath => (path.to_string_lossy().into_owned(), written(&path)),
        Act::CopyName => {
            let name = row.path.file_name().unwrap_or_default().to_string_lossy();
            (name.clone().into_owned(), format::plain(&name).into_owned())
        }
        Act::CopyFolder => {
            let folder = path.parent().unwrap_or(&path);
            (folder.to_string_lossy().into_owned(), written(folder))
        }
    };
    let mut effects = vec![Effect::Copy(copied)];
    effects.extend(super::screen::said(open, format!("Copied {said}"), now));
    effects
}

/// The key for copying copies what is selected in the search box, which the box does
/// itself; with nothing selected there, the path of the row that is picked.
pub fn copy_pressed(
    sought: &Search,
    shown: &mut Results,
    open: &mut Screen,
    now: Instant,
) -> Vec<Effect> {
    if open.box_selects {
        return Vec::new();
    }
    act(sought, shown, open, Act::CopyPath, None, now)
}

/// The table drew its rows down to `last_in_view`, scrolled to where it was asked to: more
/// rows are asked for when the end of what is loaded has come into view, once for a list. Of
/// rows that do not answer the search box none are: the question would be for others.
pub fn rows_in_view(
    sought: &Search,
    shown: &mut Results,
    last_in_view: Option<usize>,
) -> Vec<Effect> {
    shown.scroll = Scroll::default();
    let Some(list) = &shown.list else {
        shown.in_view = None;
        return Vec::new();
    };
    shown.in_view = Some((list.serial, last_in_view));
    let held = list.listing.len();
    let is_near = last_in_view.is_some_and(|last| last + NEAR_THE_END >= held);
    let can = sought.is_answered_by(list)
        && query::more_rows(held, list.limit, list.total as usize).is_some();
    if !(is_near && can && shown.no_more.is_none()) || shown.more_wished == Some(list.serial) {
        return Vec::new();
    }
    shown.more_wished = Some(list.serial);
    vec![Effect::Ask(Wish::More)]
}
