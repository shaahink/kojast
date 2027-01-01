//! The middle of the window: the list, or what is there in its place when there is none:
//! the question for a folder, the reason there is no engine, the engine's refusal of a
//! search, or that nothing matches.

use egui::{Align, Label, Layout, RichText, TextEdit, Ui};

use super::list as table;
use super::look::{self, Tone};
use crate::app::Window;
use crate::args::{Connect, USAGE};
use crate::engine::answers::{self, Code};
use crate::format;
use crate::message::Message;
use crate::model::Phase;

/// Draws the middle.
pub fn show(window: &mut Window, ui: &mut Ui) {
    match &window.model.engine.phase {
        Phase::Asking => {
            page(ui, |ui| {
                ui.heading("Which folder?");
                ui.label("Kojast searches the names of everything below one folder.");
                ask_for_root(window, ui, "Start");
                if let Some(message) = &window.model.screen.message {
                    ui.add_space(8.0);
                    ui.colored_label(look::tone(ui, Tone::Warn), message.as_str());
                    ui.add_space(4.0);
                    ui.add(Label::new(RichText::new(USAGE).monospace().size(12.0)).extend());
                }
            });
        }
        Phase::Ended(why) => {
            let why = why.clone();
            page(ui, |ui| {
                ui.heading("No engine");
                ui.colored_label(look::tone(ui, Tone::Bad), format::plain(&why));
                ui.add_space(4.0);
                ui.label(match window.model.search.connect {
                    Connect::Running => {
                        "This window was told to use only an engine that already serves the \
                         folder (--connect running)."
                    }
                    Connect::Auto | Connect::Own if window.model.engine.lost_rows => {
                        "Nothing is searched until an engine runs. The rows that were here \
                         are gone with it: nobody can say any more whether they still hold."
                    }
                    Connect::Auto | Connect::Own => "Nothing is searched until an engine runs.",
                });
                ask_for_root(window, ui, "Start again");
                ui.weak(format!(
                    "The engine's program: {}",
                    window.model.screen.steady.figure(format::plain(
                        &window.model.search.program.to_string_lossy()
                    ))
                ));
            });
        }
        Phase::Connecting | Phase::Running => list(window, ui),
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

/// The field for the folder, and the button that starts an engine for it.
fn ask_for_root(window: &mut Window, ui: &mut Ui, button: &str) {
    ui.horizontal(|ui| {
        // The field changes a copy of the text: what it holds then goes to the update.
        let mut text = window.model.search.root_text.clone();
        let field = TextEdit::singleline(&mut text)
            .hint_text("A folder, such as a drive or your projects")
            .desired_width(460.0)
            .margin(egui::Margin::symmetric(8, 6));
        let field = ui.add(field);
        if !field.has_focus() && !field.lost_focus() && !window.model.screen.is_help_open {
            field.request_focus();
        }
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let can = !text.trim().is_empty();
        let starts = (ui.add_enabled(can, egui::Button::new(button)).clicked() || entered) && can;
        if text != window.model.search.root_text {
            window.send(Message::RootChanged(text));
        }
        if starts {
            window.send(Message::Start);
        }
    });
}

/// The list, or why there is none.
fn list(window: &mut Window, ui: &mut Ui) {
    // A refusal has the page only while there are no rows of an earlier text to keep.
    if let (Some((text, refusal)), None) =
        (&window.model.results.refused, &window.model.results.list)
    {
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
                None => {}
            }
            ui.weak(format!("Searched for: {}", format::plain(text)));
        });
        return;
    }
    let Some(list) = &window.model.results.list else {
        page(ui, |ui| {
            let text = match (&window.model.engine.phase, &window.model.search.started) {
                (Phase::Connecting, Some(start)) => format!(
                    "Finding or starting the engine for {}",
                    window
                        .model
                        .screen
                        .steady
                        .figure(format::plain(&start.root.to_string_lossy()))
                ),
                (_, _) => "Waiting for the first answer of the engine".to_string(),
            };
            ui.weak(text);
        });
        return;
    };
    if list.listing.len() == 0 {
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
        let partial = list.source.trust.completeness != answers::Completeness::Complete;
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
        return;
    }
    let (shown, open) = (&window.model.results, &window.model.screen);
    let done = ui
        .with_layout(Layout::top_down(Align::Min), |ui| {
            table::show(
                ui,
                list,
                &shown.words,
                shown.picked,
                shown.scroll,
                open.name_share,
                open.steady,
            )
        })
        .inner;
    if let Some(at) = done.pick {
        window.send(Message::Picked(at));
    }
    if let Some(share) = done.share {
        window.send(Message::NameShare(share));
    }
    if let Some(by) = done.order {
        window.send(Message::ColumnChosen(by));
    }
    if let Some((at, act)) = done.act {
        window.send(Message::Act(act, Some(at)));
    }
    window.send(Message::RowsInView(done.last_in_view));
}
