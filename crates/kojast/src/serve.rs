//! STUB: only the interface, so that the tests compile and fail.
#![allow(dead_code, unused_variables, missing_docs)]
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::Error;

#[cfg(target_os = "linux")]
#[path = "serve/linux.rs"]
pub(crate) mod system;
#[cfg(windows)]
#[path = "serve/windows.rs"]
pub(crate) mod system;
#[cfg(not(any(target_os = "linux", windows)))]
#[path = "serve/none.rs"]
pub(crate) mod system;
#[cfg(windows)]
#[path = "serve/windows_calls.rs"]
mod windows_calls;

#[cfg(all(test, any(target_os = "linux", windows)))]
#[path = "serve/tests.rs"]
mod tests;

pub(crate) const PROTOCOL: u32 = 1;

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub places: u32,
    pub line: usize,
    pub answer: usize,
    pub to_ask: Duration,
    pub to_read: Duration,
}

impl Default for Bounds {
    fn default() -> Self {
        Bounds {
            places: 8,
            line: 64 << 10,
            answer: 32 << 20,
            to_ask: Duration::from_secs(5),
            to_read: Duration::from_secs(10),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Service {
    pub folder: PathBuf,
    pub bounds: Bounds,
}

impl Service {
    pub fn of_this_user() -> Result<Self, Error> {
        Err(Error::Unsupported("not built"))
    }
}

pub(crate) struct Place {
    pub listeners: Vec<system::Listener>,
}

pub(crate) fn claim(
    folder: &Path,
    resolved: &Path,
    places: u32,
    user: &system::User,
) -> Result<Place, Error> {
    Err(Error::Unsupported("not built"))
}

pub(crate) fn hello(watching: &Path, resolved: &Path, protocol: u32) -> Result<Vec<u8>, Error> {
    Err(Error::Unsupported("not built"))
}

pub fn watch_and_serve(
    root: &Path,
    record: Option<std::fs::File>,
    commands: Option<Box<dyn BufRead + Send>>,
    out: impl Write + Send + 'static,
    service: &Service,
) -> Result<(), Error> {
    Err(Error::Unsupported("not built"))
}
