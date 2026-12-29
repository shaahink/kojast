//! Systems without a feed yet: opening one is an error that says so.

use std::io;
use std::path::Path;

use crate::Error;
use crate::live::Event;

/// Cannot be made on this system.
pub enum Feed {}

/// Cannot be made on this system.
pub enum Reader {}

impl Feed {
    pub fn open(_root: &Path) -> Result<Self, Error> {
        Err(Error::Unsupported(
            "watching for changes is not built for this system yet",
        ))
    }

    pub fn reader(&self) -> Reader {
        match *self {}
    }

    pub fn watch(&mut self, _folder: &Path) -> io::Result<()> {
        match *self {}
    }

    pub fn forget(&mut self, _folder: &Path) -> io::Result<()> {
        match *self {}
    }

    pub fn next_events(&mut self, _batch: &mut &[u8]) -> io::Result<Vec<Event>> {
        match *self {}
    }
}

impl Reader {
    pub fn next(&mut self) -> io::Result<Vec<u8>> {
        match *self {}
    }
}
