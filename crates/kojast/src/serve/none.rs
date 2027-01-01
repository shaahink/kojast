//! Systems without a channel yet: every way in is an error that says so, and nothing
//! else here is reached.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

const NOT_BUILT: &str = "asking a running engine is not built for this system yet";

pub type User = ();
pub struct Client(());
pub struct Listener(());
pub struct Stream(());

pub fn this_user() -> io::Result<User> {
    not_built()
}

pub fn folder() -> Result<PathBuf, String> {
    Err(NOT_BUILT.into())
}

pub fn prepare(_folder: &Path, _user: &User) -> Result<(), String> {
    Err(NOT_BUILT.into())
}

pub fn check(_folder: &Path, _user: &User) -> Result<(), String> {
    Err(NOT_BUILT.into())
}

pub fn objection() -> io::Result<Option<&'static str>> {
    Ok(Some(NOT_BUILT))
}

pub fn bytes_of(_root: &Path) -> Vec<u8> {
    Vec::new()
}

pub fn hold(_path: &Path) -> io::Result<Option<File>> {
    not_built()
}

pub fn is_held(_path: &Path) -> io::Result<bool> {
    not_built()
}

pub fn listen(_: &Path, _: &User, _: u32) -> io::Result<(Vec<Listener>, Option<String>)> {
    not_built()
}

impl Listener {
    pub fn accept(&mut self) -> io::Result<Stream> {
        not_built()
    }
}

impl Stream {
    pub fn read(&mut self, _room: &mut [u8], _until: Instant) -> io::Result<usize> {
        not_built()
    }

    pub fn write(&mut self, _bytes: &[u8], _until: Instant) -> io::Result<usize> {
        not_built()
    }
}

impl Client {
    pub fn read(&mut self, _room: &mut [u8], _until: Instant) -> io::Result<usize> {
        not_built()
    }

    pub fn write(&mut self, _bytes: &[u8], _until: Instant) -> io::Result<usize> {
        not_built()
    }
}

pub fn open(_file: &Path, _pipe: Option<&str>) -> io::Result<Client> {
    not_built()
}

pub fn server_of(_client: &Client) -> io::Result<User> {
    not_built()
}

fn not_built<T>() -> io::Result<T> {
    Err(io::Error::new(io::ErrorKind::Unsupported, NOT_BUILT))
}
