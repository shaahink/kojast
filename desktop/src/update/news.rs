//! What the news of the engine's thread does to the model.

use std::time::Instant;

use crate::args::Connect;
use crate::engine::{Cause, List, News, Next, Seen, Tried};
use crate::health;
use crate::message::Effect;
use crate::model::{Engine, Last, Phase, Results, Search};
use crate::process::Usage;
use crate::query;

/// Takes one piece of news, with the number of the start it is of.
pub fn take(
    sought: &Search,
    shown: &mut Results,
    engine: &mut Engine,
    (of, told): (u64, News),
    now: Instant,
) -> Vec<Effect> {
    // Another folder was chosen meanwhile, or the engine was started again: what the one
    // before still said is no news. Only the folders served are of no engine.
    if of != engine.start && !matches!(told, News::Roots(_)) {
        return Vec::new();
    }
    if let News::Refused(tried, _) | News::Unanswered(tried, _) = &told {
        brought_nothing(shown, tried);
    }
    match told {
        News::Engine(which) => {
            let title = format!("Kojast: {}", which.root.display());
            (engine.which, engine.phase) = (Some(which), Phase::Running);
            return vec![Effect::Title(title)];
        }
        News::Waits(is_anothers) => engine.is_anothers = is_anothers,
        News::Status(seen) => status(engine, seen),
        News::List(list) => self::list(sought, shown, list),
        // Something else was typed or chosen meanwhile, and is still waited for.
        News::Refused(tried, _) | News::Unanswered(tried, _) if !sought.is_for(&tried.asked) => {}
        // The rows of the earlier text stay, and the row that is picked: only an answer takes
        // their place.
        News::Refused(tried, refusal) => {
            (shown.last, shown.waiting.since) = (Last::Refused(tried, refusal), None);
        }
        News::Unanswered(tried, why) => {
            (shown.last, shown.waiting.since) = (Last::Unanswered(tried, why), None);
        }
        News::NoMore(why) => {
            if let Some(list) = &mut shown.list {
                list.next = Next::NotSent(why);
            }
        }
        News::NoStatus(why) => engine.no_status = Some(why),
        // The end of an engine that Quit ended is no news.
        News::Ended(_) if engine.phase != Phase::Running => {}
        News::Ended(why) => {
            engine.lost_rows = shown.list.is_some();
            no_engine(shown, engine, why);
            if sought.connect != Connect::Running {
                engine.restarts.plan(now);
            }
        }
        News::NoEngine(why) => {
            no_engine(shown, engine, why);
            // One that was started again by itself is tried again; any other is named wrong.
            if !engine.restarts.starts.is_empty() {
                engine.restarts.plan(now);
            }
        }
        News::Roots(roots) => engine.served = roots,
    }
    Vec::new()
}

/// A question for rows brought none. If it was for the next rows of the list on the screen,
/// they are not asked for again. After any other, a wish for them that the thread passed over
/// meanwhile may be made again.
fn brought_nothing(shown: &mut Results, tried: &Tried) {
    let Some(list) = &mut shown.list else {
        return;
    };
    match (tried.cause, &list.next) {
        (Cause::More, _) if tried.asked.is_as(&list.asked) => list.next = Next::NotHad,
        (Cause::Key | Cause::Again | Cause::Renewed, Next::Wished) => list.next = Next::AsScrolled,
        _ => {}
    }
}

/// There is no engine, and this is why. What a dead engine said is shown nowhere: neither
/// rows nor a state.
fn no_engine(shown: &mut Results, engine: &mut Engine, why: String) {
    (engine.phase, shown.waiting.since) = (Phase::Ended(why), None);
    (engine.which, engine.seen, engine.no_status) = (None, None, None);
    (shown.list, shown.picked) = (None, None);
}

/// An answer to `status`: what is worked out from it and the one before.
fn status(engine: &mut Engine, seen: Box<Seen>) {
    let report = &seen.report;
    let entries = report.entries() as u64;
    let health = &mut engine.health;
    if let Some(before) = health.before {
        health.rate = health::rate(before, (entries, seen.at));
    }
    health.before = Some((entries, seen.at));
    health
        .losses
        .saw(report.lost(), &report.trust().state, seen.at);
    if let Some(before) = &engine.seen {
        let between = seen.at.saturating_duration_since(before.at);
        let share = |now: Option<Usage>, then: Option<Usage>| {
            Some((now?.busy.checked_sub(then?.busy)?, between))
        };
        health.engine_share = share(seen.engine, before.engine);
        health.window_share = share(seen.window, before.window);
    }
    (engine.seen, engine.no_status) = (Some(seen), None);
}

/// A list. The row that was picked stays picked if the new list still has it, unless a key
/// asked for the list or it is of another search than the one before: then it is a new list,
/// read from its top.
fn list(sought: &Search, shown: &mut Results, mut list: Box<List>) {
    let path = shown
        .picked
        .and_then(|at| shown.list.as_ref()?.listing.row(at));
    let path = path.map(|row| row.path.clone());
    let before = shown.list.as_ref();
    let is_the_same = before.is_some_and(|before| before.asked.is_as(&list.asked));
    if list.cause == Cause::Key {
        shown.figures.add(list.timing);
        shown.waiting.first_drawn = Some((list.serial, list.asked.at));
    }
    if list.cause == Cause::Key || !is_the_same {
        (shown.picked, shown.scroll.to_top) = (None, true);
    } else {
        shown.picked = path.and_then(|path| list.listing.place_of(&path));
        // That the engine sends no more rows holds for the same list made again.
        if let Some(Next::NotSent(why)) = shown.list.take().map(|before| before.next) {
            list.next = Next::NotSent(why);
        }
    }
    shown.last = Last::Answered;
    if sought.is_answered_by(&list) {
        shown.waiting.since = None;
    }
    shown.words = query::words(&list.asked.text);
    shown.list = Some(list);
}
