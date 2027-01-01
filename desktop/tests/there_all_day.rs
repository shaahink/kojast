//! The built window and the built engine, as a person starts them: one Kojast however often
//! it is started, its engine for the command line too, and the engine of a window that was
//! ended from outside, which the next window finds and may end.
//!
//! It opens windows and adds an icon, so it does nothing unless `KOJAST_HOSTED` is set, as
//! the job `window` of `desktop.yml` does on a machine that nobody uses. It ends only what
//! it has started.

use std::error::Error;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// A folder of the test's own with a tree to search, the settings and the engines' place.
struct Place {
    folder: PathBuf,
    /// Where windows are drawn on Linux, for nobody to see.
    display: Option<(Child, String)>,
}

impl Place {
    fn new() -> TestResult<Self> {
        let folder = std::env::temp_dir().join(format!("kojast-all-day-{}", std::process::id()));
        for below in ["tree/made up", "run"] {
            std::fs::create_dir_all(folder.join(below))?;
        }
        std::fs::write(folder.join("tree/made up/quarterly.txt"), "")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let only_mine = std::fs::Permissions::from_mode(0o700);
            std::fs::set_permissions(folder.join("run"), only_mine)?;
        }
        let display = if cfg!(unix) { Some(display()?) } else { None };
        Ok(Place { folder, display })
    }

    /// A program with the engines' place in this folder, so that it finds no engine but
    /// those of this test.
    fn program(&self, program: impl AsRef<OsStr>) -> Command {
        let mut command = Command::new(program);
        let run = self.folder.join("run");
        command.env("XDG_RUNTIME_DIR", &run);
        command.env("LOCALAPPDATA", &run);
        command.env_remove("WAYLAND_DISPLAY");
        if let Some((_, display)) = &self.display {
            command.env("DISPLAY", display);
        }
        command.stdin(Stdio::null());
        command
    }

    fn window(&self, args: &[&str]) -> TestResult<Child> {
        let mut command = self.program(env!("CARGO_BIN_EXE_kojast-desktop"));
        command.arg("--settings").arg(self.settings());
        command.arg("--engine").arg(engine()?);
        command.arg(self.folder.join("tree"));
        Ok(command.args(args).spawn()?)
    }

    fn settings(&self) -> PathBuf {
        self.folder.join("settings.json")
    }

    /// Asks the engine that serves, as a person does on the command line. `None`: none does.
    fn searched(&self, words: &str) -> TestResult<Option<String>> {
        let mut command = self.program(engine()?);
        let root = self.folder.join("tree");
        let output = command
            .args(["search", words, "--root"])
            .arg(root)
            .output()?;
        Ok(match output.status.code() {
            Some(0) => Some(String::from_utf8_lossy(&output.stdout).into_owned()),
            Some(3) => None,
            _ => return Err(format!("{output:?}").into()),
        })
    }

    /// The process of the engine that serves the tree, by what it says itself.
    fn engine_process(&self) -> Option<String> {
        let mut command = self.program(engine().ok()?);
        command.args(["status", "--root"]);
        // Dropped: why it could not be asked. Then there is none to end.
        let output = command.arg(self.folder.join("tree")).output().ok()?;
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        let (_, after) = said.split_once("process ")?;
        let number: String = after.chars().take_while(char::is_ascii_digit).collect();
        (!number.is_empty()).then_some(number)
    }

    /// Waits until the window's engine has the tree.
    fn is_found(&self) -> TestResult {
        let found = || {
            Ok(self
                .searched("quarterly")?
                .is_some_and(|all| all.contains("made up")))
        };
        wait_for(
            "the engine to have the tree",
            Duration::from_secs(60),
            found,
        )
    }

    /// A start beside one that runs: it ends by itself, with 0, and how long that took.
    fn second(&self, args: &[&str]) -> TestResult<Duration> {
        let began = Instant::now();
        let mut second = self.window(args)?;
        let ended = ended(&mut second, Duration::from_secs(10));
        if ended.is_err() {
            second.kill()?;
            second.wait()?;
        }
        ended?;
        Ok(began.elapsed())
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        // Dropped: the errors. What was left by a red test is ended as far as it can be.
        drop(self.second(&["--quit"]));
        // An engine that no record names, or that `--quit` could not end.
        if let Some(number) = self.engine_process() {
            let mut end = Command::new(if cfg!(windows) { "taskkill" } else { "kill" });
            end.args(if cfg!(windows) {
                ["/F", "/PID"]
            } else {
                ["-s", "KILL"]
            });
            drop(end.arg(number).status());
        }
        if let Some((display, _)) = &mut self.display {
            drop(display.kill());
            drop(display.wait());
        }
        drop(std::fs::remove_dir_all(&self.folder));
    }
}

/// Starts a display that nobody sees: the program, and the name it chose.
fn display() -> TestResult<(Child, String)> {
    let mut command = Command::new("Xvfb");
    command.args(["-displayfd", "1", "-screen", "0", "1280x800x24"]);
    let mut server = command.stdout(Stdio::piped()).spawn()?;
    let mut number = String::new();
    let out = server.stdout.take().ok_or("no output")?;
    BufReader::new(out).read_line(&mut number)?;
    Ok((server, format!(":{}", number.trim())))
}

/// The engine that was built in release into the folder the window was built into.
fn engine() -> TestResult<PathBuf> {
    let window = Path::new(env!("CARGO_BIN_EXE_kojast-desktop"));
    let target = window.ancestors().nth(2).ok_or("no target folder")?;
    let name = format!("kojast{}", std::env::consts::EXE_SUFFIX);
    Ok(target.join("release").join(name))
}

fn wait_for(what: &str, most: Duration, mut is_so: impl FnMut() -> TestResult<bool>) -> TestResult {
    let began = Instant::now();
    while !is_so()? {
        if began.elapsed() > most {
            return Err(format!("waited {most:?} for {what}").into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// Waits for a program to end by itself with 0.
fn ended(program: &mut Child, most: Duration) -> TestResult {
    wait_for("a program to end", most, || {
        Ok(program.try_wait()?.is_some())
    })?;
    let code = program.wait()?.code();
    if code == Some(0) {
        return Ok(());
    }
    Err(format!("it ended with {code:?}").into())
}

#[test]
fn one_kojast_however_often_it_is_started_and_its_engine_outlives_it() -> TestResult {
    if std::env::var_os("KOJAST_HOSTED").is_none() {
        return Ok(());
    }
    let place = Place::new()?;
    let log = place.folder.join("questions.log");
    let log_text = log.to_string_lossy().into_owned();
    let mut first = place.window(&["--timing-log", &log_text])?;
    // The engine of the window answers the command line too.
    place.is_found()?;
    // What ends one that a red test leaves behind has to find it.
    assert!(place.engine_process().is_some(), "its process is not named");

    // Asked to search, the second start hands it over and ends.
    let took = place.second(&["--search", "quarterly"])?;
    assert!(
        took < Duration::from_secs(2),
        "the second start took {took:?}"
    );
    let was_asked = || Ok(std::fs::read_to_string(&log)?.contains("quarterly"));
    wait_for("the first to search", Duration::from_secs(10), was_asked)?;
    assert!(first.try_wait()?.is_none(), "the first has ended");

    // Ended from outside, the window leaves its engine, and the next one may end it.
    first.kill()?;
    first.wait()?;
    assert!(place.searched("quarterly")?.is_some(), "the engine ended");
    let noted = std::fs::read_to_string(place.folder.join("engines.json"))?;
    let log = place.folder.join("questions of the next.log");
    let log_text = log.to_string_lossy().into_owned();
    let mut next = place.window(&["--timing-log", &log_text])?;
    // Until it is there, the start after it would be the first and this one the second.
    wait_for("the next window", Duration::from_secs(30), || {
        Ok(log.try_exists()?)
    })?;
    place.second(&["--show"])?;
    place.is_found()?;
    let now = std::fs::read_to_string(place.folder.join("engines.json"))?;
    assert_eq!(now, noted, "another engine was started");
    // Its first list came from that engine, which it then knows for its own.
    let has_list = || Ok(std::fs::read_to_string(&log)?.contains("\tlist\t"));
    wait_for("its first list", Duration::from_secs(30), has_list)?;
    place.second(&["--quit"])?;
    ended(&mut next, Duration::from_secs(20))?;
    assert_eq!(place.searched("quarterly")?, None, "an engine is left");

    // Where no window runs any more, `--quit` ends the engine that one has left: also one
    // that was to end with its window.
    let mut noted = noted;
    for args in [&[][..], &["--connect", "own"]] {
        let mut last = place.window(args)?;
        place.is_found()?;
        wait_for("the engine to be noted", Duration::from_secs(30), || {
            let now = std::fs::read_to_string(place.folder.join("engines.json"))?;
            let is_noted = now != noted && now.contains("began");
            if is_noted {
                noted = now;
            }
            Ok(is_noted)
        })?;
        last.kill()?;
        last.wait()?;
        assert!(place.searched("quarterly")?.is_some(), "the engine ended");
        place.second(&["--quit"])?;
        assert_eq!(place.searched("quarterly")?, None, "an engine is left");
    }
    Ok(())
}
