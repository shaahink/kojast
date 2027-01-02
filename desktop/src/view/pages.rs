//! The middle of the window: the list, or what is there in its place when there is none:
//! the question for a folder, the reason there is no engine, the engine's refusal of a
//! search, or that nothing matches.

use egui::{Label, RichText, TextEdit, Ui};
use kojast::{Code, Status};

use super::list;
use super::look::{self, Tone};
use crate::args::{Connect, USAGE};
use crate::engine::{List, Refusal};
use crate::format;
use crate::keys;
use crate::message::Message;
use crate::model::{Last, Model, Phase};

/// Draws the middle.
pub fn show(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    let results = &model.results;
    match (&model.engine.phase, &results.last, &results.list) {
        (Phase::Asking, _, _) => which_folder(model, ui, out),
        (Phase::Ended(why), _, _) => no_engine(model, why, ui, out),
        // A refusal has the page only while there are no rows of an earlier text to keep.
        (_, Last::Refused(tried, refusal), None) => refused(&tried.asked.text, refusal, ui),
        (_, Last::Unanswered(tried, why), None) => unanswered(&tried.asked.text, why, ui),
        (_, _, None) => waiting(model, ui),
        (_, _, Some(rows)) if rows.listing.len() == 0 => nothing(rows, ui),
        (_, _, Some(_)) => list::show(model, ui, out),
    }
}

/// A page of text in place of the list, a little in from the corner.
fn page(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(28, 24))
        .show(ui, |ui| {
            ui.set_max_width(760.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            add(ui);
        });
}

/// No folder was named yet.
fn which_folder(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    page(ui, |ui| {
        ui.heading("Which folder?");
        ui.label("Kojast searches the names of everything below one folder.");
        ask_for_root(model, ui, "Start", out);
        if !model.engine.served.is_empty() {
            ui.add_space(8.0);
            ui.weak("An engine already serves:");
        }
        for root in &model.engine.served {
            let root = root.to_string_lossy();
            if ui.button(format::plain(&root)).clicked() {
                out.push(Message::RootChanged(root.into_owned()));
                out.push(Message::Start);
            }
        }
        if let Some(message) = &model.screen.message {
            ui.add_space(8.0);
            ui.colored_label(look::tone(ui, Tone::Warn), message.as_str());
            ui.add_space(4.0);
            ui.add(Label::new(RichText::new(USAGE).monospace().size(12.0)).extend());
        }
    });
}

/// There is no engine, and `why`.
fn no_engine(model: &Model, why: &str, ui: &mut Ui, out: &mut Vec<Message>) {
    page(ui, |ui| {
        ui.heading("No engine");
        ui.colored_label(look::tone(ui, Tone::Bad), format::plain(why));
        ui.add_space(4.0);
        ui.label(match model.search.connect {
            Connect::Running => {
                "This window was told to use only an engine that already serves the \
                 folder (--connect running)."
            }
            Connect::Auto | Connect::Own if model.engine.restarts.due.is_some() => {
                "It is started again by itself in a moment. The rows that were here are gone \
                 with it."
            }
            Connect::Auto | Connect::Own if model.engine.restarts.are_over() => {
                "It was started again five times in ten minutes and ended each time, so it is \
                 left. Nothing is searched until an engine runs."
            }
            Connect::Auto | Connect::Own if model.engine.lost_rows => {
                "Nothing is searched until an engine runs. The rows that were here \
                 are gone with it: nobody can say any more whether they still hold."
            }
            Connect::Auto | Connect::Own => "Nothing is searched until an engine runs.",
        });
        ask_for_root(model, ui, "Start again", out);
        let program = model.search.program.to_string_lossy();
        ui.weak(format!(
            "The engine's program: {}",
            model.screen.steady.figure(format::plain(&program))
        ));
    });
}

/// The field for the folder, and the button that starts an engine for it.
fn ask_for_root(model: &Model, ui: &mut Ui, button: &str, out: &mut Vec<Message>) {
    ui.horizontal(|ui| {
        // The field changes a copy of the text: what it holds then goes to the update.
        let mut text = model.search.root_text.clone();
        let field = TextEdit::singleline(&mut text)
            .hint_text("A folder, such as a drive or your projects")
            .desired_width(460.0)
            .margin(egui::Margin::symmetric(8, 6));
        let field = ui.add(field);
        if !field.has_focus() && !field.lost_focus() && !model.screen.is_help_open {
            field.request_focus();
        }
        let entered = field.lost_focus() && keys::entered(ui);
        let can = !text.trim().is_empty();
        let starts = (ui.add_enabled(can, egui::Button::new(button)).clicked() || entered) && can;
        if text != model.search.root_text {
            out.push(Message::RootChanged(text));
        }
        if starts {
            out.push(Message::Start);
        }
    });
}

/// The engine refused the search for `text`, and no rows of an earlier text are there.
fn refused(text: &str, refusal: &Refusal, ui: &mut Ui) {
    page(ui, |ui| {
        ui.heading("The engine did not answer this search");
        ui.colored_label(look::tone(ui, Tone::Bad), format::plain(&refusal.why));
        match refusal.code {
            Some(Code::TooLarge) => {
                ui.label(
                    "The answer would have been larger than an engine sends at once to a \
                     program that asks it from outside. A longer text matches fewer names.",
                );
            }
            Some(Code::Busy) => {
                ui.label(
                    "The engine was busy with other large answers each time it was \
                     asked. F5 asks again.",
                );
            }
            _ => {}
        }
        searched_for(text, ui);
    });
}

/// What the search was for that the page is about.
fn searched_for(text: &str, ui: &mut Ui) {
    ui.weak(match text.trim() {
        "" => "Searched for: what the empty search box lists".to_string(),
        _ => format!("Searched for: {}", format::plain(text)),
    });
}

/// The search for `text` went without an answer, and no rows of an earlier text are there.
/// That F5 asks again is in the line at the top.
fn unanswered(text: &str, why: &str, ui: &mut Ui) {
    page(ui, |ui| {
        ui.heading("The engine did not answer this search");
        ui.colored_label(look::tone(ui, Tone::Bad), format::plain(why));
        searched_for(text, ui);
    });
}

/// No answer yet.
fn waiting(model: &Model, ui: &mut Ui) {
    page(ui, |ui| {
        let text = match (&model.engine.phase, &model.search.started) {
            (Phase::Connecting, Some(start)) => {
                let root = start.root.to_string_lossy();
                let root = model.screen.steady.figure(format::plain(&root));
                let looks = match model.engine.is_anothers {
                    true => "Waiting for the engine that another window started",
                    false => "Finding or starting the engine",
                };
                format!("{looks} for {root}")
            }
            (_, _) => "Waiting for the first answer of the engine".to_string(),
        };
        ui.weak(text);
    });
}

/// The list has no rows.
fn nothing(list: &List, ui: &mut Ui) {
    let nothing = if list.asked.text.trim().is_empty() {
        "The index holds nothing to list".to_string()
    } else {
        format!("No name holds {}", format::plain(list.asked.text.trim()))
    };
    let hidden = (list.hidden > 0).then(|| {
        format!(
            "{} that match are hidden by the tidy view. Ctrl+T shows all.",
            format::count(list.hidden)
        )
    });
    let partial = list.source.status != Status::Complete;
    page(ui, |ui| {
        ui.heading(nothing);
        if let Some(hidden) = hidden {
            ui.label(hidden);
        }
        if partial {
            ui.colored_label(
                look::tone(ui, Tone::Warn),
                "The index is partial, so this does not say that no such name is on the \
                 disk.",
            );
        }
        ui.weak(
            "Every word must be part of the name itself; the folders above a name are \
             not looked at.",
        );
    });
}
