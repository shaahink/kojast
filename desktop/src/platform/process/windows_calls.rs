//! Processes on Windows, each call behind a safe function. Nothing else is in this file.
#![allow(
    unsafe_code,
    reason = "a process that is not a child has no safe wrapper"
)]

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{ERROR_INVALID_PARAMETER, FILETIME, STILL_ACTIVE};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE, TerminateProcess,
};

use super::Process;

/// The process with this number, opened with these rights; `None` if there is none.
fn open(id: u32, rights: u32) -> io::Result<Option<OwnedHandle>> {
    // SAFETY: the call takes three numbers and no pointer.
    let process = unsafe { OpenProcess(rights, 0, id) };
    if process.is_null() {
        let why = io::Error::last_os_error();
        let is_none = why.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32);
        return if is_none { Ok(None) } else { Err(why) };
    }
    // SAFETY: the call succeeded, so this is an open handle, and nobody else has it or
    // closes it.
    Ok(Some(unsafe { OwnedHandle::from_raw_handle(process) }))
}

/// A handle to ask what the process with this number uses, for as long as it is held.
pub fn to_ask(id: u32) -> io::Result<OwnedHandle> {
    open(id, PROCESS_QUERY_LIMITED_INFORMATION)?.ok_or(io::ErrorKind::NotFound.into())
}

/// When the process began, in units of 100 nanoseconds; `None` if it has ended and only a
/// handle to it is left.
fn began_by(process: &OwnedHandle) -> io::Result<Option<String>> {
    let mut code = 0;
    // SAFETY: the handle is open for the length of this call, and `code` is a live,
    // writable number, which the call does not keep.
    if unsafe { GetExitCodeProcess(process.as_raw_handle(), &mut code) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if code != STILL_ACTIVE as u32 {
        return Ok(None);
    }
    let mut times = [FILETIME::default(); 4];
    let [began, ended, in_system, in_program] = &mut times;
    // SAFETY: the handle as above. The four pointers are to four distinct, live, writable
    // values of the type the call fills, and it keeps none of them.
    let filled =
        unsafe { GetProcessTimes(process.as_raw_handle(), began, ended, in_system, in_program) };
    if filled == 0 {
        return Err(io::Error::last_os_error());
    }
    let [began, ..] = times;
    let began = u64::from(began.dwHighDateTime) << 32 | u64::from(began.dwLowDateTime);
    Ok(Some(began.to_string()))
}

/// When the process with this number began; `None` if there is none.
pub fn began(id: u32) -> io::Result<Option<String>> {
    match open(id, PROCESS_QUERY_LIMITED_INFORMATION)? {
        Some(process) => began_by(&process),
        None => Ok(None),
    }
}

/// Ends the process if it is the one that is meant: the handle that is looked at is the
/// one that is ended, so no other can come between.
pub fn end(process: &Process) -> io::Result<()> {
    let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE;
    let Some(opened) = open(process.id, rights)? else {
        return Ok(());
    };
    if began_by(&opened)?.as_ref() != Some(&process.began) {
        return Ok(());
    }
    // SAFETY: the handle is open for the length of this call and has the right to end it.
    if unsafe { TerminateProcess(opened.as_raw_handle(), 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
