//! What the window has of the desktop besides its engine: the file of its settings, and the
//! icon beside the clock.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::platform::hotkey;
use crate::platform::tray::{Told, Tray};
use crate::settings::{self, Kept};

/// The window's side of the desktop.
pub struct Outside {
    /// Where the settings are written, if anywhere.
    settings_file: Option<PathBuf>,
    tray: Option<Tray>,
    /// What the desktop tells the window.
    told: Receiver<Told>,
    tell: Sender<Told>,
}

impl Outside {
    pub fn new(settings_file: Option<PathBuf>) -> Self {
        let (tell, told) = channel();
        Outside {
            settings_file,
            tray: None,
            told,
            tell,
        }
    }

    /// Adds the icon beside the clock and takes the key from anywhere, where there are
    /// such. `key` is as the settings write it.
    pub fn add_tray(&mut self, ctx: &egui::Context, key: &str) {
        let tell = self.teller(ctx);
        let key = hotkey::parse(key).unwrap_or_else(|why| {
            tell(Told::NoKey(why));
            None
        });
        self.tray = Tray::start(key, tell);
    }

    /// Takes what the desktop tells from whatever thread, and has the window look at it.
    fn teller(&self, ctx: &egui::Context) -> impl Fn(Told) + Send + 'static {
        let (tell, waker) = (self.tell.clone(), ctx.clone());
        move |what| {
            // Dropped: that the window has ended.
            drop(tell.send(what));
            waker.request_repaint();
        }
    }

    /// What was told since this was last asked.
    pub fn told(&self) -> Vec<Told> {
        self.told.try_iter().collect()
    }

    /// What the icon says.
    pub fn says(&self, line: &str) {
        if let Some(tray) = &self.tray {
            tray.says(line);
        }
    }

    /// Writes the settings.
    pub fn keep(&self, kept: &Kept) -> std::io::Result<()> {
        match &self.settings_file {
            Some(file) => settings::write(file, kept),
            None => Ok(()),
        }
    }
}
