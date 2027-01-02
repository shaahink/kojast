//! Acceptance tests on the real file system: what the walk finds, what it admits
//! it could not see, and what survives saving, loading and the command line.
//!
//! No test here skips itself. The unreadable-folder tests fail when run by a user
//! who can read everything (root), because they would prove nothing.

mod denied;

use std::collections::BTreeMap;
use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use denied::Denied;
use kojast::{
    Answer, DEFAULT_LIMIT, DEFAULT_VIEW, Entry, Hints, Index, Kind, Problem, Query, Row,
    SavedIndex, Sort, Status, View, load, save, status_text, walk,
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

/// `dir` without the `\\?\` prefix, which cmd does not accept.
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

fn tree(index: &SavedIndex) -> Tree {
    let mut tree = Tree::new();
    for Row { path, entry, .. } in index.entries.rows() {
        let details = entry.size.map(|size| (size, entry.modified));
        tree.insert(path, (entry.kind, details));
    }
    tree
}

/// Fails with the differing lines only, not with two whole trees.
fn assert_tree(index: &SavedIndex, expected: &Tree) {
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

#[track_caller]
fn assert_same(a: &SavedIndex, b: &SavedIndex) {
    assert_eq!((&a.root, a.taken_at), (&b.root, b.taken_at));
    assert_eq!((&a.refused, &a.failed), (&b.refused, &b.failed));
    assert!(a.entries.rows().eq(b.entries.rows()), "other entries");
}

fn paths(problems: &[Problem]) -> Vec<&Path> {
    problems.iter().map(|p| p.path.as_path()).collect()
}

fn result_paths(answer: &Answer) -> Vec<PathBuf> {
    answer.results.rows().map(|row| row.path).collect()
}

/// Everything is shown, whatever the default view is.
fn search<'a>(index: &'a SavedIndex, text: &str, sort: Sort, limit: usize, now: i64) -> Answer<'a> {
    let view = View::All;
    let mut query = Query::new(text);
    query.sort = sort;
    query.limit = limit;
    query.view = view;
    answered(index, &query, now)
}

fn answered<'a>(index: &'a SavedIndex, query: &Query, now: i64) -> Answer<'a> {
    match kojast::search(index, query, now) {
        Ok(answer) => answer,
        Err(why) => unreachable!("no test that comes here has so many words: {why}"),
    }
}

/// An index made by hand, for tests of searching alone: these files, and the folders that
/// they are in.
fn index_of(files: &[(&str, u64)]) -> SavedIndex {
    let mut entries = BTreeMap::new();
    for (path, size) in files {
        let above = Path::new(path).ancestors().skip(1);
        for folder in above.filter(|at| !at.as_os_str().is_empty()) {
            entries.insert(folder.into(), entry(Kind::Folder, None));
        }
        entries.insert(path.into(), entry(Kind::File, Some(*size)));
    }
    saved(entries)
}

fn entry(kind: Kind, size: Option<u64>) -> Entry {
    Entry::new(kind, size, 0)
}

fn saved(entries: BTreeMap<PathBuf, Entry>) -> SavedIndex {
    let rows = entries
        .into_iter()
        .map(|(path, entry)| Row::new(path, entry));
    let entries = match Index::from_rows(rows.collect()) {
        Ok(entries) => entries,
        Err(why) => unreachable!("a tree that a test made: {why}"),
    };
    SavedIndex {
        root: PathBuf::from("root"),
        taken_at: 1000,
        refused: Vec::new(),
        failed: Vec::new(),
        entries,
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
    save(&index, &file)?;
    assert_same(&load(&file)?, &index);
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
    let _restore = Denied::listing(&secret)?;

    let index = walk(&root)?;
    assert_eq!(paths(&index.refused), [Path::new("secret")]);
    let expected = Tree::from([
        ("open.txt".into(), (Kind::File, Some((1, 0)))),
        ("secret".into(), (Kind::Folder, None)),
    ]);
    assert_tree(&index, &expected);
    // Partial even when the refused folder has nothing to do with the query.
    assert_eq!(
        search(&index, "open", Sort::Path, 0, 0).trust.status,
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
    assert_eq!(answer["refused_folders"]["first"][0]["path"], "secret");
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
    let _restore = Denied::all_but(&dir, 0o400)?;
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
    assert_eq!(
        search(&index, "", Sort::Path, 0, 0).trust.status,
        Status::Partial
    );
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
    save(&index, &file)?;
    assert_same(&load(&file)?, &index);

    kojast(&file, &["index"], Some(&root))?;
    let output = kojast(&file, &["search", "BAD", "--json", "--sort", "size"], None)?;
    let answer: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(answer["results"][0]["path"], json!(lossy));
    assert_eq!(answer["results"][1]["path"], name_in_json);
    Ok(())
}

/// The characters that must never be shown as they are, written out here again: direction,
/// invisible, line and paragraph separators, DEL and the C1 controls.
fn misleading() -> impl Iterator<Item = char> {
    let direction = ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}');
    let marks = "\u{200e}\u{200f}\u{61c}".chars();
    let invisible = "\u{200b}\u{200c}\u{200d}\u{2060}\u{feff}\u{ad}".chars();
    let others = "\u{2028}\u{2029}".chars().chain('\u{7f}'..='\u{9f}');
    direction.chain(marks).chain(invisible).chain(others)
}

/// What was printed, if nothing in it misleads.
fn harmless(output: Output) -> Result<String, Box<dyn Error>> {
    let said = String::from_utf8(output.stdout)?;
    let bad: Vec<char> = misleading().filter(|c| said.contains(*c)).collect();
    assert!(bad.is_empty(), "{bad:?} in {said:?}");
    Ok(said)
}

/// Whoever makes a file chooses its name, as in an archive that somebody unpacks.
#[test]
fn a_name_that_misleads_is_escaped_and_reads_back_to_the_same_bytes() -> TestResult {
    let temp = TempDir::new()?;
    let root = temp.0.join("ro\u{202e}ot");
    fs::create_dir(&root)?;
    // On Unix a backslash can be in a name, and must not be taken for an escape.
    let end = if cfg!(unix) { r"\u202e" } else { "u202e" };
    let names = misleading().map(|c| format!("bad{c}{end}").into());
    let mut names: Vec<OsString> = names.collect();
    names.push("bad invoice\u{202e}fdp.exe".into());
    let (mut odd, _) = odd_name();
    odd.push("\u{202e}\u{9b}\u{feff}");
    assert!(odd.to_str().is_none());
    names.push(odd);
    for name in &names {
        write_file(&root.join(name), 1, 0)?;
    }
    let file = temp.0.join("saved");
    harmless(kojast(&file, &["index"], Some(&root))?)?;

    let text = harmless(kojast(&file, &["search", "bad"], None)?)?;
    assert!(text.contains(r"bad invoice\u{202e}fdp.exe"), "{text}");
    let line = harmless(kojast(&file, &["search", "bad", "--json"], None)?)?;
    assert!(line.contains(r"bad invoice\u202efdp.exe"), "{line}");
    let mut answer: Value = serde_json::from_str(&line)?;
    assert_eq!(answer["root"], json!(root));
    let rows: Vec<Row> = serde_json::from_value(answer["results"].take())?;
    let mut read: Vec<OsString> = rows.into_iter().map(|row| row.path.into()).collect();
    read.sort();
    names.sort();
    assert_eq!(read, names);
    Ok(())
}

/// The lists of problems too. Letters beside the characters that mislead stay as they are.
#[test]
fn problems_are_escaped_and_other_letters_are_not() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    let bad: String = misleading().collect();
    let plain = "é\u{a0}\u{ae}\u{61b}\u{200a}\u{2010}\u{2027}\u{202f}\u{2070}\u{ff01}🦀";
    let mut index = index_of(&[(plain, 1)]);
    let problem = Problem::new(bad.clone().into(), "no".into());
    index.refused.push(problem.clone());
    index.failed.push(problem);
    save(&index, &file)?;
    let text = harmless(kojast(&file, &["search", ""], None)?)?;
    let expected = Path::new("root").join(plain);
    assert_eq!(text.lines().next(), expected.to_str(), "{text}");
    let line = harmless(kojast(&file, &["search", "", "--json"], None)?)?;
    assert!(line.contains(&format!("\"{plain}\"")), "{line}");
    let answer: Value = serde_json::from_str(&line)?;
    for list in ["refused_folders", "failed_entries"] {
        assert_eq!(answer[list]["first"][0]["path"], json!(bad), "{list}");
    }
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
    // The folder of `reports/other`, and not that file.
    let expected = ["Report.TXT", "reports", "x/my REPORT"].map(Path::new);
    assert_eq!(result_paths(&found), expected);
    let found = search(&index, "été", Sort::Path, 0, 0);
    assert_eq!(result_paths(&found), [Path::new("ÉTÉ")]);
    assert_eq!(
        search(&index, "", Sort::Path, 0, 0).results.rows().count(),
        6
    );
}

/// As the engine does: a word left out would give more than was asked for.
#[test]
fn more_than_64_words_are_an_error_for_a_saved_index_too() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    save(&index_of(&[("a", 1)]), &file)?;
    for (count, code) in [(64, 0), (65, 1)] {
        let words = String::from_iter((0..count).map(|n| format!("w{n:02} ")));
        let mut program = Command::new(env!("CARGO_BIN_EXE_kojast"));
        let program = program.args(["search", &words, "--index-file"]);
        let output = program.arg(&file).output()?;
        assert_eq!(output.status.code(), Some(code), "{count}: {output:?}");
        let said = String::from_utf8(output.stderr)?;
        assert_eq!(said.contains("more than 64 words"), code == 1, "{said}");
    }
    Ok(())
}

/// DK-E2a. One parser reads the text for a saved index as for an engine: what is not built
/// is refused by name, and in quotes its letters are looked for and named.
#[test]
fn a_saved_index_refuses_what_is_not_built_and_says_how_it_read_the_rest() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    save(&index_of(&[("a!b", 1), ("ab", 2)]), &file)?;
    for (text, named) in [
        ("a!b", "! (not)"),
        ("size:1kb", "size: (a size)"),
        ("ext:r*", "ext:r* is not built: write each ending in full"),
        (
            "folder:src",
            "write a space behind the colon, as in folder: src",
        ),
        ("/srv /a", "below several folders"),
        // As the line `read as:` would show it.
        (
            "/ /a\u{202e}\u{1b}[31m",
            r"below several folders is not built: /a\u{202e}\u{1b}[31m",
        ),
    ] {
        for more in [&[][..], &["--json"]] {
            let mut program = Command::new(env!("CARGO_BIN_EXE_kojast"));
            let program = program.args(["search", text, "--index-file"]);
            let output = program.arg(&file).args(more).output()?;
            assert_eq!(output.status.code(), Some(1), "{text}: {output:?}");
            let said = String::from_utf8_lossy(&output.stderr);
            for part in [named, "not built"] {
                assert!(said.contains(part), "{text}: {said}");
            }
            assert!(output.stdout.is_empty(), "{text}: {output:?}");
        }
    }
    let said = String::from_utf8(kojast(&file, &["search", "\"A!b\" B"], None)?.stdout)?;
    assert!(
        said.contains("a!b\nread as: \"a!b\" \"b\"\n1 match\n"),
        "{said}"
    );
    let output = kojast(&file, &["search", "\"A!b\" B", "--json"], None)?;
    let answer: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(answer["read"], json!({"words": ["a!b", "b"]}), "{answer}");
    assert_eq!(answer["total"], 1, "{answer}");
    let text = "file: B ext:.TXT;c";
    let said = String::from_utf8(kojast(&file, &["search", text], None)?.stdout)?;
    let line = "read as: \"b\" files ending in \".c\" or \".txt\" files only\n0 matches\n";
    assert!(said.contains(line), "{said}");
    let said = String::from_utf8(kojast(&file, &["search", "folder: *.C"], None)?.stdout)?;
    let line = "read as: names ending in \".c\" folders only\n0 matches\n";
    assert!(said.contains(line), "{said}");
    // A text that names nothing is read as nothing, and the text for people leaves it out.
    let said = String::from_utf8(kojast(&file, &["search", ""], None)?.stdout)?;
    assert!(!said.contains("read as"), "{said}");
    Ok(())
}

#[test]
fn sort_by_size_puts_the_largest_first() {
    let files = [("a", 1), ("b", 30), ("c", 30), ("d", 200)];
    let files = files.map(|(name, size)| (name.into(), entry(Kind::File, Some(size))));
    let mut entries = BTreeMap::from(files);
    entries.insert("Folder".into(), entry(Kind::Folder, None));
    let index = saved(entries);
    let found = search(&index, "", Sort::Size, 0, 0);
    let expected = ["d", "b", "c", "a", "Folder"].map(Path::new);
    assert_eq!(result_paths(&found), expected);
}

/// The names found by `query` in a list of names, in path order.
fn found<'a>(names: &[&'a str], query: &str) -> Vec<&'a str> {
    let index = index_of(&names.iter().map(|name| (*name, 0)).collect::<Vec<_>>());
    let answer = search(&index, query, Sort::Path, 0, 0);
    let paths = result_paths(&answer);
    let is_found = |name: &&&str| paths.iter().any(|path| path == Path::new(name));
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
            assert_eq!(result_paths(&answer), expected);
            let answer = serde_json::to_value(answer)?;
            let expected = (json!(4), json!(truncated), json!(limit), Some(rows));
            assert_eq!(cut(&answer), expected);
            // Nothing is missing from the index, only from the rows.
            assert_eq!(answer["status"], "complete");
        }
    }
    let answer = serde_json::to_value(search(&index, "none", Sort::Path, 1, 0))?;
    assert_eq!(cut(&answer), (json!(0), json!(false), json!(1), Some(0)));

    index.refused.push(Problem::new("b".into(), "no".into()));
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
        assert_eq!(result_paths(&answer), expected);
    }
}

#[test]
fn a_cut_answer_tells_people_how_many_there_are_and_how_to_get_them() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    save(&index_of(&[("a", 1), ("b", 1), ("c", 1)]), &file)?;
    let text = |limit: &str| -> Result<String, Box<dyn Error>> {
        let output = kojast(&file, &["search", "", "--limit", limit], None)?;
        Ok(String::from_utf8(output.stdout)?)
    };
    let cut = text("2")?;
    let expected = "\n3 matches, 2 shown; --limit 0 shows all\n";
    assert!(cut.contains(expected), "{cut}");
    let whole = text("3")?;
    assert!(whole.contains("\n3 matches\n"), "{whole}");
    Ok(())
}

#[test]
fn the_command_line_has_a_default_limit_and_takes_another() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    let total = DEFAULT_LIMIT + 5;
    let names: Vec<String> = (0..total).map(|n| format!("f{n}")).collect();
    let files: Vec<(&str, u64)> = names.iter().map(|name| (name.as_str(), 1)).collect();
    save(&index_of(&files), &file)?;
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

/// The gate also runs this in a program whose core alone has a deliberate fault, and there it
/// must be red (`VERSION_FAULT` in `xtask/src/check.rs`).
#[test]
fn the_product_names_no_feature_beside_its_version() -> TestResult {
    let mut program = Command::new(env!("CARGO_BIN_EXE_kojast"));
    let output = program.arg("--version").output()?;
    assert!(output.status.success(), "{output:?}");
    let version = env!("CARGO_PKG_VERSION");
    let product = format!("kojast {version} (protocol {})\n", kojast::PROTOCOL);
    assert_eq!(String::from_utf8(output.stdout)?, product);
    Ok(())
}

/// All but the last would be passed over: `--root A --root B` would index B alone and
/// could say `complete`. Nothing here gets as far as the disk.
#[test]
fn an_option_given_twice_is_an_error_that_names_it() -> TestResult {
    let mut accepted = Vec::new();
    for (command, option, values) in [
        ("index", "--root", &["a", "b"][..]),
        ("index", "--index-file", &["a", "b"]),
        ("search", "--root", &["a", "a"]),
        ("search", "--index-file", &["a", "b"]),
        ("search", "--sort", &["path", "size"]),
        ("search", "--limit", &["1", "2"]),
        ("search", "--view", &["all", "tidy"]),
        ("search", "--problems", &["1", "2"]),
        ("search", "--json", &[]),
        ("search", "--saved", &[]),
        ("watch", "--root", &["a", "b"]),
        ("watch", "--record-feed", &["a", "b"]),
        ("watch", "--serve", &[]),
    ] {
        let temp = TempDir::new()?;
        let mut program = Command::new(env!("CARGO_BIN_EXE_kojast"));
        program.arg(command).current_dir(plain(&temp.0));
        for n in 0..2 {
            program.arg(option).args(values.get(n));
        }
        program.args((command == "search").then_some("query"));
        let output = program.stdin(std::process::Stdio::null()).output()?;
        let said = String::from_utf8(output.stderr)?;
        let named = said.contains(&format!("kojast: {option} is given twice\n"));
        if output.status.code() != Some(2) || !named {
            let first = said.lines().next().unwrap_or("").to_string();
            accepted.push((command, option, output.status.code(), first));
        }
    }
    assert!(accepted.is_empty(), "{accepted:#?}");

    // The value of an option, and what follows `--`, are no options.
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    save(&index_of(&[("--json", 1)]), &file)?;
    let mut program = Command::new(env!("CARGO_BIN_EXE_kojast"));
    let program = program.args(["search", "--json", "--index-file"]);
    let output = run(program.arg(&file).args(["--", "--json"]))?;
    let answer: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(answer["total"], 1, "{answer}");
    Ok(())
}

#[test]
fn the_help_says_how_much_an_engine_sends_and_how_to_get_the_rest() -> TestResult {
    let output = Command::new(env!("CARGO_BIN_EXE_kojast")).output()?;
    let help = String::from_utf8(output.stderr)?;
    let most = kojast::Bounds::default().answer;
    assert_eq!(most % (1 << 20), 0, "the help would round it");
    let most = format!("an engine sends at most {} MiB", most >> 20);
    let (_, after) = help.split_once(&most).ok_or(format!("{most:?}: {help}"))?;
    assert!(
        after
            .lines()
            .next()
            .is_some_and(|line| line.contains("--saved"))
    );
    Ok(())
}

#[test]
fn answer_states_its_status_and_age() {
    let index = index_of(&[]);
    let answer = search(&index, "nothing", Sort::Path, 0, 1090);
    assert_eq!(answer.trust.status, Status::Complete);
    let taken = &answer.trust.taken;
    assert_eq!((taken.taken_at, taken.age_seconds), (1000, 90));
    let text = answer.to_text(Sort::Path, Hints::default());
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
    for field in ["pending", "unwatched_folders"] {
        assert_eq!(answer.get(field), Some(&Value::Null), "{field}");
    }
    let problem = |path: &str| Problem::new(path.into(), "no".into());
    index.refused.push(problem("shut"));
    index.failed.push(problem("odd"));
    let answer = search(&index, "none", Sort::Path, 0, 1000);
    let text = answer.to_text(Sort::Path, Hints::default());
    assert!(text.contains("partial (denied, failed)"), "{text}");
    let answer = serde_json::to_value(answer)?;
    assert_eq!(answer["status"], "partial");
    assert_eq!(answer["reasons"], json!(["denied", "failed"]));
    Ok(())
}

/// The count is always the whole one. `index` still names every path to people.
#[test]
fn a_long_list_of_problems_is_counted_and_cut_unless_asked_for() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    let mut index = index_of(&[("a", 1)]);
    let problem = |n: usize| Problem::new(format!("shut {n:02}").into(), "no".into());
    index.refused.extend((0..11).map(problem));
    index.failed.extend((0..2).map(problem));
    save(&index, &file)?;
    let ask = |more: &[&str]| -> Result<Value, Box<dyn Error>> {
        let output = kojast(&file, &[&["search", "a", "--json"], more].concat(), None)?;
        let answer: Value = serde_json::from_slice(&output.stdout)?;
        let list = |name: &str| {
            let first = answer[name]["first"].as_array().map(Vec::len);
            json!([answer[name]["count"], first])
        };
        Ok(json!([list("refused_folders"), list("failed_entries")]))
    };
    assert_eq!(ask(&[])?, json!([[11, 10], [2, 2]]));
    assert_eq!(ask(&["--problems", "1"])?, json!([[11, 1], [2, 1]]));
    assert_eq!(ask(&["--problems", "0"])?, json!([[11, 11], [2, 2]]));

    let output = kojast(&file, &["search", "a"], None)?;
    let text = String::from_utf8(output.stdout)?;
    assert!(
        text.contains("folders refused: 11, entries failed: 2\n"),
        "{text}"
    );
    assert_eq!(text.matches("  refused: root").count(), 10, "{text}");
    assert!(
        text.contains("  refused: 1 more; --problems 0 names all\n"),
        "{text}"
    );
    let text = status_text(&index, 1000);
    assert_eq!(text.matches("  refused: root").count(), 11, "{text}");
    assert!(!text.contains("more"), "{text}");
    Ok(())
}

#[test]
fn what_cannot_be_used_is_an_error_not_an_empty_answer() -> TestResult {
    let temp = TempDir::new()?;
    let missing = temp.0.join("missing");
    assert!(walk(&missing).is_err());
    assert!(load(&missing).is_err());

    let file = temp.0.join("saved");
    save(&index_of(&[("a", 1), ("b", 2)]), &file)?;
    assert!(walk(&file).is_err(), "a file is not a root");
    let whole = fs::read(&file)?;
    fs::write(&file, &whole[..whole.len() / 2])?;
    assert!(load(&file).is_err(), "a cut-off file must not load");
    Ok(())
}

/// Only a file made by hand can be so (K74). Each has `a`, a file, and one entry more.
#[test]
fn a_saved_file_with_an_entry_out_of_place_is_refused() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    save(&index_of(&[("a", 1), ("b", 2)]), &file)?;
    let whole = fs::read_to_string(&file)?;
    for (path, expected) in [("c", None), ("a", Some("twice")), ("a/b", Some("folder"))]
        .into_iter()
        .chain([("x/b", Some("folder")), ("", Some("folder"))])
    {
        fs::write(&file, whole.replace(r#""b""#, &format!("{path:?}")))?;
        let error = load(&file).err().map(|error| error.to_string());
        let is_as_expected = match (&error, expected) {
            (Some(error), Some(why)) => error.contains(why),
            (error, why) => error.is_none() && why.is_none(),
        };
        assert!(is_as_expected, "{path:?}: {error:?}");
    }
    Ok(())
}

/// K88. Names are not cut off, and an index without the name would not say that it lacks it.
#[test]
fn a_saved_file_with_a_name_longer_than_the_index_holds_is_refused() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    save(&index_of(&[("a", 1)]), &file)?;
    let whole = fs::read_to_string(&file)?;
    for (length, is_held) in [(60_000, true), (60_001, false)] {
        let name = format!("{:?}", "x".repeat(length));
        fs::write(&file, whole.replace(r#""a""#, &name))?;
        let error = load(&file).err().map(|error| error.to_string());
        let is_too_long = error.as_ref().is_some_and(|why| why.contains("too long"));
        assert_eq!((error.is_none(), is_too_long), (is_held, !is_held));
    }
    Ok(())
}

/// The file as it is read into the blocks, and the same entries in the map: the JSON of each
/// answer is the same. Enough files for several blocks, and names of many kinds.
#[test]
fn a_saved_file_answers_as_the_map_does() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    let mut files = TREE.iter().map(ToString::to_string).collect::<Vec<_>>();
    files.extend((0..3000).map(|n| format!("many/{}/File {n}.TXT", n % 7)));
    files.extend(["Été/Ärger E.txt", "سلام/کتاب.pdf", "İ/ı.e", "a b/c d"].map(String::from));
    let sized = files.iter().enumerate();
    let sized = Vec::from_iter(sized.map(|(n, path)| (path.as_str(), n as u64 % 90)));
    save(&index_of(&sized), &file)?;
    let blocks = load(&file)?;
    let mut map = load(&file)?;
    map.entries = Index::from_rows_in_a_map(blocks.entries.rows().collect())?;
    for text in [
        "",
        "e",
        "E",
        "file 29",
        "TXT",
        "é",
        "کتاب",
        "bin",
        "\"a b\"",
        "none such",
    ] {
        for (sort, limit) in [
            (Sort::Path, 0),
            (Sort::Path, 9),
            (Sort::Size, 0),
            (Sort::Size, 9),
        ] {
            for view in [View::All, View::Tidy] {
                let of = |index| viewed(index, view, text, sort, limit);
                assert_eq!(of(&blocks), of(&map), "{text}, {sort:?}, {limit}, {view:?}");
            }
        }
    }
    Ok(())
}

/// Files of a tree, `/` between folders. What `tidy` hides of it is in [`CLUTTER`].
const TREE: &[&str] = &[
    "git/.git/config",
    "git/.git/objects/ab/cd/deep",
    "git/.github/workflows/ci.yml",
    "git/.gitignore",
    // In a work tree it is a file.
    "git/worktree/.git",
    "js/node_modules/a/index.js",
    "js/node_modules/a/node_modules/b/index.js",
    "js/node_modules_old/index.js",
    "js/node_modules.txt",
    "js/package.json",
    "py/__pycache__/m.pyc",
    "py/__pycache__ 2/m.pyc",
    "py/.venv/pyvenv.cfg",
    "py/.venv/lib/site/m.py",
    "py/.venv2/m.py",
    // A neighbour beside it, and only there.
    "rust/Cargo.toml",
    "rust/src/target/notes",
    "rust/target/debug/deps/app",
    "java/pom.xml",
    "java/target/app.jar",
    "plain/target/notes",
    "lookalike/target/notes",
    "lookalike/My Cargo.toml",
    "lookalike/Cargo.toml/keep",
    "csharp/App.csproj",
    "csharp/bin/Debug/app.dll",
    "csharp/obj/app.json",
    "fsharp/App.fsproj",
    "fsharp/bin/app.dll",
    "fsharp/obj/app.json",
    "basic/App.vbproj",
    "basic/bin/app.dll",
    "basic/obj/app.json",
    "tools/App.csproj.txt",
    "tools/bin/run.sh",
    "tools/obj/cube",
    "tools/sub/App.csproj",
    "within/bin/App.csproj",
    // The tag sorts after some of what it hides, and hides folders of any name.
    "cache/A",
    "cache/CACHEDIR.TAG",
    "cache/z/deep/file",
    "cache.txt",
    "cached/file",
    "tagged/target/CACHEDIR.TAG",
    "tagged/target/debug/app",
    "tag/CACHEDIR.TAG.txt",
    "tag/CACHEDIR.TAG folder/file",
    "tag/not a file/CACHEDIR.TAG/file",
    "os/.DS_Store",
    "os/Thumbs.db",
    "os/Thumbs.db.txt",
    "os/folder/Thumbs.db/file",
    "zz/file",
];

/// The files and folders of [`TREE`] that `tidy` hides, with everything below them.
const CLUTTER: &[&str] = &[
    "git/.git",
    "js/node_modules",
    "py/__pycache__",
    "py/.venv",
    "rust/target",
    "java/target",
    "csharp/bin",
    "csharp/obj",
    "fsharp/bin",
    "fsharp/obj",
    "basic/bin",
    "basic/obj",
    "cache",
    "tagged/target",
    "os/.DS_Store",
    "os/Thumbs.db",
];

/// Makes the files on the disk and walks them.
fn walked(files: &[&str]) -> Result<SavedIndex, Box<dyn Error>> {
    let temp = TempDir::new()?;
    for (size, file) in files.iter().enumerate() {
        let path = temp
            .0
            .join(Path::new(file).components().collect::<PathBuf>());
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        write_file(&path, size, 0)?;
    }
    Ok(walk(&temp.0)?)
}

/// An answer as a program reads it.
fn viewed(index: &SavedIndex, view: View, text: &str, sort: Sort, limit: usize) -> Value {
    let mut query = Query::new(text);
    query.sort = sort;
    query.limit = limit;
    query.view = view;
    json!(answered(index, &query, 0))
}

/// The paths in an answer, with `/` between folders.
fn shown(answer: &Value) -> Vec<String> {
    let rows = answer["results"].as_array().into_iter().flatten();
    rows.map(|row| row["path"].as_str().unwrap_or("?").replace('\\', "/"))
        .collect()
}

#[test]
fn tidy_hides_what_its_table_says_with_everything_below_and_nothing_else() -> TestResult {
    let index = walked(TREE)?;
    let is_clutter = |path: &str| CLUTTER.iter().any(|c| Path::new(path).starts_with(c));
    let all = viewed(&index, View::All, "", Sort::Path, 0);
    assert_eq!(all["total"], index.entries.len(), "nothing is hidden");
    let (clutter, expected): (Vec<_>, Vec<_>) =
        shown(&all).into_iter().partition(|path| is_clutter(path));
    for path in CLUTTER {
        assert!(clutter.iter().any(|c| c == path), "{path} is not there");
    }

    let tidy = viewed(&index, View::Tidy, "", Sort::Path, 0);
    assert_eq!(shown(&tidy), expected);
    assert_eq!(tidy["hidden"], clutter.len());
    assert_eq!(
        (&tidy["view"], &all["view"]),
        (&json!("tidy"), &json!("all"))
    );
    assert_eq!(
        tidy["status"], "complete",
        "hiding is not a reason for partial"
    );
    Ok(())
}

#[test]
fn what_a_view_hides_is_counted_whatever_is_asked() -> TestResult {
    let index = walked(TREE)?;
    for (text, some_hidden) in [
        ("", true),
        ("e", true),
        ("a p", true),
        ("deep", true),
        ("node_modules", true),
        ("TARGET", true),
        ("index.js", true),
        ("thumbs.db", true),
        ("cachedir", true),
        ("package json", false),
        ("workflows", false),
        ("zzqqxxyyzz", false),
    ] {
        for sort in [Sort::Path, Sort::Size] {
            let all = viewed(&index, View::All, text, sort, 0);
            let tidy = viewed(&index, View::Tidy, text, sort, 0);
            let count = |answer: &Value, field: &str| answer[field].as_u64().ok_or("no count");
            let (total, hidden) = (count(&tidy, "total")?, count(&tidy, "hidden")?);
            assert_eq!(total + hidden, count(&all, "total")?, "{text:?}");
            assert_eq!(hidden > 0, some_hidden, "{text:?}");
            assert_eq!(all["hidden"], 0);
            // The rows are those of `all` without the hidden ones, in the same order.
            let (rows, mut every) = (shown(&tidy), shown(&all));
            every.retain(|path| rows.contains(path));
            assert_eq!(rows, every, "{text:?}");
            for limit in [1, 2, 7] {
                let cut = viewed(&index, View::Tidy, text, sort, limit);
                assert_eq!(shown(&cut), rows[..limit.min(rows.len())], "{text:?}");
                assert_eq!(
                    (&cut["total"], &cut["hidden"]),
                    (&json!(total), &json!(hidden))
                );
                assert_eq!(cut["truncated"], limit < rows.len());
            }
        }
    }
    Ok(())
}

/// A user who indexes a folder wants to see into it. It is not an entry, and no rule
/// looks above it; what lies directly in it is judged as anywhere else.
#[test]
fn the_root_itself_is_never_hidden() -> TestResult {
    let index = walked(&["CACHEDIR.TAG", "Cargo.toml", "src/a", "target/b", ".git/c"])?;
    let tidy = viewed(&index, View::Tidy, "", Sort::Path, 0);
    assert_eq!(shown(&tidy), ["CACHEDIR.TAG", "Cargo.toml", "src", "src/a"]);
    assert_eq!(tidy["hidden"], 4);
    Ok(())
}

/// A link is one row, and what it leads to is not below it.
#[test]
fn a_link_with_the_name_of_a_hidden_folder_is_shown() -> TestResult {
    let temp = TempDir::new()?;
    fs::create_dir(temp.0.join("modules"))?;
    link_to_folder(&temp.0.join("modules"), &temp.0.join("node_modules"))?;
    let tidy = viewed(&walk(&temp.0)?, View::Tidy, "", Sort::Path, 0);
    assert_eq!(shown(&tidy), ["modules", "node_modules"]);
    assert_eq!(tidy["hidden"], 0);
    Ok(())
}

/// `Node_Modules` is the same folder as `node_modules` on Windows and another on Linux.
#[test]
fn names_are_compared_as_the_system_does() -> TestResult {
    let files = [
        "a/Node_Modules/x",
        "b/CARGO.toml",
        "b/target/x",
        "c/Cargo.toml",
        "c/Target/x",
        "d/App.CsProj",
        "d/bin/x",
        "e/cachedir.tag",
        "f/THUMBS.DB",
    ];
    let index = walked(&files)?;
    let tidy = viewed(&index, View::Tidy, "", Sort::Path, 0);
    if cfg!(windows) {
        let expected = [
            "a",
            "b",
            "b/CARGO.toml",
            "c",
            "c/Cargo.toml",
            "d",
            "d/App.CsProj",
            "f",
        ];
        assert_eq!(shown(&tidy), expected);
    } else {
        assert_eq!(tidy["total"], index.entries.len());
        assert_eq!(tidy["hidden"], 0);
    }
    Ok(())
}

/// Whether `tidy` hides an entry, found the slow way: by asking of it and of every
/// folder above it what it is.
fn is_hidden_by_model(entries: &BTreeMap<PathBuf, Entry>, path: &Path) -> bool {
    let same = |a: &str, b: &str| {
        if cfg!(windows) {
            a.eq_ignore_ascii_case(b)
        } else {
            a == b
        }
    };
    let has_file = |folder: &Path, wanted: &dyn Fn(&str) -> bool| {
        entries.iter().any(|(path, entry)| {
            let name = path.file_name().and_then(|name| name.to_str());
            entry.kind == Kind::File && path.parent() == Some(folder) && name.is_some_and(wanted)
        })
    };
    path.ancestors().any(|at| {
        let Some(name) = at.file_name().and_then(|name| name.to_str()) else {
            return false;
        };
        let is = |names: &[&str]| names.iter().any(|n| same(name, n));
        if entries[at].kind != Kind::Folder {
            return is(&["Thumbs.db", ".DS_Store"]);
        }
        let beside = |wanted: &dyn Fn(&str) -> bool| {
            at.parent().is_some_and(|above| has_file(above, wanted))
        };
        is(&[".git", "node_modules", "__pycache__", ".venv"])
            || is(&["target"]) && beside(&|n| same(n, "Cargo.toml") || same(n, "pom.xml"))
            || is(&["bin", "obj"])
                && beside(&|n| {
                    let end = n.rsplit_once('.').map_or("", |(_, end)| end);
                    ["csproj", "fsproj", "vbproj"].iter().any(|e| same(end, e))
                })
            || has_file(at, &|n| same(n, "CACHEDIR.TAG"))
    })
}

#[test]
fn tidy_agrees_with_the_model_on_generated_trees() {
    // SplitMix64 from a fixed seed: the same trees on every run and system.
    let mut state = 19_u64;
    let mut below = |limit: usize| {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % limit as u64) as usize
    };
    // Names of the table, and names that sort closely around them.
    let names = [
        "a",
        "b",
        "src",
        "~",
        "target",
        "target ",
        "target!",
        "target-x",
        "target.d",
        "Target",
        "targets",
        "bin",
        "bin.x",
        "obj",
        ".git",
        ".git ",
        ".gitignore",
        "node_modules",
        "Node_Modules",
        ".DS_Store",
        "Thumbs.db",
        "Cargo.toml",
        "cargo.toml",
        "pom.xml",
        "x.csproj",
        "X.VBPROJ",
        "CACHEDIR.TAG",
        "cachedir.tag",
        "کتاب",
    ];
    let (mut hidden, mut count) = (0, 0);
    for _ in 0..400 {
        let mut entries = BTreeMap::new();
        for _ in 0..below(30) {
            let mut path = PathBuf::new();
            for _ in 0..=below(4) {
                path.push(names[below(names.len())]);
            }
            let mut kind = Kind::File;
            for at in path.ancestors().filter(|at| at.file_name().is_some()) {
                let known = entries.entry(at.into()).or_insert(entry(kind, None));
                if kind == Kind::Folder {
                    known.kind = kind;
                }
                kind = Kind::Folder;
            }
        }
        let is_shown = |path: &&PathBuf| !is_hidden_by_model(&entries, path);
        let expected: Vec<_> = entries.keys().filter(is_shown).cloned().collect();
        let index = saved(entries);
        let mut query = Query::new("");
        query.view = View::Tidy;
        let answer = answered(&index, &query, 0);
        assert_eq!(result_paths(&answer), expected);
        hidden += index.entries.len() - expected.len();
        count += index.entries.len();
    }
    // Neither answer is rare, so agreeing means something.
    assert!(
        (count / 10..count * 9 / 10).contains(&hidden),
        "{hidden} of {count}"
    );
}

#[test]
fn the_command_line_takes_a_view_and_tells_people_what_it_hid() -> TestResult {
    let temp = TempDir::new()?;
    let file = temp.0.join("saved");
    let index = walked(&["readme", "node_modules/a/readme", "node_modules/b/readme"])?;
    save(&index, &file)?;
    let ask = |more: &[&str]| -> Result<Value, Box<dyn Error>> {
        let output = kojast(
            &file,
            &[&["search", "readme", "--json"], more].concat(),
            None,
        )?;
        Ok(serde_json::from_slice(&output.stdout)?)
    };
    let says = |answer: Value| json!([answer["view"], answer["total"], answer["hidden"]]);
    assert_eq!(says(ask(&["--view", "all"])?), json!(["all", 3, 0]));
    assert_eq!(says(ask(&["--view", "tidy"])?), json!(["tidy", 1, 2]));
    assert_eq!(ask(&[])?["view"], json!(DEFAULT_VIEW));

    let text = |more: &[&str]| -> Result<String, Box<dyn Error>> {
        let output = kojast(&file, &[&["search", "readme"], more].concat(), None)?;
        Ok(String::from_utf8(output.stdout)?)
    };
    let tidy = text(&["--view", "tidy"])?;
    let expected = "\n1 match\n2 more hidden by the view tidy; --view all shows them\n";
    assert!(tidy.contains(expected), "{tidy}");
    let all = text(&["--view", "all"])?;
    assert!(all.contains("\n3 matches\nstatus"), "{all}");

    for bad in [&["--view"][..], &["--view", "none"], &["--view", "Tidy"]] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kojast"));
        let output = command.args(["search", "f"]).args(bad).output()?;
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let said = String::from_utf8(output.stderr)?;
        assert!(
            said.contains("--view\" needs") || said.contains("--view takes all or tidy"),
            "{said}"
        );
    }
    Ok(())
}
