//! The page of help: what the window searches and does not, and its keys.

use egui::{Label, RichText, Ui};

use crate::keys;
use crate::message::Message;
use crate::model::Model;

const SEARCHES: &str = "\
The engine looks at names only: the last part of a path, never the folders above it.

words          every word must be in the name, in any order: report 2024
\"a phrase\"     the words together, with the space: \"annual report\"
case           letters match whatever their case
All / Tidy     Tidy leaves out what tools make and keep for themselves (histories,
               installed packages, build output, caches) and counts what it
               leaves out; it does not look at hidden attributes or ignore files
order          the engine orders by path, and by size with the largest first

The other orders (name, modified, smallest first) are arranged by this window, and
only when it holds every match; else the list stays by path and says so.";

const NOT_YET: &str = "\
Not in the engine yet, so not in this window: matching the path, wildcards (* ?),
regular expressions, or / not, filters by extension, size, date or kind, searching
below one folder, more than one root. Outside quotes the engine refuses such a sign
and names it under the search box, and the rows of the earlier text stay. In quotes
it is plain letters: \"a|b\". A full path is refused in quotes too.";

/// What the window searches and does not, and its keys: over everything else, while it
/// is open.
pub fn show(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    if !model.screen.is_help_open {
        return;
    }
    let mut is_open = true;
    egui::Window::new("What this window searches")
        .open(&mut is_open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ui.ctx(), |ui| {
            let keys = keys::help();
            for (title, text) in [
                ("Searching", SEARCHES),
                ("Not yet", NOT_YET),
                ("Keys", keys.as_str()),
            ] {
                ui.strong(title);
                ui.add(Label::new(RichText::new(text).monospace().size(12.0)).extend());
                ui.add_space(8.0);
            }
        });
    if !is_open {
        out.push(Message::HelpClosed);
    }
}
