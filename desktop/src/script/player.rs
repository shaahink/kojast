//! Plays a script of key presses into the window, to measure it the same way twice. The
//! keys go in where the system's own would, before the window looks at its input, so the
//! search box and the list treat them as typed.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers};

use crate::listing::By;
use crate::script::{Column, Pressed, Step};

/// What a script asks of the window that is no key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Empty the search box.
    Clear,
    /// Choose the view; `true` is tidy.
    View(bool),
    /// Choose a column.
    Order(By),
    /// Ask for more rows.
    More,
    /// Open or close the panel about the index.
    Index,
    /// Write what the window draws to this file.
    Shot(PathBuf),
    /// Draw what differs from run to run as a fixed word.
    Steady,
    /// Close the window.
    Quit,
}

/// When the player wants to go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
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
    /// What is left of a text that is typed a character at a time.
    typing: VecDeque<char>,
    waits_until: Option<Instant>,
    waits_for_answer: bool,
    /// A picture was asked for and is not written yet.
    waits_for_picture: bool,
    /// Waits for the first scan to be over.
    waits_for_scan: bool,
}

impl Player {
    /// From its first step.
    pub fn new(steps: Vec<Step>) -> Self {
        Player {
            steps,
            at: 0,
            began: Instant::now(),
            typing: VecDeque::new(),
            waits_until: None,
            waits_for_answer: false,
            waits_for_picture: false,
            waits_for_scan: false,
        }
    }

    /// The picture that the script asked for is written.
    pub fn picture_is_written(&mut self) {
        self.waits_for_picture = false;
    }

    /// Plays on at the beginning of a frame: adds key presses to `events`, and gives what
    /// else the window is to do and when to call again. `is_settled`: the answer to what
    /// is in the search box is on the screen and nothing is on its way. `is_scanning`: the
    /// last status said so, or there was none yet.
    pub fn play(
        &mut self,
        is_settled: bool,
        is_scanning: bool,
        events: &mut Vec<Event>,
    ) -> (Option<Command>, Next) {
        // A script whose steps take no time, repeated, must not hold up the frame.
        if self.waits_for_picture {
            // It is taken of the frame after the one that asked for it.
            return (None, Next::Frame);
        }
        for _ in 0..=self.steps.len() {
            if let Some(until) = self.waits_until {
                let now = Instant::now();
                if now < until {
                    return (None, Next::After(until - now));
                }
                self.waits_until = None;
            }
            if self.waits_for_scan {
                if is_scanning {
                    return (None, Next::News);
                }
                self.waits_for_scan = false;
            }
            if self.waits_for_answer || !self.typing.is_empty() {
                if !is_settled {
                    return (None, Next::News);
                }
                self.waits_for_answer = false;
                if let Some(letter) = self.typing.pop_front() {
                    events.push(Event::Text(letter.to_string()));
                    return (None, Next::Frame);
                }
            }
            let Some(step) = self.steps.get(self.at).cloned() else {
                return (None, Next::Over);
            };
            self.at += 1;
            let command = match step {
                Step::Type(text) => {
                    self.typing = text.chars().collect();
                    continue;
                }
                Step::Burst(text) => {
                    events.push(Event::Text(text));
                    return (None, Next::Frame);
                }
                Step::Key(pressed) => {
                    let (key, modifiers) = key_of(pressed);
                    for pressed in [true, false] {
                        events.push(Event::Key {
                            key,
                            physical_key: None,
                            pressed,
                            repeat: false,
                            modifiers,
                        });
                    }
                    return (None, Next::Frame);
                }
                Step::Click { at, is_right } => {
                    let pos = egui::pos2(at.0, at.1);
                    let button = match is_right {
                        true => egui::PointerButton::Secondary,
                        false => egui::PointerButton::Primary,
                    };
                    events.push(Event::PointerMoved(pos));
                    for pressed in [true, false] {
                        events.push(Event::PointerButton {
                            pos,
                            button,
                            pressed,
                            modifiers: Modifiers::NONE,
                        });
                    }
                    return (None, Next::Frame);
                }
                Step::Wheel { at, lines } => {
                    events.push(Event::PointerMoved(egui::pos2(at.0, at.1)));
                    events.push(Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Line,
                        delta: egui::vec2(0.0, lines),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: Modifiers::NONE,
                    });
                    return (None, Next::Frame);
                }
                Step::Scanned => {
                    self.waits_for_scan = true;
                    continue;
                }
                Step::Answer => {
                    self.waits_for_answer = true;
                    continue;
                }
                Step::Wait(ms) => {
                    self.waits_until = Some(Instant::now() + Duration::from_millis(ms));
                    continue;
                }
                Step::Repeat(seconds) => {
                    if self.began.elapsed() < Duration::from_secs(seconds) {
                        self.at = 0;
                    }
                    continue;
                }
                Step::Clear => Command::Clear,
                Step::View(is_tidy) => Command::View(is_tidy),
                Step::Order(column) => Command::Order(match column {
                    Column::Path => By::Path,
                    Column::Name => By::Name,
                    Column::Size => By::Size,
                    Column::Modified => By::Modified,
                }),
                Step::More => Command::More,
                Step::Index => Command::Index,
                Step::Shot(file) => {
                    self.waits_for_picture = true;
                    Command::Shot(file.into())
                }
                Step::Steady => Command::Steady,
                Step::Quit => Command::Quit,
            };
            return (Some(command), Next::Frame);
        }
        (None, Next::Frame)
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
