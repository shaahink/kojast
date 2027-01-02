//! The tests of `engine/link/own.rs`.

use super::*;
use crate::engine::link::PATIENCE;
use crate::platform::process::Process;

/// The window asks only an engine that serves, and holds neither end of its lines.
#[test]
fn every_engine_of_the_windows_own_is_started_to_serve() {
    let command = Own::command(Path::new("made up/kojast"), Path::new("made up root"));
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args, ["watch", "--root", "made up root", "--serve"]);
}

/// This test's own program stands in for an engine that cannot start: it does not know the
/// options, says so and ends. Nobody waits out a deadline for it.
#[test]
fn an_engine_that_ends_at_once_is_told_with_its_last_words() -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let stopper = Stopper::default();
    let (own, process, _) = Own::start(&program, Path::new("made up"), &stopper, false)?;
    let began = Instant::now();
    let client = Client::new("no such folder", PATIENCE);
    let why = own
        .answers(&client, process, PATIENCE)
        .err()
        .unwrap_or_default();
    assert!(why.starts_with("The engine ended: "), "{why}");
    assert!(why.contains("It said: ") && why.contains("root"), "{why}");
    assert!(began.elapsed() < PATIENCE, "it was waited for");
    Ok(())
}

/// The engine's own words are for who started it. They are read from the library's source, so
/// that other words there turn this red: a test cannot have such rights.
#[test]
fn an_engine_with_the_rights_of_an_administrator_is_told_to_be_started_without() {
    let source = include_str!("../../../../../crates/kojast/src/serve/windows.rs");
    assert!(source.contains(ELEVATED));
    let own = Own {
        stopper: Stopper::default(),
        stays: false,
        said: Arc::new(Mutex::new(format!("kojast: {ELEVATED} would show names"))),
    };
    let why = own.ended("no engine is running");
    assert!(why.contains("start Kojast without them"), "{why}");
}

/// A program that waits, in place of an engine: the window ends one that is not to stay, and
/// leaves one that stays. The guard ends it whatever the test saw.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_is_not_to_stay_is_ended_with_the_window() -> Result<(), Box<dyn std::error::Error>>
{
    struct Ends(Stopper);
    impl Drop for Ends {
        fn drop(&mut self) {
            self.0.let_go();
        }
    }
    let (program, args): (&str, &[&str]) = if cfg!(windows) {
        ("cmd.exe", &["/d", "/c", "set /p line="])
    } else {
        ("sh", &["-c", "read line"])
    };
    for stays in [false, true] {
        let mut waits = Command::new(program);
        let mut child = waits.args(args).stdin(Stdio::piped()).spawn()?;
        // Held, so that its end is not the end of the program.
        let _input = child.stdin.take();
        let process = Process::of(child.id())?.ok_or("it is not there")?;
        let guard = Ends(Stopper::default());
        guard.0.hold(Held::Child(child), stays);
        let said = Arc::default();
        let stopper = guard.0.clone();
        drop(Own {
            stopper,
            stays,
            said,
        });
        assert_eq!(process.lives(), stays);
    }
    Ok(())
}
