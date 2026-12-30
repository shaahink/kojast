//! The Windows calls behind the named pipe that other programs ask through, each behind
//! a safe function. Beside `feed/windows_calls.rs` the only file in Kojast with `unsafe`
//! in it. What a client may do and for how long is decided in `serve.rs`.
//!
//! It uses nothing from the rest of Kojast, because `tests/serve_facts.rs` includes it
//! to ask the real system the same way the product does.
#![allow(
    unsafe_code,
    reason = "the standard library cannot make a pipe, say who may open it, or stop waiting for it"
)]

use std::ffi::{OsStr, c_void};
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;
use std::time::Instant;

use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_INSUFFICIENT_BUFFER, ERROR_IO_PENDING, ERROR_NO_DATA,
    ERROR_OPERATION_ABORTED, ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, HANDLE,
    INVALID_HANDLE_VALUE, LocalFree, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, OWNER_SECURITY_INFORMATION, PSID, SECURITY_ATTRIBUTES,
    TOKEN_INFORMATION_CLASS, TOKEN_QUERY, TOKEN_USER, TokenElevationType, TokenElevationTypeFull,
    TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
};
use windows_sys::Win32::System::IO::{
    CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, INFINITE, OpenProcessToken};

/// What the system keeps of an answer that the client has not read yet, in bytes, and
/// the most that is written or read at once.
pub const PIPE_BUFFER: u32 = 64 * 1024;

/// Memory that the system allocated for us and that has to be given back to it.
struct FromSystem(*mut c_void);

impl Drop for FromSystem {
    fn drop(&mut self) {
        // SAFETY: only made from what a call documented to be freed by `LocalFree` gave,
        // and freed once, here. Null, after a call that failed, is allowed.
        unsafe { LocalFree(self.0) };
    }
}

fn wide(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain([0]).collect()
}

/// A SID as text, `S-1-5-...`.
///
/// # Safety
/// `sid` must point to a valid SID for the length of the call.
unsafe fn sid_text(sid: PSID) -> io::Result<String> {
    let mut text = ptr::null_mut();
    // SAFETY: `sid` is valid, as the caller promises, and `text` is a local.
    let done = unsafe { ConvertSidToStringSidW(sid, &raw mut text) };
    let _free = FromSystem(text.cast());
    if done == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut units = Vec::new();
    loop {
        // SAFETY: on success `text` is a string that ends with a zero, and nothing
        // beyond the first zero is read. It is freed only when this returns.
        let unit = unsafe { *text.add(units.len()) };
        if unit == 0 {
            return String::from_utf16(&units).map_err(io::Error::other);
        }
        units.push(unit);
    }
}

/// What the token of this process says about `what`. The buffer is of 64-bit numbers,
/// so that any structure in it is aligned.
fn token_says(what: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<u64>> {
    let mut token = ptr::null_mut();
    // SAFETY: the handle of the process itself is always valid and needs no closing;
    // `token` is a local.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call above succeeded, so this is an open handle, and nobody else has it.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let mut buffer = vec![0_u64; 32];
    loop {
        let room = u32::try_from(buffer.len() * 8).map_err(io::Error::other)?;
        let mut needed = 0;
        // SAFETY: `token` is open with the right to query, `buffer` is a live and
        // exclusive buffer of `room` bytes, and `needed` is a local.
        let done = unsafe {
            GetTokenInformation(
                token.as_raw_handle(),
                what,
                buffer.as_mut_ptr().cast(),
                room,
                &raw mut needed,
            )
        };
        if done != 0 {
            return Ok(buffer);
        }
        let error = io::Error::last_os_error();
        if !is(&error, ERROR_INSUFFICIENT_BUFFER) || needed <= room {
            return Err(error);
        }
        buffer.resize(needed.div_ceil(8) as usize, 0);
    }
}

/// The user this program runs as, as a SID in text.
pub fn this_user() -> io::Result<String> {
    let buffer = token_says(TokenUser)?;
    // SAFETY: for `TokenUser` the system wrote a TOKEN_USER at the start of the buffer,
    // which is larger than one and aligned for it.
    let user = unsafe { ptr::read(buffer.as_ptr().cast::<TOKEN_USER>()) };
    // SAFETY: the SID it points to lies in the same buffer, which lives until the end.
    unsafe { sid_text(user.User.Sid) }
}

/// Whether this program was given an administrator's rights that the other programs of
/// the same user do not have. Not so where there is no such difference: for an ordinary
/// user, and for an administrator with user account control switched off.
pub fn is_elevated_beside_ordinary_programs() -> io::Result<bool> {
    let buffer = token_says(TokenElevationType)?;
    // SAFETY: for `TokenElevationType` the system wrote one 32-bit number at the start.
    let kind = unsafe { ptr::read(buffer.as_ptr().cast::<i32>()) };
    Ok(kind == TokenElevationTypeFull)
}

/// 128 bits that nobody can guess.
pub fn random() -> io::Result<u128> {
    let mut bytes = [0; 16];
    // SAFETY: `bytes` is a live and exclusive buffer of 16 bytes. No algorithm is
    // named, which this flag asks for.
    let status = unsafe {
        BCryptGenRandom(
            ptr::null_mut(),
            bytes.as_mut_ptr(),
            16,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(io::Error::other(format!("no random bytes: {status:#x}")));
    }
    Ok(u128::from_ne_bytes(bytes))
}

/// Makes one instance of the pipe `name`, of `most` that there can be. It belongs to the
/// user `owner`, only the user `allowed` may open it or add an instance, and nobody from
/// another machine. The two differ only in tests. With `first` it is an error if there is
/// one already, whoever made it (`a_pipe_can_be_the_first_of_its_name_only_once`).
pub fn create(name: &str, owner: &str, allowed: &str, first: bool, most: u32) -> io::Result<File> {
    // P: nothing is inherited. One entry: allow reading and writing, which includes
    // adding an instance (`a_pipe_names_one_user_and_refuses_everybody_else`).
    let access = wide(&format!("O:{owner}D:P(A;;GRGW;;;{allowed})"));
    let mut descriptor = ptr::null_mut();
    // SAFETY: `access` ends with a zero, `descriptor` is a local, and the size is not
    // asked for.
    let done = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            access.as_ptr(),
            SDDL_REVISION_1,
            &raw mut descriptor,
            ptr::null_mut(),
        )
    };
    let descriptor = FromSystem(descriptor);
    if done == 0 {
        return Err(io::Error::last_os_error());
    }
    let attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).map_err(io::Error::other)?,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    let first = if first {
        FILE_FLAG_FIRST_PIPE_INSTANCE
    } else {
        0
    };
    let name = wide(name);
    // SAFETY: `name` ends with a zero; `attributes` and the descriptor it points to are
    // alive during the call, which copies them.
    let pipe = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | first,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            most,
            PIPE_BUFFER,
            PIPE_BUFFER,
            0,
            &raw const attributes,
        )
    };
    if pipe == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call succeeded, so this is an open handle, and nobody else has it.
    Ok(unsafe { File::from_raw_handle(pipe) })
}

/// Who owns the pipe or file that is open here, as a SID in text.
pub fn owner_of(file: &File) -> io::Result<String> {
    let (mut owner, mut descriptor) = (ptr::null_mut(), ptr::null_mut());
    // SAFETY: the handle is open for as long as `file` is borrowed; both results are
    // locals, and what is not asked for may be null.
    let error = unsafe {
        GetSecurityInfo(
            file.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &raw mut owner,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &raw mut descriptor,
        )
    };
    let _free = FromSystem(descriptor);
    if error != 0 {
        return Err(io::Error::from_raw_os_error(error.try_into().unwrap_or(-1)));
    }
    if owner.is_null() {
        return Err(io::Error::other("it has no owner"));
    }
    // SAFETY: on success `owner` points into the descriptor, which is freed only when
    // this returns.
    unsafe { sid_text(owner) }
}

/// What the system reads and writes while an operation is pending.
struct Operation {
    state: OVERLAPPED,
    buffer: Vec<u8>,
}

/// Starts an operation on `pipe` with `start` and waits until it has ended, or until
/// `until`; then it is cancelled, and is an error of the kind `TimedOut` unless it was
/// done after all. Gives the number of bytes and the buffer.
///
/// `start` gets the pipe, the buffer and the state, and must start one operation with
/// them and nothing else. Only one runs on a pipe at a time: every caller here has it
/// `&mut`, so the state of the handle can say when it has ended.
fn run(
    pipe: &mut File,
    buffer: Vec<u8>,
    until: Option<Instant>,
    start: impl FnOnce(HANDLE, &mut Vec<u8>, *mut OVERLAPPED) -> i32,
) -> io::Result<(usize, Vec<u8>)> {
    let handle = pipe.as_raw_handle();
    let mut operation = Box::new(Operation {
        state: OVERLAPPED::default(),
        buffer,
    });
    let state = &raw mut operation.state;
    if start(handle, &mut operation.buffer, state) == 0 {
        let error = io::Error::last_os_error();
        if !is(&error, ERROR_IO_PENDING) {
            return Err(error); // It never began.
        }
    }
    let wait = until.map_or(INFINITE, |until| {
        let left = until.saturating_duration_since(Instant::now());
        // Rounded up, and never as long as INFINITE.
        u32::try_from(left.as_millis() + 1).map_or(INFINITE - 1, |ms| ms.min(INFINITE - 1))
    });
    let mut length = 0;
    // SAFETY: the handle is open while `pipe` is borrowed, `state` belongs to the one
    // operation started on it just now and is on the heap, and `length` is a local.
    let mut done = unsafe { GetOverlappedResultEx(handle, state, &raw mut length, wait, 0) };
    let mut error = io::Error::last_os_error();
    let is_late = done == 0 && is(&error, WAIT_TIMEOUT);
    if is_late {
        // SAFETY: as above. If it has ended meanwhile, there is nothing to cancel, which
        // the next call finds out, so the result does not matter.
        unsafe { CancelIoEx(handle, state) };
        // SAFETY: as above. With 1 it waits until the operation has ended, one way or
        // the other (`a_cancelled_read_or_write_has_ended_and_the_pipe_goes_on`).
        done = unsafe { GetOverlappedResult(handle, state, &raw mut length, 1) };
        error = io::Error::last_os_error();
    }
    if done != 0 {
        return Ok((length as usize, operation.buffer));
    }
    let ended = [
        ERROR_OPERATION_ABORTED,
        ERROR_BROKEN_PIPE,
        ERROR_NO_DATA,
        ERROR_PIPE_NOT_CONNECTED,
    ];
    if !ended.iter().any(|code| is(&error, *code)) {
        // Perhaps it was the wait that failed and not the operation, which may then
        // still use this memory. So it is never freed.
        std::mem::forget(operation);
    }
    if is_late && is(&error, ERROR_OPERATION_ABORTED) {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Err(error)
}

/// Waits for a client. One that has come and gone already is an error of its own, after
/// which the pipe is to be disconnected and can be used again
/// (`a_client_that_came_and_went_does_not_spoil_the_pipe`).
pub fn connect(pipe: &mut File) -> io::Result<()> {
    let connected = run(pipe, Vec::new(), None, |pipe, _, state| {
        // SAFETY: `pipe` is an open pipe made for overlapped use, and `state` a zeroed
        // OVERLAPPED that `run` keeps until the operation has ended.
        unsafe { ConnectNamedPipe(pipe, state) }
    });
    match connected {
        // It came before we waited.
        Err(e) if is(&e, ERROR_PIPE_CONNECTED) => Ok(()),
        other => other.map(drop),
    }
}

/// Puts what comes next into `room` and gives its length; 0 if the client has closed its
/// end.
pub fn read(pipe: &mut File, room: &mut [u8], until: Instant) -> io::Result<usize> {
    let most = room.len().min(PIPE_BUFFER as usize);
    let done = run(pipe, vec![0; most], Some(until), |pipe, buffer, state| {
        let most = u32::try_from(buffer.len()).unwrap_or(PIPE_BUFFER);
        // SAFETY: `pipe` is an open pipe made for overlapped use. `buffer` has `most`
        // bytes, for it is no longer than PIPE_BUFFER. It is on the heap, and `run`
        // keeps it and `state`, a zeroed OVERLAPPED, untouched until the read has
        // ended. The count is not asked for here.
        unsafe { ReadFile(pipe, buffer.as_mut_ptr(), most, ptr::null_mut(), state) }
    });
    match done {
        Ok((length, buffer)) => {
            room[..length].copy_from_slice(&buffer[..length]);
            Ok(length)
        }
        Err(e) if is(&e, ERROR_BROKEN_PIPE) => Ok(0),
        Err(e) => Err(e),
    }
}

/// Writes the beginning of `bytes`, which must not be empty, and gives its length. Waits
/// while the client has not read enough of what was written before.
pub fn write(pipe: &mut File, bytes: &[u8], until: Instant) -> io::Result<usize> {
    let part = bytes[..bytes.len().min(PIPE_BUFFER as usize)].to_vec();
    let done = run(pipe, part, Some(until), |pipe, buffer, state| {
        let length = u32::try_from(buffer.len()).unwrap_or(PIPE_BUFFER);
        // SAFETY: as in `read`; the system only reads from the buffer.
        unsafe { WriteFile(pipe, buffer.as_ptr(), length, ptr::null_mut(), state) }
    });
    done.map(|(length, _)| length)
}

/// Sends the client away, and with it what it has not read
/// (`what_a_client_has_not_read_is_lost_when_it_is_disconnected`). The pipe can then wait
/// for the next.
pub fn disconnect(pipe: &mut File) -> io::Result<()> {
    // SAFETY: the handle is open while `pipe` is borrowed, and no operation is pending.
    if unsafe { DisconnectNamedPipe(pipe.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Whether it is this error of the system.
pub fn is(error: &io::Error, code: u32) -> bool {
    // Dropped: nothing. The codes asked for are constants of Windows that fit.
    error.raw_os_error() == i32::try_from(code).ok()
}
