//! The icon and the key from anywhere on Windows: a thread with a hidden window, to which the shell sends what is done
//! to the icon. The window is a top-level one and not one for messages only, which would not
//! hear the shell start again, and then the icon is added anew.
#![allow(unsafe_code, reason = "the icon and its menu have no safe wrapper")]

use std::cell::RefCell;
use std::io;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFY_ICON_MESSAGE,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HICON, MF_CHECKED,
    MF_GRAYED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, PostMessageW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_CLOSE, WM_COPYDATA, WM_DESTROY, WM_HOTKEY,
    WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
};

use super::{Hotkey, SIDE, Told, picture};
use crate::platform::autostart;
use crate::platform::instance::windows_calls::{CLASS, told};

/// Something was done to the icon: sent by the shell.
const TOUCHED: u32 = WM_APP + 1;
/// The line has changed: sent by this program.
const SAYS: u32 = WM_APP + 2;
/// The entries of the menu.
const SHOW: usize = 1;
const QUIT: usize = 2;
const AT_SIGN_IN: usize = 3;

/// The icon, held by the window.
pub struct Tray {
    /// The address of the hidden window, which lives as long as the thread.
    window: isize,
    line: Arc<Mutex<String>>,
    thread: Option<JoinHandle<()>>,
}

/// What the thread of the icon holds.
struct Desk {
    window: HWND,
    icon: HICON,
    /// The message by which the shell says that it has started.
    shell_began: u32,
    line: Arc<Mutex<String>>,
    tell: Box<dyn Fn(Told) + Send>,
}

thread_local! {
    /// Of the one thread that has the icon. It is changed only before the first message is
    /// taken and after the last, so that a message that comes while another is being
    /// answered, as while the menu is open, finds it.
    static DESK: RefCell<Option<Desk>> = const { RefCell::new(None) };
}

/// A text as the system takes it.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

impl Tray {
    pub fn start(name: &str, key: Option<Hotkey>, tell: Box<dyn Fn(Told) + Send>) -> Option<Self> {
        let title = wide(name);
        let line = Arc::new(Mutex::new("Kojast".to_string()));
        let (made, window) = channel();
        let of_thread = Arc::clone(&line);
        let thread = std::thread::Builder::new().name("tray".into());
        let thread = thread
            .spawn(move || run(&title, of_thread, key, tell, &made))
            .ok()?;
        // Without a window the thread has said why, and has ended.
        let window = window.recv().ok()?;
        Some(Tray {
            window,
            line,
            thread: Some(thread),
        })
    }

    pub fn says(&self, line: &str) {
        *self.line.lock().unwrap_or_else(PoisonError::into_inner) = line.to_string();
        self.post(SAYS);
    }

    fn post(&self, message: u32) {
        // SAFETY: the call takes numbers. The window lives until this posts `WM_CLOSE`, and
        // a message to one that is gone is an error and no more.
        unsafe { PostMessageW(self.window as HWND, message, 0, 0) };
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.post(WM_CLOSE);
        if let Some(thread) = self.thread.take() {
            // Dropped: that it panicked. The icon goes with the process then.
            drop(thread.join());
        }
    }
}

/// The thread: the window, the icon, and the messages until the window is closed.
fn run(
    title: &[u16],
    line: Arc<Mutex<String>>,
    key: Option<Hotkey>,
    tell: Box<dyn Fn(Told) + Send>,
    made: &Sender<isize>,
) {
    let window = match hidden_window(title) {
        Ok(window) => window,
        Err(e) => return tell(Told::NotThere(e.to_string())),
    };
    let desk = Desk {
        window,
        icon: icon(),
        // SAFETY: the text is a live one that ends with 0.
        shell_began: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
        line,
        tell,
    };
    DESK.with_borrow_mut(|held| *held = Some(desk));
    if made.send(window as isize).is_err() {
        // Nobody waits for it: there is no icon to be held, and the window ends here.
        return;
    }
    // Only now: a shell that has just begun can take seconds, and nobody is to wait for it.
    with_desk(|desk| {
        if let Some(key) = key {
            take(desk, key);
        }
        add(desk);
    });
    let mut message = MSG::default();
    // SAFETY: `message` is a live value that the calls fill and read; it is of this thread.
    unsafe {
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
    if let Some(desk) = DESK.with_borrow_mut(Option::take) {
        // SAFETY: the icon was made here, is shown nowhere any more, and is let go of once.
        unsafe { DestroyIcon(desk.icon) };
    }
}

/// Does something with what the thread holds, if it holds it.
fn with_desk(does: impl FnOnce(&Desk)) {
    // At the end of the thread there is nothing any more to do it with.
    DESK.try_with(|held| {
        if let Ok(held) = held.try_borrow() {
            held.as_ref().map(does);
        }
    })
    .unwrap_or_default();
}

/// `title` ends with 0.
fn hidden_window(title: &[u16]) -> io::Result<HWND> {
    let class = wide(CLASS);
    // SAFETY: with no name the call gives this program's own module, and nothing to free.
    let module = unsafe { GetModuleHandleW(null()) };
    let of_class = WNDCLASSW {
        lpfnWndProc: Some(answer),
        hInstance: module,
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    // SAFETY: the class, its name and the title live for the length of both calls, and
    // `answer` has the form the system calls. That the class is there already is no harm: it
    // is this one.
    // The window belongs to this thread and has no parent, no menu and no value to pass.
    let window = unsafe {
        RegisterClassW(&of_class);
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            module,
            null(),
        )
    };
    match window.is_null() {
        true => Err(io::Error::last_os_error()),
        false => Ok(window),
    }
}

/// The icon as the system has one.
fn icon() -> HICON {
    let (nothing, picture) = (vec![0_u8; SIDE * SIDE / 8], picture());
    let side = SIDE as i32;
    // SAFETY: both texts of pixels are as long as the numbers say: one bit for each pixel in
    // the first, 32 in the second. The system copies them.
    unsafe {
        CreateIcon(
            null_mut(),
            side,
            side,
            1,
            32,
            nothing.as_ptr(),
            picture.as_ptr(),
        )
    }
}

/// Tells the shell about the icon, and whether it took it.
fn notify(desk: &Desk, what: NOTIFY_ICON_MESSAGE) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: desk.window,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: TOUCHED,
        hIcon: desk.icon,
        ..Default::default()
    };
    let line = desk.line.lock().unwrap_or_else(PoisonError::into_inner);
    // One place is left for the 0 at the end.
    let room = data.szTip.len() - 1;
    for (place, unit) in data.szTip.iter_mut().zip(line.encode_utf16().take(room)) {
        *place = unit;
    }
    drop(line);
    // SAFETY: `data` is a live value of the length it says, and the shell copies it.
    unsafe { Shell_NotifyIconW(what, &data) != 0 }
}

/// The number by which this thread knows its one key.
const KEY: i32 = 1;

/// Takes the key. While it is held down it comes once.
fn take(desk: &Desk, key: Hotkey) {
    let held = key.held | MOD_NOREPEAT;
    // SAFETY: the call takes numbers and a window of this thread, which gets the key until
    // it lets go of it or ends.
    if unsafe { RegisterHotKey(desk.window, KEY, held, key.key) } == 0 {
        (desk.tell)(Told::NoKey(io::Error::last_os_error().to_string()));
    }
}

fn add(desk: &Desk) {
    (desk.tell)(match notify(desk, NIM_ADD) {
        true => Told::IsThere,
        false => Told::NotThere("the shell took no icon".into()),
    });
}

/// Shows the menu where the pointer is, and tells what was chosen.
fn menu(desk: &Desk) {
    // Copied in one statement, which lets go of the lock: while the menu is open the window
    // says its next line, and `answer`, called by the menu's own loop, reads it.
    let line = wide(&desk.line.lock().unwrap_or_else(PoisonError::into_inner));
    let (show, quit) = (wide("Show"), wide("Quit"));
    let at_sign_in = wide("Start at sign-in");
    // One that cannot be known is shown as off; choosing it says why.
    let tick = match autostart::is_on().unwrap_or(false) {
        true => MF_CHECKED,
        false => MF_UNCHECKED,
    };
    let mut at = POINT::default();
    // SAFETY: the menu is made and let go of here. The texts and `at` live for the length of
    // the calls. The window is this thread's own; it is brought to the front, and sent an
    // empty message after, because a menu of the tray would else not close at a click
    // beside it, as the description of the call says.
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, line.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, SHOW, show.as_ptr());
        AppendMenuW(menu, MF_STRING | tick, AT_SIGN_IN, at_sign_in.as_ptr());
        AppendMenuW(menu, MF_STRING, QUIT, quit.as_ptr());
        GetCursorPos(&mut at);
        SetForegroundWindow(desk.window);
        let how = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, how, at.x, at.y, 0, desk.window, null());
        PostMessageW(desk.window, WM_NULL, 0, 0);
        DestroyMenu(menu);
        chosen
    };
    match chosen as usize {
        SHOW => (desk.tell)(Told::Show),
        AT_SIGN_IN => (desk.tell)(Told::AtSignIn),
        QUIT => (desk.tell)(Told::Quit),
        _ => {}
    }
}

/// Answers a message to the hidden window. The system calls it on the thread of the icon.
extern "system" fn answer(window: HWND, message: u32, with: WPARAM, more: LPARAM) -> LRESULT {
    match message {
        TOUCHED => with_desk(|desk| match more as u32 {
            WM_LBUTTONUP => (desk.tell)(Told::Show),
            WM_RBUTTONUP => menu(desk),
            _ => {}
        }),
        WM_HOTKEY => with_desk(|desk| (desk.tell)(Told::Toggle)),
        // If the shell takes no change it keeps the line before.
        SAYS => with_desk(|desk| {
            notify(desk, NIM_MODIFY);
        }),
        // Another start of the program. 1 says that it was understood.
        WM_COPYDATA => {
            // SAFETY: this is such a message, and it is being answered.
            let Some(ask) = (unsafe { told(more) }) else {
                return 0;
            };
            with_desk(|desk| (desk.tell)(Told::Asked(ask)));
            return 1;
        }
        // SAFETY: the window is this one, of this thread, and is closed once.
        WM_CLOSE => unsafe {
            DestroyWindow(window);
        },
        WM_DESTROY => {
            // That there was none to remove is no harm.
            with_desk(|desk| {
                notify(desk, NIM_DELETE);
            });
            // SAFETY: both calls take numbers and a window of this thread. That it held no key
            // is no harm. The second ends the loop of this thread.
            unsafe {
                UnregisterHotKey(window, KEY);
                PostQuitMessage(0);
            }
        }
        // The shell has started again, and has no icons: this one is added anew.
        began => {
            with_desk(|desk| {
                if began == desk.shell_began {
                    add(desk);
                }
            });
            // SAFETY: what the system gave is handed on as it came.
            return unsafe { DefWindowProcW(window, message, with, more) };
        }
    }
    0
}

#[cfg(test)]
mod tests;
