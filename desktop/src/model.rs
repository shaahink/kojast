//! The model: everything the window holds that decides what it draws. Plain data in four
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
//! | Refusals of a search | `results.refused` | 1 | each takes the place of the one before |
//! | Notes in the bar at the bottom | `screen.note` | 1 | each takes the place of the one before |
//! | Paths of the engine's problems | `engine.seen` | 200 of each kind | `engine::PROBLEMS_NAMED`, until every path is asked for by a click: then as many as the engine names |

pub mod engine;
pub mod results;
pub mod screen;
pub mod search;

pub use engine::{Engine, Health, Phase};
pub use results::{Results, Scroll};
pub use screen::{NOTE_STAYS, Screen};
pub use search::Search;

/// The whole of it: the four parts and nothing else.
pub struct Model {
    /// What is typed and chosen.
    pub search: Search,
    /// The list, and where one is in it.
    pub results: Results,
    /// What the engine said of itself.
    pub engine: Engine,
    /// What is open on the screen.
    pub screen: Screen,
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
        }
    }
}
