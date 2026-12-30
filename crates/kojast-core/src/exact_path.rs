//! How a path is written in JSON without losing anything, for the index file
//! and for answers. Used through `#[serde(with = "exact_path")]`.
//!
//! - A path that is valid Unicode is a plain string: `"docs/a.txt"`.
//! - Any other path is an object holding the raw numbers the system uses:
//!   `{"bytes": [98, 255]}` on Unix, `{"units": [98, 55296]}` (16-bit) on Windows.
//!   There can be such paths (`a_name_need_not_be_unicode_and_is_listed_unchanged`).
//!
//! A string is therefore always exact, never an approximation, and a reader that
//! expects only strings fails loudly on the rare odd name. Separators are the
//! system's own, `/` or `\`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Exact {
    Text(String),
    Bytes { bytes: Vec<u8> },
    Units { units: Vec<u16> },
}

/// For `serde`.
pub fn serialize<S: Serializer>(path: &Path, out: S) -> Result<S::Ok, S::Error> {
    match path.to_str() {
        Some(text) => out.serialize_str(text),
        None => raw(path).serialize(out),
    }
}

/// For `serde`. A path that was written on another kind of system is an error.
pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<PathBuf, D::Error> {
    let exact = Exact::deserialize(input)?;
    from_exact(exact).ok_or_else(|| de::Error::custom("a path was written on another system"))
}

#[cfg(unix)]
fn raw(path: &Path) -> Exact {
    use std::os::unix::ffi::OsStrExt;
    Exact::Bytes {
        bytes: path.as_os_str().as_bytes().to_vec(),
    }
}

#[cfg(unix)]
fn from_exact(exact: Exact) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    match exact {
        Exact::Text(text) => Some(text.into()),
        Exact::Bytes { bytes } => Some(std::ffi::OsString::from_vec(bytes).into()),
        Exact::Units { .. } => None,
    }
}

#[cfg(windows)]
fn raw(path: &Path) -> Exact {
    use std::os::windows::ffi::OsStrExt;
    Exact::Units {
        units: path.as_os_str().encode_wide().collect(),
    }
}

#[cfg(windows)]
fn from_exact(exact: Exact) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    match exact {
        Exact::Text(text) => Some(text.into()),
        Exact::Units { units } => Some(std::ffi::OsString::from_wide(&units).into()),
        Exact::Bytes { .. } => None,
    }
}
