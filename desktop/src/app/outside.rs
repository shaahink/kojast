//! What the window has of the desktop besides its engine: the file of its settings, and the
//! icon beside the clock.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::platform::hotkey;
use crate::platform::instance::First;
use crate::platform::tray::{Told, Tray};
use crate::settings::{self, Kept, Place};

/// The window's side of the desktop.
pub struct Outside {
    /// Where the settings are written, if anywhere.
    settings_file: Option<PathBuf>,
    /// Where the window was the last time, until it is brought back to there.
    pub goes_to: Option<Place>,
    tray: Option<Tray>,
    /// That this is the one Kojast with these settings, if it is.
    first: Option<First>,
    /// What the desktop tells the window.
    told: Receiver<Told>,
    tell: Sender<Told>,
}

impl Outside {
    pub fn new(settings_file: Option<PathBuf>, goes_to: Option<Place>) -> Self {
        let (tell, told) = channel();
        Outside {
            settings_file,
            goes_to,
            tray: None,
            first: None,
            told,
            tell,
        }
    }

    /// Holds the place of the one Kojast with these settings, and hears the other starts.
    #[cfg(not(windows))]
    pub fn hold(&mut self, first: First, ctx: &egui::Context) {
        let tell = self.teller(ctx);
        let heard = self.teller(ctx);
        match first.listen(move |ask| heard(Told::Asked(ask))) {
            // Another start can bring the window back. On Wayland no program can show a
            // window again that it has hidden.
            Ok(()) if std::env::var_os("WAYLAND_DISPLAY").is_none() => tell(Told::IsThere),
            Ok(()) => tell(Told::Alone),
            Err(e) => tell(Told::NotThere(e.to_string())),
        }
        self.first = Some(first);
    }

    /// Holds the place of the one Kojast with these settings. The other starts are heard by
    /// the thread of the icon.
    #[cfg(windows)]
    pub fn hold(&mut self, first: First, _: &egui::Context) {
        self.first = Some(first);
    }

    /// Adds the icon beside the clock and takes the key from anywhere, where there are
    /// such. `key` is as the settings write it.
    pub fn add_tray(&mut self, ctx: &egui::Context, key: &str) {
        let tell = self.teller(ctx);
        let key = hotkey::parse(key).unwrap_or_else(|why| {
            tell(Told::NoKey(why));
            None
        });
        #[cfg(windows)]
        let name = self.first.as_ref().map_or("", |first| first.name.as_str());
        #[cfg(not(windows))]
        let name = "";
        self.tray = Tray::start(name, key, tell);
        // On Windows another start, too, comes through the icon's thread.
        let is_reached = cfg!(unix) && self.first.is_some();
        if self.tray.is_none() && !is_reached {
            self.teller(ctx)(Told::Alone);
        }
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
