//! A folder that cannot be listed, made and undone in one place for all tests of `kojast`
//! and `xtask`, which take this file in by its path. It uses the system alone and no code
//! of Kojast, so the two still share no mistake.
#![allow(dead_code, reason = "each test program uses a part of it")]

use std::error::Error;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

type Fallible<T> = Result<T, Box<dyn Error>>;

/// Takes away rights to a path until dropped.
pub struct Denied(PathBuf);

impl Denied {
    /// The right to list a folder. An error if the system lists it all the same, as it does
    /// for root: a test would prove nothing then.
    pub fn listing(folder: impl Into<PathBuf>) -> Fallible<Self> {
        let denied = Denied(folder.into()); // First, so that half a change is undone as well.
        set_listable(&denied.0, false)?;
        match fs::read_dir(&denied.0) {
            Err(e) if e.kind() == ErrorKind::PermissionDenied => Ok(denied),
            Err(e) => Err(e.into()),
            Ok(_) => Err("this user can list every folder; run this as an ordinary user".into()),
        }
    }

    /// Leaves only what `mode` gives.
    #[cfg(unix)]
    pub fn all_but(path: impl Into<PathBuf>, mode: u32) -> Fallible<Self> {
        let denied = Denied(path.into());
        set_mode(&denied.0, mode)?;
        Ok(denied)
    }

    /// The rights that `icacls` knows by these letters.
    #[cfg(windows)]
    pub fn rights(path: impl Into<PathBuf>, rights: &str) -> Fallible<Self> {
        let denied = Denied(path.into());
        icacls(&denied.0, &["/deny", &format!("{EVERYONE}:({rights})")])?;
        Ok(denied)
    }
}

impl Drop for Denied {
    fn drop(&mut self) {
        if let Err(e) = set_listable(&self.0, true) {
            eprintln!("could not give back access to {:?}: {e}", self.0);
        }
    }
}

/// Takes away the right to list a folder, or gives back all that was taken away.
#[cfg(unix)]
pub fn set_listable(folder: &Path, listable: bool) -> Fallible<()> {
    set_mode(folder, if listable { 0o700 } else { 0o000 })
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Fallible<()> {
    use std::os::unix::fs::PermissionsExt;
    Ok(fs::set_permissions(path, fs::Permissions::from_mode(mode))?)
}

/// "Everyone" in any language.
#[cfg(windows)]
const EVERYONE: &str = "*S-1-1-0";

/// The same on Windows, where RD is the right to list a folder.
#[cfg(windows)]
pub fn set_listable(folder: &Path, listable: bool) -> Fallible<()> {
    match listable {
        true => icacls(folder, &["/remove:d", EVERYONE]),
        false => icacls(folder, &["/deny", &format!("{EVERYONE}:(RD)")]),
    }
}

#[cfg(windows)]
fn icacls(path: &Path, change: &[&str]) -> Fallible<()> {
    // It does not take the long form of a path.
    let path = path.to_str().ok_or("an odd path")?;
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let output = std::process::Command::new("icacls")
        .arg(path)
        .args(change)
        .output()?;
    match output.status.success() {
        true => Ok(()),
        false => Err(format!("icacls {path:?} {change:?}: {output:?}").into()),
    }
}
