//! `cargo xtask bench-report` and `bench-compare`: read the records that
//! `tools/measure.ps1` writes and `bench/targets.toml`, write the table in
//! `bench/RESULTS.md`, and say whether a newer build is slower or larger than allowed.
//! What a record holds is said in `bench/common.py`, which writes it.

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
}

#[derive(Clone, Debug)]
struct Record {
    run: String,
    commit: String,
    scenario: String,
    system: String,
    in_use: bool,
    failed: usize,
    entries: BTreeMap<String, u64>,
    metrics: Vec<Metric>,
}

fn parse_targets(_text: &str) -> Result<Targets> {
    Ok(Targets::default())
}

fn parse_record(_text: &str) -> Result<Record> {
    Err("not built".into())
}

/// What `bench-compare` prints, and whether every ratio is within its limit.
fn judge(_targets: &Targets, _old: (&Record, &str), _new: &Record) -> (String, bool) {
    (String::new(), true)
}

/// The tables of `bench/RESULTS.md`, from the records in the order they were taken.
fn tables(_targets: &Targets, _records: &[Record]) -> String {
    String::new()
}

/// `page` with what is between its two marks replaced.
fn with_tables(page: &str, _tables: &str) -> Result<String> {
    Ok(page.to_string())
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
                serde_json::json!({"name": name, "subject": subject, "unit": unit, "n": 1,
                    "median": median, "min": median, "max": median, "samples": [median]})
            })
            .collect();
        serde_json::json!({"schema": 1, "run": format!("run-{commit}"), "commit": commit,
            "scenario": "code", "system": "windows", "in_use": false, "failed": [],
            "subjects": {"new": {"entries": 650}, "everything": {"entries": 1190, "entries_root": 102}},
            "metrics": metrics})
        .to_string()
    }

    fn searched(commit: &str, e: f64, scan: f64) -> Record {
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
        parse_record(&text).unwrap()
    }

    #[test]
    fn targets_are_read_by_scenario_and_metric() {
        let targets = parse_targets(TARGETS).unwrap();
        assert_eq!(targets.phase_start, "aaaaaaa");
        assert_eq!(targets.rows.len(), 2);
        let (e, of) = &targets.rows[&("code".into(), "search_e".into())];
        assert_eq!((e["must"], e["stretch_p99"], e["ratio"]), (10.0, 8.0, 1.2));
        assert_eq!(of.as_deref(), Some("everything"));
    }

    #[test]
    fn a_target_that_is_not_understood_is_an_error() {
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
    }

    #[test]
    fn the_targets_in_the_repository_are_understood() {
        let targets = parse_targets(include_str!("../../bench/targets.toml")).unwrap();
        let row = &targets.rows[&("whole-drive".into(), "search_e_by_size".into())];
        assert_eq!((row.0["must"], row.0["stretch"]), (25.0, 12.0));
    }

    #[test]
    fn a_record_of_another_schema_or_without_a_field_is_an_error() {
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
    }

    #[test]
    fn a_ratio_over_its_limit_is_red_and_one_at_it_is_not() {
        let targets = parse_targets(TARGETS).unwrap();
        let old = searched("a", 50.0, 10.0);
        let judged = |e, scan| judge(&targets, (&old, "new"), &searched("b", e, scan));
        assert!(judged(60.0, 11.0).1, "{}", judged(60.0, 11.0).0);
        assert!(!judged(60.1, 10.0).1);
        let (said, is_within) = judged(50.0, 11.2);
        assert!(!is_within);
        assert!(said.contains("OVER") && said.contains("1.12"), "{said}");
    }

    #[test]
    fn a_target_that_is_missed_is_said_and_is_not_red() {
        let targets = parse_targets(TARGETS).unwrap();
        let same = searched("a", 50.0, 10.0);
        let (said, is_within) = judge(&targets, (&same, "new"), &same);
        assert!(is_within);
        assert!(said.contains("must 10 missed"), "{said}");
        assert!(said.contains("3.85 times everything"), "{said}");
    }

    #[test]
    fn a_figure_with_a_limit_that_was_not_measured_is_red() {
        let targets = parse_targets(TARGETS).unwrap();
        let old = searched("a", 50.0, 10.0);
        let mut new = searched("b", 50.0, 10.0);
        new.metrics.retain(|metric| metric.name != "first_scan");
        let (said, is_within) = judge(&targets, (&old, "new"), &new);
        assert!(!is_within);
        assert!(said.contains("first_scan"), "{said}");
    }

    #[test]
    fn the_old_and_the_new_build_of_one_session_are_compared() {
        let targets = parse_targets(TARGETS).unwrap();
        let mut both = searched("b", 50.0, 10.0);
        for (name, median) in [("search_e", 40.0), ("first_scan", 10.0)] {
            let mut old = both.metrics[2].clone();
            (old.name, old.subject, old.median) = (name.into(), "old".into(), median);
            both.metrics.push(old);
        }
        let (said, is_within) = judge(&targets, (&both, "old"), &both);
        assert!(!is_within);
        assert!(said.contains("1.25"), "{said}");
    }

    #[test]
    fn the_table_has_the_reference_the_start_and_now() {
        let targets = parse_targets(TARGETS).unwrap();
        let mut in_use = searched("c", 99.0, 99.0);
        in_use.in_use = true;
        let mut broken = searched("d", 98.0, 98.0);
        broken.failed = 1;
        let records = [
            searched("0", 97.0, 97.0),
            searched("aaaaaaa", 61.0, 5.8),
            searched("b", 2.04, 5.5),
            in_use,
            broken,
        ];
        let said = tables(&targets, &records);
        for line in [
            "| search_e, ms | 13.0 (9.5) | 61.0 | 2.0 |",
            "| first_scan, s | – | 5.80 | 5.50 |",
            "| memory_after_scan, MiB | – | 1.0 | 1.0 |",
        ] {
            assert!(said.contains(line), "no line {line} in\n{said}");
        }
        assert!(said.contains("650") && said.contains("1190") && said.contains("102"));
        for other in ["99.0", "98.0", "97.0", "matches_e"] {
            assert!(!said.contains(other), "{other} in\n{said}");
        }
    }

    #[test]
    fn a_table_changed_by_hand_is_out_of_date() {
        let page = format!("before\n{BEGIN}\nold\n{END}\nafter\n");
        let current = with_tables(&page, "| 61.0 |\n").unwrap();
        assert_eq!(
            current,
            format!("before\n{BEGIN}\n| 61.0 |\n{END}\nafter\n")
        );
        assert_eq!(with_tables(&current, "| 61.0 |\n").unwrap(), current);
        let by_hand = current.replace("61.0", "16.0");
        assert_ne!(with_tables(&by_hand, "| 61.0 |\n").unwrap(), by_hand);
    }

    #[test]
    fn a_page_without_its_two_marks_is_an_error() {
        for page in [
            String::from("nothing"),
            format!("{BEGIN}\n"),
            format!("{END}\n{BEGIN}\n"),
            format!("{BEGIN}\n{BEGIN}\n{END}\n"),
        ] {
            assert!(with_tables(&page, "x\n").is_err(), "accepted: {page}");
        }
    }
}
