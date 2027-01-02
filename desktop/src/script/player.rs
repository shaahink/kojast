//! Plays a script of key presses into the window, to measure it the same way twice. The
//! keys go in where the system's own would, before the window looks at its input, so the
//! search box and the list treat them as typed. What a script asks for that is no key, it
//! asks as a message, like anything else that happens to the window.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::mutex::Mutex;
use egui::{Event, Key, Modifiers};
use kojast::View;

use super::hands::{Hands, Pressed as Hook};
use super::picture::Pictures;
use kojast::State;

use crate::format;
use crate::listing::By;
use crate::message::Message;
use crate::model::{Last, Model, Phase};
use crate::platform::tray::Told;
use crate::script::{self, Column, Pressed, Step};

/// When the player wants to go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    /// At the next frame.
    Frame,
    /// After so long.
    After(Duration),
    /// When news of the engine has been shown.
    News,
    /// Never: the script is over.
    Over,
}

/// A script, and how far it has been played.
pub struct Player {
    steps: Vec<Step>,
    at: usize,
    began: Instant,
    /// How often it was started again by its rounds.
    rounds: u64,
    /// What is left of a text that is typed a character at a time.
    typing: VecDeque<char>,
    waits_until: Option<Instant>,
    waits_for_answer: bool,
    /// A picture was asked for and is not written yet.
    waits_for_picture: bool,
    /// Waits for the first scan to be over.
    waits_for_scan: bool,
    /// What it does to the input of the frames.
    hands: Arc<Mutex<Hands>>,
    /// The pictures it asked for, as the drawing hands them over.
    pictures: Pictures,
    /// What it asked of the window at the end of the frame before, as a message.
    asked: Option<Message>,
}

impl Player {
    /// From its first step. Its keys and clicks reach the frames of `ctx` where the
    /// system's own come in.
    pub fn new(ctx: &egui::Context, steps: Vec<Step>) -> Self {
        let hands = Arc::new(Mutex::new(Hands::default()));
        ctx.add_plugin(Hook {
            hands: Arc::clone(&hands),
            has_left: false,
        });
        Player {
            steps,
            at: 0,
            began: Instant::now(),
            rounds: 0,
            typing: VecDeque::new(),
            waits_until: None,
            waits_for_answer: false,
            waits_for_picture: false,
            waits_for_scan: false,
            hands,
            pictures: Pictures::default(),
            asked: None,
        }
    }

    /// The script in the file at `path`, or why it cannot be played.
    pub fn from_file(ctx: &egui::Context, path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string());
        let steps = text.and_then(|text| script::parse(&text));
        let named = format::quoted(path);
        let steps = steps.map_err(|why| format!("the script {named} cannot be played: {why}"))?;
        Ok(Player::new(ctx, steps))
    }

    /// What the script asked of the window at the end of the frame before.
    pub fn asked(&mut self) -> Option<Message> {
        self.asked.take()
    }

    /// Asks for a picture of what is drawn; it comes with one of the next frames.
    pub fn take_picture(&self, ctx: &egui::Context, file: PathBuf) {
        self.pictures.ask(ctx, file);
    }

    /// Writes the pictures that have come, and says of each what became of it. The script
    /// goes on when its picture is written.
    pub fn written(&mut self) -> Vec<String> {
        let said = self.pictures.write();
        if !said.is_empty() {
            self.waits_for_picture = false;
        }
        said
    }

    /// A picture has come, as the drawing would hand it over.
    #[cfg(test)]
    pub fn came(&self, picture: super::picture::Picture) {
        self.pictures.put(picture);
    }

    /// Goes on at the end of a frame, when what the script did before has been through
    /// that frame. Its keys and clicks reach the next frame; what else it asks for is kept
    /// for the beginning of that frame ([`Player::asked`]).
    pub fn play(&mut self, model: &Model, ctx: &egui::Context) {
        let Some(is_settled) = is_settled(model) else {
            return;
        };
        let seen = model.engine.seen.as_ref();
        let is_scanning = seen.is_none_or(|seen| seen.report.trust().state == State::Scanning);
        let hands = Arc::clone(&self.hands);
        let mut hands = hands.lock();
        let (asked, next) = self.step(is_settled, is_scanning, &mut hands.pressed);
        // From here on the pointer of the system is kept out of the window.
        hands.is_alone |= matches!(asked, Some(Message::Steady));
        self.asked = asked;
        match next {
            Next::Frame => ctx.request_repaint(),
            Next::After(wait) => ctx.request_repaint_after(wait),
            Next::News | Next::Over => {}
        }
    }

    /// Plays on: adds key presses to `events`, and gives what else the window is to do, as
    /// a message, and when to call again. `is_settled`: the answer to what
    /// is in the search box is on the screen and nothing is on its way. `is_scanning`: the
    /// last status said so, or there was none yet.
    fn step(
        &mut self,
        is_settled: bool,
        is_scanning: bool,
        events: &mut Vec<Event>,
    ) -> (Option<Message>, Next) {
        // A script whose steps take no time, repeated, must not hold up the frame.
        if self.waits_for_picture {
            // It is taken of the frame after the one that asked for it.
            return (None, Next::Frame);
        }
        for _ in 0..=self.steps.len() {
            if let Some(next) = self.waits(is_settled, is_scanning, events) {
                return (None, next);
            }
            let Some(step) = self.steps.get(self.at).cloned() else {
                return (None, Next::Over);
            };
            self.at += 1;
            match step {
                Step::Type(text) => self.typing = text.chars().collect(),
                Step::Scanned => self.waits_for_scan = true,
                Step::Answer => self.waits_for_answer = true,
                Step::Wait(ms) => {
                    self.waits_until = Some(Instant::now() + Duration::from_millis(ms));
                }
                Step::Repeat(seconds) => {
                    if self.began.elapsed() < Duration::from_secs(seconds) {
                        self.at = 0;
                    }
                }
                Step::Rounds(most) => {
                    self.rounds += 1;
                    if self.rounds < most {
                        self.at = 0;
                    }
                }
                step => {
                    self.waits_for_picture = matches!(step, Step::Shot(_));
                    events.extend(hands_of(&step));
                    return (asked_by(step), Next::Frame);
                }
            }
        }
        (None, Next::Frame)
    }

    /// What the script waits for before its next step, if anything: a time, the end of the
    /// first scan, or an answer. A text is typed letter by letter, each when the answer to
    /// the one before is there.
    fn waits(
        &mut self,
        is_settled: bool,
        is_scanning: bool,
        events: &mut Vec<Event>,
    ) -> Option<Next> {
        if let Some(until) = self.waits_until {
            let now = Instant::now();
            if now < until {
                return Some(Next::After(until - now));
            }
            self.waits_until = None;
        }
        if self.waits_for_scan {
            if is_scanning {
                return Some(Next::News);
            }
            self.waits_for_scan = false;
        }
        if self.waits_for_answer || !self.typing.is_empty() {
            if !is_settled {
                return Some(Next::News);
            }
            self.waits_for_answer = false;
            if let Some(letter) = self.typing.pop_front() {
                events.push(Event::Text(letter.to_string()));
                return Some(Next::Frame);
            }
        }
        None
    }
}

/// The keys, the clicks and the turns of the wheel of a step that is one of the hands.
fn hands_of(step: &Step) -> Vec<Event> {
    let button = |pos, button, pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    match step {
        Step::Burst(text) => vec![Event::Text(text.clone())],
        Step::Key(pressed) => {
            let (key, modifiers) = key_of(*pressed);
            let event = |pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            vec![event(true), event(false)]
        }
        Step::Click { at, is_right } => {
            let pos = egui::pos2(at.0, at.1);
            let which = match is_right {
                true => egui::PointerButton::Secondary,
                false => egui::PointerButton::Primary,
            };
            let moved = Event::PointerMoved(pos);
            vec![moved, button(pos, which, true), button(pos, which, false)]
        }
        Step::Wheel { at, lines } => {
            let turned = Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(0.0, *lines),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            };
            vec![Event::PointerMoved(egui::pos2(at.0, at.1)), turned]
        }
        _ => Vec::new(),
    }
}

/// What a step asks of the window, as a message: none for a step of the hands, and none
/// for one that the player waits for itself.
fn asked_by(step: Step) -> Option<Message> {
    Some(match step {
        Step::Clear => Message::TextChanged(String::new()),
        Step::View(true) => Message::ViewChosen(View::Tidy),
        Step::View(false) => Message::ViewChosen(View::All),
        Step::Order(column) => Message::ColumnChosen(match column {
            Column::Path => By::Path,
            Column::Name => By::Name,
            Column::Size => By::Size,
            Column::Modified => By::Modified,
        }),
        Step::More => Message::MoreWished,
        Step::Index => Message::PanelToggled,
        Step::Hide => Message::PutAway,
        Step::Show => Message::Tray(Told::Show),
        Step::Shot(file) => Message::PictureWished(file.into()),
        Step::Steady => Message::Steady,
        Step::Quit => Message::Quit,
        _ => return None,
    })
}

/// Whether the answer to what is in the search box is on the screen and nothing is on its
/// way. `None`: the script does not play yet. With an engine it begins when the first list
/// is there: before that the search box may not have the keyboard yet. On the pages
/// without an engine nothing is ever settled, and a script can only wait, take a picture
/// and quit.
fn is_settled(model: &Model) -> Option<bool> {
    let Model {
        search,
        results,
        engine,
        ..
    } = model;
    match (&engine.phase, &results.list) {
        (Phase::Asking | Phase::Ended(_), _) => Some(false),
        (_, None) if !matches!(results.last, Last::Refused(..)) => None,
        (_, list) => {
            // An answer or a refusal of what is typed now is on the screen.
            let is_answered = list
                .as_ref()
                .is_some_and(|list| search.is_answered_by(list))
                || results.refuses(&search.text);
            let waiting = &results.waiting;
            Some(is_answered && waiting.since.is_none() && waiting.drawn.is_none())
        }
    }
}

fn key_of(pressed: Pressed) -> (Key, Modifiers) {
    match pressed {
        Pressed::Enter => (Key::Enter, Modifiers::NONE),
        Pressed::Escape => (Key::Escape, Modifiers::NONE),
        Pressed::Backspace => (Key::Backspace, Modifiers::NONE),
        Pressed::Up => (Key::ArrowUp, Modifiers::NONE),
        Pressed::Down => (Key::ArrowDown, Modifiers::NONE),
        Pressed::PageUp => (Key::PageUp, Modifiers::NONE),
        Pressed::PageDown => (Key::PageDown, Modifiers::NONE),
        Pressed::Home => (Key::Home, with_ctrl()),
        Pressed::End => (Key::End, with_ctrl()),
        Pressed::F5 => (Key::F5, Modifiers::NONE),
        Pressed::F1 => (Key::F1, Modifiers::NONE),
    }
}

/// Ctrl held down, as the system reports it where Ctrl is the key for commands.
fn with_ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    }
}

#[cfg(test)]
mod tests;
