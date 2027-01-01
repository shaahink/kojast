//! The panel's part about what the last questions took.

use egui::Ui;

use super::{measured, title};
use crate::figures::{REMEMBERED, Spread, Timing};
use crate::format;
use crate::model::Model;

/// What the last search that a key asked for took, and the spread of the last ones.
pub(super) fn show(model: &Model, ui: &mut Ui) {
    title(ui, "Timing");
    let figures = &model.results.figures;
    let Some(last) = figures.last() else {
        ui.weak("No search was asked by a key yet.");
        return;
    };
    ui.weak("The last search that a key asked for:");
    of_the_last(model, last, ui);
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
        figures.count()
    ));
    measured(model, ui, "Engine", spread(figures.round_trips()), "");
    measured(model, ui, "Key to screen", spread(figures.to_screen()), "");
}

/// The four parts of the way from a key to the screen.
fn of_the_last(model: &Model, last: &Timing, ui: &mut Ui) {
    measured(
        model,
        ui,
        "Before asking",
        format::span(last.waited),
        "From the frame that read the key until the question was written to the engine: \
         the window's own thread, and any question that was still being answered.",
    );
    measured(
        model,
        ui,
        "Engine",
        format::span(last.round_trip),
        "From the question being written until the first byte of the answer, as this \
         window sees it: the engine's work and the way there and back. The engine does not \
         say how long it took itself.",
    );
    measured(
        model,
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
        model,
        ui,
        "Key to screen",
        last.to_screen.map_or("…".to_string(), format::span),
        "From the frame that read the key to the frame after the one that drew the rows: \
         by then the rows had been given to the display. What the display adds after that \
         is not seen from here.",
    );
}
