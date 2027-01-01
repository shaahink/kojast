//! The icon beside the clock, and the key from anywhere: with them the window can be put
//! away, and Kojast stays. On Windows a thread of its own has both; elsewhere there is
//! neither, and the desktop's own settings can give a key to a command.

#[cfg(not(windows))]
mod none;
#[cfg(windows)]
mod windows_calls;

#[cfg(not(windows))]
use none as system;
#[cfg(windows)]
use windows_calls as system;

use super::hotkey::Hotkey;
use super::instance::Ask;

/// What the icon tells the window.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "told on Windows, decided everywhere")
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    /// It is there: a window that is put away can be had again.
    IsThere,
    /// It could not be had, and why.
    NotThere(String),
    /// Nothing can bring back a window that is hidden.
    Alone,
    /// Show the window.
    Show,
    /// The key was pressed: show the window, or put it away if it is in front.
    Toggle,
    /// The key is another program's, or cannot be had for another reason, and why.
    NoKey(String),
    /// Have Kojast started at sign-in, or no longer.
    AtSignIn,
    /// End Kojast.
    Quit,
    /// Another start of the program was handed over.
    Asked(Ask),
}

/// The icon. It goes when this does.
pub struct Tray(system::Tray);

impl Tray {
    /// Adds the icon, and takes the key if there is to be one. `tell` is called on a thread
    /// of its own. `name` is the one by which another start finds this one. `None` where
    /// there is neither.
    pub fn start(
        name: &str,
        key: Option<Hotkey>,
        tell: impl Fn(Told) + Send + 'static,
    ) -> Option<Self> {
        system::Tray::start(name, key, Box::new(tell)).map(Tray)
    }

    /// The line over the menu and beside the pointer: the state of the index.
    pub fn says(&self, line: &str) {
        self.0.says(line);
    }
}

/// How many pixels the icon is wide and high.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "drawn on Windows, tested everywhere")
)]
const SIDE: usize = 32;

/// The icon, a magnifying glass: blue, green, red and how far it covers, from the top left.
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "drawn on Windows, tested everywhere")
)]
fn picture() -> Vec<u8> {
    let covers = |x: f32, y: f32| {
        let from_middle = (x - 13.0).hypot(y - 13.0);
        let is_ring = (7.5..=11.5).contains(&from_middle);
        let along = ((x + y) / 2.0).clamp(21.0, 28.5);
        let is_handle = (x - along).hypot(y - along) <= 2.5;
        is_ring || is_handle
    };
    let pixel = |at: usize| {
        let (x, y) = ((at % SIDE) as f32 + 0.5, (at / SIDE) as f32 + 0.5);
        match covers(x, y) {
            true => [0xFF, 0xA8, 0x3D, 0xFF],
            false => [0; 4],
        }
    };
    (0..SIDE * SIDE).flat_map(pixel).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_is_a_ring_with_a_handle() {
        let picture = picture();
        assert_eq!(picture.len(), SIDE * SIDE * 4);
        let is_drawn = |x: usize, y: usize| picture[(y * SIDE + x) * 4 + 3] == 0xFF;
        // The ring, its inside, the handle, and a corner.
        assert!(is_drawn(3, 13) && is_drawn(26, 26));
        assert!(!is_drawn(13, 13) && !is_drawn(31, 0));
    }

    /// The icon comes and goes, for real. Only on the hosted Windows machine, where
    /// `KOJAST_HOSTED` is set: on a person's own it would show one beside the clock.
    #[test]
    #[cfg(windows)]
    fn on_the_hosted_machine_the_icon_is_added_and_removed()
    -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("KOJAST_HOSTED").is_none() {
            return Ok(());
        }
        // Twice: nothing of the first is in the way of the second.
        for _ in 0..2 {
            let (send, told) = std::sync::mpsc::channel();
            // Dropped: nothing. The other end is held until the icon is gone.
            let tray =
                Tray::start("made up", None, move |what| drop(send.send(what))).ok_or("no tray")?;
            let wait = std::time::Duration::from_secs(20);
            assert_eq!(told.recv_timeout(wait)?, Told::IsThere);
            tray.says("a made-up state");
            drop(tray);
            // Its thread has ended, and its end of the channel with it.
            assert!(told.recv().is_err());
        }
        Ok(())
    }

    /// A key that is held is refused, and is to be had again when it is let go of. Only on
    /// the hosted Windows machine, where `KOJAST_HOSTED` is set: on a person's own it would
    /// take a key from them.
    #[test]
    #[cfg(windows)]
    fn a_key_that_is_held_is_refused_the_second_time() -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("KOJAST_HOSTED").is_none() {
            return Ok(());
        }
        // Not the key of the settings, which another test may hold.
        let key = crate::platform::hotkey::parse("Ctrl+Alt+Shift+F23")?;
        let wait = std::time::Duration::from_secs(20);
        let start = || {
            let (send, told) = std::sync::mpsc::channel();
            // Dropped: nothing. The other end is held as long as the icon.
            let tray = Tray::start("made up", key, move |what| drop(send.send(what)));
            tray.ok_or("no tray").map(|tray| (tray, told))
        };
        let (first, told) = start()?;
        assert_eq!(told.recv_timeout(wait)?, Told::IsThere);
        let (second, told) = start()?;
        let said = told.recv_timeout(wait)?;
        assert!(matches!(said, Told::NoKey(_)), "{said:?}");
        assert_eq!(told.recv_timeout(wait)?, Told::IsThere);
        drop((first, second));
        let (_third, told) = start()?;
        assert_eq!(told.recv_timeout(wait)?, Told::IsThere);
        Ok(())
    }
}
