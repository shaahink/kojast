//! How often the window asks the engine by itself: for its status, and for the list again
//! when the index has changed. No input or output.
//!
//! The window is there to judge the engine, so what it asks unbidden must stay small beside
//! what it measures. A status costs the engine some microseconds and has at most one path
//! in each list; the list is asked for again only as often as it is cheap.

use std::time::Duration;

use crate::engine::answers::State;

/// How much the person at the machine sees of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attention {
    /// It has the keyboard.
    Focused,
    /// It is open, and another window has the keyboard.
    Background,
    /// Nothing of it is seen: it is minimized, or wholly covered.
    Hidden,
}

/// How long to wait between two questions for the status. `state` is what the last one
/// said, `None` before the first.
///
/// During the first scan it is asked four times a second, because the length of the scan
/// is read from when the answers stop saying `scanning`; while the index is behind, twice;
/// after that every two seconds, and seldom while nobody looks.
pub fn status_every(state: Option<&State>, attention: Attention) -> Duration {
    let ms = match (state, attention) {
        (None | Some(State::Scanning), Attention::Hidden) => 1000,
        (None | Some(State::Scanning), _) => 250,
        (Some(State::Behind), Attention::Focused) => 500,
        (Some(State::Behind), Attention::Background) => 1000,
        (Some(State::Behind), Attention::Hidden) => 5000,
        (Some(_), Attention::Focused) => 2000,
        (Some(_), Attention::Background) => 10_000,
        (Some(_), Attention::Hidden) => 30_000,
    };
    Duration::from_millis(ms)
}

/// What a status says of the index, against the list that is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Nothing differs: no list can have changed.
    None,
    /// Events were applied, entries came or went, or the state is another.
    Index,
    /// The list was answered during the first scan, and the scan is over.
    ScanOver,
}

/// Whether to ask for the list again by itself, for what has changed `since` it was made;
/// it took `cost` from the question to the rows.
///
/// A list that took long is renewed seldom: at most a twentieth of the time goes to it.
/// One that was answered during the first scan is renewed the moment the scan is over:
/// it is short of names, and says "partial" of an index that may be whole by now.
/// A window of which nothing is seen renews nothing, and does when it is seen again.
pub fn renews(change: Change, since: Duration, cost: Duration, attention: Attention) -> bool {
    if attention == Attention::Hidden {
        return false;
    }
    match change {
        Change::None => false,
        Change::Index => since >= (cost * 20).max(Duration::from_secs(1)),
        // Once in the life of an engine, so its cost is not weighed.
        Change::ScanOver => true,
    }
}

impl Attention {
    /// From what the system says of the window: whether it can be seen at all (it cannot
    /// when it is minimized or wholly covered), and whether it has the keyboard. What the
    /// system does not say is taken for the better.
    pub fn of(is_visible: Option<bool>, is_focused: Option<bool>) -> Self {
        match (is_visible, is_focused) {
            (Some(false), _) => Attention::Hidden,
            (_, Some(false)) => Attention::Background,
            (_, _) => Attention::Focused,
        }
    }
}

/// The least time between the beginnings of two frames that nothing pressing asked for.
pub const FRAME_EVERY: Duration = Duration::from_millis(8);

/// How long a frame waits before it begins, `since` the one before began. The window does
/// not wait for the display between frames, so that rows are drawn the moment they
/// arrive; this is what keeps a moving pointer, a turning wheel or an animation from
/// drawing a thousand frames a second. A frame that a key, a click or news of the engine
/// asked for `is_pressing` and never waits.
pub fn frame_waits(since: Duration, is_pressing: bool) -> Option<Duration> {
    if is_pressing {
        return None;
    }
    FRAME_EVERY
        .checked_sub(since)
        .filter(|wait| !wait.is_zero())
}

/// Whether an event of the input is pressing: a key or a click is, and a moving pointer,
/// a turning wheel and a key held down with nothing are not.
pub fn presses(event: &egui::Event) -> bool {
    use egui::Event::{ModifiersChanged, MouseMoved, MouseWheel, PointerGone, PointerMoved};
    !matches!(
        event,
        PointerMoved(_) | MouseMoved(_) | MouseWheel { .. } | PointerGone | ModifiersChanged(_)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use Attention::{Background, Focused, Hidden};

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn the_status_is_asked_often_only_while_it_changes() {
        let every = |state: Option<State>, attention| status_every(state.as_ref(), attention);
        // Before the first answer the state is not known, and may be a scan.
        for state in [None, Some(State::Scanning)] {
            assert_eq!(every(state.clone(), Focused), ms(250));
            assert_eq!(every(state.clone(), Background), ms(250));
            assert_eq!(every(state, Hidden), ms(1000));
        }
        assert_eq!(every(Some(State::Behind), Focused), ms(500));
        assert_eq!(every(Some(State::Behind), Background), ms(1000));
        assert_eq!(every(Some(State::Behind), Hidden), ms(5000));
        for state in [
            State::Live,
            State::Degraded,
            State::Saved,
            State::Other("asleep".into()),
        ] {
            assert_eq!(every(Some(state.clone()), Focused), ms(2000));
            assert_eq!(every(Some(state.clone()), Background), ms(10_000));
            assert_eq!(every(Some(state), Hidden), ms(30_000));
        }
    }

    #[test]
    fn the_list_is_renewed_when_the_index_changed_and_only_as_often_as_it_is_cheap() {
        // Nothing changed.
        assert!(!renews(Change::None, ms(60_000), ms(1), Focused));
        // A cheap list: a second after it was made.
        assert!(!renews(Change::Index, ms(999), ms(2), Focused));
        assert!(renews(Change::Index, ms(1000), ms(2), Focused));
        assert!(renews(Change::Index, ms(1000), ms(2), Background));
        // A dear one: after twenty times what it took.
        assert!(!renews(Change::Index, ms(7999), ms(400), Focused));
        assert!(renews(Change::Index, ms(8000), ms(400), Focused));
        // Nobody sees it.
        assert!(!renews(Change::Index, ms(60_000), ms(2), Hidden));
    }

    #[test]
    fn a_frame_that_something_pressing_asked_for_never_waits() {
        for since in [0, 1, 7, 8, 500] {
            assert_eq!(frame_waits(Duration::from_millis(since), true), None);
        }
    }

    #[test]
    fn other_frames_keep_their_distance() {
        let waits = |since| frame_waits(Duration::from_millis(since), false);
        assert_eq!(waits(0), Some(FRAME_EVERY));
        assert_eq!(waits(3), Some(Duration::from_millis(5)));
        assert_eq!(waits(8), None);
        assert_eq!(waits(2000), None);
    }

    #[test]
    fn attention_is_what_the_system_says_of_the_window() {
        for (is_visible, is_focused, attention) in [
            (Some(true), Some(true), Focused),
            (Some(true), Some(false), Background),
            (Some(false), Some(false), Hidden),
            // A window can keep the keyboard while nothing of it is seen.
            (Some(false), Some(true), Hidden),
            (None, Some(false), Background),
            (None, None, Focused),
            (Some(true), None, Focused),
        ] {
            assert_eq!(Attention::of(is_visible, is_focused), attention);
        }
    }

    /// Such a list misses names that the index has by now, and the screen would say
    /// "partial" of an index that is whole.
    #[test]
    fn a_list_of_the_first_scan_is_renewed_the_moment_the_scan_is_over() {
        assert!(renews(Change::ScanOver, ms(1), ms(400), Focused));
        assert!(renews(Change::ScanOver, ms(1), ms(400), Background));
        assert!(!renews(Change::ScanOver, ms(60_000), ms(2), Hidden));
    }
}
