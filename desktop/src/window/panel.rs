//! The panel about the index: which engine answers, the state of its index and why it is
//! partial, the paths something is wrong with, the memory of both processes, and what
//! the last questions took. Every figure says where it comes from: the engine's own
//! answer, or something this window measured.

use std::time::Duration;

use egui::{Label, RichText, Ui};
use kojast::Problems;

use super::look::{self, Tone};
use super::{Window, bars};
use crate::engine::answers::Completeness;
use crate::engine::link::Whose;
use crate::engine::{PROBLEMS_NAMED, Seen};
use crate::figures::{REMEMBERED, Spread};
use crate::format;
use crate::message::Message;
use crate::pace;
use crate::process::Usage;
use crate::says;

/// Draws the panel.
pub fn show(window: &mut Window, ui: &mut Ui) {
    let mut names_all = false;
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            engine(window, ui);
            let Some(seen) = window.model.engine.seen.as_deref() else {
                ui.add_space(10.0);
                if window.model.engine.which.is_some() {
                    ui.weak("The engine has not answered a status yet.");
                }
                timings(window, ui);
                return;
            };
            index(window, seen, ui);
            names_all = problems(window, seen, ui);
            memory(window, seen, ui);
            timings(window, ui);
        });
    if names_all {
        window.send(Message::AllProblemsWished);
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    ui.strong(text);
}

/// A figure that differs from run to run, which a script can have drawn as a fixed word.
fn measured(window: &Window, ui: &mut Ui, name: &str, value: impl Into<String>, source: &str) {
    figure(ui, name, window.model.screen.steady.figure(value), source);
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

fn engine(window: &Window, ui: &mut Ui) {
    ui.strong("Engine");
    let Some(engine) = &window.model.engine.which else {
        ui.weak("None.");
        return;
    };
    measured(
        window,
        ui,
        "Root",
        format::plain(&engine.root.to_string_lossy()),
        "The engine's first line, or the folder that was asked for.",
    );
    match &engine.whose {
        Whose::Own { program, process } => {
            measured(
                window,
                ui,
                "Whose",
                format!("this window's own, process {process}"),
                "Started by this window as kojast watch, asked over its input and output. \
                 It ends when the window closes.",
            );
            measured(
                window,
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
    figure(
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

fn index(window: &Window, seen: &Seen, ui: &mut Ui) {
    let report = &seen.report;
    let trust = &report.trust;
    title(ui, "Index");
    let (word, meaning) = says::state(&trust.state);
    ui.horizontal(|ui| {
        look::dot(ui, bars::tone_of(&trust.state, &trust.completeness));
        ui.label(RichText::new(word).strong());
        ui.label(match &trust.completeness {
            Completeness::Complete => "complete",
            Completeness::Partial => "partial",
            Completeness::Other(word) => word.as_str(),
        });
    });
    ui.add(Label::new(RichText::new(meaning).weak()).wrap());
    for word in &trust.reasons {
        let text = says::reason(word, trust);
        ui.add(Label::new(RichText::new(text).color(look::tone(ui, Tone::Warn))).wrap());
    }
    if trust.completeness == Completeness::Complete {
        ui.add(
            Label::new(
                RichText::new(
                    "Complete: the engine knows of no folder it could not list or watch, \
                     and of nothing that waits.",
                )
                .weak(),
            )
            .wrap(),
        );
    }
    let from_status = "From the engine's answer to status.";
    figure(ui, "Entries", format::count(report.entries), from_status);
    if let Some(rate) = window
        .model
        .engine
        .health
        .rate
        .filter(|_| trust.state == crate::engine::answers::State::Scanning)
    {
        measured(
            window,
            ui,
            "Scanning",
            format!("{} entries a second", format::count(rate)),
            "The growth of the number of entries between the last two answers to status. \
             The engine does not know how many there will be, so there is no share done.",
        );
    }
    if let Some(pending) = trust.pending {
        figure(
            ui,
            "Waiting",
            format::count(pending),
            "Folders to be listed again and batches of events not yet applied, from the \
             engine's answer.",
        );
    }
    figure(
        ui,
        "Events applied",
        format::count(report.events),
        "Changes the system reported and the engine applied since it started, from its \
         answer.",
    );
    let lost = match (
        report.lost,
        window.model.engine.health.losses.recovering_since(),
        window.model.engine.health.losses.last(),
    ) {
        (0, _, _) => "none".to_string(),
        (lost, Some(since), _) => format!(
            "{}; recovering for {}",
            format::count(lost),
            format::span(since.elapsed())
        ),
        (lost, None, Some(recovery)) => format!(
            "{}; the last was recovered within {}",
            format::count(lost),
            format::span(recovery.took)
        ),
        (lost, None, None) => format!(
            "{}; all recovered before this window looked",
            format::count(lost)
        ),
    };
    measured(
        window,
        ui,
        "Events lost",
        lost,
        "How often the system dropped events, from the engine's answer; the engine then \
         lists the folders again. The time to recover is measured by this window between \
         its questions, so it is no finer than they are.",
    );
    let scanned = match (&seen.scanned, &window.model.engine.which) {
        (Some(scanned), _) => {
            let (middle, either_way) = scanned.middle();
            format!("{} ± {}", format::span(middle), format::span(either_way))
        }
        (None, Some(engine)) if engine.whose == Whose::Served => {
            "not known: the engine ran before this window".to_string()
        }
        (None, _) if trust.state == crate::engine::answers::State::Scanning => {
            "not over".to_string()
        }
        (None, _) => "not known".to_string(),
    };
    measured(
        window,
        ui,
        "First scan took",
        scanned,
        "Measured by this window, of its own engine only: from the engine's first line to \
         between the last answer that said scanning and the first that did not. The engine \
         does not say it.",
    );
    let every = pace::status_every(Some(&trust.state), window.model.screen.attention);
    ui.add(
        Label::new(
            RichText::new(format!(
                "Status is asked every {} while the window is {}; it costs the engine one \
                 short answer.",
                format::span(every),
                match window.model.screen.attention {
                    pace::Attention::Focused => "in front",
                    pace::Attention::Background => "behind others",
                    pace::Attention::Hidden => "not seen",
                }
            ))
            .weak()
            .small(),
        )
        .wrap(),
    );
}

fn problems(window: &Window, seen: &Seen, ui: &mut Ui) -> bool {
    let trust = &seen.report.trust;
    let lists: [(&str, &str, Option<&Problems>); 3] = [
        (
            "Folders not watched",
            "Changes in them are not seen.",
            trust.unwatched.as_ref(),
        ),
        (
            "Folders not listed",
            "The system refused to list them; what is in them is not in the index.",
            Some(&trust.refused),
        ),
        (
            "Entries not read",
            "Something else went wrong with them.",
            Some(&trust.failed),
        ),
    ];
    if lists
        .iter()
        .all(|(_, _, list)| list.is_none_or(|list| list.count == 0))
    {
        return false;
    }
    title(ui, "Problems");
    let mut names_all = false;
    for (name, meaning, list) in lists {
        let Some(list) = list.filter(|list| list.count > 0) else {
            continue;
        };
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
                    if !window.model.engine.names_all_problems && seen.problems == PROBLEMS_NAMED {
                        names_all |= ui.link("Name all").clicked();
                    }
                });
            }
        });
    }
    names_all
}

fn memory(window: &Window, seen: &Seen, ui: &mut Ui) {
    title(ui, "Memory and processor");
    let source = "Read from the system when the status was last asked. Private: memory that \
                  is the process's alone. In use: what of all its memory is in real memory \
                  now (the working set, or the resident set).";
    let of = |usage: &Usage| {
        // The most it ever was stands beside the figure it is the most of.
        let most = |peak: Option<u64>| match peak {
            Some(peak) => format!(" (at most {})", format::size(peak)),
            None => String::new(),
        };
        let (private, resident) = match usage.peak_private {
            Some(_) => (most(usage.peak_private), String::new()),
            None => (String::new(), most(usage.peak_resident)),
        };
        format!(
            "{}{private} private · {}{resident} in use",
            format::size(usage.private),
            format::size(usage.resident)
        )
    };
    let share = |share: Option<(Duration, Duration)>| match share {
        Some((busy, of)) => format!(
            "{} of one processor over the last {}",
            format::share(busy, of),
            format::span(of)
        ),
        None => "not known yet".to_string(),
    };
    match &seen.engine {
        Some(usage) => {
            measured(window, ui, "Engine", of(usage), source);
            if let Some(each) = format::per_entry(usage.private, seen.report.entries) {
                measured(
                    window,
                    ui,
                    "For each entry",
                    format!("{} bytes", format::count(each)),
                    "The engine's private memory divided by its entries: everything the \
                     process holds, not the index alone.",
                );
            }
            measured(
                window,
                ui,
                "Engine works",
                share(window.model.engine.health.engine_share),
                "Processor time of the engine's process between the last two answers to status.",
            );
        }
        None => figure(
            ui,
            "Engine",
            "not known",
            "The engine is not this window's own and does not say which process it is.",
        ),
    }
    match &seen.window {
        Some(usage) => {
            measured(window, ui, "Window", of(usage), source);
            measured(
                window,
                ui,
                "Window works",
                share(window.model.engine.health.window_share),
                "Processor time of this window's process between the last two answers to status.",
            );
        }
        None => figure(ui, "Window", "not known", "The system did not say."),
    }
}

fn timings(window: &Window, ui: &mut Ui) {
    title(ui, "Timing");
    let Some(last) = window.model.results.figures.last() else {
        ui.weak("No search was asked by a key yet.");
        return;
    };
    ui.weak("The last search that a key asked for:");
    measured(
        window,
        ui,
        "Before asking",
        format::span(last.waited),
        "From the frame that read the key until the question was written to the engine: \
         the window's own thread, and any question that was still being answered.",
    );
    measured(
        window,
        ui,
        "Engine",
        format::span(last.round_trip),
        "From the question being written until the first byte of the answer, as this \
         window sees it: the engine's work and the way there and back. The engine does not \
         say how long it took itself.",
    );
    measured(
        window,
        ui,
        "Reading",
        format!(
            "{} for {} rows in {}",
            format::span(last.read),
            format::count(last.rows as u64),
            format::size(last.bytes as u64)
        ),
        "Taking the rest of the answer and reading its rows, and arranging them if the \
         order is this window's.",
    );
    measured(
        window,
        ui,
        "Key to screen",
        last.to_screen.map_or("…".to_string(), format::span),
        "From the frame that read the key to the frame after the one that drew the rows: \
         by then the rows had been given to the display. What the display adds after that \
         is not seen from here.",
    );
    let spread = |spread: Option<Spread>| match spread {
        Some(spread) => format!(
            "{} · {} · {}",
            format::span(spread.fastest),
            format::span(spread.median),
            format::span(spread.slowest)
        ),
        None => "…".to_string(),
    };
    ui.add_space(4.0);
    ui.weak(format!(
        "The last {} such searches (at most {REMEMBERED}): fastest · median · slowest",
        window.model.results.figures.count()
    ));
    measured(
        window,
        ui,
        "Engine",
        spread(window.model.results.figures.round_trips()),
        "",
    );
    measured(
        window,
        ui,
        "Key to screen",
        spread(window.model.results.figures.to_screen()),
        "",
    );
}
