//! The tests of `engine/link.rs`: what is done with an engine that was found. That one is
//! found at all is seen in `engine/tests.rs`, with the library's own.

use super::*;

const WHY: &str = "An engine of another version serves it.";

#[test]
fn an_engine_of_another_protocol_that_kojast_started_is_replaced() {
    let then = what_to_do(Found::OfAnother(WHY.into()), true, Connect::Auto);
    let Then::Start {
        ends_other: true,
        stays: true,
        note: Some(note),
    } = then
    else {
        unreachable!("{then:?}");
    };
    // The panel says so.
    assert!(note.starts_with(WHY) && note.ends_with("it was ended."));
}

/// With the page that says so, at once, and never ended.
#[test]
fn an_engine_of_another_protocol_that_kojast_did_not_start_is_named_at_once() {
    let then = what_to_do(Found::OfAnother(WHY.into()), false, Connect::Auto);
    let is_named = matches!(
        &then,
        Then::Refuse(why) if why.starts_with(WHY) && why.contains("end it where it was started")
    );
    assert!(is_named, "{then:?}");
}

#[test]
fn an_engine_that_answers_is_used_and_where_there_is_none_one_that_stays_is_started() {
    let starts = |ends_other, stays, note| Then::Start {
        ends_other,
        stays,
        note,
    };
    for is_ours in [true, false] {
        for connect in [Connect::Auto, Connect::Running] {
            assert_eq!(what_to_do(Found::Answers, is_ours, connect), Then::Use);
        }
        // One of ours that runs and serves nobody is of no use, and not left behind.
        let none = Found::None("none".into());
        assert_eq!(
            what_to_do(none.clone(), is_ours, Connect::Auto),
            starts(is_ours, true, None)
        );
        // Told to start none, the window starts none and ends none.
        for found in [
            none,
            Found::Silent("none".into()),
            Found::OfAnother("none".into()),
        ] {
            assert_eq!(
                what_to_do(found, is_ours, Connect::Running),
                Then::Refuse("none".into())
            );
        }
    }
    // Beside one that holds the folder and does not answer, ours cannot serve it.
    let then = what_to_do(Found::Silent(WHY.into()), false, Connect::Auto);
    assert!(
        matches!(
            then,
            Then::Start {
                ends_other: false,
                stays: false,
                note: Some(_)
            }
        ),
        "{then:?}"
    );
}

/// What is ended after Kojast has quit: an engine that was being started at that moment.
#[test]
fn an_engine_that_was_on_its_way_when_kojast_quit_is_ended_too() -> std::io::Result<()> {
    let (program, args): (&str, &[&str]) = if cfg!(windows) {
        ("cmd.exe", &["/d", "/c", "set /p line="])
    } else {
        ("sh", &["-c", "read line"])
    };
    let mut command = std::process::Command::new(program);
    command.args(args).stdin(std::process::Stdio::piped());
    let mut child = command.stdout(std::process::Stdio::null()).spawn()?;
    // Held here, so that its end is not the end of its input.
    let input = child.stdin.take();
    let stopper = Stopper::default();
    stopper.stop_for_good();
    let began = std::time::Instant::now();
    stopper.hold(Held::Child(child), true);
    stopper.let_go();
    assert!(began.elapsed() < stopper::TO_END);
    drop(input);
    Ok(())
}
