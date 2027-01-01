//! Processes on Linux, read from `/proc`; on another Unix the system is not asked.

use std::io::{self, ErrorKind};
use std::process::Command;

use super::Process;

/// The state of a process and its field 22, the ticks between the start of the system and
/// its own, in `/proc/ID/stat`. Both stand after the name, which is in brackets and may
/// itself hold some.
fn state_and_ticks(stat: &str) -> Option<(&str, &str)> {
    let (_, rest) = stat.rsplit_once(')')?;
    let mut fields = rest.split_whitespace();
    Some((fields.next()?, fields.nth(18)?))
}

/// When the process with this number began: which run of the system, and the ticks in it.
/// `None` if there is none, or only what its parent has not taken note of yet.
pub fn began(id: u32) -> io::Result<Option<String>> {
    if !cfg!(target_os = "linux") {
        return Err(ErrorKind::Unsupported.into());
    }
    let stat = match std::fs::read_to_string(format!("/proc/{id}/stat")) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        stat => stat?,
    };
    let (state, ticks) = state_and_ticks(&stat).ok_or(ErrorKind::InvalidData)?;
    if matches!(state, "Z" | "X") {
        return Ok(None);
    }
    let run = std::fs::read_to_string("/proc/sys/kernel/random/boot_id")?;
    Ok(Some(format!("{}:{ticks}", run.trim())))
}

/// Ends the process if it is still the one that is meant. Between the look and the end it
/// could end by itself and its number be given away: the system gives numbers out in turn,
/// so that it would have to go through all of them in that moment.
pub fn end(process: &Process) -> io::Result<()> {
    if !process.lives() {
        return Ok(());
    }
    // The shell's own `kill`, since the standard library ends only children.
    let mut kill = Command::new("sh");
    kill.args(["-c", "kill -9 \"$0\""])
        .arg(process.id.to_string());
    let ended = kill.output()?;
    if ended.status.success() || !process.lives() {
        return Ok(());
    }
    Err(io::Error::other(String::from_utf8_lossy(&ended.stderr)))
}
