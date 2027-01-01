//! The bar at the top, with the search box and what the answer under it is; the bar at
//! the bottom, with the state of the index in one line; and the page of help.

use egui::{Align, Label, Layout, RichText, TextEdit, Ui};
use kojast::View;

use super::look::{self, Tone};
use super::table::Act;
use super::{NOTE_STAYS, Phase, Window};
use crate::engine::answers::{Code, Completeness, State};
use crate::engine::{BUSY_ASKS_AGAIN, List};
use crate::format;
use crate::query;
use crate::says::{self, More, Shown};

/// After how long without an answer the window says that it waits.
const SAYS_IT_WAITS: u128 = 400;

/// The search box, the view, and what the list under them is.
pub fn top(window: &mut Window, ui: &mut Ui, copies: bool) {
    let has_engine = matches!(window.phase, Phase::Connecting | Phase::Running);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .button("?")
                .on_hover_text("What this searches, and the keys (F1)")
                .clicked()
            {
                window.is_help_open = !window.is_help_open;
            }
            let tidy = ui
                .selectable_label(window.view == View::Tidy, "Tidy")
                .on_hover_text(
                    "The engine's tidy view: leaves out what tools make and keep for \
                 themselves (histories, installed packages, build output, caches), a \
                 folder with everything below it. What it leaves out is counted. (Ctrl+T)",
                );
            if tidy.clicked() {
                window.view = View::Tidy;
            }
            let all = ui
                .selectable_label(window.view == View::All, "All")
                .on_hover_text("Every entry of the index (Ctrl+T)");
            if all.clicked() {
                window.view = View::All;
            }
            let hint = match &window.engine {
                Some(engine) => format!(
                    "Search the names below {}",
                    window
                        .steady
                        .figure(format::plain(&engine.root.to_string_lossy()))
                ),
                None => "Search names".to_string(),
            };
            let search = TextEdit::singleline(&mut window.text)
                .hint_text(hint)
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(8, 6))
                .font(egui::FontId::proportional(15.0));
            let output = ui.add_enabled_ui(has_engine, |ui| search.show(ui)).inner;
            // The keyboard is the search box's whenever there is something to search:
            // typing searches, whatever was clicked before.
            if has_engine && !window.is_help_open && !output.response.has_focus() {
                output.response.request_focus();
            }
            // The key for copying copies what is selected in the box; with nothing
            // selected there, the path of the row that is picked.
            let selects = output.cursor_range.is_some_and(|range| !range.is_empty());
            if let (true, false, Some(at)) = (copies, selects, window.picked) {
                window.act(ui.ctx(), at, Act::CopyPath);
            }
        });
    });
    if !has_engine {
        return;
    }
    result_line(window, ui);
    warnings(window, ui);
}

/// What can still be loaded of a list.
fn more_of(window: &Window, list: &List) -> More {
    let held = list.listing.len();
    if held as u64 >= list.total {
        More::AllHeld
    } else if window.no_more.is_some() {
        More::EngineRefuses
    } else if query::more_rows(held, list.limit, list.total as usize).is_none() {
        More::WindowFull
    } else {
        More::AsScrolled
    }
}

/// What is on the screen of a list, for the sentences about it.
fn shown<'a>(window: &Window, list: &'a List) -> Shown<'a> {
    Shown {
        text: &list.asked.text,
        total: list.total,
        held: list.listing.len(),
        hidden: list.hidden,
        order: list.order,
        chosen: list.asked.order,
        more: more_of(window, list),
    }
}

/// How many match and in which order. Of a list that is still shown because the engine
/// refused the text after it, also whose rows they are.
pub(super) fn list_line(window: &Window, list: &List) -> String {
    let shown = shown(window, list);
    let text = format!("{} · {}", says::counts(&shown), says::order(&shown));
    if window.refused.is_some() && !window.is_current(list) {
        return format!("{} · {text}", says::earlier(&list.asked.text));
    }
    text
}

/// One line: how many match and in which order, and at the right what the answer took.
fn result_line(window: &Window, ui: &mut Ui) {
    ui.horizontal(|ui| {
        let Some(list) = &window.list else {
            let text = match (&window.refused, &window.phase) {
                (Some(_), _) => "No answer to this search",
                (None, Phase::Connecting) => "Finding or starting the engine",
                (None, _) => "Waiting for the first answer",
            };
            ui.weak(text);
            return;
        };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(timing) = window.figures.last() {
                let to_screen = timing.to_screen.map(format::span);
                let text = format!(
                    "engine {} · key to screen {}",
                    window.steady.figure(format::span(timing.round_trip)),
                    window.steady.figure(to_screen.as_deref().unwrap_or("…"))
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
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let text = list_line(window, list);
                // A list that answers an earlier text is still on the screen while the
                // answer to this one is on its way, or after the engine refused this one.
                let text = if window.is_current(list) {
                    RichText::new(text)
                } else {
                    RichText::new(text).weak()
                };
                ui.add(Label::new(text).truncate());
            });
        });
    });
}

/// The lines that are there only when there is something to say: that the list comes
/// from an index that was not whole, that the engine does not answer, and what of the text
/// the engine takes as plain letters.
fn warnings(window: &mut Window, ui: &mut Ui) {
    let warn = look::tone(ui, Tone::Warn);
    let mut opens_panel = false;
    // Of the list on the screen, by its own answer: a later status may say otherwise of
    // the index, and is in the bar at the bottom.
    if let Some(trust) = window.list.as_ref().map(|list| &list.trust)
        && trust.completeness != Completeness::Complete
    {
        let reasons: Vec<String> = trust
            .reasons
            .iter()
            .map(|word| says::reason(word, trust))
            .collect();
        let text = format!("This list is partial. {}", reasons.join(" "));
        let label = Label::new(RichText::new(text).color(warn))
            .truncate()
            .sense(egui::Sense::click());
        opens_panel = ui
            .add(label)
            .on_hover_text("Open the index panel (Ctrl+I)")
            .clicked();
    }
    if opens_panel && !window.is_panel_open {
        window.toggle_panel();
    }
    let not_arranged = window.list.as_ref().and_then(|list| {
        // Only of a list that answers what is chosen now.
        let is_current = window.is_current(list);
        says::not_arranged(&shown(window, list)).filter(|_| is_current)
    });
    if let Some(text) = not_arranged {
        ui.add(Label::new(RichText::new(text).color(warn)).truncate());
    }
    if let Some(since) = window.waiting_since
        && since.elapsed().as_millis() >= SAYS_IT_WAITS
    {
        let text = format!(
            "The engine has not answered for {} s. The list below answers an earlier \
             question.",
            since.elapsed().as_secs().max(1)
        );
        ui.colored_label(warn, text);
    }
    // With no list the refusal has the page in the middle.
    if let (Some((text, refusal)), Some(_)) = (&window.refused, &window.list) {
        let asked = match refusal.code {
            Some(Code::Busy) => 1 + BUSY_ASKS_AGAIN,
            _ => 1,
        };
        let text = says::refused(text, refusal, asked);
        ui.add(Label::new(RichText::new(text).color(warn)).truncate())
            .on_hover_text("The rows below are still those of the search before it.");
    }
    if let Some(why) = &window.unanswered {
        let text = format!("A question went without an answer: {why}. F5 asks again.");
        ui.add(Label::new(RichText::new(text).color(warn)).truncate());
    }
    if let Some(why) = &window.no_more {
        let text = format!("No more rows: {why}");
        ui.add(Label::new(RichText::new(text).color(warn)).truncate());
    }
    // Not under an engine whose answers say how it read the text: it takes no sign for
    // plain letters in silence. Of what is typed, so that the line does not come and go
    // with each answer.
    let says_how_read = window.list.as_ref().is_some_and(|list| list.says_how_read);
    for hint in query::plain_letters(&window.text, says_how_read) {
        ui.add(Label::new(RichText::new(hint.says()).color(warn)).truncate());
    }
}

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
        match (&window.phase, &window.seen) {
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
                if let (State::Scanning, Some(rate)) = (&trust.state, window.health.rate) {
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
                    Some(usage) => window.steady.figure(format::size(usage.private)),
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
                .selectable_label(window.is_panel_open, "Index")
                .on_hover_text("Everything about the index and the timings (Ctrl+I)");
            clicked |= index.clicked();
            // A note stays for a time: whether a picture has it differs from run to run.
            let stays = |at: &std::time::Instant| !window.steady.0 && at.elapsed() < NOTE_STAYS;
            let note = window.note.as_ref().filter(|(_, at)| stays(at));
            match (note, &window.list) {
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
            window.toggle_panel();
        }
    });
}

/// The whole path of the row that is picked, or how old the list is.
fn picked_line(window: &Window, list: &List) -> String {
    let picked = window.picked.and_then(|at| list.listing.row(at));
    match picked {
        Some(row) => {
            // The root is a path of this machine; what is below it is the row's own.
            let root = window.steady.figure(list.root.to_string_lossy());
            let path = std::path::Path::new(&root).join(&row.path);
            format::plain(&path.to_string_lossy()).into_owned()
        }
        None => {
            let age = list.age_seconds + list.made.elapsed().as_secs() as i64;
            let when = format!(
                "{} ({})",
                format::clock(list.taken_at, &format::local()),
                format::ago(age)
            );
            format!("index right as of {}", window.steady.figure(when))
        }
    }
}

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
below one folder, more than one root. Such signs are searched for as plain letters,
and the window says so under the search box.";

const KEYS: &str = "\
type             search; the keyboard is always the search box's
Up Down          pick a row            PgUp PgDn    a page
Ctrl+Home / End  first / last loaded row
Enter            open                  Ctrl+Enter   show in its folder
Ctrl+C           copy the path         Ctrl+Shift+C copy the name
Esc              empty the search box  F5           ask again
Ctrl+T           all / tidy            Ctrl+I       the index panel
F1               this page             right click  the same for a row";

/// What the window searches and does not, and its keys.
pub fn help(window: &mut Window, ctx: &egui::Context) {
    let mut is_open = true;
    egui::Window::new("What this window searches")
        .open(&mut is_open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            for (title, text) in [
                ("Searching", SEARCHES),
                ("Not yet", NOT_YET),
                ("Keys", KEYS),
            ] {
                ui.strong(title);
                ui.add(Label::new(RichText::new(text).monospace().size(12.0)).extend());
                ui.add_space(8.0);
            }
        });
    if !is_open {
        window.is_help_open = false;
    }
}
