//! The window itself. Not written yet: this stands in so that the rest compiles.

use eframe::egui;

use crate::args::Args;

/// The window.
pub struct Window;

impl Window {
    /// Opens it.
    pub fn new(_creation: &eframe::CreationContext<'_>, _args: Result<Args, String>) -> Self {
        Window
    }
}

impl eframe::App for Window {
    fn ui(&mut self, _ui: &mut egui::Ui, _frame: &mut eframe::Frame) {}
}
