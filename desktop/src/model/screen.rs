//! What is open on the screen, and what the window says of itself there.

use std::time::{Duration, Instant};

use crate::format::Steady;
use crate::pace::Attention;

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
        }
    }
}
