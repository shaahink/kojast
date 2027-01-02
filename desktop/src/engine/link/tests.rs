//! The tests of `engine/link.rs`: what is done with an engine that was found. That one is
//! found at all is seen in `engine/tests.rs`, with the library's own.

use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

use kojast::Why;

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
        // One of its own: none that somebody else started, and that one is not ended.
        let then = what_to_do(Found::Answers, is_ours, Connect::Own);
        let refuses = Then::Refuse(TAKEN.into());
        assert_eq!(then, if is_ours { Then::Use } else { refuses });
        let none = Found::None("none".into());
        assert_eq!(
            what_to_do(none.clone(), is_ours, Connect::Auto),
            Then::Start {
                ends_other: false,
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
        to_serve: TO_SERVE,
    };
    for connect in [Connect::Auto, Connect::Own, Connect::Running] {
        let start = Start {
            root: std::env::temp_dir(),
            program: "no-such-program".into(),
            connect,
        };
        let why = super::connect(&start, &places, &Stopper::default(), &|_| {}).err();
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
    /// A window of it has said that it waits for another's engine.
    waited: std::sync::atomic::AtomicBool,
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
        Self::with_root(name, "root")
    }

    /// The same, whose folder to search has this name.
    fn with_root(name: &str, root: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let folder = Folder::new(name)?;
        // The library serves only in a folder that nobody else can enter.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&folder.0, std::fs::Permissions::from_mode(0o700))?;
        }
        let (root, record) = (folder.0.join(root), folder.0.join("engines.json"));
        std::fs::create_dir(&root)?;
        let places = Places {
            service: Ok(folder.0.join("s")),
            record: Some(record.clone()),
            to_serve: TO_SERVE,
        };
        Ok(Place {
            root,
            places,
            record,
            seen: Default::default(),
            waited: Default::default(),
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
        self.window_with(connect, Stopper::default())
    }

    /// The same, whose engine is held where the test can reach it.
    fn window_with(&self, connect: Connect, stopper: Stopper) -> Result<Window, String> {
        let start = Start {
            root: self.root.clone(),
            program: Self::program()?,
            connect,
        };
        let waits = |is| self.waited.store(is, std::sync::atomic::Ordering::SeqCst);
        // As the thread does.
        stopper.begin();
        let connected = super::connect(&start, &self.places, &stopper, &waits)?;
        if let Whose::Own { process, .. } = connected.engine.whose {
            self.saw(process)?;
        }
        Ok(Window { connected, stopper })
    }

    /// Starts an engine that is not Kojast's own. The number of its process, once it answers.
    fn serves_for_somebody_else(&self) -> Result<u32, Box<dyn std::error::Error>> {
        let mut theirs = Command::new(Self::program()?);
        theirs.args(["watch", "--root"]).arg(&self.root);
        let theirs = theirs.arg("--serve").stdin(Stdio::null()).spawn()?;
        self.saw(theirs.id())?;
        let until = Instant::now() + PATIENCE;
        while self.client().status(1).is_err() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(theirs.id())
    }

    /// Notes a program that waits as an engine of Kojast's own for the folder, one that does
    /// not answer. Its input is held as long as the test wants it to live.
    fn notes_one_that_never_answers(&self) -> Result<Option<ChildStdin>, std::io::Error> {
        let (child, input) = waits()?;
        started::note(&self.record, &self.root, child.id(), None, kojast::PROTOCOL)?;
        Ok(input)
    }

    /// Waits until a window of it says that it waits for another's engine.
    fn sees_a_wait(&self) -> bool {
        let is_so = || self.waited.load(std::sync::atomic::Ordering::SeqCst);
        let until = Instant::now() + PATIENCE / 2;
        while !is_so() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        is_so()
    }

    fn noted(&self) -> Option<Process> {
        started::living(&self.record, &self.root).into_iter().next()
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
    let theirs = place.serves_for_somebody_else()?;
    let (ours, _input) = waits()?;
    started::note(
        &place.record,
        &place.root,
        ours.id(),
        None,
        kojast::PROTOCOL,
    )?;

    let mut window = place.window(Connect::Auto)?;
    assert_eq!(window.asks()?, Some(theirs));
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
    let said = own.answers(&place.client(), process, TO_SERVE);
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

/// It is neither used nor ended, and the page says what can be done; with a record that does
/// not name it, and where there is no record, as for a second script.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_start_with_its_own_engine_has_none_beside_one_that_is_not_kojasts() -> TestResult {
    let mut place = Place::new("not-kojasts")?;
    let theirs = place.serves_for_somebody_else()?;
    for record in [Some(place.record.clone()), None] {
        place.places.record = record;
        let why = place.window(Connect::Own).err().ok_or("it has an engine")?;
        assert_eq!(why, TAKEN);
        let report = place.client().status(1)?.read()?;
        assert_eq!(report.process(), Some(theirs));
    }
    Ok(())
}

/// Two scripts, say: nobody could know the engine of the first as Kojast's own.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn of_two_windows_without_a_record_the_second_has_no_engine() -> TestResult {
    for connect in [Connect::Own, Connect::Auto] {
        let mut place = Place::new(&format!("no-record-{connect:?}"))?;
        place.places.record = None;
        let mut first = place.window(Connect::Own)?;
        let of_first = first.asks()?;
        // As one that found none at its first look, since both began at once.
        let start = Start {
            root: place.root.clone(),
            program: Place::program()?,
            connect,
        };
        let folder = place.folder.0.join("s");
        let second = start_one(
            &start,
            &folder,
            &place.places,
            &Stopper::default(),
            &|_| {},
            None,
        );
        assert_eq!(second.err().as_deref(), Some(TAKEN), "{connect:?}");
        assert_eq!(first.asks()?, of_first, "{connect:?}");
    }
    Ok(())
}

/// The folder was taken, so the start fails. What the record has of another process stays.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_start_that_failed_takes_only_its_own_entry_away() -> TestResult {
    let place = Place::new("only-its-own")?;
    place.serves_for_somebody_else()?;
    let (other, _input) = waits()?;
    started::note(
        &place.record,
        &place.root,
        other.id(),
        None,
        kojast::PROTOCOL,
    )?;
    let start = Start {
        root: place.root.clone(),
        program: Place::program()?,
        connect: Connect::Own,
    };
    let folder = place.folder.0.join("s");
    let failed = start_one(
        &start,
        &folder,
        &place.places,
        &Stopper::default(),
        &|_| {},
        None,
    );
    assert!(failed.is_err());
    let noted: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(&place.record)?)?;
    let noted: Vec<_> = noted.iter().map(|one| one["process"].as_u64()).collect();
    assert_eq!(noted, [Some(u64::from(other.id()))]);
    Ok(())
}

/// An engine is in the record before it serves, so another window can find it there and nobody
/// that answers. It is then on its way, and is not ended.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_on_its_way_in_another_window_is_waited_for() -> TestResult {
    let place = Place::new("on-its-way")?;
    let waits = place.folder.0.join("waits");
    std::fs::write(&waits, "")?;
    let (first, second) = std::thread::scope(|scope| {
        let first = scope.spawn(|| place.window(Connect::Auto));
        let until = Instant::now() + PATIENCE / 2;
        while place.noted().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let second = scope.spawn(|| place.window(Connect::Auto));
        // For the second to look. If it is later than this, it sees less and is right too.
        std::thread::sleep(Duration::from_millis(300));
        let served = std::fs::remove_file(&waits);
        served.map(|()| (first.join(), second.join()))
    })?;
    let mut first = first.map_err(|_| "the first went down")??;
    let mut second = second.map_err(|_| "the second went down")??;
    assert_eq!(first.asks()?, second.asks()?);
    assert!(matches!(first.connected.engine.whose, Whose::Own { .. }));
    assert!(matches!(
        second.connected.engine.whose,
        Whose::Earlier { .. }
    ));
    Ok(())
}

/// An engine can answer before the window that started it has written it down. That window
/// holds the record until then, and who finds the engine meanwhile waits for it.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_answers_before_it_is_noted_is_known_as_kojasts_own() -> TestResult {
    let place = Place::new("before-its-note")?;
    let held = started::hold(&place.record)?;
    let process = place.serves_for_somebody_else()?;
    let (noted, window) = std::thread::scope(|scope| {
        let window = scope.spawn(|| place.window(Connect::Own));
        // For the window to look. If it is later than this, it sees more and is right too.
        std::thread::sleep(Duration::from_millis(300));
        let noted = held.note(&place.root, process, None, kojast::PROTOCOL);
        drop(held);
        (noted, window.join())
    });
    noted?;
    let window = window.map_err(|_| "the start went down")??;
    assert_eq!(window.connected.engine.whose, Whose::Earlier { process });
    Ok(())
}

/// Issue 191, point 1. Each writer reads the record, adds its engine and writes it whole.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn two_that_note_an_engine_at_once_are_both_in_the_record() -> TestResult {
    let place = Place::new("two-writers")?;
    let (one, _input) = waits()?;
    let (other, _other_input) = waits()?;
    place.saw(one.id())?;
    place.saw(other.id())?;
    let roots = [place.folder.0.join("one"), place.folder.0.join("other")];
    for round in 0..50 {
        // Dropped: the error that there is none yet.
        drop(std::fs::remove_file(&place.record));
        let at_once = std::sync::Barrier::new(2);
        let note = |root: &Path, id: u32| {
            at_once.wait();
            started::note(&place.record, root, id, None, kojast::PROTOCOL)
        };
        let (first, second) = std::thread::scope(|scope| {
            let first = scope.spawn(|| note(&roots[0], one.id()));
            let second = note(&roots[1], other.id());
            (first.join(), second)
        });
        first.map_err(|_| "a writer went down")??;
        second?;
        let noted = started::all_living(&place.record);
        assert_eq!(noted.len(), 2, "round {round}: {noted:?}");
    }
    Ok(())
}

/// The lock of the record goes with the process that holds it, however that ends. While it
/// lives a writer gives up after a while: a start does not wait for ever.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_lock_whose_holder_was_ended_stops_nobody() -> TestResult {
    use std::io::{BufRead, BufReader};

    let place = Place::new("dead-holder")?;
    let (engine, _input) = waits()?;
    let note = || {
        started::note(
            &place.record,
            &place.root,
            engine.id(),
            None,
            kojast::PROTOCOL,
        )
    };
    let mut holder = Command::new(Place::program()?);
    holder
        .arg("holds")
        .arg(place.folder.0.join("engines.json.lock"));
    let mut holder = holder.stdout(Stdio::piped()).spawn()?;
    place.saw(holder.id())?;
    let mut line = String::new();
    let says = holder.stdout.take().ok_or("no output")?;
    BufReader::new(says).read_line(&mut line)?;
    assert_eq!(line.trim(), "held");
    let held = note().err().map(|e| e.kind());
    holder.kill()?;
    holder.wait()?;
    assert_eq!(held, Some(std::io::ErrorKind::TimedOut));
    note()?;
    assert_eq!(place.noted().map(|one| one.id), Some(engine.id()));
    Ok(())
}

/// "Start the engine again", in a window that uses one that was there: that one is ended, and
/// the window has a new one of its own.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn started_again_by_hand_an_engine_that_was_there_is_replaced() -> TestResult {
    let place = Place::new("by-hand")?;
    place.window(Connect::Auto)?.end_from_outside();
    let left = place.noted().ok_or("it is not noted")?;
    let uses = place.window(Connect::Own)?;
    let start = Start {
        root: place.root.clone(),
        program: Place::program()?,
        connect: Connect::Own,
    };
    drop(uses.connected);
    let mut again = super::connect(&start, &place.places, &uses.stopper, &|_| {})?;
    let Whose::Own { process, .. } = again.engine.whose else {
        unreachable!("{:?}", again.engine.whose);
    };
    place.saw(process)?;
    assert!(!left.lives(), "the one before goes on");
    let report = again.link.status(1).map_err(|lost| format!("{lost:?}"))?;
    assert_eq!(report.holds.process(), Some(process));
    Ok(())
}

/// Two windows at one record, and an engine that serves only after `needs`. The second finds
/// it in the record, where its own window still waits for it: it waits as long, does not end
/// it, and uses it then.
#[cfg(any(windows, target_os = "linux"))]
fn both_have_the_slow_engine(name: &str, connect: Connect, needs: Duration) -> TestResult {
    let place = Place::new(name)?;
    let waits = place.folder.0.join("waits");
    std::fs::write(&waits, "")?;
    let (noted, lived, served, first, second) = std::thread::scope(|scope| {
        let first = scope.spawn(|| place.window(connect));
        let until = Instant::now() + PATIENCE / 2;
        while place.noted().is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let noted = place.noted();
        let second = scope.spawn(|| place.window(connect));
        std::thread::sleep(needs);
        let lived = noted.as_ref().is_some_and(Process::lives);
        let served = std::fs::remove_file(&waits);
        (noted, lived, served, first.join(), second.join())
    });
    served?;
    let noted = noted.ok_or("the first's engine is not noted")?.id;
    let first = first.map_err(|_| "the first went down")?;
    let second = second.map_err(|_| "the second went down")?;
    let mut first = first.map_err(|why| format!("the first has none: {why}"))?;
    let mut second = second.map_err(|why| format!("the second has none: {why}"))?;
    assert!(
        lived,
        "the first's engine was ended while its window waited"
    );
    assert_eq!(first.asks()?, Some(noted), "the first");
    assert_eq!(second.asks()?, Some(noted), "the second");
    let has_said = place.waited.load(std::sync::atomic::Ordering::SeqCst);
    assert!(has_said, "nothing was said of the wait");
    Ok(())
}

/// Longer than the first look for an engine may take.
#[cfg(any(windows, target_os = "linux"))]
const SLOW: Duration = Duration::from_millis(4500);

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_slow_engine_is_left_to_its_window_and_used_by_a_second() -> TestResult {
    both_have_the_slow_engine("slow-auto", Connect::Auto, SLOW)
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_slow_engine_is_left_to_its_window_and_used_by_a_second_with_connect_own() -> TestResult {
    both_have_the_slow_engine("slow-own", Connect::Own, SLOW)
}

/// Twice as long: where the second had ended it, the first was left with none.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_very_slow_engine_leaves_neither_window_without_one() -> TestResult {
    both_have_the_slow_engine("very-slow-auto", Connect::Auto, SLOW * 2)
}

#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_very_slow_engine_leaves_neither_window_without_one_with_connect_own() -> TestResult {
    both_have_the_slow_engine("very-slow-own", Connect::Own, SLOW * 2)
}

/// Two windows started one each, and only one can serve the folder. The window that lost did
/// start an engine, and the one that it uses may be the younger.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_window_that_started_an_engine_and_lost_it_is_not_said_to_have_started_none() -> TestResult {
    let place = Place::new("started-and-lost")?;
    let _first = place.window(Connect::Own)?;
    // As one that found none at its first look, since both began at once.
    let start = Start {
        root: place.root.clone(),
        program: Place::program()?,
        connect: Connect::Own,
    };
    let folder = place.folder.0.join("s");
    let second = start_one(
        &start,
        &folder,
        &place.places,
        &Stopper::default(),
        &|_| {},
        None,
    )?;
    assert!(matches!(second.engine.whose, Whose::Earlier { .. }));

    let mut sought = crate::model::Search::new("kojast".into(), Connect::Own, String::new());
    sought.started = Some(start);
    let engine = crate::model::Engine {
        which: Some(second.engine),
        ..Default::default()
    };
    let said = crate::says::not_started_here(&sought, &engine);
    let said = said.map_or(String::new(), |said| said.join(" "));
    for untrue in ["did not start its engine", "had already started"] {
        assert!(!said.contains(untrue), "{said}");
    }
    Ok(())
}

/// The one number for both, short here. An engine that never serves: the window that started
/// it ends it then and has none; so does another that finds it in the record, and says the
/// same. One that is to start none ends none.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_never_serves_has_the_same_time_from_every_window() -> TestResult {
    let mut place = Place::new("never-serves")?;
    place.places.to_serve = Duration::from_millis(700);
    std::fs::write(place.folder.0.join("waits"), "")?;
    let of_first = place.window(Connect::Auto).err().ok_or("it has one")?;
    let begins = "The engine was started and does not answer: ";
    assert!(of_first.starts_with(begins), "{of_first}");

    for connect in [Connect::Running, Connect::Auto, Connect::Own] {
        let (one, _input) = waits()?;
        let (other, _other_input) = waits()?;
        for left in [&one, &other] {
            let (id, protocol) = (left.id(), kojast::PROTOCOL);
            started::note(&place.record, &place.root, id, None, protocol)?;
        }
        let left = started::living(&place.record, &place.root);
        assert_eq!(left.len(), 2, "{connect:?}");
        let began = Instant::now();
        let why = place.window(connect).err().ok_or("it has one")?;
        assert_eq!(why, of_first, "{connect:?}");
        assert!(began.elapsed() >= place.places.to_serve, "{connect:?}");
        for process in &left {
            assert_eq!(process.lives(), connect == Connect::Running, "{connect:?}");
            process.end()?;
            has_ended(process);
        }
    }
    Ok(())
}

/// Another folder is chosen, or Kojast quits, while a window waits for another's engine: the
/// thread is free at once, and nothing is ended or started.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_wait_for_anothers_engine_ends_when_the_window_wants_it_no_more() -> TestResult {
    let place = Place::new("not-wanted")?;
    let (theirs, _input) = waits()?;
    let id = theirs.id();
    started::note(&place.record, &place.root, id, None, kojast::PROTOCOL)?;
    for stops in [
        |stopper: &Stopper| _ = stopper.stop(),
        Stopper::stop_for_good,
    ] {
        let stopper = Stopper::default();
        place
            .waited
            .store(false, std::sync::atomic::Ordering::SeqCst);
        let (took, window) = std::thread::scope(|scope| {
            let window = scope.spawn(|| place.window_with(Connect::Auto, stopper.clone()));
            let until = Instant::now() + PATIENCE / 2;
            while !place.waited.load(std::sync::atomic::Ordering::SeqCst) && Instant::now() < until
            {
                std::thread::sleep(Duration::from_millis(5));
            }
            let stopped = Instant::now();
            stops(&stopper);
            let window = window.join();
            (stopped.elapsed(), window)
        });
        assert!(window.map_err(|_| "it went down")?.is_err());
        assert!(took < TO_SERVE / 2, "it was waited for: {took:?}");
        let noted = started::living(&place.record, &place.root);
        assert_eq!(noted.iter().map(|one| one.id).collect::<Vec<_>>(), [id]);
    }
    Ok(())
}

/// Two entries of one folder are usual for a moment, and the one that serves can be either.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_is_known_as_kojasts_own_by_any_entry_of_its_folder() -> TestResult {
    for serves_first in [true, false] {
        let place = Place::new(&format!("any-entry-{serves_first}"))?;
        let process = place.serves_for_somebody_else()?;
        let (other, _input) = waits()?;
        let ids = match serves_first {
            true => [process, other.id()],
            false => [other.id(), process],
        };
        for id in ids {
            started::note(&place.record, &place.root, id, None, kojast::PROTOCOL)?;
        }
        let window = place.window(Connect::Own)?;
        assert_eq!(window.connected.engine.whose, Whose::Earlier { process });
    }
    Ok(())
}

/// Holds the place of the engine of `place`, as one does that hangs: what it has left there
/// when it ended is held as its own process held it.
#[cfg(any(windows, target_os = "linux"))]
fn holds_the_place(place: &Place) -> Result<std::fs::File, Box<dyn std::error::Error>> {
    let in_place = std::fs::read_dir(place.folder.0.join("s"))?;
    let file = in_place
        .filter_map(|item| Some(item.ok()?.path()))
        .find(|path| path.extension().is_some_and(|ending| ending == "engine"))
        .ok_or("the engine has left no file")?;
    let mut open = std::fs::OpenOptions::new();
    open.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Others may read it and delete it, and not write it.
        open.share_mode(5);
    }
    let held = open.open(file)?;
    #[cfg(unix)]
    held.lock()?;
    Ok(held)
}

/// An engine of Kojast's own that holds its place and does not answer: it is ended when it has
/// had its time, a new one is started in its place, and the panel says so.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_hangs_is_ended_and_another_started_in_its_place() -> TestResult {
    let mut place = Place::new("hangs")?;
    place.places.to_serve = TO_FIND;
    let real = place.window(Connect::Auto)?;
    real.stopper.stop();
    drop(real);
    let held = holds_the_place(&place)?;
    let (hangs, _input) = waits()?;
    let id = hangs.id();
    started::note(&place.record, &place.root, id, None, kojast::PROTOCOL)?;
    let left = place.noted().ok_or("it is not noted")?;
    let (has_ended, window) = std::thread::scope(|scope| {
        let window = scope.spawn(|| place.window(Connect::Auto));
        // Its place goes with it.
        let until = Instant::now() + PATIENCE;
        while left.lives() && !window.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let has_ended = !left.lives();
        drop(held);
        (has_ended, window.join())
    });
    assert!(has_ended, "it runs on");
    let window = window.map_err(|_| "the start went down")??;
    assert!(matches!(window.connected.engine.whose, Whose::Own { .. }));
    let note = window.connected.engine.note.unwrap_or_default();
    assert!(note.ends_with("it was ended."), "{note}");
    // Its end is not seen by the wait, which is over by then.
    let of_another = place.waited.load(std::sync::atomic::Ordering::SeqCst);
    assert!(!of_another, "the new one is said to be another window's");
    Ok(())
}

/// Whoever holds the record and sees an engine that a window started finds its note, since
/// that window holds the record from before the start. The window is stopped between the two
/// by its own stopper, whose lock is held here by a look at a made-up engine.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn no_engine_is_seen_unnoted_while_nobody_holds_the_record() -> TestResult {
    let place = Place::new("unnoted")?;
    let start = Start {
        root: place.root.clone(),
        program: Place::program()?,
        connect: Connect::Auto,
    };
    let stopper = Stopper::default();
    let has_ended = || {
        std::thread::sleep(stopper::TO_END);
        true
    };
    stopper.hold(Held::Made(Box::new(has_ended)), true);
    let folder = place.folder.0.join("s");
    let (seen, window) = std::thread::scope(|scope| {
        let looks = scope.spawn(|| stopper.has_ended());
        // For the other to take its place. If it is later, this test sees less.
        std::thread::sleep(Duration::from_millis(100));
        let window =
            scope.spawn(|| start_one(&start, &folder, &place.places, &stopper, &|_| {}, None));
        let until = Instant::now() + PATIENCE;
        while place.client().status(1).is_err() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let held = started::hold(&place.record);
        let seen = held.map(|_held| place.noted());
        (seen, (looks.join(), window.join()).1)
    });
    let window = window.map_err(|_| "the start went down")??;
    let Whose::Own { process, .. } = window.engine.whose else {
        unreachable!("{:?}", window.engine.whose);
    };
    place.saw(process)?;
    assert_eq!(seen?.map(|one| one.id), Some(process), "it is not noted");
    Ok(())
}

/// What is ended when the time is up is a process that the record names for this folder, by
/// its number and its beginning: not one that the system has given the number since, not the
/// engine of another folder, and not one that the record does not name.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn when_the_time_is_up_only_a_process_that_the_record_names_is_ended() -> TestResult {
    let mut place = Place::new("only-the-named")?;
    place.places.to_serve = Duration::from_millis(700);
    let (ours, _input) = waits()?;
    let (renumbered, _input_2) = waits()?;
    let (of_another_folder, _input_3) = waits()?;
    let (unnamed, _input_4) = waits()?;
    for child in [&ours, &renumbered, &of_another_folder, &unnamed] {
        place.saw(child.id())?;
    }
    let (root, other) = (&place.root, &place.folder.0);
    for (root, child) in [
        (root, &ours),
        (root, &renumbered),
        (other, &of_another_folder),
    ] {
        started::note(&place.record, root, child.id(), None, kojast::PROTOCOL)?;
    }
    let text = std::fs::read_to_string(&place.record)?;
    let mut all: Vec<serde_json::Value> = serde_json::from_str(&text)?;
    for one in &mut all {
        if one["process"].as_u64() == Some(u64::from(renumbered.id())) {
            one["began"] = "another moment".into();
        }
    }
    std::fs::write(&place.record, serde_json::to_string(&all)?)?;

    let why = place
        .window(Connect::Auto)
        .err()
        .ok_or("it has an engine")?;
    assert!(why.contains("was started and does not answer"), "{why}");
    let lives = |child: &Child| Process::of(child.id()).map(|now| now.is_some_and(|p| p.lives()));
    assert!(!lives(&ours)?, "ours goes on");
    for child in [&renumbered, &of_another_folder, &unnamed] {
        assert!(lives(child)?, "another was ended");
    }
    Ok(())
}

/// The page says whose engine is waited for. Another window's ends during the wait, and this
/// window starts its own: from then on its page speaks of no other window.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn the_page_speaks_of_no_other_window_once_this_one_has_started_its_own_engine() -> TestResult {
    use crate::engine::{Thread, Wish};
    use crate::model::{Model, Phase, Search};
    use crate::{engine, message::Message, update::update};

    let place = Place::new("whose-is-waited-for")?;
    let waits_file = place.folder.0.join("waits");
    std::fs::write(&waits_file, "")?;
    let (theirs, _input) = waits()?;
    let id = theirs.id();
    started::note(&place.record, &place.root, id, None, kojast::PROTOCOL)?;
    let theirs = place.noted().ok_or("it is not noted")?;

    let start = Start {
        root: place.root.clone(),
        program: Place::program()?,
        connect: Connect::Auto,
    };
    let mut model = Model::new(
        Search::new("kojast".into(), Connect::Auto, String::new()),
        None,
    );
    (model.engine.phase, model.engine.start) = (Phase::Connecting, 1);
    model.search.started = Some(start.clone());
    let Thread { wishes, news, .. } =
        engine::start(Box::new(|| {}), Default::default(), place.places.clone());
    wishes.send(Wish::Start(1, start))?;
    // What the thread has told until now, or until `is_so`.
    let mut hears = |is_so: fn(&Model) -> bool| {
        let until = Instant::now() + PATIENCE / 2;
        while !is_so(&model) && Instant::now() < until {
            if let Ok((of, one)) = news.recv_timeout(Duration::from_millis(5)) {
                update(&mut model, Message::News(of, one), Instant::now());
            }
        }
        is_so(&model)
    };
    let of_another = hears(|model| model.engine.is_anothers);
    theirs.end()?;
    let until = Instant::now() + PATIENCE / 2;
    let is_own = |one: &Process| *one != theirs;
    while !place.noted().as_ref().is_some_and(is_own) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    let has_started = place.noted().as_ref().is_some_and(is_own);
    // What was told before the start is there by now: there is time for it nevertheless.
    let of_its_own = hears(|model| !model.engine.is_anothers);
    let is_there = std::fs::remove_file(&waits_file).is_ok()
        && hears(|model| model.engine.phase == Phase::Running);
    assert!(of_another, "nothing was said of the other window's engine");
    assert!(has_started, "this window started none");
    assert!(of_its_own, "its page still speaks of another window");
    assert!(is_there, "its engine is not there");
    Ok(())
}

/// The window stops its engine before each start: that is over with the next one. Quit is not:
/// then nothing is waited for, started or ended.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn a_stop_is_for_the_start_before_and_quit_for_every_one() -> TestResult {
    let mut place = Place::new("stopped-before")?;
    let stopper = Stopper::default();
    stopper.stop();
    place.window_with(Connect::Own, stopper)?.asks()?;

    place.places.to_serve = Duration::from_millis(700);
    let _input = place.notes_one_that_never_answers()?;
    let stopper = Stopper::default();
    stopper.stop_for_good();
    let why = place.window_with(Connect::Auto, stopper).err();
    let why = why.ok_or("it has an engine after Quit")?;
    assert!(why.contains("not wanted any more"), "{why}");
    assert_eq!(started::living(&place.record, &place.root).len(), 1);
    Ok(())
}

/// One number for both: the window that started an engine waits no less, and a second no less
/// and not a multiple of it.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn the_window_that_started_an_engine_and_a_second_wait_for_it_as_long() -> TestResult {
    let mut place = Place::new("as-long")?;
    let time = Duration::from_secs(3);
    place.places.to_serve = time;
    std::fs::write(place.folder.0.join("waits"), "")?;
    let began = Instant::now();
    assert!(place.window(Connect::Auto).is_err());
    let of_first = began.elapsed();
    assert!(of_first >= time, "the first: {of_first:?}");

    let _input = place.notes_one_that_never_answers()?;
    let began = Instant::now();
    assert!(place.window(Connect::Running).is_err());
    let of_second = began.elapsed();
    let is_it = (time..time * 5 / 2).contains(&of_second);
    assert!(is_it, "the second: {of_second:?}");
    Ok(())
}

/// The place of an engine is held by one that says nothing. Is it noted, it has its time, as
/// one on its way: longer than one that nobody noted, which is not waited for so long.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_cannot_be_asked_has_its_time_only_if_it_is_noted() -> TestResult {
    let mut place = Place::new("cannot-be-asked")?;
    let real = place.window(Connect::Auto)?;
    real.stopper.stop();
    drop(real);
    let _held = holds_the_place(&place)?;
    let began = Instant::now();
    assert!(place.window(Connect::Auto).is_err());
    let unnoted = began.elapsed();
    assert!(unnoted < TO_SERVE * 3 / 5, "not noted: {unnoted:?}");

    // More than two looks of 3 seconds.
    place.places.to_serve = Duration::from_secs(8);
    let _input = place.notes_one_that_never_answers()?;
    let began = Instant::now();
    assert!(place.window(Connect::Running).is_err());
    let noted = began.elapsed();
    assert!(noted >= place.places.to_serve, "noted: {noted:?}");
    Ok(())
}

/// Another window gave up and a third started one: that one has all of its time.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_is_noted_during_the_wait_has_its_own_time() -> TestResult {
    let mut place = Place::new("its-own-time")?;
    let time = Duration::from_secs(4);
    place.places.to_serve = time;
    let _input = place.notes_one_that_never_answers()?;
    let (is_waiting, later, window) = std::thread::scope(|scope| {
        let window = scope.spawn(|| {
            let window = place.window(Connect::Running);
            (window.is_err(), Instant::now())
        });
        let is_waiting = place.sees_a_wait();
        std::thread::sleep(time / 4);
        let later = (Instant::now(), place.notes_one_that_never_answers());
        (is_waiting, later, window.join())
    });
    assert!(is_waiting, "it did not wait");
    let (noted_at, later) = later;
    let _later_input = later?;
    let (has_none, ended_at) = window.map_err(|_| "the start went down")?;
    assert!(has_none);
    let waited = ended_at.saturating_duration_since(noted_at);
    assert!(waited >= time, "{waited:?}");
    Ok(())
}

/// The other window's engine has ended, and its place is still held: no engine of another
/// window is waited for any more, and the page does not say so.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn that_another_windows_engine_has_ended_is_told_during_the_wait() -> TestResult {
    let mut place = Place::new("told-of-its-end")?;
    let real = place.window(Connect::Auto)?;
    real.stopper.stop();
    drop(real);
    let _held = holds_the_place(&place)?;
    let _input = place.notes_one_that_never_answers()?;
    place.places.to_serve = Duration::from_secs(8);
    let (is_waiting, ended, window) = std::thread::scope(|scope| {
        // It starts none, so it has nothing to say of one of its own.
        let window = scope.spawn(|| place.window(Connect::Running).is_err());
        let is_waiting = place.sees_a_wait();
        let ended = place.noted().map(|theirs| theirs.end());
        (is_waiting, ended, window.join())
    });
    ended.ok_or("it is not noted")??;
    assert!(is_waiting, "it did not wait");
    assert!(window.map_err(|_| "the start went down")?);
    let is_said = place.waited.load(std::sync::atomic::Ordering::SeqCst);
    assert!(!is_said, "it is still said to be waited for");
    Ok(())
}

/// Issue 228, point 2. The window draws on the thread that asks these three, while the
/// engine's own thread waits for an engine to end. This one is made up: a look at it lasts
/// until the test lets go. So nothing here depends on how long anything takes: who waits for
/// that look waits for the test, and the test waits for them first.
#[test]
fn the_window_does_not_wait_for_the_end_of_an_engine() -> TestResult {
    use std::sync::mpsc::channel;

    let (looks, is_looked_at) = channel();
    let (holds, let_go) = channel::<()>();
    let stopper = Stopper::default();
    let has_ended = move || {
        // Dropped: nothing. The test holds the other end for as long as it runs.
        _ = looks.send(());
        // The error is that the test has let go.
        let_go.recv().is_err()
    };
    stopper.hold(Held::Made(Box::new(has_ended)), true);
    let (is_waited_for, has_gone_on) = std::thread::scope(|scope| {
        scope.spawn(|| stopper.settle());
        let is_waited_for = is_looked_at.recv_timeout(PATIENCE);
        let (says, said) = channel();
        let window = &stopper;
        scope.spawn(move || {
            window.stays();
            window.stop();
            window.stop_for_good();
            // Dropped: the error that the test has given up.
            _ = says.send(());
        });
        let has_gone_on = said.recv_timeout(PATIENCE);
        // Before the scope ends, which waits for both.
        drop(holds);
        (is_waited_for, has_gone_on)
    });
    is_waited_for.map_err(|_| "nobody waits for the engine")?;
    has_gone_on.map_err(|_| "the window waits until the engine has ended")?;
    Ok(())
}

/// Issue 228, point 1. What the library says of an engine of another protocol, and of a folder
/// for which no engine runs yet, names the folder. This one is called as the words by which
/// the first is known.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_is_started_for_a_folder_that_is_named_like_an_error() -> TestResult {
    is_started_in(
        "like-an-error",
        "minutes of the protocol and notes",
        TO_FIND,
    )
}

/// Starts an engine for a folder called `root`, which serves only when the window has given
/// up, or after `waits_for`.
#[cfg(any(windows, target_os = "linux"))]
fn is_started_in(name: &str, root: &str, waits_for: Duration) -> TestResult {
    let place = Place::with_root(name, root)?;
    let waits = place.folder.0.join("waits");
    std::fs::write(&waits, "")?;
    let (served, window) = std::thread::scope(|scope| {
        let window = scope.spawn(|| place.window(Connect::Auto));
        // For the window to ask before the engine serves, and to give up if it does. If it is
        // later than this, this test sees less and is right too.
        let until = Instant::now() + waits_for;
        while !window.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        (std::fs::remove_file(&waits), window.join())
    });
    served?;
    let mut window = window.map_err(|_| "the start went down")??;
    window.asks()?.ok_or("it does not name its process")?;
    Ok(())
}

/// Ends an engine of `place`, writes `text` into the file it has left and holds that, as one
/// does that says so.
#[cfg(any(windows, target_os = "linux"))]
fn says_of_itself(place: &Place, text: &str) -> Result<std::fs::File, Box<dyn std::error::Error>> {
    // Not by a window, which the words could keep from starting one.
    let real = Process::of(place.serves_for_somebody_else()?)?.ok_or("it has gone")?;
    real.end()?;
    has_ended(&real);
    let in_place = std::fs::read_dir(place.folder.0.join("s"))?;
    let file = in_place
        .filter_map(|item| Some(item.ok()?.path()))
        .find(|path| path.extension().is_some_and(|ending| ending == "engine"));
    let file = file.ok_or("the engine has left no file")?;
    // The system lets go of an engine's files a moment after its end.
    let until = Instant::now() + TO_SEE_ITS_END;
    while let Err(e) = std::fs::write(&file, text) {
        if Instant::now() >= until {
            return Err(e.into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    holds_the_place(place)
}

/// The same in the first look: an engine that cannot be asked for another reason, where the
/// path that the library names with the reason has the words.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_that_is_not_understood_is_not_called_one_of_another_version() -> TestResult {
    let place = Place::new("a of the protocol and b")?;
    let _held = says_of_itself(&place, &format!(r#"{{"protocol":{}}}"#, kojast::PROTOCOL))?;
    let why = place.window(Connect::Running).err();
    let why = why.ok_or("it has an engine")?;
    assert!(why.contains("is not understood"), "{why}");
    assert!(!why.contains("of another version"), "{why}");
    Ok(())
}

/// One that is of another protocol is known as that, by the library's own words, whatever its
/// folder and the file that it holds are called.
#[test]
#[cfg(any(windows, target_os = "linux"))]
fn an_engine_of_another_protocol_is_known_by_the_words_of_the_library() -> TestResult {
    let place = Place::with_root(
        "c of the protocol and d",
        "minutes of the protocol and notes",
    )?;
    let _held = says_of_itself(&place, r#"{"protocol":99,"version":"9.8.7"}"#)?;
    let why = place.window(Connect::Running).err();
    let why = why.ok_or("it has an engine")?;
    assert!(why.starts_with("An engine of another version"), "{why}");
    assert!(
        why.contains("version 99 ") && why.contains("9.8.7"),
        "{why}"
    );
    Ok(())
}

/// A name can have quotation marks and, on Linux, backslashes before them.
#[test]
fn no_name_of_a_folder_makes_an_engine_one_of_another_version() {
    let words = "speaks version 3 of the protocol and is kojast 9";
    for name in [
        words.to_string(),
        format!("a\" {words} \"b"),
        format!("a\\\" {words} \\\"b"),
        format!("{words}\\"),
    ] {
        let of = |rest: &str| Why::Failed(format!("the engine of {name:?} {rest}"));
        assert!(!look::is_of_another(&of("may not be asked")), "{name}");
        assert!(look::is_of_another(&of(words)), "{name}");
    }
}

/// Names that `{:?}` marks inside its quotation marks: with such marks of their own, and with a
/// backslash at the end, before the mark that closes them. All have the words.
#[cfg(target_os = "linux")]
const MARKED: [&str; 4] = [
    r#"a" of the protocol and b"#,
    r#"a\" of the protocol and \"b"#,
    r"a of the protocol and b\",
    r#"" of the protocol and \"#,
];

/// The engine of such a folder, which the system does not let this program ask: the library
/// names the folder and the reason.
#[test]
#[cfg(target_os = "linux")]
fn a_folder_with_marks_in_its_name_makes_no_engine_one_of_another_version() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    for (at, name) in MARKED.into_iter().enumerate() {
        let place = Place::with_root(&format!("marks-{at}"), name)?;
        place.serves_for_somebody_else()?;
        for item in std::fs::read_dir(place.folder.0.join("s"))? {
            let path = item?.path();
            if path.extension().is_some_and(|ending| ending == "sock") {
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000))?;
            }
        }
        let why = place.window(Connect::Running).err();
        let why = why.ok_or("it has an engine")?;
        assert!(why.contains("may not be asked by this program"), "{why}");
        assert!(!why.contains("of another version"), "{why}");
    }
    Ok(())
}

/// The words in such a name do not keep its engine from being started.
#[test]
#[cfg(target_os = "linux")]
fn an_engine_is_started_for_a_folder_with_marks_in_its_name() -> TestResult {
    for (at, name) in MARKED.into_iter().enumerate() {
        is_started_in(&format!("marks-start-{at}"), name, TO_FIND / 3)?;
    }
    Ok(())
}

/// Nor do marks in a path hide the words that are the library's own.
#[test]
#[cfg(target_os = "linux")]
fn marks_in_a_name_hide_no_engine_of_another_protocol() -> TestResult {
    for name in [r#"a" b"#, r#"a\" b"#, r#"a\\" b\"#] {
        let place = Place::new(name)?;
        let _held = says_of_itself(&place, r#"{"protocol":99,"version":"9.8.7"}"#)?;
        let why = place.window(Connect::Running).err();
        let why = why.ok_or("it has an engine")?;
        assert!(why.starts_with("An engine of another version"), "{why}");
    }
    Ok(())
}
