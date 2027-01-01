//! The panel's part about the memory and the processor time of both processes.

use std::time::Duration;

use egui::Ui;

use super::{figure, measured, title};
use crate::engine::Seen;
use crate::format;
use crate::model::Model;
use crate::process::Usage;

/// Where the figures of memory come from.
const SOURCE: &str = "Read from the system when the status was last asked. Private: memory that \
                      is the process's alone. In use: what of all its memory is in real memory \
                      now (the working set, or the resident set).";

/// The memory of a process. The most it ever was stands beside the figure it is the most
/// of.
fn of(usage: &Usage) -> String {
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
}

/// How much of one processor a process used between two answers to status.
fn share(share: Option<(Duration, Duration)>) -> String {
    match share {
        Some((busy, of)) => format!(
            "{} of one processor over the last {}",
            format::share(busy, of),
            format::span(of)
        ),
        None => "not known yet".to_string(),
    }
}

/// The memory and the processor time of the engine and of the window.
pub(super) fn show(model: &Model, seen: &Seen, ui: &mut Ui) {
    title(ui, "Memory and processor");
    let health = &model.engine.health;
    match &seen.engine {
        Some(usage) => {
            measured(model, ui, "Engine", of(usage), SOURCE);
            let entries = seen.report.entries() as u64;
            if let Some(each) = format::per_entry(usage.private, entries) {
                measured(
                    model,
                    ui,
                    "For each entry",
                    format!("{} bytes", format::count(each)),
                    "The engine's private memory divided by its entries: everything the \
                     process holds, not the index alone.",
                );
            }
            measured(
                model,
                ui,
                "Engine works",
                share(health.engine_share),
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
            measured(model, ui, "Window", of(usage), SOURCE);
            measured(
                model,
                ui,
                "Window works",
                share(health.window_share),
                "Processor time of this window's process between the last two answers to status.",
            );
        }
        None => figure(ui, "Window", "not known", "The system did not say."),
    }
}
