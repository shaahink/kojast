//! The panel's part about the index: its state, why it is partial, and its figures.

use egui::{Label, RichText, Ui};

use super::{figure, measured, title};
use crate::app::Window;
use crate::engine::Seen;
use crate::engine::answers::Completeness;
use crate::engine::link::Whose;
use crate::format;
use crate::pace;
use crate::says;
use crate::view::look::{self, Tone};
use crate::view::status_bar;

pub(super) fn index(window: &Window, seen: &Seen, ui: &mut Ui) {
    let report = &seen.report;
    let trust = &report.trust;
    title(ui, "Index");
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
