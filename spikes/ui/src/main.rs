//! Throwaway try-out window for the week-one skeleton. Not product code, and exempt
//! from the lint rules like everything under `spikes/`.
//!
//! A native window, drawn by egui. It starts `kojast watch --root DIR` as a child and
//! asks it over the same lines a script would send, so every search is answered by the
//! engine itself. The engine sends every match and knows one order, so this program
//! keeps the last answer to scroll and sort it, and shows only the rows in view.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;
mod top;
mod worker;

use std::path::{MAIN_SEPARATOR, Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, FontId, Key, Label, Layout, Modifiers, RichText, Sense, Stroke, Ui};
use egui_extras::{Column, TableBuilder};

use engine::{Kind, Problem, Row, Status};
use top::By;
use worker::{Ask, Listing, Log, News, Worker};

const ROW: f32 = 22.0;

const USAGE: &str = "usage: kojast-ui [--root DIR] [--engine FILE]

Starts `kojast watch` on DIR (default: the current folder) and shows a window on it.
--engine   the kojast program; default: the one beside this program";

fn main() -> eframe::Result {
    let args = Args::read();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Kojast")
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([560.0, 320.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native("Kojast", options, Box::new(move |cc| Ok(Box::new(Window::new(cc, args)))))
}

struct Args {
    root: PathBuf,
    engine: PathBuf,
}

impl Args {
    fn read() -> Result<Args, String> {
        let mut args = Args {
            root: PathBuf::from("."),
            engine: beside_this_program(),
        };
        let mut given = std::env::args_os().skip(1);
        while let Some(arg) = given.next() {
            let mut value = |name: &str| given.next().ok_or(format!("{name} needs a value\n{USAGE}"));
            match arg.to_str() {
                Some("--root") => args.root = value("--root")?.into(),
                Some("--engine") => args.engine = value("--engine")?.into(),
                _ => return Err(format!("unknown argument {arg:?}\n{USAGE}")),
            }
        }
        Ok(args)
    }
}

fn beside_this_program() -> PathBuf {
    let name = format!("kojast{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join(&name)));
    beside.filter(|path| path.is_file()).unwrap_or(name.into())
}

#[derive(Clone, Copy)]
enum Act {
    Open,
    Reveal,
    CopyPath,
    CopyName,
}

struct Window {
    /// Gone when the engine has stopped.
    asks: Option<Sender<Ask>>,
    news: Receiver<News>,
    frames: Arc<AtomicU64>,
    root: PathBuf,
    text: String,
    by: By,
    descending: bool,
    listing: Option<Listing>,
    state: Option<Status>,
    stopped: Option<String>,
    picked: Option<usize>,
    /// A row to bring into view, and whether to go back to the top, at the next frame.
    bring: Option<usize>,
    to_top: bool,
    details: bool,
    note: Option<(String, Instant)>,
    log: Arc<Log>,
    /// The list that has arrived and is drawn for the first time in this frame.
    fresh: Option<u64>,
}

impl Window {
    fn new(cc: &eframe::CreationContext<'_>, args: Result<Args, String>) -> Window {
        look(&cc.egui_ctx);
        let (ask, asks) = channel();
        let (tell, news) = channel();
        let frames = Arc::new(AtomicU64::new(0));
        let mut window = Window {
            asks: Some(ask),
            news,
            frames: Arc::clone(&frames),
            root: PathBuf::new(),
            text: String::new(),
            by: By::Name,
            descending: false,
            listing: None,
            state: None,
            stopped: None,
            picked: None,
            bring: None,
            to_top: false,
            details: false,
            note: None,
            log: Arc::new(Log::open()),
            fresh: None,
        };
        match args {
            Ok(args) => {
                let ctx = cc.egui_ctx.clone();
                let worker = Worker {
                    engine: args.engine,
                    root: args.root,
                    asks,
                    news: tell,
                    frames,
                    wake: Box::new(move || ctx.request_repaint()),
                    log: Arc::clone(&window.log),
                };
                std::thread::spawn(move || worker.run());
            }
            Err(message) => (window.stopped, window.asks) = (Some(message), None),
        }
        window
    }

    fn ask(&mut self, ask: Ask) {
        if let Some(asks) = &self.asks {
            // If the worker has gone, it has said why, and that arrives as news.
            drop(asks.send(ask));
        }
    }

    fn take_news(&mut self, ctx: &egui::Context) {
        for news in self.news.try_iter() {
            match news {
                News::Root(root) => {
                    let title = format!("Kojast: {}", root.display());
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
                    self.root = root;
                }
                News::Listing(listing) => {
                    if !listing.quiet {
                        (self.picked, self.to_top) = (None, true);
                    }
                    if self.picked.is_some_and(|row| row >= listing.order.len()) {
                        self.picked = None;
                    }
                    self.fresh = Some(listing.serial);
                    self.listing = Some(listing);
                }
                News::State(state) => self.state = Some(state),
                News::Stopped(message) => (self.stopped, self.asks) = (Some(message), None),
            }
        }
    }

    fn shown(&self) -> usize {
        self.listing.as_ref().map_or(0, |listing| listing.order.len())
    }

    fn row(&self, at: usize) -> Option<&Row> {
        let listing = self.listing.as_ref()?;
        listing.rows.get(*listing.order.get(at)? as usize)
    }

    fn act(&mut self, ctx: &egui::Context, at: usize, act: Act) {
        let Some(row) = self.row(at) else { return };
        let path = self.root.join(row.path.exact());
        let said = match act {
            Act::Open | Act::Reveal => match hand_over(&path, matches!(act, Act::Reveal)) {
                Ok(()) => return,
                Err(e) => format!("{}: {e}", path.display()),
            },
            Act::CopyPath => {
                ctx.copy_text(path.to_string_lossy().into_owned());
                format!("Copied {}", path.display())
            }
            Act::CopyName => {
                let name = top::name(&row.path.text).to_string();
                ctx.copy_text(name.clone());
                format!("Copied {name}")
            }
        };
        self.note = Some((said, Instant::now()));
        ctx.request_repaint_after(Duration::from_millis(2600));
    }

    // ------------------------------------------------------------ the top

    fn top(&mut self, ui: &mut Ui, copy: bool, escape: bool) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            self.pill(ui);
            let edit = egui::TextEdit::singleline(&mut self.text)
                .hint_text("Search file and folder names")
                .font(FontId::proportional(15.0))
                .margin(egui::Margin::symmetric(10, 7))
                .desired_width(f32::INFINITY);
            let out = edit.show(ui);
            let mut changed = out.response.changed();
            if escape && !self.details && !self.text.is_empty() {
                self.text.clear();
                changed = true;
            }
            if changed {
                self.log.line(|| format!("typed\t{}", self.text));
                self.ask(Ask::Search(self.text.clone()));
            }
            // The box keeps the keyboard, as in Everything: typing always searches.
            if !self.details && ui.ctx().memory(|memory| memory.focused().is_none()) {
                out.response.request_focus();
            }
            // Ctrl+C copies the picked path, unless text in the box is selected.
            if copy && out.cursor_range.is_none_or(|range| range.is_empty()) {
                if let Some(at) = self.picked {
                    self.act(ui.ctx(), at, Act::CopyPath);
                }
            }
        });
        if let Some(message) = &self.stopped {
            ui.add_space(6.0);
            ui.label(RichText::new(message).color(tone(ui, Tone::Bad)));
        }
    }

    fn pill(&mut self, ui: &mut Ui) {
        let (text, tone_of) = match (&self.stopped, &self.state) {
            (Some(_), _) => ("Stopped".to_string(), Tone::Bad),
            (None, None) => ("Starting".to_string(), Tone::Quiet),
            (None, Some(state)) => match state.state.as_str() {
                "scanning" => (format!("Scanning · {}", count(state.entries)), Tone::Warn),
                "behind" => (format!("Catching up · {} waiting", count(state.pending)), Tone::Warn),
                "degraded" => (format!("Degraded · {} not watched", count(state.unwatched.first.len())), Tone::Warn),
                "live" => (format!("Live · {}", count(state.entries)), Tone::Good),
                other => (other.to_string(), Tone::Quiet),
            },
        };
        let color = tone(ui, tone_of);
        // Room on the left for the dot, which is painted and not a letter.
        let button = egui::Button::new(RichText::new(format!("     {text}")).color(color)).corner_radius(13);
        let response = ui.add(button).on_hover_text("How far the index can be trusted right now");
        let dot = egui::pos2(response.rect.left() + 13.0, response.rect.center().y);
        ui.painter().circle_filled(dot, 4.0, color);
        if response.clicked() {
            self.details = !self.details;
        }
    }

    // --------------------------------------------------------- the bottom

    fn bottom(&mut self, ui: &mut Ui) {
        let Some(listing) = &self.listing else {
            ui.weak("Starting the engine");
            return;
        };
        let total = listing.matches;
        let all = self.state.as_ref().map_or(0, |state| state.entries);
        let mut text = if listing.query.is_empty() {
            format!("{} entries", count(total))
        } else {
            format!("{} of {}", count(total), count(all))
        };
        if total > listing.order.len() {
            text += &format!(", first {} listed", count(listing.order.len()));
        }
        let missing = listing.refused.len() + listing.failed.len();
        let times = format!(
            "engine {} ms · {:.2} MB · total {} ms",
            listing.engine.as_millis(),
            listing.bytes as f64 / 1e6,
            listing.total.as_millis()
        );
        let picked = match &self.note {
            Some((note, since)) if since.elapsed() < Duration::from_millis(2500) => note.clone(),
            _ => self
                .picked
                .and_then(|at| self.row(at))
                .map(|row| self.root.join(row.path.exact()).to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        let mut details = false;
        ui.horizontal(|ui| {
            ui.weak(text);
            if missing > 0 {
                let partial = RichText::new(format!("Partial: {} not read", count(missing)));
                details = ui.link(partial.color(tone(ui, Tone::Warn))).clicked();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.weak(times).on_hover_text(
                    "Engine: from sending the search to having its whole answer.\n\
                     Total: until the list was read and sorted.",
                );
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(picked).truncate());
                });
            });
        });
        self.details |= details;
    }

    // ----------------------------------------------------------- the list

    fn list(&mut self, ui: &mut Ui) {
        let Some(listing) = &self.listing else { return };
        let shown = listing.order.len();
        let needle: String = listing.query.chars().flat_map(char::to_lowercase).collect();
        let (picked, by, descending) = (self.picked, self.by, self.descending);
        let root = &self.root;
        let (mut pick, mut act, mut sort) = (None, None, None);

        let mut table = TableBuilder::new(ui)
            .sense(Sense::click())
            .striped(false)
            .auto_shrink(false)
            .animate_scrolling(false)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::initial(380.0).at_least(140.0).resizable(true).clip(true))
            .column(Column::remainder().at_least(140.0).clip(true))
            .column(Column::exact(84.0))
            .column(Column::exact(128.0));
        if let Some(row) = self.bring.take() {
            table = table.scroll_to_row(row, None);
        }
        if std::mem::take(&mut self.to_top) {
            table = table.vertical_scroll_offset(0.0);
        }
        let titles = [("Name", By::Name), ("Folder", By::Path), ("Size", By::Size), ("Modified", By::Modified)];
        let table = table.header(24.0, |mut header| {
            for (title, key) in titles {
                header.col(|ui| {
                    let button = egui::Button::new(RichText::new(title).small()).frame(false);
                    if ui.add(button).clicked() {
                        sort = Some(key);
                    }
                    if key == by {
                        // Drawn, like the icons: the system's arrow is a coloured picture.
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                        let (tip, base) = if descending { (rect.bottom() - 1.5, rect.top() + 2.5) } else { (rect.top() + 1.5, rect.bottom() - 2.5) };
                        let points = vec![
                            egui::pos2(rect.center().x, tip),
                            egui::pos2(rect.right(), base),
                            egui::pos2(rect.left(), base),
                        ];
                        let color = ui.visuals().hyperlink_color;
                        ui.painter().add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
                    }
                });
            }
        });
        table.body(|body| {
            body.rows(ROW, shown, |mut row| {
                let at = row.index();
                let Some(entry) = listing.rows.get(listing.order[at] as usize) else { return };
                row.set_selected(picked == Some(at));
                let (folder, name) = match entry.path.text.rsplit_once(MAIN_SEPARATOR) {
                    Some((folder, name)) => (root.join(folder), name),
                    None => (root.clone(), entry.path.text.as_str()),
                };
                row.col(|ui| {
                    icon(ui, entry.kind);
                    ui.add(Label::new(marked(ui, name, &needle)).truncate());
                });
                row.col(|ui| {
                    ui.add(Label::new(RichText::new(folder.to_string_lossy()).weak()).truncate());
                });
                row.col(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.weak(entry.size.map(size).unwrap_or_default());
                    });
                });
                row.col(|ui| {
                    ui.weak(when(entry.modified));
                });
                let response = row.response();
                if response.clicked() || response.secondary_clicked() {
                    pick = Some(at);
                }
                if response.double_clicked() {
                    act = Some((at, Act::Open));
                }
                response.context_menu(|ui| {
                    let items = [
                        ("Open", "Enter", Act::Open),
                        ("Show in folder", "Ctrl+Enter", Act::Reveal),
                        ("Copy full path", "Ctrl+C", Act::CopyPath),
                        ("Copy name", "", Act::CopyName),
                    ];
                    for (title, keys, what) in items {
                        if ui.add(egui::Button::new(title).shortcut_text(keys)).clicked() {
                            act = Some((at, what));
                            ui.close();
                        }
                    }
                });
            });
        });

        if shown == 0 {
            let scanning = self.state.as_ref().is_some_and(|state| state.state == "scanning");
            let (title, more) = match (listing.query.is_empty(), scanning) {
                (true, true) => ("Reading the folders".to_string(), "Names appear here as they are found."),
                (true, false) => ("Nothing here".to_string(), "The folder is empty."),
                (false, true) => (format!("No name contains “{}”", listing.query), "The first scan is still running."),
                (false, false) => (format!("No name contains “{}”", listing.query), "Every name in the index was looked at."),
            };
            ui.scope_builder(egui::UiBuilder::new().max_rect(ui.max_rect()), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.35);
                    ui.label(RichText::new(title).size(16.0).strong());
                    ui.weak(more);
                });
            });
        }

        if let Some(at) = pick {
            self.picked = Some(at);
        }
        if let Some(key) = sort {
            if key == self.by {
                self.descending = !self.descending;
            } else {
                (self.by, self.descending) = (key, matches!(key, By::Size | By::Modified));
            }
            self.ask(Ask::Sort(self.by, self.descending));
        }
        if let Some((at, what)) = act {
            self.picked = Some(at);
            self.act(ui.ctx(), at, what);
        }
    }

    // -------------------------------------------------------- the details

    fn details(&mut self, ctx: &egui::Context) {
        let mut open = self.details;
        let window = egui::Window::new("Index").open(&mut open).collapsible(false).default_width(620.0);
        window.show(ctx, |ui| {
            ui.label(RichText::new(self.root.to_string_lossy()).strong());
            let Some(state) = &self.state else {
                ui.weak("The engine has not answered yet.");
                return;
            };
            ui.label(match state.state.as_str() {
                "scanning" => "The first scan is still running, so answers are incomplete.",
                "behind" => "Changes on the disk are waiting to be applied.",
                "degraded" => "Some folders cannot be watched, so changes inside them are not seen.",
                "live" => "Every change the system has reported is in the index.",
                _ => "",
            });
            ui.weak(format!(
                "{} entries · {} changes applied · the change feed overflowed {} times",
                count(state.entries),
                count(state.events as usize),
                count(state.lost as usize)
            ));
            let (refused, failed): (&[Problem], &[Problem]) = match &self.listing {
                Some(listing) => (&listing.refused, &listing.failed),
                None => (&[], &[]),
            };
            if refused.is_empty() && failed.is_empty() && state.unwatched.first.is_empty() {
                ui.add_space(6.0);
                ui.label("Nothing was refused, failed or left unwatched.");
                return;
            }
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                let lists = [
                    ("Folders that refused to be listed", "They are in the index; nothing below them is.", refused),
                    ("Names whose details could not be read", "They are not in the index.", failed),
                    ("Folders that cannot be watched", "Listed once; later changes in them are missed.", &state.unwatched.first[..]),
                ];
                for (title, meaning, problems) in lists {
                    if problems.is_empty() {
                        continue;
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("{title}: {}", count(problems.len()))).strong());
                    ui.weak(meaning);
                    for problem in problems.iter().take(200) {
                        let path = self.root.join(problem.path.exact());
                        ui.label(format!("{}   {}", path.display(), problem.error));
                    }
                    if problems.len() > 200 {
                        ui.weak(format!("and {} more.", count(problems.len() - 200)));
                    }
                }
            });
        });
        self.details = open;
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.frames.fetch_add(1, Ordering::Relaxed);
        let ctx = ui.ctx().clone();
        self.take_news(&ctx);

        // Taken before the box sees them, or the arrows would move its cursor.
        let page = ((ui.available_height() - 110.0) / (ROW + 4.0)).floor().max(1.0) as isize;
        let (step, to_end, enter, reveal, escape, copy) = ctx.input_mut(|input| {
            let mut step = input.count_and_consume_key(Modifiers::NONE, Key::ArrowDown) as isize;
            step -= input.count_and_consume_key(Modifiers::NONE, Key::ArrowUp) as isize;
            step += page * input.count_and_consume_key(Modifiers::NONE, Key::PageDown) as isize;
            step -= page * input.count_and_consume_key(Modifiers::NONE, Key::PageUp) as isize;
            let home = input.consume_key(Modifiers::COMMAND, Key::Home);
            let end = input.consume_key(Modifiers::COMMAND, Key::End);
            let reveal = input.consume_key(Modifiers::COMMAND, Key::Enter);
            let enter = input.consume_key(Modifiers::NONE, Key::Enter);
            let escape = input.consume_key(Modifiers::NONE, Key::Escape);
            let copy = input.events.iter().any(|event| matches!(event, egui::Event::Copy));
            (step, home.then_some(false).or(end.then_some(true)), enter, reveal, escape, copy)
        });
        let last = self.shown().checked_sub(1);
        if let Some(last) = last {
            let to = match (to_end, step, self.picked) {
                (Some(end), _, _) => Some(if end { last } else { 0 }),
                (None, 0, _) => None,
                (None, _, None) => Some(0),
                (None, step, Some(at)) => Some((at as isize + step).clamp(0, last as isize) as usize),
            };
            if to.is_some() {
                (self.picked, self.bring) = (to, to);
            }
        }
        if escape && self.details {
            self.details = false;
        }
        if let Some(at) = self.picked.filter(|_| enter || reveal) {
            self.act(&ctx, at, if reveal { Act::Reveal } else { Act::Open });
        }

        let bar = |ui: &Ui, margin: i8| {
            egui::Frame::new().fill(ui.visuals().faint_bg_color).inner_margin(egui::Margin::symmetric(12, margin))
        };
        egui::Panel::top("top").frame(bar(ui, 10)).show(ui, |ui| self.top(ui, copy, escape));
        egui::Panel::bottom("bottom").frame(bar(ui, 5)).show(ui, |ui| self.bottom(ui));
        let fill = ui.visuals().panel_fill;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(4, 0)))
            .show(ui, |ui| self.list(ui));
        self.details(&ctx);
        if let Some(serial) = self.fresh.take() {
            // Laid out; the picture reaches the screen with the next refresh of the display.
            self.log.line(|| format!("drawn\t{serial}"));
        }
    }
}

// ------------------------------------------------------------------- looks

#[derive(Clone, Copy)]
enum Tone {
    Good,
    Warn,
    Bad,
    Quiet,
}

fn tone(ui: &Ui, tone: Tone) -> Color32 {
    let dark = ui.visuals().dark_mode;
    match (tone, dark) {
        (Tone::Good, false) => Color32::from_rgb(23, 128, 61),
        (Tone::Good, true) => Color32::from_rgb(78, 203, 126),
        (Tone::Warn, false) => Color32::from_rgb(161, 92, 0),
        (Tone::Warn, true) => Color32::from_rgb(230, 169, 74),
        (Tone::Bad, false) => Color32::from_rgb(180, 35, 24),
        (Tone::Bad, true) => Color32::from_rgb(255, 138, 122),
        (Tone::Quiet, _) => ui.visuals().weak_text_color(),
    }
}

/// Sizes, spacing and the two colour schemes. The window follows the system's theme.
fn look(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = egui::vec2(8.0, 4.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        for (text_style, font) in &mut style.text_styles {
            font.size = match text_style {
                egui::TextStyle::Small => 11.5,
                egui::TextStyle::Heading => 17.0,
                _ => 13.5,
            };
        }
    });
    ctx.style_mut_of(egui::Theme::Light, |style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = Color32::WHITE;
        visuals.faint_bg_color = Color32::from_rgb(246, 247, 249);
        visuals.extreme_bg_color = Color32::WHITE;
        visuals.selection.bg_fill = Color32::from_rgb(214, 228, 255);
        visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(20, 24, 31));
    });
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = Color32::from_rgb(21, 23, 27);
        visuals.faint_bg_color = Color32::from_rgb(27, 30, 35);
        visuals.extreme_bg_color = Color32::from_rgb(15, 17, 20);
        visuals.selection.bg_fill = Color32::from_rgb(34, 58, 102);
        visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(240, 242, 245));
    });
}

/// A small drawn sign of what the entry is. Drawn, so that no font has to have it.
fn icon(ui: &mut Ui, kind: Kind) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
    let painter = ui.painter();
    let quiet = ui.visuals().weak_text_color();
    let at = |x: f32, y: f32| egui::pos2(rect.left() + x, rect.top() + y);
    match kind {
        Kind::Folder => {
            let amber = if ui.visuals().dark_mode {
                Color32::from_rgb(224, 173, 69)
            } else {
                Color32::from_rgb(214, 152, 28)
            };
            painter.rect_filled(egui::Rect::from_min_max(at(1.5, 2.5), at(7.5, 6.0)), 1.5, amber);
            painter.rect_filled(egui::Rect::from_min_max(at(1.5, 4.5), at(14.5, 13.5)), 1.5, amber);
        }
        Kind::File => {
            let page = egui::Rect::from_min_max(at(3.5, 1.5), at(12.5, 14.5));
            painter.rect_stroke(page, 1.5, Stroke::new(1.0, quiet), egui::StrokeKind::Inside);
            for y in [5.5, 8.0, 10.5] {
                painter.line_segment([at(5.5, y), at(10.5, y)], Stroke::new(1.0, quiet.gamma_multiply(0.6)));
            }
        }
        Kind::Link => {
            let stroke = Stroke::new(1.5, ui.visuals().hyperlink_color);
            painter.line_segment([at(4.5, 11.5), at(11.5, 4.5)], stroke);
            painter.line_segment([at(6.5, 4.5), at(11.5, 4.5)], stroke);
            painter.line_segment([at(11.5, 4.5), at(11.5, 9.5)], stroke);
        }
        Kind::Other => {
            painter.circle_filled(rect.center(), 2.5, quiet);
        }
    }
}

/// The name, with what was typed marked in it. The engine ignores case letter by
/// letter, and so does this; where lower case has another length, nothing is marked.
fn marked(ui: &Ui, name: &str, needle: &str) -> LayoutJob {
    let plain = TextFormat::simple(FontId::proportional(13.5), ui.visuals().text_color());
    let mark = TextFormat {
        background: if ui.visuals().dark_mode {
            Color32::from_rgb(107, 86, 0)
        } else {
            Color32::from_rgb(255, 229, 138)
        },
        ..plain.clone()
    };
    let mut job = LayoutJob::default();
    let low: String = name.chars().flat_map(char::to_lowercase).collect();
    let mut at = 0;
    if !needle.is_empty() && low.len() == name.len() {
        while let Some(found) = low.get(at..).and_then(|rest| rest.find(needle)) {
            let (from, to) = (at + found, at + found + needle.len());
            let (Some(before), Some(hit)) = (name.get(at..from), name.get(from..to)) else {
                break;
            };
            job.append(before, 0.0, plain.clone());
            job.append(hit, 0.0, mark.clone());
            at = to;
        }
    }
    job.append(name.get(at..).unwrap_or(name), 0.0, plain);
    job
}

fn count(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    let units = ["KB", "MB", "GB", "TB", "PB"];
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let digits = if value >= 100.0 { 0 } else if value >= 10.0 { 1 } else { 2 };
    format!("{value:.digits$} {}", units[unit])
}

/// Local time, to the minute.
fn when(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|utc| utc.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

/// Gives the path to the desktop: to open it, or to show it in its folder.
#[cfg(windows)]
fn hand_over(path: &Path, reveal: bool) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("explorer.exe");
    if reveal {
        // Explorer wants exactly this form. A name on Windows cannot hold a quote.
        let mut select = std::ffi::OsString::from("/select,\"");
        select.push(path);
        select.push("\"");
        command.raw_arg(select);
    } else {
        command.arg(path);
    }
    command.spawn().map(drop)
}

#[cfg(not(windows))]
fn hand_over(path: &Path, reveal: bool) -> std::io::Result<()> {
    let mut command = Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
    match (reveal, cfg!(target_os = "macos")) {
        (true, true) => command.arg("-R").arg(path),
        (true, false) => command.arg(path.parent().unwrap_or(path)),
        (false, _) => command.arg(path),
    };
    command.spawn().map(drop)
}
