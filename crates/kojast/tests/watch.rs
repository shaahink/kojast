//! `kojast watch` as a program: how it begins, what it answers, and how it ends when
//! it cannot go on. Whether its index is right is proven by `cargo xtask churn` and
//! the tests in `xtask/src/churn.rs`.

use std::error::Error;
use std::process::Command;

type TestResult = Result<(), Box<dyn Error>>;

#[cfg(any(target_os = "linux", windows))]
mod on_a_real_tree {
    use super::*;
    use std::fs;
    use std::io::{BufRead, BufReader, Read, Write};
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
            let folder = new_folder()?;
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
            let start = Instant::now();
            while self.child.try_wait()?.is_none() {
                if start.elapsed() > Duration::from_secs(30) {
                    return Err("it does not end".into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            let mut said = String::new();
            let errors = self.child.stderr.as_mut().ok_or("no errors")?;
            errors.read_to_string(&mut said)?;
            assert_eq!(self.child.wait()?.code(), Some(1), "{said}");
            Ok(said)
        }
    }

    fn new_folder() -> std::io::Result<PathBuf> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("kojast-watch-{}-{n}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(folder.join("root"))?;
        fs::write(folder.join("root/file"), "x")?;
        Ok(folder)
    }

    #[cfg(target_os = "linux")]
    fn set_listable(folder: &Path, listable: bool) -> TestResult {
        use std::os::unix::fs::PermissionsExt;
        let mode = if listable { 0o700 } else { 0o000 };
        Ok(fs::set_permissions(
            folder,
            fs::Permissions::from_mode(mode),
        )?)
    }

    /// S-1-1-0 is "Everyone" in any language; RD is the right to list a folder.
    #[cfg(windows)]
    fn set_listable(folder: &Path, listable: bool) -> TestResult {
        let change = match listable {
            true => ["/remove:d", "*S-1-1-0"],
            false => ["/deny", "*S-1-1-0:(RD)"],
        };
        let output = Command::new("icacls").arg(folder).args(change).output()?;
        match output.status.success() {
            true => Ok(()),
            false => Err(format!("icacls: {output:?}").into()),
        }
    }

    impl Drop for Watch {
        fn drop(&mut self) {
            // It has often ended already.
            if let Err(e) = self.child.kill().and_then(|()| self.child.wait()) {
                eprintln!("could not end kojast watch: {e}");
            }
            for root in ["root", "moved"].map(|name| self.folder.join(name)) {
                if root.exists()
                    && let Err(e) = set_listable(&root, true)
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
        let output = Command::new(env!("CARGO_BIN_EXE_kojast"))
            .args(["watch", "--root"])
            .arg(watch.root())
            .stdin(Stdio::null())
            .output()?;
        assert!(output.status.success(), "{output:?}");
        Ok(())
    }

    #[test]
    fn a_root_that_goes_away_ends_it_with_an_error() -> TestResult {
        let change: [fn(&Path) -> std::io::Result<()>; 3] = [
            |root| fs::rename(root, root.with_file_name("moved")),
            |root| {
                fs::rename(root, root.with_file_name("moved"))?;
                fs::create_dir(root) // Another folder, whose changes are not seen.
            },
            |root| fs::remove_dir_all(root),
        ];
        for change in change {
            let mut watch = Watch::start()?;
            watch.wait_for_state("live")?;
            change(&watch.root())?;
            // Linux reports this, and the program ends by itself. Windows does not
            // report a move. It is found out before the next answer, so there is none.
            #[cfg(windows)]
            {
                if let Err(e) = writeln!(watch.commands, "search")
                    && e.kind() != std::io::ErrorKind::BrokenPipe
                {
                    return Err(e.into());
                }
                assert_eq!(watch.answer()?, "");
            }
            let said = watch.error_when_it_ends()?;
            assert!(said.contains("cannot keep watching"), "{said}");
        }
        Ok(())
    }

    /// The program is stopped meanwhile, so it learns of the move only when there is
    /// another folder in the place of the root.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_root_that_was_replaced_before_it_was_noticed_ends_it_with_an_error() -> TestResult {
        let mut watch = Watch::start()?;
        watch.wait_for_state("live")?;
        let program = watch.child.id().to_string();
        let signal = |name: &str| Command::new("kill").args([name, &program]).status();
        assert!(signal("-STOP")?.success());
        fs::rename(watch.root(), watch.folder.join("moved"))?;
        fs::create_dir(watch.root())?;
        assert!(signal("-CONT")?.success());
        let said = watch.error_when_it_ends()?;
        assert!(said.contains("cannot keep watching"), "{said}");
        Ok(())
    }

    /// Linux says nothing when a folder above the root is moved. Windows refuses such a
    /// move while the root is watched.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_root_that_moves_with_the_folder_above_it_ends_it_with_an_error() -> TestResult {
        let mut watch = Watch::start()?;
        watch.wait_for_state("live")?;
        let elsewhere = watch.folder.with_extension("moved");
        fs::rename(&watch.folder, &elsewhere)?;
        let answer = watch.ask("status");
        fs::rename(&elsewhere, &watch.folder)?;
        assert_eq!(answer?, "");
        let said = watch.error_when_it_ends()?;
        assert!(said.contains("cannot keep watching"), "{said}");
        Ok(())
    }

    /// A folder that cannot be watched must never look live. The root is the one that
    /// an ordinary user can bring into that state.
    #[test]
    fn a_root_that_cannot_be_listed_any_more_is_not_live() -> TestResult {
        let mut watch = Watch::start()?;
        watch.wait_for_state("live")?;
        set_listable(&watch.root(), false)?;
        watch.wait_for_state("degraded")?;
        let answer = watch.ask("search")?;
        assert!(answer.contains(r#""status":"partial""#), "{answer}");
        assert!(answer.contains(r#""results":[]"#), "{answer}");
        Ok(())
    }

    /// Linux does not notice this, see `TRACKER.md`.
    #[cfg(windows)]
    #[test]
    fn a_root_that_can_be_listed_again_is_live_again() -> TestResult {
        let mut watch = Watch::start()?;
        watch.wait_for_state("live")?;
        set_listable(&watch.root(), false)?;
        watch.wait_for_state("degraded")?;
        fs::write(watch.root().join("meanwhile"), "x")?;
        set_listable(&watch.root(), true)?;
        watch.wait_for_state("live")?;
        let answer = watch.ask("search")?;
        assert!(answer.contains(r#""path":"file""#), "{answer}");
        assert!(answer.contains(r#""path":"meanwhile""#), "{answer}");
        Ok(())
    }

    /// The thread that reads the feed is held up: it records into a pipe that nobody
    /// empties. Meanwhile more happens than the system keeps, so changes are certain to
    /// be lost. Once the index says it is live again, it must be right.
    #[cfg(windows)]
    #[test]
    fn after_an_overflow_the_index_is_read_again_and_right() -> TestResult {
        struct Folder(PathBuf);
        impl Drop for Folder {
            fn drop(&mut self) {
                if let Err(e) = fs::remove_dir_all(&self.0) {
                    eprintln!("could not remove {:?}: {e}", self.0);
                }
            }
        }
        let folder = Folder(new_folder()?);
        let root = folder.0.join("root");
        fs::create_dir_all(root.join(r"a\b"))?;
        fs::write(root.join(r"a\b\deep"), "x")?;
        let (mut record, record_end) = std::io::pipe()?;
        let record_end = fs::File::from(std::os::windows::io::OwnedHandle::from(record_end));
        let (commands_end, mut commands) = std::io::pipe()?;
        let (answers, mut answers_end) = std::io::pipe()?;
        let mut answers = BufReader::new(answers);
        let watched = root.clone();
        let watch = std::thread::spawn(move || {
            let commands = BufReader::new(commands_end);
            let ended = kojast::watch(&watched, Some(record_end), commands, &mut answers_end);
            ended.map_err(|e| e.to_string())
        });
        let mut ask = |command: &str| -> Result<serde_json::Value, Box<dyn Error>> {
            if !command.is_empty() {
                writeln!(commands, "{command}")?;
            }
            let mut line = String::new();
            answers.read_line(&mut line)?;
            Ok(serde_json::from_str(&line)?)
        };
        ask("")?;
        let start = Instant::now();
        while ask("status")?["state"] != "live" {
            assert!(start.elapsed() < Duration::from_secs(30));
        }

        for n in 0..1000 {
            let name = root.join(format!("{n}{}", "n".repeat(200)));
            fs::create_dir(&name)?;
            fs::remove_dir(&name)?;
        }
        fs::rename(root.join("a"), root.join("c"))?;
        fs::remove_file(root.join("file"))?;
        fs::write(root.join("unseen"), "12345")?;
        assert_eq!(ask("status")?["lost"], 0, "the reader was not held up");
        let drain = std::thread::spawn(move || std::io::copy(&mut record, &mut std::io::sink()));

        let start = Instant::now();
        loop {
            let status = ask("status")?;
            if status["lost"] != 0 && status["state"] == "live" {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(30), "{status}");
        }
        let answer = ask("search")?;
        let results = answer["results"].as_array().ok_or("no results")?;
        let paths: Vec<_> = results.iter().map(|row| row["path"].as_str()).collect();
        let expected = ["c", r"c\b", r"c\b\deep", "unseen"];
        assert_eq!(paths, expected.map(Some));

        // The feed goes on.
        fs::write(root.join("later"), "x")?;
        let start = Instant::now();
        while ask("search later")?["results"].as_array().map(Vec::len) != Some(1) {
            assert!(start.elapsed() < Duration::from_secs(30));
        }
        drop(ask);
        drop(commands);
        watch.join().map_err(|_| "it panicked")??;
        drop(folder);
        // Gone with its folder, so the thread that read the feed has ended too.
        drain.join().map_err(|_| "it panicked")??;
        Ok(())
    }
}
