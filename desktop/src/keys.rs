//! The keys of the window, in one table: each key, what it does, and its words on the page
//! of help. No key is read anywhere else.
//!
//! The keys are taken out of the input before the search box sees them: else the arrows
//! would move its cursor, and Enter would do nothing.

use egui::{InputState, Key, Modifiers};

use crate::message::{Act, Message, Move};

/// What is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chord {
    /// A key, and what is held down with it.
    Key(Modifiers, Key),
    /// The system's key for copying, alone or with Shift. It arrives as an event of its
    /// own and not as a key, and the search box sees it too.
    Copy {
        /// Shift is held down with it.
        with_shift: bool,
    },
}

/// What a key does.
#[derive(Clone, Copy)]
pub enum Does {
    /// Sends this message, once however often the key came in the frame.
    Sends(fn() -> Message),
    /// Moves the picked row by so many rows and so many pages, for each time the key came.
    Steps {
        /// Rows down.
        rows: isize,
        /// Pages down.
        pages: isize,
    },
    /// Copies what is selected in the search box, which the box does itself; with nothing
    /// selected there, the path of the picked row, which the bar with the box sees to.
    Copies,
}

/// One key of the window.
pub struct Binding {
    /// What is pressed.
    pub chord: Chord,
    /// Only while there is a list: while a folder is being typed, the key is that field's.
    pub needs_list: bool,
    /// What it does.
    pub does: Does,
    /// On the page of help: the keys as written there, and what they do. Keys that share
    /// an entry of the page have the same words.
    pub help: (&'static str, &'static str),
}

const fn key(modifiers: Modifiers, key: Key) -> Chord {
    Chord::Key(modifiers, key)
}

const fn always(
    chord: Chord,
    sends: fn() -> Message,
    help: (&'static str, &'static str),
) -> Binding {
    Binding {
        chord,
        needs_list: false,
        does: Does::Sends(sends),
        help,
    }
}

const fn in_a_list(chord: Chord, does: Does, help: (&'static str, &'static str)) -> Binding {
    Binding {
        chord,
        needs_list: true,
        does,
        help,
    }
}

const fn steps(rows: isize, pages: isize) -> Does {
    Does::Steps { rows, pages }
}

const ROW: (&str, &str) = ("Up Down", "pick a row");
const PAGE: (&str, &str) = ("PgUp PgDn", "a page");
const ENDS: (&str, &str) = ("Ctrl+Home / End", "first / last loaded row");

/// Every key, in the order in which they are looked for and their messages are sent: a key
/// with something held down comes before the same key alone, and the steps come first, so
/// that what is done to a row is done to the row the keys of the same frame went to.
pub const KEYS: [Binding; 15] = [
    in_a_list(key(Modifiers::NONE, Key::ArrowDown), steps(1, 0), ROW),
    in_a_list(key(Modifiers::NONE, Key::ArrowUp), steps(-1, 0), ROW),
    in_a_list(key(Modifiers::NONE, Key::PageDown), steps(0, 1), PAGE),
    in_a_list(key(Modifiers::NONE, Key::PageUp), steps(0, -1), PAGE),
    in_a_list(
        key(Modifiers::COMMAND, Key::Home),
        Does::Sends(|| Message::Move(Move::First)),
        ENDS,
    ),
    in_a_list(
        key(Modifiers::COMMAND, Key::End),
        Does::Sends(|| Message::Move(Move::Last)),
        ENDS,
    ),
    always(
        key(Modifiers::NONE, Key::F1),
        || Message::HelpToggled,
        ("F1", "this page"),
    ),
    always(
        key(Modifiers::COMMAND, Key::I),
        || Message::PanelToggled,
        ("Ctrl+I", "the index panel"),
    ),
    always(
        key(Modifiers::COMMAND, Key::T),
        || Message::ViewToggled,
        ("Ctrl+T", "all / tidy"),
    ),
    always(
        key(Modifiers::NONE, Key::Escape),
        || Message::Escape,
        ("Esc", "empty the search box"),
    ),
    always(
        key(Modifiers::NONE, Key::F5),
        || Message::Again,
        ("F5", "ask again"),
    ),
    in_a_list(
        key(Modifiers::COMMAND, Key::Enter),
        Does::Sends(|| Message::Act(Act::Reveal, None)),
        ("Ctrl+Enter", "show in its folder"),
    ),
    in_a_list(
        key(Modifiers::NONE, Key::Enter),
        Does::Sends(|| Message::Act(Act::Open, None)),
        ("Enter", "open"),
    ),
    in_a_list(
        Chord::Copy { with_shift: true },
        Does::Sends(|| Message::Act(Act::CopyName, None)),
        ("Ctrl+Shift+C", "copy the name"),
    ),
    in_a_list(
        Chord::Copy { with_shift: false },
        Does::Copies,
        ("Ctrl+C", "copy the path"),
    ),
];

/// What the page of help names beside the keys: typing, and the pointer.
const NO_KEYS: [(&str, &str); 2] = [
    ("type", "search; the keyboard is always the search box's"),
    ("right click", "the same for a row"),
];

/// The page of help about the keys: which entries share a line, each by its keys as
/// written. The words of what they do are those of the table.
const LINES: [&[&str]; 8] = [
    &["type"],
    &["Up Down", "PgUp PgDn"],
    &["Ctrl+Home / End"],
    &["Enter", "Ctrl+Enter"],
    &["Ctrl+C", "Ctrl+Shift+C"],
    &["Esc", "F5"],
    &["Ctrl+T", "Ctrl+I"],
    &["F1", "right click"],
];

/// What the entry of the page with these keys does, in the words of the table.
fn does(keys: &str) -> &'static str {
    let of_keys = KEYS.iter().map(|binding| binding.help);
    let mut entries = of_keys.chain(NO_KEYS);
    let entry = entries.find(|(written, _)| *written == keys);
    entry.map_or("", |(_, does)| does)
}

/// The page of help about the keys, in columns.
pub fn help() -> String {
    let lines = LINES.iter().map(|line| match line {
        [keys] => format!("{keys:<17}{}", does(keys)),
        [keys, more] => format!("{keys:<17}{:<22}{more:<13}{}", does(keys), does(more)),
        _ => String::new(),
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// What the keys of one frame ask for.
#[derive(Debug, Default)]
pub struct Pressed {
    /// In the order of the table; the steps together are one move.
    pub messages: Vec<Message>,
    /// The key for copying came, without Shift ([`Does::Copies`]).
    pub copies: bool,
}

/// How often a chord came in this frame. A key is taken out of the input; the key for
/// copying is left there for the search box.
fn times(input: &mut InputState, chord: Chord) -> usize {
    match chord {
        Chord::Key(modifiers, key) => input.count_and_consume_key(modifiers, key),
        Chord::Copy { with_shift } => {
            let is_copy = |event: &egui::Event| matches!(event, egui::Event::Copy);
            let copies = input.events.iter().any(is_copy);
            usize::from(copies && input.modifiers.shift == with_shift)
        }
    }
}

/// The steps that were counted, as one move, and none are left.
fn moved(step: &mut isize) -> Option<Message> {
    let by = std::mem::take(step);
    (by != 0).then_some(Message::Move(Move::By(by)))
}

/// Takes the window's keys out of the input of this frame. `has_list`: there is a list,
/// or there will be; `page` is how many rows a page has.
pub fn read(ctx: &egui::Context, has_list: bool, page: isize) -> Pressed {
    // A menu that is open closes on Escape, and keeps the key.
    let escape = key(Modifiers::NONE, Key::Escape);
    let kept_by_a_menu = |chord: Chord| chord == escape && ctx.any_popup_open();
    let looked_for =
        |binding: &&Binding| (has_list || !binding.needs_list) && !kept_by_a_menu(binding.chord);
    let bindings: Vec<&Binding> = KEYS.iter().filter(looked_for).collect();
    ctx.input_mut(|input| {
        let mut pressed = Pressed::default();
        let mut step = 0;
        for binding in bindings {
            let came = times(input, binding.chord);
            match binding.does {
                Does::Steps { rows, pages } => step += came as isize * (rows + pages * page),
                Does::Sends(message) if came > 0 => {
                    pressed.messages.extend(moved(&mut step));
                    pressed.messages.push(message());
                }
                Does::Sends(_) => {}
                Does::Copies => pressed.copies |= came > 0,
            }
        }
        pressed.messages.extend(moved(&mut step));
        pressed
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_its_line_in_the_help_and_no_key_is_bound_twice() {
        let on_the_page: Vec<&str> = LINES.iter().flat_map(|line| line.iter().copied()).collect();
        for (at, binding) in KEYS.iter().enumerate() {
            let (keys, says) = binding.help;
            assert!(on_the_page.contains(&keys), "{keys} is not in the help");
            assert_eq!(does(keys), says, "{keys} has two sets of words");
            let same = |other: &&Binding| other.chord == binding.chord;
            assert_eq!(KEYS.iter().filter(same).count(), 1, "{keys} is bound twice");
            // A key with something held down is looked for before the same key alone.
            let Chord::Key(modifiers, key) = binding.chord else {
                continue;
            };
            let alone = Chord::Key(Modifiers::NONE, key);
            let came_before = KEYS.iter().take(at).any(|other| other.chord == alone);
            assert!(!came_before || modifiers == Modifiers::NONE, "{keys}");
        }
        // And each entry of the page is a key of the table, or one of the two that are none.
        for keys in on_the_page {
            assert!(
                !does(keys).is_empty(),
                "{keys} is on the page and does nothing"
            );
        }
    }

    /// The page reads as it did when its lines were written out by hand.
    #[test]
    fn the_help_is_set_in_columns() {
        let by_hand = "\
type             search; the keyboard is always the search box's
Up Down          pick a row            PgUp PgDn    a page
Ctrl+Home / End  first / last loaded row
Enter            open                  Ctrl+Enter   show in its folder
Ctrl+C           copy the path         Ctrl+Shift+C copy the name
Esc              empty the search box  F5           ask again
Ctrl+T           all / tidy            Ctrl+I       the index panel
F1               this page             right click  the same for a row";
        assert_eq!(help(), by_hand);
    }

    /// The keys of one frame, as the messages they send and whether the plain key for
    /// copying came.
    fn frame(events: &[egui::Event], shift: bool, has_list: bool) -> (String, bool) {
        let ctx = egui::Context::default();
        // What is held down comes first, as the system tells it.
        let held = egui::Event::ModifiersChanged(Modifiers {
            shift,
            ..Modifiers::NONE
        });
        let input = egui::RawInput {
            events: std::iter::once(held)
                .chain(events.iter().cloned())
                .collect(),
            ..egui::RawInput::default()
        };
        let mut pressed = Pressed::default();
        let mut output = ctx.run_ui(input, |ui| pressed = read(ui.ctx(), has_list, 10));
        output.textures_delta.clear();
        (format!("{:?}", pressed.messages), pressed.copies)
    }

    #[test]
    fn the_keys_of_a_frame_are_read_in_the_tables_order_and_the_steps_are_one_move() {
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let with_ctrl = Modifiers {
            ctrl: true,
            command: true,
            ..Modifiers::NONE
        };
        let events = [
            key(Key::F1, Modifiers::NONE),
            key(Key::Enter, with_ctrl),
            key(Key::ArrowDown, Modifiers::NONE),
            key(Key::ArrowDown, Modifiers::NONE),
            key(Key::PageDown, Modifiers::NONE),
            key(Key::ArrowUp, Modifiers::NONE),
        ];
        let moved_then_done = "[Move(By(11)), HelpToggled, Act(Reveal, None)]";
        assert_eq!(frame(&events, false, true), (moved_then_done.into(), false));
        // While a folder is typed, the arrows and Enter are that field's.
        assert_eq!(
            frame(&events, false, false),
            ("[HelpToggled]".into(), false)
        );
    }

    #[test]
    fn the_key_for_copying_is_told_apart_by_shift() {
        let copy = [egui::Event::Copy];
        assert_eq!(frame(&copy, false, true), ("[]".into(), true));
        let name = "[Act(CopyName, None)]";
        assert_eq!(frame(&copy, true, true), (name.into(), false));
        assert_eq!(frame(&copy, false, false), ("[]".into(), false));
        assert_eq!(frame(&[], false, true), ("[]".into(), false));
    }
}
