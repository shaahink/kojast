//! The tests of `engine/link.rs`: what is done with an engine that was found. That one is
//! found at all is seen in `engine/tests.rs`, with the library's own.

use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

use super::*;
use crate::settings::tests::Folder;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const WHY: &str = "An engine of another version serves it.";

#[test]
fn an_engine_of_another_protocol_that_kojast_started_is_replaced() {
    let then = what_to_do(Found::OfAnother(WHY.into()), true, Connect::Auto);
    let Then::Start {
        ends_other: true,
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
fn an_engine_that_answers_is_used_and_where_there_is_none_one_is_started() {
    for is_ours in [true, false] {
        for connect in [Connect::Auto, Connect::Running] {
            assert_eq!(what_to_do(Found::Answers, is_ours, connect), Then::Use);
        }
        // One of ours that runs and serves nobody is of no use, and not left behind.
        let none = Found::None("none".into());
        assert_eq!(
            what_to_do(none.clone(), is_ours, Connect::Auto),
            Then::Start {
                ends_other: is_ours,
                note: None
            }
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
}

/// The window asks only an engine that serves, and beside one that holds the folder and does
/// not answer no other can serve it.
#[test]
fn beside_an_engine_that_does_not_answer_none_is_started() {
    let then = what_to_do(Found::Silent(WHY.into()), false, Connect::Auto);
    let is_named = matches!(
        &then,
        Then::Refuse(why) if why.starts_with(WHY) && why.contains("end it where it was started")
    );
    assert!(is_named, "{then:?}");
}

/// Every engine is asked through the folder that it serves in, one of the window's own too.
#[test]
fn without_a_folder_to_serve_in_no_engine_is_started_and_the_page_says_why() {
    let places = Places {
        service: Err("LOCALAPPDATA does not name this user's folder".into()),
        record: None,
    };
    for connect in [Connect::Auto, Connect::Own, Connect::Running] {
        let start = Start {
            root: std::env::temp_dir(),
            program: "no-such-program".into(),
            connect,
        };
        let why = super::connect(&start, &places, &Stopper::default()).err();
        let why = why.unwrap_or_default();
        assert!(why.contains("LOCALAPPDATA does not name"), "{why}");
        assert!(!why.contains("no-such-program"), "{why}");
    }
}

/// A program of the system that waits for a line, in place of an engine. Its input is held
/// here, so that its end is not the end of that.
fn waits() -> std::io::Result<(Child, Option<ChildStdin>)> {
    let (program, args): (&str, &[&str]) = if cfg!(windows) {
        ("cmd.exe", &["/d", "/c", "set /p line="])
    } else {
        ("sh", &["-c", "read line"])
    };
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::piped());
    let mut child = command.stdout(Stdio::null()).spawn()?;
    let input = child.stdin.take();
    Ok((child, input))
}

/// How long a test looks at a process for its end: the system takes a moment over it.
#[cfg(any(windows, target_os = "linux"))]
const TO_SEE_ITS_END: Duration = Duration::from_secs(10);

/// Whether the process has ended, looked at until it has, for [`TO_SEE_ITS_END`] at the most.
#[cfg(any(windows, target_os = "linux"))]
fn has_ended(process: &Process) -> bool {
    let until = Instant::now() + TO_SEE_ITS_END;
    while process.lives() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    !process.lives()
}

/// What is ended after Kojast has quit: an engine that was being started at that moment.
/// Nothing lets go of an engine after Quit, so it is looked at as `hold` leaves it.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_was_on_its_way_when_kojast_quit_is_ended_too() -> TestResult {
    let (child, input) = waits()?;
    let process = Process::of(child.id())?.ok_or("it is not there")?;
    let stopper = Stopper::default();
    stopper.stop_for_good();
    stopper.hold(Held::Child(child), true);
    let has_ended = has_ended(&process);
    // Only now, so that nothing of the test is left behind, whatever it saw.
    stopper.let_go();
    drop(input);
    assert!(has_ended, "an engine that came after Quit goes on");
    Ok(())
}

/// The calls in the order they come when a second folder is chosen while the engine of the
/// first is being started: the window asks for its end before there is one to end.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_on_its_way_when_another_folder_is_chosen_is_ended() -> TestResult {
    let (child, input) = waits()?;
    let process = Process::of(child.id())?.ok_or("it is not there")?;
    let stopper = Stopper::default();
    stopper.stop();
    stopper.let_go();
    // The second folder is chosen.
    stopper.stop();
    stopper.hold(Held::Child(child), true);
    assert!(process.lives());
    stopper.let_go();
    assert!(!process.lives());
    // Told to end, at once: without that it is ended only after the wait for its own end.
    assert!(stopper.is_told(), "it was waited for and not told");
    drop(input);
    Ok(())
}

/// What `--quit` does where no window runs: the record's engines are ended, and nothing that
/// only has the number of one.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn the_engines_that_are_left_are_ended_and_no_other_process() -> TestResult {
    let folder = Folder::new("left")?;
    let record = folder.0.join("engines.json");
    let (ours, other) = (folder.0.join("ours"), folder.0.join("other"));
    let (mut engine, input) = waits()?;
    let (mut foreign, other_input) = waits()?;
    started::note(&record, &ours, engine.id(), None, kojast::PROTOCOL)?;
    started::note(&record, &other, foreign.id(), None, kojast::PROTOCOL)?;
    // As if the system had given the number of a second engine to another program.
    let text = std::fs::read_to_string(&record)?;
    let mut noted: Vec<serde_json::Value> = serde_json::from_str(&text)?;
    let of_foreign = noted.iter_mut().find(|one| one["process"] == foreign.id());
    of_foreign.ok_or("it is not noted")?["began"] = "another moment".into();
    std::fs::write(&record, serde_json::to_string(&noted)?)?;
    let id = format!("process {}", engine.id());

    let lines = end_left(&record);
    let lives = foreign.try_wait()?.is_none();
    // Waited for in the end that it was told, and its input is still there.
    let until = Instant::now() + stopper::TO_END;
    while engine.try_wait()?.is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let has_ended = engine.try_wait()?.is_some();
    drop((input, other_input));
    engine.wait()?;
    foreign.wait()?;
    assert!(has_ended, "the engine that was left goes on");
    assert!(lives, "a process that is not ours was ended");
    let is_said = matches!(lines.as_slice(), [Ok(line)] if line.ends_with(&id));
    assert!(is_said, "{lines:?}");
    Ok(())
}

/// `--quit` says "ended" only of an engine that has ended. Here the end that is tried does
/// nothing, as one that the system refused.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_could_not_be_ended_is_not_said_to_have_ended() -> TestResult {
    let folder = Folder::new("not-ended")?;
    let record = folder.0.join("engines.json");
    let (mut engine, input) = waits()?;
    started::note(&record, &folder.0, engine.id(), None, kojast::PROTOCOL)?;
    let id = format!("process {}", engine.id());

    let refused = stopper::end_each(started::all_living(&record), |_| {});
    let lives = engine.try_wait()?.is_none();
    let ended = end_left(&record);
    drop(input);
    engine.wait()?;
    assert!(lives, "it was ended by an end that does nothing");
    let is_said = |line: &String, begins| line.starts_with(begins) && line.contains(&id);
    let not_ended = matches!(refused.as_slice(), [Err(line)] if is_said(line, "could not end "));
    assert!(not_ended, "{refused:?}");
    let has_ended = matches!(ended.as_slice(), [Ok(line)] if is_said(line, "ended "));
    assert!(has_ended, "{ended:?}");
    Ok(())
}
