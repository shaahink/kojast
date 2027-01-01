//! What becomes of the window and of its engine as a whole: it is put away and shown again,
//! the engine that ended is started again, and Quit.

use std::path::PathBuf;
use std::time::Instant;

use super::{results, search};
use crate::engine::Wish;
use crate::engine::link::Whose;
use crate::message::Effect;
use crate::model::{Engine, Phase, Results, Screen, Search, Settings};
use crate::pace::Attention;
use crate::platform::instance::{Ask, What};
use crate::platform::tray::Told;
use crate::query::FIRST_ROWS;
use crate::says;

/// A frame began: what the one before it drew is on the screen, the window goes back to
/// where it was the last time, and an engine that ended is started again if that is due.
pub fn frame_began(
    sought: &Search,
    shown: &mut Results,
    engine: &mut Engine,
    open: &mut Screen,
    now: Instant,
) -> Vec<Effect> {
    let mut effects = results::frame_began(shown, now);
    effects.extend(back(open));
    if let Some(start) = &sought.started
        && engine.restarts.take_due(now)
    {
        effects.extend(search::begin(start.clone(), sought, shown, engine, now));
    }
    effects
}

/// The window goes back to where it was the last time, once, and not while it is away: to
/// move a hidden window, or to have it fill the screen, Windows shows it for a moment, and a
/// window that starts away does so at every sign-in. It goes back when it is first shown.
fn back(open: &mut Screen) -> Option<Effect> {
    let presence = &mut open.presence;
    if presence.is_away {
        return None;
    }
    presence.goes_to.take().map(Effect::BackTo)
}

/// The engine is wished for again by hand: the one that runs is ended, if it is Kojast's.
pub fn engine_again(
    sought: &Search,
    shown: &mut Results,
    engine: &mut Engine,
    now: Instant,
) -> Vec<Effect> {
    let Some(start) = &sought.started else {
        return Vec::new();
    };
    engine.restarts = Default::default();
    search::begin(start.clone(), sought, shown, engine, now)
}

/// Kojast ends, and with it the engine that it started, in this window or in an earlier
/// one. An engine that somebody else started goes on.
pub fn quit(engine: &mut Engine, open: &mut Screen) -> Vec<Effect> {
    open.presence.is_quitting = true;
    let whose = engine.which.as_ref().map(|which| &which.whose);
    let effects = match whose {
        Some(Whose::Served) => vec![Effect::Close],
        // With none yet, one may be on its way.
        Some(Whose::Own { .. } | Whose::Earlier { .. }) | None => {
            vec![Effect::EndEngine, Effect::Close]
        }
    };
    // Its end is no news: it is not started again.
    (engine.phase, engine.restarts.due) = (Phase::Connecting, None);
    effects
}

/// Puts the window away. Nothing ends; the rows beyond the first page are let go of, since
/// the list is asked for again when the window is shown. Where nothing would show it again
/// it is made small and lets go of nothing: the system brings such a window back without a
/// word to it, and no list would be asked for.
pub fn put_away(shown: &mut Results, open: &mut Screen) -> Vec<Effect> {
    let presence = &mut open.presence;
    presence.is_away = presence.can_return;
    if !presence.is_away {
        return vec![Effect::Minimize];
    }
    first_page(shown);
    vec![Effect::Hide, Effect::Ask(Wish::FirstPage)]
}

/// Lets go of the rows beyond the first page.
fn first_page(shown: &mut Results) {
    if let Some(list) = &mut shown.list {
        list.listing.keep_first(FIRST_ROWS);
    }
    shown.picked = shown.picked.filter(|at| *at < FIRST_ROWS);
}

/// News of the engine was taken: a list with more rows that was on its way when the window
/// was put away is cut like the one before it.
pub fn news_taken(shown: &mut Results, open: &Screen) {
    if open.presence.is_away {
        first_page(shown);
    }
}

/// The window was asked to close: it is put away, if the icon brings it back and the person
/// wants it so. Else it ends, and its engine stays.
pub fn close_wished(settings: &Settings, shown: &mut Results, open: &mut Screen) -> Vec<Effect> {
    let presence = &open.presence;
    if presence.is_quitting || !presence.can_return || !settings.kept.stays_in_tray {
        return Vec::new();
    }
    let mut effects = vec![Effect::KeepOpen];
    effects.extend(put_away(shown, open));
    effects
}

/// The window is to be seen: its box has the keyboard, with its text selected, and the list
/// is asked for again.
pub fn show(sought: &Search, shown: &mut Results, open: &mut Screen, now: Instant) -> Vec<Effect> {
    (open.presence.selects_text, open.presence.is_away) = (true, false);
    let mut effects = vec![Effect::Show];
    effects.extend(search::ask(sought, shown, now));
    effects
}

/// The key from anywhere: the window that is in front is put away, and any other is shown.
pub fn toggle(
    sought: &Search,
    shown: &mut Results,
    open: &mut Screen,
    now: Instant,
) -> Vec<Effect> {
    match open.attention {
        Attention::Focused if !open.presence.is_away => put_away(shown, open),
        _ => show(sought, shown, open, now),
    }
}

/// A file has opened.
pub fn opened(settings: &Settings, shown: &mut Results, open: &mut Screen) -> Vec<Effect> {
    match settings.kept.leaves_after_opening {
        true => put_away(shown, open),
        false => Vec::new(),
    }
}

/// Nothing can bring the window back any more: one that is away is shown.
fn alone(sought: &Search, shown: &mut Results, open: &mut Screen, now: Instant) -> Vec<Effect> {
    open.presence.can_return = false;
    match open.presence.is_away {
        true => show(sought, shown, open, now),
        false => Vec::new(),
    }
}

/// Something was done to the icon, or it came or went.
pub fn tray(
    told: Told,
    sought: &mut Search,
    shown: &mut Results,
    engine: &mut Engine,
    open: &mut Screen,
    now: Instant,
) -> Vec<Effect> {
    match told {
        Told::IsThere => {
            // One that is new says nothing yet.
            (open.presence.can_return, open.presence.tray_says) = (true, String::new());
            Vec::new()
        }
        Told::NotThere(why) => {
            let mut effects = alone(sought, shown, open, now);
            let why = format!("No icon beside the clock: {why}");
            effects.extend(super::screen::said(open, why, now));
            effects
        }
        Told::Alone => alone(sought, shown, open, now),
        Told::Show => show(sought, shown, open, now),
        Told::Toggle => toggle(sought, shown, open, now),
        Told::NoKey(why) => {
            open.presence.no_key = Some(why);
            Vec::new()
        }
        // Settled in `update`, which has the settings.
        Told::AtSignIn => Vec::new(),
        Told::Quit => quit(engine, open),
        Told::Asked(ask) => asked(ask, sought, shown, engine, open, now),
    }
}

/// Another start of the program was handed over: what it was asked for is done here.
fn asked(
    ask: Ask,
    sought: &mut Search,
    shown: &mut Results,
    engine: &mut Engine,
    open: &mut Screen,
    now: Instant,
) -> Vec<Effect> {
    if let What::Search(text) = &ask.what {
        sought.text.clone_from(text);
    }
    let mut effects = match ask.what {
        What::Quit => return quit(engine, open),
        What::Toggle => toggle(sought, shown, open, now),
        What::Show | What::Search(_) => show(sought, shown, open, now),
    };
    let is_other = |root: &PathBuf| sought.started.as_ref().is_none_or(|one| one.root != *root);
    if let Some(root) = ask.root.filter(is_other) {
        sought.root_text = root.to_string_lossy().into_owned();
        effects.extend(search::start(sought, shown, engine, open, now));
    }
    effects
}

/// A frame was drawn: the icon says what the index is like, when that has changed.
pub fn frame_drawn(engine: &Engine, open: &mut Screen) -> Vec<Effect> {
    let presence = &mut open.presence;
    let mut line = says::in_a_line(engine);
    if presence.no_key.is_some() {
        line += " · the key from anywhere is not to be had";
    }
    if !presence.can_return || line == presence.tray_says {
        return Vec::new();
    }
    presence.tray_says.clone_from(&line);
    vec![Effect::TraySays(line)]
}
