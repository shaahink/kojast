//! `kojast watch` as a program: how it begins, what it answers, and how it ends when
//! it cannot go on. Whether its index is right is proven by `cargo xtask churn` and
//! the tests in `xtask/src/churn.rs`.

use std::error::Error;
use std::process::Command;

type TestResult = Result<(), Box<dyn Error>>;

/// On these systems an error is the right answer until their feed is built. The task
/// that builds the feed replaces this test with the ones below.
#[cfg(not(target_os = "linux"))]
#[test]
fn it_says_that_it_is_not_built_for_this_system() -> TestResult {
    let output = Command::new(env!("CARGO_BIN_EXE_kojast"))
        .args(["watch", "--root"])
        .arg(std::env::temp_dir())
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let said = String::from_utf8(output.stderr)?;
    assert!(said.contains("not built for this system yet"), "{said}");
    Ok(())
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::fs;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Child, ChildStdin, ChildStdout, Stdio};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    struct Watch {
        folder: PathBuf,
        child: Child,
        commands: ChildStdin,
        answers: BufReader<ChildStdout>,
    }

    impl Watch {
        /// Watches the folder `root` in a new folder, with one file in it.
        fn start() -> Result<Self, Box<dyn Error>> {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("kojast-watch-{}-{n}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(folder.join("root"))?;
            fs::write(folder.join("root/file"), "x")?;
            let mut child = Command::new(env!("CARGO_BIN_EXE_kojast"))
                .args(["watch", "--root"])
                .arg(folder.join("root"))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?;
            let commands = child.stdin.take().ok_or("no input")?;
            let answers = child.stdout.take().ok_or("no output")?;
            let mut watch = Watch {
                folder,
                child,
                commands,
                answers: BufReader::new(answers),
            };
            assert!(watch.answer()?.starts_with(r#"{"watching":"#));
            Ok(watch)
        }

        fn root(&self) -> PathBuf {
            self.folder.join("root")
        }

        fn answer(&mut self) -> Result<String, Box<dyn Error>> {
            let mut line = String::new();
            self.answers.read_line(&mut line)?;
            Ok(line)
        }

        fn ask(&mut self, command: &str) -> Result<String, Box<dyn Error>> {
            writeln!(self.commands, "{command}")?;
            self.answer()
        }

        fn wait_for_state(&mut self, state: &str) -> TestResult {
            let start = Instant::now();
            loop {
                let status = self.ask("status")?;
                if status.contains(&format!(r#""state":"{state}""#)) {
                    return Ok(());
                }
                if start.elapsed() > Duration::from_secs(30) {
                    return Err(format!("never {state}: {status}").into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        fn error_when_it_ends(&mut self) -> Result<String, Box<dyn Error>> {
            let mut said = String::new();
            let errors = self.child.stderr.as_mut().ok_or("no errors")?;
            errors.read_to_string(&mut said)?;
            assert_eq!(self.child.wait()?.code(), Some(1), "{said}");
            Ok(said)
        }
    }

    impl Drop for Watch {
        fn drop(&mut self) {
            // It has often ended already.
            if let Err(e) = self.child.kill().and_then(|()| self.child.wait()) {
                eprintln!("could not end kojast watch: {e}");
            }
            let open = fs::Permissions::from_mode(0o700);
            for root in ["root", "moved"].map(|name| self.folder.join(name)) {
                if root.exists()
                    && let Err(e) = fs::set_permissions(root, open.clone())
                {
                    eprintln!("could not give access back: {e}");
                }
            }
            if let Err(e) = fs::remove_dir_all(&self.folder) {
                eprintln!("could not remove {:?}: {e}", self.folder);
            }
        }
    }

    #[test]
    fn it_answers_a_line_with_a_line_and_ends_with_its_input() -> TestResult {
        let mut watch = Watch::start()?;
        watch.wait_for_state("live")?;
        assert!(watch.ask("search FIL")?.contains(r#""path":"file""#));
        assert!(watch.ask("search nothing")?.contains(r#""results":[]"#));
        assert!(watch.ask("dance")?.contains("unknown command"));
        let output = Command::new("sh")
            .args(["-c", r#""$0" watch --root "$1" </dev/null"#])
            .arg(env!("CARGO_BIN_EXE_kojast"))
            .arg(watch.root())
            .output()?;
        assert!(output.status.success(), "{output:?}");
        Ok(())
    }

    #[test]
    fn a_root_that_goes_away_ends_it_with_an_error() -> TestResult {
        let change: [fn(&Path) -> std::io::Result<()>; 2] = [
            |root| fs::rename(root, root.with_file_name("moved")),
            |root| fs::remove_dir_all(root),
        ];
        for change in change {
            let mut watch = Watch::start()?;
            watch.wait_for_state("live")?;
            change(&watch.root())?;
            let said = watch.error_when_it_ends()?;
            assert!(said.contains("cannot keep watching"), "{said}");
        }
        Ok(())
    }

    /// A folder that cannot be watched must never look live. The root is the one that
    /// an ordinary user can bring into that state.
    #[test]
    fn a_root_that_cannot_be_watched_any_more_is_not_live() -> TestResult {
        let mut watch = Watch::start()?;
        watch.wait_for_state("live")?;
        fs::set_permissions(watch.root(), fs::Permissions::from_mode(0o000))?;
        watch.wait_for_state("degraded")?;
        assert!(watch.ask("search")?.contains(r#""status":"partial""#));
        Ok(())
    }
}
