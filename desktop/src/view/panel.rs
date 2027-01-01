//! The panel about the index: which engine answers, the state of its index and why it is
//! partial, the paths something is wrong with, the memory of both processes, and what
//! the last questions took. Every figure says where it comes from: the engine's own
//! answer, or something this window measured.

mod index;
mod memory;
mod problems;
mod timings;

use egui::{Label, RichText, Ui};

use super::look;
use crate::engine::link::Whose;
use crate::format;
use crate::message::Message;
use crate::model::Model;

/// Draws the panel.
pub fn show(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            engine(model, ui);
            let Some(seen) = model.engine.seen.as_deref() else {
                ui.add_space(10.0);
                if model.engine.which.is_some() {
                    ui.weak("The engine has not answered a status yet.");
                }
                timings::show(model, ui);
                return;
            };
            index::show(model, seen, ui);
            problems::show(model, seen, ui, out);
            memory::show(model, seen, ui);
            timings::show(model, ui);
        });
}

/// The title of a part of the panel.
fn title(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    ui.strong(text);
}

/// A figure that differs from run to run, or from one version of the program to the next,
/// which a script can have drawn as a fixed word.
fn measured(model: &Model, ui: &mut Ui, name: &str, value: impl Into<String>, source: &str) {
    figure(ui, name, model.screen.steady.figure(value), source);
}

/// One figure: its name, its value, and on hover where it comes from.
fn figure(ui: &mut Ui, name: &str, value: impl Into<String>, source: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(132.0, 16.0), egui::Sense::hover());
        ui.painter().text(
            rect.left_center(),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(look::TEXT),
            ui.visuals().weak_text_color(),
        );
        let value = ui.add(Label::new(value.into()).wrap());
        if !source.is_empty() {
            value.on_hover_text(source);
        }
    });
}

/// Which engine answers, and whose it is.
fn engine(model: &Model, ui: &mut Ui) {
    ui.strong("Engine");
    let Some(engine) = &model.engine.which else {
        ui.weak("None.");
        return;
    };
    measured(
        model,
        ui,
        "Root",
        format::plain(&engine.root.to_string_lossy()),
        "The engine's first line, or the folder that was asked for.",
    );
    match &engine.whose {
        Whose::Own { program, process } => {
            measured(
                model,
                ui,
                "Whose",
                format!("this window's own, process {process}"),
                "Started by this window as kojast watch, asked over its input and output. \
                 It ends when the window closes.",
            );
            measured(
                model,
                ui,
                "Program",
                format::plain(&program.to_string_lossy()),
                "",
            );
        }
        Whose::Served => figure(
            ui,
            "Whose",
            "one that already served this folder",
            "Found on this machine's channel for the folder (kojast watch --serve). It was \
             not started by this window and stays when the window closes. It does not say \
             which process it is, so its memory is not known here.",
        ),
    }
    let theirs = match &engine.version {
        Some(version) => format!("engine {}", format::plain(version)),
        None => "the engine does not say its version".to_string(),
    };
    let protocol = match engine.protocol {
        Some(protocol) => format!("protocol {protocol}"),
        None => "it does not say its protocol".to_string(),
    };
    measured(
        model,
        ui,
        "Versions",
        format!("window {} · {theirs} · {protocol}", crate::VERSION),
        "This window's version is its own. The engine's version and the version of the \
         protocol are from the engine's first line, or from its first answer to status if \
         it was found serving. An engine of another protocol is not asked at all.",
    );
    if let Some(note) = &engine.note {
        ui.add(Label::new(RichText::new(note.as_str()).weak()).wrap());
    }
}
