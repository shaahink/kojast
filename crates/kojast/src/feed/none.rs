//! Systems without a feed yet: opening one is an error that says so, and nothing
//! else here is reached.

use std::io;
use std::path::{Path, PathBuf};

use kojast_core::live::Event;

use crate::Error;

const NOT_BUILT: &str = "watching for changes is not built for this system yet";

pub struct Feed(());

pub const ROOT_CAN_BE_AWAY: bool = false;

pub struct Held(());

impl Held {
    pub fn at(&self, path: &Path) -> PathBuf {
        path.to_path_buf()
    }
}

pub struct Reader(());

pub struct Place(());

impl Feed {
    pub fn open(_root: &Path) -> Result<(Self, Reader, Place), Error> {
        Err(Error::Unsupported(NOT_BUILT))
    }

    pub fn watch(&mut self, _folder: &Path) -> io::Result<()> {
        not_built()
    }

    pub fn hold(&self) -> io::Result<Held> {
        not_built()
    }

    pub fn watch_in(&mut self, _root: &Held, _folder: &Path) -> io::Result<()> {
        not_built()
    }

    pub fn forget(&mut self, _folder: &Path) -> io::Result<()> {
        not_built()
    }

    pub fn next_events(
        &mut self,
        _batch: &mut &[u8],
        _: &dyn Fn(&Path) -> bool,
    ) -> io::Result<Vec<Event>> {
        not_built()
    }

    pub fn look_again(&mut self) -> io::Result<Vec<Event>> {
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
