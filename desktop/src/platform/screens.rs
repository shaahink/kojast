//! Whether a place is on a screen that is there now: one may have been unplugged since a
//! window stood on it.

#[cfg(windows)]
mod windows_calls;

/// Whether the upper edge of a window would be seen there, by which one takes hold of it.
/// All in pixels of the whole desktop.
#[cfg(windows)]
pub fn shows(at: (f32, f32), size: (f32, f32)) -> bool {
    windows_calls::shows(at, size)
}

/// Linux is not asked: the window's manager has the last word there. What one on X11 does with
/// a place beside every screen was not tried; on Wayland no program can place a window.
#[cfg(not(windows))]
pub fn shows(_at: (f32, f32), _size: (f32, f32)) -> bool {
    true
}
