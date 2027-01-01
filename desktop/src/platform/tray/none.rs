//! No icon: Linux has no one way to have one (`tracker/desktop/plan.md`, DK8).

use super::{Hotkey, Told};

/// None there is.
pub enum Tray {}

impl Tray {
    /// There is none.
    pub fn start(_: &str, _: Option<Hotkey>, _: Box<dyn Fn(Told) + Send>) -> Option<Self> {
        None
    }

    /// Nobody to say it to.
    pub fn says(&self, _: &str) {
        match *self {}
    }
}
