//! The window itself: what it holds between two frames, the news it takes from the thread
//! that talks to the engine, the keys, and the order of its parts. The parts are drawn in
//! the files below `window/`.
//!
//! Nothing here waits for the engine: a frame takes what has arrived and draws it. A frame
//! is drawn when a key or the pointer did something, when news arrived, or when something
//! on the screen is due to change; else the window sleeps.

mod bars;
mod look;
mod middle;
mod open;
mod panel;
mod picture;
mod player;
mod table;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, Modifiers, Ui};
use kojast::View;

use crate::answers::Trust;
use crate::args::{Args, Connect};
use crate::figures::Figures;
use crate::health::{self, Losses};
use crate::link::{self, Engine, Start, Stopper};
use crate::listing::{By, Order};
use crate::pace::{self, Attention};
use crate::process::Usage;
use crate::query;
use crate::script;
use crate::worker::{Asked, Cause, List, News, PROBLEMS_NAMED, Seen, TimingLog, Wish, Worker};
use player::{Command, Next, Player};
use table::{Act, Scroll};

/// How long a note about something just done stays in the bar at the bottom.
const NOTE_STAYS: Duration = Duration::from_millis(2500);

/// How near the end of the loaded rows the view must come for more to be asked for.
const NEAR_THE_END: usize = 40;

/// Where the window is with its engine.
enum Phase {
    /// No folder was named yet.
    Asking,
    /// An engine is being found or started.
    Connecting,
    /// An engine answers.
    Running,
    /// There is none, and this is why.
    Ended(String),
}

/// What the window works out between two answers to `status`.
#[derive(Default)]
struct Health {
    /// The entries and the moment of the status before, for the rate of the scan.
    before: Option<(u64, Instant)>,
    /// Entries a second, while the first scan runs.
    rate: Option<u64>,
    losses: Losses,
    /// How much of one processor the engine and the window used between the last two.
    engine_share: Option<(Duration, Duration)>,
    window_share: Option<(Duration, Duration)>,
}

/// The window.
pub struct Window {
    wishes: Sender<Wish>,
    news: Receiver<News>,
    stopper: Stopper,
    log: Arc<TimingLog>,
    worker: Option<JoinHandle<()>>,

    // What is chosen.
    program: PathBuf,
    connect: Connect,
    root_text: String,
    started: Option<Start>,
    text: String,
    view: View,
    order: Order,

    // What the engine said.
    phase: Phase,
    engine: Option<Engine>,
    list: Option<Box<List>>,
    /// The words of the list's search, to mark them in the names.
    words: Vec<String>,
    refused: Option<(String, String)>,
    no_more: Option<String>,
    unanswered: Option<String>,
    seen: Option<Box<Seen>>,
    /// The newest of what a status and a list said.
    trust: Option<Trust>,
    health: Health,
    figures: Figures,

    // The list on the screen.
    picked: Option<usize>,
    scroll: Scroll,
    /// The list for which more rows were asked for, so that they are asked for once.
    more_wished: Option<u64>,

    // Timing.
    /// The frame that wished for a search whose list is not here yet.
    waiting_since: Option<Instant>,
    /// A list that a key asked for and that this frame draws for the first time: its
    /// number, and the frame that read the key.
    first_drawn: Option<(u64, Instant)>,
    /// The same, one frame later: that frame has been given to the display.
    drawn: Option<(u64, Instant)>,

    is_panel_open: bool,
    is_help_open: bool,
    names_all_problems: bool,
    note: Option<(String, Instant)>,
    /// What was wrong with the command line, or its usage.
    message: Option<String>,
    attention: Attention,
    player: Option<Player>,
    /// What the script asked for at the beginning of this frame.
    command: Option<Command>,
    /// The pictures a script asked for, as the drawing hands them over.
    pictures: (Sender<Picture>, Receiver<Picture>),
    /// The news that arrived before this frame began.
    arrived: Vec<News>,
    /// When the frame before this one began.
    last_frame: Instant,
    /// The script has done something that no frame has read yet. Without a frame the
    /// system's keys wait too, but a script would press the next one on top.
    played_unseen: bool,
}

/// A picture of the window, and the file it is for.
type Picture = (PathBuf, Arc<egui::ColorImage>);

/// The keys of one frame that are the window's and not the search box's.
#[derive(Default)]
struct Keys {
    step: isize,
    to_end: Option<bool>,
    enter: bool,
    reveal: bool,
    escape: bool,
    again: bool,
    index: bool,
    help: bool,
    tidy: bool,
    copy: bool,
    copy_name: bool,
}

impl Window {
    /// Opens the window and starts the thread that talks to the engine. If the command
    /// line names a folder, an engine is found or started for it at once.
    pub fn new(creation: &eframe::CreationContext<'_>, args: Result<Args, String>) -> Self {
        look::set(&creation.egui_ctx);
        let (mut message, args) = match args {
            Ok(args) => (None, args),
            Err(why) => (Some(why), Args::default()),
        };
        let log = match args.timing_log.as_deref().map(TimingLog::create) {
            Some(Ok(log)) => log,
            Some(Err(e)) => {
                message = Some(format!("the timing log cannot be made: {e}"));
                TimingLog::default()
            }
            None => TimingLog::default(),
        };
        let log = Arc::new(log);
        let player = args.script.as_ref().and_then(|path| {
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string());
            match text.and_then(|text| script::parse(&text)) {
                Ok(steps) => Some(Player::new(steps)),
                Err(why) => {
                    message = Some(format!("the script {path:?} cannot be played: {why}"));
                    None
                }
            }
        });
        let (wish, wishes) = channel();
        let (tell, news) = channel();
        let stopper = Stopper::default();
        let (ctx, for_child) = (creation.egui_ctx.clone(), stopper.clone());
        let worker = Worker {
            wishes,
            news: tell,
            wake: Box::new(move || ctx.request_repaint()),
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
        let root_text = match &args.root {
            Some(root) => root.to_string_lossy().into_owned(),
            None => String::new(),
        };
        let mut window = Window {
            wishes: wish,
            news,
            stopper,
            log,
            worker,
            program: args.engine.unwrap_or_else(engine_beside_this_program),
            connect: args.connect,
            root_text,
            started: None,
            text: String::new(),
            view: View::All,
            order: Order::USUAL,
            phase: Phase::Asking,
            engine: None,
            list: None,
            words: Vec::new(),
            refused: None,
            no_more: None,
            unanswered: None,
            seen: None,
            trust: None,
            health: Health::default(),
            figures: Figures::default(),
            picked: None,
            scroll: Scroll::default(),
            more_wished: None,
            waiting_since: None,
            first_drawn: None,
            drawn: None,
            is_panel_open: false,
            is_help_open: false,
            names_all_problems: false,
            note: None,
            message,
            attention: Attention::Focused,
            player,
            command: None,
            pictures: channel(),
            arrived: Vec::new(),
            last_frame: Instant::now(),
            played_unseen: false,
        };
        if args.root.is_some() && window.message.is_none() {
            window.start();
        }
        window
    }

    fn wish(&self, wish: Wish) {
        // Dropped: the error that the thread has ended. It ends only with the window.
        drop(self.wishes.send(wish));
    }

    /// Finds or starts the engine for the folder in the root field, and asks it for the
    /// list of what is in the search box.
    fn start(&mut self) {
        let root = self.root_text.trim();
        if root.is_empty() {
            return;
        }
        let start = Start {
            root: PathBuf::from(root),
            program: self.program.clone(),
            connect: self.connect,
        };
        // An engine of our own that does not answer is ended here, since the thread may
        // be waiting for it.
        self.stopper.stop();
        self.phase = Phase::Connecting;
        (self.engine, self.seen, self.trust) = (None, None, None);
        (self.list, self.refused, self.unanswered) = (None, None, None);
        self.health = Health::default();
        self.started = Some(start.clone());
        self.wish(Wish::Start(start));
        self.search(Instant::now());
    }

    /// Wishes for the list of what is typed and chosen now. `at` is the beginning of the
    /// frame that read the key.
    fn search(&mut self, at: Instant) {
        self.waiting_since = Some(at);
        self.wish(Wish::Search(Asked {
            text: self.text.clone(),
            view: self.view,
            order: self.order,
            at,
        }));
    }

    /// Whether the list on the screen answers what is typed and chosen now.
    fn is_current(&self, list: &List) -> bool {
        let asked = &list.asked;
        (asked.text.as_str(), asked.view, asked.order)
            == (self.text.as_str(), self.view, self.order)
    }

    /// Asks for a picture of what is drawn; it comes with one of the next frames.
    fn take_picture(&self, ctx: &egui::Context, file: PathBuf) {
        let tell = self.pictures.0.clone();
        // Only handed on here: this runs in the middle of the drawing.
        // Dropped: the error that the window is gone.
        let taken = move |image: Arc<egui::ColorImage>| drop(tell.send((file, image)));
        let callback = egui::ScreenshotCallback::new(taken);
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
    }

    /// Writes the pictures that have come.
    fn write_pictures(&mut self) {
        for (file, image) in self.pictures.1.try_iter() {
            let said = match picture::write(&file, &image) {
                Ok(()) => format!("Picture written: {}", file.display()),
                Err(e) => format!("No picture {}: {e}", file.display()),
            };
            self.note = Some((said, Instant::now()));
            if let Some(player) = &mut self.player {
                player.picture_is_written();
            }
        }
    }

    fn take_news(&mut self, ctx: &egui::Context) {
        let arrived = std::mem::take(&mut self.arrived);
        for news in arrived {
            match news {
                News::Engine(engine) => {
                    let title = format!("Kojast: {}", engine.root.display());
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
                    (self.engine, self.phase) = (Some(engine), Phase::Running);
                }
                News::Status(seen) => self.take_status(seen),
                News::List(list) => self.take_list(list),
                News::Refused { text, why } => {
                    (self.list, self.picked, self.waiting_since) = (None, None, None);
                    self.refused = Some((text, why));
                }
                News::NoMore(why) => self.no_more = Some(why),
                News::Unanswered(why) => {
                    (self.unanswered, self.waiting_since) = (Some(why), None);
                }
                News::Ended(why) => {
                    (self.phase, self.waiting_since) = (Phase::Ended(why), None);
                    self.engine = None;
                }
            }
        }
    }

    fn take_status(&mut self, seen: Box<Seen>) {
        let report = &seen.report;
        if let Some(before) = self.health.before {
            self.health.rate = health::rate(before, (report.entries, seen.at));
        }
        self.health.before = Some((report.entries, seen.at));
        self.health
            .losses
            .saw(report.lost, &report.trust.state, seen.at);
        if let Some(before) = &self.seen {
            let between = seen.at.saturating_duration_since(before.at);
            let share = |now: Option<Usage>, then: Option<Usage>| {
                Some((now?.busy.checked_sub(then?.busy)?, between))
            };
            self.health.engine_share = share(seen.engine, before.engine);
            self.health.window_share = share(seen.window, before.window);
        }
        self.trust = Some(report.trust.clone());
        self.unanswered = None;
        self.seen = Some(seen);
    }

    fn take_list(&mut self, list: Box<List>) {
        // The row that was picked stays picked if the new list still has it, unless a key
        // asked for the list: then it is a new list, read from its top.
        let path = self
            .picked
            .and_then(|at| self.list.as_ref()?.listing.row(at));
        let path = path.map(|row| row.path.clone());
        match list.cause {
            Cause::Key => {
                (self.picked, self.scroll.to_top) = (None, true);
                (self.no_more, self.more_wished) = (None, None);
                self.figures.add(list.timing);
                self.first_drawn = Some((list.serial, list.asked.at));
            }
            Cause::More | Cause::Again | Cause::Renewed => {
                self.picked = path.and_then(|path| list.listing.place_of(&path));
            }
        }
        if self.is_current(&list) {
            self.waiting_since = None;
        }
        self.words = query::words(&list.asked.text);
        self.trust = Some(list.trust.clone());
        (self.refused, self.unanswered) = (None, None);
        self.list = Some(list);
    }

    /// Tells the thread how much of the window is seen, when that changes.
    fn look_at_attention(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| {
            let viewport = input.viewport();
            Attention::of(viewport.visible(), viewport.focused)
        });
        if now != self.attention {
            self.attention = now;
            self.wish(Wish::Attention(now));
        }
    }

    /// Takes the window's keys out of the input before the search box sees them: else the
    /// arrows would move its cursor, and Enter would do nothing.
    fn keys(&self, ctx: &egui::Context, page: isize) -> Keys {
        // While a folder is being typed, the arrows and Enter are that field's.
        let has_list = matches!(self.phase, Phase::Connecting | Phase::Running);
        ctx.input_mut(|input| {
            let mut pressed = |modifiers, key| input.consume_key(modifiers, key);
            let mut keys = Keys {
                index: pressed(Modifiers::COMMAND, Key::I),
                tidy: pressed(Modifiers::COMMAND, Key::T),
                again: pressed(Modifiers::NONE, Key::F5),
                help: pressed(Modifiers::NONE, Key::F1),
                escape: pressed(Modifiers::NONE, Key::Escape),
                ..Keys::default()
            };
            if !has_list {
                return keys;
            }
            keys.reveal = pressed(Modifiers::COMMAND, Key::Enter);
            keys.enter = pressed(Modifiers::NONE, Key::Enter);
            if pressed(Modifiers::COMMAND, Key::Home) {
                keys.to_end = Some(false);
            }
            if pressed(Modifiers::COMMAND, Key::End) {
                keys.to_end = Some(true);
            }
            let mut count = |key| input.count_and_consume_key(Modifiers::NONE, key) as isize;
            keys.step = count(Key::ArrowDown) - count(Key::ArrowUp)
                + page * (count(Key::PageDown) - count(Key::PageUp));
            // The system's key for copying arrives as this event, with or without Shift.
            let is_copy = |event: &egui::Event| matches!(event, egui::Event::Copy);
            let copies = input.events.iter().any(is_copy);
            (keys.copy, keys.copy_name) = (
                copies && !input.modifiers.shift,
                copies && input.modifiers.shift,
            );
            keys
        })
    }

    /// Moves the picked row by the keys.
    fn move_by(&mut self, keys: &Keys) {
        let Some(last) = self
            .list
            .as_ref()
            .and_then(|list| list.listing.len().checked_sub(1))
        else {
            return;
        };
        let to = match (keys.to_end, keys.step, self.picked) {
            (Some(to_end), _, _) => Some(if to_end { last } else { 0 }),
            (None, 0, _) => None,
            (None, _, None) => Some(0),
            (None, step, Some(at)) => Some(at.saturating_add_signed(step).min(last)),
        };
        if to.is_some() {
            (self.picked, self.scroll.bring) = (to, to);
        }
    }

    /// Does something with the row shown at `at`.
    fn act(&mut self, ctx: &egui::Context, at: usize, act: Act) {
        let Some(list) = &self.list else { return };
        let Some(row) = list.listing.row(at) else {
            return;
        };
        let path = list.root.join(&row.path);
        let shown =
            |path: &std::path::Path| crate::format::plain(&path.to_string_lossy()).into_owned();
        let said = match act {
            Act::Open | Act::Reveal => {
                // Looked at first: the system's own message for a file that is gone says
                // nothing of an index.
                let handed = match std::fs::symlink_metadata(&path) {
                    Ok(_) if act == Act::Reveal => open::reveal(&path),
                    Ok(_) => open::open(&path),
                    Err(e) => Err(e),
                };
                match handed {
                    Ok(()) => return,
                    Err(e) => format!("Not opened: {}: {e}", shown(&path)),
                }
            }
            Act::CopyPath => {
                ctx.copy_text(path.to_string_lossy().into_owned());
                format!("Copied {}", shown(&path))
            }
            Act::CopyName => {
                let name = row.path.file_name().unwrap_or_default().to_string_lossy();
                ctx.copy_text(name.clone().into_owned());
                format!("Copied {}", crate::format::plain(&name))
            }
            Act::CopyFolder => {
                let folder = path.parent().unwrap_or(&path);
                ctx.copy_text(folder.to_string_lossy().into_owned());
                format!("Copied {}", shown(folder))
            }
        };
        self.note = Some((said, Instant::now()));
        ctx.request_repaint_after(NOTE_STAYS + Duration::from_millis(50));
    }

    /// Chooses a column, as a click on its title does.
    fn choose(&mut self, by: By) {
        // What the rows are in counts, not what was chosen before and could not be given.
        let now = self.list.as_ref().map_or(self.order, |list| list.order);
        self.order = now.chosen(by);
    }

    /// Opens or closes the panel about the index. While it is open the status names more
    /// of the problems.
    fn toggle_panel(&mut self) {
        self.is_panel_open = !self.is_panel_open;
        self.names_all_problems = false;
        let most = if self.is_panel_open {
            PROBLEMS_NAMED
        } else {
            1
        };
        self.wish(Wish::Problems(most));
    }

    /// Asks for more rows when the end of what is loaded has come into view.
    fn ask_for_more(&mut self, last_in_view: Option<usize>) {
        let Some(list) = &self.list else { return };
        let held = list.listing.len();
        let is_near = last_in_view.is_some_and(|last| last + NEAR_THE_END >= held);
        let can = query::more_rows(held, list.limit, list.total as usize).is_some();
        if is_near
            && can
            && !list.too_many
            && self.no_more.is_none()
            && self.more_wished != Some(list.serial)
        {
            self.more_wished = Some(list.serial);
            self.wish(Wish::More);
        }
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

impl eframe::App for Window {
    /// The script, if there is one, presses its keys before the frame looks at any.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // A frame that only a moving pointer, a wheel or an animation asked for keeps
        // its distance from the one before; a key, a click and news do not wait.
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
            || self.drawn.is_some()
            || raw_input.events.iter().any(presses);
        if let Some(wait) = pace::frame_waits(self.last_frame.elapsed(), is_pressing) {
            // News ends the wait, since it is pressing.
            match self.news.recv_timeout(wait) {
                Ok(news) => self.arrived.push(news),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => std::thread::sleep(wait),
            }
        }
        self.last_frame = Instant::now();
        self.write_pictures();
        if self.player.is_none() || self.played_unseen {
            // What the script did last has not been through a frame yet.
            return;
        }
        // With an engine it begins when the first list is there: before that the search
        // box may not have the keyboard yet. On the pages without an engine nothing is
        // ever settled, and a script can only wait, take a picture and quit.
        let is_settled = match (&self.phase, &self.list) {
            (Phase::Asking | Phase::Ended(_), _) => false,
            (_, None) => return,
            (_, Some(list)) => {
                self.is_current(list) && self.waiting_since.is_none() && self.first_drawn.is_none()
            }
        };
        let Some(player) = &mut self.player else {
            return;
        };
        let keys_before = raw_input.events.len();
        let (command, next) = player.play(is_settled, &mut raw_input.events);
        self.played_unseen =
            command.is_some() || next == Next::Frame || raw_input.events.len() > keys_before;
        self.command = command;
        match next {
            Next::Frame => ctx.request_repaint(),
            Next::After(wait) => ctx.request_repaint_after(wait),
            Next::News => {}
            Next::Over => self.player = None,
        }
    }

    /// Runs before every frame, and in place of one while nothing of the window is seen:
    /// then nothing is drawn, and the news is still taken, so that it does not pile up.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.arrived.extend(self.news.try_iter());
        self.take_news(ctx);
        self.look_at_attention(ctx);
        // A script plays whether or not the window is seen. Its keys are read by a frame,
        // and the time to the screen is taken by one, so while nothing of the window is
        // seen those frames are asked for by name; nothing else is drawn then.
        let needs_a_frame =
            self.played_unseen || self.first_drawn.is_some() || self.drawn.is_some();
        if self.player.is_some() && self.attention == Attention::Hidden && needs_a_frame {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        self.played_unseen = false;
        let ctx = ui.ctx().clone();
        // The frame before this one drew a list for the first time, and has been given
        // to the display since: that is when its rows were on the screen.
        if let Some((serial, key_at)) = self.drawn.take() {
            let took = now.saturating_duration_since(key_at);
            self.figures.shown_after(took);
            self.log
                .line(|| format!("shown\t{serial}\t{}", took.as_micros()));
        }

        let before = (self.text.clone(), self.view, self.order);
        let page = ((ui.available_height() - 130.0) / look::ROW)
            .floor()
            .max(1.0) as isize;
        let keys = self.keys(&ctx, page);
        self.move_by(&keys);
        if keys.help {
            self.is_help_open = !self.is_help_open;
        }
        if keys.index {
            self.toggle_panel();
        }
        if keys.tidy {
            self.view = if self.view == View::Tidy {
                View::All
            } else {
                View::Tidy
            };
        }
        match self.command.take() {
            Some(Command::Clear) => self.text.clear(),
            Some(Command::View(true)) => self.view = View::Tidy,
            Some(Command::View(false)) => self.view = View::All,
            Some(Command::Order(by)) => self.choose(by),
            Some(Command::More) => self.wish(Wish::More),
            Some(Command::Index) => self.toggle_panel(),
            Some(Command::Quit) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Some(Command::Shot(file)) => self.take_picture(&ctx, file),
            None => {}
        }
        if keys.escape {
            if self.is_help_open {
                self.is_help_open = false;
            } else if !self.text.is_empty() {
                self.text.clear();
            } else if self.is_panel_open {
                self.toggle_panel();
            }
        }
        if keys.again {
            self.wish(Wish::Again);
        }
        if let Some(at) = self.picked {
            let act = match (keys.reveal, keys.enter, keys.copy_name) {
                (true, _, _) => Some(Act::Reveal),
                (_, true, _) => Some(Act::Open),
                (_, _, true) => Some(Act::CopyName),
                _ => None,
            };
            if let Some(act) = act {
                self.act(&ctx, at, act);
            }
        }

        let bar = |ui: &Ui, margin: i8| {
            egui::Frame::new()
                .fill(ui.visuals().faint_bg_color)
                .inner_margin(egui::Margin::symmetric(12, margin))
        };
        egui::Panel::top("top")
            .frame(bar(ui, 10))
            .show(ui, |ui| bars::top(self, ui, keys.copy));
        egui::Panel::bottom("bottom")
            .frame(bar(ui, 5))
            .show(ui, |ui| bars::bottom(self, ui));
        if self.is_panel_open {
            egui::Panel::right("index")
                .default_size(400.0)
                .size_range(320.0..=640.0)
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
            .show(ui, |ui| middle::show(self, ui));
        if self.is_help_open {
            bars::help(self, &ctx);
        }

        if before != (self.text.clone(), self.view, self.order) && self.started.is_some() {
            self.search(now);
        }
        if let Some(since) = self.waiting_since {
            // The line under the search box says how long the engine has not answered.
            let waited = since.elapsed().as_millis() as u64;
            ctx.request_repaint_after(Duration::from_millis(1000 - waited % 1000));
        }
        if let Some(first) = self.first_drawn.take() {
            self.drawn = Some(first);
            ctx.request_repaint();
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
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
