//! The tests of `script.rs`.

use super::*;

#[test]
fn every_step_is_read() {
    let text = "# a made-up session\n\
                    type tax 2026\n\
                    burst report\r\n\
                    \n\
                    key PageDown\n\
                    key f5\n\
                    clear\n\
                    answer\n\
                    wait 250\n\
                    view tidy\n\
                    view all\n\
                    order modified\n\
                    more\n\
                    index\n\
                    hide\n\
                    show\n\
                    repeat 600\n\
                    key F1\n\
                    steady\n\
                    shot pictures/after the search.png\n\
                    click 120 48.5\n\
                    rightclick 300 200\n\
                    wheel 900 400 -12\n\
                    scanned\n\
                    quit\n";
    let expected = vec![
        Step::Type("tax 2026".into()),
        Step::Burst("report".into()),
        Step::Key(Pressed::PageDown),
        Step::Key(Pressed::F5),
        Step::Clear,
        Step::Answer,
        Step::Wait(250),
        Step::View(true),
        Step::View(false),
        Step::Order(Column::Modified),
        Step::More,
        Step::Index,
        Step::Hide,
        Step::Show,
        Step::Repeat(600),
        Step::Key(Pressed::F1),
        Step::Steady,
        Step::Shot("pictures/after the search.png".into()),
        Step::Click {
            at: (120.0, 48.5),
            is_right: false,
        },
        Step::Click {
            at: (300.0, 200.0),
            is_right: true,
        },
        Step::Wheel {
            at: (900.0, 400.0),
            lines: -12.0,
        },
        Step::Scanned,
        Step::Quit,
    ];
    assert_eq!(parse(text), Ok(expected));
}

/// What is typed is kept as written: spaces inside it and at its end are part of it.
#[test]
fn the_text_to_type_is_all_that_follows_the_one_space() {
    assert_eq!(parse("type  a  b "), Ok(vec![Step::Type(" a  b ".into())]));
    assert_eq!(
        parse("type \"two words\""),
        Ok(vec![Step::Type("\"two words\"".into())])
    );
}

#[test]
fn every_key_has_its_name_in_any_case() {
    for (name, key) in [
        ("Enter", Pressed::Enter),
        ("escape", Pressed::Escape),
        ("BACKSPACE", Pressed::Backspace),
        ("Up", Pressed::Up),
        ("Down", Pressed::Down),
        ("PageUp", Pressed::PageUp),
        ("pagedown", Pressed::PageDown),
        ("Home", Pressed::Home),
        ("End", Pressed::End),
        ("F5", Pressed::F5),
    ] {
        assert_eq!(parse(&format!("key {name}")), Ok(vec![Step::Key(key)]));
    }
}

#[test]
fn a_line_that_is_no_step_is_named_with_its_number() {
    for (text, part) in [
        ("clear\ndance", "line 2: unknown step dance"),
        ("key Tab", "line 1: unknown key Tab"),
        (
            "wait soon",
            "line 1: wait takes a whole number of milliseconds",
        ),
        ("repeat", "line 1: repeat takes a whole number of seconds"),
        ("view neat", "line 1: view takes all or tidy"),
        (
            "order date",
            "line 1: order takes path, name, size or modified",
        ),
        ("type", "line 1: type needs a text"),
        ("quit now", "line 1: quit takes nothing"),
    ] {
        let said = parse(text);
        assert!(
            said.as_ref().is_err_and(|why| why.contains(part)),
            "{text:?}: {said:?}"
        );
    }
}
