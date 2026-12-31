//! `cargo xtask bench-report` and `bench-compare`: read the records that
//! `tools/measure.ps1` writes and `bench/targets.toml`, write the table in
//! `bench/RESULTS.md`, and say whether a newer build is slower or larger than allowed.
//! What a record holds is said in `bench/common.py`, which writes it.
//!
//! Exit codes of `bench-compare`: 0 within the limits, and every must is met; 1 a limit or
//! the stop rule is passed, or a figure they need was not measured; 2 nothing is red and yet
//! the records do not decide: in use, disturbed, a trial, a failed section, changed scripts,
//! two taken under different conditions, a ratio from fewer than 6 samples a side, the stop
//! rule without Everything in the session, or a scenario without targets; 3 they could not
//! be read; 4 they decide and nothing is red, but a must is missed or has no figure. The
//! last line names those musts whatever the code is.
//! Of `bench-report`: 0 written or up to date, 1 out of date or a record without its line in
//! the index, 3 not readable.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::Result;

const BEGIN: &str = "<!-- bench-report: begin. Written by `cargo xtask bench-report`. -->";
const END: &str = "<!-- bench-report: end -->";
const SCHEMA: u64 = 1;

/// A ratio from fewer samples a side is not judged: the same build against itself gave
/// 0.75 and 1.32 from two.
const LEAST_SAMPLES: usize = 6;

/// The limits of one row of `bench/targets.toml`; the keys are explained there.
type Target = BTreeMap<String, f64>;

#[derive(Debug, Default, PartialEq)]
struct Row {
    target: Target,
    of: Option<String>,
    unit: Option<String>,
}

#[derive(Debug, Default, PartialEq)]
struct Targets {
    phase_start: String,
    /// By scenario and metric.
    rows: BTreeMap<(String, String), Row>,
}

/// What a comparison comes to.
struct Judgement {
    said: String,
    is_red: bool,
    /// Why it does not decide, though nothing may be red.
    undecided: Vec<String>,
    /// The rows with a must that is missed, and those with one that has no figure.
    missed: Vec<String>,
    unknown: Vec<String>,
}

/// What a figure is beside the targets of its row.
#[derive(Default)]
struct Against {
    said: Vec<String>,
    not_measured: usize,
    misses_must: bool,
    lacks_must: bool,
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
    /// Of the older build in the same session.
    old_commit: Option<String>,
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
    /// Changed scripts, which no commit has.
    dirty: bool,
    asked_everything: bool,
    /// What makes the two programs' figures not quite the same thing, in lines.
    fairness: Vec<String>,
}

const KEYS: [&str; 9] = [
    "must",
    "stretch",
    "must_p99",
    "stretch_p99",
    "ratio",
    "must_of",
    "stretch_of",
    "stretch_ratio",
    "stop",
];

const MUSTS: [&str; 3] = ["must", "must_p99", "must_of"];

/// Those of `tools/measure.ps1`, and the one of W40. A row of any other would never be read.
const SCENARIOS: [&str; 5] = [
    "code",
    "whole-drive",
    "linux",
    "linux-few-watches",
    "ten-million",
];

/// What a figure with a target can be in. A count is not among them: it may be nought or less.
const UNITS: [&str; 4] = ["ms", "s", "bytes", "bytes_per_entry"];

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
            let is_name = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
            if !SCENARIOS.contains(&scenario) || metric.is_empty() || !metric.chars().all(is_name) {
                return Err(wrong("no known scenario, or no name of a metric").into());
            }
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
            (Some(row), Some(text)) if key == "of" => row.of.replace(text.into()).is_none(),
            (Some(row), Some(text)) if key == "unit" && UNITS.contains(&text) => {
                row.unit.replace(text.into()).is_none()
            }
            // The rule is written for Everything over all it holds, and for nothing else.
            (Some(row), Some("everything")) if key == "stop_of" => {
                row.target.insert(key.into(), 0.0).is_none()
            }
            (Some(row), None) if KEYS.contains(&key) => {
                // Rust reads "nan" and "inf" too, and no figure is over them.
                let value = value
                    .parse()
                    .ok()
                    .filter(|v: &f64| v.is_finite() && *v > 0.0);
                let value = value.ok_or(wrong("not a number over nought"))?;
                row.target.insert(key.into(), value).is_none()
            }
            _ => return Err(wrong("not understood").into()),
        };
        if !is_new {
            return Err(wrong("a key given twice").into());
        }
    }
    let is_whole = |row: &Row| {
        let has = |key: &str| row.target.contains_key(key);
        let compares = has("must_of") || has("stretch_of");
        (row.of.is_some() || !compares)
            && has("stop") == has("stop_of")
            && (row.unit.is_some() || !MUSTS.iter().any(|must| has(must)))
    };
    if targets.phase_start.is_empty() || !targets.rows.values().all(is_whole) {
        let what = "no phase_start, or a must without its unit, a must_of without of, half a stop";
        return Err(format!("targets: {what}").into());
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
    let mut metrics: Vec<Metric> = Vec::new();
    for metric in record["metrics"].as_array().ok_or("no `metrics`")? {
        let unit = word(metric, "unit")?;
        if !["ms", "s", "bytes", "count", "bytes_per_entry"].contains(&unit.as_str()) {
            return Err(format!("a metric in the unit {unit}").into());
        }
        let (name, subject) = (word(metric, "name")?, word(metric, "subject")?);
        if metrics
            .iter()
            .any(|m| m.name == name && m.subject == subject)
        {
            return Err(format!("{name} of {subject} is there twice").into());
        }
        metrics.push(Metric {
            name,
            subject,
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
    // The image is there on Linux only.
    for key in ["machine", "scripts_commit", "elevated", "image", "bursts"] {
        conditions.push((key, record[key].to_string()));
    }
    let texts = |key: &str| {
        let texts = record[key].as_array().into_iter().flatten();
        texts.filter_map(Value::as_str).map(String::from)
    };
    Ok(Record {
        run: word(&record, "run")?,
        commit: word(&record, "commit")?,
        old_commit: word(&record["subjects"]["old"], "commit").ok(),
        scenario: word(&record, "scenario")?,
        system: word(&record, "system")?,
        in_use: marked("in_use")?,
        disturbed: marked("disturbed")?,
        trial: marked("trial")?,
        failed: record["failed"].as_array().ok_or("no `failed`")?.len(),
        conditions,
        entries,
        metrics,
        dirty: marked("dirty")?,
        asked_everything: texts("arguments").any(|argument| argument == "--everything"),
        fairness: texts("fairness").collect(),
    })
}

impl Record {
    fn find(&self, name: &str, subject: &str) -> Option<&Metric> {
        let is_it = |metric: &&Metric| metric.name == name && metric.subject == subject;
        self.metrics.iter().find(is_it)
    }

    /// A figure of nought or of no sample is a clock or a counter that did not work.
    fn measured(&self, name: &str, subject: &str) -> Option<&Metric> {
        let found = self.find(name, subject);
        found.filter(|m| m.n > 0 && (m.median > 0.0 || m.unit == "count"))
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
        (record.dirty, "the scripts were changed and not committed"),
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

/// `fits`: the records may decide at all.
fn exit_code(fits: bool, judged: &Judgement) -> u8 {
    match (fits, judged.is_red) {
        (true, true) => 1,
        (true, false) if !judged.undecided.is_empty() => 2,
        (true, false) if judged.missed.is_empty() && judged.unknown.is_empty() => 0,
        (true, false) => 4,
        (false, _) => 2,
    }
}

/// The verdict in words, from the exit code, so that the two cannot differ.
fn verdict_word(fits: bool, judged: &Judgement) -> &'static str {
    match exit_code(fits, judged) {
        0 => "WITHIN THE LIMITS",
        1 => "RED",
        4 if judged.missed.is_empty() => "MUST NOT MEASURED",
        4 => "MUST MISSED",
        _ if fits => "NOT DECIDED",
        _ => "DECIDES NOTHING",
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

/// What `bench-compare` prints and decides. The old figures are those of one subject of the
/// first record, the new ones those of the build `new`. A target that is missed or was not
/// measured is said. Red is a ratio over its limit, the stop rule against Everything, and a
/// figure that one of the two needs and does not have.
fn judge(targets: &Targets, old: (&Record, &str), new: &Record) -> Judgement {
    let (mut said, mut is_red, mut not_measured) = (String::new(), false, 0);
    let (mut few, mut stops) = (Vec::new(), String::new());
    let (mut missed, mut unknown) = (Vec::new(), Vec::new());
    let rows = |name: &str| targets.rows.get(&(new.scenario.clone(), name.to_string()));
    for metric in new.metrics.iter().filter(|m| m.subject == "new") {
        if new.measured(&metric.name, "new").is_none() {
            continue; // Said below, if a target names it.
        }
        let row = rows(&metric.name);
        let before = old.0.measured(&metric.name, old.1);
        let before = before.filter(|before| before.unit == metric.unit);
        let ratio = before.as_ref().map(|before| metric.median / before.median);
        let mut notes = Vec::new();
        if let Some((before, ratio)) = before.as_ref().zip(ratio)
            && metric.unit != "count"
        {
            notes.push(format!("{ratio:.2} times {}", shown(before)));
        }
        if let Some(limit) = row.and_then(|row| row.target.get("ratio")) {
            notes.push(match before.as_ref().zip(ratio) {
                None => {
                    is_red = true;
                    "RED: not measured in the old record".into()
                }
                Some((before, _)) if before.n.min(metric.n) < LEAST_SAMPLES => {
                    few.push(metric.name.as_str());
                    let counts = format!("{} and {}", before.n, metric.n);
                    format!("too few samples, not judged: {counts}, not {LEAST_SAMPLES}")
                }
                Some((_, ratio)) if ratio <= *limit => format!("within {limit}"),
                Some(_) => {
                    is_red = true;
                    format!("RED: OVER {limit}")
                }
            });
        }
        if let Some(row) = row {
            let found = against(row, metric, new, ratio);
            notes.extend(found.said);
            not_measured += found.not_measured;
            missed.extend(found.misses_must.then(|| metric.name.clone()));
            unknown.extend(found.lacks_must.then(|| metric.name.clone()));
        }
        if row.is_some() || !notes.is_empty() {
            let (name, notes) = (&metric.name, notes.join("; "));
            let _ = writeln!(said, "  {name:<36} {:>8}  {notes}", shown(metric));
        }
    }
    let mut not_asked = 0;
    for ((scenario, name), Row { target, .. }) in &targets.rows {
        if *scenario != new.scenario {
            continue;
        }
        let now = new.measured(name, "new");
        if now.is_none() {
            let has_must = MUSTS.iter().any(|must| target.contains_key(*must));
            unknown.extend(has_must.then(|| name.clone()));
            let needed = target.contains_key("ratio");
            is_red |= needed;
            not_measured += 1;
            let what = if needed { "RED: " } else { "" };
            let _ = writeln!(said, "  {name:<36} {:>8}  {what}not measured", "–");
        }
        let Some(stop) = target.get("stop") else {
            continue;
        };
        let theirs = new.measured(name, "everything");
        let theirs = theirs.filter(|theirs| now.is_none_or(|now| now.unit == theirs.unit));
        let verdict = match (now, theirs) {
            _ if !new.asked_everything => {
                not_asked += 1;
                "Everything was not asked".into()
            }
            (Some(now), Some(theirs)) => {
                let (share, theirs) = (now.median / theirs.median, shown(theirs));
                let is_over = share > *stop;
                is_red |= is_over;
                let word = if is_over { "RED: OVER" } else { "within" };
                let now = shown(now);
                format!(
                    "{now} is {share:.2} times {theirs}, {word} {stop}{}",
                    matches(new, name)
                )
            }
            _ => {
                is_red = true;
                "RED: not measured, and Everything was asked".into()
            }
        };
        let _ = writeln!(stops, "  {name:<36} {verdict}");
    }
    let were = if not_measured == 1 { " was" } else { "s were" };
    let _ = writeln!(said, "  {not_measured} target{were} not measured");
    if !stops.is_empty() {
        let _ = write!(
            said,
            "THE STOP RULE, against Everything over all it holds:\n{stops}"
        );
        for line in &new.fairness {
            let _ = writeln!(said, "  fairness: {line}");
        }
    }
    let mut undecided = Vec::new();
    if !few.is_empty() {
        undecided.push(format!("too few samples for {}", few.join(", ")));
    }
    if not_asked > 0 {
        undecided.push("Everything was not asked, so the stop rule is not decided".into());
    }
    if !targets.rows.keys().any(|(s, _)| *s == new.scenario) {
        undecided.push(format!("no targets for the scenario {}", new.scenario));
    }
    missed.sort();
    unknown.sort();
    Judgement {
        said,
        is_red,
        undecided,
        missed,
        unknown,
    }
}

/// How many matches the two programs have for a question, if the record says so.
fn matches(record: &Record, question: &str) -> String {
    let search = question.trim_start_matches("search_");
    let name = format!("matches_{}", search.trim_end_matches("_by_size"));
    let count = |subject| record.find(&name, subject).map(|m| m.median);
    match (count("new"), count("everything")) {
        (Some(ours), Some(theirs)) => format!(" ({ours} matches, Everything {theirs})"),
        _ => String::new(),
    }
}

/// The targets of its row that a figure misses or that were not measured.
fn against(row: &Row, metric: &Metric, record: &Record, ratio: Option<f64>) -> Against {
    let target = &row.target;
    // A limit says nothing of a figure in another unit, so then nothing was measured.
    let other_unit = row.unit.as_ref().filter(|unit| **unit != metric.unit);
    let units = other_unit.map(|unit| format!(" is in {unit} and the figure in {}:", metric.unit));
    let units = units.unwrap_or_default();
    let in_unit = |name: &str, subject| {
        let other = record.measured(name, subject);
        other.filter(|m| m.unit == metric.unit)
    };
    // Everything has two figures, over all it holds and in the root. The harder one counts.
    let (others, wanted) = match row.of.as_deref() {
        Some("everything") => (
            ["everything", "everything_root"]
                .iter()
                .filter_map(|subject| Some((*subject, in_unit(&metric.name, subject)?)))
                .collect(),
            2,
        ),
        Some(of) => (
            Vec::from_iter(in_unit(of, "new").map(|other| (of, other))),
            1,
        ),
        None => (Vec::new(), 0),
    };
    let shares = others.iter().map(|(_, other)| metric.median / other.median);
    let said = shares
        .clone()
        .zip(&others)
        .map(|(share, (name, _))| format!("{share:.2} times {name}"))
        .collect();
    let mut found = Against {
        said,
        ..Against::default()
    };
    // With one of the two missing the other can show a miss, and cannot show that it is met.
    let is_whole = others.len() == wanted;
    let over = |share: &f64| target.get("must_of").is_some_and(|must| share > must);
    let share = shares.reduce(f64::max).filter(|s| is_whole || over(s));
    for (ending, figure) in [
        ("", Some(metric.median)),
        // The slowest 1% is never under the median.
        ("_p99", metric.p99.filter(|p99| *p99 >= metric.median)),
        ("_of", share),
        ("_ratio", ratio),
    ] {
        for word in ["must", "stretch"] {
            let key = format!("{word}{ending}");
            let Some(wanted) = target.get(&key) else {
                continue;
            };
            let Some(figure) = figure.filter(|_| other_unit.is_none()) else {
                found
                    .said
                    .push(format!("{key} {wanted}{units} not measured"));
                found.not_measured += 1;
                found.lacks_must |= word == "must";
                break;
            };
            if figure > *wanted {
                found.misses_must |= word == "must";
                found.said.push(match ending {
                    "_p99" => format!("{key} {wanted} missed: {figure:.2}"),
                    _ => format!("{key} {wanted} missed"),
                });
                break; // A must that is missed says enough.
            }
        }
    }
    found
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
        // Best from the session of "Now", where it was the old build.
        let news = records.iter().map(|r| (*r, "new", Some(&r.commit)));
        let start = std::iter::once((*now, "old", now.old_commit.as_ref()))
            .chain(news)
            .find(|(_, _, commit)| *commit == Some(&targets.phase_start))
            .map(|(record, subject, _)| (record, subject));
        let reference = now.asked_everything.then_some(now);
        let held = |record: &Record, subject: &str| match record.entries.get(subject) {
            Some(count) => format!("{count} entries"),
            None => "entries not known".into(),
        };
        let _ = writeln!(said, "\n### {scenario}, {system}\n");
        // From the same record as "Now": two sessions are not one comparison.
        if let Some(r) = reference {
            let (all, root) = (held(r, "everything"), held(r, "everything_root"));
            let _ = writeln!(said, "- Everything: `{}`, {all}, {root} in the root", r.run);
        } else {
            said += "- Everything: not asked in the session of \"Now\"\n";
        }
        if let Some((r, subject)) = start {
            let held = held(r, subject);
            let _ = writeln!(
                said,
                "- Phase's start: `{}`, build {subject}, {held}",
                r.run
            );
        }
        let _ = writeln!(said, "- Now: `{}`, {}\n", now.run, held(now, "new"));
        let head = match start {
            Some((r, subject)) => format!("Phase's start: build {subject} of `{}`", r.run),
            None => format!("Phase's start: no record of {}", targets.phase_start),
        };
        let _ = writeln!(
            said,
            "| Median | Everything | {head} | Now |\n|---|---|---|---|"
        );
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
            let before = start.and_then(|(r, subject)| of(Some(&r), subject));
            let before = before.unwrap_or("no figure".into());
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
/// and `new`, of one. With `only_line` one line of JSON is all it prints. Returns the exit code.
pub(crate) fn compare(first: &str, second: Option<&str>, only_line: bool) -> Result<u8> {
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
    let mut why = why_it_decides_nothing(&new);
    if second.is_some() {
        why.extend(why_it_decides_nothing(&old));
        why.extend(differences(&old, &new));
    }
    let judged = judge(&targets, (&old, subject), &new);
    if only_line {
        println!("{}", as_json(&old, &new, &why, &judged));
    } else {
        println!("old: {}, build {subject}", old.run);
        println!("new: {}, build new\n{}", new.run, judged.said.trim_end());
        println!("{}", last_line(&why, &judged));
    }
    Ok(exit_code(why.is_empty(), &judged))
}

/// What `bench-compare` ends with. `why`: what keeps the records from deciding.
fn last_line(why: &[String], judged: &Judgement) -> String {
    let counted = |names: &[String], what: &str| {
        let musts = if names.len() == 1 { "must" } else { "musts" };
        let colon = if names.is_empty() { "" } else { ": " };
        format!("{} {musts} {what}{colon}{}", names.len(), names.join(", "))
    };
    let mut parts = vec![
        format!("bench-compare: {}", verdict_word(why.is_empty(), judged)),
        counted(&judged.missed, "missed"),
        counted(&judged.unknown, "not measured"),
    ];
    parts.extend(why.iter().chain(&judged.undecided).cloned());
    parts.join("; ")
}

/// The same for a program to read.
fn as_json(old: &Record, new: &Record, why: &[String], judged: &Judgement) -> Value {
    let fits = why.is_empty();
    serde_json::json!({"verdict": verdict_word(fits, judged), "exit": exit_code(fits, judged),
        "decides": fits && judged.undecided.is_empty(),
        "old": old.run, "new": new.run, "scenario": new.scenario,
        "musts_missed": judged.missed, "musts_not_measured": judged.unknown,
        "why": Vec::from_iter(why.iter().chain(&judged.undecided))})
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGETS: &str = "\
# a comment
phase_start = \"aaaaaaa\"
[code.search_e] # another
unit = \"ms\"
must = 10
stretch_p99 = 8
ratio = 1.2
of = \"everything\"
must_of = 1.0
[code.first_scan]
ratio = 1.1
";

    /// What was said, and that nothing was red.
    fn verdict(targets: &Targets, old: (&Record, &str), new: &Record) -> (String, bool) {
        let judged = judge(targets, old, new);
        (judged.said, !judged.is_red)
    }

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
            "scenario": "code", "system": "windows", "in_use": false, "disturbed": false, "dirty": false,
            "machine": {"memory": 16}, "scripts_commit": "s", "elevated": false, "image": "i",
            "bursts": 6, "arguments": ["--everything"], "fairness": ["asked first"],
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
        let row = &targets.rows[&("code".into(), "search_e".into())];
        let e = &row.target;
        assert_eq!((e["must"], e["stretch_p99"], e["ratio"]), (10.0, 8.0, 1.2));
        assert_eq!(row.of.as_deref(), Some("everything"));
        assert_eq!(row.unit.as_deref(), Some("ms"));
        Ok(())
    }

    #[test]
    fn a_target_that_is_not_understood_is_an_error() -> Result<()> {
        let good = "phase_start = \"a\"\n[code.x]\nunit = \"ms\"\n";
        assert!(parse_targets(&format!("{good}must = 1\n")).is_ok());
        for wrong in [
            "msut = 1",
            "Must = 1",
            "must_p9 = 1",
            "must = ten",
            "must = nan",
            "must = inf",
            "must = 0",
            "must = 1\nmust = 2",
            "must = 1\n[code.x]\nratio = 1",
            "must",
            "must_of = 1",
            "unit = \"s\"",
        ] {
            let text = format!("{good}{wrong}\n");
            assert!(parse_targets(&text).is_err(), "accepted: {wrong}");
        }
        for wrong in [
            "must = 1",
            "[x]",
            "[code.x]\nunit = \"count\"",
            "[code.x]\nunit = ms",
        ] {
            let text = format!("phase_start = \"a\"\n{wrong}\n");
            assert!(parse_targets(&text).is_err(), "accepted: {wrong}");
        }
        assert!(parse_targets("[code.x]\nratio = 1\n").is_err(), "no start");
        Ok(())
    }

    #[test]
    fn the_targets_in_the_repository_are_understood() -> Result<()> {
        let targets = parse_targets(include_str!("../../bench/targets.toml"))?;
        let row = &targets.rows[&("whole-drive".into(), "search_e_by_size".into())];
        assert_eq!((row.target["must"], row.target["stretch"]), (25.0, 12.0));
        // The three of K108, and what has no must (R10).
        for (scenario, name, must) in [
            ("code", "file_made_seen", Some(1000.0)),
            ("code", "file_removed_seen", Some(1000.0)),
            ("whole-drive", "search_cargo_toml", Some(10.0)),
            ("code", "start_from_saved_index", Some(1.0)),
            ("whole-drive", "start_from_saved_index", Some(1.0)),
            ("code", "all_rows", None),
            ("code", "eight_clients_search_e", None),
            ("linux", "memory_per_entry", None),
        ] {
            let row = &targets.rows[&(scenario.into(), name.into())];
            assert_eq!(row.target.get("must").copied(), must, "{scenario}.{name}");
        }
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
            ("\"median\":1.0,", "\"median\":NaN,"),
            ("\"median\":1.0,", "\"median\":\"1.0\","),
        ] {
            let bad = good.replace(from, to);
            assert_ne!(bad, good, "nothing replaced: {from}");
            assert!(parse_record(&bad).is_err(), "accepted: {bad}");
        }
        let twice = [
            ("search_e", "new", "ms", 1.0),
            ("search_e", "new", "ms", 99.0),
        ];
        assert!(
            parse_record(&record("a", &twice)).is_err(),
            "a figure twice"
        );
        Ok(())
    }

    #[test]
    fn a_ratio_over_its_limit_is_red_and_one_at_it_is_not() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let old = searched("a", 50.0, 10.0)?;
        let judged =
            |e, scan| Result::Ok(verdict(&targets, (&old, "new"), &searched("b", e, scan)?));
        let (said, is_within) = judged(60.0, 11.0)?;
        assert!(is_within, "{said}");
        assert!(!judged(60.1, 10.0)?.1);
        let (said, is_within) = judged(50.0, 11.2)?;
        assert!(!is_within);
        assert!(said.contains("OVER") && said.contains("1.12"), "{said}");
        Ok(())
    }

    #[test]
    fn a_must_that_is_missed_is_not_red_and_not_within_the_limits() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let same = searched("a", 50.0, 10.0)?;
        let judged = judge(&targets, (&same, "new"), &same);
        assert!(!judged.is_red);
        assert!(judged.said.contains("must 10 missed"), "{}", judged.said);
        assert!(
            judged.said.contains("3.85 times everything"),
            "{}",
            judged.said
        );
        let line = last_line(&[], &judged);
        assert!(!line.contains("WITHIN THE LIMITS"), "{line}");
        assert!(line.contains("; 1 must missed: search_e;"), "{line}");
        assert_ne!(exit_code(true, &judged), 0);
        Ok(())
    }

    /// One row with all three musts: 10 ms, 20 for the slowest 1%, no slower than Everything.
    fn three_musts() -> Result<Targets> {
        parse_targets(&TARGETS.replace("stretch_p99 = 8", "must_p99 = 20"))
    }

    #[test]
    fn only_musts_that_are_all_met_are_within_the_limits() -> Result<()> {
        let targets = three_musts()?;
        let good = searched("a", 9.5, 10.0)?; // As fast as Everything in the root: at the limit.
        let word = |record: &Record| {
            let judged = judge(&targets, (&good, "new"), record);
            let (word, line) = (verdict_word(true, &judged), last_line(&[], &judged));
            assert!(line.starts_with(&format!("bench-compare: {word}; ")));
            (
                word,
                exit_code(true, &judged),
                judged.missed,
                judged.unknown,
            )
        };
        let none = Vec::<String>::new;
        let e = || vec!["search_e".to_string()];
        assert_eq!(word(&good), ("WITHIN THE LIMITS", 0, none(), none()));
        type Spoil = fn(&mut Record);
        type Case = (&'static str, &'static str, fn(&mut Metric));
        let of = |record: &mut Record, subject: &str, change: fn(&mut Metric)| {
            let is_it = |m: &&mut Metric| m.name == "search_e" && m.subject == subject;
            record.metrics.iter_mut().filter(is_it).for_each(change);
        };
        let unknown: [Case; 6] = [
            ("no slowest 1%", "new", |m| m.p99 = None),
            ("a slowest 1% under the median", "new", |m| {
                m.p99 = Some(0.0)
            }),
            ("no Everything", "everything", |m| m.name = "other".into()),
            ("none in the root", "everything_root", |m| {
                m.name = "other".into()
            }),
            ("Everything of nought", "everything_root", |m| {
                m.median = 0.0
            }),
            ("Everything below nought", "everything", |m| m.median = -1.0),
        ];
        for (what, subject, change) in unknown {
            let mut record = good.clone();
            of(&mut record, subject, change);
            assert_eq!(
                word(&record),
                ("MUST NOT MEASURED", 4, none(), e()),
                "{what}"
            );
        }
        let missed: [Case; 3] = [
            ("the slowest 1%", "new", |m| m.p99 = Some(20.1)),
            ("Everything", "everything_root", |m| m.median = 9.4),
            ("over Everything", "everything", |m| m.median = 9.4),
        ];
        for (what, subject, change) in missed {
            let mut record = good.clone();
            of(&mut record, subject, change);
            assert_eq!(word(&record), ("MUST MISSED", 4, e(), none()), "{what}");
        }
        // One of the two figures of Everything is enough to miss it.
        let mut half = good.clone();
        of(&mut half, "everything_root", |m| m.name = "other".into());
        of(&mut half, "everything", |m| m.median = 9.0);
        assert_eq!(word(&half), ("MUST MISSED", 4, e(), none()));
        // The whole figure is not there: its ratio makes that red, and it is counted as well.
        let gone: [Spoil; 3] = [
            |r| {
                r.metrics
                    .retain(|m| m.subject != "new" || m.name != "search_e")
            },
            |r| r.metrics.iter_mut().for_each(|m| m.median = 0.0),
            |r| r.metrics.iter_mut().for_each(|m| m.n = 0),
        ];
        for spoil in gone {
            let mut record = good.clone();
            spoil(&mut record);
            assert_eq!(word(&record), ("RED", 1, none(), e()));
        }
        let mut counts = good.clone();
        let of_e = counts.metrics.iter_mut().filter(|m| m.name == "search_e");
        of_e.for_each(|m| (m.unit, m.median, m.p99) = ("count".into(), 0.0, Some(0.0)));
        assert_eq!(word(&counts).3, e(), "counts");
        let mut other = good.clone();
        other.scenario = "cod".into();
        assert_eq!(word(&other).1, 2, "a scenario that nobody knows");
        Ok(())
    }

    #[test]
    fn a_must_that_no_scenario_measures_is_never_met() -> Result<()> {
        let text = format!("{TARGETS}[code.start_from_saved_index]\nunit = \"s\"\nmust = 1\n");
        let good = searched("a", 9.5, 10.0)?;
        let judged = judge(&parse_targets(&text)?, (&good, "new"), &good);
        assert_eq!(
            last_line(&[], &judged),
            "bench-compare: MUST NOT MEASURED; 0 musts missed; \
             1 must not measured: start_from_saved_index"
        );
        assert_eq!(exit_code(true, &judged), 4);
        Ok(())
    }

    /// 5 s is over a must of 1000 ms, and 5 is not over 1000.
    #[test]
    fn a_must_is_not_met_by_a_figure_in_another_unit() -> Result<()> {
        let targets = parse_targets(include_str!("../../bench/targets.toml"))?;
        let in_seconds = [
            ("file_made_seen", "new", "s", 5.0),
            ("search_e", "new", "s", 5.0),
            ("search_e", "everything", "ms", 13.0),
            ("search_e", "everything_root", "ms", 9.5),
        ];
        let record = parse_record(&record("a", &in_seconds))?;
        let judged = judge(&targets, (&record, "new"), &record);
        for name in ["file_made_seen", "search_e"] {
            let (missed, unknown) = (&judged.missed, &judged.unknown);
            assert!(!missed.iter().any(|m| m == name), "{name}: {missed:?}");
            assert!(unknown.iter().any(|m| m == name), "{name}: {unknown:?}");
        }
        let units = "must 1000 is in ms and the figure in s: not measured";
        assert!(judged.said.contains(units), "{}", judged.said);
        Ok(())
    }

    /// Judges a record of the scenario `code` by the targets of the repository.
    fn judged_by_ours(metrics: &[(&str, &str, &str, f64)]) -> Result<Judgement> {
        let targets = parse_targets(include_str!("../../bench/targets.toml"))?;
        let record = parse_record(&record("a", metrics))?;
        Ok(judge(&targets, (&record, "old"), &record))
    }

    #[test]
    fn a_must_against_a_figure_in_another_unit_is_not_met() -> Result<()> {
        for (name, unit, of, of_unit) in [
            ("recovery", "s", "first_scan", "ms"),
            (
                "memory_after_2m_changes",
                "bytes",
                "memory_after_1m_changes",
                "count",
            ),
            (
                "peak_resident_all_rows",
                "bytes",
                "resident_after_scan",
                "bytes_per_entry",
            ),
        ] {
            let judged =
                judged_by_ours(&[(name, "new", unit, 50.0), (of, "new", of_unit, 3687.0)])?;
            let unknown = &judged.unknown;
            assert!(unknown.iter().any(|m| m == name), "{name}: {unknown:?}");
        }
        Ok(())
    }

    #[test]
    fn a_count_meets_no_must() -> Result<()> {
        for count in [0.0, -5.0, 0.5] {
            let judged = judged_by_ours(&[
                ("start_from_saved_index", "new", "count", count),
                ("memory_after_2m_changes", "new", "count", count),
                ("memory_after_1m_changes", "new", "count", 7.0),
            ])?;
            for name in ["start_from_saved_index", "memory_after_2m_changes"] {
                let unknown = &judged.unknown;
                assert!(unknown.iter().any(|m| m == name), "{name}: {unknown:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn a_ratio_and_the_stop_rule_need_one_unit() -> Result<()> {
        let judged = judged_by_ours(&[
            ("first_scan", "new", "s", 50.0),
            ("first_scan", "old", "ms", 3687.0),
            ("search_rs", "new", "s", 5.0),
            ("search_rs", "everything", "ms", 13.0),
        ])?;
        for line in [
            "RED: not measured in the old record",
            "search_rs                            RED: not measured, and Everything was asked",
        ] {
            assert!(judged.said.contains(line), "no {line} in\n{}", judged.said);
        }
        Ok(())
    }

    /// A row of a scenario that nobody measures would take its must with it in silence.
    #[test]
    fn a_header_that_is_not_understood_is_an_error() {
        let row = |header: &str| format!("phase_start = \"a\"\n{header}\nstretch = 1\n");
        assert!(parse_targets(&row("[whole-drive.x_1]")).is_ok());
        for header in [
            "[ code.x ]",
            "[Code.x]",
            "[cod.x]",
            "[whole_drive.x]",
            "[whole-drive .x]",
            "[\"whole-drive\".x]",
            "[[code.x]]",
            "[code. x]",
            "[code.\"x\"]",
            "[code.x.y]",
            "[code.]",
        ] {
            assert!(parse_targets(&row(header)).is_err(), "accepted: {header}");
        }
    }

    #[test]
    fn a_must_without_its_unit_is_an_error() {
        for must in ["must = 1", "must_p99 = 1", "of = \"y\"\nmust_of = 1"] {
            let text = format!("phase_start = \"a\"\n[code.x]\n{must}\n");
            assert!(parse_targets(&text).is_err(), "accepted: {must}");
        }
    }

    #[test]
    fn the_line_for_a_program_says_the_same() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let slow = searched("a", 50.0, 10.0)?;
        let judged = judge(&targets, (&slow, "new"), &slow);
        let why = ["in use".to_string()];
        for (why, verdict, exit) in [(&[][..], "MUST MISSED", 4), (&why, "DECIDES NOTHING", 2)] {
            let line = as_json(&slow, &slow, why, &judged).to_string();
            assert!(!line.contains('\n'));
            let read: Value = serde_json::from_str(&line)?;
            assert_eq!(
                (&read["verdict"], &read["exit"]),
                (&verdict.into(), &exit.into())
            );
            assert_eq!(read["musts_missed"], serde_json::json!(["search_e"]));
            assert_eq!(read["why"], serde_json::json!(why));
            assert_eq!(read["decides"], why.is_empty());
            let said = last_line(why, &judged);
            assert!(said.contains(verdict) && said.contains("; 1 must missed: search_e;"));
        }
        Ok(())
    }

    /// The records on which phase three was judged, `tracker/phase-3/gate-b.md`.
    #[test]
    fn the_last_line_names_the_musts_missed_at_gate_b_and_no_other() -> Result<()> {
        let targets = parse_targets(include_str!("../../bench/targets.toml"))?;
        let raw = bench_folder().join("results/raw");
        for (run, missed, not_measured) in [
            (
                "2026-12-30-1904-b02d64e-code-windows",
                "; 4 musts missed: burst_made_asked_after, burst_made_asked_throughout, \
                 memory_per_entry, peak_resident_all_rows;",
                "; 3 musts not measured: memory_after_2m_changes, \
                 memory_per_entry_after_500k_changes, start_from_saved_index;",
            ),
            (
                "2026-12-30-1935-b02d64e-whole-drive-windows",
                "; 1 must missed: memory_per_entry;",
                "; 1 must not measured: start_from_saved_index;",
            ),
            (
                "2026-12-30-2003-b02d64e-linux-linux",
                "; 0 musts missed;",
                "; 0 musts not measured;",
            ),
        ] {
            let record = read_record(&raw.join(format!("{run}.json")))?;
            let judged = judge(&targets, (&record, "old"), &record);
            let line = last_line(&why_it_decides_nothing(&record), &judged);
            let line = line + ";"; // The second list is last where the record decides.
            assert!(line.contains(missed), "{run}: {line}");
            assert!(line.contains(not_measured), "{run}: {line}");
        }
        Ok(())
    }

    #[test]
    fn a_figure_with_a_limit_that_was_not_measured_is_red() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let old = searched("a", 50.0, 10.0)?;
        let mut new = searched("b", 50.0, 10.0)?;
        new.metrics.retain(|metric| metric.name != "first_scan");
        let (said, is_within) = verdict(&targets, (&old, "new"), &new);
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
        let (said, is_within) = verdict(&targets, (&both, "old"), &both);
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

    /// A mark compares the start of the phase, as the old build, with the head.
    #[test]
    fn the_start_of_the_phase_is_the_old_build_of_the_last_session() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let with_old = |commit: &str, old: &str, scan: f64| {
            let mut record = searched(commit, 2.0, 5.5)?;
            let mut before = record.metrics[3].clone();
            (before.subject, before.median) = ("old".into(), scan);
            record.metrics.push(before);
            record.old_commit = Some(old.into());
            Result::Ok(record)
        };
        let its_own = searched("aaaaaaa", 61.0, 5.8)?;
        let first = with_old("b", "aaaaaaa", 7.0)?;
        let last = with_old("c", "aaaaaaa", 6.0)?;
        let other = with_old("d", "0", 9.0)?;
        for (records, line) in [
            (
                vec![its_own.clone(), first.clone(), last],
                "| – | 6.00 | 5.50 |",
            ),
            (
                vec![its_own, first.clone(), other.clone()],
                "| – | 5.80 | 5.50 |",
            ),
            (vec![first, other.clone()], "| – | no figure | 5.50 |"),
            (vec![other], "| – | no figure | 5.50 |"),
        ] {
            let said = tables(&targets, &records);
            assert!(said.contains(&format!("| first_scan, s {line}")), "{said}");
        }
        Ok(())
    }

    #[test]
    fn everything_and_now_are_of_one_session() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let mut later = searched("b", 2.04, 5.5)?;
        later.asked_everything = false;
        later.metrics.retain(|m| m.subject == "new");
        let said = tables(&targets, &[searched("a", 61.0, 5.8)?, later]);
        assert!(
            said.contains("| search_e, ms | – | no figure | 2.04 |"),
            "{said}"
        );
        assert!(said.contains("Everything: not asked"), "{said}");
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
            let later = ["k_changes", "m_changes", "saved_index", "eight_clients"];
            let is_later = name == "all_rows" || later.iter().any(|part| name.contains(part));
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
        let (said, is_within) = verdict(&targets, (&record, "old"), &record);
        assert!(is_within, "{said}");
        Ok(())
    }

    #[test]
    fn a_slowest_1_percent_is_judged_or_said_to_be_missing() -> Result<()> {
        let targets = parse_targets(&TARGETS.replace("stretch_p99 = 8", "must_p99 = 20"))?;
        let said = |record: &Record| verdict(&targets, (record, "new"), record).0;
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
        let (said, is_within) = verdict(&targets, (&alone, "new"), &alone);
        assert!(is_within, "{said}");
        assert!(said.contains("must_of 1 not measured"), "{said}");
        Ok(())
    }

    #[test]
    fn everything_is_judged_by_the_harder_of_its_two_figures() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        // Faster than Everything over all it holds, 13, and slower than in the root, 9.5.
        let record = searched("a", 9.8, 10.0)?;
        let (said, _) = verdict(&targets, (&record, "new"), &record);
        assert!(said.contains("0.75 times everything"), "{said}");
        assert!(said.contains("1.03 times everything_root"), "{said}");
        assert!(said.contains("must_of 1 missed"), "{said}");
        Ok(())
    }

    #[test]
    fn a_ratio_from_fewer_than_6_samples_a_side_is_not_judged() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let whole = searched("a", 50.0, 10.0)?;
        let with = |n: usize, e: f64| {
            let mut record = searched("a", e, 10.0)?;
            let of_e = record.metrics.iter_mut().filter(|m| m.name == "search_e");
            of_e.for_each(|m| m.n = n);
            Result::Ok(record)
        };
        for (old, new) in [(&whole, &with(5, 99.0)?), (&with(5, 1.0)?, &whole)] {
            let judged = judge(&targets, (old, "new"), new);
            assert!(!judged.is_red, "{}", judged.said);
            assert!(judged.said.contains("too few samples, not judged"));
            assert_eq!(judged.undecided, ["too few samples for search_e"]);
            assert_eq!(exit_code(true, &judged), 2);
        }
        let judged = judge(&targets, (&whole, "new"), &with(6, 99.0)?);
        assert!(judged.is_red && judged.undecided.is_empty());
        // Something else that is red is red all the same.
        let mut slow = with(5, 50.0)?;
        let of_scan = slow.metrics.iter_mut().filter(|m| m.name == "first_scan");
        of_scan.for_each(|m| m.median = 99.0);
        assert_eq!(exit_code(true, &judge(&targets, (&whole, "new"), &slow)), 1);
        Ok(())
    }

    #[test]
    fn a_stretch_for_the_ratio_is_said_and_not_red() -> Result<()> {
        let row = "[code.first_scan]\nstretch_ratio = 0.8";
        let targets = parse_targets(&TARGETS.replace("[code.first_scan]", row))?;
        let old = searched("a", 50.0, 10.0)?;
        let judged = |scan| {
            Result::Ok(verdict(
                &targets,
                (&old, "new"),
                &searched("b", 50.0, scan)?,
            ))
        };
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
        let spoil: [fn(&mut Record); 5] = [
            |r| r.in_use = true,
            |r| r.failed = 1,
            |r| r.trial = true,
            |r| r.disturbed = true,
            |r| r.dirty = true,
        ];
        let judged = |is_red| Judgement {
            said: String::new(),
            is_red,
            undecided: Vec::new(),
            missed: Vec::new(),
            unknown: Vec::new(),
        };
        for spoil in spoil {
            let mut record = good.clone();
            spoil(&mut record);
            let why = why_it_decides_nothing(&record);
            assert_eq!(why.len(), 1, "{why:?}");
            assert_eq!(exit_code(why.is_empty(), &judged(false)), 2, "{why:?}");
            assert_eq!(exit_code(why.is_empty(), &judged(true)), 2, "{why:?}");
        }
        assert_eq!(
            (
                exit_code(true, &judged(false)),
                exit_code(true, &judged(true))
            ),
            (0, 1)
        );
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
            ("{\"memory\":16}", "{\"memory\":32}", "machine"),
            (
                "\"scripts_commit\":\"s\"",
                "\"scripts_commit\":\"t\"",
                "scripts_commit",
            ),
            ("\"elevated\":false", "\"elevated\":true", "elevated"),
            ("\"image\":\"i\"", "\"image\":\"j\"", "image"),
            ("\"bursts\":6", "\"bursts\":2", "bursts"),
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

    fn with_stop() -> Result<Targets> {
        let row = "[code.search_e]\nstop_of = \"everything\"\nstop = 1.5";
        parse_targets(&TARGETS.replace("[code.search_e]", row))
    }

    #[test]
    fn the_stop_rule_is_red_over_one_and_a_half_times_everything() -> Result<()> {
        let targets = with_stop()?;
        // Everything takes 13 over all it holds, which is what the rule names, and 9.5 in the root.
        for (e, is_red) in [(19.5, false), (19.6, true), (39.0, true)] {
            let record = searched("a", e, 10.0)?;
            let judged = judge(&targets, (&record, "new"), &record);
            assert_eq!(judged.is_red, is_red, "{}", judged.said);
            assert_eq!(judged.said.contains("RED: OVER 1.5"), is_red);
            assert!(judged.said.contains("fairness: asked first"));
            // Not red, it still misses its must of 10.
            assert_eq!(exit_code(true, &judged), if is_red { 1 } else { 4 });
        }
        Ok(())
    }

    #[test]
    fn a_figure_missing_where_everything_was_asked_is_red() -> Result<()> {
        let targets = with_stop()?;
        for subject in ["everything", "new"] {
            let whole = searched("a", 10.0, 10.0)?;
            let mut record = whole.clone();
            let is_it = |m: &Metric| m.name == "search_e" && m.subject == subject;
            record.metrics.retain(|m| !is_it(m));
            let judged = judge(&targets, (&whole, "new"), &record);
            let line = "RED: not measured, and Everything was asked";
            assert!(
                judged.is_red && judged.said.contains(line),
                "{}",
                judged.said
            );
            assert_eq!(exit_code(true, &judged), 1);
        }
        Ok(())
    }

    #[test]
    fn without_everything_the_stop_rule_is_not_decided() -> Result<()> {
        let targets = with_stop()?;
        let mut record = searched("a", 10.0, 10.0)?;
        record.asked_everything = false;
        record.metrics.retain(|m| m.subject == "new");
        let judged = judge(&targets, (&record, "new"), &record);
        assert!(!judged.is_red, "{}", judged.said);
        assert!(judged.said.contains("Everything was not asked"));
        assert_eq!(judged.undecided.len(), 1);
        assert_eq!(exit_code(true, &judged), 2);
        Ok(())
    }

    #[test]
    fn a_stop_has_both_halves_and_names_everything() {
        for wrong in [
            "stop = 1.5",
            "stop_of = \"everything\"",
            "stop = 1\nstop_of = \"new\"",
        ] {
            let text = format!("phase_start = \"a\"\n[code.x]\n{wrong}\n");
            assert!(parse_targets(&text).is_err(), "accepted: {wrong}");
        }
    }

    /// Every question of the session, `bench/common.py`, on both trees.
    #[test]
    fn every_question_asked_of_both_has_the_stop_rule() -> Result<()> {
        let targets = parse_targets(include_str!("../../bench/targets.toml"))?;
        let record = parse_record(include_str!("../tests/records/small-tree.json"))?;
        let ours = record.metrics.iter().filter(|m| m.subject == "new");
        let questions: Vec<_> = ours.filter(|m| m.name.starts_with("search_")).collect();
        assert_eq!(questions.len(), 13);
        for question in questions {
            for scenario in ["code", "whole-drive"] {
                let row = targets.rows.get(&(scenario.into(), question.name.clone()));
                let stop = row.and_then(|row| row.target.get("stop"));
                assert_eq!(stop, Some(&1.5), "{scenario}.{}", question.name);
            }
        }
        Ok(())
    }

    #[test]
    fn a_figure_of_nought_was_not_measured() -> Result<()> {
        let targets = parse_targets(TARGETS)?;
        let good = searched("a", 10.0, 10.0)?;
        let nought = searched("b", 0.0, 10.0)?;
        for (old, new) in [(&good, &nought), (&nought, &good)] {
            let (said, is_within) = verdict(&targets, (old, "new"), new);
            assert!(!is_within && said.contains("not measured"), "{said}");
        }
        Ok(())
    }
}
