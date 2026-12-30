//! The Kojast desktop window: a native search window over a running engine.
//!
//! The window is a client. It starts `kojast watch` as a child, or asks an engine that
//! already serves the folder, and shows what the engine answers; it holds no index and
//! decides no match. What it does itself is said on the screen where it does it.
//!
//! The parts that decide are apart from the parts that draw, and have the tests:
//!
//! | Module | Does |
//! |---|---|
//! | `args.rs` | The command line |
//! | `query.rs` | The line of a search, how many rows are asked for, what a search marks in a name, what the engine does not do with a text |
//! | `answers.rs` | What the engine's lines say |
//! | `listing.rs` | The rows held, and which orders the window may give them |
//! | `pace.rs` | How often the window asks by itself |
//! | `health.rs` | The length of the first scan, and losses of events, told from a run of answers |
//! | `figures.rs` | The timings of the last questions |
//! | `format.rs` | Counts, sizes, times and names as text |
//! | `script.rs` | A script of key presses, for measuring |
//! | `link.rs` | The two ways to an engine |
//! | `process.rs`, `process/` | The memory and processor time of a process |
//! | `worker.rs` | The thread that talks to the engine |
//! | `window.rs`, `window/` | The window itself: what is drawn, and the keys |
//!
//! Drawn by egui through `eframe`, with OpenGL. Nothing is painted while nothing changes.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod answers;
mod args;
mod figures;
mod format;
mod health;
mod link;
mod listing;
mod pace;
mod process;
mod query;
mod says;
mod script;
mod window;
mod worker;

use eframe::egui;

fn main() -> eframe::Result {
    let args = args::parse(std::env::args_os().skip(1));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Kojast")
            .with_inner_size([1180.0, 720.0])
            .with_min_inner_size([640.0, 360.0]),
        renderer: eframe::Renderer::Glow,
        // A frame is given to the system when it is drawn, without waiting for the
        // display's next refresh: else every answer would wait for the frame of its key
        // to be shown first. The window paces its frames itself (`pace::frame_waits`).
        glow_options: eframe::egui_glow::GlowConfiguration {
            vsync: false,
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        "Kojast",
        options,
        Box::new(move |creation| Ok(Box::new(window::Window::new(creation, args)))),
    )
}
