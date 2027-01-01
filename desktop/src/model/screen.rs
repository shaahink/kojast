//! What is open on the screen, and what the window says of itself there.

use std::time::{Duration, Instant};

use crate::format::Steady;
use crate::pace::Attention;
use crate::settings::Place;

/// How long a note about something just done stays in the bar at the bottom.
pub const NOTE_STAYS: Duration = Duration::from_millis(2500);

/// What is open on the screen.
pub struct Screen {
    /// The panel about the index.
    pub is_panel_open: bool,
    /// The page of help.
    pub is_help_open: bool,
    /// What was just done, and when: it stays in the bar at the bottom for a while.
    pub note: Option<(String, Instant)>,
    /// What was wrong with the command line, or its usage.
    pub message: Option<String>,
    /// How much of the window is seen.
    pub attention: Attention,
    /// The name's share of the width that name and folder have together.
    pub name_share: f32,
    /// Whether a script asked for what differs from run to run to be drawn as a fixed word.
    pub steady: Steady,
    /// Something is selected in the search box: the key for copying is the box's then.
    pub box_selects: bool,
    /// Whether the window can be put away, and is to end.
    pub presence: Presence,
}

/// The window as the desktop has it.
#[derive(Default)]
pub struct Presence {
    /// Something can bring the window back once it is hidden: the icon beside the clock.
    pub can_return: bool,
    /// The window was put away, or started so, and was not shown since. The model knows it
    /// by itself: Windows does not tell the toolkit that a window is hidden.
    pub is_away: bool,
    /// Kojast ends: a request to close is not turned into putting away.
    pub is_quitting: bool,
    /// The window has come back: the text in the box is to be selected.
    pub selects_text: bool,
    /// Why the key from anywhere is not to be had, for a line of the window.
    pub no_key: Option<String>,
    /// What the icon was last given to say.
    pub tray_says: String,
    /// Where the window was the last time, until it has gone back to there.
    pub goes_to: Option<Place>,
}

impl Default for Screen {
    fn default() -> Self {
        Screen {
            is_panel_open: false,
            is_help_open: false,
            note: None,
            message: None,
            attention: Attention::Focused,
            name_share: 0.5,
            steady: Steady::default(),
            box_selects: false,
            presence: Presence::default(),
        }
    }
}
