//! The window itself, and the only place where it meets what is outside it: the model,
//! the ends of the channels to the thread that talks to the engine, and a frame. In a
//! frame, what happened goes to the update as messages, the views draw the model and say
//! what the person did, and what the update asks for is carried out here. Nothing is
//! decided here.
//!
//! Nothing here waits for the engine: a frame takes what has arrived and draws it. A frame
//! is drawn when a key or the pointer did something, when news arrived, or when something
//! on the screen is due to change; else the window sleeps.

mod outside;
mod place;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui::Ui;

use crate::args::Args;
use crate::engine::link::{self, Places, Stopper};
use crate::engine::{self, News, TimingLog, Wish};
use crate::format;
use crate::keys;
use crate::message::{Effect, Message};
use crate::model::{Model, Search};
use crate::pace::{self, Attention};
use crate::platform::autostart;
use crate::platform::instance::{First, What};
use crate::platform::open;
use crate::platform::tray::Told;
use crate::script::player::Player;
use crate::settings::{Kept, Opened};
use crate::update::update;
use crate::view;
use outside::Outside;

/// The window: the model, and what reaches outside it.
pub struct App {
    /// Everything that decides what is drawn. Only the update changes it.
    model: Model,
    ctx: egui::Context,
    wishes: Sender<Wish>,
    news: Receiver<(u64, News)>,
    stopper: Stopper,
    log: Arc<TimingLog>,
    worker: Option<JoinHandle<()>>,
    /// The script that the command line names, if it names one.
    script: Option<Player>,
    /// The rest of the desktop: the settings' file and the icon beside the clock.
    outside: Outside,
    /// The news that arrived before this frame began.
    arrived: Vec<(u64, News)>,
    /// When this frame began: the moment of everything that happens in it.
    frame_began: Instant,
    /// When the frame before this one was let go on.
    last_frame: Instant,
}

/// What is searched first: what the command line asks for, else what the settings hold.
fn sought(args: Args, kept: &Kept) -> Search {
    let root = args.root.map(|root| root.to_string_lossy().into_owned());
    let root = root.unwrap_or_else(|| kept.root.clone());
    let program = args.engine.unwrap_or_else(link::beside_this_program);
    let mut search = Search::new(program, args.connect.unwrap_or(kept.connect), root);
    // Dropped: why it is not known. Then a folder is taken as it is named.
    search.here = std::env::current_dir().unwrap_or_default();
    if let What::Search(text) = args.what {
        search.text = text;
    }
    search
}

impl App {
    /// Opens the window and starts the thread that talks to the engine. If the command
    /// line names a folder, or the settings do, an engine is found or started for it at once.
    /// `wrong` says what was wrong with the command line, if anything was.
    pub fn new(ctx: &egui::Context, args: Args, wrong: Option<String>, settings: Opened) -> Self {
        view::look::set(ctx);
        let mut message = wrong;
        let log = TimingLog::at(args.timing_log.as_deref());
        let log = Arc::new(log.unwrap_or_else(|why| {
            message = Some(why);
            TimingLog::default()
        }));
        let script = args.script.as_deref();
        let script = script.map(|path| Player::from_file(ctx, path)).transpose();
        let script = script.unwrap_or_else(|why| {
            message = Some(why);
            None
        });
        let waker = ctx.clone();
        let wake = Box::new(move || waker.request_repaint());
        let places = Places {
            service: kojast::service_folder().map_err(|e| e.to_string()),
            record: settings.engines.clone(),
            to_serve: engine::link::TO_SERVE,
        };
        let thread = engine::start(wake, Arc::clone(&log), places);
        let worker = match thread.handle {
            Ok(worker) => Some(worker),
            Err(e) => {
                message = Some(format!("a thread could not be started: {e}"));
                None
            }
        };
        let is_away = args.starts_away(&settings.kept.root);
        let search = sought(args, &settings.kept);
        let starts = !search.root_text.is_empty() && message.is_none();
        let opens_panel = settings.kept.is_panel_open;
        let outside = Outside::new(settings.file.clone());
        let goes_to = settings.kept.place;
        let now = Instant::now();
        let mut app = App {
            model: Model::restored(search, message, settings),
            ctx: ctx.clone(),
            wishes: thread.wishes,
            news: thread.news,
            stopper: thread.stopper,
            log,
            worker,
            script,
            outside,
            arrived: Vec::new(),
            frame_began: now,
            last_frame: now,
        };
        let presence = &mut app.model.screen.presence;
        (presence.is_away, presence.goes_to) = (is_away, goes_to);
        if opens_panel {
            app.send(Message::PanelToggled);
        }
        if starts {
            app.send(Message::Start);
        } else {
            app.carry_out(Effect::Ask(Wish::Roots));
        }
        app
    }

    /// Adds the icon beside the clock and takes the key from anywhere, where there are
    /// such. Not for a script: nobody is there to use it. `first`: this is the one Kojast
    /// with these settings.
    pub fn with_tray(mut self, first: Option<First>) -> Self {
        if let Some(first) = first {
            self.outside.hold(first, &self.ctx);
        }
        if self.script.is_some() {
            // A script that hides the window shows it again itself.
            self.send(Message::Tray(Told::IsThere));
        } else {
            let key = &self.model.settings.kept.key_from_anywhere;
            self.outside.add_tray(&self.ctx, key);
            self.look_at_sign_in();
        }
        self
    }

    /// Whether Kojast is started at sign-in. Where the system does not say, there is no
    /// switch for it.
    fn look_at_sign_in(&mut self) {
        if let Ok(on) = autostart::is_on() {
            self.send(Message::IsAtSignIn(on));
        }
    }

    /// What happened goes to the update, and what the update asks for is carried out. The
    /// update is told the beginning of the frame: that is when a key or a click was read.
    fn send(&mut self, message: Message) {
        self.send_at(message, self.frame_began);
    }

    fn send_at(&mut self, message: Message, now: Instant) {
        for effect in update(&mut self.model, message, now) {
            self.carry_out(effect);
        }
    }

    /// Says how something that the shell did has ended. The update is told the moment at
    /// which that is known, not the beginning of the frame: the doing may have taken longer
    /// than a note stays, and the note would be over before it was ever drawn.
    fn say(&mut self, said: String) {
        self.send_at(Message::Said(said), Instant::now());
    }

    fn carry_out(&mut self, effect: Effect) {
        use egui::ViewportCommand::{CancelClose, Close, Focus, Minimized, Title, Visible};
        let ctx = &self.ctx;
        match effect {
            // Dropped: the error that the thread has ended. It ends only with the window.
            Effect::Ask(wish) => drop(self.wishes.send(wish)),
            // Dropped: whether there was one.
            Effect::StopEngine => _ = self.stopper.stop(),
            Effect::EndEngine => self.stopper.stop_for_good(),
            Effect::Open(path) => {
                let opened = open::open(&path);
                let has_opened = opened.is_ok();
                self.handed(&path, opened);
                if has_opened {
                    self.send(Message::Opened);
                }
            }
            Effect::Reveal(path) => self.handed(&path, open::reveal(&path)),
            Effect::Copy(text) => self.ctx.copy_text(text),
            Effect::Title(title) => self.ctx.send_viewport_cmd(Title(title)),
            Effect::Close => self.ctx.send_viewport_cmd(Close),
            Effect::KeepOpen => self.ctx.send_viewport_cmd(CancelClose),
            Effect::Hide => self.ctx.send_viewport_cmd(Visible(false)),
            Effect::Minimize => self.ctx.send_viewport_cmd(Minimized(true)),
            Effect::Show => {
                for command in [Visible(true), Minimized(false), Focus] {
                    self.ctx.send_viewport_cmd(command);
                }
            }
            Effect::BackTo(place) => place::back_to(place, ctx.pixels_per_point())
                .into_iter()
                .for_each(|command| ctx.send_viewport_cmd(command)),
            Effect::TraySays(line) => self.outside.says(&line),
            Effect::AtSignIn(on) => {
                if let Err(e) = autostart::set(on) {
                    self.say(format!("The start at sign-in could not be changed: {e}"));
                }
                self.look_at_sign_in();
            }
            // Only a script asks for a picture.
            Effect::Picture(file) => {
                if let Some(script) = &self.script {
                    script.take_picture(&self.ctx, file);
                }
            }
            Effect::Keep { kept, before } => {
                let written = self.outside.keep(&kept, &before).map(|()| kept);
                self.send(Message::Written(written.map_err(|e| e.to_string())));
            }
            Effect::Redraw => self.ctx.request_repaint(),
            Effect::Log(line) => self.log.line(|| line),
        }
    }

    /// Says so if a file or a folder could not be handed to the system.
    fn handed(&mut self, path: &Path, handed: std::io::Result<()>) {
        if let Err(e) = handed {
            let shown = format::plain(&path.to_string_lossy()).into_owned();
            self.say(format!("Not opened: {shown}: {e}"));
        }
    }

    /// A frame that only a moving pointer, a wheel or an animation asked for keeps its
    /// distance from the one before; a key, a click and news do not wait.
    fn keep_distance(&mut self, ctx: &egui::Context) {
        self.arrived.extend(self.news.try_iter());
        let is_pressing = !self.arrived.is_empty()
            || self.model.results.waiting.drawn.is_some()
            || ctx.input(|input| input.events.iter().any(pace::presses));
        if let Some(wait) = pace::frame_waits(self.last_frame.elapsed(), is_pressing) {
            // News ends the wait, since it is pressing.
            match self.news.recv_timeout(wait) {
                Ok(news) => self.arrived.push(news),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => std::thread::sleep(wait),
            }
        }
        self.last_frame = Instant::now();
    }

    /// What happened since the frame before goes to the update, in this order: what became
    /// of a script's pictures, the news of the engine, how much of the window is seen,
    /// that a frame began, what a script asked for, and the keys. Gives back the keys that go
    /// by what the views say in this frame: they come after the views' own messages.
    fn hear(&mut self, ui: &Ui) -> Vec<Message> {
        let written = self.script.as_mut().map(Player::written);
        for said in written.unwrap_or_default() {
            self.say(said);
        }
        for (of, news) in std::mem::take(&mut self.arrived) {
            self.send(Message::News(of, news));
        }
        for what in self.outside.told() {
            self.send(Message::Tray(what));
        }
        let viewport = ui.input(|input| input.viewport().clone());
        if viewport.close_requested() {
            self.send(Message::CloseWished);
        }
        let attention = Attention::of(viewport.visible(), viewport.focused);
        self.send(Message::Attention(attention));
        let (zoom, before) = (ui.ctx().zoom_factor(), self.model.settings.kept.place);
        if let Some(place) = place::of(&viewport, zoom, before) {
            self.send(Message::Placed(place));
        }
        self.send(Message::FrameBegan);
        if let Some(asked) = self.script.as_mut().and_then(Player::asked) {
            self.send(asked);
        }
        // While a folder is being typed, the arrows and Enter are that field's.
        let has_list = self.model.engine.phase.has_engine();
        let keys = keys::read(ui.ctx(), has_list, view::rows_of_a_page(ui));
        let (after_the_views, now): (Vec<_>, Vec<_>) =
            keys.into_iter().partition(keys::goes_by_the_views);
        for message in now {
            self.send(message);
        }
        after_the_views
    }

    /// One frame. It also runs while nothing of the window is seen, ten times a second at
    /// most and only when something asked for it: nothing is drawn then, and the news is
    /// still taken, so that it does not pile up.
    fn frame(&mut self, ui: &mut Ui) {
        self.frame_began = Instant::now();
        let ctx = ui.ctx().clone();
        self.keep_distance(&ctx);
        let after_the_views = self.hear(ui);

        let mut happened = Vec::new();
        view::draw(&self.model, ui, &mut happened);
        happened.extend(after_the_views);
        // The views drew before the update runs: what the person did to them is on the
        // screen in the frame after this one, which is asked for.
        if !happened.is_empty() {
            ctx.request_repaint();
        }
        for message in happened {
            self.send(message);
        }

        if let Some(since) = self.model.results.waiting.since {
            // The line under the search box says how long the engine has not answered.
            let waited = since.elapsed().as_millis() as u64;
            ctx.request_repaint_after(Duration::from_millis(1000 - waited % 1000));
        }
        self.send(Message::FrameDrawn);
        // What was due when the frame began has been done in it.
        let next = self.model.changes_at().filter(|at| *at > self.frame_began);
        if let Some(at) = next {
            ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));
        }
        if let Some(script) = &mut self.script {
            script.play(&self.model, &ctx);
        }
    }
}

impl egui_cpu::App for App {
    fn ui(&mut self, ui: &mut Ui, _backend: &mut egui_cpu::Backend) {
        self.frame(ui);
    }

    fn on_exit(&mut self, _ctx: &egui::Context) {
        self.send(Message::Ending);
        // The thread ends when the wishes end.
        let (wishes, _) = channel();
        drop(std::mem::replace(&mut self.wishes, wishes));
        if let Some(worker) = self.worker.take() {
            engine::wait_for(worker, &self.stopper);
        }
    }
}
