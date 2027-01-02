//! The forms of a question that are more than words (chunk 4, DK-C4), each asked with
//! `kojast search` and compared with a naive search: the test reads the tree it made from the
//! disk itself and looks at every entry of it. What a text means is in
//! `reports/Design note, what a question can say.md`.

mod below;
mod endings;
mod orders;
mod size_and_time;

use std::fs;
use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

use kojast::{Entry, Index, Kind, Row, SavedIndex, save};
use serde_json::Value;

use crate::{Engine, Fallible, Home, TO_SETTLE, TestResult, assert_said};

/// An entry as the naive search sees it.
#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub kind: Kind,
    pub size: Option<u64>,
    pub modified: i64,
}

impl Item {
    /// As a search compares names: letter by letter in lower case.
    pub fn name(&self) -> String {
        let name = self.path.file_name().unwrap_or_default().to_string_lossy();
        name.chars().flat_map(char::to_lowercase).collect()
    }

    /// Whether it is below `folder`, at any depth. A folder is not below itself.
    pub fn is_below(&self, folder: &str) -> bool {
        self.path != Path::new(folder) && self.path.starts_with(folder)
    }

    pub fn is_file(&self) -> bool {
        self.kind == Kind::File
    }
}

/// Every entry below `root` as the disk has it, in the order of their paths.
fn on_the_disk(root: &Path) -> Fallible<Vec<Item>> {
    let (mut items, mut folders) = (Vec::new(), vec![root.to_path_buf()]);
    while let Some(folder) = folders.pop() {
        for item in fs::read_dir(folder)? {
            let item = item?;
            let about = fs::symlink_metadata(item.path())?;
            let kind = if about.is_dir() {
                folders.push(item.path());
                Kind::Folder
            } else if about.is_file() {
                Kind::File
            } else {
                Kind::Link
            };
            let modified = about.modified()?.duration_since(UNIX_EPOCH)?;
            items.push(Item {
                path: item.path().strip_prefix(root)?.to_path_buf(),
                kind,
                size: about.is_file().then_some(about.len()),
                modified: i64::try_from(modified.as_secs())?,
            });
        }
    }
    items.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(items)
}

/// A new file of so many bytes, last changed at this second, with the folders it is in.
pub fn write_file(path: &Path, size: u64, modified: i64) -> TestResult {
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    let file = fs::File::create_new(path)?;
    file.set_len(size)?;
    file.set_modified(UNIX_EPOCH + Duration::from_secs(u64::try_from(modified)?))?;
    Ok(())
}

/// A tree that `kojast search` can be asked about: of an engine that follows it, and of a
/// saved index of it.
pub struct Tree {
    /// The first to go: it has the tree open.
    engine: Option<Engine>,
    home: Home,
    root: PathBuf,
    saved: PathBuf,
    pub items: Vec<Item>,
}

impl Tree {
    /// A tree on the disk: what `make` puts into the folder that it is given.
    pub fn on_the_disk(make: impl FnOnce(&Path) -> TestResult) -> Fallible<Self> {
        let home = Home::new()?;
        let root = std::path::absolute(home.path("tree"))?;
        fs::create_dir(&root)?;
        make(&root)?;
        let mut engine = home.serve(&root)?;
        engine.assert_serves();
        engine.settle(&root)?;
        let saved = home.path("saved");
        let mut index = home.command();
        let index = index.args(["index", "--root"]).arg(&root);
        let index = index.arg("--index-file").arg(&saved).output()?;
        assert_said(&index, 0, &["status: complete"]);
        Ok(Tree {
            engine: Some(engine),
            home,
            items: on_the_disk(&root)?,
            root,
            saved,
        })
    }

    /// A tree that no disk has to hold, as a saved index: names that differ only in case, on
    /// Windows too, and a file whose size is not known.
    pub fn made_up(mut items: Vec<Item>) -> Fallible<Self> {
        items.sort_by(|a, b| a.path.cmp(&b.path));
        let row = |item: &Item| {
            let entry = Entry::new(item.kind, item.size, item.modified);
            Row::new(item.path.clone(), entry)
        };
        let home = Home::new()?;
        let root = std::path::absolute("/made-up")?;
        let saved = home.path("saved");
        let index = SavedIndex {
            root: root.clone(),
            taken_at: 1000,
            refused: Vec::new(),
            failed: Vec::new(),
            entries: Index::from_rows(items.iter().map(row).collect())
                .map_err(|why| format!("{why:?}"))?,
        };
        save(&index, &saved)?;
        Ok(Tree {
            engine: None,
            home,
            root,
            saved,
            items,
        })
    }

    /// The full path of `below`, which is written with `/`, as one types it on this system.
    pub fn typed(&self, below: &str) -> Fallible<String> {
        typed(&self.root, below)
    }

    fn of_the_engine(&self, text: &str, more: &[&str]) -> Fallible<Value> {
        let more = [&["--json"], more].concat();
        let start = Instant::now();
        loop {
            let output = self.home.search(text, Some(&self.root), &more)?;
            assert_said(&output, 0, &[]);
            let answer: Value = serde_json::from_slice(&output.stdout)?;
            // The disk is quiet, but the system may still report what is known already.
            if answer["state"] == "live" {
                assert_eq!(answer["status"], "complete", "{text}: {answer}");
                return Ok(answer);
            }
            assert!(start.elapsed() < TO_SETTLE, "{text}: {answer}");
        }
    }

    fn with_saved<'a>(&'a self, more: &[&'a str]) -> Fallible<Vec<&'a str>> {
        let saved = self.saved.to_str().ok_or("odd path")?;
        Ok([&["--index-file", saved], more].concat())
    }

    /// What is answered to `text`: by the engine, if there is one, and from the saved index.
    pub fn answers(&self, text: &str, more: &[&str]) -> Fallible<Vec<Value>> {
        let mut answers = Vec::new();
        if self.engine.is_some() {
            answers.push(self.of_the_engine(text, more)?);
        }
        let more = [&["--json"], more].concat();
        let output = self.home.search(text, None, &self.with_saved(&more)?)?;
        assert_said(&output, 0, &[]);
        answers.push(serde_json::from_slice(&output.stdout)?);
        Ok(answers)
    }

    /// Every answer to `text` has to have exactly these rows, in the order of their paths.
    /// Gives back how the text was read, which is the same in each.
    pub fn assert_finds(&self, text: &str, is_row: impl Fn(&Item) -> bool) -> Fallible<Value> {
        let expected: Vec<&Item> = self.items.iter().filter(|item| is_row(item)).collect();
        // Else an engine that finds nothing, or one that drops nothing, could be right.
        assert!(!expected.is_empty(), "{text}: nothing is expected");
        assert!(expected.len() < self.items.len(), "{text}: all is expected");
        let answers = self.answers(text, &["--limit", "0"])?;
        for answer in &answers {
            assert_rows(text, answer, &expected, expected.len())?;
            assert_eq!(answer["read"], answers[0]["read"], "{text}");
        }
        Ok(answers[0]["read"].clone())
    }

    /// The line that tells people how `text` was read.
    pub fn told(&self, text: &str) -> Fallible<String> {
        let output = self.home.search(text, None, &self.with_saved(&[])?)?;
        assert_said(&output, 0, &[]);
        let said = String::from_utf8(output.stdout)?;
        let line = said.lines().find(|line| line.starts_with("read as:"));
        Ok(line.ok_or_else(|| format!("{text}: {said}"))?.to_string())
    }

    /// `text` has to be refused, with the exit code 1 and no rows, by the engine and by the
    /// saved index alike. Gives back the engine's own line, with its `code`, which has to be
    /// this one.
    pub fn refused(&self, text: &str, code: &str) -> Fallible<Value> {
        let saved = self.home.search(text, None, &self.with_saved(&[])?)?;
        let start = Instant::now();
        loop {
            let output = self.home.search(text, Some(&self.root), &["--json"])?;
            for output in [&output, &saved] {
                assert_said(output, 1, &[]);
                assert!(output.stdout.is_empty(), "{text}: {output:?}");
            }
            let said = String::from_utf8(output.stderr)?;
            let line = said.lines().find(|line| line.starts_with('{'));
            let error: Value = serde_json::from_str(line.ok_or("no line of JSON")?)?;
            assert_eq!(error["code"], code, "{text}: {error}");
            assert!(error["error"].is_string(), "{text}: {error}");
            // Only an error that says how the index stands can say that it is behind.
            if error["state"] != "behind" {
                return Ok(error);
            }
            assert!(start.elapsed() < TO_SETTLE, "{text}: {error}");
        }
    }

    /// What a search of the saved index says when it refuses `text`: words alone.
    pub fn refused_when_saved(&self, text: &str) -> Fallible<String> {
        let output = self.home.search(text, None, &self.with_saved(&[])?)?;
        assert_said(&output, 1, &[]);
        Ok(String::from_utf8(output.stderr)?)
    }
}

/// `root` and what is `below` it, as one types it without quotes.
pub fn typed(root: &Path, below: &str) -> Fallible<String> {
    let root = root.to_str().ok_or("odd path")?;
    if root.contains(' ') {
        return Err(format!("these tests need a temporary folder without a space: {root}").into());
    }
    Ok(match below {
        "" => root.to_string(),
        below => format!("{root}{MAIN_SEPARATOR_STR}{}", native(below)),
    })
}

/// A path of an answer, as it is written on this system.
pub fn native(path: &str) -> String {
    path.replace('/', MAIN_SEPARATOR_STR)
}

/// The rows of `answer` have to be `expected`, in this order, of `total` matches.
#[track_caller]
pub fn assert_rows(text: &str, answer: &Value, expected: &[&Item], total: usize) -> TestResult {
    let rows = answer["results"].as_array().ok_or("no rows")?;
    let path = |row: &Value| Some(PathBuf::from(row["path"].as_str()?));
    let found: Option<Vec<PathBuf>> = rows.iter().map(path).collect();
    let found = found.ok_or("a row without a path")?;
    let expected: Vec<&PathBuf> = expected.iter().map(|item| &item.path).collect();
    // The first difference, and not two lists of a thousand rows.
    for (at, (found, expected)) in found.iter().zip(&expected).enumerate() {
        assert_eq!(found, *expected, "{text}: row {at}");
    }
    assert_eq!(found.len(), expected.len(), "{text}: the number of rows");
    assert_eq!(answer["total"], total, "{text}");
    assert_eq!(answer["truncated"], found.len() < total, "{text}");
    Ok(())
}
