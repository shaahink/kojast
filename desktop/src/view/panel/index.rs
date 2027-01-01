//! The panel's part about the index: its state, why it is partial, and its figures.

use egui::{Label, RichText, Ui};

use super::{figure, measured, title};
use crate::engine::Seen;
use crate::engine::answers::{Completeness, Report, State, Trust};
use crate::engine::link::Whose;
use crate::format;
use crate::model::Model;
use crate::pace;
use crate::says;
use crate::view::look::{self, Tone};
use crate::view::status_bar;

/// The state of the index and its figures, as the last status said them.
pub(super) fn show(model: &Model, seen: &Seen, ui: &mut Ui) {
    let report = &seen.report;
    title(ui, "Index");
    state(&report.trust, ui);
    figures(model, report, ui);
    measured(
        model,
        ui,
        "Events lost",
        lost(model, report),
        "How often the system dropped events, from the engine's answer; the engine then \
         lists the folders again. The time to recover is measured by this window between \
         its questions, so it is no finer than they are.",
    );
    measured(
        model,
        ui,
        "First scan took",
        scanned(model, seen),
        "Measured by this window, of its own engine only: from the engine's first answer to \
         between the last answer that said scanning and the first that did not. The engine \
         does not say it.",
    );
    asked_every(model, &report.trust, ui);
}

/// The state in a word, what it means, and why the index is partial if it is.
fn state(trust: &Trust, ui: &mut Ui) {
    let (word, meaning) = says::state(&trust.state);
    ui.horizontal(|ui| {
        look::dot(ui, status_bar::tone_of(&trust.state, &trust.completeness));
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
        let text = "Complete: the engine knows of no folder it could not list or watch, \
                    and of nothing that waits.";
        ui.add(Label::new(RichText::new(text).weak()).wrap());
    }
}

/// What the engine counts: entries, what waits, and the events it applied.
fn figures(model: &Model, report: &Report, ui: &mut Ui) {
    let trust = &report.trust;
    let from_status = "From the engine's answer to status.";
    figure(ui, "Entries", format::count(report.entries), from_status);
    let rate = model.engine.health.rate;
    if let Some(rate) = rate.filter(|_| trust.state == State::Scanning) {
        measured(
            model,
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
}

/// How often events were lost, and how the engine recovered.
fn lost(model: &Model, report: &Report) -> String {
    let losses = &model.engine.health.losses;
    match (report.lost, losses.recovering_since(), losses.last()) {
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
    }
}

/// How long the first scan took, if this window saw it.
fn scanned(model: &Model, seen: &Seen) -> String {
    match (&seen.scanned, &model.engine.which) {
        (Some(scanned), _) => {
            let (middle, either_way) = scanned.middle();
            format!("{} ± {}", format::span(middle), format::span(either_way))
        }
        (None, Some(engine)) if engine.whose == Whose::Served => {
            "not known: the engine ran before this window".to_string()
        }
        (None, _) if seen.report.trust.state == State::Scanning => "not over".to_string(),
        (None, _) => "not known".to_string(),
    }
}

/// How often the status is asked for, which depends on how much of the window is seen.
fn asked_every(model: &Model, trust: &Trust, ui: &mut Ui) {
    let attention = model.screen.attention;
    let every = pace::status_every(Some(&trust.state), attention);
    let text = format!(
        "Status is asked every {} while the window is {}; it costs the engine one \
         short answer.",
        format::span(every),
        match attention {
            pace::Attention::Focused => "in front",
            pace::Attention::Background => "behind others",
            pace::Attention::Hidden => "not seen",
        }
    );
    ui.add(Label::new(RichText::new(text).weak().small()).wrap());
}
