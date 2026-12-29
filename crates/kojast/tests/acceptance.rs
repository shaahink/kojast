//! Acceptance tests on the real file system: what the walk finds, what it admits
//! it could not see, and what survives saving, loading and the command line.
//!
//! No test here skips itself. The unreadable-folder tests fail when run by a user
//! who can read everything (root), because they would prove nothing.

use std::collections::BTreeMap;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use kojast::{
    Answer, DEFAULT_LIMIT, Entry, Found, Index, Kind, Problem, Query, Sort, Status, walk,
};
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn Error>>;

/// A new folder under the system's temp folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        // Canonical, so that Windows takes odd names literally ("trail.").
        let temp = fs::canonicalize(std::env::temp_dir())?;
        let dir = temp.join(format!("kojast-test-{}-{n}", std::process::id()));
        fs::create_dir(&dir)?;
        Ok(TempDir(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("could not remove {:?}: {e}", self.0);
        }
    }
}

/// Takes away this user's right to `dir`, and gives it back when dropped.
struct Denied(PathBuf);

impl Denied {
    /// `mode` is the Unix mode to set; Windows always denies listing.
    fn new(dir: &Path, mode: u32) -> io::Result<Self> {
        let denied = Denied(dir.to_path_buf());
        set_denied(dir, Some(mode))?;
        Ok(denied)
    }
}

impl Drop for Denied {
    fn drop(&mut self) {
        if let Err(e) = set_denied(&self.0, None) {
            eprintln!("could not restore access to {:?}: {e}", self.0);
        }
    }
}

#[cfg(unix)]
fn set_denied(dir: &Path, mode: Option<u32>) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = mode.unwrap_or(0o700);
    fs::set_permissions(dir, fs::Permissions::from_mode(mode))
}

#[cfg(windows)]
fn set_denied(dir: &Path, mode: Option<u32>) -> io::Result<()> {
    // S-1-1-0 is "Everyone" in any language; RD is the right to list a folder.
    let change: &[&str] = match mode {
        Some(_) => &["/deny", "*S-1-1-0:(RD)"],
        None => &["/remove:d", "*S-1-1-0"],
    };
    run(Command::new("icacls").arg(plain(dir)).args(change)).map(drop)
}

/// `dir` without the `\\?\` prefix, which cmd and icacls do not all accept.
#[cfg(windows)]
fn plain(dir: &Path) -> PathBuf {
    match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(short) => PathBuf::from(short),
        None => dir.to_path_buf(),
    }
}

#[cfg(unix)]
fn plain(dir: &Path) -> PathBuf {
    dir.to_path_buf()
}

fn run(command: &mut Command) -> io::Result<Output> {
    let output = command.output()?;
    if output.status.success() {
        return Ok(output);
    }
    Err(io::Error::other(format!("{command:?} failed: {output:?}")))
}

#[cfg(unix)]
fn link_to_folder(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// A junction, because symbolic links need extra rights on Windows.
#[cfg(windows)]
fn link_to_folder(target: &Path, link: &Path) -> io::Result<()> {
    let mut mklink = Command::new("cmd");
    mklink.args(["/c", "mklink", "/J"]);
    run(mklink.arg(plain(link)).arg(plain(target))).map(drop)
}

/// Runs the real binary, with its index file at `file`.
fn kojast(file: &Path, args: &[&str], root: Option<&Path>) -> io::Result<Output> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kojast"));
    command.args(args).arg("--index-file").arg(file);
    if let Some(root) = root {
        command.arg("--root").arg(root);
    }
    run(&mut command)
}

/// Writes `size` bytes and sets the time to `half_seconds` halves from 1970.
fn write_file(path: &Path, size: usize, half_seconds: i64) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    file.write_all(&vec![b'x'; size])?;
    let distance = Duration::from_millis(half_seconds.unsigned_abs() * 500);
    file.set_modified(if half_seconds < 0 {
        UNIX_EPOCH - distance
    } else {
        UNIX_EPOCH + distance
    })
}

/// What a tree must look like: kind, and for files size and modified second.
/// Folder and link times are left out, as `docs/matches.md` says.
type Tree = BTreeMap<PathBuf, (Kind, Option<(u64, i64)>)>;

fn tree(index: &Index) -> Tree {
    let mut tree = Tree::new();
    for (path, entry) in &index.entries {
        let details = entry.size.map(|size| (size, entry.modified));
        tree.insert(path.clone(), (entry.kind, details));
    }
    tree
}

/// Fails with the differing lines only, not with two whole trees.
fn assert_tree(index: &Index, expected: &Tree) {
    let found = tree(index);
    let mut differences = Vec::new();
    for (path, entry) in expected {
        if found.get(path) != Some(entry) {
            let instead = found.get(path);
            differences.push(format!("{path:?}: expected {entry:?}, found {instead:?}"));
        }
    }
    for path in found.keys().filter(|path| !expected.contains_key(*path)) {
        differences.push(format!("{path:?}: not expected"));
    }
    let count = differences.len();
    differences.truncate(10);
    assert_eq!(count, 0, "differences, first ten: {differences:#?}");
}

fn paths(problems: &[Problem]) -> Vec<&Path> {
    problems.iter().map(|p| p.path.as_path()).collect()
}

fn result_paths<'a>(results: &[Found<'a>]) -> Vec<&'a Path> {
    results.iter().map(|r| r.path).collect()
}

fn search<'a>(index: &'a Index, text: &str, sort: Sort, limit: usize, now: i64) -> Answer<'a> {
    kojast::search(index, &Query { text, sort, limit }, now)
}

/// An index made by hand, for tests of searching alone.
fn index_of(files: &[(&str, u64)]) -> Index {
    let entry = |size| Entry {
        kind: Kind::File,
        size: Some(size),
        modified: 0,
    };
    Index {
        root: PathBuf::from("root"),
        taken_at: 1000,
        refused: Vec::new(),
        failed: Vec::new(),
        entries: files.iter().map(|(p, s)| (p.into(), entry(*s))).collect(),
    }
}

#[test]
fn fixture_tree_is_returned_exactly() -> TestResult {
    let temp = TempDir::new()?;
    let root = temp.0.join("root");
    fs::create_dir(&root)?;
    let mut expected = Tree::new();

    let folders = ["empty", "a", "a/b", "a/b/c", ".hidden", "سلام", "trail."];
    for folder in folders {
        fs::create_dir(root.join(folder.replace('/', std::path::MAIN_SEPARATOR_STR)))?;
        expected.insert(folder.into(), (Kind::Folder, None));
    }
    let files = [
        ("top.txt", 5, 2_000_000_001, 1_000_000_000),
        ("a/zero", 0, 2, 1),
        ("a/b/c/deep.bin", 70_000, 3_400_000_000, 1_700_000_000),
        (".hidden/old", 1, -3, -2),
        ("سلام/کتاب.pdf", 9, 4_000_000_000, 2_000_000_000),
        ("trail./inside", 3, 0, 0),
    ];
    for (path, size, half_seconds, second) in files {
        let on_disk = root.join(path.replace('/', std::path::MAIN_SEPARATOR_STR));
        write_file(&on_disk, size, half_seconds)?;
        let details = Some((u64::try_from(size)?, second));
        expected.insert(path.into(), (Kind::File, details));
    }
    // Enough folders side by side that several threads work at once.
    for d in 0..100 {
        let folder = PathBuf::from(format!("many{d}"));
        fs::create_dir(root.join(&folder))?;
        for f in 0..5 {
            let path = folder.join(format!("f{f}"));
            write_file(&root.join(&path), f, 20)?;
            let details = Some((u64::try_from(f)?, 10));
            expected.insert(path, (Kind::File, details));
        }
        expected.insert(folder, (Kind::Folder, None));
    }

    // As a user types it: on Windows that form would open "trail." as "trail".
    let index = walk(&plain(&root))?;
    assert_tree(&index, &expected);
    assert_eq!(paths(&index.refused), Vec::<&Path>::new());
    assert_eq!(paths(&index.failed), Vec::<&Path>::new());

    let file = temp.0.join("saved");
    index.save(&file)?;
    assert_eq!(Index::load(&file)?, index);
    Ok(())
}

#[test]
fn links_are_entries_and_are_never_followed() -> TestResult {
    let temp = TempDir::new()?;
    let root = temp.0.join("root");
    let outside = temp.0.join("outside");
    fs::create_dir(&root)?;
    fs::create_dir(&outside)?;
    write_file(&outside.join("not-in-the-index"), 1, 0)?;
    link_to_folder(&outside, &root.join("out"))?;
    link_to_folder(&root, &root.join("loop"))?;
    fs::create_dir(temp.0.join("gone"))?;
    link_to_folder(&temp.0.join("gone"), &root.join("dangling"))?;
    fs::remove_dir(temp.0.join("gone"))?;

    let mut expected = Tree::new();
    for link in ["out", "loop", "dangling"] {
        expected.insert(link.into(), (Kind::Link, None));
    }
    #[cfg(unix)]
    {
        drop(std::os::unix::net::UnixListener::bind(root.join("socket"))?);
        expected.insert("socket".into(), (Kind::Other, None));
    }
    let index = walk(&root)?;
    assert_tree(&index, &expected);
    assert!(index.refused.is_empty() && index.failed.is_empty());
    Ok(())
}

#[test]
fn unreadable_folder_is_refused_and_the_answer_is_partial() -> TestResult {
    let temp = TempDir::new()?;
    let root = temp.0.join("root");
    let secret = root.join("secret");
    fs::create_dir_all(&secret)?;
    write_file(&secret.join("hidden.txt"), 1, 0)?;
    write_file(&root.join("open.txt"), 1, 0)?;
    let _restore = Denied::new(&secret, 0o000)?;
    let denied = fs::read_dir(&secret).map(drop).map_err(|e| e.kind());
    assert_eq!(
        denied,
        Err(io::ErrorKind::PermissionDenied),
        "this user can read everything; run the tests as an ordinary user"
    );

    let index = walk(&root)?;
    assert_eq!(paths(&index.refused), [Path::new("secret")]);
    let expected = Tree::from([
        ("open.txt".into(), (Kind::File, Some((1, 0)))),
        ("secret".into(), (Kind::Folder, None)),
    ]);
    assert_tree(&index, &expected);
    // Partial even when the refused folder has nothing to do with the query.
    assert_eq!(
        search(&index, "open", Sort::Path, 0, 0).status,
        Status::Partial
    );

    let file = temp.0.join("saved");
    let said = kojast(&file, &["index"], Some(&root))?;
    let said = String::from_utf8(said.stdout)?;
    assert!(
        said.contains("partial") && said.contains("secret"),
        "{said}"
    );
    let said = String::from_utf8(kojast(&file, &["search", "open"], None)?.stdout)?;
    assert!(
        said.contains("partial") && said.contains("secret"),
        "{said}"
    );
    assert!(said.contains("denied"), "{said}");
    let output = kojast(&file, &["search", "open", "--json"], None)?;
    let answer: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(answer["status"], "partial");
    assert_eq!(answer["reasons"], json!(["denied"]));
    assert_eq!(answer["refused"][0]["path"], "secret");
    assert_eq!(answer["results"][0]["path"], "open.txt");
    Ok(())
}

/// A folder that can be listed but not entered: names are known, details are not.
#[cfg(unix)]
#[test]
fn entry_that_cannot_be_read_is_counted() -> TestResult {
    let temp = TempDir::new()?;
    let dir = temp.0.join("names-only");
    fs::create_dir(&dir)?;
    write_file(&dir.join("file"), 1, 0)?;
    let _restore = Denied::new(&dir, 0o400)?;
    let denied = fs::metadata(dir.join("file"))
        .map(drop)
        .map_err(|e| e.kind());
    assert_eq!(
        denied,
        Err(io::ErrorKind::PermissionDenied),
        "this user can read everything; run the tests as an ordinary user"
    );

    let index = walk(&temp.0)?;
    assert_eq!(paths(&index.failed), [Path::new("names-only/file")]);
    assert_eq!(search(&index, "", Sort::Path, 0, 0).status, Status::Partial);
    Ok(())
}

/// A name that is not valid Unicode, and how JSON must show it.
#[cfg(unix)]
fn odd_name() -> (OsString, Value) {
    use std::os::unix::ffi::OsStringExt;
    let name = b"bad\xff\xfe.txt".to_vec();
    (OsString::from_vec(name.clone()), json!({ "bytes": name }))
}

#[cfg(windows)]
fn odd_name() -> (OsString, Value) {
    use std::os::windows::ffi::OsStringExt;
    let mut name: Vec<u16> = "bad".encode_utf16().collect();
    name.push(0xD800);
    name.extend(".txt".encode_utf16());
    (OsString::from_wide(&name), json!({ "units": name }))
}

#[test]
fn name_that_is_not_unicode_survives_the_round_trip() -> TestResult {
    let temp = TempDir::new()?;
    let root = temp.0.join("root");
    fs::create_dir(&root)?;
    let (name, name_in_json) = odd_name();
    assert!(name.to_str().is_none());
    write_file(&root.join(&name), 4, 0)?;
    // What a lossy conversion would turn it into: must stay a separate entry.
    let lossy = name.to_string_lossy().into_owned();
    write_file(&root.join(&lossy), 6, 0)?;

    let index = walk(&root)?;
    let expected = Tree::from([
        (PathBuf::from(&name), (Kind::File, Some((4, 0)))),
        (PathBuf::from(&lossy), (Kind::File, Some((6, 0)))),
    ]);
    assert_tree(&index, &expected);
    let file = temp.0.join("saved");
    index.save(&file)?;
    assert_eq!(Index::load(&file)?, index);

    kojast(&file, &["index"], Some(&root))?;
    let output = kojast(&file, &["search", "BAD", "--json", "--sort", "size"], None)?;
    let answer: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(answer["results"][0]["path"], json!(lossy));
    assert_eq!(answer["results"][1]["path"], name_in_json);
    Ok(())
}

#[test]
fn search_matches_part_of_the_name_in_any_case() {
    let index = index_of(&[
        ("Report.TXT", 1),
        ("reports/other", 2),
        ("x/my REPORT", 3),
        ("ÉTÉ", 4),
    ]);
    let found = search(&index, "rePort", Sort::Path, 0, 0);
    let expected = [Path::new("Report.TXT"), Path::new("x/my REPORT")];
    assert_eq!(result_paths(&found.results), expected);
    let found = search(&index, "été", Sort::Path, 0, 0);
    assert_eq!(result_paths(&found.results), [Path::new("ÉTÉ")]);
    assert_eq!(search(&index, "", Sort::Path, 0, 0).results.len(), 4);
}

#[test]
fn sort_by_size_puts_the_largest_first() {
    let mut index = index_of(&[("a", 1), ("b", 30), ("c", 30), ("d", 200)]);
    let folder = Entry {
        kind: Kind::Folder,
        size: None,
        modified: 0,
    };
    index.entries.insert("Folder".into(), folder);
    let found = search(&index, "", Sort::Size, 0, 0);
    let expected = ["d", "b", "c", "a", "Folder"].map(Path::new);
    assert_eq!(result_paths(&found.results), expected);
}

/// The names found by `query` in a list of names, in path order.
fn found<'a>(names: &[&'a str], query: &str) -> Vec<&'a str> {
    let index = index_of(&names.iter().map(|name| (*name, 0)).collect::<Vec<_>>());
    let answer = search(&index, query, Sort::Path, 0, 0);
    let is_found = |name: &&&str| answer.results.iter().any(|row| row.path == Path::new(name));
    names.iter().filter(is_found).copied().collect()
}

#[test]
fn a_space_means_and_and_the_order_does_not_matter() {
    let names = [
        "package.json",
        "my Package (JSON).txt",
        "package json",
        "package.txt",
        "a.json",
    ];
    let both = &names[..3];
    for query in [
        "package json",
        "json package",
        "JSON pack",
        "package    json",
        "  package json ",
        "json package json age",
    ] {
        assert_eq!(found(&names, query), both, "{query:?}");
    }
    assert_eq!(found(&names, "package json txt"), names[1..2]);
    assert_eq!(found(&names, "package json zzz"), [""; 0]);
    for query in ["", " ", "    "] {
        assert_eq!(found(&names, query), names, "{query:?}");
    }
    // Every fragment is looked for in the name, none of them in the folder.
    assert_eq!(found(&["package/a.json"], "package json"), [""; 0]);
}

#[test]
fn a_fragment_in_quotes_keeps_its_spaces() {
    let names = ["my package json.txt", "package  json", "package.json"];
    assert_eq!(found(&names, "\"package json\""), names[..1]);
    assert_eq!(found(&names, "\"PACKAGE  json\""), names[1..2]);
    assert_eq!(found(&names, "txt \"package json\" my"), names[..1]);
    assert_eq!(found(&names, "\"package json\"txt"), names[..1]);
    assert_eq!(found(&names, "\" json\""), names[..2]);
    assert_eq!(found(&names, "\"json\" \"package\""), names);
}

/// So that the list does not jump while the closing quote is still to be typed.
#[test]
fn a_quote_that_is_not_closed_runs_to_the_end() {
    let names = ["my package json.txt", "package  json", "package.json"];
    assert_eq!(found(&names, "\"package json"), names[..1]);
    assert_eq!(found(&names, "txt \"package js"), names[..1]);
    assert_eq!(found(&names, "\"package "), names[..2]);
    for nothing in ["\"", "\"\"", "package \"", "package \"\""] {
        assert_eq!(found(&names, nothing), names, "{nothing:?}");
    }
}

#[test]
fn a_quote_inside_a_word_or_doubled_in_quotes_is_a_letter() {
    let names = ["5\" disk", "a \"b\" c", "5 disk"];
    assert_eq!(found(&names, "5\""), names[..1]);
    assert_eq!(found(&names, "disk 5\""), names[..1]);
    assert_eq!(found(&names, "\"5\"\" d\""), names[..1]);
    assert_eq!(found(&names, "\"a \"\"b\"\" c\""), names[1..2]);
    assert_eq!(found(&names, "\"\"\"\""), names[..2]);
}

/// What an answer says of its rows: `total`, `truncated`, `limit`, and how many it has.
fn cut(answer: &Value) -> (Value, Value, Value, Option<usize>) {
    let field = |name: &str| answer[name].clone();
    let rows = answer["results"].as_array().map(Vec::len);
    (field("total"), field("truncated"), field("limit"), rows)
}

#[test]
fn a_limit_cuts_the_rows_and_the_answer_says_so() -> TestResult {
    let mut index = index_of(&[("a1", 1), ("a2", 1), ("a3", 1), ("a4", 1), ("b", 1)]);
    for (limit, truncated, rows) in [
        (1, true, 1),
        (3, true, 3),
        (4, false, 4),
        (9, false, 4),
        (0, false, 4),
    ] {
        for sort in [Sort::Path, Sort::Size] {
            let answer = search(&index, "a", sort, limit, 0);
            // The first in the order asked for.
            let expected = &["a1", "a2", "a3", "a4"].map(Path::new)[..rows];
            assert_eq!(result_paths(&answer.results), expected);
            let answer = serde_json::to_value(answer)?;
            let expected = (json!(4), json!(truncated), json!(limit), Some(rows));
            assert_eq!(cut(&answer), expected);
            // Nothing is missing from the index, only from the rows.
            assert_eq!(answer["status"], "complete");
        }
    }
    let answer = serde_json::to_value(search(&index, "none", Sort::Path, 1, 0))?;
    assert_eq!(cut(&answer), (json!(0), json!(false), json!(1), Some(0)));

    index.refused.push(Problem {
        path: "b".into(),
        error: "no".into(),
    });
    let answer = serde_json::to_value(search(&index, "a", Sort::Path, 1, 0))?;
    assert_eq!(cut(&answer), (json!(4), json!(true), json!(1), Some(1)));
    assert_eq!(answer["status"], "partial");
    Ok(())
}

#[test]
fn a_limit_in_size_order_keeps_the_largest() {
    let index = index_of(&[("a", 1), ("b", 30), ("c", 30), ("d", 200), ("e", 2)]);
    for (limit, expected) in [
        (1, &["d"][..]),
        (2, &["d", "b"]),
        (4, &["d", "b", "c", "e"]),
    ] {
        let answer = search(&index, "", Sort::Size, limit, 0);
        let expected: Vec<_> = expected.iter().map(Path::new).collect();
        assert_eq!(result_paths(&answer.results), expected);
    }
}

#[test]
fn a_cut_answer_tells_people_how_many_there_are_and_how_to_get_them() {
    let index = index_of(&[("a", 1), ("b", 1), ("c", 1)]);
    let text = |limit| search(&index, "", Sort::Path, limit, 0).to_text(Sort::Path);
    let cut = text(2);
    let expected = "\n3 matches, 2 shown; --limit 0 shows all\n";
    assert!(cut.contains(expected), "{cut}");
    assert!(text(3).contains("\n3 matches\n"), "{}", text(3));
}

#[test]
fn the_command_line_has_a_default_limit_and_takes_another() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    let total = DEFAULT_LIMIT + 5;
    let names: Vec<String> = (0..total).map(|n| format!("f{n}")).collect();
    let files: Vec<(&str, u64)> = names.iter().map(|name| (name.as_str(), 1)).collect();
    index_of(&files).save(&file)?;
    let ask = |more: &[&str]| -> Result<Value, Box<dyn Error>> {
        let output = kojast(&file, &[&["search", "f", "--json"], more].concat(), None)?;
        Ok(serde_json::from_slice(&output.stdout)?)
    };
    // 0 as the default, should it be chosen, sends all.
    let rows = if DEFAULT_LIMIT == 0 {
        total
    } else {
        DEFAULT_LIMIT
    };
    let expected = (json!(total), json!(rows < total), json!(DEFAULT_LIMIT));
    let (all, truncated, limit, sent) = cut(&ask(&[])?);
    assert_eq!((all, truncated, limit), expected);
    assert_eq!(sent, Some(rows));
    let three = (json!(total), json!(true), json!(3), Some(3));
    assert_eq!(cut(&ask(&["--limit", "3"])?), three);
    let all = (json!(total), json!(false), json!(0), Some(total));
    assert_eq!(cut(&ask(&["--limit", "0"])?), all);

    for bad in [&["--limit"][..], &["--limit", "-1"], &["--limit", "few"]] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kojast"));
        let output = command.args(["search", "f"]).args(bad).output()?;
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let said = String::from_utf8(output.stderr)?;
        assert!(
            said.contains("--limit\" needs") || said.contains("--limit takes"),
            "{said}"
        );
    }
    Ok(())
}

#[test]
fn answer_states_its_status_and_age() {
    let index = index_of(&[]);
    let answer = search(&index, "nothing", Sort::Path, 0, 1090);
    assert_eq!(answer.status, Status::Complete);
    assert_eq!((answer.taken_at, answer.age_seconds), (1000, 90));
    let text = answer.to_text(Sort::Path);
    assert!(text.contains("0 matches"), "{text}");
    assert!(text.contains("complete"), "{text}");
    assert!(text.contains("1 minute ago"), "{text}");
}

/// A saved index is complete if the walk saw everything. It is followed by nobody, so
/// it is not `live`, and says nothing of waiting changes or watched folders.
#[test]
fn an_answer_from_a_saved_index_has_the_fields_of_a_live_one() -> TestResult {
    let mut index = index_of(&[("a", 1)]);
    let answer = serde_json::to_value(search(&index, "none", Sort::Path, 0, 1000))?;
    assert_eq!(answer["status"], "complete");
    assert_eq!(answer["state"], "saved");
    assert_eq!(answer["reasons"], json!([]));
    for field in ["pending", "unwatched"] {
        assert_eq!(answer.get(field), Some(&Value::Null), "{field}");
    }
    let problem = |path: &str| Problem {
        path: path.into(),
        error: "no".into(),
    };
    index.refused.push(problem("shut"));
    index.failed.push(problem("odd"));
    let answer = search(&index, "none", Sort::Path, 0, 1000);
    let text = answer.to_text(Sort::Path);
    assert!(text.contains("partial (denied, failed)"), "{text}");
    let answer = serde_json::to_value(answer)?;
    assert_eq!(answer["status"], "partial");
    assert_eq!(answer["reasons"], json!(["denied", "failed"]));
    Ok(())
}

#[test]
fn what_cannot_be_used_is_an_error_not_an_empty_answer() -> TestResult {
    let temp = TempDir::new()?;
    let missing = temp.0.join("missing");
    assert!(walk(&missing).is_err());
    assert!(Index::load(&missing).is_err());

    let file = temp.0.join("saved");
    index_of(&[("a", 1), ("b", 2)]).save(&file)?;
    assert!(walk(&file).is_err(), "a file is not a root");
    let whole = fs::read(&file)?;
    fs::write(&file, &whole[..whole.len() / 2])?;
    assert!(Index::load(&file).is_err(), "a cut-off file must not load");
    Ok(())
}
