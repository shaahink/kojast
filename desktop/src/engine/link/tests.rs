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

/// A folder to search with the place where its engines serve and their record. An engine in
/// it is `examples/stand_in.rs`, a process of its own. Each one is ended with the test, by its
/// number and the moment it began.
#[cfg(any(windows, target_os = "linux"))]
struct Place {
    root: PathBuf,
    places: Places,
    record: PathBuf,
    /// Every process that the test knows of.
    seen: std::sync::Mutex<Vec<Process>>,
    folder: Folder,
}

/// A window, as far as its engine goes: dropped, it is closed.
#[cfg(any(windows, target_os = "linux"))]
struct Window {
    connected: Connected,
    stopper: Stopper,
}

#[cfg(any(windows, target_os = "linux"))]
impl Window {
    /// The number of the process that answers its questions, if that is said.
    fn asks(&mut self) -> Result<Option<u32>, String> {
        let answer = self.connected.link.status(1);
        let answer = answer.map_err(|lost| format!("its engine does not answer: {lost:?}"))?;
        Ok(answer.holds.process())
    }

    /// Nobody lets go of its engine.
    fn end_from_outside(self) {
        std::mem::forget(self.connected.link);
    }
}

#[cfg(any(windows, target_os = "linux"))]
impl Place {
    fn new(name: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let folder = Folder::new(name)?;
        // The library serves only in a folder that nobody else can enter.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&folder.0, std::fs::Permissions::from_mode(0o700))?;
        }
        let (root, record) = (folder.0.join("root"), folder.0.join("engines.json"));
        std::fs::create_dir(&root)?;
        let places = Places {
            service: Ok(folder.0.join("s")),
            record: Some(record.clone()),
        };
        Ok(Place {
            root,
            places,
            record,
            seen: Default::default(),
            folder,
        })
    }

    /// The program that stands in for the engine. `cargo test` builds it into the folder
    /// `examples` of the build, somewhere above this program; with the name of a test it does
    /// not, and `cargo build --examples` does.
    fn program() -> Result<PathBuf, String> {
        let this = std::env::current_exe().map_err(|e| e.to_string())?;
        let name = format!("examples/stand_in{}", std::env::consts::EXE_SUFFIX);
        let mut built = this.ancestors().map(|above| above.join(&name));
        let program = built.find(|program| program.is_file());
        program.ok_or("examples/stand_in.rs is not built: cargo build --examples".into())
    }

    /// Remembers a process, to end it with the test.
    fn saw(&self, id: u32) -> Result<(), String> {
        let process = Process::of(id).map_err(|e| e.to_string())?;
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        seen.extend(process);
        Ok(())
    }

    /// A start of the window.
    fn window(&self, connect: Connect) -> Result<Window, String> {
        let start = Start {
            root: self.root.clone(),
            program: Self::program()?,
            connect,
        };
        let stopper = Stopper::default();
        let connected = super::connect(&start, &self.places, &stopper)?;
        if let Whose::Own { process, .. } = connected.engine.whose {
            self.saw(process)?;
        }
        Ok(Window { connected, stopper })
    }

    fn noted(&self) -> Option<Process> {
        started::living(&self.record, &self.root)
    }

    fn client(&self) -> Client {
        Client::new(self.folder.0.join("s"), TO_FIND).root(&self.root)
    }
}

#[cfg(any(windows, target_os = "linux"))]
impl Drop for Place {
    fn drop(&mut self) {
        let mut seen = std::mem::take(&mut *self.seen.lock().unwrap_or_else(|e| e.into_inner()));
        let noted = started::all_living(&self.record).into_iter();
        seen.extend(noted.map(|(_, process)| process));
        for process in seen {
            // Dropped: the error. It ends by itself after two minutes at the most.
            drop(process.end());
            has_ended(&process);
        }
        // The system lets go of an engine's files a moment after its end.
        let until = Instant::now() + TO_SEE_ITS_END;
        while std::fs::remove_dir_all(&self.folder.0).is_err()
            && self.folder.0.exists()
            && Instant::now() < until
        {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// A start with `--connect own` after one with `before` whose window was ended from outside:
/// it has an engine, which answers and which the record names, so that `--quit` finds it.
#[cfg(any(windows, target_os = "linux"))]
fn has_an_engine_after(name: &str, before: Connect) -> TestResult {
    let place = Place::new(name)?;
    place.window(before)?.end_from_outside();
    assert!(
        place.noted().is_some(),
        "the engine that is left is not noted"
    );
    let mut next = place.window(Connect::Own)?;
    let answers = next.asks()?.ok_or("it does not name its process")?;
    assert_eq!(place.noted().map(|noted| noted.id), Some(answers));
    Ok(())
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_start_with_its_own_engine_has_one_beside_one_that_such_a_start_left() -> TestResult {
    has_an_engine_after("left-by-own", Connect::Own)
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_start_with_its_own_engine_has_one_beside_one_that_an_ordinary_start_left() -> TestResult {
    has_an_engine_after("left-by-auto", Connect::Auto)
}

/// Neither takes the other's engine away, also not when the second closes.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_second_window_beside_one_with_its_own_engine_has_one_and_leaves_the_firsts() -> TestResult {
    let place = Place::new("second-window")?;
    let mut first = place.window(Connect::Own)?;
    let of_first = first.asks()?;
    let mut second = place.window(Connect::Own)?;
    second.asks()?;
    assert_eq!(first.asks()?, of_first, "beside the second");
    drop(second);
    assert_eq!(first.asks()?, of_first, "after the second");
    Ok(())
}

/// Some rounds, since what is looked for is a race.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn two_windows_with_their_own_engine_that_start_at_once_both_have_one() -> TestResult {
    for round in 0..5 {
        let place = Place::new(&format!("at-once-{round}"))?;
        let at_once = std::sync::Barrier::new(2);
        let start = || {
            at_once.wait();
            place.window(Connect::Own)
        };
        let (one, other) = std::thread::scope(|scope| {
            let one = scope.spawn(start);
            let other = start();
            (one.join(), other)
        });
        let one = one.map_err(|_| "a start went down")?;
        for window in [&mut one?, &mut other?] {
            window.asks().map_err(|why| format!("{round}: {why}"))?;
        }
    }
    Ok(())
}

/// A window can be ended from outside at any moment: its engine is in the record before it
/// has answered, whichever way it was started.
#[cfg(any(windows, target_os = "linux"))]
fn is_noted_before_its_first_answer(name: &str, connect: Connect) -> TestResult {
    let place = Place::new(name)?;
    let waits = place.folder.0.join("waits");
    std::fs::write(&waits, "")?;
    let (noted, window) = std::thread::scope(|scope| {
        let window = scope.spawn(|| place.window(connect));
        // Shorter than the window waits for the first answer.
        let until = Instant::now() + PATIENCE / 2;
        while place.noted().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let noted = place.noted();
        // Only now can the engine answer, whatever was seen.
        let served = std::fs::remove_file(&waits);
        (noted, served.map(|()| window.join()))
    });
    let mut window = window?.map_err(|_| "the start went down")??;
    let answers = window.asks()?;
    let noted = noted.ok_or("the engine was started, and is in no record")?;
    assert_eq!(Some(noted.id), answers);
    Ok(())
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_stays_is_noted_before_its_first_answer() -> TestResult {
    is_noted_before_its_first_answer("not-yet-stays", Connect::Auto)
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_ends_with_its_window_is_noted_before_its_first_answer() -> TestResult {
    is_noted_before_its_first_answer("not-yet-own", Connect::Own)
}

/// Issue 228, point 3. The record names a process that lives, and another program's engine
/// has the folder: that one is not Kojast's own, and Quit would end neither.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_is_not_the_noted_process_is_not_called_kojasts_own() -> TestResult {
    let place = Place::new("not-the-noted")?;
    let mut theirs = Command::new(Place::program()?);
    theirs.args(["watch", "--root"]).arg(&place.root);
    let theirs = theirs.arg("--serve").stdin(Stdio::null()).spawn()?;
    place.saw(theirs.id())?;
    let until = Instant::now() + PATIENCE;
    while place.client().status(1).is_err() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let (ours, _input) = waits()?;
    started::note(
        &place.record,
        &place.root,
        ours.id(),
        None,
        kojast::PROTOCOL,
    )?;

    let mut window = place.window(Connect::Auto)?;
    assert_eq!(window.asks()?, Some(theirs.id()));
    assert_eq!(window.connected.engine.whose, Whose::Served);
    assert!(!window.stopper.stop(), "there is one that Quit would end");
    Ok(())
}

/// From now on an engine serves the folder of `place` that answers `status` without the number
/// of its process, as one built between two changes of the protocol did. It is made up, on a
/// thread, from the file and the answer of a real one that has ended. Only on Linux: the
/// standard library makes no pipe with a name on Windows.
#[cfg(target_os = "linux")]
fn serves_without_a_number(place: &Place) -> TestResult {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;

    let real = place.window(Connect::Auto)?;
    let said = place.client().status(1)?;
    let mut status: serde_json::Value = serde_json::from_slice(said.line())?;
    let fields = status.as_object_mut().ok_or("no fields")?;
    fields
        .remove("process")
        .ok_or("the real one has no number")?;
    real.stopper.stop();
    drop(real);

    let in_place = std::fs::read_dir(place.folder.0.join("s"))?;
    let file = in_place
        .filter_map(|item| Some(item.ok()?.path()))
        .find(|path| path.extension().is_some_and(|ending| ending == "engine"))
        .ok_or("the engine has left no file")?;
    let hello: serde_json::Value = serde_json::from_slice(&std::fs::read(&file)?)?;
    let held = std::fs::File::open(&file)?;
    held.lock()?;
    let socket = file.with_extension("sock");
    std::fs::remove_file(&socket)?;
    let socket = UnixListener::bind(socket)?;
    std::thread::spawn(move || {
        let _held = held;
        for client in socket.incoming() {
            let answer = || -> std::io::Result<()> {
                let mut client = client?;
                client.set_read_timeout(Some(TO_FIND))?;
                writeln!(client, "{hello}")?;
                BufReader::new(&client).read_line(&mut String::new())?;
                writeln!(client, "{status}")
            };
            // Dropped: the error of a client that has gone.
            drop(answer());
        }
    });
    Ok(())
}

/// The child that could not serve has ended: what answers is another engine.
#[test]
#[cfg(target_os = "linux")]
fn an_answer_without_a_process_number_is_not_taken_for_the_childs() -> TestResult {
    let place = Place::new("no-number")?;
    serves_without_a_number(&place)?;
    let stopper = Stopper::default();
    let (own, process, _) = Own::start(&Place::program()?, &place.root, &stopper, false)?;
    place.saw(process)?;
    let said = own.answers(&place.client(), process);
    assert!(said.is_err(), "another engine was taken for the child");
    Ok(())
}

/// The same through `connect`, where the record names that engine: it keeps its entry, so
/// that `--quit` still ends it.
#[test]
#[cfg(target_os = "linux")]
fn an_engine_without_a_process_number_keeps_its_entry_in_the_record() -> TestResult {
    let place = Place::new("keeps-its-entry")?;
    serves_without_a_number(&place)?;
    // Stands in for the process of that engine.
    let (engine, _input) = waits()?;
    started::note(
        &place.record,
        &place.root,
        engine.id(),
        None,
        kojast::PROTOCOL,
    )?;
    let noted = place.noted();
    assert!(noted.is_some(), "it is not noted");

    let window = place.window(Connect::Own);
    assert_eq!(place.noted(), noted, "the record names another");
    if let Ok(window) = window {
        let whose = window.connected.engine.whose.clone();
        assert!(!matches!(whose, Whose::Own { .. }), "{whose:?}");
    }
    Ok(())
}
