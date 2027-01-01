//! What becomes of the window and of its engine as a whole: the engine that ended and is
//! started again, and Quit.

use std::time::Instant;

use super::search;
use crate::engine::link::Whose;
use crate::message::Effect;
use crate::model::{Engine, Phase, Results, Search};

/// A frame began: an engine that ended is started again if that is due.
pub fn frame_began(
    sought: &Search,
    shown: &mut Results,
    engine: &mut Engine,
    now: Instant,
) -> Vec<Effect> {
    match &sought.started {
        Some(start) if engine.restarts.take_due(now) => {
            search::begin(start.clone(), sought, shown, engine, now)
        }
        _ => Vec::new(),
    }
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
pub fn quit(engine: &mut Engine) -> Vec<Effect> {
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
