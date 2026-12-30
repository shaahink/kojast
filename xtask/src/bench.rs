//! `cargo xtask bench-report` and `bench-compare`: read the records that
//! `tools/measure.ps1` writes and `bench/targets.toml`, write the table in
//! `bench/RESULTS.md`, and say whether a newer build is slower or larger than allowed.
//! What a record holds is said in `bench/common.py`, which writes it.
//!
//! Exit codes of `bench-compare`: 0 within the limits; 1 a limit is passed, or a limited
//! figure was not measured or not often enough; 2 the records decide nothing: in use,
//! disturbed, a trial, a failed section, or two taken under different conditions; 3 they
//! could not be read. Of `bench-report`: 0 written or up to date, 1 out of date or a record
//! without its line in the index, 3 not readable.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::Result;

const BEGIN: &str = "<!-- bench-report: begin. Written by `cargo xtask bench-report`. -->";
const END: &str = "<!-- bench-report: end -->";
const SCHEMA: u64 = 1;

/// One row of `bench/targets.toml`; the keys are explained there.
type Target = BTreeMap<String, f64>;

#[derive(Debug, Default, PartialEq)]
struct Targets {
    phase_start: String,
    /// By scenario and metric, with what `of` names.
    rows: BTreeMap<(String, String), (Target, Option<String>)>,
}

#[derive(Clone, Debug)]
struct Metric {
    name: String,
    subject: String,
    unit: String,
    median: f64,
    p99: Option<f64>,
    n: usize,
}

#[derive(Clone, Debug)]
struct Record {
    run: String,
    commit: String,
    scenario: String,
    system: String,
    in_use: bool,
    disturbed: bool,
    trial: bool,
    failed: usize,
    /// What two records must have in common to be compared.
    conditions: Vec<(&'static str, String)>,
    entries: BTreeMap<String, u64>,
    metrics: Vec<Metric>,
}

const KEYS: [&str; 8] = [
    "must",
    "stretch",
    "must_p99",
    "stretch_p99",
    "ratio",
    "must_of",
    "stretch_of",
    "stretch_ratio",
];

/// The part of TOML that `bench/targets.toml` uses. Anything else is an error, so that no
/// target is passed over.
fn parse_targets(text: &str) -> Result<Targets> {
    let mut targets = Targets::default();
    let mut row = None;
    for (number, line) in (1..).zip(text.lines()) {
        let line = line.split('#').next().unwrap_or_default().trim();
        let wrong = |what: &str| format!("targets, line {number}: {what}");
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let (scenario, metric) = name.split_once('.').ok_or(wrong("no scenario.metric"))?;
            let key = (scenario.to_string(), metric.to_string());
            if targets.rows.contains_key(&key) {
                return Err(wrong("a second row of this name").into());
            }
            targets.rows.insert(key.clone(), Default::default());
            row = Some(key);
            continue;
        }
        let (key, value) = line.split_once('=').ok_or(wrong("no key = value"))?;
        let (key, value) = (key.trim(), value.trim());
        let text = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
        let is_new = match (row.as_ref().and_then(|r| targets.rows.get_mut(r)), text) {
            (None, Some(text)) if key == "phase_start" => {
                std::mem::replace(&mut targets.phase_start, text.into()).is_empty()
            }
            (Some((_, of)), Some(text)) if key == "of" => of.replace(text.into()).is_none(),
            (Some((target, _)), None) if KEYS.contains(&key) => {
                let value = value.parse().map_err(|_| wrong("not a number"))?;
                target.insert(key.into(), value).is_none()
            }
            _ => return Err(wrong("not understood").into()),
        };
        if !is_new {
            return Err(wrong("a key given twice").into());
        }
    }
    let of_nothing = |(target, of): &(Target, Option<String>)| {
        of.is_none() && (target.contains_key("must_of") || target.contains_key("stretch_of"))
    };
    if targets.phase_start.is_empty() || targets.rows.values().any(of_nothing) {
        return Err("targets: no phase_start, or a must_of without its of".into());
    }
    Ok(targets)
}

fn parse_record(text: &str) -> Result<Record> {
    let record: Value = serde_json::from_str(text)?;
    if record["schema"].as_u64() != Some(SCHEMA) {
        return Err(format!("a record of schema {}, not {SCHEMA}", record["schema"]).into());
    }
    let mut entries = BTreeMap::new();
    for (subject, facts) in record["subjects"].as_object().ok_or("no `subjects`")? {
        for (key, name) in [("entries", ""), ("entries_root", "_root")] {
            if let Some(count) = facts[key].as_u64() {
                entries.insert(format!("{subject}{name}"), count);
            }
        }
    }
    let mut metrics = Vec::new();
    for metric in record["metrics"].as_array().ok_or("no `metrics`")? {
        let unit = word(metric, "unit")?;
        if !["ms", "s", "bytes", "count", "bytes_per_entry"].contains(&unit.as_str()) {
            return Err(format!("a metric in the unit {unit}").into());
        }
        metrics.push(Metric {
            name: word(metric, "name")?,
            subject: word(metric, "subject")?,
            unit,
            median: metric["median"]
                .as_f64()
                .ok_or("a metric without `median`")?,
            p99: metric["p99"].as_f64(),
            n: usize::try_from(metric["n"].as_u64().ok_or("a metric without `n`")?)?,
        });
    }
    let marked = |key: &str| {
        let mark = record[key].as_bool();
        mark.ok_or(format!("a record without `{key}`"))
    };
    let mut conditions = Vec::new();
    for key in ["scenario", "system", "tree", "cache", "power", "burst"] {
        let value = record.get(key).ok_or(format!("a record without `{key}`"))?;
        conditions.push((key, value.to_string()));
    }
    Ok(Record {
        run: word(&record, "run")?,
        commit: word(&record, "commit")?,
        scenario: word(&record, "scenario")?,
        system: word(&record, "system")?,
        in_use: marked("in_use")?,
        disturbed: marked("disturbed")?,
        trial: marked("trial")?,
        failed: record["failed"].as_array().ok_or("no `failed`")?.len(),
        conditions,
        entries,
        metrics,
    })
}

impl Record {
    fn find(&self, name: &str, subject: &str) -> Option<&Metric> {
        let is_it = |metric: &&Metric| metric.name == name && metric.subject == subject;
        self.metrics.iter().find(is_it)
    }
}

/// Why no gate may rest on this record.
fn why_it_decides_nothing(record: &Record) -> Vec<String> {
    let failed = format!("{} sections failed", record.failed);
    let reasons = [
        (record.in_use, "the machine was in use"),
        (
            record.disturbed,
            "the machine was busy when the session ended",
        ),
        (record.trial, "a trial run"),
        (record.failed > 0, failed.as_str()),
    ];
    let holding = reasons.iter().filter(|(holds, _)| *holds);
    holding
        .map(|(_, why)| format!("{}: {why}", record.run))
        .collect()
}

/// What keeps two records from being compared.
fn differences(old: &Record, new: &Record) -> Vec<String> {
    let pairs = old.conditions.iter().zip(&new.conditions);
    let mut found: Vec<String> = pairs
        .filter(|(old, new)| old != new)
        .map(|((name, old), (_, new))| format!("{name} differs: {old} and {new}"))
        .collect();
    let entries = |record: &Record| record.entries.get("new").copied().unwrap_or(0);
    let (one, other) = (entries(old), entries(new));
    if one.abs_diff(other) * 10 > one.min(other) {
        found.push(format!("entries differ by over a tenth: {one} and {other}"));
    }
    found
}

fn exit_code(decides: bool, is_within: bool) -> u8 {
    match (decides, is_within) {
        (false, _) => 2,
        (true, is_within) => u8::from(!is_within),
    }
}

/// A line of `bench/results/index.jsonl`. With `"kind": "prototype"` its record is of the
/// experiment in `spikes/live-index`, which is no session and has other fields.
#[derive(Clone, Debug)]
struct Line {
    run: String,
    commit: String,
    record: String,
    is_prototype: bool,
}

fn word(value: &Value, key: &str) -> Result<String> {
    let word = value[key].as_str().map(String::from);
    Ok(word.ok_or(format!("no `{key}`"))?)
}

fn parse_line(text: &str) -> Result<Line> {
    let line: Value = serde_json::from_str(text).map_err(|e| format!("index.jsonl: {e}"))?;
    let is_prototype = match &line["kind"] {
        Value::Null => false,
        kind if kind == "prototype" => true,
        kind => return Err(format!("index.jsonl: a record of the kind {kind}").into()),
    };
    let word = |key| word(&line, key).map_err(|e| format!("index.jsonl: a line with {e}"));
    Ok(Line {
        run: word("run")?,
        commit: word("commit")?,
        record: word("record")?,
        is_prototype,
    })
}

/// The record of a line, if it is of a session; an error if it is not what the line says.
/// What tells the two apart is `part`: only the prototype's script measures in parts.
fn record_of(line: &Line, text: &str) -> Result<Option<Record>> {
    let value: Value = serde_json::from_str(text)?;
    let named = (word(&value, "run")?, word(&value, "commit")?);
    if named != (line.run.clone(), line.commit.clone()) {
        return Err("the run or the commit is not that of its line in index.jsonl".into());
    }
    match (line.is_prototype, value.get("part").is_some()) {
        (true, true) => {
            for key in ["started", "system"] {
                word(&value, key)?;
            }
            Ok(None)
        }
        (false, false) => parse_record(text).map(Some),
        (true, false) => Err("a session's record, and its line says prototype".into()),
        (false, true) => Err("a prototype's record, and its line does not say so".into()),
    }
}

/// The records without a line in the index, and the lines without a record or given twice.
fn unmatched(indexed: &[String], on_disk: &[String]) -> Vec<String> {
    let no_line = on_disk.iter().filter(|name| !indexed.contains(name));
    let mut found: Vec<String> = no_line
        .map(|name| format!("{name} has no line in index.jsonl"))
        .collect();
    for (at, name) in indexed.iter().enumerate() {
        if !on_disk.contains(name) {
            found.push(format!("index.jsonl names {name}, which is not there"));
        } else if indexed[..at].contains(name) {
            found.push(format!("index.jsonl names {name} twice"));
        }
    }
    found
}

/// What `bench-compare` prints, and whether every ratio is within its limit. The old figures
/// are those of one subject of the first record, the new ones those of the build `new`. A
/// target that is missed or was not measured is said; only a ratio over its limit, or not
/// measured at least twice on each side, is red.
fn judge(targets: &Targets, old: (&Record, &str), new: &Record) -> (String, bool) {
    let (mut said, mut is_within, mut not_measured) = (String::new(), true, 0);
    for metric in new.metrics.iter().filter(|m| m.subject == "new") {
        let row = targets
            .rows
            .get(&(new.scenario.clone(), metric.name.clone()));
        let limit = row.and_then(|(target, _)| target.get("ratio"));
        let before = old.0.find(&metric.name, old.1);
        let ratio = before.map(|before| metric.median / before.median);
        let mut notes = Vec::new();
        if let Some((before, ratio)) = before.zip(ratio)
            && metric.unit != "count"
        {
            notes.push(format!("{ratio:.2} times {}", shown(before)));
        }
        if let Some(limit) = limit {
            let (verdict, is_red) = match (before, ratio) {
                (Some(before), Some(ratio)) if before.n > 1 && metric.n > 1 => {
                    // Nought by nought is no number, and not within a limit.
                    let is_over = ratio > *limit || ratio.is_nan();
                    let word = if is_over { "OVER" } else { "within" };
                    (format!("{word} {limit}"), is_over)
                }
                (Some(before), _) => {
                    let counts = format!("{} and {}", before.n, metric.n);
                    (format!("RED: not enough samples, {counts}"), true)
                }
                (None, _) => ("RED: not measured in the old record".into(), true),
            };
            is_within &= !is_red;
            notes.push(verdict);
        }
        if let Some((target, of)) = row {
            let (more, missing) = against(target, of.as_deref(), metric, new, ratio);
            notes.extend(more);
            not_measured += missing;
        }
        if !notes.is_empty() {
            let (name, notes) = (&metric.name, notes.join("; "));
            let _ = writeln!(said, "  {name:<36} {:>8}  {notes}", shown(metric));
        }
    }
    for ((scenario, name), (target, _)) in &targets.rows {
        if *scenario == new.scenario && new.find(name, "new").is_none() {
            let is_red = target.contains_key("ratio");
            is_within &= !is_red;
            not_measured += 1;
            let what = if is_red { "RED: " } else { "" };
            let _ = writeln!(said, "  {name:<36} {:>8}  {what}not measured", "–");
        }
    }
    let were = if not_measured == 1 { " was" } else { "s were" };
    let _ = writeln!(said, "  {not_measured} target{were} not measured");
    (said, is_within)
}

/// The targets of its row that a figure misses or that were not measured, and how many
/// were not.
fn against(
    target: &Target,
    of: Option<&str>,
    metric: &Metric,
    record: &Record,
    ratio: Option<f64>,
) -> (Vec<String>, usize) {
    // Everything has two figures, over all it holds and in the root. The harder one counts.
    let others = match of {
        Some("everything") => ["everything", "everything_root"]
            .iter()
            .filter_map(|subject| Some((*subject, record.find(&metric.name, subject)?)))
            .collect(),
        Some(of) => Vec::from_iter(record.find(of, "new").map(|other| (of, other))),
        None => Vec::new(),
    };
    let shares = others.iter().map(|(_, other)| metric.median / other.median);
    let mut said: Vec<String> = shares
        .clone()
        .zip(&others)
        .map(|(share, (name, _))| format!("{share:.2} times {name}"))
        .collect();
    let mut missing = 0;
    for (ending, figure) in [
        ("", Some(metric.median)),
        ("_p99", metric.p99),
        ("_of", shares.reduce(f64::max)),
        ("_ratio", ratio),
    ] {
        for word in ["must", "stretch"] {
            let key = format!("{word}{ending}");
            let Some(wanted) = target.get(&key) else {
                continue;
            };
            let Some(figure) = figure else {
                said.push(format!("{key} {wanted} not measured"));
                missing += 1;
                break;
            };
            if figure > *wanted {
                said.push(match ending {
                    "_p99" => format!("{key} {wanted} missed: {figure:.2}"),
                    _ => format!("{key} {wanted} missed"),
                });
                break; // A must that is missed says enough.
            }
        }
    }
    (said, missing)
}

/// The name of a unit in the table, and by how much its figures are divided.
fn unit(unit: &str) -> (&str, f64, usize) {
    match unit {
        "bytes" => ("MiB", 1_048_576.0, 1),
        "bytes_per_entry" => ("bytes per entry", 1.0, 0),
        "s" => ("s", 1.0, 2),
        other => (other, 1.0, 1),
    }
}

fn shown(metric: &Metric) -> String {
    let (_, divided_by, mut digits) = unit(&metric.unit);
    if metric.unit == "ms" && metric.median < 10.0 {
        digits = 2;
    }
    format!("{:.digits$}", metric.median / divided_by)
}

/// The tables of `bench/RESULTS.md`, from the records in the order they were taken. Records
/// that decide nothing are left out.
fn tables(targets: &Targets, records: &[Record]) -> String {
    let mut by_scenario: BTreeMap<(&str, &str), Vec<&Record>> = BTreeMap::new();
    let deciding = |record: &&Record| why_it_decides_nothing(record).is_empty();
    for record in records.iter().filter(deciding) {
        let key = (record.scenario.as_str(), record.system.as_str());
        by_scenario.entry(key).or_default().push(record);
    }
    let mut said = String::new();
    if by_scenario.is_empty() {
        said += "\nNo record yet.\n";
    }
    for ((scenario, system), records) in by_scenario {
        let Some(now) = records.last() else { continue };
        let start = records.iter().find(|r| r.commit == targets.phase_start);
        let with_reference = |r: &&&Record| r.metrics.iter().any(|m| m.subject == "everything");
        let reference = records.iter().rev().find(with_reference);
        let held = |record: &Record, subject: &str| match record.entries.get(subject) {
            Some(count) => format!("{count} entries"),
            None => "entries not known".into(),
        };
        let _ = writeln!(said, "\n### {scenario}, {system}\n");
        if let Some(r) = reference {
            let (all, root) = (held(r, "everything"), held(r, "everything_root"));
            let _ = writeln!(said, "- Everything: `{}`, {all}, {root} in the root", r.run);
        }
        if let Some(r) = start {
            let _ = writeln!(said, "- Phase's start: `{}`, {}", r.run, held(r, "new"));
        }
        let _ = writeln!(said, "- Now: `{}`, {}\n", now.run, held(now, "new"));
        said += "| Median | Everything | Phase's start | Now |\n|---|---|---|---|\n";
        // Then what only Everything has: its memory as it is now, not after a scan.
        let theirs = reference.iter().flat_map(|r| &r.metrics);
        let only_theirs =
            theirs.filter(|m| m.subject == "everything" && now.find(&m.name, "new").is_none());
        let ours = now.metrics.iter().filter(|m| m.subject == "new");
        for metric in ours.chain(only_theirs) {
            if metric.unit == "count" {
                continue;
            }
            let of = |record: Option<&&Record>, subject: &str| {
                record
                    .and_then(|r| r.find(&metric.name, subject))
                    .map(shown)
            };
            let everything = match (
                of(reference, "everything"),
                of(reference, "everything_root"),
            ) {
                (Some(all), Some(root)) => format!("{all} ({root})"),
                (all, _) => all.unwrap_or("–".into()),
            };
            let before = of(start, "new").unwrap_or("–".into());
            let (name, unit) = (&metric.name, unit(&metric.unit).0);
            let now = of(Some(now), "new").unwrap_or("–".into());
            let _ = writeln!(said, "| {name}, {unit} | {everything} | {before} | {now} |");
        }
    }
    said
}

/// `page` with what is between its two marks replaced.
fn with_tables(page: &str, tables: &str) -> Result<String> {
    let marks = (page.matches(BEGIN).count(), page.matches(END).count());
    let parts = page
        .split_once(BEGIN)
        .and_then(|(before, rest)| Some((before, rest.split_once(END)?.1)));
    match (marks, parts) {
        ((1, 1), Some((before, after))) => Ok(format!("{before}{BEGIN}\n{tables}{END}{after}")),
        _ => Err("the page does not have its two marks, once each and in order".into()),
    }
}

fn bench_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../bench")
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()).into())
}

fn read_record(path: &Path) -> Result<Record> {
    parse_record(&read(path)?).map_err(|e| format!("{}: {e}", path.display()).into())
}

/// Writes the tables, or with `check` only says whether they are what the records give.
pub(crate) fn report(check: bool) -> Result<bool> {
    let bench = bench_folder();
    let targets = parse_targets(&read(&bench.join("targets.toml"))?)?;
    let results = bench.join("results");
    let mut indexed = Vec::new();
    // Only added to, so its lines are in the order of the runs.
    for line in read(&results.join("index.jsonl"))?.lines() {
        indexed.push(parse_line(line)?);
    }
    let mut on_disk = Vec::new();
    for item in fs::read_dir(results.join("raw"))? {
        let name = item?.file_name().to_string_lossy().into_owned();
        on_disk.extend(name.ends_with(".json").then(|| format!("raw/{name}")));
    }
    let names: Vec<String> = indexed.iter().map(|line| line.record.clone()).collect();
    let unmatched = unmatched(&names, &on_disk);
    if !unmatched.is_empty() {
        println!("bench/results: {}", unmatched.join("; "));
        return Ok(false);
    }
    let mut records = Vec::new();
    for line in &indexed {
        let text = read(&results.join(&line.record))?;
        records.extend(record_of(line, &text).map_err(|e| format!("{}: {e}", line.record))?);
    }
    let prototypes = indexed.iter().filter(|line| line.is_prototype).count();
    let path = bench.join("RESULTS.md");
    let page = read(&path)?;
    let mut said = tables(&targets, &records);
    if prototypes > 0 {
        let _ = writeln!(
            said,
            "\n{prototypes} records of a prototype are in `results/raw/` too and have no row here: \
             see `reports/Compact index experiment 2.md`."
        );
    }
    let current = with_tables(&page, &said)?;
    let is_current = page == current;
    if check || is_current {
        let said = if is_current {
            "up to date"
        } else {
            "OUT OF DATE"
        };
        println!(
            "bench/RESULTS.md is {said}, {} records and {prototypes} of a prototype",
            records.len()
        );
        return Ok(is_current);
    }
    fs::write(&path, current)?;
    println!("bench/RESULTS.md written, {} records", records.len());
    Ok(true)
}

/// Compares the build `new` of two records, or without a second one the two builds, `old`
/// and `new`, of one. Returns the exit code.
pub(crate) fn compare(first: &str, second: Option<&str>) -> Result<u8> {
    let bench = bench_folder();
    let targets = parse_targets(&read(&bench.join("targets.toml"))?)?;
    let open = |name: &str| match Path::new(name).extension() {
        Some(kind) if kind == "json" => read_record(Path::new(name)),
        _ => read_record(&bench.join("results/raw").join(format!("{name}.json"))),
    };
    let old = open(first)?;
    let (subject, new) = match second {
        Some(second) => ("new", open(second)?),
        None => ("old", old.clone()),
    };
    if !old.metrics.iter().any(|metric| metric.subject == subject) {
        return Err(format!("{} has no build called {subject}", old.run).into());
    }
    println!(
        "old: {}, build {subject}\nnew: {}, build new",
        old.run, new.run
    );
    let mut why = why_it_decides_nothing(&new);
    if second.is_some() {
        why.extend(why_it_decides_nothing(&old));
        why.extend(differences(&old, &new));
    }
    let (said, is_within) = judge(&targets, (&old, subject), &new);
    print!("{said}");
    if !why.is_empty() {
        println!("DECIDES NOTHING: {}", why.join("; "));
    } else if is_within {
        println!("bench-compare: WITHIN THE LIMITS");
    } else {
        println!("bench-compare: OVER A LIMIT");
    }
    Ok(exit_code(why.is_empty(), is_within))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGETS: &str = "\
# a comment
phase_start = \"aaaaaaa\"
[code.search_e] # another
must = 10
stretch_p99 = 8
ratio = 1.2
of = \"everything\"
must_of = 1.0
[code.first_scan]
ratio = 1.1
";

    /// A record of the scenario `code` with these medians: name, subject, unit, median.
    fn record(commit: &str, metrics: &[(&str, &str, &str, f64)]) -> String {
        let metrics: Vec<Value> = metrics
            .iter()
            .map(|(name, subject, unit, median)| {
                serde_json::json!({"name": name, "subject": subject, "unit": unit, "n": 100,
                    "median": median, "min": median, "max": median, "p99": median * 1.1,
                    "samples": [median]})
            })
            .collect();
        serde_json::json!({"schema": 1, "run": format!("run-{commit}"), "commit": commit,
            "scenario": "code", "system": "windows", "in_use": false, "disturbed": false,
            "trial": false, "failed": [], "tree": "T", "cache": "warm", "power": "mains", "burst": 9,
            "subjects": {"new": {"entries": 650}, "everything": {"entries": 1190, "entries_root": 102}},
            "metrics": metrics})
        .to_string()
    }

    fn searched(commit: &str, e: f64, scan: f64) -> Result<Record> {
        let text = record(
            commit,
            &[
                ("search_e", "everything", "ms", 13.0),
                ("search_e", "everything_root", "ms", 9.5),
                ("search_e", "new", "ms", e),
                ("first_scan", "new", "s", scan),
                ("memory_after_scan", "new", "bytes", 1_048_576.0),
                ("matches_e", "new", "count", 7.0),
            ],
        );
        parse_record(&text)
    }

    #[test]
    fn targets_are_read_by_scenario_and_metric() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        assert_eq!(targets.phase_start, "aaaaaaa");
        assert_eq!(targets.rows.len(), 2);
        let (e, of) = &targets.rows[&("code".into(), "search_e".into())];
        assert_eq!((e["must"], e["stretch_p99"], e["ratio"]), (10.0, 8.0, 1.2));
        assert_eq!(of.as_deref(), Some("everything"));
        Ok(())
    }

    #[test]
    fn a_target_that_is_not_understood_is_an_error() -> Result<()> {
        for wrong in [
            "[code.x]\nmsut = 1",
            "[code.x]\nmust = ten",
            "[code.x]\nmust = 1\nmust = 2",
            "[code.x]\nmust = 1\n[code.x]\nratio = 1",
            "[x]\nmust = 1",
            "[code.x]\nmust",
            "[code.x]\nmust_of = 1",
            "must = 1",
        ] {
            let text = format!("phase_start = \"a\"\n{wrong}\n");
            assert!(parse_targets(&text).is_err(), "accepted: {wrong}");
        }
        assert!(parse_targets("[code.x]\nmust = 1\n").is_err(), "no start");
        Ok(())
    }

    #[test]
    fn the_targets_in_the_repository_are_understood() -> Result<()> {
        let targets = parse_targets(include_str!("../../bench/targets.toml"))?;
        let row = &targets.rows[&("whole-drive".into(), "search_e_by_size".into())];
        assert_eq!((row.0["must"], row.0["stretch"]), (25.0, 12.0));
        Ok(())
    }

    #[test]
    fn a_record_of_another_schema_or_without_a_field_is_an_error() -> Result<()> {
        let good = record("a", &[("search_e", "new", "ms", 1.0)]);
        assert!(parse_record(&good).is_ok());
        for (from, to) in [
            ("\"schema\":1", "\"schema\":2"),
            ("\"in_use\":false,", ""),
            ("\"median\":1.0,", ""),
            ("\"unit\":\"ms\"", "\"unit\":\"MB\""),
        ] {
            let bad = good.replace(from, to);
            assert_ne!(bad, good, "nothing replaced: {from}");
            assert!(parse_record(&bad).is_err(), "accepted: {bad}");
        }
        Ok(())
    }

    #[test]
    fn a_ratio_over_its_limit_is_red_and_one_at_it_is_not() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let old = searched("a", 50.0, 10.0)?;
        let judged = |e, scan| Result::Ok(judge(&targets, (&old, "new"), &searched("b", e, scan)?));
        let (said, is_within) = judged(60.0, 11.0)?;
        assert!(is_within, "{said}");
        assert!(!judged(60.1, 10.0)?.1);
        let (said, is_within) = judged(50.0, 11.2)?;
        assert!(!is_within);
        assert!(said.contains("OVER") && said.contains("1.12"), "{said}");
        Ok(())
    }

    #[test]
    fn a_target_that_is_missed_is_said_and_is_not_red() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let same = searched("a", 50.0, 10.0)?;
        let (said, is_within) = judge(&targets, (&same, "new"), &same);
        assert!(is_within);
        assert!(said.contains("must 10 missed"), "{said}");
        assert!(said.contains("3.85 times everything"), "{said}");
        Ok(())
    }

    #[test]
    fn a_figure_with_a_limit_that_was_not_measured_is_red() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let old = searched("a", 50.0, 10.0)?;
        let mut new = searched("b", 50.0, 10.0)?;
        new.metrics.retain(|metric| metric.name != "first_scan");
        let (said, is_within) = judge(&targets, (&old, "new"), &new);
        assert!(!is_within);
        assert!(said.contains("first_scan"), "{said}");
        Ok(())
    }

    #[test]
    fn the_old_and_the_new_build_of_one_session_are_compared() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let mut both = searched("b", 50.0, 10.0)?;
        for (name, median) in [("search_e", 40.0), ("first_scan", 10.0)] {
            let mut old = both.metrics[2].clone();
            (old.name, old.subject, old.median) = (name.into(), "old".into(), median);
            both.metrics.push(old);
        }
        let (said, is_within) = judge(&targets, (&both, "old"), &both);
        assert!(!is_within);
        assert!(said.contains("1.25"), "{said}");
        Ok(())
    }

    #[test]
    fn the_table_has_the_reference_the_start_and_now() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let mut in_use = searched("c", 99.0, 99.0)?;
        in_use.in_use = true;
        let mut broken = searched("d", 98.0, 98.0)?;
        broken.failed = 1;
        let records = [
            searched("0", 97.0, 97.0)?,
            searched("aaaaaaa", 61.0, 5.8)?,
            searched("b", 2.04, 5.5)?,
            in_use,
            broken,
        ];
        let said = tables(&targets, &records);
        for line in [
            "| search_e, ms | 13.0 (9.50) | 61.0 | 2.04 |",
            "| first_scan, s | – | 5.80 | 5.50 |",
            "| memory_after_scan, MiB | – | 1.0 | 1.0 |",
        ] {
            assert!(said.contains(line), "no line {line} in\n{said}");
        }
        assert!(said.contains("650") && said.contains("1190") && said.contains("102"));
        for other in ["99.0", "98.0", "97.0", "matches_e"] {
            assert!(!said.contains(other), "{other} in\n{said}");
        }
        Ok(())
    }

    #[test]
    fn a_table_changed_by_hand_is_out_of_date() -> Result<()> {
        let page = format!("before\n{BEGIN}\nold\n{END}\nafter\n");
        let current = with_tables(&page, "| 61.0 |\n")?;
        assert_eq!(
            current,
            format!("before\n{BEGIN}\n| 61.0 |\n{END}\nafter\n")
        );
        assert_eq!(with_tables(&current, "| 61.0 |\n")?, current);
        let by_hand = current.replace("61.0", "16.0");
        assert_ne!(with_tables(&by_hand, "| 61.0 |\n")?, by_hand);
        Ok(())
    }

    #[test]
    fn a_page_without_its_two_marks_is_an_error() -> Result<()> {
        for page in [
            String::from("nothing"),
            format!("{BEGIN}\n"),
            format!("{END}\n{BEGIN}\n"),
            format!("{BEGIN}\n{BEGIN}\n{END}\n"),
        ] {
            assert!(with_tables(&page, "x\n").is_err(), "accepted: {page}");
        }
        Ok(())
    }

    /// The record is of a run on a small made-up tree, as `tools/measure.ps1` wrote it.
    #[test]
    fn a_record_that_was_measured_is_read_back() -> Result<()> {
        let record = parse_record(include_str!("../tests/records/small-tree.json"))?;
        assert_eq!((record.scenario.as_str(), record.failed), ("code", 0));
        let targets = parse_targets(include_str!("../../bench/targets.toml"))?;
        let asked = record.find("search_e", "everything_root");
        assert!(asked.is_some_and(|m| m.unit == "ms" && m.p99 >= Some(m.median)));
        // Every target of this scenario has a figure, but for those of later tasks.
        for (scenario, name) in targets.rows.keys().filter(|(s, _)| s == "code") {
            let is_later = name.contains("k_changes") || name.contains("m_changes");
            assert_ne!(
                record.find(name, "new").is_some(),
                is_later,
                "{scenario}.{name}"
            );
        }
        assert!(record.trial, "a small tree is a trial");
        let deciding = Record {
            in_use: false,
            disturbed: false,
            trial: false,
            ..record
        };
        let said = tables(&targets, &[deciding]);
        assert!(said.contains("| memory_after_scan, MiB |"), "{said}");
        Ok(())
    }

    /// The same record: `old` and `new` were one program. It is the one run with a quiet
    /// machine to its end, and it does not show that every ratio is steady: that of
    /// a burst asked after its last file is 0.75 here and was 1.32 in the next run, see `w21.md`.
    #[test]
    fn a_build_measured_against_itself_is_within_the_limits() -> Result<()> {
        let record = parse_record(include_str!("../tests/records/small-tree.json"))?;
        let targets = parse_targets(include_str!("../../bench/targets.toml"))?;
        let (said, is_within) = judge(&targets, (&record, "old"), &record);
        assert!(is_within, "{said}");
        Ok(())
    }

    #[test]
    fn a_slowest_1_percent_is_judged_or_said_to_be_missing() -> Result<()> {
        let targets = parse_targets(&TARGETS.replace("stretch_p99 = 8", "must_p99 = 20"))?;
        let said = |record: &Record| judge(&targets, (record, "new"), record).0;
        let met = searched("a", 9.0, 10.0)?;
        assert!(!said(&met).contains("must_p99"), "{}", said(&met));
        let missed = searched("a", 19.0, 10.0)?;
        let line = "must_p99 20 missed: 20.90";
        assert!(said(&missed).contains(line), "{}", said(&missed));
        let mut absent = met.clone();
        absent.metrics.iter_mut().for_each(|m| m.p99 = None);
        assert!(
            said(&absent).contains("must_p99 20 not measured"),
            "{}",
            said(&absent)
        );
        assert!(
            said(&absent).contains("1 target was not measured"),
            "{}",
            said(&absent)
        );
        Ok(())
    }

    #[test]
    fn a_target_against_something_not_measured_is_said() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let mut alone = searched("a", 9.0, 10.0)?;
        alone.metrics.retain(|m| m.subject == "new");
        let (said, is_within) = judge(&targets, (&alone, "new"), &alone);
        assert!(is_within, "{said}");
        assert!(said.contains("must_of 1 not measured"), "{said}");
        Ok(())
    }

    #[test]
    fn everything_is_judged_by_the_harder_of_its_two_figures() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        // Faster than Everything over all it holds, 13, and slower than in the root, 9.5.
        let record = searched("a", 9.8, 10.0)?;
        let (said, _) = judge(&targets, (&record, "new"), &record);
        assert!(said.contains("0.75 times everything"), "{said}");
        assert!(said.contains("1.03 times everything_root"), "{said}");
        assert!(said.contains("must_of 1 missed"), "{said}");
        Ok(())
    }

    #[test]
    fn a_ratio_from_one_sample_a_side_is_red() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let whole = searched("a", 50.0, 10.0)?;
        let mut thin = whole.clone();
        thin.metrics.iter_mut().for_each(|m| m.n = 1);
        for (old, new) in [(&whole, &thin), (&thin, &whole)] {
            let (said, is_within) = judge(&targets, (old, "new"), new);
            assert!(!is_within);
            assert!(said.contains("not enough samples"), "{said}");
        }
        Ok(())
    }

    #[test]
    fn a_stretch_for_the_ratio_is_said_and_not_red() -> Result<()> {
        let row = "[code.first_scan]\nstretch_ratio = 0.8";
        let targets = parse_targets(&TARGETS.replace("[code.first_scan]", row))?;
        let old = searched("a", 50.0, 10.0)?;
        let judged = |scan| Result::Ok(judge(&targets, (&old, "new"), &searched("b", 50.0, scan)?));
        let (said, is_within) = judged(9.0)?;
        assert!(
            is_within && said.contains("stretch_ratio 0.8 missed"),
            "{said}"
        );
        assert!(!judged(8.0)?.0.contains("stretch_ratio"));
        Ok(())
    }

    #[test]
    fn a_record_that_decides_nothing_has_an_exit_code_of_its_own() -> Result<()> {
        let good = searched("a", 50.0, 10.0)?;
        assert_eq!(why_it_decides_nothing(&good), [""; 0]);
        let spoil: [fn(&mut Record); 4] = [
            |r| r.in_use = true,
            |r| r.failed = 1,
            |r| r.trial = true,
            |r| r.disturbed = true,
        ];
        for spoil in spoil {
            let mut record = good.clone();
            spoil(&mut record);
            let why = why_it_decides_nothing(&record);
            assert_eq!(why.len(), 1, "{why:?}");
            assert_eq!(exit_code(why.is_empty(), true), 2, "{why:?}");
            assert_eq!(exit_code(why.is_empty(), false), 2, "{why:?}");
        }
        assert_eq!((exit_code(true, true), exit_code(true, false)), (0, 1));
        Ok(())
    }

    #[test]
    fn records_taken_under_other_conditions_are_not_compared() -> Result<()> {
        let text = record("a", &[("search_e", "new", "ms", 1.0)]);
        let one = parse_record(&text)?;
        assert_eq!(differences(&one, &one), [""; 0]);
        for (from, to, name) in [
            ("\"tree\":\"T\"", "\"tree\":\"U\"", "tree"),
            ("\"burst\":9", "\"burst\":8", "burst"),
            ("\"cache\":\"warm\"", "\"cache\":\"unknown\"", "cache"),
            ("\"power\":\"mains\"", "\"power\":\"battery\"", "power"),
            (
                "\"scenario\":\"code\"",
                "\"scenario\":\"linux\"",
                "scenario",
            ),
            ("{\"entries\":650}", "{\"entries\":720}", "entries"),
        ] {
            let other = text.replace(from, to);
            assert_ne!(other, text, "nothing replaced: {from}");
            let found = differences(&one, &parse_record(&other)?);
            assert!(
                found.len() == 1 && found[0].contains(name),
                "{name}: {found:?}"
            );
        }
        let near = parse_record(&text.replace("{\"entries\":650}", "{\"entries\":700}"))?;
        assert_eq!(differences(&one, &near), [""; 0]);
        Ok(())
    }

    #[test]
    fn a_record_and_its_line_in_the_index_go_together() {
        let names = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        let both = names(&["raw/a.json", "raw/b.json"]);
        assert_eq!(unmatched(&both, &both), [""; 0]);
        for (indexed, on_disk) in [(&both[..1], &both[..]), (&both[..], &both[..1])] {
            let found = unmatched(indexed, on_disk);
            assert!(
                found.len() == 1 && found[0].contains("raw/b.json"),
                "{found:?}"
            );
        }
        let twice = names(&["raw/a.json", "raw/a.json", "raw/b.json"]);
        assert_eq!(unmatched(&twice, &both).len(), 1, "a line given twice");
    }

    const PROTOTYPE_LINE: &str = "{\"kind\": \"prototype\", \"run\": \"p\", \"commit\": \"c\", \
        \"record\": \"raw/p.json\"}";
    const PROTOTYPE: &str = "{\"schema\": 1, \"run\": \"p\", \"commit\": \"c\", \"system\": \"linux\", \
        \"started\": \"2026-12-30T01:28:14+0000\", \"part\": \"fill\", \"metrics\": []}";

    #[test]
    fn a_record_of_the_prototype_needs_its_line_and_is_not_a_session() -> Result<()> {
        let there = ["raw/p.json".to_string()];
        assert_eq!(unmatched(&[], &there).len(), 1, "without its line");
        let line = parse_line(PROTOTYPE_LINE)?;
        assert_eq!(
            unmatched(std::slice::from_ref(&line.record), &there),
            [""; 0]
        );
        assert!(record_of(&line, PROTOTYPE)?.is_none());
        for field in ["run", "commit", "started", "system", "part"] {
            let without = PROTOTYPE.replace(&format!("\"{field}\""), "\"other\"");
            assert!(record_of(&line, &without).is_err(), "without {field}");
        }
        assert!(record_of(&line, "not JSON").is_err());
        let unknown = PROTOTYPE_LINE.replace("prototype", "draft");
        assert!(parse_line(&unknown).is_err(), "a kind nobody knows");
        Ok(())
    }

    /// `part` tells them apart: only the prototype's script measures in parts.
    #[test]
    fn a_session_is_not_excused_by_calling_it_a_prototype() -> Result<()> {
        let session = record("c", &[("search_e", "new", "ms", 1.0)]).replace("run-c", "p");
        let line = parse_line(PROTOTYPE_LINE)?;
        assert!(record_of(&line, &session).is_err());
        let plain = parse_line(&PROTOTYPE_LINE.replace("\"kind\": \"prototype\", ", ""))?;
        assert!(record_of(&plain, &session)?.is_some());
        assert!(record_of(&plain, PROTOTYPE).is_err(), "nor the other way");
        Ok(())
    }

    #[test]
    fn a_line_that_names_another_run_or_commit_is_an_error() -> Result<()> {
        let session = record("c", &[("search_e", "new", "ms", 1.0)]).replace("run-c", "p");
        for (key, value) in [("run", "p"), ("commit", "c")] {
            let from = format!("\"{key}\": \"{value}\"");
            let wrong = PROTOTYPE_LINE.replace(&from, &format!("\"{key}\": \"other\""));
            assert!(record_of(&parse_line(&wrong)?, PROTOTYPE).is_err(), "{key}");
            let wrong = wrong.replace("\"kind\": \"prototype\", ", "");
            assert!(record_of(&parse_line(&wrong)?, &session).is_err(), "{key}");
        }
        Ok(())
    }
}
