//! The window itself: the model, the ends of the channels to the thread that talks to the
//! engine, and a frame. In a frame, what happened goes to the update as messages, what
//! the update asks for is carried out here, and the parts are drawn, in the files below
//! `view/`. Nothing is decided here.
//!
//! Nothing here waits for the engine: a frame takes what has arrived and draws it. A frame
//! is drawn when a key or the pointer did something, when news arrived, or when something
//! on the screen is due to change; else the window sleeps.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use egui::Ui;
use egui::mutex::Mutex;
use kojast::View;

use crate::args::Args;
use crate::engine::answers::State;
use crate::engine::link::{self, Start, Stopper};
use crate::engine::{News, TimingLog, Wish, Worker};
use crate::format;
use crate::keys;
use crate::message::{Effect, Message};
use crate::model::{Model, Phase, Search};
use crate::pace::{self, Attention};
use crate::platform::open;
use crate::script::player::{Command, Next, Player};
use crate::script::{self, picture};
use crate::update::update;
use crate::view::{help, look, pages, panel, status_bar, top};

/// The window: the model, and what reaches outside it.
pub struct Window {
    /// Everything that decides what is drawn. Only the update changes it.
    pub(crate) model: Model,
    ctx: egui::Context,
    wishes: Sender<Wish>,
    news: Receiver<News>,
    stopper: Stopper,
    log: Arc<TimingLog>,
    worker: Option<JoinHandle<()>>,
    script: Script,
    /// The news that arrived before this frame began.
    arrived: Vec<News>,
    /// When this frame began: the moment of everything that happens in it.
    frame_began: Instant,
    /// When the frame before this one was let go on.
    last_frame: Instant,
}

/// A script that plays, and what it has asked for.
struct Script {
    player: Option<Player>,
    /// What it does to the input of the frames.
    hands: Arc<Mutex<Hands>>,
    /// What it asked for at the beginning of this frame.
    command: Option<Command>,
    /// The pictures it asked for, as the drawing hands them over.
    pictures: (Sender<Picture>, Receiver<Picture>),
}

/// What a script does to the input of the frames.
#[derive(Default)]
struct Hands {
    /// What the script has pressed and the next frame has not read yet.
    pressed: Vec<egui::Event>,
    /// The script asked for `steady`: the pointer of the system is kept out of the window.
    /// It is wherever it happens to be, over another row in each run, and the row below
    /// it is drawn in another colour.
    is_alone: bool,
}

/// Gives what a script pressed to egui before it looks at the input of a frame, as if the
/// system had sent it.
#[derive(Default)]
struct Pressed {
    hands: Arc<Mutex<Hands>>,
    /// The window was told that the pointer of the system has left it.
    has_left: bool,
}

impl egui::Plugin for Pressed {
    fn debug_name(&self) -> &'static str {
        "the keys of a script"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        use egui::Event::{MouseMoved, MouseWheel, PointerButton, PointerGone, PointerMoved};
        let mut hands = self.hands.lock();
        if hands.is_alone {
            let is_of_the_pointer = |event: &egui::Event| {
                matches!(
                    event,
                    PointerMoved(_)
                        | MouseMoved(_)
                        | PointerButton { .. }
                        | MouseWheel { .. }
                        | PointerGone
                )
            };
            input.events.retain(|event| !is_of_the_pointer(event));
            // Where it was before the script said so is forgotten, once.
            if !std::mem::replace(&mut self.has_left, true) {
                input.events.push(PointerGone);
            }
        }
        input.events.append(&mut hands.pressed);
    }
}

/// A picture of the window, and the file it is for.
type Picture = (PathBuf, Arc<egui::ColorImage>);

/// The file of timings that the command line asks for, or one that writes nothing.
fn timing_log(args: &Args, message: &mut Option<String>) -> Arc<TimingLog> {
    let log = match args.timing_log.as_deref().map(TimingLog::create) {
        Some(Ok(log)) => log,
        Some(Err(e)) => {
            *message = Some(format!("the timing log cannot be made: {e}"));
            TimingLog::default()
        }
        None => TimingLog::default(),
    };
    Arc::new(log)
}

/// The script that the command line names, ready to play.
fn script_of(ctx: &egui::Context, args: &Args, message: &mut Option<String>) -> Script {
    let player = args.script.as_ref().and_then(|path| {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string());
        match text.and_then(|text| script::parse(&text)) {
            Ok(steps) => Some(Player::new(steps)),
            Err(why) => {
                let script = format::quoted(path);
                *message = Some(format!("the script {script} cannot be played: {why}"));
                None
            }
        }
    });
    let hands = Arc::new(Mutex::new(Hands::default()));
    if player.is_some() {
        ctx.add_plugin(Pressed {
            hands: Arc::clone(&hands),
            has_left: false,
        });
    }
    Script {
        player,
        hands,
        command: None,
        pictures: channel(),
    }
}

/// The engine's program where no option names it: beside this program, else on the PATH.
fn engine_beside_this_program() -> PathBuf {
    let name = format!("kojast{}", std::env::consts::EXE_SUFFIX);
    // Dropped: why this program's own path is not known. Then the PATH is searched.
    let beside = std::env::current_exe().ok();
    let beside = beside.and_then(|program| Some(program.parent()?.join(&name)));
    beside.filter(|path| path.is_file()).unwrap_or(name.into())
}

impl Window {
    /// Opens the window and starts the thread that talks to the engine. If the command
    /// line names a folder, an engine is found or started for it at once.
    /// `wrong` says what was wrong with the command line, if anything was.
    pub fn new(ctx: &egui::Context, args: Args, wrong: Option<String>) -> Self {
        look::set(ctx);
        let mut message = wrong;
        let log = timing_log(&args, &mut message);
        let script = script_of(ctx, &args, &mut message);
        let (wish, wishes) = channel();
        let (tell, news) = channel();
        let stopper = Stopper::default();
        let (waker, for_child) = (ctx.clone(), stopper.clone());
        let worker = Worker {
            wishes,
            news: tell,
            wake: Box::new(move || waker.request_repaint()),
            connect: move |start: &Start| link::connect(start, &for_child),
            tempo: Default::default(),
            log: Arc::clone(&log),
        };
        let worker = std::thread::Builder::new()
            .name("engine".into())
            .spawn(move || worker.run());
        let worker = match worker {
            Ok(worker) => Some(worker),
            Err(e) => {
                message = Some(format!("a thread could not be started: {e}"));
                None
            }
        };
        let names_root = args.root.is_some();
        let root = args.root.map(|root| root.to_string_lossy().into_owned());
        let program = args.engine.unwrap_or_else(engine_beside_this_program);
        let search = Search::new(program, args.connect, root.unwrap_or_default());
        let starts = names_root && message.is_none();
        let now = Instant::now();
        let mut window = Window {
            model: Model::new(search, message),
            ctx: ctx.clone(),
            wishes: wish,
            news,
            stopper,
            log,
            worker,
            script,
            arrived: Vec::new(),
            frame_began: now,
            last_frame: now,
        };
        if starts {
            window.send(Message::Start);
        }
        window
    }

    /// What happened goes to the update, and what the update asks for is carried out. The
    /// update is told the beginning of the frame: that is when a key or a click was read.
    pub(crate) fn send(&mut self, message: Message) {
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
        use egui::ViewportCommand::{Close, Title};
        match effect {
            // Dropped: the error that the thread has ended. It ends only with the window.
            Effect::Ask(wish) => drop(self.wishes.send(wish)),
            Effect::StopEngine => self.stopper.stop(),
            Effect::Open(path) => self.hand_over(&path, open::open),
            Effect::Reveal(path) => self.hand_over(&path, open::reveal),
            Effect::Copy(text) => self.ctx.copy_text(text),
            Effect::Title(title) => self.ctx.send_viewport_cmd(Title(title)),
            Effect::Close => self.ctx.send_viewport_cmd(Close),
            Effect::Picture(file) => self.take_picture(file),
            Effect::RedrawAfter(wait) if wait.is_zero() => self.ctx.request_repaint(),
            Effect::RedrawAfter(wait) => self.ctx.request_repaint_after(wait),
            Effect::Log(line) => self.log.line(|| line),
        }
    }

    /// Hands a file or a folder to the system, and says so if that cannot be done.
    fn hand_over(&mut self, path: &Path, to: fn(&Path) -> std::io::Result<()>) {
        // Looked at first: the system's own message for a file that is gone says nothing
        // of an index.
        let handed = std::fs::symlink_metadata(path).and_then(|_| to(path));
        if let Err(e) = handed {
            let shown = format::plain(&path.to_string_lossy()).into_owned();
            self.say(format!("Not opened: {shown}: {e}"));
        }
    }

    /// Asks for a picture of what is drawn; it comes with one of the next frames.
    fn take_picture(&self, file: PathBuf) {
        let tell = self.script.pictures.0.clone();
        // Only handed on here: this runs in the middle of the drawing.
        // Dropped: the error that the window is gone.
        let taken = move |image: Arc<egui::ColorImage>| drop(tell.send((file, image)));
        let callback = egui::ScreenshotCallback::new(taken);
        let screenshot = egui::ViewportCommand::Screenshot(callback);
        self.ctx.send_viewport_cmd(screenshot);
    }

    /// Writes the pictures that have come.
    fn write_pictures(&mut self) {
        let come: Vec<Picture> = self.script.pictures.1.try_iter().collect();
        for (file, image) in come {
            let said = match picture::write(&file, &image) {
                Ok(()) => format!("Picture written: {}", file.display()),
                Err(e) => format!("No picture {}: {e}", file.display()),
            };
            self.say(said);
            if let Some(player) = &mut self.script.player {
                player.picture_is_written();
            }
        }
    }

    /// What a script asked for at the beginning of this frame, as a message.
    fn asked_by_the_script(&mut self, command: Command) -> Message {
        match command {
            Command::Clear => Message::TextChanged(String::new()),
            Command::View(true) => Message::ViewChosen(View::Tidy),
            Command::View(false) => Message::ViewChosen(View::All),
            Command::Order(by) => Message::ColumnChosen(by),
            Command::More => Message::MoreWished,
            Command::Index => Message::PanelToggled,
            Command::Quit => Message::Quit,
            Command::Shot(file) => Message::PictureWished(file),
            Command::Steady => {
                self.script.hands.lock().is_alone = true;
                Message::Steady
            }
        }
    }

    /// A frame that only a moving pointer, a wheel or an animation asked for keeps its
    /// distance from the one before; a key, a click and news do not wait.
    fn keep_distance(&mut self, ctx: &egui::Context) {
        self.arrived.extend(self.news.try_iter());
        let presses = |event: &egui::Event| {
            use egui::Event::{
                ModifiersChanged, MouseMoved, MouseWheel, PointerGone, PointerMoved,
            };
            !matches!(
                event,
                PointerMoved(_)
                    | MouseMoved(_)
                    | MouseWheel { .. }
                    | PointerGone
                    | ModifiersChanged(_)
            )
        };
        let is_pressing = !self.arrived.is_empty()
            || self.model.results.waiting.drawn.is_some()
            || ctx.input(|input| input.events.iter().any(presses));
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

    /// The script, if there is one, goes on at the end of a frame, when what it did before
    /// has been through that frame. Its keys and clicks reach the next frame where the
    /// system's own come in ([`Pressed`]).
    fn play(&mut self, ctx: &egui::Context) {
        let Model {
            search,
            results,
            engine,
            ..
        } = &self.model;
        // With an engine it begins when the first list is there: before that the search
        // box may not have the keyboard yet. On the pages without an engine nothing is
        // ever settled, and a script can only wait, take a picture and quit.
        let is_settled = match (&engine.phase, &results.list) {
            (Phase::Asking | Phase::Ended(_), _) => false,
            (_, None) if results.refused.is_none() => return,
            (_, list) => {
                // An answer or a refusal of what is typed now is on the screen.
                let is_answered = list
                    .as_ref()
                    .is_some_and(|list| search.is_answered_by(list))
                    || results.refuses(&search.text);
                is_answered && results.waiting.since.is_none() && results.waiting.drawn.is_none()
            }
        };
        let Some(player) = &mut self.script.player else {
            return;
        };
        let seen = engine.seen.as_ref();
        let is_scanning = seen.is_none_or(|seen| seen.report.trust.state == State::Scanning);
        let hands = &self.script.hands;
        let (command, next) = player.play(is_settled, is_scanning, &mut hands.lock().pressed);
        self.script.command = command;
        match next {
            Next::Frame => ctx.request_repaint(),
            Next::After(wait) => ctx.request_repaint_after(wait),
            Next::News => {}
            Next::Over => self.script.player = None,
        }
    }

    /// Draws the whole window: the two bars, the panel if it is open, the middle, and the
    /// help over them. `copies`: the key for copying was pressed.
    fn draw(&mut self, ui: &mut Ui, copies: bool) {
        let ctx = ui.ctx().clone();
        let bar = |ui: &Ui, margin: i8| {
            egui::Frame::new()
                .fill(ui.visuals().faint_bg_color)
                .inner_margin(egui::Margin::symmetric(12, margin))
        };
        egui::Panel::top("top")
            .frame(bar(ui, 10))
            .show(ui, |ui| top::top(self, ui, copies));
        egui::Panel::bottom("bottom")
            .frame(bar(ui, 5))
            .show(ui, |ui| status_bar::bottom(self, ui));
        if self.model.screen.is_panel_open {
            // The table keeps room for its columns beside the panel.
            let widest = (ui.available_width() - 520.0).clamp(320.0, 640.0);
            egui::Panel::right("index")
                .default_size(400.0)
                .size_range(320.0..=widest)
                .resizable(true)
                .frame(bar(ui, 10))
                .show(ui, |ui| panel::show(self, ui));
        }
        let fill = ui.visuals().panel_fill;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(fill)
                    .inner_margin(egui::Margin::symmetric(4, 0)),
            )
            .show(ui, |ui| pages::show(self, ui));
        if self.model.screen.is_help_open {
            help::help(self, &ctx);
        }
    }
}

impl egui_cpu::App for Window {
    /// One frame. It also runs while nothing of the window is seen, ten times a second at
    /// most and only when something asked for it: nothing is drawn then, and the news is
    /// still taken, so that it does not pile up.
    fn ui(&mut self, ui: &mut Ui, _backend: &mut egui_cpu::Backend) {
        self.frame_began = Instant::now();
        let ctx = ui.ctx().clone();
        self.keep_distance(&ctx);
        self.write_pictures();
        for news in std::mem::take(&mut self.arrived) {
            self.send(Message::News(news));
        }
        let attention = ctx.input(|input| {
            let viewport = input.viewport();
            Attention::of(viewport.visible(), viewport.focused)
        });
        self.send(Message::Attention(attention));
        self.send(Message::FrameBegan);
        if let Some(command) = self.script.command.take() {
            let message = self.asked_by_the_script(command);
            self.send(message);
        }
        let page = ((ui.available_height() - 130.0) / look::ROW)
            .floor()
            .max(1.0) as isize;
        // While a folder is being typed, the arrows and Enter are that field's.
        let has_list = matches!(self.model.engine.phase, Phase::Connecting | Phase::Running);
        let pressed = keys::read(&ctx, has_list, page);
        for message in pressed.messages {
            self.send(message);
        }

        self.draw(ui, pressed.copies);

        if let Some(since) = self.model.results.waiting.since {
            // The line under the search box says how long the engine has not answered.
            let waited = since.elapsed().as_millis() as u64;
            ctx.request_repaint_after(Duration::from_millis(1000 - waited % 1000));
        }
        self.send(Message::FrameDrawn);
        self.play(&ctx);
    }

    fn on_exit(&mut self, _ctx: &egui::Context) {
        // The thread ends when the wishes end, and its engine with it: an engine of the
        // window's own ends by itself when its input ends. One that does not, or does not
        // answer while the thread waits for it, is ended after a while.
        let (wishes, _) = channel();
        drop(std::mem::replace(&mut self.wishes, wishes));
        let Some(worker) = self.worker.take() else {
            return;
        };
        let until = Instant::now() + Duration::from_secs(3);
        while !worker.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.stopper.stop();
        // Dropped: that the thread panicked. The window is closing either way.
        drop(worker.join());
    }
}
