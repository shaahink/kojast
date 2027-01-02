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
use crate::says;

/// Draws the panel.
pub fn show(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            engine(model, ui);
            buttons(model, ui, out);
            let Some(seen) = model.engine.seen.as_deref() else {
                ui.add_space(10.0);
                if model.engine.which.is_some() {
                    ui.weak("The engine has not answered a status yet.");
                }
                timings::show(model, ui);
                this_window(model, ui, out);
                return;
            };
            index::show(model, seen, ui);
            problems::show(model, seen, ui, out);
            memory::show(model, seen, ui);
            timings::show(model, ui);
            this_window(model, ui, out);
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
        "The engine's first answer, or the folder that was asked for.",
    );
    whose(model, &engine.whose, ui);
    let not_ours = says::not_started_here(&model.search, &model.engine);
    for text in not_ours.into_iter().flatten() {
        ui.add(Label::new(RichText::new(text).weak()).wrap());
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

/// Whose the engine is, and so whether Quit ends it.
fn whose(model: &Model, whose: &Whose, ui: &mut Ui) {
    match whose {
        Whose::Own {
            program,
            process,
            stays,
        } => {
            measured(
                model,
                ui,
                "Whose",
                format!("this window's own, process {process}"),
                match stays {
                    true => {
                        "Started by this window as kojast watch --serve. Others can ask it too. \
                         Quit ends it."
                    }
                    false => {
                        "Started by this window as kojast watch --serve. Others can ask it too. \
                         The window ends it when it closes."
                    }
                },
            );
            measured(
                model,
                ui,
                "Program",
                format::plain(&program.to_string_lossy()),
                "",
            );
        }
        Whose::Earlier { process } => measured(
            model,
            ui,
            "Whose",
            format!("Kojast's own, of another window, process {process}"),
            "Found on this machine's channel for the folder, and noted by another window, \
             which may have ended, as one that it started. Quit ends it.",
        ),
        Whose::Served => figure(
            ui,
            "Whose",
            "not started by Kojast: Quit leaves it running",
            "Found on this machine's channel for the folder (kojast watch --serve), \
             and its process is not one that Kojast has noted. Its memory is shown only for \
             an engine that Kojast started.",
        ),
    }
}

/// What can be done with the engine.
fn buttons(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    let whose = model.engine.which.as_ref().map(|engine| &engine.whose);
    ui.horizontal(|ui| {
        // One that is not Kojast's own is not ended, so it cannot be started again either.
        let is_ours = whose.is_some_and(|whose| *whose != Whose::Served);
        if is_ours && ui.button("Start the engine again").clicked() {
            out.push(Message::EngineAgain);
        }
        if ui.button("Quit Kojast").clicked() {
            out.push(Message::Quit);
        }
    });
}

/// What the window does when it is closed, and when a file has opened.
fn this_window(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    let kept = &model.settings.kept;
    title(ui, "This window");
    let mut leaves = kept.leaves_after_opening;
    if ui
        .checkbox(&mut leaves, "Put it away when a file has opened")
        .clicked()
    {
        out.push(Message::LeavesAfterOpening(leaves));
    }
    if let Some(mut on) = model.settings.at_sign_in
        && ui
            .checkbox(&mut on, "Start it when I sign in, put away")
            .clicked()
    {
        out.push(Message::AtSignIn(on));
    }
    if model.screen.presence.can_return {
        let mut stays = kept.stays_in_tray;
        if ui
            .checkbox(&mut stays, "Keep it running when it is closed")
            .clicked()
        {
            out.push(Message::StaysInTray(stays));
        }
    }
}
