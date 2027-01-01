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

use egui::mutex::Mutex;
use egui::{Key, Modifiers, Ui};
use kojast::View;

use crate::args::{Args, Connect};
use crate::engine::answers::Refusal;
use crate::engine::link::{self, Engine, Start, Stopper};
use crate::engine::{Asked, Cause, List, News, PROBLEMS_NAMED, Seen, TimingLog, Wish, Worker};
use crate::figures::Figures;
use crate::format::Steady;
use crate::health::{self, Losses};
use crate::listing::{By, Order};
use crate::pace::{self, Attention};
use crate::process::Usage;
use crate::query;
use crate::script;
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
    /// The text of the search that the engine refused last, and its refusal. The list of
    /// the text before it stays on the screen.
    refused: Option<(String, Refusal)>,
    no_more: Option<String>,
    unanswered: Option<String>,
    seen: Option<Box<Seen>>,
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

    /// The name's share of the width that name and folder have together.
    name_share: f32,
    /// Whether a script asked for what differs from run to run to be drawn as a fixed word.
    steady: Steady,
    /// The engine ended while rows of it were shown.
    lost_rows: bool,
    is_panel_open: bool,
    is_help_open: bool,
    names_all_problems: bool,
    note: Option<(String, Instant)>,
    /// What was wrong with the command line, or its usage.
    message: Option<String>,
    attention: Attention,
    player: Option<Player>,
    /// What the script does to the input of the frames.
    hands: Arc<Mutex<Hands>>,
    /// What the script asked for at the beginning of this frame.
    command: Option<Command>,
    /// The pictures a script asked for, as the drawing hands them over.
    pictures: (Sender<Picture>, Receiver<Picture>),
    /// The news that arrived before this frame began.
    arrived: Vec<News>,
    /// When the frame before this one began.
    last_frame: Instant,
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
    /// `wrong` says what was wrong with the command line, if anything was.
    pub fn new(ctx: &egui::Context, args: Args, wrong: Option<String>) -> Self {
        look::set(ctx);
        let mut message = wrong;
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
                    message = Some(format!(
                        "the script {} cannot be played: {why}",
                        crate::format::quoted(path)
                    ));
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
        let (wish, wishes) = channel();
        let (tell, news) = channel();
        let stopper = Stopper::default();
        let (ctx, for_child) = (ctx.clone(), stopper.clone());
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
            health: Health::default(),
            figures: Figures::default(),
            picked: None,
            scroll: Scroll::default(),
            more_wished: None,
            waiting_since: None,
            first_drawn: None,
            drawn: None,
            name_share: 0.5,
            steady: Steady::default(),
            lost_rows: false,
            is_panel_open: false,
            is_help_open: false,
            names_all_problems: false,
            note: None,
            message,
            attention: Attention::Focused,
            player,
            hands,
            command: None,
            pictures: channel(),
            arrived: Vec::new(),
            last_frame: Instant::now(),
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
        (self.engine, self.seen) = (None, None);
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

    /// Whether the engine has refused the text that is in the search box now.
    fn refuses_what_is_typed(&self) -> bool {
        let refused = self.refused.as_ref();
        refused.is_some_and(|(text, _)| *text == self.text)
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
                News::Refused { text, refusal } => {
                    // The rows of the earlier text stay, and the row that is picked: only
                    // an answer takes their place.
                    self.waiting_since = None;
                    self.refused = Some((text, refusal));
                }
                News::NoMore(why) => self.no_more = Some(why),
                News::Unanswered(why) => {
                    (self.unanswered, self.waiting_since) = (Some(why), None);
                }
                News::Ended(why) => {
                    (self.phase, self.waiting_since) = (Phase::Ended(why), None);
                    self.lost_rows = self.list.is_some();
                    // What a dead engine said is shown nowhere: neither rows nor a state.
                    (self.engine, self.list, self.picked, self.seen) = (None, None, None, None);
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
        // A menu that is open closes on Escape, and keeps the key.
        let has_menu = ctx.any_popup_open();
        ctx.input_mut(|input| {
            let mut pressed = |modifiers, key| input.consume_key(modifiers, key);
            let mut keys = Keys {
                index: pressed(Modifiers::COMMAND, Key::I),
                tidy: pressed(Modifiers::COMMAND, Key::T),
                again: pressed(Modifiers::NONE, Key::F5),
                help: pressed(Modifiers::NONE, Key::F1),
                escape: !has_menu && pressed(Modifiers::NONE, Key::Escape),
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
        if is_near && can && self.no_more.is_none() && self.more_wished != Some(list.serial) {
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

impl Window {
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
            || self.drawn.is_some()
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
        // With an engine it begins when the first list is there: before that the search
        // box may not have the keyboard yet. On the pages without an engine nothing is
        // ever settled, and a script can only wait, take a picture and quit.
        let is_settled = match (&self.phase, &self.list) {
            (Phase::Asking | Phase::Ended(_), _) => false,
            (_, None) if self.refused.is_none() => return,
            (_, list) => {
                // An answer or a refusal of what is typed now is on the screen.
                let is_answered = list.as_ref().is_some_and(|list| self.is_current(list))
                    || self.refuses_what_is_typed();
                is_answered && self.waiting_since.is_none() && self.drawn.is_none()
            }
        };
        let Some(player) = &mut self.player else {
            return;
        };
        let is_scanning = self
            .seen
            .as_ref()
            .is_none_or(|seen| seen.report.trust.state == crate::engine::answers::State::Scanning);
        let (command, next) = player.play(is_settled, is_scanning, &mut self.hands.lock().pressed);
        self.command = command;
        match next {
            Next::Frame => ctx.request_repaint(),
            Next::After(wait) => ctx.request_repaint_after(wait),
            Next::News => {}
            Next::Over => self.player = None,
        }
    }
}

impl egui_cpu::App for Window {
    /// One frame. It also runs while nothing of the window is seen, ten times a second at
    /// most and only when something asked for it: nothing is drawn then, and the news is
    /// still taken, so that it does not pile up.
    fn ui(&mut self, ui: &mut Ui, _backend: &mut egui_cpu::Backend) {
        let now = Instant::now();
        let ctx = ui.ctx().clone();
        self.keep_distance(&ctx);
        self.write_pictures();
        self.take_news(&ctx);
        self.look_at_attention(&ctx);
        // The frame before this one drew a list for the first time, and has been given
        // to the system since: that is when its rows were on the screen.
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
            Some(Command::Steady) => {
                self.steady = Steady(true);
                self.hands.lock().is_alone = true;
            }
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

        self.draw(ui, keys.copy);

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

impl Window {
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
            .show(ui, |ui| bars::top(self, ui, copies));
        egui::Panel::bottom("bottom")
            .frame(bar(ui, 5))
            .show(ui, |ui| bars::bottom(self, ui));
        if self.is_panel_open {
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
            .show(ui, |ui| middle::show(self, ui));
        if self.is_help_open {
            bars::help(self, &ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::link::Whose;
    use crate::engine::tests::{list_of, seen_of};
    use crate::format;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A window that no system shows: what it holds, its thread, and no folder.
    fn window() -> (egui::Context, Window) {
        let ctx = egui::Context::default();
        let window = Window::new(&ctx, Args::default(), None);
        (ctx, window)
    }

    /// Every text that a frame of the window draws, on a screen high enough for all of the
    /// panel.
    fn drawn(ctx: &egui::Context, window: &mut Window) -> String {
        fn texts_of(shape: &egui::Shape) -> Vec<String> {
            match shape {
                egui::Shape::Text(text) => vec![text.galley.text().to_string()],
                egui::Shape::Vec(shapes) => shapes.iter().flat_map(texts_of).collect(),
                _ => Vec::new(),
            }
        }
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1180.0, 3000.0));
        let mut texts = Vec::new();
        // Twice: what is laid out from the right has its room only in the second frame.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| window.draw(ui, false));
            // The fonts' texture, which a test gives to no display.
            output.textures_delta.clear();
            let shapes = output.shapes.iter();
            texts = shapes.flat_map(|shape| texts_of(&shape.shape)).collect();
        }
        texts.join("\n")
    }

    /// The step `steady` of a script: what a run measures and what names the machine is one
    /// word, in the bars, the list and the panel, and the rest is drawn as it is.
    #[test]
    fn steady_draws_a_fixed_word_for_what_changes() -> TestResult {
        let (ctx, mut window) = window();
        let usage = Usage {
            private: 31 << 20,
            resident: 47 << 20,
            peak_private: Some(59 << 20),
            peak_resident: None,
            busy: Duration::from_millis(1234),
        };
        let took = [5311, 6421, 7531, 8641].map(Duration::from_millis);
        window.phase = Phase::Running;
        window.engine = Some(Engine {
            root: "made-up-root".into(),
            whose: Whose::Own {
                program: "made-up-program".into(),
                process: 424_242,
            },
            note: None,
            version: None,
            protocol: None,
        });
        let mut list = list_of("", 3, 3)?;
        (list.timing.waited, list.timing.read, list.timing.round_trip) =
            (took[0], took[1], took[2]);
        window.arrived.push(News::Status(seen_of(usage)?));
        window.arrived.push(News::List(list));
        window.take_news(&ctx);
        window.figures.shown_after(took[3]);
        (window.is_panel_open, window.picked) = (true, Some(0));
        // A note stays for a time, so whether a picture has it differs from run to run.
        let note = Some(("a made-up note".to_string(), Instant::now()));

        let mut changing: Vec<String> = took.into_iter().map(format::span).collect();
        changing.extend([usage.private, usage.resident, 59 << 20].map(format::size));
        changing.extend(["made-up-root", "made-up-program", "424242"].map(String::from));
        let local = format::when(1000, &format::local());
        let utc = format::when(1000, &chrono::Utc);

        // The path of the picked row, with the root as the list names it.
        let whole = std::path::Path::new("made up").join("f00000");
        changing.push(whole.to_string_lossy().into_owned());

        let as_it_is = drawn(&ctx, &mut window);
        window.note = note.clone();
        assert!(drawn(&ctx, &mut window).contains("a made-up note"));
        for figure in changing.iter().chain([&local]) {
            assert!(
                as_it_is.contains(figure),
                "{figure} is not drawn:\n{as_it_is}"
            );
        }
        assert!(!as_it_is.contains(Steady::WORD), "{as_it_is}");

        window.steady = Steady(true);
        assert!(!drawn(&ctx, &mut window).contains("a made-up note"));
        window.note = None;
        let steady = drawn(&ctx, &mut window);
        for figure in &changing {
            assert!(
                !steady.contains(figure),
                "{figure} is still drawn:\n{steady}"
            );
        }
        assert!(steady.contains(&utc), "{steady}");
        // What does not change is drawn as before: a name, a count, the engine's state.
        for text in ["f00000", "3 entries", "9 entries", "Live"] {
            assert!(
                as_it_is.contains(text) && steady.contains(text),
                "{text}:\n{steady}"
            );
        }
        // The path of the picked row is the fixed word and what is below the root.
        let picked = std::path::Path::new(Steady::WORD).join("f00000");
        assert!(steady.contains(&*picked.to_string_lossy()), "{steady}");
        Ok(())
    }

    /// The pointer is over another row in each run, and that row is drawn in another colour:
    /// a steady script sees only the pointer it moves itself.
    #[test]
    fn a_steady_script_keeps_the_pointer_of_the_system_out() {
        let ctx = egui::Context::default();
        let hands = Arc::new(Mutex::new(Hands::default()));
        ctx.add_plugin(Pressed {
            hands: Arc::clone(&hands),
            has_left: false,
        });
        let frame = |of_the_system: egui::Pos2| {
            let input = egui::RawInput {
                events: vec![egui::Event::PointerMoved(of_the_system)],
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_ui(input, |_| {});
            output.textures_delta.clear();
            ctx.input(|input| input.pointer.latest_pos())
        };
        let (here, there) = (egui::pos2(30.0, 40.0), egui::pos2(50.0, 60.0));
        assert_eq!(frame(here), Some(here));

        // Where it was is forgotten, and where it goes is not told.
        hands.lock().is_alone = true;
        assert_eq!(frame(there), None);
        assert_eq!(frame(here), None);

        // The script's own pointer is the only one.
        let of_the_script = egui::pos2(7.0, 8.0);
        let moved = egui::Event::PointerMoved(of_the_script);
        hands.lock().pressed.push(moved);
        assert_eq!(frame(there), Some(of_the_script));
        assert_eq!(frame(here), Some(of_the_script));
    }

    /// Tomorrow's engine refuses `c:\co` and `ext:` on the way to a good question: the list
    /// must not flicker away at each key.
    #[test]
    fn a_refused_search_keeps_the_last_list_and_names_it_as_the_earlier_texts() -> TestResult {
        let (ctx, mut window) = window();
        window.text = "rep".into();
        window.arrived.push(News::List(list_of("rep", 3, 3)?));
        window.take_news(&ctx);
        window.picked = Some(1);

        window.text = "rep:".into();
        let refusal = Refusal {
            why: "a word with a colon is not built".into(),
            code: None,
        };
        let refused = News::Refused {
            text: "rep:".into(),
            refusal: refusal.clone(),
        };
        window.arrived.push(refused);
        window.take_news(&ctx);
        let list = window.list.as_deref().ok_or("the list is gone")?;
        assert_eq!((list.asked.text.as_str(), list.listing.len()), ("rep", 3));
        assert_eq!(window.picked, Some(1));
        assert_eq!(window.refused, Some(("rep:".to_string(), refusal)));
        assert_eq!(
            bars::list_line(&window, list),
            "Rows of the earlier text \"rep\" \u{b7} 3 names match \u{b7} by path"
        );
        assert!(window.refuses_what_is_typed());

        // Only an answer takes their place, and with it the refusal is gone.
        window.arrived.push(News::List(list_of("rep:", 1, 1)?));
        window.take_news(&ctx);
        let list = window.list.as_deref().ok_or("no list")?;
        assert_eq!((list.asked.text.as_str(), list.listing.len()), ("rep:", 1));
        assert_eq!(window.refused, None);
        assert_eq!(
            bars::list_line(&window, list),
            "1 name matches \u{b7} by path"
        );
        Ok(())
    }
}
