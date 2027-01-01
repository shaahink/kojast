//! The first Kojast on Windows: it holds a named object of the session, and is told through
//! the hidden window of its icon. Each call is behind a safe function.
#![allow(
    unsafe_code,
    reason = "a named object and a message to another program have no safe wrapper"
)]

use std::io;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::ptr::null;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, LPARAM};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WM_COPYDATA,
};

use super::{Ask, LONGEST, Role};

/// How long a second start tries to reach the first, which may itself have just begun.
const TO_REACH: Duration = Duration::from_secs(2);

/// What marks a message as one of another start, beside the many that any program sends.
const MARK: usize = 0x6B6F_6A61;

/// The one that runs.
pub struct First {
    /// Held as long as this lives: whoever made it is the first.
    _held: OwnedHandle,
    /// The title of the hidden window that is told.
    pub name: String,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

impl First {
    pub fn or_hand_over(name: &str, ask: &Ask) -> Result<Role, String> {
        let until = Instant::now() + TO_REACH;
        loop {
            if let Some(held) = hold(name).map_err(|e| e.to_string())? {
                let name = name.to_string();
                return Ok(Role::First(First { _held: held, name }));
            }
            if hand_over(name, ask) {
                return Ok(Role::Second);
            }
            if Instant::now() >= until {
                return Err("another Kojast runs and does not answer".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// The named object, if no other program of this session has it.
fn hold(name: &str) -> io::Result<Option<OwnedHandle>> {
    let name = wide(&format!("Local\\{name}"));
    // SAFETY: the name is a live text that ends with 0, and the system copies it. The error
    // is read before any other call can change it.
    let (held, error) = unsafe { (CreateMutexW(null(), 0, name.as_ptr()), GetLastError()) };
    if held.is_null() {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    // SAFETY: the call succeeded, so this is an open handle of this program, closed once.
    let held = unsafe { OwnedHandle::from_raw_handle(held) };
    Ok((error != ERROR_ALREADY_EXISTS).then_some(held))
}

/// Tells the window with this title. Whether it took it.
fn hand_over(name: &str, ask: &Ask) -> bool {
    let (class, title) = (wide(CLASS), wide(name));
    let text = ask.as_text();
    let data = COPYDATASTRUCT {
        dwData: MARK,
        cbData: text.len() as u32,
        lpData: text.as_ptr().cast_mut().cast(),
    };
    let (mut process, mut taken) = (0, 0);
    // SAFETY: the texts and `data` live until the last call returns, which copies them into
    // the other program and back to nowhere. A window that has gone meanwhile makes the
    // calls fail and no more. The program that is told may come to the front, which the
    // system allows only to whom the program in front gives it.
    unsafe {
        let window = FindWindowW(class.as_ptr(), title.as_ptr());
        if window.is_null() {
            return false;
        }
        GetWindowThreadProcessId(window, &mut process);
        AllowSetForegroundWindow(process);
        let wait = TO_REACH.as_millis() as u32;
        let data = (&raw const data) as LPARAM;
        let how = SMTO_ABORTIFHUNG;
        SendMessageTimeoutW(window, WM_COPYDATA, 0, data, how, wait, &mut taken);
    }
    taken == 1
}

/// The class of the hidden window of the icon.
pub const CLASS: &str = "Kojast tray";

/// What another start has told the hidden window in a message `WM_COPYDATA`.
///
/// # Safety
///
/// `more` is the last number of such a message while it is being answered: the system then
/// has the address of a live `COPYDATASTRUCT` in it.
pub unsafe fn told(more: LPARAM) -> Option<Ask> {
    // SAFETY: as the function asks of its caller; the address may still be none.
    let data = unsafe { (more as *const COPYDATASTRUCT).as_ref() }?;
    let length = data.cbData as usize;
    if data.dwData != MARK || length > LONGEST || data.lpData.is_null() {
        return None;
    }
    // SAFETY: the system has copied so many bytes to this address for the length of the
    // message, and nobody writes to them.
    let bytes = unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), length) };
    Ask::read(bytes)
}
