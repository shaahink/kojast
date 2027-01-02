//! The model: everything the window holds that decides what it draws. Plain data in five
//! parts, which the update changes and the views read. It holds no channel, no thread, no
//! file and nothing of the toolkit's drawing.
//!
//! **The bounds.** Whatever the model holds of which there can be many has a most:
//!
//! | Held | In | At most | By |
//! |---|---|---|---|
//! | Rows of the list | `results.list` | 100,000 | `query::MOST_ROWS`: more are never asked for |
//! | Timings of the last searches | `results.figures` | 200 | `figures::REMEMBERED`: the oldest is forgotten |
//! | Words of the search, to mark them | `results.words` | as many as the text has | each answer replaces them |
//! | How the last question for rows ended | `results.last` | 1 | each takes the place of the one before |
//! | Notes in the bar at the bottom | `screen.note` | 1 | each takes the place of the one before |
//! | Starts of an engine that ended | `engine.starts` | 5 | `model/engine::MOST_STARTS`: after them it is not started again by itself |
//! | Folders that engines serve | `engine.served` | as many as there are engines | asked for once |
//! | Paths of the engine's problems | `engine.seen` | 200 of each kind | `engine::PROBLEMS_NAMED`, until every path is asked for by a click: then as many as the engine names |

use std::time::{Duration, Instant};

use crate::settings::Opened;

pub mod engine;
pub mod results;
pub mod screen;
pub mod search;
pub mod settings;

pub use engine::{Engine, Health, Phase, Restarts};
pub use results::{Last, Results, Scroll};
pub use screen::{NOTE_STAYS, Screen};
pub use search::Search;
pub use settings::Settings;

/// The whole of it: the five parts and nothing else.
pub struct Model {
    /// What is typed and chosen.
    pub search: Search,
    /// The list, and where one is in it.
    pub results: Results,
    /// What the engine said of itself.
    pub engine: Engine,
    /// What is open on the screen.
    pub screen: Screen,
    /// What is kept from one start to the next.
    pub settings: Settings,
}

impl Model {
    /// A window that has no engine yet. `search` names the program and, if the command line
    /// did, the folder; `message` is what was wrong with the command line, if anything was.
    pub fn new(search: Search, message: Option<String>) -> Self {
        Model {
            search,
            results: Results::default(),
            engine: Engine::default(),
            screen: Screen {
                message,
                ..Screen::default()
            },
            settings: Settings::default(),
        }
    }

    /// The same with what was chosen the last time. The panel is opened by its message, as
    /// the engine's thread is to be told of it.
    pub fn restored(mut search: Search, message: Option<String>, opened: Opened) -> Self {
        let kept = &opened.kept;
        search.order = kept.order;
        if kept.is_tidy {
            search.view = kojast::View::Tidy;
        }
        let share = kept.name_share;
        let mut model = Model::new(search, message);
        if (0.1..=0.9).contains(&share) {
            model.screen.name_share = share;
        }
        model.settings = Settings::new(opened);
        model
    }

    /// When something is next due though nothing happens: a note has stayed its time, the
    /// settings may be written again (after a write that failed the next frame tries it, and
    /// none is asked for: the disk may stay full all day), or an engine is started again. The shell asks for a frame then, at the end of each frame: egui
    /// forgets a frame asked for later when one is asked for at once, as after every key.
    pub fn changes_at(&self) -> Option<Instant> {
        let note = self.screen.note.as_ref();
        // A little after its time, so that the frame is not too early to leave it out.
        let note = note.map(|(_, said)| *said + NOTE_STAYS + Duration::from_millis(50));
        let waits = self.settings.is_due() && self.settings.wrong.is_none();
        let keeps = self.settings.not_before.filter(|_| waits);
        let starts = self.engine.restarts.due;
        [note, keeps, starts].into_iter().flatten().min()
    }
}
