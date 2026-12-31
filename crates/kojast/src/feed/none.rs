//! Systems without a feed yet: opening one is an error that says so, and nothing
//! else here is reached.

use std::io;
use std::path::Path;

use kojast_core::live::Event;

use crate::Error;

const NOT_BUILT: &str = "watching for changes is not built for this system yet";

pub struct Feed(());

pub struct Reader(());

pub struct Place(());

impl Feed {
    pub fn open(_root: &Path) -> Result<(Self, Reader, Place), Error> {
        Err(Error::Unsupported(NOT_BUILT))
    }

    pub fn watch(&mut self, _folder: &Path) -> io::Result<()> {
        not_built()
    }

    pub fn forget(&mut self, _folder: &Path) -> io::Result<()> {
        not_built()
    }

    pub fn next_events(&mut self, _batch: &mut &[u8]) -> io::Result<Vec<Event>> {
        not_built()
    }
}

impl Place {
    pub fn look(&mut self) -> io::Result<Option<Event>> {
        not_built()
    }
}

impl Reader {
    pub fn next(&mut self) -> io::Result<Vec<u8>> {
        not_built()
    }
}

pub fn is_spelled_so(_path: &Path) -> io::Result<bool> {
    not_built()
}

fn not_built<T>() -> io::Result<T> {
    Err(io::Error::new(io::ErrorKind::Unsupported, NOT_BUILT))
}
