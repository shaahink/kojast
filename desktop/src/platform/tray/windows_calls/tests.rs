//! What another thread can do while the menu of the icon is open. Both tests open the real
//! menu, so they do nothing unless `KOJAST_HOSTED` is set, as on the hosted Windows machine:
//! on a person's own they would open one under their pointer.
//!
//! Every wait has a limit, and whatever can hang is done on a thread that nobody joins: a red
//! test ends, and the job with it. What was seen is written past the test runner, which shows
//! nothing of a test that is green: so the log says that the menu was there.

use std::io::Write;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, IsWindowVisible, WM_CANCELMODE,
};

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// One menu at a time: a second would take the front from the first, which then closes.
static ONE_MENU: Mutex<()> = Mutex::new(());

/// How long the shell may take over the icon, and the system over the menu.
const TO_BEGIN: Duration = Duration::from_secs(20);
/// How long the window may wait for its line to be taken.
const TO_SAY: Duration = Duration::from_secs(2);
/// How long the icon may take to go.
const TO_GO: Duration = Duration::from_secs(5);

fn is_hosted() -> bool {
    std::env::var_os("KOJAST_HOSTED").is_some()
}

/// Writes to the log of the job, also when the test is green.
fn log(what: &str) {
    // Dropped: that nobody reads it.
    drop(writeln!(std::io::stderr(), "the icon's menu: {what}"));
}

/// Does it on a thread of its own, and gives the end at which its result comes.
fn elsewhere<T: Send + 'static>(does: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (send, done) = channel();
    std::thread::spawn(move || drop(send.send(does())));
    done
}

/// Whether the thread of this hidden window has a menu on the screen.
fn has_menu(window: isize) -> bool {
    let class = wide("#32768");
    let mut found = null_mut();
    // SAFETY: the class is a live text that ends with 0. The other values are numbers, and a
    // window that has gone meanwhile makes a call fail and no more.
    unsafe {
        let thread = GetWindowThreadProcessId(window as HWND, null_mut());
        loop {
            found = FindWindowExW(null_mut(), found, class.as_ptr(), null());
            if found.is_null() {
                return false;
            }
            let of = GetWindowThreadProcessId(found, null_mut());
            if thread != 0 && of == thread && IsWindowVisible(found) != 0 {
                return true;
            }
        }
    }
}

/// An icon whose menu is open, as after a right click on it.
fn with_open_menu() -> Result<Tray, Box<dyn std::error::Error>> {
    let (send, told) = channel();
    // Dropped: that the test has ended.
    let tell = Box::new(move |what| drop(send.send(what)));
    let tray = Tray::start("made up", None, tell).ok_or("no tray")?;
    let said = told.recv_timeout(TO_BEGIN);
    // The message that the shell sends for it.
    let window = tray.window as HWND;
    // SAFETY: the call takes numbers, and the window lives as long as `tray`.
    unsafe { PostMessageW(window, TOUCHED, 0, WM_RBUTTONUP as LPARAM) };
    let until = Instant::now() + TO_BEGIN;
    while !has_menu(tray.window) {
        if Instant::now() >= until {
            let gone = elsewhere(move || drop(tray)).recv_timeout(TO_GO);
            let why = format!("no menu came. The icon: {said:?}. Its end: {gone:?}");
            log(&why);
            return Err(why.into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    log(&format!("it is open. The icon: {said:?}"));
    Ok(tray)
}

/// The window tells the icon each change of its line, on the thread that draws: it must not
/// wait until a person closes the menu.
#[test]
fn a_line_is_said_while_the_menu_is_open() -> TestResult {
    if !is_hosted() {
        return Ok(());
    }
    let _one = ONE_MENU.lock().unwrap_or_else(PoisonError::into_inner);
    let tray = with_open_menu()?;
    let window = tray.window;
    let began = Instant::now();
    let said = elsewhere(move || {
        tray.says("a made-up state");
        tray
    });
    let in_time = said.recv_timeout(TO_SAY);
    let (took, is_open) = (began.elapsed(), has_menu(window));
    let came_back = in_time.is_ok();
    log(&format!(
        "a line was said: {came_back}, after {took:?}; the menu is still open: {is_open}"
    ));
    // The menu is closed, after the line has been handed to the icon: both are messages to
    // one window, which takes them in turn.
    // SAFETY: the call takes numbers.
    unsafe { PostMessageW(window as HWND, WM_CANCELMODE, 0, 0) };
    let tray = in_time.or_else(|_| said.recv_timeout(TO_GO))?;
    let gone = elsewhere(move || drop(tray)).recv_timeout(TO_GO);
    log(&format!("closed, and the icon's end: {gone:?}"));
    assert!(came_back, "the window waits for the menu to be closed");
    assert!(is_open, "the menu had closed by itself: nothing was seen");
    assert!(gone.is_ok(), "the icon's thread did not end");
    Ok(())
}

/// Kojast ends while the menu is open, as by `--quit`: the icon's thread ends, and the
/// window, which waits for it, goes on.
#[test]
fn the_icon_goes_while_its_menu_is_open() -> TestResult {
    if !is_hosted() {
        return Ok(());
    }
    let _one = ONE_MENU.lock().unwrap_or_else(PoisonError::into_inner);
    let tray = with_open_menu()?;
    let window = tray.window;
    let began = Instant::now();
    let gone = elsewhere(move || drop(tray)).recv_timeout(TO_GO);
    let (took, is_open) = (began.elapsed(), has_menu(window));
    log(&format!(
        "the icon's end: {gone:?}, after {took:?}; the menu is still open: {is_open}"
    ));
    assert!(gone.is_ok(), "the icon's thread does not end");
    Ok(())
}
