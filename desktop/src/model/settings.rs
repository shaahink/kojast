//! What is kept from one start to the next, and how far the file has it.

use std::time::Instant;

use crate::settings::{Kept, Opened};

/// What is kept, here and in the file.
#[derive(Default)]
pub struct Settings {
    /// What is to be kept, as of the last frame.
    pub kept: Kept,
    /// What the file was last given, or held at the start.
    pub written: Kept,
    /// There is a file to write to: not for a script, and not beside one that is broken.
    pub has_file: bool,
    /// Nothing is written before this: a window that is dragged changes in every frame.
    pub not_before: Option<Instant>,
    /// Kojast is started at sign-in. The system keeps it, not the file. `None`: not known.
    pub at_sign_in: Option<bool>,
    /// What is wrong with the file, in a line of the window.
    pub wrong: Option<String>,
}

impl Settings {
    /// As the window starts with them.
    pub fn new(opened: Opened) -> Self {
        Settings {
            written: opened.kept.clone(),
            kept: opened.kept,
            has_file: opened.file.is_some(),
            not_before: None,
            at_sign_in: None,
            wrong: opened.wrong,
        }
    }

    /// Whether the file lacks something.
    pub fn is_due(&self) -> bool {
        self.has_file && self.kept != self.written
    }
}
