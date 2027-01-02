//! `kojast watch` as a program: how it begins, what it answers, and how it ends when
//! it cannot go on. Whether its index is right is proven by `cargo xtask churn` and
//! the tests in `xtask/src/churn.rs`.

#[cfg(any(target_os = "linux", windows))]
mod answers;
mod denied;

use std::error::Error;
use std::process::Command;

type TestResult = Result<(), Box<dyn Error>>;

#[cfg(any(target_os = "linux", windows))]
mod on_a_real_tree {
    use super::answers::{Answers, LIMIT};
    use super::denied::set_listable;
    use super::*;
    use kojast::{DEFAULT_LIMIT, DEFAULT_VIEW};
    use std::fs;
    use std::io::{BufReader, Read, Write};
    use std::path::{Path, PathBuf};
    use std::process::{Child, ChildStdin, Stdio};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc::{Receiver, channel};
    use std::time::{Duration, Instant};

    struct Watch {
        folder: PathBuf,
        child: Child,
        commands: ChildStdin,
        answers: Answers,
    }

    impl Watch {
        /// Watches the folder `root` in a new folder, with one file in it.
        fn start() -> Result<Self, Box<dyn Error>> {
            Watch::on(new_folder()?)
        }

        /// Watches the folder `root` in `folder`, which is removed at the end.
        fn on(folder: PathBuf) -> Result<Self, Box<dyn Error>> {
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
                answers: Answers::of(answers),
            };
            assert!(watch.answer()?.starts_with(r#"{"watching":"#));
            Ok(watch)
        }

        fn root(&self) -> PathBuf {
            self.folder.join("root")
        }

        /// Empty if it has ended.
        fn answer(&mut self) -> Result<String, Box<dyn Error>> {
            Ok(self.answers.next()?.unwrap_or_default())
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
                if start.elapsed() > LIMIT {
                    return Err(format!("never {state}: {status}").into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        fn error_when_it_ends(&mut self) -> Result<String, Box<dyn Error>> {
            let start = Instant::now();
            while self.child.try_wait()?.is_none() {
                if start.elapsed() > LIMIT {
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

    /// Removed when dropped.
    struct Folder(PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            if let Err(e) = fs::remove_dir_all(&self.0) {
                eprintln!("could not remove {:?}: {e}", self.0);
            }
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

    #[cfg(unix)]
    fn link_to_folder(target: &Path, link: &Path) -> TestResult {
        Ok(std::os::unix::fs::symlink(target, link)?)
    }

    /// A junction, because symbolic links need extra rights on Windows.
    #[cfg(windows)]
    fn link_to_folder(target: &Path, link: &Path) -> TestResult {
        let mut mklink = Command::new("cmd");
        let mklink = mklink.args(["/c", "mklink", "/J"]).arg(link).arg(target);
        let output = mklink.output()?;
        match output.status.success() {
            true => Ok(()),
            false => Err(format!("mklink: {output:?}").into()),
        }
    }

    /// Each batch written there would be a change that makes the next batch. The input is
    /// empty, so a program that does not refuse ends as well, and has made the file.
    #[test]
    fn a_record_of_the_feed_below_the_root_is_refused_and_not_made() -> TestResult {
        let folder = Folder(new_folder()?);
        let at = |path: &str| folder.0.join(path);
        fs::create_dir(at("root/sub"))?;
        // Its path begins with the letters of the root, and it is not in it.
        fs::create_dir(at("root beside"))?;
        link_to_folder(&at("root"), &at("link"))?;
        let watch = |root: PathBuf, record: PathBuf| {
            Command::new(env!("CARGO_BIN_EXE_kojast"))
                .current_dir(at("root"))
                .args(["watch", "--root"])
                .arg(root)
                .arg("--record-feed")
                .arg(record)
                .stdin(Stdio::null())
                .output()
        };
        for (root, record, made) in [
            (at("root"), at("root/feed"), "root/feed"),
            (at("root"), at("root/sub/feed"), "root/sub/feed"),
            (at("root"), "feed".into(), "root/feed"),
            (at("root"), at("root beside/../root/feed"), "root/feed"),
            (at("root"), at("link/sub/feed"), "root/sub/feed"),
            (at("link"), at("root/feed"), "root/feed"),
        ] {
            let output = watch(root, record.clone())?;
            let said = String::from_utf8(output.stderr)?;
            assert_eq!(output.status.code(), Some(1), "{record:?}: {said}");
            assert!(said.contains("is inside the root"), "{record:?}: {said}");
            assert!(output.stdout.is_empty(), "{record:?}: it began to watch");
            assert!(!at(made).exists(), "{record:?} was made");
        }
        let output = watch(at("root"), at("root beside/feed"))?;
        assert!(output.status.success(), "{output:?}");
        assert!(at("root beside/feed").exists());
        Ok(())
    }

    /// `total`, `truncated`, `limit` and the number of rows, of an answer to `line`.
    fn cut(watch: &mut Watch, line: &str) -> Result<serde_json::Value, Box<dyn Error>> {
        let answer: serde_json::Value = serde_json::from_str(&watch.ask(line)?)?;
        let rows = answer["results"].as_array().ok_or(format!("{answer}"))?;
        let field = |name: &str| answer[name].clone();
        let rows = rows.len();
        Ok(serde_json::json!([
            field("total"),
            field("truncated"),
            field("limit"),
            rows
        ]))
    }

    #[test]
    fn a_plain_search_has_the_default_limit_and_a_request_in_json_its_own() -> TestResult {
        let mut watch = Watch::start()?;
        // Together with `file`, five more than the default limit.
        let total = DEFAULT_LIMIT + 5;
        for n in 1..total {
            fs::write(watch.root().join(format!("file {n}")), "x")?;
        }
        let start = Instant::now();
        while !watch
            .ask("status")?
            .contains(&format!(r#""entries":{total},"#))
        {
            assert!(start.elapsed() < LIMIT);
        }
        // 0 as the default, should it be chosen, sends all.
        let rows = if DEFAULT_LIMIT == 0 {
            total
        } else {
            DEFAULT_LIMIT
        };
        let default = serde_json::json!([total, rows < total, DEFAULT_LIMIT, rows]);
        for line in ["search", "search file", r#"{"search":"file"}"#] {
            assert_eq!(cut(&mut watch, line)?, default, "{line}");
        }
        let all = serde_json::json!([total, false, 0, total]);
        assert_eq!(cut(&mut watch, r#"{"search":"","limit":0}"#)?, all);
        let two = serde_json::json!([total, true, 2, 2]);
        assert_eq!(cut(&mut watch, r#"{"limit":2,"search":"file"}"#)?, two);
        // The text means the same in both forms. Only the last name holds this one.
        let last = total - 1;
        let one = serde_json::json!([1, false, 9, 1]);
        let line = format!(r#"{{"search":"\"FILE {last}\"","limit":9}}"#);
        assert_eq!(cut(&mut watch, &line)?, one);
        let one = serde_json::json!([1, false, DEFAULT_LIMIT, 1]);
        assert_eq!(cut(&mut watch, &format!("search \"FILE {last}\""))?, one);
        Ok(())
    }

    /// `view`, `total` and `hidden` of an answer to `line`.
    fn view(watch: &mut Watch, line: &str) -> Result<serde_json::Value, Box<dyn Error>> {
        let answer: serde_json::Value = serde_json::from_str(&watch.ask(line)?)?;
        let [view, total, hidden] = ["view", "total", "hidden"].map(|name| &answer[name]);
        Ok(serde_json::json!([view, total, hidden]))
    }

    /// The view is made from what the index holds at that moment. That it holds a change
    /// is certain, not waited for: a sync marker comes through the feed after it.
    #[test]
    fn a_folder_is_hidden_from_the_search_after_its_tag_appears() -> TestResult {
        let mut watch = Watch::start()?;
        let folder = watch.root().join("build");
        fs::create_dir(&folder)?;
        fs::write(folder.join("inside"), "x")?;
        settle(&mut watch, 1)?;
        let tidy = r#"{"search":"i","view":"tidy"}"#;
        // `file`, `build` and `inside`.
        assert_eq!(view(&mut watch, tidy)?, serde_json::json!(["tidy", 3, 0]));
        assert_eq!(
            view(&mut watch, "search i")?[0],
            serde_json::json!(DEFAULT_VIEW)
        );

        let tag = folder.join("CACHEDIR.TAG");
        fs::write(&tag, "Signature: 8a477f597d28d172789f06886806bc55")?;
        settle(&mut watch, 2)?;
        // The tag itself has an `i` too.
        assert_eq!(view(&mut watch, tidy)?, serde_json::json!(["tidy", 1, 3]));
        let all = r#"{"search":"i","view":"all"}"#;
        assert_eq!(view(&mut watch, all)?, serde_json::json!(["all", 4, 0]));

        fs::remove_file(&tag)?;
        settle(&mut watch, 3)?;
        assert_eq!(view(&mut watch, tidy)?, serde_json::json!(["tidy", 3, 0]));
        Ok(())
    }

    /// Makes the sync marker `number` and waits until the feed has delivered it and
    /// nothing is left to do; every earlier change is then in the index
    /// (`changes_by_several_threads_at_once_come_in_order_before_a_later_one`).
    fn settle(watch: &mut Watch, number: usize) -> TestResult {
        let marker = format!(".kojast-sync-{number}");
        fs::write(watch.root().join(&marker), "")?;
        let start = Instant::now();
        loop {
            let status: serde_json::Value = serde_json::from_str(&watch.ask("status")?)?;
            if status["marker"] == marker && status["state"] == "live" {
                return Ok(());
            }
            assert!(start.elapsed() < LIMIT, "{status}");
        }
    }

    /// X29 of phase three, repaired by W45. The records are as in
    /// `a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set`.
    #[cfg(windows)]
    #[test]
    fn a_change_through_a_short_name_set_by_hand_is_followed() -> TestResult {
        let folder = new_folder()?;
        let root = folder.join("root");
        fs::write(root.join("written long name.text"), "x")?;
        fs::write(root.join("deleted long name.text"), "x")?;
        fs::create_dir(root.join("a long folder name"))?;
        let mut watch = Watch::on(folder)?;
        settle(&mut watch, 1)?;
        for (name, short) in [
            ("written long name.text", "OTHER.TXT"),
            ("deleted long name.text", "SECOND.TXT"),
            ("a long folder name", "FOLDER"),
        ] {
            let mut fsutil = Command::new("fsutil");
            let set = fsutil.args(["file", "setshortname"]);
            let output = set.arg(root.join(name)).arg(short).output()?;
            assert!(output.status.success(), "{output:?}");
        }
        fs::write(root.join("OTHER.TXT"), "12345")?;
        fs::write(root.join(r"FOLDER\new"), "x")?;
        fs::remove_file(root.join("SECOND.TXT"))?;
        settle(&mut watch, 2)?;

        let all = watch.ask(r#"{"search":"n","view":"all"}"#)?;
        let answer: serde_json::Value = serde_json::from_str(&all)?;
        let said = ["status", "state"].map(|name| &answer[name]);
        assert_eq!(said, ["complete", "live"], "{answer}");
        let entries = answer["results"].as_array().ok_or("no results")?;
        let find = |path: &str| entries.iter().find(|entry| entry["path"] == path);
        let written = find("written long name.text").ok_or("not found")?;
        assert_eq!(written["size"], 5);
        assert!(find("deleted long name.text").is_none(), "it is gone");
        assert!(find(r"a long folder name\new").is_some(), "it is there");
        Ok(())
    }

    /// An output that makes a sync marker while it takes the first line.
    struct MarksFirst<W> {
        marker: Option<PathBuf>,
        out: W,
    }

    impl<W: Write> Write for MarksFirst<W> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if let Some(marker) = self.marker.take() {
                fs::write(marker, "")?;
            }
            self.out.write(bytes)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.out.flush()
        }
    }

    /// The first line says that no change can be missed any more. So a marker made at
    /// that moment, before the first folder is listed, must come through the feed.
    #[test]
    fn a_marker_made_as_soon_as_the_root_is_watched_is_not_missed() -> TestResult {
        let folder = Folder(new_folder()?);
        let root = folder.0.join("root");
        let (later, mut commands) = std::io::pipe()?;
        let (answers, out) = std::io::pipe()?;
        let watch = std::thread::spawn(move || {
            let out = MarksFirst {
                marker: Some(root.join(".kojast-sync-1")),
                out,
            };
            let ended = kojast::watch(&root, None, BufReader::new(later), out);
            ended.map_err(|e| e.to_string())
        });
        let answers = Answers::of(answers);
        answers.next()?.ok_or("no first line")?;
        let start = Instant::now();
        loop {
            writeln!(commands, "status")?;
            let status = answers.json()?;
            if status["marker"] == ".kojast-sync-1" && status["state"] == "live" {
                break;
            }
            assert!(start.elapsed() < LIMIT, "{status}");
        }
        drop(commands);
        watch.join().map_err(|_| "it panicked")??;
        Ok(())
    }

    /// `kind`, `size` and `modified` of the only entry that `line` finds.
    fn only(watch: &mut Watch, line: &str) -> Result<serde_json::Value, Box<dyn Error>> {
        let answer: serde_json::Value = serde_json::from_str(&watch.ask(line)?)?;
        assert_eq!(answer["total"], 1, "{answer}");
        let [kind, size, modified] =
            ["kind", "size", "modified"].map(|name| &answer["results"][0][name]);
        Ok(serde_json::json!([kind, size, modified]))
    }

    /// K27 in `docs/decisions.md`: while the file is open its size and time may be old, and
    /// nothing is said about them here. That it is open during the whole scan is certain:
    /// it is opened before the program starts and closed after the index is live.
    #[test]
    fn a_file_that_was_open_during_the_scan_is_right_after_it_is_closed() -> TestResult {
        let folder = new_folder()?;
        let path = folder.join("root").join("held");
        let mut file = fs::File::create_new(&path)?;
        file.write_all(&[0; 5000])?;
        let mut watch = Watch::on(folder)?;
        settle(&mut watch, 1)?;
        assert_eq!(only(&mut watch, "search held")?[0], "file");

        file.write_all(&[0; 3000])?;
        let time = std::time::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        file.set_modified(time)?;
        drop(file);
        settle(&mut watch, 2)?;
        let closed = serde_json::json!(["file", 8000, 1_000_000_000]);
        assert_eq!(only(&mut watch, "search held")?, closed);
        Ok(())
    }

    /// Counts the writes and flushes that reach it.
    #[derive(Default)]
    struct Counts {
        text: Vec<u8>,
        writes: usize,
        flushes: usize,
    }

    #[derive(Clone, Default)]
    struct Counting(std::sync::Arc<std::sync::Mutex<Counts>>);

    impl Counting {
        fn counts(&self) -> std::io::Result<std::sync::MutexGuard<'_, Counts>> {
            self.0.lock().map_err(|_| std::io::Error::other("poisoned"))
        }
    }

    impl Write for Counting {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let mut counts = self.counts()?;
            counts.writes += 1;
            counts.text.write(bytes)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.counts()?.flushes += 1;
            Ok(())
        }
    }

    /// Whatever the state is when a line is answered: the count does not depend on it.
    #[test]
    fn an_answer_is_one_write_and_one_flush() -> TestResult {
        let folder = Folder(new_folder()?);
        let out = Counting::default();
        let commands = std::io::Cursor::new("status\nsearch\nsearch file\nnonsense\n");
        kojast::watch(&folder.0.join("root"), None, commands, out.clone())?;
        let out = out.counts()?;
        let lines = out.text.iter().filter(|byte| **byte == b'\n').count();
        assert_eq!((lines, out.writes, out.flushes), (5, 5, 5));
        Ok(())
    }

    #[test]
    fn a_request_that_is_not_understood_is_an_error_and_not_a_guess() -> TestResult {
        let mut watch = Watch::start()?;
        for line in [
            "{",
            "{}",
            r#"{"search":"file""#,
            r#"{"search":"file"} more"#,
            r#"{"search":5}"#,
            r#"{"limit":0}"#,
            r#"{"search":"file","limit":-1}"#,
            r#"{"search":"file","limit":"0"}"#,
            r#"{"search":"file","limit":null}"#,
            r#"{"search":"file","limt":0}"#,
            r#"{"search":"file","search":"other"}"#,
            r#"{"search":"file","view":"none"}"#,
            r#"{"search":"file","view":"Tidy"}"#,
            r#"{"search":"file","view":""}"#,
            r#"{"search":"file","view":null}"#,
            r#"{"search":"file","sort":"name"}"#,
            r#"{"search":"file","problems":-1}"#,
            r#"{"status":false}"#,
            r#"{"status":true,"limit":1}"#,
            r#"{"status":true,"search":"file"}"#,
        ] {
            let answer: serde_json::Value = serde_json::from_str(&watch.ask(line)?)?;
            let error = answer["error"]
                .as_str()
                .ok_or(format!("{line}: {answer}"))?;
            assert!(error.contains("request not understood"), "{line}: {error}");
            assert_eq!(answer.as_object().map(serde_json::Map::len), Some(1));
        }
        // It goes on, and a text that begins like a request can still be searched for.
        let answer = watch.ask("search {")?;
        assert!(answer.contains(r#""results":[]"#), "{answer}");
        Ok(())
    }

    /// K70 in `docs/decisions.md`. Words within another are not counted, as `w0` here.
    #[test]
    fn more_than_64_words_are_an_error_line_and_not_an_answer() -> TestResult {
        let mut watch = Watch::start()?;
        let words = |count| String::from_iter((0..count).map(|n| format!("w0 w{n:02} ")));
        let answer = watch.ask(&format!("search {}", words(64)))?;
        assert!(answer.contains(r#""total":0"#), "{answer}");
        let expected =
            r#"{"error":"the search has more than 64 words, not counting those within another"}"#;
        assert_eq!(watch.ask(&format!("search {}", words(65)))?, expected);
        Ok(())
    }

    /// DK-E2a. What a text holds that is not built is an error with the code `unsupported`,
    /// byte for byte, on the engine's own input as for a client; the same letters in quotes
    /// are looked for, and the answer names them.
    #[test]
    fn what_is_not_built_is_an_error_with_its_code_and_in_quotes_it_is_letters() -> TestResult {
        let mut watch = Watch::start()?;
        let in_quotes = "in quotes it is looked for as letters";
        for (line, error) in [
            ("search a|b", format!("| (or) is not built; {in_quotes}")),
            (
                r#"{"search":"file size:1kb"}"#,
                format!("size: (a size) is not built; {in_quotes}"),
            ),
            (
                "search regex:x",
                format!("regex: is not built; {in_quotes}"),
            ),
            (
                "search *.r*",
                format!("* (any letters) is not built; {in_quotes}"),
            ),
            (
                "search audio:song",
                format!(
                    "audio:song is not built: write a space behind the colon, as in folder: src; \
                     {in_quotes}"
                ),
            ),
            (
                "search src/main",
                format!("src/main (a part of a path) is not built; {in_quotes}"),
            ),
            (
                "search /srv /srv/dir file",
                "below several folders is not built: /srv/dir".to_string(),
            ),
            (
                r#"search "/srv/my dir" "/srv/my dir" file"#,
                "below several folders is not built: /srv/my dir".to_string(),
            ),
        ] {
            let expected = format!(r#"{{"error":"{error}","code":"unsupported"}}"#);
            assert_eq!(watch.ask(line)?, expected, "{line}");
        }
        // It goes on.
        let answer = watch.ask(r#"search "a|b" FILE"#)?;
        let answer: serde_json::Value = serde_json::from_str(&answer)?;
        let words = serde_json::json!(["file", "a|b"]);
        assert_eq!(answer["read"]["words"], words, "{answer}");
        assert_eq!(answer["total"], 0, "{answer}");
        Ok(())
    }

    /// The bytes of version 1 of the protocol, which version 2 keeps. The fields are named
    /// in the order in which the type of the request has them.
    #[test]
    fn each_error_is_byte_for_byte_that_of_version_1() -> TestResult {
        let mut watch = Watch::start()?;
        for (line, error) in [
            (r#"dance "x""#, r#"unknown command \"dance\""#),
            ("", r#"unknown command \"\""#),
            (
                r#"{"search":"a","limt":1}"#,
                "request not understood: unknown field `limt`, expected one of `search`, \
                 `limit`, `view`, `sort`, `problems` at line 1 column 20",
            ),
            (
                r#"{"limit":1}"#,
                "request not understood: missing field `search` at line 1 column 11",
            ),
            (
                r#"{"status":true,"x":1}"#,
                "request not understood: unknown field `x`, expected `status` or `problems` \
                 at line 1 column 18",
            ),
            (
                r#"{"status":false}"#,
                "request not understood: status can only be true",
            ),
        ] {
            assert_eq!(watch.ask(line)?, format!(r#"{{"error":"{error}"}}"#));
        }
        watch.commands.write_all(b"search \xff\n")?;
        let expected = r#"{"error":"the line is not valid UTF-8"}"#;
        assert_eq!(watch.answer()?, expected);
        Ok(())
    }

    #[test]
    fn the_status_can_be_asked_for_in_json_with_every_problem() -> TestResult {
        let mut watch = Watch::start()?;
        watch.wait_for_state("live")?;
        set_listable(&watch.root(), false)?;
        watch.wait_for_state("degraded")?;
        for line in [
            "status",
            r#"{"status":true}"#,
            r#"{"status":true,"problems":0}"#,
        ] {
            let status: serde_json::Value = serde_json::from_str(&watch.ask(line)?)?;
            assert_eq!(status["entries"], 0, "{line}: {status}");
            for list in ["unwatched_folders", "refused_folders"] {
                assert_eq!(status[list]["count"], 1, "{line}: {status}");
                assert_eq!(status[list]["first"][0]["path"], "", "{line}: {status}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_line_that_is_not_text_is_an_error_and_not_the_end() -> TestResult {
        let mut watch = Watch::start()?;
        watch.commands.write_all(b"search \xff\n")?;
        let answer = watch.answer()?;
        assert!(answer.contains("not valid UTF-8"), "{answer}");
        assert!(watch.ask("status")?.contains(r#""state""#));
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

    /// The commands of a program that asks one question before it lets the scan begin.
    /// `watch` reads on only when the first line is in the queue of the index.
    struct AskFirst<R> {
        first: Option<Vec<u8>>,
        queued: Option<std::sync::mpsc::Sender<()>>,
        later: R,
    }

    impl<R: Read> Read for AskFirst<R> {
        fn read(&mut self, room: &mut [u8]) -> std::io::Result<usize> {
            if let Some(first) = self.first.take() {
                return first.as_slice().read(room);
            }
            if let Some(queued) = self.queued.take() {
                queued.send(()).map_err(std::io::Error::other)?;
            }
            self.later.read(room)
        }
    }

    /// An output that takes nothing before the first question is in the queue.
    struct HeldOutput<W> {
        queued: Option<Receiver<()>>,
        out: W,
    }

    impl<W: Write> Write for HeldOutput<W> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if let Some(queued) = self.queued.take() {
                queued.recv().map_err(std::io::Error::other)?;
            }
            self.out.write(bytes)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.out.flush()
        }
    }

    /// An engine that was asked before its first scan began.
    struct Held {
        /// The next line is the answer to the first question.
        answers: Answers,
        commands: std::io::PipeWriter,
        watch: std::thread::JoinHandle<Result<(), String>>,
    }

    /// The first scan is held, not raced: `watch` writes its first line before it asks
    /// for the first folder, and that line is not taken until the search is queued. So
    /// the search comes before every listing.
    fn held(root: PathBuf, first: &str) -> Result<Held, Box<dyn Error>> {
        let first = format!("{first}\n").into_bytes();
        let (send, queued) = channel();
        let (later, commands) = std::io::pipe()?;
        let (answers, out) = std::io::pipe()?;
        let watch = std::thread::spawn(move || {
            let commands = AskFirst {
                first: Some(first),
                queued: Some(send),
                later,
            };
            let out = HeldOutput {
                queued: Some(queued),
                out,
            };
            let ended = kojast::watch(&root, None, BufReader::new(commands), out);
            ended.map_err(|e| e.to_string())
        });
        let answers = Answers::of(answers);
        assert!(answers.json()?["watching"].is_string());
        Ok(Held {
            answers,
            commands,
            watch,
        })
    }

    /// It finds nothing although `file` is there.
    #[test]
    fn a_search_during_the_first_scan_says_so_and_a_later_one_is_complete() -> TestResult {
        let folder = Folder(new_folder()?);
        let Held {
            answers,
            mut commands,
            watch,
        } = held(folder.0.join("root"), "search file")?;
        assert_held(&answers.json()?);

        let start = Instant::now();
        loop {
            writeln!(commands, "search file")?;
            let later = answers.json()?;
            if later["state"] == "live" {
                assert_eq!(later["status"], "complete", "{later}");
                assert_eq!(later["reasons"], serde_json::json!([]), "{later}");
                assert_eq!(later["results"][0]["path"], "file", "{later}");
                break;
            }
            assert_eq!(later["status"], "partial", "{later}");
            assert!(start.elapsed() < LIMIT, "{later}");
        }
        drop(commands);
        watch.join().map_err(|_| "it panicked")??;
        Ok(())
    }

    /// DK-E2b. The folder is there and not listed yet, so the error says that the index is not
    /// whole, and asked again later the same question is answered.
    #[test]
    fn a_folder_asked_for_while_the_scan_runs_is_an_error_that_says_the_index_is_not_whole()
    -> TestResult {
        let folder = Folder(new_folder()?);
        let root = std::path::absolute(folder.0.join("root"))?;
        fs::create_dir(root.join("sub"))?;
        fs::write(root.join("sub/file below"), "")?;
        let below = root.join("sub");
        let below = below.to_str().ok_or("odd path")?;
        let question = serde_json::json!({ "search": format!("\"{below}\" file") }).to_string();
        let Held {
            answers,
            mut commands,
            watch,
        } = held(root.clone(), &question)?;
        let error = answers.json()?;
        assert_eq!(error["code"], "not_in_index", "{error}");
        assert_eq!(error["state"], "scanning", "{error}");
        assert_eq!(error["status"], "partial", "{error}");
        let words = error["error"].as_str().ok_or("no words")?;
        assert!(words.contains("has no folder"), "{words}");
        assert!(words.contains(below), "{words}");
        assert!(error.get("results").is_none(), "{error}");

        let start = Instant::now();
        loop {
            writeln!(commands, "{question}")?;
            let later = answers.json()?;
            if later["state"] == "live" {
                assert_eq!(later["status"], "complete", "{later}");
                assert_eq!(later["total"], 1, "{later}");
                let path = Path::new("sub").join("file below");
                assert_eq!(later["results"][0]["path"], serde_json::json!(path));
                break;
            }
            assert_eq!(later["status"], "partial", "{later}");
            assert!(start.elapsed() < LIMIT, "{later}");
        }
        drop(commands);
        watch.join().map_err(|_| "it panicked")??;
        Ok(())
    }

    /// An answer given before any folder was listed.
    #[track_caller]
    fn assert_held(answer: &serde_json::Value) {
        assert_eq!(answer["results"], serde_json::json!([]), "{answer}");
        assert_eq!(answer["status"], "partial", "{answer}");
        assert_eq!(answer["state"], "scanning", "{answer}");
        let reasons = serde_json::json!(["scanning"]);
        assert_eq!(answer["reasons"], reasons, "{answer}");
        assert_eq!(answer["unwatched_folders"]["count"], 0, "{answer}");
        assert!(answer["pending"].as_u64() >= Some(1), "{answer}");
    }

    /// The same with the program itself. Its output is a pipe that is full, so it cannot
    /// write its first line, and does not ask for the first folder, until the pipe is
    /// read. It is read only when the program has taken in a second line much longer
    /// than all that can lie in between, and so has queued the first.
    /// On Linux only: filling a pipe to the last byte needs writes that do not wait, and
    /// on Windows those need `unsafe`.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_program_says_that_its_first_scan_is_not_finished() -> TestResult {
        use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
        let folder = Folder(new_folder()?);
        let (mut answers, mut out) = std::io::pipe()?;
        let flags = fcntl_getfl(&out)?;
        fcntl_setfl(&out, flags | OFlags::NONBLOCK)?;
        let mut filled = 0;
        let full = loop {
            match out.write(b"-") {
                Ok(written) => filled += written,
                Err(e) => break e,
            }
        };
        assert_eq!(full.kind(), std::io::ErrorKind::WouldBlock);
        fcntl_setfl(&out, flags)?;

        let mut child = Command::new(env!("CARGO_BIN_EXE_kojast"))
            .args(["watch", "--root"])
            .arg(folder.0.join("root"))
            .stdin(Stdio::piped())
            .stdout(out)
            .spawn()?;
        let mut commands = child.stdin.take().ok_or("no input")?;
        writeln!(commands, "search file")?;
        writeln!(commands, "search {}", "z".repeat(4 << 20))?;
        drop(commands);

        answers.read_exact(&mut vec![0; filled])?;
        let answers = Answers::of(answers);
        let hello = answers.json()?;
        assert!(hello["watching"].is_string(), "{hello}");
        let answer = answers.json()?;
        // Read to the end, so that the program can end.
        answers.json()?;
        assert_eq!(answers.next()?, None);
        assert!(child.wait()?.success());
        assert_held(&answer);
        Ok(())
    }

    /// An ordinary user can bring only the root into this state, on both systems: any
    /// other folder that cannot be watched cannot be listed either, and is then refused
    /// and no longer wanted. The status says when the state is reached; from then on the
    /// root stays unwatched, so the search is certain to come after it.
    #[test]
    fn a_search_while_the_root_is_unwatched_says_so() -> TestResult {
        let mut watch = Watch::start()?;
        watch.wait_for_state("live")?;
        set_listable(&watch.root(), false)?;
        watch.wait_for_state("degraded")?;
        let answer: serde_json::Value = serde_json::from_str(&watch.ask("search file")?)?;
        assert_eq!(answer["status"], "partial", "{answer}");
        assert_eq!(
            answer["unwatched_folders"]["first"][0]["path"], "",
            "{answer}"
        );
        let reasons = answer["reasons"].as_array().ok_or("no reasons")?;
        for reason in ["degraded", "denied"] {
            assert!(reasons.contains(&reason.into()), "{answer}");
        }
        // Not only `degraded`: what the change of access itself caused may still come in.
        assert!(answer["state"] != "live" && answer["state"] != "scanning");
        assert_eq!(answer["results"], serde_json::json!([]), "{answer}");
        Ok(())
    }

    /// Not on Linux: there the watch of the root ends when it cannot be listed, nobody
    /// reports that it can be again, and the state stays `degraded`.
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
        let folder = Folder(new_folder()?);
        let root = folder.0.join("root");
        fs::create_dir_all(root.join(r"a\b"))?;
        fs::write(root.join(r"a\b\deep"), "x")?;
        let (mut record, record_end) = std::io::pipe()?;
        let record_end = fs::File::from(std::os::windows::io::OwnedHandle::from(record_end));
        let (commands_end, mut commands) = std::io::pipe()?;
        let (answers, answers_end) = std::io::pipe()?;
        let answers = Answers::of(answers);
        let watched = root.clone();
        let watch = std::thread::spawn(move || {
            let commands = BufReader::new(commands_end);
            let ended = kojast::watch(&watched, Some(record_end), commands, answers_end);
            ended.map_err(|e| e.to_string())
        });
        let mut ask = |command: &str| -> Result<serde_json::Value, Box<dyn Error>> {
            if !command.is_empty() {
                writeln!(commands, "{command}")?;
            }
            answers.json()
        };
        ask("")?;
        let start = Instant::now();
        while ask("status")?["state"] != "live" {
            assert!(start.elapsed() < LIMIT);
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
            assert!(start.elapsed() < LIMIT, "{status}");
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
            assert!(start.elapsed() < LIMIT);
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
