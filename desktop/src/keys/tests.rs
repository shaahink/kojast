//! The tests of `keys.rs`.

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

/// The page reads as its lines do when they are written out by hand.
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
F1               this page             right click  the same for a row
Ctrl+Shift+Q     quit, and end the engine that Kojast started";
    assert_eq!(help(), by_hand);
}

/// The keys of one frame, as the messages they send.
fn frame(events: &[egui::Event], shift: bool, has_list: bool) -> String {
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
    let mut pressed = Vec::new();
    let mut output = ctx.run_ui(input, |ui| pressed = read(ui.ctx(), has_list, 10));
    output.textures_delta.clear();
    format!("{pressed:?}")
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
    assert_eq!(frame(&events, false, true), moved_then_done);
    // While a folder is typed, the arrows and Enter are that field's.
    assert_eq!(frame(&events, false, false), "[HelpToggled]");
}

#[test]
fn the_key_for_copying_is_told_apart_by_shift() {
    let copy = [egui::Event::Copy];
    assert_eq!(frame(&copy, false, true), "[CopyPressed]");
    assert_eq!(frame(&copy, true, true), "[Act(CopyName, None)]");
    assert_eq!(frame(&copy, false, false), "[]");
    assert_eq!(frame(&[], false, true), "[]");
}
