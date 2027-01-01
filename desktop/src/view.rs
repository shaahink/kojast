//! What is drawn: the two bars, the list or the page in its place, the panel about the
//! index, and the page of help.
//!
//! A view reads the model, draws, and says what the person did to it as messages. It
//! changes nothing and asks nobody: the shell gives its messages to the update when the
//! frame is drawn, so what a click did is on the screen one frame later.

pub mod help;
pub mod list;
pub mod look;
pub mod pages;
pub mod panel;
pub mod status_bar;
#[cfg(test)]
mod tests;
pub mod top;

use egui::Ui;

use crate::message::Message;
use crate::model::Model;

/// How many rows a page of the list has, for the keys that move by a page.
pub fn rows_of_a_page(ui: &Ui) -> isize {
    ((ui.available_height() - 130.0) / look::ROW)
        .floor()
        .max(1.0) as isize
}

/// Draws the whole window: the two bars, the panel if it is open, the middle, and the
/// help over them.
pub fn draw(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    let bar = |ui: &Ui, margin: i8| {
        egui::Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .inner_margin(egui::Margin::symmetric(12, margin))
    };
    egui::Panel::top("top")
        .frame(bar(ui, 10))
        .show(ui, |ui| top::show(model, ui, out));
    egui::Panel::bottom("bottom")
        .frame(bar(ui, 5))
        .show(ui, |ui| status_bar::show(model, ui, out));
    if model.screen.is_panel_open {
        // The table keeps room for its columns beside the panel.
        let widest = (ui.available_width() - 520.0).clamp(320.0, 640.0);
        egui::Panel::right("index")
            .default_size(400.0)
            .size_range(320.0..=widest)
            .resizable(true)
            .frame(bar(ui, 10))
            .show(ui, |ui| panel::show(model, ui, out));
    }
    let middle = egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .inner_margin(egui::Margin::symmetric(4, 0));
    egui::CentralPanel::default()
        .frame(middle)
        .show(ui, |ui| pages::show(model, ui, out));
    help::show(model, ui, out);
}
