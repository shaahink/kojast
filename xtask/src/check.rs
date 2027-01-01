//! `cargo xtask check`: the single gate of `docs/engineering.md` section 2. Runs every
//! check as a program of its own, goes on after a red one, and says at the end which
//! were red. It judges exit codes only; what a check looks at is that check's business.
//!
//! The gate starts itself once more and writes all that this one prints, and every program below
//! it, into a file; what is new in the file is shown as it comes. A line with the time of each
//! step goes into `run/gate-times.jsonl`. Both are below the target folder.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::json;

use crate::Result;
use crate::churn::{self, Fault, KEPT_SEEDS, RACED};
use crate::index_dump::{self, COUNTS_ALLOWED, FAULT_ALLOWED, SHADOW_ALLOWED};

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
    /// At least one run finds the fault, by exit code 1. A run may also end with
    /// [`NEVER_QUIET`], which counts as neither: the event that is ignored can be the marker's.
    EventsMissed,
}

/// Churn ends with it when the index never came to rest, so that nothing was compared.
pub const NEVER_QUIET: u8 = 5;

/// How many of the 100 changes of the first half must fall into the first scan, on average over
/// the seeds of the step "churn". One always does, as the scan is held for it, and only one did
/// when the others began too late. The lowest seen for one seed was 14, on a hosted machine, and
/// here 32 on Linux (40 seeds) and 45 on Windows (20 seeds).
const RACED_AT_LEAST: usize = 5;

/// How often a step is run at most until enough changes fell into a first scan, each time with
/// twice the folders. One change can take longer than the whole scan: on hosted Windows 2 of 100
/// fell into it once in 443 seeds (X191).
const ATTEMPTS: usize = 3;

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
        fault: Option<Fault>,
        /// With the map and the blocks side by side.
        shadow: bool,
        /// How many times as many folders as usual.
        tree: usize,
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

/// In the core alone, not through the feature of `kojast` with this name: the program must name
/// it beside its version all the same.
const VERSION_FAULT: RuleFault = RuleFault {
    package: "kojast",
    feature: "kojast-core/deliberate-fault-blocks-hide-nothing",
    test: "the_product_names_no_feature_beside_its_version",
};

/// One line of the summary.
struct Step {
    name: &'static str,
    wanted: Wanted,
    runs: Vec<Run>,
    /// So many changes, all runs of one attempt together, must have fallen into a first scan.
    raced: usize,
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
/// The same for what only shadow mode and the counts of the soak have.
#[rustfmt::skip]
const SHADOW_LINTS: &[&str] = &[
    "clippy", "--locked", "-p", "kojast", "-p", "kojast-core", "--features",
    "kojast/shadow-mode,kojast/counts", "--all-targets", "--", "-D", "warnings",
];
#[rustfmt::skip]
const TESTS: &[&str] = &[
    "test", "--locked", "--no-fail-fast", "-p", "kojast", "-p", "kojast-core", "-p", "xtask",
];

/// Enough for a fault that no seed can miss.
pub const FAULTED_SEEDS: std::ops::RangeInclusive<u64> = 1..=3;

/// The gate, in order. The quick one is without the faulted steps and with fewer seeds.
fn steps(quick: bool) -> Vec<Step> {
    let churn = |fault, shadow, seeds: std::ops::RangeInclusive<u64>| -> Vec<Run> {
        let run = |seed| Run::Churn {
            seed,
            fault,
            shadow,
            tree: 1,
        };
        seeds.map(run).collect()
    };
    let step = |name, wanted, runs| Step {
        name,
        wanted,
        runs,
        raced: 0,
    };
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
    // The step "tests" has run the kept seeds already, with as many changes.
    let mut seeds = churn(None, false, 1..=if quick { 2 } else { 10 });
    seeds.retain(|run| !matches!(run, Run::Churn { seed, .. } if KEPT_SEEDS.contains(seed)));
    steps.push(Step {
        raced: RACED_AT_LEAST * seeds.len(),
        ..step("churn", Wanted::Clean, seeds)
    });
    if !quick {
        // Each seed ends with a file that this fault loses, however the scan and the changes
        // fall together (`every_seed_of_the_gate_ends_with_a_file_that_the_fault_loses`).
        let faulted = churn(Some(Fault::NewFiles), false, FAULTED_SEEDS);
        steps.push(step("churn, faulted", fault_found(faulted.len()), faulted));
        // Which events are ignored is chance, and a folder read again heals what was missed, so
        // a seed can miss it. At the worst figures there are, 33 of 60 seeds on Windows (X55),
        // nine miss it together once in 1,300 gates, if seeds are independent. An engine that
        // heals everything, or a fault that does nothing, is found by none.
        let events = churn(Some(Fault::Events), false, 1..=9);
        steps.push(step("churn, events", Wanted::EventsMissed, events));
    }
    let seeds = 1..=if quick { 3 } else { 10 };
    steps.push(step("shadow", Wanted::Clean, churn(None, true, seeds)));
    if !quick {
        // Every entry is compared, so no seed can miss it.
        steps.push(step(
            "shadow, faulted",
            difference_found(4),
            churn(Some(Fault::NewFiles), true, 1..=4),
        ));
        let mut rules = RULE_FAULTS.to_vec();
        if std::env::consts::OS == "linux" {
            rules.extend(RULE_FAULTS_ON_LINUX);
        }
        rules.push(VERSION_FAULT);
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
            Wanted::EventsMissed => {
                let (fault, unquiet) = (ended_with(1), ended_with(NEVER_QUIET.into()));
                fault >= 1 && clean + fault + unquiet == exits.len()
            }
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

/// Names the file for the output, for the gate that this one starts.
const OUTPUT: &str = "KOJAST_GATE_OUTPUT";

/// Runs the gate, shows what it prints and keeps it. Returns whether it is green.
pub fn run(quick: bool) -> bool {
    if let Some(output) = std::env::var_os(OUTPUT) {
        return run_steps(quick, Path::new(&output));
    }
    run_into_a_file(quick).unwrap_or_else(|e| {
        eprintln!("xtask: the gate COULD NOT RUN: {e}");
        false
    })
}

fn run_into_a_file(quick: bool) -> Result<bool> {
    let this = std::env::current_exe()?;
    let target = this.ancestors().nth(2).ok_or("no target folder")?;
    let folder = target.join("run");
    fs::create_dir_all(&folder)?;
    let path = folder.join(format!("gate-{}-{}.log", seconds()?, std::process::id()));
    let output = File::options().append(true).create_new(true).open(&path)?;
    let mut gate = Command::new(&this);
    gate.arg("check").args(quick.then_some("--quick"));
    gate.env(OUTPUT, &path).stdout(output.try_clone()?);
    let mut gate = gate.stderr(output).spawn()?;
    // A file and no pipe: it is whole even if this program is ended, and a program that is left
    // behind with the other end of a pipe would hold this one up for ever.
    let mut written = File::open(&path)?;
    let exit = loop {
        let ended = gate.try_wait()?;
        io::copy(&mut written, &mut io::stdout())?;
        match ended {
            Some(exit) => break exit,
            None => std::thread::sleep(Duration::from_millis(200)),
        }
    };
    println!("the whole output is in {}", path.display());
    Ok(exit.code() == Some(0))
}

fn seconds() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

/// Adds the line of this gate to the times of all, beside its output.
fn keep_times(output: &Path, quick: bool, green: bool, steps: &[serde_json::Value]) -> Result<()> {
    let line = json!({
        "ended": seconds()?, "system": std::env::consts::OS, "quick": quick, "green": green,
        "steps": steps,
    });
    let path = output.with_file_name("gate-times.jsonl");
    let mut times = File::options().append(true).create(true).open(path)?;
    println!("step times: {line}");
    Ok(times.write_all(format!("{line}\n").as_bytes())?)
}

/// How many times a test has said that it did not run here. It says so past the capture of
/// `cargo test`, or nobody would see it.
fn skipped(output: &str) -> usize {
    output.matches("SKIPPED ").count()
}

/// How many changes fell into a first scan, by what churn has said in `output`.
fn raced_in(output: &str) -> usize {
    let lines = output.lines().filter_map(|line| line.strip_suffix(RACED));
    // Dropped: why it is no number. It counts as none, and the step is red.
    lines.filter_map(|n| n.trim().parse::<usize>().ok()).sum()
}

/// Whether a step is run once more: only if nothing else is wrong with it. What is red stays red.
fn goes_again(wanted: usize, clean: bool, raced: &[usize]) -> bool {
    let too_few = raced.last().is_some_and(|raced| *raced < wanted);
    clean && too_few && raced.len() < ATTEMPTS
}

/// How many changes fell into the first scans, attempt by attempt.
fn in_scans(wanted: usize, raced: &[usize]) -> String {
    let all: Vec<String> = raced.iter().map(ToString::to_string).collect();
    let all = all.join(", then ");
    let attempts = raced.len();
    match raced {
        [_] => format!("{all} changes in a first scan, wanted: {wanted} or more"),
        [.., last] if attempts == ATTEMPTS && *last < wanted => format!(
            "NOT TESTED: in {attempts} attempts, each with twice the folders, too few changes fell \
             into a first scan: {all}, wanted of one attempt: {wanted} or more"
        ),
        _ => format!(
            "REPEATED with twice the folders: {all} changes in a first scan, wanted of one \
             attempt: {wanted} or more"
        ),
    }
}

/// What all attempts of a step came to.
struct Ran {
    exits: Vec<Exit>,
    /// The changes that fell into a first scan, a figure for each attempt.
    raced: Vec<usize>,
    passed: bool,
}

/// Runs a step, and again while [`goes_again`] says so. `attempt` runs these programs and gives
/// their exit codes and how many changes fell into a first scan.
fn attempts(step: &Step, mut attempt: impl FnMut(&[Run]) -> (Vec<Exit>, usize)) -> Ran {
    let (mut all, mut raced, mut runs) = (Vec::new(), Vec::new(), step.runs.clone());
    loop {
        let (exits, changes) = attempt(&runs);
        let clean = passed(step.wanted, &exits);
        all.extend(exits);
        raced.push(changes);
        if !goes_again(step.raced, clean, &raced) {
            break;
        }
        runs = runs.into_iter().map(Run::with_twice_the_folders).collect();
        let figures = in_scans(step.raced, &raced);
        println!("\n== {}: AGAIN, {figures}", step.name);
    }
    // Every attempt must be right, and the last one alone must have the number.
    let enough = raced.last().is_some_and(|raced| *raced >= step.raced);
    Ran {
        passed: passed(step.wanted, &all) && enough,
        exits: all,
        raced,
    }
}

/// What the last line of the gate says of steps that were run again, or nothing.
fn said_of(ran: &[Ran]) -> String {
    match ran.iter().map(|ran| ran.raced.len() - 1).sum::<usize>() {
        0 => String::new(),
        repeats => format!(", and the step churn was REPEATED, {repeats} times"),
    }
}

/// What the file holds from this byte on.
fn written_since(output: &Path, start: u64) -> Result<String> {
    let mut file = File::open(output)?;
    file.seek(SeekFrom::Start(start))?;
    let mut text = Vec::new();
    file.read_to_end(&mut text)?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

fn run_steps(quick: bool, output: &Path) -> bool {
    let (mut summary, mut all, mut times) = (Vec::new(), Vec::new(), Vec::new());
    for step in steps(quick) {
        let start = Instant::now();
        // One build for a step and each set of features, however many seeds it has.
        let mut built = Built::new();
        let ran = attempts(&step, |runs| {
            let from = fs::metadata(output).map(|file| file.len());
            let from = from.map_err(Box::<dyn std::error::Error>::from);
            let runs = runs.iter();
            let exits = runs.map(|run| run_one(step.name, *run, &mut built));
            let exits = exits.collect();
            // An error counts as no change, and that is red where one is wanted.
            let text = from.and_then(|from| written_since(output, from));
            (exits, text.map_or(0, |text| raced_in(&text)))
        });
        let seconds = (start.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        let mut time = json!({ "name": step.name, "seconds": seconds, "passed": ran.passed });
        let found = |exit| ran.exits.iter().filter(|code| **code == Some(exit)).count();
        let wanted = match step.wanted {
            Wanted::Clean if step.raced > 0 => {
                time["raced"] = json!(ran.raced);
                format!("  ({})", in_scans(step.raced, &ran.raced))
            }
            Wanted::Clean => String::new(),
            Wanted::EventsMissed => {
                format!(
                    "  (found by {} of {}, wanted: 1 or more)",
                    found(1),
                    ran.exits.len()
                )
            }
            Wanted::FaultFound { at_least, exit } => {
                format!("  (wanted: exit {exit}, {at_least} or more times)")
            }
        };
        times.push(time);
        let codes: Vec<String> = ran.exits.iter().copied().map(said).collect();
        summary.push(format!(
            "  {:<17} {}  {:>6.1} s  exit {}{wanted}",
            step.name,
            if ran.passed { "passed" } else { "FAILED" },
            seconds,
            codes.join(" "),
        ));
        all.push(ran);
    }
    let steps_passed: Vec<bool> = all.iter().map(|ran| ran.passed).collect();
    let green = is_green(&steps_passed);
    let repeated = said_of(&all);
    if let Err(e) = keep_times(output, quick, green, &times) {
        eprintln!("xtask: the step times are not kept: {e}");
    }
    let skipped = fs::read(output).map_or("an unknown number of".into(), |output| {
        skipped(&String::from_utf8_lossy(&output)).to_string()
    });
    println!(
        "\n{} gate on {}:\n{}\nthe gate is {}, {skipped} tests said SKIPPED{repeated}",
        if quick { "quick" } else { "full" },
        std::env::consts::OS,
        summary.join("\n"),
        if green { "GREEN" } else { "RED" },
    );
    if !repeated.is_empty() && std::env::var_os("GITHUB_ACTIONS").is_some() {
        // GitHub shows such a line on the page of the run, also when all is green.
        println!("::warning title=A step was repeated::the gate{repeated}");
    }
    green
}

fn said(exit: Exit) -> String {
    exit.map_or("none".into(), |code| code.to_string())
}

/// Runs one program, with its output going straight to the person watching.
fn run_one(step: &str, run: Run, built: &mut Built) -> Exit {
    println!("\n== {step}: {run}");
    let start = Instant::now();
    let exit = run.start(built).unwrap_or_else(|e| {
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
                fault,
                shadow,
                tree,
            } => {
                let features = churn::features(seed, shadow, fault).join(",");
                let shadow = if shadow { SHADOW } else { "" };
                write!(f, "churn --seed {seed} {shadow} of kojast [{features}]")?;
                match tree {
                    1 => Ok(()),
                    _ => write!(f, ", a tree of {tree} times the folders"),
                }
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

/// The programs that a step has built, by their features, or why one did not build.
type Built = BTreeMap<&'static [&'static str], std::result::Result<PathBuf, String>>;

impl Run {
    fn with_twice_the_folders(mut self) -> Self {
        if let Run::Churn { tree, .. } = &mut self {
            *tree *= 2;
        }
        self
    }

    fn start(self, built: &mut Built) -> Result<Exit> {
        let this = std::env::current_exe()?;
        let cargo = || {
            let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
            cargo.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(".."));
            // Only a build with the feature reads its variable.
            cargo.env(SHADOW_ALLOWED, "1").env(COUNTS_ALLOWED, "1");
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
                fault,
                shadow,
                tree,
            } => {
                let features = churn::features(seed, shadow, fault);
                let build = || index_dump::build(features).map_err(|e| e.to_string());
                let program = built.entry(features).or_insert_with(build);
                let mut churn = Command::new(this);
                churn.args(["churn", "--seed", &seed.to_string()]);
                churn.args(["--tree", &tree.to_string(), "--program"]);
                churn.arg(program.as_ref().map_err(String::clone)?);
                exit_of(churn.args(shadow.then_some(SHADOW)))
            }
            Run::BenchRecords => exit_of(Command::new(this).args(["bench-report", "--check"])),
            Run::Rule(RuleFault {
                package,
                feature,
                test,
            }) => {
                let beside = this.parent().ok_or("this program is in no folder")?;
                // A unit test is named with its module.
                let target: &[&str] = match test.contains("::") {
                    true => &["--lib"],
                    false => &["--test", "acceptance"],
                };
                let run = |more: &[&str]| {
                    let mut cargo = cargo();
                    cargo.args(["test", "--locked", "--quiet", "-p", package]);
                    cargo.args(target);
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
    use crate::index_dump::{
        BLOCKS_DROP, BLOCKS_HIDE, BLOCKS_KEEP, BLOCKS_KEEP_REMOVED, DROPS_ENTRIES, IGNORES_EVENTS,
    };
    use std::collections::BTreeSet;

    const COMPARE_FAULTED: Wanted = Wanted::FaultFound {
        at_least: 1,
        exit: 1,
    };
    const CHURN_FAULTED: Wanted = Wanted::FaultFound {
        at_least: 3,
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
    fn a_faulted_churn_passes_only_if_every_seed_exits_1() {
        for red in 0..=3 {
            let exits: Vec<Exit> = (0..3).map(|n| Some(i32::from(n < red))).collect();
            assert_eq!(passed(CHURN_FAULTED, &exits), red == 3, "{red} red");
        }
    }

    /// An engine that heals every missed event, or a fault that does nothing, is found by none.
    #[test]
    fn missed_events_must_be_found_by_one_seed_at_least() {
        for red in 0..=10 {
            let exits = ten_with(red);
            assert_eq!(passed(Wanted::EventsMissed, &exits), red > 0, "{red} red");
        }
        // The marker's own event can be the one that is ignored.
        let unquiet = Some(NEVER_QUIET.into());
        assert!(passed(Wanted::EventsMissed, &[Some(1), unquiet, Some(0)]));
        assert!(!passed(Wanted::EventsMissed, &[unquiet, unquiet, Some(0)]));
    }

    /// Nothing was compared then, so no fault was found.
    #[test]
    fn an_index_that_never_came_to_rest_is_red_and_no_fault_found() {
        let unquiet = Some(NEVER_QUIET.into());
        assert!(!passed(Wanted::Clean, &[unquiet]));
        assert!(!passed(CHURN_FAULTED, &[unquiet; 3]));
        assert!(!passed(
            CHURN_FAULTED,
            &[Some(1), Some(1), Some(1), unquiet]
        ));
        let verdict = churn::never_quiet("{}");
        assert_eq!(verdict, crate::compare::Verdict::NeverQuiet);
    }

    #[test]
    fn the_changes_in_a_first_scan_are_added_up_over_the_seeds() {
        let output = format!("churn seed 2, 200 changes\n  27 {RACED}\nquiet\n  1 {RACED}\n");
        assert_eq!(raced_in(&output), 28);
        assert_eq!(raced_in("nothing\n"), 0);
    }

    /// Too few changes in the first scan can be chance. Anything else that is red is not.
    #[test]
    fn a_step_goes_again_only_if_all_is_a_match_and_too_few_changes_raced() {
        assert!(goes_again(5, true, &[4]));
        assert!(goes_again(5, true, &[2, 4])); // One attempt has to have them all.
        for (clean, raced) in [
            (true, &[5][..]),
            (true, &[2, 5]),
            (false, &[2]),
            (false, &[2, 2]),
            (true, &[2, 2, 2]),
        ] {
            assert!(!goes_again(5, clean, raced), "{clean} {raced:?}");
        }
        assert!(!goes_again(0, true, &[0]), "no other step wants any");
    }

    /// Runs the step with these attempts, each the exit code of its last run, the others being 0,
    /// and its changes. Gives what came of it and the size of the tree in each attempt.
    fn scripted(step: &Step, script: &[(Exit, usize)]) -> (Ran, Vec<usize>) {
        let mut trees = Vec::new();
        let ran = attempts(step, |runs| {
            let (last, changes) = script[trees.len()];
            trees.push(match runs[0] {
                Run::Churn { tree, .. } => tree,
                _ => 1,
            });
            let mut exits = vec![Some(0); runs.len()];
            exits[runs.len() - 1] = last;
            (exits, changes)
        });
        (ran, trees)
    }

    /// Each row: the attempts there would be, whether the step passes, how many of them ran.
    #[test]
    fn a_step_passes_only_if_every_attempt_is_right_and_one_alone_has_the_number() {
        let (right, wrong, unquiet) = (Some(0), Some(1), Some(NEVER_QUIET.into()));
        let of_quick = [
            (&[(right, 5)][..], true, 1),
            (&[(right, 2), (right, 4), (right, 5)], true, 3),
            (&[(right, 2), (right, 2), (right, 2)], false, 3),
            (&[(right, 4), (right, 4), (right, 4)], false, 3),
            // What is wrong stays so, though the next attempt would be right.
            (&[(wrong, 2), (right, 100)], false, 1),
            (&[(unquiet, 2), (right, 100)], false, 1),
            (&[(None, 2), (right, 100)], false, 1),
            (&[(wrong, 100), (right, 100)], false, 1),
            (&[(right, 2), (wrong, 2), (right, 100)], false, 2),
            (&[(right, 2), (right, 2), (wrong, 100)], false, 3),
        ];
        let of_full = [
            (&[(right, 44), (right, 45)][..], true, 2),
            (&[(right, 44), (right, 44), (right, 44)], false, 3),
            (&[(wrong, 44), (right, 830)], false, 1),
        ];
        let check = |step: &Step, script: &[(Exit, usize)], passed, count: usize| {
            let (ran, trees) = scripted(step, script);
            assert_eq!((ran.passed, trees.len()), (passed, count), "{script:?}");
            assert_eq!(trees, [1, 2, 4][..count], "{script:?}");
            let figures: Vec<usize> = script[..count].iter().map(|(_, n)| *n).collect();
            assert_eq!(ran.raced, figures);
            assert_eq!(ran.exits.len(), count * step.runs.len());
        };
        for (script, passed, count) in of_quick {
            check(&steps(true)[4], script, passed, count);
        }
        for (script, passed, count) in of_full {
            check(&steps(false)[5], script, passed, count);
        }
        // No other step wants any change in a first scan.
        assert!(scripted(&steps(true)[3], &[(right, 0)]).0.passed);
        assert!(!scripted(&steps(true)[3], &[(wrong, 0)]).0.passed);
    }

    #[test]
    fn a_repeat_is_said_with_the_figure_of_each_attempt() {
        let once = in_scans(5, &[52]);
        assert_eq!(once, "52 changes in a first scan, wanted: 5 or more");
        assert!(in_scans(5, &[2, 52]).starts_with("REPEATED with twice the folders: 2, then 52 "));
        let never = in_scans(5, &[2, 1, 3]);
        assert!(never.starts_with("NOT TESTED: in 3 attempts"), "{never}");
        assert!(never.contains(": 2, then 1, then 3, "), "{never}");
        let step = &steps(true)[4];
        let once = || scripted(step, &[(Some(0), 52)]).0;
        assert_eq!(said_of(&[once(), once()]), "");
        let thrice = scripted(step, &[(Some(0), 2); 3]).0;
        assert!(said_of(&[once(), thrice]).contains("REPEATED, 2 times"));
    }

    #[test]
    fn a_faulted_churn_that_could_not_judge_one_seed_is_red() {
        for bad in [Some(2), Some(3), Some(101), None] {
            let mut exits = ten_with(9);
            exits[9] = bad;
            assert!(!passed(CHURN_FAULTED, &exits), "{bad:?}");
            assert!(!passed(Wanted::EventsMissed, &exits), "{bad:?}");
        }
    }

    #[test]
    fn a_test_that_did_not_run_is_counted_wherever_its_line_begins() {
        let output = "test a ... SKIPPED b: no python3 here\nok\nSKIPPED c: not on it\n";
        assert_eq!(skipped(output), 2);
        assert_eq!(skipped("test skipped ... ok"), 0);
    }

    #[test]
    fn a_step_that_ran_nothing_is_red() {
        for wanted in [
            Wanted::Clean,
            COMPARE_FAULTED,
            CHURN_FAULTED,
            Wanted::EventsMissed,
        ] {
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
    fn the_full_gate_has_twelve_steps_and_the_quick_one_seven() {
        let churn = |seeds: std::ops::RangeInclusive<u64>, fault, shadow| -> Vec<Run> {
            let run = |seed| Run::Churn {
                seed,
                fault,
                shadow,
                tree: 1,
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
            "churn, events",
            "shadow",
            "shadow, faulted",
            "rules, faulted",
            "bench records",
        ];
        assert_eq!(names, expected);
        assert_eq!(full[4].runs, [Run::Compare { with_fault: true }]);
        assert_eq!(full[4].wanted, COMPARE_FAULTED);
        // The step "tests" runs seed 1.
        assert_eq!(KEPT_SEEDS, [1]);
        assert_eq!(full[5].runs, churn(2..=10, None, false));
        // One in each would be the change that the scan is held for.
        assert_eq!(full[5].raced, 45);
        let new_files = Some(Fault::NewFiles);
        assert_eq!(full[6].runs, churn(1..=3, new_files, false));
        assert_eq!(full[6].wanted, CHURN_FAULTED);
        assert_eq!(full[7].runs, churn(1..=9, Some(Fault::Events), false));
        assert_eq!(full[7].wanted, Wanted::EventsMissed);
        assert_eq!(full[8].runs, churn(1..=10, None, true));
        assert_eq!(full[8].wanted, Wanted::Clean);
        assert_eq!(full[9].runs, churn(1..=4, new_files, true));
        let named = Wanted::FaultFound {
            at_least: 4,
            exit: 4,
        };
        assert_eq!(full[9].wanted, named);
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
        assert_eq!(quick[4].runs, churn(2..=2, None, false));
        assert_eq!(quick[4].raced, 5);
        assert_eq!(quick[5].runs, churn(1..=3, None, true));
        assert!(quick.iter().all(|step| step.wanted == Wanted::Clean));
    }

    #[test]
    fn every_faulted_rule_must_be_found_and_no_fault_is_left_out() -> Result<()> {
        let full = steps(false);
        let rules = &full[10];
        let at_least = rules.runs.len();
        assert_eq!(rules.wanted, Wanted::FaultFound { at_least, exit: 1 });
        assert!(at_least > RULE_FAULTS.len());
        assert!(rules.runs.contains(&Run::Rule(VERSION_FAULT)));

        // The core has the faults in the rules and four in the blocks, of which shadow mode
        // finds two, churn one and the soak one, and `kojast` those and two of its own.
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
        rules.extend([BLOCKS_KEEP, BLOCKS_HIDE, BLOCKS_DROP, BLOCKS_KEEP_REMOVED]);
        let of_core = rules.iter().map(|name| format!("{name} = []"));
        assert_eq!(features("kojast-core")?, of_core.collect());
        let switch = |name| format!("{name} = [\"kojast-core/{name}\"]");
        let mut found: BTreeSet<_> = rules.iter().map(switch).collect();
        found.extend([DROPS_ENTRIES, IGNORES_EVENTS].map(|name| format!("{name} = []")));
        assert_eq!(features("kojast")?, found);
        Ok(())
    }
}
