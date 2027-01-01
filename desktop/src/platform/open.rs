//! Giving a path to the desktop: to open it with its program, or to show it in its folder.

use std::io;
use std::path::Path;
use std::process::Command;

/// Opens `path` as a double click in the system's file manager would.
pub fn open(path: &Path) -> io::Result<()> {
    looked_at(path)?;
    hand_over(path, false)
}

/// Shows `path` in its folder. On Windows it is selected there; on Linux the folder is
/// opened, since the desktops have no one way to select a file in it.
pub fn reveal(path: &Path) -> io::Result<()> {
    looked_at(path)?;
    hand_over(path, true)
}

/// Looked at first: the system's own message for a file that is gone says nothing of an
/// index.
fn looked_at(path: &Path) -> io::Result<()> {
    std::fs::symlink_metadata(path).map(drop)
}

#[cfg(windows)]
fn hand_over(path: &Path, reveal: bool) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("explorer.exe");
    if reveal {
        // Explorer wants exactly this form, which the usual quoting of arguments would
        // break. A name on Windows cannot hold a quote.
        let mut select = std::ffi::OsString::from("/select,\"");
        select.push(path);
        select.push("\"");
        command.raw_arg(select);
    } else {
        command.arg(path);
    }
    // Not waited for: Explorer hands the path on and ends, and the system forgets a
    // process whose handle is closed.
    command.spawn().map(drop)
}

#[cfg(not(windows))]
fn hand_over(path: &Path, reveal: bool) -> io::Result<()> {
    let is_mac = cfg!(target_os = "macos");
    let mut command = Command::new(if is_mac { "open" } else { "xdg-open" });
    match (reveal, is_mac) {
        (true, true) => command.arg("-R").arg(path),
        (true, false) => command.arg(path.parent().unwrap_or(path)),
        (false, _) => command.arg(path),
    };
    let mut child = command.spawn()?;
    // Waited for on a thread of its own, so that nothing of it is left when it has ended.
    let waiting = std::thread::Builder::new().name("opened".into());
    // Dropped: how it ended. What it shows, it shows itself.
    waiting.spawn(move || drop(child.wait())).map(drop)
}
