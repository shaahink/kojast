//! A running `kojast watch`, seen from outside: it is started, asked and stopped as
//! any other program could do it. Its answers are read here and in `index_dump.rs`,
//! not with the product's own types.

use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::Result;
use crate::fixture::Driver;
use crate::index_dump::{self, Dump};

/// `docs/matches.md`, decision 8.
pub const LIMIT: Duration = Duration::from_secs(30);

/// In shadow mode, which compares every entry after each change. Its questions do not wait for
/// that, so all of it can still be to do when the last is answered. On a busy machine 30 seconds
/// were too few for the changes of one seed.
pub const SHADOW_LIMIT: Duration = Duration::from_secs(300);

/// How often the status is asked for. It decides nothing: the marker does.
pub const PAUSE: Duration = Duration::from_millis(5);

/// The engine has ended because shadow mode has found a difference, which it has printed.
#[derive(Debug)]
pub struct Differs;

impl std::fmt::Display for Differs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the map and the blocks differ")
    }
}

impl std::error::Error for Differs {}

/// What `kojast` ends with then (`crates/kojast/src/main.rs`).
const DIFFERS: i32 = 4;

pub struct Watcher {
    child: Child,
    commands: Option<ChildStdin>,
    answers: Receiver<std::io::Result<String>>,
    markers: usize,
    /// Our empty lines may still be on their way into the program's output.
    filler: Option<Filler>,
    /// For an answer, and until it is live or quiet.
    pub limit: Duration,
}

/// The answer to `status`, as far as it is used here.
#[derive(Clone, Debug)]
pub struct Status {
    pub state: String,
    pub pending: u64,
    pub marker: Option<String>,
    pub events: u64,
    pub lost: u64,
    /// The whole answer.
    pub text: String,
}

/// The index did not become quiet in time. A failure of the product, not of the test.
#[derive(Debug)]
pub struct NeverQuiet(pub Status);

/// More than a pipe and a reader's buffer hold together, on either system.
const FULL: usize = 1 << 20;

/// A `kojast watch` that cannot list its first folder yet: it writes its first line before
/// that, and nobody takes the line, because its output is a pipe that is full.
pub struct Held {
    watcher: Watcher,
    output: PipeReader,
    lines: Sender<std::io::Result<String>>,
}

/// Writes the empty lines that fill the pipe.
type Filler = JoinHandle<std::io::Result<()>>;

impl Held {
    /// Asks two times for the status and lets the scan begin when the first of them is
    /// certain to have been read. It is answered at once, from the state before the scan
    /// (`crates/kojast/src/questions.rs`).
    pub fn ask_first(mut self) -> Result<Watcher> {
        let mut commands = self.watcher.commands.take().ok_or("kojast was stopped")?;
        // The program asks one line before it reads the next, so once most of the second
        // has been taken the first was asked. What follows the space means nothing.
        let lines = format!("status\nstatus {}\n", " ".repeat(FULL));
        let (send, written) = channel();
        thread::spawn(move || send.send(commands.write_all(lines.as_bytes()).map(|()| commands)));
        let written = written.recv_timeout(LIMIT);
        self.watcher.commands = Some(written.map_err(|_| "kojast watch does not read")??);
        self.release()
    }

    /// Takes the output, and returns when the program says that the root is watched, which
    /// is before it lists the first folder.
    fn release(self) -> Result<Watcher> {
        let Held {
            mut watcher,
            output,
            lines,
        } = self;
        take_lines(output, lines);
        let hello = watcher.answer()?;
        if !hello.starts_with(r#"{"watching":"#) {
            return Err(format!("kojast watch began with {hello:?}").into());
        }
        Ok(watcher)
    }
}

/// Fills the pipe with empty lines. When this returns, one of them came before anything that is
/// written from now on, and there is no room before somebody reads on.
fn fill(output: &mut PipeReader, out: &PipeWriter) -> Result<Filler> {
    let mut filler = out.try_clone()?;
    // Ends when all of it is read, or with an error when nobody will read it.
    let filler = thread::spawn(move || filler.write_all(&vec![b'\n'; FULL]));
    output.read_exact(&mut [0])?;
    Ok(filler)
}

/// Passes on every whole line but the empty ones, which are ours. A last one without its end is
/// what a program had written when it ended: then the exit code says why
/// ([`Watcher::why_it_ended`]), and not the half line.
fn take_lines(output: PipeReader, lines: Sender<std::io::Result<String>>) {
    thread::spawn(move || {
        let mut output = BufReader::new(output);
        loop {
            let mut line = String::new();
            let read = output.read_line(&mut line).map(|_| line.strip_suffix('\n'));
            let line = match read {
                Ok(None) => return, // The end, with half a line or none.
                Ok(Some("")) => continue,
                Ok(Some(line)) => Ok(line.to_string()),
                Err(e) => Err(e),
            };
            let is_error = line.is_err();
            if lines.send(line).is_err() || is_error {
                return;
            }
        }
    });
}

impl Watcher {
    /// Starts watching `root`. Returns when the program says that the root is watched,
    /// which is before it lists the first folder.
    #[cfg(test)]
    pub fn start(kojast: &Path, root: &Path, record: Option<&Path>) -> Result<Self> {
        let (output, out) = std::io::pipe()?;
        Watcher::spawn(&mut watch(kojast, root, record), output, out)?.release()
    }

    /// The same for a program built with [`index_dump::SHADOW`] and a large tree.
    pub fn start_near(kojast: &Path, root: &Path) -> Result<Self> {
        let (output, out) = std::io::pipe()?;
        let mut command = watch(kojast, root, None);
        command.env("KOJAST_SHADOW", "near");
        let mut watcher = Watcher::spawn(&mut command, output, out)?.release()?;
        watcher.limit = SHADOW_LIMIT;
        Ok(watcher)
    }

    /// Starts watching `root` and holds the first scan until [`Held::ask_first`].
    pub fn start_held(kojast: &Path, root: &Path, record: Option<&Path>) -> Result<Held> {
        let (mut output, out) = std::io::pipe()?;
        let filler = fill(&mut output, &out)?;
        let mut held = Watcher::spawn(&mut watch(kojast, root, record), output, out)?;
        held.watcher.filler = Some(filler);
        Ok(held)
    }

    fn spawn(command: &mut Command, output: PipeReader, out: PipeWriter) -> Result<Held> {
        let mut child = command.stdin(Stdio::piped()).stdout(out).spawn()?;
        let commands = child.stdin.take();
        let (lines, answers) = channel();
        let watcher = Watcher {
            child,
            commands,
            answers,
            markers: 0,
            filler: None,
            limit: LIMIT,
        };
        Ok(Held {
            watcher,
            output,
            lines,
        })
    }

    /// Sends a command without waiting for the answer. Answers come in the order of the commands.
    ///
    /// Before the first that is not `status`, the last of our empty lines must be written. Linux
    /// keeps only a write of up to 4096 bytes in one piece, so in a longer answer written
    /// meanwhile one of ours could stand, and its first part be taken for a line (X103). The
    /// first line and what `status` is answered are shorter. To wait earlier would let the first
    /// scan end before a change is made.
    pub fn send(&mut self, command: &str) -> Result<()> {
        if command != "status"
            && let Some(filler) = self.filler.take()
        {
            filler.join().map_err(|_| "the filler panicked")??;
        }
        let commands = self.commands.as_mut().ok_or("kojast was stopped")?;
        let sent = commands.write_all(format!("{command}\n").as_bytes());
        sent.map_err(|e| self.why_it_ended(e.into()))
    }

    /// [`Differs`] if that is why the engine has ended, else `error`.
    fn why_it_ended(&mut self, error: Box<dyn std::error::Error>) -> Box<dyn std::error::Error> {
        let start = Instant::now();
        // Its output is closed a moment before it has ended.
        while start.elapsed() < LIMIT {
            match self.child.try_wait() {
                Ok(Some(status)) if status.code() == Some(DIFFERS) => return Differs.into(),
                Ok(None) => thread::sleep(PAUSE),
                Ok(Some(_)) | Err(_) => break,
            }
        }
        error
    }

    /// The next answer.
    pub fn answer(&mut self) -> Result<String> {
        match self.answers.recv_timeout(self.limit) {
            Ok(line) => Ok(line?),
            Err(RecvTimeoutError::Timeout) => Err("kojast watch does not answer".into()),
            Err(RecvTimeoutError::Disconnected) => {
                Err(self.why_it_ended("kojast watch has ended".into()))
            }
        }
    }

    /// The next answer, which must be one to `status`.
    pub fn status_answer(&mut self) -> Result<Status> {
        let text = self.answer()?;
        let value: Value = serde_json::from_str(&text)?;
        let read = || {
            Some(Status {
                state: value["state"].as_str()?.to_string(),
                pending: value["pending"].as_u64()?,
                marker: match &value["marker"] {
                    Value::Null => None,
                    marker => Some(marker.as_str()?.to_string()),
                },
                events: value["events"].as_u64()?,
                lost: value["lost"].as_u64()?,
                text: text.clone(),
            })
        };
        read().ok_or_else(|| format!("kojast watch gave the status {text}").into())
    }

    /// The next answer, which must be one to a search and not an error line, and must say
    /// how it read the text, with no word that a row's name lacks. How many entries match.
    pub fn found(&mut self) -> Result<u64> {
        let found = self.found_or_refused()?;
        found.map_err(|line| format!("kojast watch lacks a folder that is there: {line}").into())
    }

    /// The same, but the text can name a folder that the index does not have: then the line that
    /// says so. That is right for a folder that is not on the disk, and while a change can still
    /// be on its way, be the index whole or not: it has what the feed has delivered, and no more
    /// (`docs/decisions.md`, K54). Who takes it for right must know which of these it is.
    pub fn found_or_refused(&mut self) -> Result<std::result::Result<u64, String>> {
        let text = self.answer()?;
        let answer: Value = serde_json::from_str(&text)?;
        if answer["code"] == "not_in_index" {
            return match (&answer["state"], &answer["status"]) {
                (Value::String(_), Value::String(_)) => Ok(Err(text)),
                _ => Err(format!("kojast watch does not say how it stands: {text}").into()),
            };
        }
        let total = answer["total"].as_u64();
        let total = total.ok_or_else(|| format!("kojast watch gave no answer: {text}"))?;
        match misread(&answer) {
            Some(wrong) => Err(format!("kojast watch {wrong}: {text}").into()),
            None => Ok(Ok(total)),
        }
    }

    pub fn status(&mut self) -> Result<Status> {
        self.send("status")?;
        self.status_answer()
    }

    /// Waits until the index says it is live. This proves nothing about changes that
    /// are still on their way; [`Watcher::settle`] does.
    pub fn wait_until_live(&mut self) -> Result<std::result::Result<Status, NeverQuiet>> {
        let start = Instant::now();
        loop {
            let status = self.status()?;
            if status.state == "live" && status.pending == 0 {
                return Ok(Ok(status));
            }
            if start.elapsed() > self.limit {
                return Ok(Err(NeverQuiet(status)));
            }
            thread::sleep(PAUSE);
        }
    }

    /// Waits until every change made so far is in the index: "live with no pending
    /// changes" of `docs/matches.md`. Makes a marker file and waits until the feed has
    /// delivered it and nothing is left to do. If the feed lost events, the marker may
    /// be among them, and once the index is live again there is a new one. That works
    /// because the marker comes after every earlier change
    /// (`changes_by_several_threads_at_once_come_in_order_before_a_later_one`) and a feed
    /// recovers (`an_overflow_is_one_event_after_the_last_one_kept_and_the_feed_recovers`,
    /// `an_overflow_is_a_read_without_bytes_and_the_feed_recovers`).
    pub fn settle(
        &mut self,
        driver: &mut Driver,
    ) -> Result<std::result::Result<Status, NeverQuiet>> {
        let start = Instant::now();
        let mut lost = self.status()?.lost;
        let mut marker = self.make_marker(driver)?;
        loop {
            let status = self.status()?;
            let live = status.state == "live" && status.pending == 0;
            if live && status.marker.as_ref() == Some(&marker) {
                return Ok(Ok(status));
            }
            if start.elapsed() > self.limit {
                return Ok(Err(NeverQuiet(status)));
            }
            if live && status.lost > lost {
                lost = status.lost;
                marker = self.make_marker(driver)?;
            }
            thread::sleep(PAUSE);
        }
    }

    fn make_marker(&mut self, driver: &mut Driver) -> Result<String> {
        self.markers += 1;
        let marker = format!(".kojast-sync-{}", self.markers);
        driver.file(&marker, 0, None)?;
        Ok(marker)
    }

    /// Everything in the index.
    pub fn dump(&mut self) -> Result<Dump> {
        self.send(r#"{"search":"","limit":0,"problems":0}"#)?;
        index_dump::parse(self.answer()?.as_bytes())
    }

    pub fn process_id(&self) -> u32 {
        self.child.id()
    }

    /// Ends the program by ending its input. It must then stop without an error.
    pub fn stop(mut self) -> Result<()> {
        drop(self.commands.take());
        let status = self.child.wait()?;
        if status.code() == Some(DIFFERS) {
            return Err(Differs.into());
        }
        if !status.success() {
            return Err(format!("kojast watch ended with {status}").into());
        }
        Ok(())
    }
}

/// The command that watches `root`.
fn watch(kojast: &Path, root: &Path, record: Option<&Path>) -> Command {
    let mut command = Command::new(kojast);
    command.args(["watch", "--root"]).arg(root);
    command.env("KOJAST_SHADOW", "everything"); // Whatever the shell says.
    if let Some(file) = record {
        command.arg("--record-feed").arg(file);
    }
    command
}

impl Drop for Watcher {
    /// Only has work left if [`Watcher::stop`] was not reached.
    fn drop(&mut self) {
        if let Ok(Some(_)) = self.child.try_wait() {
            return;
        }
        if let Err(e) = self.child.kill().and_then(|()| self.child.wait()) {
            eprintln!("could not end kojast watch: {e}");
        }
    }
}

/// What is wrong with the `read` of an answer to a search: it is missing, or it names a word
/// that does not stand in the name of a row, a folder that a row is not below, or an ending or a
/// kind that a row does not have, or that nothing fits though something was found. A client marks names by these words, so every
/// search of churn and of shadow mode is held to it. Lower case is made letter by letter, as
/// the engine does it. A name that is not Unicode is no text in JSON and is passed over.
fn misread(answer: &Value) -> Option<String> {
    let lower = |text: &str| -> String { text.chars().flat_map(char::to_lowercase).collect() };
    if !answer["read"].is_object() {
        return Some("does not say how it read the text".into());
    }
    let (none, root) = (Vec::new(), answer["root"].as_str().unwrap_or_default());
    let words = answer["read"]["words"].as_array().unwrap_or(&none);
    let below = answer["read"]["below"].as_str().map(lower);
    let endings = answer["read"]["endings"].as_array();
    let name_ends = answer["read"]["name_ends"].as_str();
    // Endings are of files alone.
    let kind = answer["read"]["kind"].as_str();
    let kinds = [kind, endings.map(|_| "file")];
    if answer["read"]["nothing_fits"] == true && answer["total"] != 0 {
        return Some(format!(
            "says that nothing fits, and has {}",
            answer["total"]
        ));
    }
    for row in answer["results"].as_array()? {
        if let (Some(below), Some(path)) = (&below, row["path"].as_str()) {
            let path = lower(&Path::new(root).join(path).to_string_lossy());
            let is_below = Path::new(&path).starts_with(below) && path != *below;
            if !is_below {
                return Some(format!(
                    "names the folder {below}, and {path} is not below it"
                ));
            }
        }
        if let Some(kind) = kinds.iter().flatten().find(|kind| row["kind"] != **kind) {
            return Some(format!("asks for the kind {kind}, which {row} is not"));
        }
        let name = row["path"]
            .as_str()
            .and_then(|path| Path::new(path).file_name());
        let Some(name) = name.map(|name| lower(&name.to_string_lossy())) else {
            continue;
        };
        let is_in_it = |word: &&Value| word.as_str().is_some_and(|word| name.contains(word));
        if let Some(word) = words.iter().find(|word| !is_in_it(word)) {
            return Some(format!(
                "names the word {word}, which {} lacks",
                row["path"]
            ));
        }
        let ends_so = |ending: &Value| {
            let ending = ending.as_str();
            ending.is_some_and(|ending| name.ends_with(&format!(".{ending}")))
        };
        let is_one = endings.is_none_or(|endings| endings.iter().any(ends_so));
        if !is_one || !name_ends.is_none_or(|end| name.ends_with(end)) {
            return Some(format!(
                "names an ending that {} does not have",
                row["path"]
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_of_read_that_a_row_lacks_is_seen_and_so_is_no_read() {
        let answer = |read: Value| {
            let rows = serde_json::json!([{"path": "d/ReadMe.md"}, {"path": {"bytes": [255]}}]);
            serde_json::json!({"total": 2, "read": read, "results": rows})
        };
        let words = |words: &[&str]| answer(serde_json::json!({ "words": words }));
        assert_eq!(misread(&words(&["readme", "e", ".md"])), None);
        let below = |folder: &str| {
            let row = serde_json::json!({"path": Path::new("d").join("x")});
            serde_json::json!({"root": "/r", "read": {"below": folder}, "results": [row]})
        };
        assert_eq!(misread(&below("/R/D")), None);
        assert!(misread(&below("/r/x")).is_some_and(|why| why.contains("not below it")));
        assert_eq!(misread(&answer(serde_json::json!({}))), None);
        for wrong in [words(&["ReadMe"]), words(&["e", "d/"]), words(&["x"])] {
            assert!(
                misread(&wrong).is_some_and(|why| why.contains("lacks")),
                "{wrong}"
            );
        }
        let none = serde_json::json!({"total": 0, "results": []});
        assert!(misread(&none).is_some_and(|why| why.contains("does not say")));
    }

    /// Each part of `read` that a row does not keep to, by itself.
    #[test]
    fn an_ending_or_a_kind_of_read_that_a_row_does_not_have_is_seen() {
        let answer = |read: Value| {
            let rows = serde_json::json!([
                {"path": "d/Main.RS", "kind": "file"},
                {"path": {"bytes": [255]}, "kind": "file"},
            ]);
            serde_json::json!({"total": 2, "read": read, "results": rows})
        };
        for right in [
            serde_json::json!({"endings": ["c", "rs"]}),
            serde_json::json!({"name_ends": ".rs", "kind": "file"}),
        ] {
            assert_eq!(misread(&answer(right.clone())), None, "{right}");
        }
        for (wrong, why) in [
            (serde_json::json!({"endings": ["r", "main"]}), "an ending"),
            (serde_json::json!({"endings": []}), "an ending"),
            (serde_json::json!({"name_ends": ".r"}), "an ending"),
            (serde_json::json!({"kind": "folder"}), "the kind folder"),
        ] {
            let said = misread(&answer(wrong.clone()));
            assert!(said.is_some_and(|said| said.contains(why)), "{wrong}");
        }
        let nothing = answer(serde_json::json!({"nothing_fits": true}));
        assert!(misread(&nothing).is_some_and(|said| said.contains("nothing")));
        let folder = serde_json::json!({
            "read": {"endings": ["rs"]}, "results": [{"path": "a.rs", "kind": "folder"}],
        });
        let said = misread(&folder);
        assert!(said.is_some_and(|said| said.contains("the kind file")));
    }

    /// The engine ends where it is when it has found a difference. If the half line were passed on,
    /// it would be reported as one that cannot be read, and the exit code never be looked at.
    #[test]
    fn a_line_that_the_program_did_not_finish_is_not_passed_on() -> Result<()> {
        let (output, mut out) = std::io::pipe()?;
        let (send, lines) = channel();
        out.write_all(b"{\"whole\":1}\n\n{\"half\":\"")?;
        drop(out);
        take_lines(output, send);
        let lines: std::io::Result<Vec<String>> = lines.iter().collect();
        assert_eq!(lines?, [r#"{"whole":1}"#]);
        Ok(())
    }

    /// A `Held` whose program is over at once, so that a test can write in its place.
    fn held(output: PipeReader, filler: Filler) -> Result<Held> {
        let (lines, answers) = channel();
        let mut program = Command::new(std::env::current_exe()?);
        program.arg("--list").stdout(Stdio::null());
        let watcher = Watcher {
            child: program.spawn()?,
            commands: None,
            answers,
            markers: 0,
            filler: Some(filler),
            limit: LIMIT,
        };
        Ok(Held {
            watcher,
            output,
            lines,
        })
    }

    /// Every search of churn and of shadow mode goes through `found`, which has to look: a
    /// churn without a fault says nothing of whether it does.
    #[test]
    fn an_answer_whose_read_is_wrong_is_not_taken_for_found() -> Result<()> {
        let (output, _out) = std::io::pipe()?;
        let mut held = held(output, thread::spawn(|| Ok(())))?;
        let mut found = |words: &str| {
            let rows = r#"[{"path":"d/ReadMe.md"}]"#;
            let line = format!(r#"{{"total":1,"read":{{"words":["{words}"]}},"results":{rows}}}"#);
            held.lines.send(Ok(line)).map_err(|e| e.to_string())?;
            held.watcher.found().map_err(|e| e.to_string())
        };
        assert_eq!(found("readme"), Ok(1));
        let wrong = found("x").err().ok_or("it was found")?;
        assert!(wrong.contains("names the word \"x\""), "{wrong}");
        Ok(())
    }

    /// The questions of churn and of shadow mode are about folders that are on the disk. An
    /// engine that refuses one, and says that it has everything, has lost it; taken for an answer
    /// with no rows, that would be seen by nobody.
    #[test]
    fn a_folder_that_a_whole_index_refuses_is_not_taken_for_found() -> Result<()> {
        let (output, _out) = std::io::pipe()?;
        let mut held = held(output, thread::spawn(|| Ok(())))?;
        let words = r#""error":"the index of /r has no folder /r/d","code":"not_in_index""#;
        let line = format!(r#"{{{words},"state":"live","status":"complete"}}"#);
        held.lines.send(Ok(line))?;
        let found = held.watcher.found().map_err(|e| e.to_string());
        let wrong = found.err().ok_or("it was taken for found")?;
        assert!(wrong.contains("not_in_index"), "{wrong}");
        Ok(())
    }

    /// The program lists its first folder when it has written its first line. Whoever makes the
    /// changes must go on then, or none of them falls into the first scan.
    #[test]
    fn the_first_line_is_waited_for_and_not_the_last_of_the_empty_ones() -> Result<()> {
        let (output, mut out) = std::io::pipe()?;
        let (go_on, waits) = channel::<()>();
        let filler = thread::spawn(move || {
            let _ = waits.recv(); // Dropped: an error means the same, that it may end.
            Ok(())
        });
        out.write_all(b"\n\n{\"watching\":1}\n")?;
        let held = held(output, filler)?;
        let (send, released) = channel();
        thread::spawn(move || send.send(held.release().map(drop).map_err(|e| e.to_string())));
        let released = released.recv_timeout(LIMIT);
        drop(go_on);
        released.map_err(|_| "it waits for the filler")??;
        Ok(())
    }

    /// X103. The answer to a search is long, and must not meet our own empty lines in the pipe.
    #[test]
    fn a_long_line_is_not_cut_by_the_empty_ones_that_fill_the_pipe() -> Result<()> {
        const LONG: usize = 12_000;
        const COUNT: usize = 100;
        let (mut output, mut out) = std::io::pipe()?;
        let filler = fill(&mut output, &out)?;
        let hello = "{\"watching\":1}\n";
        let mut first = out.try_clone()?;
        // It waits for room, as the program does.
        let first = thread::spawn(move || first.write_all(hello.as_bytes()));
        let mut watcher = held(output, filler)?.release()?;
        first.join().map_err(|_| "the writer panicked")??;
        // Nobody takes it here, but what has to come before it has been done.
        assert!(watcher.send(r#"{"search":""}"#).is_err());
        let line = "x".repeat(LONG) + "\n";
        let program = thread::spawn(move || -> std::io::Result<()> {
            (0..COUNT).try_for_each(|_| out.write_all(line.as_bytes()))
        });
        let lengths: std::io::Result<Vec<usize>> =
            watcher.answers.iter().map(|line| Ok(line?.len())).collect();
        program.join().map_err(|_| "the writer panicked")??;
        assert_eq!(lengths?, [LONG; COUNT]);
        Ok(())
    }
}
