//! Developer commands for Kojast, run as `cargo xtask`.

mod compare;
mod decisions;
mod fixture;
mod index_dump;
mod os_listing;

use std::error::Error;
#[cfg(windows)]
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() {}

/// `path` without the `\\?\` that `canonicalize` puts in front, for programs that
/// do not accept it. Only a path on a drive can lose it and still mean the same.
#[cfg(windows)]
fn plain(path: &Path) -> Result<PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let units: Vec<u16> = path.as_os_str().encode_wide().collect();
    let prefix: Vec<u16> = r"\\?\".encode_utf16().collect();
    match units.strip_prefix(prefix.as_slice()) {
        Some(rest) if rest.get(1) == Some(&u16::from(b':')) => {
            Ok(std::ffi::OsString::from_wide(rest).into())
        }
        _ => Err(format!("{path:?} is not a full path on a drive").into()),
    }
}
