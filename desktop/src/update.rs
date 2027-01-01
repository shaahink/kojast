//! The update: every decision of the window. [`update`] takes what happened and changes
//! the model; what is to be done outside comes back as effects. It only hands each message
//! on to a function below `update/`, and each of those takes the parts of the model it
//! changes by name.
//!
//! Nothing here does input or output, reads a clock, or draws: `now` is the beginning of
//! the frame in which the message came.

mod news;
mod results;
mod screen;
mod search;
mod settings;
#[cfg(test)]
mod tests;
mod window;

use std::time::Instant;

use crate::message::{Effect, Message};
use crate::model::Model;
use crate::platform::tray::Told;

/// Changes the model by one message, and gives what the shell is to do.
pub fn update(model: &mut Model, message: Message, now: Instant) -> Vec<Effect> {
    let Model {
        search: sought,
        results: shown,
        engine,
        screen: open,
        settings: kept,
    } = model;
    match message {
        Message::News(of, told) => {
            let effects = news::take(sought, shown, engine, (of, told), now);
            window::news_taken(shown, open);
            effects
        }
        Message::FrameBegan => window::frame_began(sought, shown, engine, open, now),
        Message::EngineAgain => window::engine_again(sought, shown, engine, now),
        Message::FrameDrawn => {
            let mut effects = results::frame_drawn(shown);
            effects.extend(settings::frame_drawn(kept, sought, open, now));
            effects.extend(window::frame_drawn(engine, open));
            effects
        }
        Message::Attention(seen) => screen::attention(open, seen),
        Message::TextChanged(text) => search::text_changed(sought, shown, text, now),
        Message::RootChanged(text) => search::root_changed(sought, text),
        Message::Start => search::start(sought, shown, engine, open, now),
        Message::ViewChosen(view) => search::view_chosen(sought, shown, view, now),
        Message::ViewToggled => search::view_toggled(sought, shown, now),
        Message::ColumnChosen(by) => search::column_chosen(sought, shown, by, now),
        Message::Again => search::again(),
        Message::MoreWished => results::more_wished(),
        Message::Move(to) => results::moved(shown, to),
        Message::Picked(at) => results::picked(shown, at),
        Message::Act(act, at) => results::act(sought, shown, open, act, at, now),
        Message::CopyPressed => results::copy_pressed(sought, shown, open, now),
        Message::BoxSelects(selects) => screen::box_selects(open, selects),
        Message::RowsInView(last) => results::rows_in_view(sought, shown, last),
        Message::NameShare(share) => screen::name_share(open, share),
        Message::Escape => screen::escape(shown, open),
        Message::PanelToggled => screen::panel_toggled(engine, open),
        Message::HelpToggled => screen::help_toggled(open),
        Message::HelpClosed => screen::help_closed(open),
        Message::AllProblemsWished => screen::all_problems_wished(engine),
        Message::Said(text) => screen::said(open, text, now),
        Message::Tray(Told::AtSignIn) => settings::sign_in_switched(kept),
        Message::Tray(told) => window::tray(told, sought, shown, engine, open, now),
        Message::CloseWished => window::close_wished(kept, shown, open),
        Message::PutAway => window::put_away(shown, open),
        Message::TextSelected => screen::text_selected(open),
        Message::Opened => window::opened(kept, shown, open),
        Message::StaysInTray(stays) => settings::stays_in_tray(kept, stays),
        Message::LeavesAfterOpening(leaves) => settings::leaves_after_opening(kept, leaves),
        Message::AtSignIn(on) => vec![Effect::AtSignIn(on)],
        Message::IsAtSignIn(on) => settings::is_at_sign_in(kept, on),
        Message::Placed(place) => settings::placed(kept, open, place),
        Message::Written(written) => settings::written(kept, written),
        Message::Ending => settings::ending(kept, sought, open),
        Message::PictureWished(file) => vec![Effect::Picture(file)],
        Message::Steady => screen::steady(open),
        Message::Quit => window::quit(engine, open),
    }
}
