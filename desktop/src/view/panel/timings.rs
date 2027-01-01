//! The panel's part about what the last questions took.

use egui::Ui;

use super::{measured, title};
use crate::app::Window;
use crate::figures::{REMEMBERED, Spread};
use crate::format;

pub(super) fn timings(window: &Window, ui: &mut Ui) {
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
