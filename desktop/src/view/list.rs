//! The list of rows: a table that lays out only the rows in view, whatever their number.

use egui::text::{LayoutJob, TextFormat};
use egui::{Align, FontId, Label, Layout, RichText, Sense, Ui};
use egui_extras::{Column, TableBuilder, TableRow};

use super::look::{self, ROW, TEXT};
use crate::engine::List;
use crate::format;
use crate::listing::By;
use crate::message::{Act, Message};
use crate::model::{Model, Scroll};
use crate::query;

/// What the person did to the table in one frame.
#[derive(Default)]
struct Done {
    /// A row was clicked.
    pick: Option<usize>,
    /// Something is to be done with a row.
    act: Option<(usize, Act)>,
    /// The title of a column was clicked.
    order: Option<By>,
    /// The last row that was laid out, if any was.
    last_in_view: Option<usize>,
    /// The line between name and folder was dragged: the name's new share of their width.
    share: Option<f32>,
}

/// The widths of the columns of the size and of the time, in points.
const SIZE: f32 = 88.0;
const MODIFIED: f32 = 132.0;
/// Name and folder are no narrower than this, while the window has the room.
const NARROWEST: f32 = 140.0;
/// The height of the titles.
const TITLE: f32 = 24.0;

const TITLES: [(&str, By, &str); 4] = [
    (
        "Name",
        By::Name,
        "By name: arranged by this window, when it holds every match",
    ),
    (
        "Folder",
        By::Path,
        "The folder below the root, or the whole path below a whole drive. By path: the \
         order of the engine",
    ),
    (
        "Size",
        By::Size,
        "Largest first: the order of the engine. Smallest first: arranged by this window, \
         when it holds every match",
    ),
    (
        "Modified",
        By::Modified,
        "By time: arranged by this window, when it holds every match",
    ),
];

/// Draws the rows of the list, and says what the person did to them.
pub fn show(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    let Some(list) = &model.results.list else {
        return;
    };
    let layout = Layout::top_down(Align::Min);
    let done = ui.with_layout(layout, |ui| table(model, list, ui)).inner;
    if let Some(at) = done.pick {
        out.push(Message::Picked(at));
    }
    if let Some(share) = done.share {
        out.push(Message::NameShare(share));
    }
    if let Some(by) = done.order {
        out.push(Message::ColumnChosen(by));
    }
    if let Some((at, act)) = done.act {
        out.push(Message::Act(act, Some(at)));
    }
    // Said once for each list and each last row, and when the table has scrolled to where
    // it was asked to: the update then ends that wish, and asks for more rows near the end.
    let in_view = Some((list.serial, done.last_in_view));
    if model.results.scroll != Scroll::default() || model.results.in_view != in_view {
        out.push(Message::RowsInView(done.last_in_view));
    }
}

/// The table itself. The name's part of the width it has together with the folder is the
/// model's.
fn table(model: &Model, list: &List, ui: &mut Ui) -> Done {
    let mut done = Done::default();
    let scroll = model.results.scroll;
    // The widths are set anew in every frame, from what the table may use now: a table
    // that keeps a width from frame to frame is cut when the window gets narrower.
    let corner = ui.cursor().min;
    let rest = ui.available_width() - ui.spacing().scroll.allocated_width() - SIZE - MODIFIED;
    let (name, folder) = shares(rest, model.screen.name_share);
    let mut table = TableBuilder::new(ui)
        .sense(Sense::click())
        .striped(false)
        .auto_shrink(false)
        .animate_scrolling(false)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::exact(name).clip(true))
        .column(Column::exact(folder).clip(true))
        .column(Column::exact(SIZE))
        .column(Column::exact(MODIFIED));
    if let Some(row) = scroll.bring {
        table = table.scroll_to_row(row, None);
    }
    if scroll.to_top {
        table = table.vertical_scroll_offset(0.0);
    }
    let table = table.header(TITLE, |mut header| titles(&mut header, list, &mut done));
    table.body(|body| {
        body.rows(ROW, list.listing.len(), |mut row| {
            one_row(&mut row, model, list, &mut done);
        });
    });
    // The line between the two titles can be dragged.
    let line = egui::Rect::from_min_size(
        egui::pos2(corner.x + name - 4.0, corner.y),
        egui::vec2(8.0, TITLE),
    );
    let handle = ui.interact(line, ui.scope_id().with("name and folder"), Sense::drag());
    if handle.hovered() || handle.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if handle.dragged() && rest > 0.0 {
        done.share = Some((name + handle.drag_delta().x) / rest);
    }
    done
}

/// The titles of the columns: a click on one chooses its order.
fn titles(header: &mut TableRow<'_, '_>, list: &List, done: &mut Done) {
    for (title, by, meaning) in TITLES {
        header.col(|ui| {
            let button = egui::Button::new(RichText::new(title).small()).frame(false);
            if ui.add(button).on_hover_text(meaning).clicked() {
                done.order = Some(by);
            }
            if by == list.order.by {
                look::arrow(ui, list.order.descending);
            }
        });
    }
}

/// One row that is in view, and what was done to it.
fn one_row(row: &mut TableRow<'_, '_>, model: &Model, list: &List, done: &mut Done) {
    let at = row.index();
    let Some(entry) = list.listing.row(at) else {
        return;
    };
    done.last_in_view = Some(at);
    row.set_selected(model.results.picked == Some(at));
    let (name, folder) = format::parts(&entry.path);
    row.col(|ui| {
        look::icon(ui, entry.entry.kind);
        ui.add(Label::new(marked(ui, &name, &model.results.words)).truncate());
    });
    row.col(|ui| {
        let shown = format::folder(&list.source.root, &folder);
        let label = ui.add(Label::new(RichText::new(shown).weak()).truncate());
        // Made only when the pointer is on it: the whole path.
        label.on_hover_ui(|ui| {
            let whole = list.source.root.join(&folder);
            ui.label(format::plain(&whole.to_string_lossy()));
        });
    });
    row.col(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.weak(entry.entry.size.map(format::size).unwrap_or_default());
        });
    });
    row.col(|ui| {
        ui.weak(model.screen.steady.when(entry.entry.modified));
    });
    let response = row.response();
    if response.clicked() || response.secondary_clicked() {
        done.pick = Some(at);
    }
    if response.double_clicked() {
        done.act = Some((at, Act::Open));
    }
    response.context_menu(|ui| menu(ui, at, done));
}

/// The menu of a row.
fn menu(ui: &mut Ui, at: usize, done: &mut Done) {
    let items = [
        ("Open", "Enter", Act::Open),
        ("Show in folder", "Ctrl+Enter", Act::Reveal),
        ("Copy path", "Ctrl+C", Act::CopyPath),
        ("Copy name", "Ctrl+Shift+C", Act::CopyName),
        ("Copy folder", "", Act::CopyFolder),
    ];
    for (title, keys, what) in items {
        let item = egui::Button::new(title).shortcut_text(keys);
        if ui.add(item).clicked() {
            done.act = Some((at, what));
            ui.close();
        }
    }
}

/// The name with the words of the search marked in it. A name with a character that is
/// written out is shown without marks, since their places are those of the name itself.
fn marked(ui: &Ui, name: &str, words: &[String]) -> LayoutJob {
    let plain = TextFormat::simple(FontId::proportional(TEXT), ui.visuals().text_color());
    let mark = TextFormat {
        background: look::mark(ui),
        ..plain.clone()
    };
    let mut job = LayoutJob::default();
    let shown = format::plain(name);
    if shown != name {
        job.append(&shown, 0.0, plain);
        return job;
    }
    let mut at = 0;
    for range in query::marks(name, words) {
        let (Some(before), Some(hit)) = (name.get(at..range.start), name.get(range.clone())) else {
            break;
        };
        job.append(before, 0.0, plain.clone());
        job.append(hit, 0.0, mark.clone());
        at = range.end;
    }
    job.append(name.get(at..).unwrap_or_default(), 0.0, plain);
    job
}

/// The widths of the name and of the folder, which share `rest`: what the table may use
/// less the two narrow columns. `share` is the name's part of it, as the person set it.
pub fn shares(rest: f32, share: f32) -> (f32, f32) {
    let rest = rest.max(0.0);
    let least = NARROWEST.min(rest / 2.0);
    let share = if share.is_finite() { share } else { 0.5 };
    let name = (rest * share).clamp(least, rest - least);
    (name, rest - name)
}

#[cfg(test)]
mod tests {
    use super::shares;

    #[test]
    fn name_and_folder_share_what_is_left() {
        assert_eq!(shares(600.0, 0.5), (300.0, 300.0));
        assert_eq!(shares(600.0, 0.25), (150.0, 450.0));
    }

    #[test]
    fn neither_is_narrower_than_its_least_while_there_is_room() {
        assert_eq!(shares(600.0, 0.99), (460.0, 140.0));
        assert_eq!(shares(600.0, 0.0), (140.0, 460.0));
    }

    #[test]
    fn without_room_they_halve_what_there_is() {
        assert_eq!(shares(200.0, 0.9), (100.0, 100.0));
        assert_eq!(shares(-30.0, 0.5), (0.0, 0.0));
    }

    #[test]
    fn together_they_are_never_wider_than_what_is_left() {
        for rest in [0.0_f32, 90.0, 279.0, 280.0, 281.0, 700.0, 2000.0] {
            for share in [0.0_f32, 0.2, 0.5, 0.8, 1.0, 7.0, f32::NAN] {
                let (name, folder) = shares(rest, share);
                assert!((name + folder - rest).abs() < 0.01, "{rest} {share}");
                assert!(name >= 0.0 && folder >= 0.0, "{rest} {share}");
            }
        }
    }
}
