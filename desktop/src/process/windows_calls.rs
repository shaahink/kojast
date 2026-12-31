//! The Windows calls that say what a process uses, each behind a safe function. This is the
//! only file of the window with `unsafe` in it, and it holds nothing else.
#![allow(
    unsafe_code,
    reason = "the memory and the times of a process have no safe wrapper"
)]

use std::io;
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, BorrowedHandle};
use std::time::Duration;

use windows_sys::Win32::Foundation::{FILETIME, HANDLE};
use windows_sys::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

use super::Usage;

/// What the process behind `process` uses. The handle must allow asking for it, as the
/// handle of a child does.
pub fn usage_of(process: BorrowedHandle<'_>) -> io::Result<Usage> {
    usage(process.as_raw_handle())
}

/// What this process uses.
pub fn usage_of_this_process() -> io::Result<Usage> {
    // SAFETY: the call takes nothing and cannot fail. What it returns is not a handle
    // that is owned: it is a fixed value that stands for this process, valid for as long
    // as the process runs, and it is never closed.
    let this = unsafe { GetCurrentProcess() };
    usage(this)
}

fn usage(process: HANDLE) -> io::Result<Usage> {
    let mut memory = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    // SAFETY: `process` is a handle that its owner keeps open for the length of this call,
    // or the value that stands for this process. `memory` is a live, writable value of the
    // longer of the two forms the call fills, and the length given is its own, so nothing
    // is written beyond it. The cast is to the shorter form, which the longer begins with.
    let filled = unsafe {
        K32GetProcessMemoryInfo(
            process,
            (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>(),
            memory.cb,
        )
    };
    if filled == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut times = [FILETIME::default(); 4];
    let [created, ended, in_system, in_program] = &mut times;
    // SAFETY: `process` as above. The four pointers are to four distinct, live, writable
    // values of the type the call fills, and it keeps none of them.
    let filled = unsafe { GetProcessTimes(process, created, ended, in_system, in_program) };
    if filled == 0 {
        return Err(io::Error::last_os_error());
    }
    // In units of 100 nanoseconds.
    let units =
        |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    let busy = units(times[2]).saturating_add(units(times[3]));
    Ok(Usage {
        private: memory.PrivateUsage as u64,
        resident: memory.WorkingSetSize as u64,
        peak_private: Some(memory.PeakPagefileUsage as u64),
        peak_resident: Some(memory.PeakWorkingSetSize as u64),
        busy: Duration::from_nanos(busy.saturating_mul(100)),
    })
}
