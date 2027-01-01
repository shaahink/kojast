//! The bar at the bottom: the state of the index in one line, and at the right the row
//! that is picked or what was just done.

use egui::{Align, Label, Layout, RichText, Ui};

use super::look::{self, Tone};
use crate::app::Window;
use crate::engine::List;
use crate::engine::answers::{Completeness, State};
use crate::format;
use crate::message::Message;
use crate::model::{NOTE_STAYS, Phase};
use crate::says;

/// The colour of a state.
pub fn tone_of(state: &State, completeness: &Completeness) -> Tone {
    match (state, completeness) {
        (State::Live, Completeness::Complete) => Tone::Good,
        (State::Saved, Completeness::Complete) => Tone::Quiet,
        (State::Other(_), _) => Tone::Quiet,
        (_, _) => Tone::Warn,
    }
}

/// One line about the index; a click on it opens the panel with the rest.
pub fn bottom(window: &mut Window, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let mut clicked = false;
        match (&window.model.engine.phase, &window.model.engine.seen) {
            (Phase::Asking, _) => {
                look::dot(ui, Tone::Quiet);
                ui.weak("No folder yet");
            }
            (Phase::Ended(_), _) => {
                look::dot(ui, Tone::Bad);
                ui.colored_label(look::tone(ui, Tone::Bad), "No engine");
            }
            (Phase::Connecting, _) | (Phase::Running, None) => {
                look::dot(ui, Tone::Quiet);
                ui.weak("Waiting for the engine");
            }
            (Phase::Running, Some(seen)) => {
                let report = &seen.report;
                let trust = &report.trust;
                let tone = tone_of(&trust.state, &trust.completeness);
                look::dot(ui, tone);
                let (word, meaning) = says::state(&trust.state);
                let mut said = vec![word];
                match &trust.completeness {
                    Completeness::Complete => said.push("complete".into()),
                    Completeness::Partial => said.push("partial".into()),
                    Completeness::Other(word) => said.push(word.clone()),
                }
                said.push(format!("{} entries", format::count(report.entries)));
                if let (State::Scanning, Some(rate)) =
                    (&trust.state, window.model.engine.health.rate)
                {
                    said.push(format!("{} a second", format::count(rate)));
                }
                if let Some(pending) = trust.pending.filter(|pending| *pending > 0) {
                    said.push(format!("{} waiting", format::count(pending)));
                }
                if report.lost > 0 {
                    said.push(format!("{} losses of events", format::count(report.lost)));
                }
                let line = Label::new(RichText::new(said.join(" · ")).color(look::tone(ui, tone)))
                    .sense(egui::Sense::click());
                let hover = format!("{meaning}\n\nClick for the index panel (Ctrl+I).");
                clicked |= ui.add(line).on_hover_text(hover).clicked();
                let memory = |usage: Option<crate::process::Usage>| match usage {
                    Some(usage) => window
                        .model
                        .screen
                        .steady
                        .figure(format::size(usage.private)),
                    None => "?".to_string(),
                };
                let text = format!(
                    "engine {} · window {}",
                    memory(seen.engine),
                    memory(seen.window)
                );
                let label = Label::new(RichText::new(text).weak()).sense(egui::Sense::click());
                clicked |= ui
                    .add(label)
                    .on_hover_text(
                        "Memory that is the process's alone (private bytes), read when the \
                         status was last asked. ? : the engine is not this window's own, \
                         and does not say what it uses.",
                    )
                    .clicked();
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let index = ui
                .selectable_label(window.model.screen.is_panel_open, "Index")
                .on_hover_text("Everything about the index and the timings (Ctrl+I)");
            clicked |= index.clicked();
            // A note stays for a time: whether a picture has it differs from run to run.
            let stays = |at: &std::time::Instant| {
                !window.model.screen.steady.0 && at.elapsed() < NOTE_STAYS
            };
            let note = window
                .model
                .screen
                .note
                .as_ref()
                .filter(|(_, at)| stays(at));
            match (note, &window.model.results.list) {
                (Some((note, _)), _) => {
                    ui.add(Label::new(note.as_str()).truncate());
                }
                (None, Some(list)) => {
                    let text = picked_line(window, list);
                    ui.add(Label::new(RichText::new(text).weak()).truncate());
                }
                (None, None) => {}
            }
        });
        if clicked {
            window.send(Message::PanelToggled);
        }
    });
}

/// The whole path of the row that is picked, or how old the list is.
fn picked_line(window: &Window, list: &List) -> String {
    let picked = window
        .model
        .results
        .picked
        .and_then(|at| list.listing.row(at));
    match picked {
        Some(row) => {
            // The root is a path of this machine; what is below it is the row's own.
            let root = window
                .model
                .screen
                .steady
                .figure(list.source.root.to_string_lossy());
            let path = std::path::Path::new(&root).join(&row.path);
            format::plain(&path.to_string_lossy()).into_owned()
        }
        None => {
            let age = list.source.age_seconds + list.made.elapsed().as_secs() as i64;
            let when = format!(
                "{} ({})",
                format::clock(list.source.taken_at, &format::local()),
                format::ago(age)
            );
            format!(
                "index right as of {}",
                window.model.screen.steady.figure(when)
            )
        }
    }
}
