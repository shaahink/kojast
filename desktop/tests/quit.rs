//! What a start with `--quit` ends with where no window runs: 0 only if no engine of
//! Kojast's is left. The built program is started without a display, so that it could open no
//! window, and with every folder that it reads in one of the test's own. On Linux, where an
//! end can be made to fail without a right that one has not.
#![cfg(target_os = "linux")]

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// A folder of the test's own, which goes with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> TestResult<Self> {
        let folder = std::env::temp_dir().join(format!("kojast-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder)?;
        Ok(Folder(folder))
    }

    /// Starts `kojast-desktop --quit` with its settings here.
    fn quit(&self, change: impl FnOnce(&mut Command)) -> TestResult<Output> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kojast-desktop"));
        command.arg("--settings").arg(self.0.join("settings.json"));
        command.arg("--quit").stdin(Stdio::null());
        command.env("XDG_RUNTIME_DIR", &self.0);
        command.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
        change(&mut command);
        Ok(command.output()?)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // Dropped: the error. What is left is in the system's temporary folder.
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// When the process `id` began, as the record of engines has it.
fn began(id: u32) -> TestResult<String> {
    let stat = std::fs::read_to_string(Path::new("/proc").join(id.to_string()).join("stat"))?;
    let after_name = stat.rsplit_once(')').ok_or("no name")?.1;
    let ticks = after_name.split_whitespace().nth(19).ok_or("no ticks")?;
    let run = std::fs::read_to_string("/proc/sys/kernel/random/boot_id")?;
    Ok(format!("{}:{ticks}", run.trim()))
}

/// A program that waits for a line stands in for the engine. The first `--quit` finds no
/// `sh` on its `PATH`, and with it no way to end a process.
#[test]
fn a_quit_that_could_not_end_an_engine_ends_with_1() -> TestResult {
    let folder = Folder::new("quit-code")?;
    let mut waits = Command::new("sh");
    let mut engine = waits
        .args(["-c", "read line"])
        .stdin(Stdio::piped())
        .spawn()?;
    let id = engine.id();
    let record = serde_json::json!([{
        "root": "/made up", "process": id, "began": began(id)?, "version": null, "protocol": 1,
    }]);
    std::fs::write(folder.0.join("engines.json"), record.to_string())?;

    let refused = folder.quit(|command| _ = command.env("PATH", &folder.0))?;
    let lives = engine.try_wait()?.is_none();
    let ended = folder.quit(|_| ())?;
    // Its input ends here, and so does it, whatever became of it before.
    drop(engine.stdin.take());
    engine.wait()?;
    assert!(lives, "it was ended without a way to end it");
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        said.contains(&format!("process {id}: it still runs")),
        "{said}"
    );
    assert_eq!(ended.status.code(), Some(0), "{ended:?}");
    Ok(())
}

/// Nobody can know then whether a window runs.
#[test]
fn a_quit_that_cannot_look_for_a_window_ends_with_1() -> TestResult {
    let folder = Folder::new("quit-blind")?;
    let blind = folder.quit(|command| _ = command.env_remove("XDG_RUNTIME_DIR"))?;
    assert_eq!(blind.status.code(), Some(1), "{blind:?}");
    let said = String::from_utf8_lossy(&blind.stderr).into_owned();
    assert!(said.contains("nothing was ended"), "{said}");
    Ok(())
}
