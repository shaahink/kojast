//! The bar at the top: the search box, the view, and what the answer under them is.

use egui::text::CCursorRange;
use egui::{Align, Label, Layout, RichText, TextEdit, Ui};
use kojast::{Code, Status, View};

use super::look::{self, Tone};
use crate::engine::{BUSY_ASKS_AGAIN, List, Next};
use crate::format;
use crate::message::Message;
use crate::model::{Last, Model, Phase};
use crate::query;
use crate::says::{self, More, Shown};

/// After how long without an answer the window says that it waits.
const SAYS_IT_WAITS: u128 = 400;

/// The search box, the view, and what the list under them is.
pub fn show(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            buttons(model, ui, out);
            search_box(model, ui, out);
        });
    });
    if let Some(why) = &model.settings.wrong {
        let text = RichText::new(format::plain(why)).color(look::tone(ui, Tone::Warn));
        ui.add(Label::new(text).truncate())
            .on_hover_text(why.as_str());
    }
    if let Some(why) = &model.screen.presence.no_key {
        let key = &model.settings.kept.key_from_anywhere;
        let text = format!("The key from anywhere ({key}) is not to be had: {why}");
        let text = RichText::new(text).color(look::tone(ui, Tone::Warn));
        ui.add(Label::new(text).truncate())
            .on_hover_text("Another can be written into the settings: key_from_anywhere.");
    }
    if !model.engine.phase.has_engine() {
        return;
    }
    result_line(model, ui);
    warnings(model, ui, out);
}

/// The help and the two views, from the right.
fn buttons(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    if ui
        .button("?")
        .on_hover_text("What this searches, and the keys (F1)")
        .clicked()
    {
        out.push(Message::HelpToggled);
    }
    let tidy = ui
        .selectable_label(model.search.view == View::Tidy, "Tidy")
        .on_hover_text(
            "The engine's tidy view: leaves out what tools make and keep for \
             themselves (histories, installed packages, build output, caches), a \
             folder with everything below it. What it leaves out is counted. (Ctrl+T)",
        );
    if tidy.clicked() {
        out.push(Message::ViewChosen(View::Tidy));
    }
    let all = ui
        .selectable_label(model.search.view == View::All, "All")
        .on_hover_text("Every entry of the index (Ctrl+T)");
    if all.clicked() {
        out.push(Message::ViewChosen(View::All));
    }
}

/// The search box, in what the buttons leave.
fn search_box(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    let has_engine = model.engine.phase.has_engine();
    let hint = match &model.engine.which {
        Some(engine) => {
            let root = engine.root.to_string_lossy();
            format!(
                "Search the names below {}",
                model.screen.steady.figure(format::plain(&root))
            )
        }
        None => "Search names".to_string(),
    };
    // The box changes a copy of the text: what it holds then goes to the update.
    let mut text = model.search.text.clone();
    let search = TextEdit::singleline(&mut text)
        .hint_text(hint)
        .desired_width(f32::INFINITY)
        .margin(egui::Margin::symmetric(8, 6))
        .font(egui::FontId::proportional(15.0));
    let mut output = ui.add_enabled_ui(has_engine, |ui| search.show(ui)).inner;
    // The keyboard is the search box's whenever there is something to search: typing
    // searches, whatever was clicked before.
    if has_engine && !model.screen.is_help_open && !output.response.has_focus() {
        output.response.request_focus();
    }
    // A window that has come back has its text selected: the next letter takes its place.
    if has_engine && model.screen.presence.selects_text {
        let all = CCursorRange::select_all(&output.galley);
        output.state.cursor.set_char_range(Some(all));
        output.state.clone().store(ui.ctx(), output.response.id);
        out.push(Message::TextSelected);
    }
    // The key for copying copies what is selected in the box, which the box does itself.
    // The update is told whether anything is: with nothing selected the key is the list's.
    let selects = output.cursor_range.is_some_and(|range| !range.is_empty());
    if selects != model.screen.box_selects {
        out.push(Message::BoxSelects(selects));
    }
    if text != model.search.text {
        out.push(Message::TextChanged(text));
    }
}

/// What can still be loaded of a list.
fn more_of(model: &Model, list: &List) -> More {
    let held = list.listing.len();
    // Of rows that stay after a refusal, or after a search without an answer, none is asked
    // for, and the next of a list only once.
    let is_still = list.next == Next::NotHad
        || (has_earlier_rows(model) && !model.search.is_answered_by(list));
    if held as u64 >= list.total {
        More::AllHeld
    } else if matches!(list.next, Next::NotSent(_)) {
        More::EngineRefuses
    } else if query::more_rows(held, list.limit, list.total as usize).is_none() {
        More::WindowFull
    } else if is_still {
        More::Still
    } else {
        More::AsScrolled
    }
}

/// Whether the last search brought no rows: the engine refused it, or did not answer. Those
/// that are shown are then of a search before it, unless it asked for the same.
fn has_earlier_rows(model: &Model) -> bool {
    model.results.tried().is_some()
}

/// What is on the screen of a list, for the sentences about it.
fn shown<'a>(model: &Model, list: &'a List) -> Shown<'a> {
    Shown {
        text: &list.asked.text,
        total: list.total,
        held: list.listing.len(),
        hidden: list.hidden,
        order: list.order,
        chosen: list.asked.order,
        more: more_of(model, list),
    }
}

/// How many match and in which order. Of a list that is still shown because the engine
/// refused the text after it, or did not answer, also whose rows they are.
pub(super) fn list_line(model: &Model, list: &List) -> String {
    let shown = shown(model, list);
    let text = format!("{} · {}", says::counts(&shown), says::order(&shown));
    let whose = says::whose(&list.asked, &model.search);
    match whose.filter(|_| has_earlier_rows(model)) {
        Some(whose) => format!("{whose} · {text}"),
        None => text,
    }
}

/// One line: how many match and in which order, and at the right what the answer took.
fn result_line(model: &Model, ui: &mut Ui) {
    ui.horizontal(|ui| {
        let Some(list) = &model.results.list else {
            // What the last question ended with is not said of one that is on its way.
            let is_on_its_way = model.results.waiting.since.is_some();
            let tried = model.results.tried().filter(|_| !is_on_its_way);
            let text = match (tried, &model.engine.phase) {
                (Some(_), _) => "No answer to this search",
                (None, Phase::Connecting) => "Finding or starting the engine",
                (None, _) => "Waiting for the first answer",
            };
            ui.weak(text);
            return;
        };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            took(model, ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let text = list_line(model, list);
                // A list that answers an earlier text is still on the screen while the
                // answer to this one is on its way, or after the engine refused this one.
                let text = if model.search.is_answered_by(list) {
                    RichText::new(text)
                } else {
                    RichText::new(text).weak()
                };
                ui.add(Label::new(text).truncate());
            });
        });
    });
}

/// What the last search that a key asked for took, at the right of the line.
fn took(model: &Model, ui: &mut Ui) {
    let Some(timing) = model.results.figures.last() else {
        return;
    };
    let steady = model.screen.steady;
    let to_screen = timing.to_screen.map(format::span);
    let text = format!(
        "engine {} · key to screen {}",
        steady.figure(format::span(timing.round_trip)),
        steady.figure(to_screen.as_deref().unwrap_or("…"))
    );
    ui.add(Label::new(RichText::new(text).weak()).extend())
        .on_hover_text(
            "Of the last search that a key asked for.\n\nengine: from the question \
             being written to the engine until the first byte of its answer, as \
             this window sees it. The engine does not say how long it took itself.\
             \n\nkey to screen: from the frame that read the key to the frame \
             after the one that drew the rows.\n\nMore in the index panel (Ctrl+I).",
        );
}

/// What the hover of a refusal's line says of the rows below it.
pub(super) fn hover(model: &Model, list: &List) -> &'static str {
    let is_refused = model.results.refuses(&list.asked.text);
    says::rows_below(is_refused && model.search.is_answered_by(list))
}

/// The lines that are there only when there is something to say: that the list comes
/// from an index that was not whole, that the engine does not answer, and that it refused the
/// search.
fn warnings(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    let warn = look::tone(ui, Tone::Warn);
    let results = &model.results;
    partial(model, ui, out);
    let not_arranged = results.list.as_ref().and_then(|list| {
        // Only of a list that answers what is chosen now.
        let is_current = model.search.is_answered_by(list);
        says::not_arranged(&shown(model, list)).filter(|_| is_current)
    });
    if let Some(text) = not_arranged {
        ui.add(Label::new(RichText::new(text).color(warn)).truncate());
    }
    if let Some(since) = results.waiting.since
        && since.elapsed().as_millis() >= SAYS_IT_WAITS
    {
        let below = match results.list {
            Some(_) => " The list below answers an earlier question.",
            None => "",
        };
        let seconds = since.elapsed().as_secs().max(1);
        let text = format!("The engine has not answered for {seconds} s.{below}");
        ui.colored_label(warn, text);
    }
    let say =
        |ui: &mut Ui, text: String| ui.add(Label::new(RichText::new(text).color(warn)).truncate());
    match (&results.last, &results.list) {
        (Last::Refused(tried, refusal), Some(list)) => {
            let asked = match refusal.code {
                Some(Code::Busy) => 1 + BUSY_ASKS_AGAIN,
                _ => 1,
            };
            let text = says::refused(&tried.asked.text, refusal, asked);
            say(ui, text).on_hover_text(hover(model, list));
        }
        // With no list the refusal has the page in the middle.
        (Last::Refused(..), None) | (Last::Answered, _) => {}
        (Last::Unanswered(_, why), _) => {
            let text = format!("A question went without an answer: {why}. F5 asks again.");
            say(ui, text);
        }
    }
    if let Some(Next::NotSent(why)) = results.list.as_ref().map(|list| &list.next) {
        say(ui, format!("No more rows: {why}"));
    }
    if let Some(why) = &model.engine.no_status {
        say(ui, format!("{why}. It is asked for again by itself."));
    }
    if let Some([line, more]) = says::not_started_here(&model.search, &model.engine) {
        say(ui, line.into()).on_hover_text(more);
    }
}

/// That the list on the screen comes from an index that was not whole, by its own answer:
/// a later status may say otherwise of the index, and is in the bar at the bottom. A
/// click on the line opens the panel.
fn partial(model: &Model, ui: &mut Ui, out: &mut Vec<Message>) {
    let list = model.results.list.as_ref();
    let Some(trust) = list.map(|list| &list.source) else {
        return;
    };
    if trust.status == Status::Complete {
        return;
    }
    let reasons = trust.reasons.iter();
    let reasons: Vec<String> = reasons.map(|why| says::reason(*why, trust)).collect();
    let text = format!("This list is partial. {}", reasons.join(" "));
    let label = Label::new(RichText::new(text).color(look::tone(ui, Tone::Warn)))
        .truncate()
        .sense(egui::Sense::click());
    let opens_panel = ui
        .add(label)
        .on_hover_text("Open the index panel (Ctrl+I)")
        .clicked();
    if opens_panel && !model.screen.is_panel_open {
        out.push(Message::PanelToggled);
    }
}
