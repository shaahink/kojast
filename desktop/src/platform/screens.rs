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

/// On Linux the window's manager has the last word: on X11 it brings a window that lies
/// beside every screen back to one, and on Wayland no program can place a window at all.
#[cfg(not(windows))]
pub fn shows(_at: (f32, f32), _size: (f32, f32)) -> bool {
    true
}
