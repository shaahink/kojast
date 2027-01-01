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
//! | `listing.rs` | The rows held, and which orders the window may give them |
//! | `pace.rs` | How often the window asks by itself |
//! | `health.rs` | The length of the first scan, and losses of events, told from a run of answers |
//! | `figures.rs` | The timings of the last questions |
//! | `format.rs` | Counts, sizes, times and names as text |
//! | `script.rs`, `script/` | A script of key presses, for measuring and for pictures: its lines, the one that plays it, a picture as a file |
//! | `process.rs`, `process/` | The memory and processor time of a process |
//! | `engine.rs`, `engine/` | The engine's side: the thread that talks to it, the two ways to it, and what its lines say |
//! | `settings.rs` | What is kept from one start to the next, and its file |
//! | `model.rs`, `model/` | What the window holds that decides what it draws: plain data in five parts |
//! | `message.rs` | What can happen to the window, and what it then does outside itself |
//! | `update.rs`, `update/` | Every decision: a message changes the model and asks for effects |
//! | `keys.rs` | The keys, in one table, and their lines on the page of help |
//! | `view.rs`, `view/` | What is drawn: the two bars, the list and the pages in its place, the panel about the index, the page of help |
//! | `platform.rs`, `platform/` | What the window asks of the system: a file opened, a folder shown, where settings are kept |
//! | `app.rs` | The window itself: a frame, and the effects carried out |
//!
//! Laid out by egui and drawn on the processor by `egui_cpu`, without a graphics driver.
//! Nothing is drawn while nothing changes, and then only what changed.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

/// The version of this program, which is that of the repository (`docs/versions.md`).
const VERSION: &str = env!("CARGO_PKG_VERSION");

use crate::engine::link;
use crate::platform::instance::{self, Ask, First, Role, What};

mod app;
mod args;
mod engine;
mod figures;
mod format;
mod health;
mod keys;
mod listing;
mod message;
mod model;
mod pace;
mod platform;
mod process;
mod query;
mod says;
mod script;
mod settings;
mod update;
mod view;

fn main() -> Result<(), egui_cpu::AppError> {
    let (args, wrong) = args::parse(std::env::args_os().skip(1));
    let settings = settings::of(&args);
    let Some(first) = first(&args, wrong.is_some(), &settings) else {
        return Ok(());
    };
    let is_away = args.starts_away(&settings.kept.root);
    let place = settings.kept.place;
    let (width, height) = place.map_or((1180.0, 720.0), |place| place.size);
    let viewport = egui::ViewportBuilder::default()
        .with_title("Kojast")
        .with_visible(!is_away)
        .with_inner_size([width, height])
        .with_maximized(place.is_some_and(|place| place.is_maximized))
        .with_min_inner_size([640.0, 360.0]);
    let config = egui_cpu::Config::new().with_viewport_builder(viewport);
    // Made once: the closure is asked for the window when the system is ready for one.
    let mut given = Some((args, wrong, settings, first));
    egui_cpu::run_app(config, move |ctx| {
        let (args, wrong, settings, first) = given.take().unwrap_or_else(|| {
            let wrong = Some("the window was made twice".into());
            (
                args::Args::default(),
                wrong,
                settings::Opened::default(),
                None,
            )
        });
        app::App::new(&ctx, args, wrong, settings).with_tray(first)
    })
}

/// The place of the one Kojast with these settings. `None` if another has it and was told
/// what this start was for. A script, a window that says what is wrong with its command
/// line, and one that is to run beside others have no such place. Nor has one whose place
/// cannot be known: it runs beside any other.
fn first(args: &args::Args, is_wrong: bool, settings: &settings::Opened) -> Option<Option<First>> {
    let is_alone = args.script.is_some() || args.new_instance || is_wrong;
    let Some(file) = settings.engines.as_ref().filter(|_| !is_alone) else {
        return Some(None);
    };
    let ask = Ask {
        what: args.what.clone(),
        root: args
            .root
            .as_ref()
            .and_then(|root| std::path::absolute(root).ok()),
    };
    match instance::take(file, &ask) {
        Ok(Role::Second) => None,
        // No window runs. An engine of an earlier one may.
        Ok(Role::First(_)) if ask.what == What::Quit => {
            let left = link::end_left(file);
            let lives = left.iter().any(Result::is_err);
            for line in left {
                match line {
                    Ok(line) => println!("kojast-desktop: {line}"),
                    Err(line) => eprintln!("kojast-desktop: {line}"),
                }
            }
            if lives {
                // Whoever asked for the end is told that it did not come.
                std::process::exit(1);
            }
            None
        }
        Ok(Role::First(first)) => Some(Some(first)),
        Err(why) if ask.what == What::Quit => {
            eprintln!("kojast-desktop: {why}; nothing was ended");
            std::process::exit(1);
        }
        Err(why) => {
            eprintln!("kojast-desktop: {why}; this window runs beside any other");
            Some(None)
        }
    }
}
