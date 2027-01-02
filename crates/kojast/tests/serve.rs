//! `kojast watch --serve` and `kojast search` as two programs. What clients can do to an
//! engine is tested in `src/serve/tests.rs`, where the bounds are parameters.
//!
//! Each test has a folder of its own for the engines of "this user", so it neither sees
//! nor disturbs an engine that really runs.
#![cfg(any(target_os = "linux", windows))]

mod answers;
mod denied;
mod forms;

use std::error::Error;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use answers::Answers;
use serde_json::{Value, json};

type Fallible<T> = Result<T, Box<dyn Error>>;
type TestResult = Fallible<()>;

/// How long an engine may take to scan and settle, or to end. An answer has a limit of its
/// own, in `answers`.
const TO_SETTLE: Duration = Duration::from_secs(60);

#[cfg(windows)]
const PLACE: &str = "LOCALAPPDATA";
#[cfg(target_os = "linux")]
const PLACE: &str = "XDG_RUNTIME_DIR";

/// A user's home for one test, with two roots in it. Removed when dropped.
struct Home(PathBuf);

impl Home {
    fn new() -> Fallible<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let home = loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("kojast-two-{}-{n}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            match fs::create_dir(&folder) {
                // Left from a stopped run whose process had the same number.
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                made => break made.map(|()| Home(folder))?,
            }
        };
        for folder in ["run", "one/sub", "two"] {
            fs::create_dir_all(home.0.join(folder))?;
        }
        fs::write(home.0.join("one/first file"), "x")?;
        fs::write(home.0.join("two/second file"), "12345")?;
        #[cfg(unix)]
        set_mode(&home.0.join("run"), 0o700)?;
        Ok(home)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kojast"));
        command.env(PLACE, self.path("run"));
        command
    }

    fn search(&self, query: &str, root: Option<&Path>, more: &[&str]) -> Fallible<Output> {
        let mut command = self.command();
        command.args(["search", query]).args(more);
        if let Some(root) = root {
            command.arg("--root").arg(root);
        }
        Ok(command.output()?)
    }

    fn status(&self, root: Option<&Path>, more: &[&str]) -> Fallible<Output> {
        let mut command = self.command();
        command.arg("status").args(more);
        if let Some(root) = root {
            command.arg("--root").arg(root);
        }
        Ok(command.output()?)
    }

    /// An engine that serves, given an input that stays open.
    fn serve(&self, root: &Path) -> Fallible<Engine> {
        Engine::start(self, root, Stdio::piped())
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {:?}: {e}", self.0);
        }
    }
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

struct Engine {
    child: Child,
    answers: Answers,
    hello: String,
}

impl Engine {
    /// Returns when it has said its first line or has ended without.
    fn start(home: &Home, root: &Path, input: Stdio) -> Fallible<Self> {
        let mut command = home.command();
        command.args(["watch", "--serve", "--root"]).arg(root);
        let mut child = command
            .stdin(input)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let answers = child.stdout.take().ok_or("no output")?;
        let mut engine = Engine {
            child,
            answers: Answers::of(answers),
            hello: String::new(),
        };
        engine.hello = engine.answers.next()?.unwrap_or_default();
        Ok(engine)
    }

    #[track_caller]
    fn assert_serves(&mut self) {
        let why = self.hello.is_empty().then(|| self.end());
        assert!(why.is_none(), "it does not serve: {why:?}");
    }

    fn tell(&mut self, line: &str) -> Fallible<Value> {
        self.send(line)?;
        self.answers.json()
    }

    fn tell_raw(&mut self, line: &str) -> Fallible<String> {
        self.send(line)?;
        Ok(self.answers.next()?.ok_or("it ended")?)
    }

    fn send(&mut self, line: &str) -> TestResult {
        let input = self.child.stdin.as_mut().ok_or("no input")?;
        Ok(writeln!(input, "{line}")?)
    }

    fn settle(&mut self, root: &Path) -> TestResult {
        fs::write(root.join(".kojast-sync-1"), "")?;
        let start = Instant::now();
        loop {
            let status = self.tell("status")?;
            if status["marker"] == ".kojast-sync-1" && status["state"] == "live" {
                return Ok(());
            }
            assert!(start.elapsed() < TO_SETTLE, "{status}");
        }
    }

    /// Its exit code and last words, once it has ended by itself.
    fn end(&mut self) -> Fallible<(Option<i32>, String)> {
        let start = Instant::now();
        while self.child.try_wait()?.is_none() {
            if start.elapsed() > TO_SETTLE {
                return Err("it does not end".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut said = String::new();
        let errors = self.child.stderr.as_mut().ok_or("no errors")?;
        errors.read_to_string(&mut said)?;
        Ok((self.child.wait()?.code(), said))
    }

    fn kill(&mut self) -> TestResult {
        self.child.kill()?;
        self.child.wait()?;
        Ok(())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if let Err(e) = self.child.kill().and_then(|()| self.child.wait()) {
            eprintln!("could not end kojast watch: {e}");
        }
    }
}

/// The exit code and what was said, to people or as an error.
#[track_caller]
fn assert_said(output: &Output, code: i32, parts: &[&str]) {
    let said = [&output.stdout[..], &output.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert_eq!(output.status.code(), Some(code), "{said}");
    for part in parts {
        assert!(said.contains(part), "{part:?} is not in: {said}");
    }
}

impl Home {
    /// Asks an engine that may still be scanning until it is not, then has to find `name`.
    #[track_caller]
    fn assert_finds(&self, root: Option<&Path>, name: &str) -> TestResult {
        let start = Instant::now();
        let output = loop {
            let output = self.search("file", root, &["--json"])?;
            assert_said(&output, 0, &[]);
            let answer: Value = serde_json::from_slice(&output.stdout)?;
            if answer["state"] != "scanning" {
                break output;
            }
            assert!(start.elapsed() < TO_SETTLE, "{answer}");
        };
        assert_said(&output, 0, &[name]);
        Ok(())
    }
}

/// A path as an error shows it.
fn quoted(path: &Path) -> Fallible<String> {
    Ok(format!("{:?}", std::path::absolute(path)?))
}

/// Without the two fields that say when it was asked.
fn timeless(mut answer: Value) -> Value {
    if let Some(fields) = answer.as_object_mut() {
        fields.remove("taken_at");
        fields.remove("age_seconds");
    }
    answer
}

/// The disk is quiet, but the system may still report what is known already, and the
/// answer then says `behind` for a moment. So the two are compared until they agree,
/// which they never would if one of them were wrong.
#[test]
fn another_process_gets_the_answer_that_standard_input_gives() -> TestResult {
    let home = Home::new()?;
    let root = home.path("one");
    let mut engine = home.serve(&root)?;
    engine.assert_serves();
    engine.settle(&root)?;
    for (query, more, line) in [
        ("file", &[][..], r#"{"search":"file"}"#),
        ("\"first file\"", &[], r#"{"search":"\"first file\""}"#),
        ("", &["--limit", "1"], r#"{"search":"","limit":1}"#),
        (
            "s",
            &["--sort", "size", "--view", "tidy", "--problems", "0"],
            r#"{"search":"s","sort":"size","view":"tidy","problems":0}"#,
        ),
        ("nothing like it", &[], r#"{"search":"nothing like it"}"#),
    ] {
        let more = [&["--json"], more].concat();
        let start = Instant::now();
        loop {
            let output = home.search(query, Some(&root), &more)?;
            assert_said(&output, 0, &[]);
            let theirs = timeless(serde_json::from_slice(&output.stdout)?);
            let own = timeless(engine.tell(line)?);
            assert!(own["total"].is_u64(), "{own}");
            if theirs == own && own["state"] == "live" {
                break;
            }
            assert!(start.elapsed() < TO_SETTLE, "{theirs}\n{own}");
        }
    }
    let output = home.search("FILE", None, &[])?;
    let file = std::path::absolute(root.join("first file"))?;
    // Since DK-E2a the text says how the question was read, after the rows.
    let line = format!("{}\nread as: \"file\"\n1 match\nstatus: ", file.display());
    assert_said(&output, 0, &[&line]);
    Ok(())
}

/// The first line, an answer, an error that repeats the request, and both forms of
/// `kojast search`.
#[test]
fn an_engine_escapes_a_name_that_misleads() -> TestResult {
    let home = Home::new()?;
    let root = home.path("ro\u{202e}ot");
    fs::create_dir(&root)?;
    let name = "invoice\u{202e}fdp.exe";
    fs::write(root.join(name), "")?;
    let mut engine = home.serve(&root)?;
    engine.assert_serves();
    engine.settle(&root)?;
    let output = home.search("invoice", Some(&root), &["--json"])?;
    assert_said(&output, 0, &[r"invoice\u202efdp.exe"]);
    let theirs = String::from_utf8(output.stdout)?;
    let output = home.search("invoice", Some(&root), &[])?;
    assert_said(&output, 0, &[r"invoice\u{202e}fdp.exe"]);
    let text = String::from_utf8(output.stdout)?;
    let own = engine.tell_raw("search invoice")?;
    let error = engine.tell_raw("{\"in\u{202e}voice\":1}")?;
    for said in [&engine.hello, &theirs, &text, &own, &error] {
        assert!(!said.contains('\u{202e}'), "{said:?}");
        assert!(said.contains(r"\u"), "{said:?}");
    }
    for line in [&theirs, &own] {
        let answer: Value = serde_json::from_str(line)?;
        assert_eq!(answer["results"][0]["path"], name);
        assert_eq!(answer["root"], json!(std::path::absolute(&root)?));
    }
    let hello: Value = serde_json::from_str(&engine.hello)?;
    assert_eq!(hello["watching"], json!(std::path::absolute(&root)?));
    Ok(())
}

/// The words come from `main.rs`, so only the program can show them. The files are few, and
/// each has a long path of characters that take six bytes in JSON.
#[test]
fn an_answer_too_large_says_how_else_to_get_it_as_in_version_1() -> TestResult {
    let home = Home::new()?;
    // Windows allows no control character in a name; on Linux the other takes three bytes.
    let letter = if cfg!(windows) { "\u{202e}" } else { "\u{1}" };
    let mut deep = fs::canonicalize(home.path("two"))?;
    for _ in 0..15 {
        deep.push(letter.repeat(240));
        fs::create_dir(&deep)?;
    }
    for n in 0..1600 {
        fs::write(deep.join(n.to_string()), "")?;
    }
    let root = home.path("two");
    let mut engine = home.serve(&root)?;
    engine.assert_serves();
    engine.settle(&root)?;
    let words = "the answer would be larger than 33554432 bytes; ask for less, with limit and \
                 problems, or for all of it from a saved index, which has no such bound: kojast \
                 index --root DIR, then kojast search QUERY --saved";
    let expected = format!("kojast: the engine could not answer: {words}\n");
    // Since DK-E2a `--json` passes the error on as the engine wrote it, with its code, before
    // the words for people.
    let passed_on = format!(r#"{{"error":"{words}","code":"too_large"}}"#);
    for (more, before) in [
        (&["--limit", "0"][..], String::new()),
        (&["--limit", "0", "--json"], format!("{passed_on}\n")),
    ] {
        let output = home.search("", Some(&root), more)?;
        assert_said(&output, 1, &[]);
        assert!(output.stdout.is_empty(), "{output:?}");
        assert_eq!(String::from_utf8(output.stderr)?, before + &expected);
    }
    Ok(())
}

#[test]
fn search_says_which_engine_it_could_or_could_not_ask() -> TestResult {
    let home = Home::new()?;
    let (one, two) = (home.path("one"), home.path("two"));
    let none = home.search("file", None, &[])?;
    assert_said(&none, 3, &["no engine is running", "--serve", "--saved"]);
    assert_said(&home.search("file", Some(&one), &[])?, 3, &["no engine"]);
    // Never the saved file by itself. When asked for, no engine is needed.
    let saved = home.path("saved");
    let index = home
        .command()
        .args(["index", "--root"])
        .arg(&two)
        .arg("--index-file")
        .arg(&saved)
        .output()?;
    assert_said(&index, 0, &[]);
    let saved = saved.to_str().ok_or("odd path")?;
    let output = home.search("file", None, &["--index-file", saved])?;
    assert_said(&output, 0, &["second file"]);

    let mut first = home.serve(&one)?;
    first.assert_serves();
    home.assert_finds(None, "first file")?;
    let other = home.search("file", Some(&two), &[])?;
    assert_said(&other, 3, &["no engine", &quoted(&one)?, &quoted(&two)?]);

    let mut second = home.serve(&two)?;
    second.assert_serves();
    let which = home.search("file", None, &[])?;
    assert_said(&which, 2, &["--root", &quoted(&one)?, &quoted(&two)?]);
    home.assert_finds(Some(&one), "first file")?;
    home.assert_finds(Some(&two), "second file")?;

    first.kill()?;
    home.assert_finds(None, "second file")?;
    assert_said(&home.search("file", Some(&one), &[])?, 3, &["no engine"]);
    Ok(())
}

#[test]
fn the_saved_file_and_an_engine_are_not_asked_for_together() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    let output = home.search("file", Some(&one), &["--saved"])?;
    assert_said(&output, 2, &["--root", "--saved"]);
    // The default file of the user, which does not exist here on Windows.
    #[cfg(windows)]
    assert_said(&home.search("file", None, &["--saved"])?, 1, &["cannot"]);
    Ok(())
}

/// Other ways to write the path of `one`: through a parent, and through a link.
fn spellings(home: &Home) -> Fallible<[PathBuf; 2]> {
    let link = home.path("link");
    #[cfg(unix)]
    std::os::unix::fs::symlink(home.path("one"), &link)?;
    #[cfg(windows)]
    {
        let mut mklink = Command::new("cmd");
        let mklink = mklink.args(["/c", "mklink", "/J"]).arg(&link);
        let made = mklink.arg(home.path("one")).output()?;
        assert!(made.status.success(), "{made:?}");
    }
    let around = home.path("two").join("..");
    let around = around.join(if cfg!(windows) { "ONE" } else { "one" });
    Ok([around.join(""), link])
}

#[test]
fn a_root_is_the_same_in_every_spelling() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    let [around, link] = spellings(&home)?;
    for (served, others) in [(&one, [&around, &link]), (&link, [&one, &around])] {
        let mut engine = home.serve(served)?;
        engine.assert_serves();
        for other in others {
            home.assert_finds(Some(other), "first file")?;
            let mut second = home.serve(other)?;
            assert_eq!(second.hello, "");
            let (code, said) = second.end()?;
            assert_eq!(code, Some(1), "{said}");
            assert!(said.contains("already serves"), "{said}");
        }
    }
    Ok(())
}

#[test]
fn an_engine_that_was_killed_leaves_nothing_in_the_way() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    for _ in 0..3 {
        let mut engine = home.serve(&one)?;
        engine.assert_serves();
        home.assert_finds(None, "first file")?;
        engine.kill()?;
        assert_said(&home.search("file", None, &[])?, 3, &["no engine"]);
    }
    Ok(())
}

#[test]
fn of_two_engines_started_together_one_serves() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    for _ in 0..5 {
        let engines = std::thread::scope(|scope| {
            let start = || home.serve(&one).map_err(|e| e.to_string());
            let both = [scope.spawn(start), scope.spawn(start)];
            both.map(|engine| engine.join().map_err(|_| "it panicked".to_string())?)
        });
        let mut served = 0;
        for engine in engines {
            let mut engine = engine?;
            if engine.hello.is_empty() {
                let (code, said) = engine.end()?;
                assert_eq!(code, Some(1), "{said}");
                assert!(said.contains("already serves"), "{said}");
            } else {
                served += 1;
            }
        }
        assert_eq!(served, 1);
    }
    Ok(())
}

/// The first engine may not know that its root is gone until it is asked. The move waits
/// for the end of its scan: Windows refuses it while a lister has a folder below open
/// (`a_folder_cannot_be_renamed_while_something_below_it_is_open`).
#[test]
fn an_engine_whose_root_was_moved_away_gives_up_its_place() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    let mut old = home.serve(&one)?;
    old.assert_serves();
    old.settle(&one)?;
    fs::rename(&one, home.path("moved"))?;
    fs::create_dir(&one)?;
    fs::write(one.join("another file"), "x")?;
    let mut new = home.serve(&one)?;
    new.assert_serves();
    let (code, said) = old.end()?;
    assert_eq!(code, Some(1), "{said}");
    let start = Instant::now();
    loop {
        let output = home.search("file", Some(&one), &[])?;
        if String::from_utf8_lossy(&output.stdout).contains("another file") {
            return Ok(());
        }
        assert!(start.elapsed() < TO_SETTLE, "{output:?}");
    }
}

#[test]
fn an_engine_that_serves_outlives_its_input() -> TestResult {
    let home = Home::new()?;
    let mut engine = Engine::start(&home, &home.path("one"), Stdio::null())?;
    engine.assert_serves();
    for _ in 0..3 {
        home.assert_finds(None, "first file")?;
    }
    assert!(engine.child.try_wait()?.is_none());
    Ok(())
}

/// W39-3. The user's folder is on a share that this machine does not have. To start an engine,
/// which exit code 3 advises, would be wrong: one may be running.
#[cfg(windows)]
#[test]
fn a_user_folder_that_cannot_be_reached_is_told_and_not_as_no_engine() -> TestResult {
    let home = Home::new()?;
    for command in [&["status"][..], &["search", "file"]] {
        let output = home
            .command()
            .env(PLACE, r"\\localhost\kojast-no-such-share")
            .args(command)
            .output()?;
        assert_said(&output, 1, &["cannot reach", "is not known"]);
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(!said.contains("--serve"), "{said}");
    }
    Ok(())
}

/// As an engine holds its file; what it says is that of 0.1.0.
fn held_by_an_older_engine(path: &Path) -> Fallible<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 1); // Only to read.
    let mut file = options.open(path)?;
    #[cfg(unix)]
    rustix::fs::flock(&file, rustix::fs::FlockOperation::LockExclusive)?;
    file.write_all(br#"{"protocol":1,"watching":"a","resolved":"a","pipe":null}"#)?;
    Ok(file)
}

/// W39-3. After an update an engine of the version before still runs. It is to be restarted,
/// and that is all that is said: not also that no engine runs and that one is to be started.
#[test]
fn an_engine_of_another_version_is_told_and_not_as_no_engine() -> TestResult {
    let home = Home::new()?;
    let run = home.path("run/kojast");
    fs::create_dir(&run)?;
    #[cfg(unix)]
    set_mode(&run, 0o700)?;
    let held = held_by_an_older_engine(&run.join("1.engine"))?;
    for output in [home.status(None, &[])?, home.search("file", None, &[])?] {
        assert_said(&output, 1, &["speaks version 1 ", "restart that engine"]);
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(!said.contains("no engine is running"), "{said}");
        assert_eq!(said.matches("kojast: ").count(), 1, "{said}");
    }
    drop(held);
    Ok(())
}

#[test]
fn the_first_line_says_the_root_both_ways_and_the_version() -> TestResult {
    let home = Home::new()?;
    let [around, _] = spellings(&home)?;
    let mut engine = home.serve(&around)?;
    engine.assert_serves();
    let hello: Value = serde_json::from_str(&engine.hello)?;
    assert_eq!(hello["watching"], json!(std::path::absolute(&around)?));
    assert_eq!(
        hello["resolved"],
        json!(fs::canonicalize(home.path("one"))?)
    );
    assert_eq!(hello["protocol"], 2);
    Ok(())
}

/// W39. What a program asks over the channel, a person asks with `kojast status`: the same
/// answer, for people or as the engine's own line.
#[test]
fn status_prints_the_state_the_entries_and_the_version() -> TestResult {
    let home = Home::new()?;
    let (one, two) = (home.path("one"), home.path("two"));
    let none = home.status(None, &[])?;
    assert_said(&none, 3, &["no engine is running", "--serve"]);
    // What it advises, it takes: a saved index has no status to ask for.
    let advice = String::from_utf8_lossy(&none.stderr).into_owned();
    assert!(!advice.contains("--saved"), "{advice}");
    let searched = home.search("file", None, &[])?;
    assert_said(
        &searched,
        3,
        &["no engine is running", "--serve", "--saved"],
    );
    let mut engine = home.serve(&one)?;
    engine.assert_serves();
    engine.settle(&one)?;
    let other = home.status(Some(&two), &[])?;
    assert_said(&other, 3, &["no engine", &quoted(&one)?]);
    let advice = String::from_utf8_lossy(&other.stderr).into_owned();
    assert!(!advice.contains("--saved"), "{advice}");

    // A folder, a file and the marker.
    let version = concat!("kojast ", env!("CARGO_PKG_VERSION"));
    let shown = std::path::absolute(&one)?.display().to_string();
    let start = Instant::now();
    loop {
        let output = home.status(Some(&one), &[])?;
        assert_said(&output, 0, &["state: ", "3 entries", version, &shown]);
        let text = String::from_utf8(output.stdout)?;
        if text.contains("state: live, 3 entries\nstatus: complete\n") {
            break;
        }
        assert!(start.elapsed() < TO_SETTLE, "{text}");
    }
    // As JSON it is the line that the engine gives on its own output.
    let start = Instant::now();
    loop {
        let output = home.status(None, &["--json"])?;
        assert_said(&output, 0, &[]);
        let theirs: Value = serde_json::from_slice(&output.stdout)?;
        let own = engine.tell("status")?;
        assert_eq!(own["entries"], 3, "{own}");
        assert_eq!(own["version"], env!("CARGO_PKG_VERSION"));
        if theirs == own && own["state"] == "live" {
            break;
        }
        assert!(start.elapsed() < TO_SETTLE, "{theirs}\n{own}");
    }
    let all = home.status(None, &["--json", "--problems", "0"])?;
    assert_said(&all, 0, &[r#""refused_folders":{"count":0,"first":[]}"#]);
    // What only a search takes is refused, and a second engine makes it say which.
    assert_said(&home.status(None, &["--limit", "3"])?, 2, &["--limit"]);
    assert_said(&home.status(None, &["--saved"])?, 2, &["--saved"]);
    let mut second = home.serve(&two)?;
    second.assert_serves();
    let which = home.status(None, &[])?;
    assert_said(&which, 2, &["--root", &quoted(&one)?, &quoted(&two)?]);
    Ok(())
}

fn unix_now() -> Fallible<i64> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    Ok(i64::try_from(now.as_secs())?)
}

/// DK-E6. The process is the one this test started.
#[test]
fn status_names_the_engines_process_and_the_times_of_its_scan() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    let before = unix_now()?;
    let mut engine = home.serve(&one)?;
    engine.assert_serves();
    engine.settle(&one)?;
    let process = engine.child.id();
    let output = home.status(Some(&one), &["--json"])?;
    assert_said(&output, 0, &[]);
    let theirs: Value = serde_json::from_slice(&output.stdout)?;
    for status in [&theirs, &engine.tell("status")?] {
        assert_eq!(status["process"], process, "{status}");
        let began = status["scan_began"].as_i64().ok_or("no scan_began")?;
        assert!((before..=unix_now()?).contains(&began), "{status}");
        let took = status["scan_ms"].as_u64().ok_or("no scan_ms")?;
        assert!(took < 60_000, "{status}");
    }
    let output = home.status(Some(&one), &[])?;
    let named = format!("process {process}");
    assert_said(&output, 0, &[&named, "first scan: began ", ", took "]);
    Ok(())
}

/// What the engine says to a search on its own input, as JSON.
fn told(engine: &mut Engine, text: &str) -> Fallible<Value> {
    engine.tell(&json!({ "search": text }).to_string())
}

/// DK-E2a. Each of these was looked for as its letters before. Now the engine says that it is
/// not built, names it, and says how to look for the letters: by the code for a program, and
/// in words for a person, with `--json` too.
#[test]
fn a_sign_that_is_not_built_is_refused_and_named() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    let mut engine = home.serve(&one)?;
    engine.assert_serves();
    engine.settle(&one)?;
    for (text, named) in [
        ("a|b", "|"),
        ("!a", "!"),
        ("regex:x", "regex:"),
        ("size:1kb", "size:"),
        ("date-modified:x", "date-modified:"),
        ("sha256:x", "sha256:"),
        // Not a word of Everything's either.
        ("nosuchword:x", "nosuchword:"),
        ("file first|second", "|"),
    ] {
        let answer = told(&mut engine, text)?;
        assert_eq!(answer["code"], "unsupported", "{text}: {answer}");
        let words = answer["error"].as_str().ok_or("no words")?;
        for part in [named, "not built", "quotes"] {
            assert!(words.contains(part), "{text}: {part:?} is not in: {words}");
        }
        assert!(answer.get("results").is_none(), "{text}: {answer}");
        for more in [&[][..], &["--json"]] {
            let output = home.search(text, Some(&one), more)?;
            assert_said(&output, 1, &["the engine could not answer", words]);
            assert!(output.stdout.is_empty(), "{text}: {output:?}");
        }
    }
    // The short form of a line is read the same way.
    let answer = engine.tell("search a|b")?;
    assert_eq!(answer["code"], "unsupported", "{answer}");
    Ok(())
}

/// K-DK-C3-6. With `--json` an error of the engine is passed on as the engine wrote it, so a
/// program reads its code; without it there are the words alone.
#[test]
fn with_json_an_error_of_the_engine_is_passed_on_with_its_code() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    let mut engine = home.serve(&one)?;
    engine.assert_serves();
    engine.settle(&one)?;
    let own = engine.tell_raw("search a|b")?;
    let output = home.search("a|b", Some(&one), &["--json"])?;
    assert_said(&output, 1, &[]);
    let said = String::from_utf8(output.stderr)?;
    let (first, rest) = said.split_once('\n').ok_or("no line")?;
    assert_eq!(first, own.trim_end(), "{said}");
    let passed_on: Value = serde_json::from_str(first)?;
    assert_eq!(passed_on["code"], "unsupported", "{said}");
    let in_words = "kojast: the engine could not answer: ";
    assert!(rest.starts_with(in_words), "{said}");
    let output = home.search("a|b", Some(&one), &[])?;
    assert_said(&output, 1, &[]);
    let said = String::from_utf8(output.stderr)?;
    assert!(
        said.starts_with(in_words) && !said.contains("\"code\""),
        "{said}"
    );
    Ok(())
}

/// DK-E2a. Quotes make plain letters, so a name that holds a sign is found. Windows allows
/// only the first of these in a name; the others are looked for there and not found.
#[test]
fn the_same_sign_in_quotes_is_searched_as_letters() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    let mut names = vec!["!important.txt"];
    if cfg!(unix) {
        names.extend(["a|b", "ext:rs", "what?", "regex:x"]);
    }
    for name in &names {
        fs::write(one.join(name), "")?;
    }
    let mut engine = home.serve(&one)?;
    engine.assert_serves();
    engine.settle(&one)?;
    for letters in ["!important", "a|b", "ext:rs", "what?", "regex:x", "*.txt"] {
        let text = format!("\"{letters}\"");
        let answer = told(&mut engine, &text)?;
        assert!(answer.get("error").is_none(), "{text}: {answer}");
        let expected = names.iter().filter(|name| name.contains(letters)).count();
        assert_eq!(answer["total"], expected, "{text}: {answer}");
        assert_eq!(
            answer["read"]["words"],
            json!([letters]),
            "{text}: {answer}"
        );
        let output = home.search(&text, Some(&one), &["--json"])?;
        assert_said(&output, 0, &[]);
        let theirs: Value = serde_json::from_slice(&output.stdout)?;
        assert_eq!(theirs["total"], expected, "{text}: {theirs}");
    }
    Ok(())
}

/// DK-E2a. Every word of the text is named, in lower case, also one that stands within another
/// and is not looked for by itself: a client marks names by this list and takes no text apart.
#[test]
fn an_answer_says_how_it_was_read() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    fs::write(one.join("Readme.md"), "")?;
    let mut engine = home.serve(&one)?;
    engine.assert_serves();
    engine.settle(&one)?;
    let words = |answer: &Value| -> Fallible<Vec<String>> {
        let words = answer["read"]["words"].as_array();
        let words = words.ok_or_else(|| format!("no words: {answer}"))?;
        let mut words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        words.sort();
        Ok(words)
    };
    let own = told(&mut engine, "E  ReadMe")?;
    assert_eq!(own["total"], 1, "{own}");
    assert_eq!(words(&own)?, [r#""e""#, r#""readme""#]);
    let output = home.search("E  ReadMe", Some(&one), &["--json"])?;
    assert_said(&output, 0, &[]);
    assert_eq!(words(&serde_json::from_slice(&output.stdout)?)?.len(), 2);
    // For people, after the rows.
    let output = home.search("E  ReadMe", Some(&one), &[])?;
    assert_said(
        &output,
        0,
        &["Readme.md", "read as: ", r#""readme""#, r#""e""#],
    );
    // A text that names nothing says so by naming nothing.
    let all = told(&mut engine, "")?;
    assert_eq!(all["read"], json!({}), "{all}");
    Ok(())
}

/// DK-E2a. The number rises once, with the first text that changes its meaning.
#[test]
fn the_first_line_says_protocol_2() -> TestResult {
    let home = Home::new()?;
    let one = home.path("one");
    let mut engine = home.serve(&one)?;
    engine.assert_serves();
    let hello: Value = serde_json::from_str(&engine.hello)?;
    assert_eq!(hello["protocol"], 2, "{hello}");
    assert_eq!(engine.tell("status")?["protocol"], 2);
    let version = home.command().arg("--version").output()?;
    assert_said(&version, 0, &["(protocol 2)"]);
    Ok(())
}

#[cfg(windows)]
#[test]
fn without_a_folder_of_the_user_nobody_serves_or_asks() -> TestResult {
    let home = Home::new()?;
    let without = |args: &[&str]| {
        let mut command = home.command();
        let command = command.env_remove(PLACE).args(args);
        command.stdin(Stdio::null()).output()
    };
    assert_said(&without(&["search", "file"])?, 1, &[PLACE]);
    let one = home.path("one");
    let one = one.to_str().ok_or("odd path")?;
    assert_said(&without(&["watch", "--serve", "--root", one])?, 1, &[PLACE]);
    Ok(())
}

/// Neither an engine nor a client uses a folder that somebody else could have made or
/// can enter.
#[cfg(target_os = "linux")]
#[test]
fn a_folder_that_others_can_enter_is_not_used() -> TestResult {
    let home = Home::new()?;
    let (run, ours) = (home.path("run"), home.path("run/kojast"));
    let refused = |place: &Path, part: &str| -> TestResult {
        let one = home.path("one");
        for args in [
            vec!["search".as_ref(), "file".as_ref()],
            vec![
                "watch".as_ref(),
                "--serve".as_ref(),
                "--root".as_ref(),
                one.as_os_str(),
            ],
        ] {
            let mut command = home.command();
            let command = command.env(PLACE, place).args(args);
            assert_said(&command.stdin(Stdio::null()).output()?, 1, &[part]);
        }
        Ok(())
    };
    refused(&home.path("missing"), PLACE)?;
    fs::create_dir(&ours)?;
    set_mode(&ours, 0o700)?;
    set_mode(&run, 0o755)?;
    refused(&run, "0700")?;
    set_mode(&run, 0o700)?;
    set_mode(&ours, 0o750)?;
    refused(&run, "0700")?;
    fs::remove_dir(&ours)?;
    let elsewhere = home.path("elsewhere");
    fs::create_dir(&elsewhere)?;
    set_mode(&elsewhere, 0o700)?;
    std::os::unix::fs::symlink(&elsewhere, &ours)?;
    refused(&run, "0700")?;
    fs::remove_file(&ours)?;
    // The folder it makes itself, and what is in it.
    let mut engine = home.serve(&home.path("one"))?;
    engine.assert_serves();
    let mode = |path: &Path| -> Fallible<u32> {
        use std::os::unix::fs::MetadataExt;
        Ok(fs::symlink_metadata(path)?.mode() & 0o7777)
    };
    assert_eq!(mode(&ours)?, 0o700);
    let mut modes = Vec::new();
    for item in fs::read_dir(&ours)? {
        modes.push(mode(&item?.path())?);
    }
    assert_eq!(modes, [0o1600, 0o1600]);
    Ok(())
}

/// DK-E5. Whose day it is, is read from the zone's file on Linux, and that is not built. So a
/// named day is refused by its name, and a span counted back from now is not.
#[cfg(target_os = "linux")]
#[test]
fn a_named_day_is_refused_by_its_name_on_linux_and_a_span_is_not() -> TestResult {
    let tree = forms::Tree::on_the_disk(|root| forms::write_file(&root.join("old"), 1, 1_000))?;
    for day in ["dm:today", "dm:yesterday", "dm:2026-12-31", "dm:2026-12"] {
        for text in [day.to_string(), format!("old {day}")] {
            let error = tree.refused(&text, "unsupported")?;
            let words = error["error"].as_str().ok_or("no words")?;
            // All of it: `dm:` alone is built.
            assert!(words.contains(day), "{text}: {words}");
            let said = tree.refused_when_saved(&text)?;
            assert!(said.contains(day), "{text}: {said}");
        }
    }
    for answer in tree.answers("old dm:7days", &[])? {
        assert_eq!(answer["total"], 0, "{answer}");
        assert!(answer["read"]["modified"][0].is_i64(), "{answer}");
    }
    Ok(())
}
