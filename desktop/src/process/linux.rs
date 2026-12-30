//! What a process uses, on Linux: read from `/proc`. The texts are taken apart in
//! `process.rs`, where the tests of every system can reach them.

use std::fs;
use std::io;
use std::time::Duration;

use super::{Usage, memory_in, ticks_in};

/// The ticks of `/proc/ID/stat` in a second. The kernel shows them to programs in this
/// unit on every architecture, whatever its own timer is (`man 5 proc`, `USER_HZ`).
const TICKS_A_SECOND: u64 = 100;

/// `id` is a number, or `self`.
pub fn usage_of(id: &str) -> io::Result<Usage> {
    let status = fs::read_to_string(format!("/proc/{id}/status"))?;
    let stat = fs::read_to_string(format!("/proc/{id}/stat"))?;
    let (resident, private, peak_resident) = memory_in(&status);
    let ticks = ticks_in(&stat).ok_or(io::ErrorKind::InvalidData)?;
    Ok(Usage {
        private,
        resident,
        peak_private: None,
        peak_resident: Some(peak_resident),
        busy: Duration::from_millis(ticks * 1000 / TICKS_A_SECOND),
    })
}
