//! What is kept from one start to the next: gathered from the other parts after each frame,
//! and written when it has changed, at most once a second and at the end.

use std::time::{Duration, Instant};

use kojast::View;

use crate::message::Effect;
use crate::model::{Screen, Search, Settings};
use crate::settings::{Kept, Place};

/// How long the file is left alone after it was written.
const AT_MOST_EVERY: Duration = Duration::from_secs(1);

/// Takes what is chosen from the parts that hold it.
fn gather(settings: &mut Settings, sought: &Search, open: &Screen) {
    let kept = &mut settings.kept;
    // Not what stands in the field for the folder, which may be half a name.
    if let Some(start) = &sought.started {
        kept.root = start.root.to_string_lossy().into_owned();
    }
    (kept.connect, kept.order) = (sought.connect, sought.order);
    kept.is_tidy = sought.view == View::Tidy;
    (kept.name_share, kept.is_panel_open) = (open.name_share, open.is_panel_open);
}

/// Has the file written if it lacks something. It lacks it until [`written`] says otherwise.
fn keep(settings: &Settings) -> Vec<Effect> {
    if !settings.is_due() {
        return Vec::new();
    }
    vec![Effect::Keep {
        kept: Box::new(settings.kept.clone()),
        before: Box::new(settings.written.clone()),
    }]
}

/// A frame was drawn: what it changed is kept, a second after the last time at the earliest.
/// `Model::changes_at` has the frame in which that is over.
pub fn frame_drawn(
    settings: &mut Settings,
    sought: &Search,
    open: &Screen,
    now: Instant,
) -> Vec<Effect> {
    gather(settings, sought, open);
    if settings.has_file && settings.wrong.is_some() && !settings.is_due() {
        // What could not be written was taken back: the file lacks nothing.
        settings.wrong = None;
        return vec![Effect::Redraw];
    }
    if settings.not_before.is_some_and(|at| now < at) {
        return Vec::new();
    }
    let effects = keep(settings);
    if !effects.is_empty() {
        settings.not_before = Some(now + AT_MOST_EVERY);
    }
    effects
}

/// The window ends: what is not in the file yet is written now.
pub fn ending(settings: &mut Settings, sought: &Search, open: &Screen) -> Vec<Effect> {
    gather(settings, sought, open);
    keep(settings)
}

/// Whether closing puts the window away.
pub fn stays_in_tray(settings: &mut Settings, stays: bool) -> Vec<Effect> {
    settings.kept.stays_in_tray = stays;
    Vec::new()
}

/// Whether the window is put away when a file has opened.
pub fn leaves_after_opening(settings: &mut Settings, leaves: bool) -> Vec<Effect> {
    settings.kept.leaves_after_opening = leaves;
    Vec::new()
}

/// The window is at another place, or has another size. Where the system put it is no place
/// to keep while it has yet to go back to where it was the last time.
pub fn placed(settings: &mut Settings, open: &Screen, place: Place) -> Vec<Effect> {
    if open.presence.goes_to.is_none() {
        settings.kept.place = Some(place);
    }
    Vec::new()
}

/// The file was written, or could not be. Then a line says so until it is, and it is tried
/// again by a frame that is drawn a second later or more, and at the end.
pub fn written(settings: &mut Settings, written: Result<Box<Kept>, String>) -> Vec<Effect> {
    let wrong = match written {
        Ok(kept) => {
            settings.written = *kept;
            None
        }
        Err(why) => Some(format!("The settings could not be written: {why}.")),
    };
    if wrong == settings.wrong {
        return Vec::new();
    }
    // The views have drawn this frame: the line comes or goes in the next.
    settings.wrong = wrong;
    vec![Effect::Redraw]
}

/// Whether Kojast is started at sign-in, as the system has it now.
pub fn is_at_sign_in(settings: &mut Settings, on: bool) -> Vec<Effect> {
    settings.at_sign_in = Some(on);
    Vec::new()
}

/// The start at sign-in was chosen in the icon's menu: it is switched to the other.
pub fn sign_in_switched(settings: &Settings) -> Vec<Effect> {
    vec![Effect::AtSignIn(!settings.at_sign_in.unwrap_or(false))]
}
