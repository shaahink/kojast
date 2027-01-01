//! The panel's part about the paths something is wrong with.

use egui::{Label, RichText, Ui};
use kojast::Problems;

use super::title;
use crate::engine::{PROBLEMS_NAMED, Seen};
use crate::format;
use crate::message::Message;
use crate::model::Model;

/// The paths something is wrong with, in three lists; a click asks for all of them.
pub(super) fn show(model: &Model, seen: &Seen, ui: &mut Ui, out: &mut Vec<Message>) {
    let trust = seen.report.trust();
    let lists: [(&str, &str, Option<&Problems>); 3] = [
        (
            "Folders not watched",
            "Changes in them are not seen.",
            trust.unwatched_folders.as_ref(),
        ),
        (
            "Folders not listed",
            "The system refused to list them; what is in them is not in the index.",
            Some(&trust.refused_folders),
        ),
        (
            "Entries not read",
            "Something else went wrong with them.",
            Some(&trust.failed_entries),
        ),
    ];
    if lists
        .iter()
        .all(|(_, _, list)| list.is_none_or(|list| list.count == 0))
    {
        return;
    }
    title(ui, "Problems");
    // Every path can be asked for while only the first are named and nobody asked yet.
    let can_name_all = !model.engine.names_all_problems && seen.problems == PROBLEMS_NAMED;
    let mut names_all = false;
    for (name, meaning, list) in lists {
        let Some(list) = list.filter(|list| list.count > 0) else {
            continue;
        };
        names_all |= one_list(ui, name, meaning, list, can_name_all);
    }
    if names_all {
        out.push(Message::AllProblemsWished);
    }
}

/// One list of paths, open from the start. Whether all of its paths were asked for.
fn one_list(ui: &mut Ui, name: &str, meaning: &str, list: &Problems, can_name_all: bool) -> bool {
    let mut names_all = false;
    let header = format!("{name}: {}", format::count(list.count as u64));
    // Open from the start: who opens the panel of a partial index wants the paths.
    let list_of = egui::CollapsingHeader::new(header).default_open(true);
    list_of.show(ui, |ui| {
        ui.add(Label::new(RichText::new(meaning).weak()).wrap());
        // Only the rows in view are laid out: a drive can have thousands. A long path is
        // scrolled to, sideways: a line that widened the panel pushed it over the table.
        let height = ui.text_style_height(&egui::TextStyle::Body);
        egui::ScrollArea::both()
            .id_salt(name)
            .auto_shrink([false, true])
            .min_scrolled_height(150.0)
            .max_height(150.0)
            .show_rows(ui, height, list.first.len(), |ui, rows| {
                for problem in list.first.get(rows).unwrap_or_default() {
                    let path = match problem.path.as_os_str().is_empty() {
                        true => "(the root itself)".into(),
                        false => problem.path.to_string_lossy(),
                    };
                    let line = format!(
                        "{}  ({})",
                        format::plain(&path),
                        format::plain(&problem.error)
                    );
                    ui.add(Label::new(line).extend());
                }
            });
        if list.first.len() < list.count {
            let text = format!(
                "The first {} by path are named.",
                format::count(list.first.len() as u64)
            );
            ui.horizontal(|ui| {
                ui.weak(text);
                if can_name_all {
                    names_all |= ui.link("Name all").clicked();
                }
            });
        }
    });
    names_all
}
