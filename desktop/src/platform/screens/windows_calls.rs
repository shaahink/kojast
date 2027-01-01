//! Asking Windows which screen a place is on.
#![allow(unsafe_code, reason = "the screens have no safe wrapper")]

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect};

/// How much of the upper edge counts, in pixels.
const EDGE: i32 = 30;

pub fn shows(at: (f32, f32), size: (f32, f32)) -> bool {
    let (left, top) = (at.0 as i32, at.1 as i32);
    let edge = RECT {
        left,
        top,
        right: left.saturating_add(size.0 as i32),
        bottom: top.saturating_add(EDGE),
    };
    // SAFETY: the call reads the four numbers and keeps nothing of them.
    let screen = unsafe { MonitorFromRect(&edge, MONITOR_DEFAULTTONULL) };
    !screen.is_null()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_beside_every_screen_shows_nothing() {
        // The first screen always begins at 0, 0.
        assert!(shows((0.0, 0.0), (900.0, 500.0)));
        assert!(shows((-100.0, 0.0), (900.0, 500.0)));
        assert!(!shows((-30_000.0, -30_000.0), (900.0, 500.0)));
    }
}
