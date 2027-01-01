//! Whether Kojast is started when the person signs in: one value in the user's own part of
//! the registry on Windows, one file in the user's own folder on Linux. Neither needs a
//! right that the user has not.

use std::io;

#[cfg(unix)]
mod linux;
#[cfg(windows)]
mod windows_calls;

#[cfg(unix)]
use linux as system;
#[cfg(windows)]
use windows_calls as system;

/// The option with which it is started then: the window is not shown.
pub const BACKGROUND: &str = "--background";

/// Whether it is started at sign-in, by this or by an earlier copy of the program.
pub fn is_on() -> io::Result<bool> {
    system::is_on()
}

/// Has this program started at sign-in, or no longer.
pub fn set(on: bool) -> io::Result<()> {
    match on {
        true => system::add(&std::env::current_exe()?),
        false => system::remove(),
    }
}
