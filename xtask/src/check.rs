//! `cargo xtask check`: the single gate of `docs/engineering.md` section 2. Runs every
//! check as a program of its own, goes on after a red one, and says at the end which
//! were red. It judges exit codes only; what a check looks at is that check's business.

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use crate::Result;
use crate::index_dump::{FAULT_ALLOWED, SHADOW_ALLOWED};

/// The exit code of one run, or nothing if it did not start or did not end by itself.
type Exit = Option<i32>;

/// What the runs of a step must end with for the step to pass.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wanted {
    /// Every run finds nothing wrong: exit code 0.
    Clean,
    /// At least this many runs find the deliberate fault, which is this exit code, and the
    /// others find nothing. A run that ends with any other code is red.
    FaultFound { at_least: usize, exit: i32 },
}

/// One program to run.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Run {
    /// Cargo with these arguments.
    Cargo(&'static [&'static str]),
    /// The same, with a target folder of its own.
    CargoApart(&'static [&'static str]),
    Compare {
        with_fault: bool,
    },
    Churn {
        seed: u64,
        with_fault: bool,
        /// With the map and the blocks side by side.
        shadow: bool,
    },
    BenchRecords,
    /// One unit test, built with a fault that it must find.
    Rule(RuleFault),
}

/// A deliberate fault in a rule of `live.rs`, and the test that guards the rule.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RuleFault {
    /// Of the test; both packages have the feature.
    package: &'static str,
    feature: &'static str,
    test: &'static str,
}

/// Found on every system.
const RULE_FAULTS: [RuleFault; 6] = [
    RuleFault {
        package: "kojast-core",
        feature: "deliberate-fault-listing-wins-over-events",
        test: "live::tests::a_listing_loses_to_a_later_delete",
    },
    RuleFault {
        package: "kojast-core",
        feature: "deliberate-fault-new-folder-is-not-read",
        test: "live::tests::nothing_stays_or_arrives_below_a_refused_folder",
    },
    RuleFault {
        package: "kojast-core",
        feature: "deliberate-fault-void-listing-counts",
        test: "live::tests::a_listing_of_a_folder_that_was_replaced_is_void",
    },
    RuleFault {
        package: "kojast-core",
        feature: "deliberate-fault-touched-folder-is-not-listed",
        test: "live::tests::a_touched_folder_is_listed_again_by_itself",
    },
    RuleFault {
        package: "kojast-core",
        feature: "deliberate-fault-refusal-below-stands",
        test: "live::tests::what_was_refused_below_a_touched_folder_is_asked_again",
    },
    RuleFault {
        package: "kojast-core",
        feature: "deliberate-fault-passing-error-is-a-refusal",
        test: "live::tests::an_error_that_passes_keeps_what_is_below",
    },
];

/// Found where each folder has a watch of its own. The feed of Windows watches the whole
/// root at once, so there these faults change nothing.
const RULE_FAULTS_ON_LINUX: [RuleFault; 2] = [
    RuleFault {
        package: "kojast",
        feature: "deliberate-fault-watches-after-listing",
        test: "engine::tests::a_file_made_between_a_listing_and_its_use_is_found",
    },
    RuleFault {
        package: "kojast",
        feature: "deliberate-fault-every-folder-is-the-same",
        test: "feed::system::tests::a_folder_replaced_before_its_event_is_another",
    },
];

/// One line of the summary.
struct Step {
    name: &'static str,
    wanted: Wanted,
    runs: Vec<Run>,
}

const FORMAT: &[&str] = &[
    "fmt",
    "-p",
    "kojast",
    "-p",
    "kojast-core",
    "-p",
    "xtask",
    "--check",
];
#[rustfmt::skip]
const LINTS: &[&str] = &[
    "clippy", "--locked", "-p", "kojast", "-p", "kojast-core", "-p", "xtask", "--all-targets", "--",
    "-D", "warnings",
];
/// The same for what only shadow mode has.
#[rustfmt::skip]
const SHADOW_LINTS: &[&str] = &[
    "clippy", "--locked", "-p", "kojast", "-p", "kojast-core", "--features",
    "kojast/shadow-mode", "--all-targets", "--", "-D", "warnings",
];
#[rustfmt::skip]
const TESTS: &[&str] = &[
    "test", "--locked", "--no-fail-fast", "-p", "kojast", "-p", "kojast-core", "-p", "xtask",
];

/// The gate, in order. The quick one is without the faulted steps and with fewer seeds.
fn steps(quick: bool) -> Vec<Step> {
    let churn = |with_fault, shadow, seeds: u64| {
        let run = |seed| Run::Churn {
            seed,
            with_fault,
            shadow,
        };
        (1..=seeds).map(run).collect()
    };
    let step = |name, wanted, runs| Step { name, wanted, runs };
    let fault_found = |at_least| Wanted::FaultFound { at_least, exit: 1 };
    let difference_found = |at_least| Wanted::FaultFound { at_least, exit: 4 };
    let compare = |with_fault| vec![Run::Compare { with_fault }];

    let mut steps = vec![
        step("format", Wanted::Clean, vec![Run::Cargo(FORMAT)]),
        step(
            "lints",
            Wanted::Clean,
            vec![Run::Cargo(LINTS), Run::Cargo(SHADOW_LINTS)],
        ),
        step("tests", Wanted::Clean, vec![Run::CargoApart(TESTS)]),
        step("compare", Wanted::Clean, compare(false)),
    ];
    if !quick {
        steps.push(step("compare, faulted", fault_found(1), compare(true)));
    }
    let seeds = if quick { 1 } else { 10 };
    steps.push(step("churn", Wanted::Clean, churn(false, false, seeds)));
    if !quick {
        // Five, not more: which events the fault ignores depends on how the scan and the
        // changes fall together, so a seed can miss it. On Windows 33 of 40 faulted runs
        // were red; asking for 7 of 10 would fail about one honest gate in fourteen. A
        // churn that has stopped seeing the fault is red for none.
        let faulted = churn(true, false, seeds);
        steps.push(step("churn, faulted", fault_found(5), faulted));
    }
    let seeds = if quick { 3 } else { 10 };
    steps.push(step("shadow", Wanted::Clean, churn(false, true, seeds)));
    if !quick {
        // Every entry is compared, so no seed can miss it.
        steps.push(step(
            "shadow, faulted",
            difference_found(4),
            churn(true, true, 4),
        ));
        let mut rules = RULE_FAULTS.to_vec();
        if std::env::consts::OS == "linux" {
            rules.extend(RULE_FAULTS_ON_LINUX);
        }
        let rules: Vec<_> = rules.into_iter().map(Run::Rule).collect();
        steps.push(step("rules, faulted", fault_found(rules.len()), rules));
    }
    steps.push(step(
        "bench records",
        Wanted::Clean,
        vec![Run::BenchRecords],
    ));
    steps
}

/// Whether a step whose runs ended with `exits` passed.
fn passed(wanted: Wanted, exits: &[Exit]) -> bool {
    let ended_with = |code| exits.iter().filter(|exit| **exit == Some(code)).count();
    let clean = ended_with(0);
    !exits.is_empty()
        && match wanted {
            Wanted::Clean => clean == exits.len(),
            Wanted::FaultFound { at_least, exit } => {
                let fault = ended_with(exit);
                fault >= at_least && clean + fault == exits.len()
            }
        }
}

/// Whether the gate as a whole is green, given which steps passed.
fn is_green(steps_passed: &[bool]) -> bool {
    !steps_passed.is_empty() && steps_passed.iter().all(|passed| *passed)
}

/// Runs the gate and prints it. Returns whether it is green.
pub fn run(quick: bool) -> bool {
    let (mut summary, mut steps_passed) = (Vec::new(), Vec::new());
    for step in steps(quick) {
        let start = Instant::now();
        let exits: Vec<Exit> = step
            .runs
            .iter()
            .map(|run| run_one(step.name, *run))
            .collect();
        let passed = passed(step.wanted, &exits);
        let codes: Vec<String> = exits.into_iter().map(said).collect();
        summary.push(format!(
            "  {:<17} {}  {:>6.1} s  exit {}{}",
            step.name,
            if passed { "passed" } else { "FAILED" },
            start.elapsed().as_secs_f32(),
            codes.join(" "),
            match step.wanted {
                Wanted::Clean => String::new(),
                Wanted::FaultFound { at_least, exit } =>
                    format!("  (wanted: exit {exit}, {at_least} or more times)"),
            }
        ));
        steps_passed.push(passed);
    }
    let green = is_green(&steps_passed);
    println!(
        "\n{} gate on {}:\n{}\nthe gate is {}",
        if quick { "quick" } else { "full" },
        std::env::consts::OS,
        summary.join("\n"),
        if green { "GREEN" } else { "RED" }
    );
    green
}

fn said(exit: Exit) -> String {
    exit.map_or("none".into(), |code| code.to_string())
}

/// Runs one program, with its output going straight to the person watching.
fn run_one(step: &str, run: Run) -> Exit {
    println!("\n== {step}: {run}");
    let start = Instant::now();
    let exit = run.start().unwrap_or_else(|e| {
        eprintln!("xtask: {step} COULD NOT RUN: {e}");
        None
    });
    let took = start.elapsed().as_secs_f32();
    println!("== {step}: exit code {}, {took:.1} s", said(exit));
    exit
}

impl std::fmt::Display for Run {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let fault = |with_fault| if with_fault { FAULT } else { "" };
        match *self {
            Run::Cargo(args) | Run::CargoApart(args) => write!(f, "cargo {}", args.join(" ")),
            Run::Compare { with_fault } => write!(f, "compare {}", fault(with_fault)),
            Run::Churn {
                seed,
                with_fault,
                shadow,
            } => {
                let shadow = if shadow { SHADOW } else { "" };
                write!(f, "churn --seed {seed} {shadow} {}", fault(with_fault))
            }
            Run::BenchRecords => write!(f, "bench-report --check"),
            Run::Rule(RuleFault { feature, test, .. }) => write!(f, "{test} with {feature}"),
        }
    }
}

/// What `cargo test` ends with if a test failed.
const TESTS_FAILED: i32 = 101;

const FAULT: &str = "--with-deliberate-fault";
const SHADOW: &str = "--shadow";

impl Run {
    fn start(self) -> Result<Exit> {
        let this = std::env::current_exe()?;
        let cargo = || {
            let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
            cargo.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(".."));
            cargo.env(SHADOW_ALLOWED, "1"); // Only a build with the feature reads it.
            cargo
        };
        match self {
            Run::Cargo(args) => exit_of(cargo().args(args)),
            // `cargo test` builds the program `xtask` too. If it had to replace this one,
            // Windows would refuse, because this one is running, and the step be red.
            Run::CargoApart(args) => {
                let beside = this.parent().ok_or("this program is in no folder")?;
                let apart = beside.join("gate-tests");
                exit_of(cargo().args(args).arg("--target-dir").arg(apart))
            }
            Run::Compare { with_fault } => {
                let name = format!("kojast-gate-{}", std::process::id());
                let root = std::env::temp_dir().join(name);
                fs::create_dir(&root)?;
                let mut args = vec![OsString::from("compare"), root.clone().into()];
                args.extend(with_fault.then(|| FAULT.into()));
                let exit = exit_of(Command::new(this).args(args));
                // Compare has emptied it, unless it was stopped halfway.
                fs::remove_dir_all(&root).map_err(|e| format!("cannot remove {root:?}: {e}"))?;
                exit
            }
            Run::Churn {
                seed,
                with_fault,
                shadow,
            } => {
                let mut args = vec!["churn".to_string(), "--seed".into(), seed.to_string()];
                args.extend(shadow.then(|| SHADOW.into()));
                args.extend(with_fault.then(|| FAULT.into()));
                exit_of(Command::new(this).args(args))
            }
            Run::BenchRecords => exit_of(Command::new(this).args(["bench-report", "--check"])),
            Run::Rule(RuleFault {
                package,
                feature,
                test,
            }) => {
                let beside = this.parent().ok_or("this program is in no folder")?;
                let run = |more: &[&str]| {
                    let mut cargo = cargo();
                    cargo.args(["test", "--locked", "--quiet", "-p", package, "--lib"]);
                    cargo.args(["--features", feature]).env(FAULT_ALLOWED, "1");
                    cargo.arg("--target-dir").arg(beside.join("gate-rules"));
                    exit_of(cargo.args(more))
                };
                // By itself first, because a build that fails ends as a red test does.
                if run(&["--no-run"])? != Some(0) {
                    return Err(format!("{package} did not build with {feature}").into());
                }
                Ok(match run(&["--", "--exact", test])? {
                    Some(TESTS_FAILED) => Some(1),
                    exit => exit,
                })
            }
        }
    }
}

fn exit_of(command: &mut Command) -> Result<Exit> {
    Ok(command.status()?.code())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index_dump::{BLOCKS_HIDE, BLOCKS_KEEP, DROPS_ENTRIES, IGNORES_EVENTS};
    use std::collections::BTreeSet;

    const COMPARE_FAULTED: Wanted = Wanted::FaultFound {
        at_least: 1,
        exit: 1,
    };
    const CHURN_FAULTED: Wanted = Wanted::FaultFound {
        at_least: 5,
        exit: 1,
    };

    /// `red` runs with exit code 1, then as many with 0 as make ten.
    fn ten_with(red: usize) -> Vec<Exit> {
        (0..10).map(|n| Some(i32::from(n < red))).collect()
    }

    #[test]
    fn a_clean_step_passes_only_if_every_run_exits_0() {
        assert!(passed(Wanted::Clean, &[Some(0)]));
        assert!(passed(Wanted::Clean, &ten_with(0)));
        for bad in [Some(1), Some(2), Some(3), Some(101), None] {
            assert!(!passed(Wanted::Clean, &[bad]), "{bad:?}");
            assert!(!passed(Wanted::Clean, &[Some(0), bad, Some(0)]), "{bad:?}");
        }
    }

    #[test]
    fn a_faulted_compare_passes_only_if_it_exits_1() {
        assert!(passed(COMPARE_FAULTED, &[Some(1)]));
        for bad in [Some(0), Some(2), Some(3), Some(101), None] {
            assert!(!passed(COMPARE_FAULTED, &[bad]), "{bad:?}");
        }
    }

    #[test]
    fn a_faulted_churn_passes_if_at_least_5_of_10_seeds_exit_1() {
        for red in 0..=10 {
            assert_eq!(passed(CHURN_FAULTED, &ten_with(red)), red >= 5, "{red} red");
        }
    }

    #[test]
    fn a_faulted_churn_that_could_not_judge_one_seed_is_red() {
        for bad in [Some(2), Some(3), Some(101), None] {
            let mut exits = ten_with(9);
            exits[9] = bad;
            assert!(!passed(CHURN_FAULTED, &exits), "{bad:?}");
        }
    }

    #[test]
    fn a_step_that_ran_nothing_is_red() {
        for wanted in [Wanted::Clean, COMPARE_FAULTED, CHURN_FAULTED] {
            assert!(!passed(wanted, &[]), "{wanted:?}");
        }
    }

    #[test]
    fn one_red_step_makes_the_gate_red() {
        assert!(is_green(&[true, true, true]));
        for red in 0..3 {
            let steps: Vec<bool> = (0..3).map(|n| n != red).collect();
            assert!(!is_green(&steps), "{steps:?}");
        }
        assert!(!is_green(&[]), "no step at all");
    }

    #[test]
    fn the_full_gate_has_eleven_steps_and_the_quick_one_seven() {
        let churn = |seeds: std::ops::RangeInclusive<u64>, with_fault, shadow| -> Vec<Run> {
            let run = |seed| Run::Churn {
                seed,
                with_fault,
                shadow,
            };
            seeds.map(run).collect()
        };
        let full = steps(false);
        let names: Vec<&str> = full.iter().map(|step| step.name).collect();
        let expected = [
            "format",
            "lints",
            "tests",
            "compare",
            "compare, faulted",
            "churn",
            "churn, faulted",
            "shadow",
            "shadow, faulted",
            "rules, faulted",
            "bench records",
        ];
        assert_eq!(names, expected);
        assert_eq!(full[4].runs, [Run::Compare { with_fault: true }]);
        assert_eq!(full[4].wanted, COMPARE_FAULTED);
        assert_eq!(full[5].runs, churn(1..=10, false, false));
        assert_eq!(full[6].runs, churn(1..=10, true, false));
        assert_eq!(full[6].wanted, CHURN_FAULTED);
        assert_eq!(full[7].runs, churn(1..=10, false, true));
        assert_eq!(full[7].wanted, Wanted::Clean);
        assert_eq!(full[8].runs, churn(1..=4, true, true));
        let named = Wanted::FaultFound {
            at_least: 4,
            exit: 4,
        };
        assert_eq!(full[8].wanted, named);
        // The index does not match the disk, which is not what this fault is about.
        assert!(!passed(named, &[Some(4), Some(4), Some(4), Some(1)]));

        let quick = steps(true);
        let names: Vec<&str> = quick.iter().map(|step| step.name).collect();
        assert_eq!(
            names,
            [
                "format",
                "lints",
                "tests",
                "compare",
                "churn",
                "shadow",
                "bench records"
            ]
        );
        assert_eq!(quick[4].runs, churn(1..=1, false, false));
        assert_eq!(quick[5].runs, churn(1..=3, false, true));
        assert!(quick.iter().all(|step| step.wanted == Wanted::Clean));
    }

    #[test]
    fn every_faulted_rule_must_be_found_and_no_fault_is_left_out() -> Result<()> {
        let full = steps(false);
        let rules = &full[9];
        let at_least = rules.runs.len();
        assert_eq!(rules.wanted, Wanted::FaultFound { at_least, exit: 1 });
        assert!(at_least >= RULE_FAULTS.len());

        // The core has the faults in the rules and the two in the blocks, which shadow mode
        // finds, and `kojast` those and two of its own.
        let features = |package: &str| -> Result<BTreeSet<String>> {
            let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates");
            let manifest = fs::read_to_string(crates.join(package).join("Cargo.toml"))?;
            let is_fault = |line: &&str| line.starts_with("deliberate-fault-");
            Ok(manifest
                .lines()
                .filter(is_fault)
                .map(String::from)
                .collect())
        };
        let mut rules = RULE_FAULTS_ON_LINUX.map(|fault| fault.feature).to_vec();
        rules.extend(RULE_FAULTS.map(|fault| fault.feature));
        rules.extend([BLOCKS_KEEP, BLOCKS_HIDE]);
        let of_core = rules.iter().map(|name| format!("{name} = []"));
        assert_eq!(features("kojast-core")?, of_core.collect());
        let switch = |name| format!("{name} = [\"kojast-core/{name}\"]");
        let mut found: BTreeSet<_> = rules.iter().map(switch).collect();
        found.extend([DROPS_ENTRIES, IGNORES_EVENTS].map(|name| format!("{name} = []")));
        assert_eq!(features("kojast")?, found);
        Ok(())
    }
}
