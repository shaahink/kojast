//! The index, taken from outside: builds the `kojast` program, runs it, and reads
//! the JSON it prints. The reader is written apart from the product's own, so that
//! a fault in how the product writes paths cannot cancel itself out.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::Result;
use crate::compare::{Kind, Listing, Row};

/// The cargo features that break Kojast on purpose, and the variable that must be set
/// as well for them to build. All are explained in `crates/kojast/Cargo.toml`.
pub const DROPS_ENTRIES: &str = "deliberate-fault-drops-every-hundredth-entry";
pub const IGNORES_EVENTS: &str = "deliberate-fault-ignores-every-fiftieth-event";
pub const BLOCKS_KEEP: &str = "deliberate-fault-blocks-keep-old-details";
pub const BLOCKS_HIDE: &str = "deliberate-fault-blocks-hide-nothing";
pub const BLOCKS_DROP: &str = "deliberate-fault-blocks-drop-new-files";
pub const BLOCKS_KEEP_REMOVED: &str = "deliberate-fault-blocks-keep-removed-names";
pub const FAULT_ALLOWED: &str = "KOJAST_ALLOW_DELIBERATE_FAULT";

/// The feature that has the engine compare its map with the blocks, and its variable.
pub const SHADOW: &str = "shadow-mode";
pub const SHADOW_ALLOWED: &str = "KOJAST_ALLOW_SHADOW_MODE";

/// The feature that has the engine count the memory it holds, and its variable.
pub const COUNTS: &str = "counts";
pub const COUNTS_ALLOWED: &str = "KOJAST_ALLOW_COUNTS";

/// What the index said about a root.
#[derive(Debug)]
pub struct Dump {
    pub listing: Listing,
    /// `complete` or `partial`.
    pub status: String,
    /// Why it is partial.
    pub reasons: Vec<String>,
    /// Entries the index admits it could not read. They are not in `listing`.
    pub failed: usize,
}

/// Builds `kojast` with these features, a deliberate fault or [`SHADOW`], and returns the
/// program.
pub fn build(features: &[&str]) -> Result<PathBuf> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../Cargo.toml");
    let cargo = std::env::var_os("CARGO").unwrap_or("cargo".into());
    let mut build = Command::new(cargo);
    build
        .args(["build", "--locked", "--quiet", "--package", "kojast"])
        .args(["--message-format", "json-render-diagnostics"])
        .arg("--manifest-path")
        .arg(manifest);
    if !features.is_empty() {
        // Built in a place of its own, so that it never replaces the good program.
        let this = std::env::current_exe()?;
        let beside = this.parent().ok_or("this program is in no folder")?;
        build
            .args(["--features", &features.join(",")])
            .env(FAULT_ALLOWED, "1")
            .env(SHADOW_ALLOWED, "1")
            .arg("--target-dir")
            .arg(beside.join(features.join("+")));
    }
    if features.contains(&SHADOW) {
        // Everything is compared all the time. The checks of a debug build stay on.
        build.env("CARGO_PROFILE_DEV_OPT_LEVEL", "2");
    }
    let output = build.stderr(Stdio::inherit()).output()?;
    if !output.status.success() {
        return Err(format!("kojast did not build: {}", output.status).into());
    }
    let mut program = None;
    for line in output.stdout.split(|b| *b == b'\n') {
        if line.is_empty() {
            continue;
        }
        let message: Value = serde_json::from_slice(line)?;
        if message["target"]["name"] == "kojast"
            && let Some(path) = message["executable"].as_str()
        {
            program = Some(PathBuf::from(path));
        }
    }
    program.ok_or_else(|| "cargo did not say where it put kojast".into())
}

/// Indexes `root` into the new file `index_file` and returns all of it.
pub fn take(kojast: &Path, root: &Path, index_file: &Path) -> Result<Dump> {
    let run = |command: &mut Command| -> Result<Vec<u8>> {
        // What it says on stderr goes straight to the person watching.
        let output = command.stderr(Stdio::inherit()).output()?;
        if !output.status.success() {
            return Err(format!("{command:?} failed: {}", output.status).into());
        }
        Ok(output.stdout)
    };
    let index_file = [OsString::from("--index-file"), index_file.into()];
    run(Command::new(kojast)
        .args(["index", "--root"])
        .arg(root)
        .args(&index_file))?;
    parse(&run(Command::new(kojast)
        .args(["search", "", "--json", "--limit", "0", "--problems", "0"])
        .args(&index_file))?)
}

/// Reads the output of `kojast search "" --json --limit 0 --problems 0`, or the answer of
/// `kojast watch` to the same search. An answer that was cut, or from which a view hid
/// something, is an error: the rows left out would look like entries missing from the
/// index. So is one that does not name every folder it could not list.
pub fn parse(json: &[u8]) -> Result<Dump> {
    let answer: Value =
        serde_json::from_slice(json).map_err(|e| format!("the index dump is not JSON: {e}"))?;
    let list = |name: &str| {
        let list = answer[name].as_array();
        list.ok_or_else(|| format!("the index dump has no list {name:?}"))
    };
    let mut listing = Listing::default();
    for result in list("results")? {
        let row = row(result).ok_or_else(|| format!("the index dump has a row {result}"))?;
        listing.rows.push(row);
    }
    let (rows, total) = (listing.rows.len(), answer["total"].as_u64());
    if answer["truncated"].as_bool() != Some(false) || total != Some(u64::try_from(rows)?) {
        let (total, truncated) = (&answer["total"], &answer["truncated"]);
        let said = format!("{rows} rows, total {total}, truncated {truncated}");
        return Err(format!("the index dump is not whole: {said}").into());
    }
    if answer["hidden"].as_u64() != Some(0) {
        let (view, hidden) = (&answer["view"], &answer["hidden"]);
        return Err(format!("the index dump is not whole: view {view} hid {hidden}").into());
    }
    // How many there are, and those that are named.
    let problems = |name: &str| {
        let (count, first) = (answer[name]["count"].as_u64(), &answer[name]["first"]);
        let first = first.as_array();
        first
            .zip(count.and_then(|count| usize::try_from(count).ok()))
            .ok_or_else(|| format!("the index dump has no list of problems {name:?}"))
    };
    let (refused_folders, count) = problems("refused_folders")?;
    if refused_folders.len() != count {
        let named = refused_folders.len();
        return Err(format!("the index dump names {named} of {count} refused folders").into());
    }
    for refused in refused_folders {
        let path = exact(&refused["path"]);
        let path = path.ok_or_else(|| format!("the index dump refuses {refused}"))?;
        listing.unlisted.push(path);
    }
    let status = answer["status"].as_str();
    let status = status.ok_or("the index dump has no status")?.to_string();
    let mut reasons = Vec::new();
    for reason in list("reasons")? {
        let reason = reason.as_str();
        reasons.push(reason.ok_or("a reason is not a word")?.to_string());
    }
    let (_, failed) = problems("failed_entries")?;
    let state = answer["state"].as_str();
    let state = state.ok_or("the index dump has no state")?;
    // `Value` gives null for a field that is missing too, and that is not the same.
    let is_null = |name: &str| match answer.get(name) {
        Some(value) => Ok(value.is_null()),
        None => Err(format!("the index dump has no {name}")),
    };
    let following = match (is_null("pending")?, is_null("unwatched_folders")?) {
        (true, true) => None,
        (false, false) => {
            let pending = answer["pending"].as_u64();
            let pending = pending.ok_or("what is pending is not a number")?;
            Some((pending, problems("unwatched_folders")?.1))
        }
        _ => return Err("only one of pending and unwatched_folders is null".into()),
    };
    let refused = listing.unlisted.len();
    if !is_honest(&status, state, &reasons, following, refused, failed) {
        let said = format!("{status}, {state}, {reasons:?}, pending and unwatched {following:?}");
        return Err(format!("the index dump contradicts itself: {said}").into());
    }
    Ok(Dump {
        listing,
        status,
        reasons,
        failed,
    })
}

/// Whether the parts of an answer that say how far it can be trusted agree: `complete`
/// needs an index that is live or saved and nothing refused or failed, and whatever
/// stands in its way is a reason. `following` is how much is pending and how many folders
/// are not watched, or `None` if both are null.
///
/// Every condition holds for each honest answer, because `Trust::judge` in
/// `crates/kojast/src/answer.rs` makes all parts at once from the same few values:
/// - The two numbers are there exactly if the index follows the disk, and else it is
///   `saved`, for which none of the three reasons below is ever given.
/// - `degraded` is given exactly if the number of unwatched folders is not 0.
/// - `behind` is given exactly if something is pending and `scanning` is not given. During
///   the scan what is pending is part of it. That `scanning` needs something pending is not
///   promised, so it is not asked for.
/// - The state is the first of the reasons given, in this order, and `live` without any.
fn is_honest(
    status: &str,
    state: &str,
    reasons: &[String],
    following: Option<(u64, usize)>,
    refused: usize,
    failed: usize,
) -> bool {
    let given = |reason: &str| reasons.iter().any(|given| given == reason);
    let first = ["scanning", "behind", "degraded"]
        .into_iter()
        .find(|reason| given(reason));
    let state_is_right = match following {
        None => state == "saved" && first.is_none(),
        Some((pending, unwatched)) => {
            state == first.unwrap_or("live")
                && given("behind") == (pending > 0 && !given("scanning"))
                && given("degraded") == (unwatched > 0)
        }
    };
    status
        == if reasons.is_empty() {
            "complete"
        } else {
            "partial"
        }
        && state_is_right
        && given("denied") == (refused > 0)
        && given("failed") == (failed > 0)
}

fn row(value: &Value) -> Option<Row> {
    let size = &value["size"];
    Some(Row {
        path: exact(&value["path"])?,
        kind: match value["kind"].as_str()? {
            "file" => Kind::File,
            "folder" => Kind::Folder,
            "link" => Kind::Link,
            "other" => Kind::Other,
            _ => return None,
        },
        size: if size.is_null() {
            None
        } else {
            Some(size.as_u64()?)
        },
        modified: Some(value["modified"].as_i64()?.into()),
    })
}

/// A path: a string, or for one that is not Unicode a list of the numbers this
/// system writes names in.
fn exact(path: &Value) -> Option<OsString> {
    if let Some(text) = path.as_str() {
        return Some(text.into());
    }
    #[cfg(unix)]
    return Some(std::os::unix::ffi::OsStringExt::from_vec(numbers(
        &path["bytes"],
    )?));
    #[cfg(windows)]
    return Some(std::os::windows::ffi::OsStringExt::from_wide(&numbers::<
        u16,
    >(
        &path["units"],
    )?));
}

fn numbers<T: TryFrom<u64>>(list: &Value) -> Option<Vec<T>> {
    let numbers = list.as_array()?.iter();
    numbers.map(|n| T::try_from(n.as_u64()?).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::{Kind, Row};
    use std::ffi::OsString;

    #[cfg(unix)]
    const ODD: (&str, &str) = (r#"{"bytes":[111,255]}"#, r#"{"units":[111,55296]}"#);
    #[cfg(windows)]
    const ODD: (&str, &str) = (r#"{"units":[111,55296]}"#, r#"{"bytes":[111,255]}"#);

    fn odd_name() -> OsString {
        #[cfg(unix)]
        return std::os::unix::ffi::OsStringExt::from_vec(vec![111, 255]);
        #[cfg(windows)]
        return std::os::windows::ffi::OsStringExt::from_wide(&[111, 55296]);
    }

    fn answer(results: &str) -> String {
        let total = results.matches("\"path\"").count();
        format!(
            r#"{{"status":"partial","state":"saved","reasons":["denied"],"pending":null,
                "unwatched_folders":null,"root":"r","taken_at":1,"age_seconds":0,
                "refused_folders":{{"count":1,"first":[{{"path":"shut","error":"no"}}]}},
                "failed_entries":{{"count":0,"first":[]}},
                "total":{total},"truncated":false,"limit":0,
                "view":"all","hidden":0,"results":[{results}]}}"#
        )
    }

    #[test]
    fn every_part_of_the_dump_is_read() -> Result<()> {
        let results = format!(
            r#"{{"path":"a","kind":"file","size":5,"modified":-3}},
               {{"path":"a","kind":"folder","size":null,"modified":7}},
               {{"path":{},"kind":"link","size":null,"modified":7}}"#,
            ODD.0
        );
        let dump = parse(answer(&results).as_bytes())?;
        let row = |path: OsString, kind, size, modified| Row {
            path,
            kind,
            size,
            modified: Some(modified),
        };
        // Both rows for "a" are kept, so that the comparison sees the duplicate.
        let expected = [
            row("a".into(), Kind::File, Some(5), -3),
            row("a".into(), Kind::Folder, None, 7),
            row(odd_name(), Kind::Link, None, 7),
        ];
        assert_eq!(dump.listing.rows, expected);
        assert_eq!(dump.listing.unlisted, ["shut"]);
        assert_eq!((dump.status.as_str(), dump.failed), ("partial", 0));
        assert_eq!(dump.reasons, ["denied"]);
        Ok(())
    }

    #[test]
    fn a_dump_that_contradicts_itself_is_an_error() -> Result<()> {
        let good = answer("");
        parse(good.as_bytes())?;
        for (part, wrong) in [
            (r#""status":"partial""#, r#""status":"complete""#),
            (r#"["denied"]"#, "[]"),
            (r#"["denied"]"#, r#"["failed"]"#),
            (r#""state":"saved""#, r#""state":"scanning""#),
            (
                r#""failed_entries":{"count":0"#,
                r#""failed_entries":{"count":1"#,
            ),
            // One more that is not named, and lists in the shape they had before.
            (
                r#""refused_folders":{"count":1"#,
                r#""refused_folders":{"count":2"#,
            ),
            ("refused_folders", "refused"),
            ("failed_entries", "failed"),
        ] {
            let bad = good.replace(part, wrong);
            assert_ne!(bad, good);
            assert!(parse(bad.as_bytes()).is_err(), "accepted: {bad}");
        }

        // What an index says that follows the disk, with nothing refused or failed: the
        // state, the reasons, `pending`, and how many folders are not watched.
        let says = |state: &str, reasons: &[&str], pending: &str, unwatched: &str| {
            let status = ["partial", "complete"][usize::from(reasons.is_empty())];
            let unwatched = match unwatched {
                "null" => "null".to_string(),
                count => format!(r#"{{"count":{count},"first":[]}}"#),
            };
            [
                (r#""status":"partial""#, format!(r#""status":"{status}""#)),
                (r#""state":"saved""#, format!(r#""state":"{state}""#)),
                (r#"["denied"]"#, format!("{reasons:?}")),
                (r#""pending":null"#, format!(r#""pending":{pending}"#)),
                (
                    r#""unwatched_folders":null"#,
                    format!(r#""unwatched_folders":{unwatched}"#),
                ),
                (
                    r#"{"count":1,"first":[{"path":"shut","error":"no"}]}"#,
                    r#"{"count":0,"first":[]}"#.to_string(),
                ),
            ]
            .iter()
            .fold(good.clone(), |text, (part, new)| {
                assert_eq!(text.matches(part).count(), 1, "{part}");
                text.replace(part, new)
            })
        };
        for (state, reasons, pending, unwatched) in [
            ("saved", &[][..], "null", "null"),
            ("live", &[], "0", "0"),
            ("scanning", &["scanning"], "5", "0"),
            // Nobody has promised that work waits at every moment of the scan.
            ("scanning", &["scanning"], "0", "0"),
            ("scanning", &["scanning", "degraded"], "5", "3"),
            ("behind", &["behind"], "5", "0"),
            ("behind", &["behind", "degraded"], "5", "3"),
            ("degraded", &["degraded"], "0", "3"),
        ] {
            let honest = says(state, reasons, pending, unwatched);
            parse(honest.as_bytes()).map_err(|e| format!("{e}: {honest}"))?;
        }
        let mut accepted = Vec::new();
        for (rule, state, reasons, pending, unwatched) in [
            ("unwatched, not said", "live", &[][..], "0", "3"),
            ("unwatched, not said", "scanning", &["scanning"], "5", "3"),
            ("none unwatched", "degraded", &["degraded"], "0", "0"),
            ("work waits, not said", "live", &[], "5", "0"),
            ("work waits, not said", "degraded", &["degraded"], "5", "3"),
            ("nothing waits", "behind", &["behind"], "0", "0"),
            (
                "part of the scan",
                "scanning",
                &["scanning", "behind"],
                "5",
                "0",
            ),
            (
                "not the first",
                "degraded",
                &["behind", "degraded"],
                "5",
                "3",
            ),
            ("not the first", "live", &["degraded"], "0", "3"),
            ("saved, followed", "saved", &[], "0", "0"),
            ("saved, followed", "saved", &["degraded"], "null", "null"),
            ("one null", "saved", &[], "0", "null"),
            ("one null", "live", &[], "0", "null"),
            ("one null", "live", &[], "null", "0"),
            ("live, not followed", "live", &[], "null", "null"),
            ("not a number", "live", &[], "\"0\"", "0"),
            ("not a number", "live", &[], "0", "\"0\""),
        ] {
            let bad = says(state, reasons, pending, unwatched);
            if parse(bad.as_bytes()).is_ok() {
                accepted.push((rule, state, reasons, pending, unwatched));
            }
        }
        for field in [r#""pending":null,"#, r#""unwatched_folders":null,"#] {
            let bad = good.replace(field, "");
            assert_ne!(bad, good);
            if parse(bad.as_bytes()).is_ok() {
                accepted.push(("missing", field, &[], "", ""));
            }
        }
        assert!(accepted.is_empty(), "accepted: {accepted:#?}");
        Ok(())
    }

    #[test]
    fn a_dump_without_all_its_rows_is_an_error() -> Result<()> {
        let good = answer(r#"{"path":"a","kind":"file","size":1,"modified":1}"#);
        parse(good.as_bytes())?;
        for (part, wrong) in [
            (r#""truncated":false"#, r#""truncated":true"#),
            (r#""truncated":false,"#, ""),
            (r#""total":1"#, r#""total":2"#),
            (r#""total":1"#, r#""total":0"#),
            (r#""total":1,"#, ""),
            // What a view hid is in the index too.
            (r#""hidden":0"#, r#""hidden":1"#),
            (r#""hidden":0,"#, ""),
        ] {
            let bad = good.replace(part, wrong);
            assert_ne!(bad, good);
            assert!(parse(bad.as_bytes()).is_err(), "accepted: {bad}");
        }
        Ok(())
    }

    #[test]
    fn a_dump_that_is_not_understood_is_an_error() {
        let foreign = format!(
            r#"{{"path":{},"kind":"file","size":1,"modified":1}}"#,
            ODD.1
        );
        for bad in [
            String::new(),
            "{}".into(),
            answer(r#"{"path":"a","kind":"new","size":1,"modified":1}"#),
            answer(r#"{"path":"a","kind":"file","size":-1,"modified":1}"#),
            answer(r#"{"path":"a","kind":"file","size":1}"#),
            answer(r#"{"kind":"file","size":1,"modified":1}"#),
            answer(&foreign),
        ] {
            assert!(parse(bad.as_bytes()).is_err(), "accepted: {bad}");
        }
    }
}
