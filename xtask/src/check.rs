//! `cargo xtask check`: the single gate of `docs/engineering.md` section 2. Runs every
//! check as a program of its own, goes on after a red one, and says at the end which
//! were red. It judges exit codes only; what a check looks at is that check's business.

/// The exit code of one run, or nothing if it did not start or did not end by itself.
type Exit = Option<i32>;

/// What the runs of a step must end with for the step to pass.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wanted {
    /// Every run finds nothing wrong: exit code 0.
    Clean,
    /// At least this many runs find the deliberate fault, exit code 1, and the others
    /// find nothing. A run that could not judge at all, any other code, is red.
    FaultFound { at_least: usize },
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
    },
}

/// One line of the summary.
struct Step {
    name: &'static str,
    wanted: Wanted,
    runs: Vec<Run>,
}

/// The gate, in order. The quick one is without the faulted steps and with one seed.
fn steps(_quick: bool) -> Vec<Step> {
    Vec::new()
}

/// Whether a step whose runs ended with `exits` passed.
fn passed(_wanted: Wanted, _exits: &[Exit]) -> bool {
    true
}

/// Whether the gate as a whole is green, given which steps passed.
fn is_green(_steps_passed: &[bool]) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPARE_FAULTED: Wanted = Wanted::FaultFound { at_least: 1 };
    const CHURN_FAULTED: Wanted = Wanted::FaultFound { at_least: 7 };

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
    fn a_faulted_churn_passes_if_at_least_7_of_10_seeds_exit_1() {
        for red in 0..=10 {
            assert_eq!(passed(CHURN_FAULTED, &ten_with(red)), red >= 7, "{red} red");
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
    fn the_full_gate_has_seven_steps_and_the_quick_one_five() {
        let churn = |seeds: std::ops::RangeInclusive<u64>, with_fault| -> Vec<Run> {
            seeds.map(|seed| Run::Churn { seed, with_fault }).collect()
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
        ];
        assert_eq!(names, expected);
        assert_eq!(full[4].runs, [Run::Compare { with_fault: true }]);
        assert_eq!(full[4].wanted, COMPARE_FAULTED);
        assert_eq!(full[5].runs, churn(1..=10, false));
        assert_eq!(full[6].runs, churn(1..=10, true));
        assert_eq!(full[6].wanted, CHURN_FAULTED);

        let quick = steps(true);
        let names: Vec<&str> = quick.iter().map(|step| step.name).collect();
        assert_eq!(names, ["format", "lints", "tests", "compare", "churn"]);
        assert_eq!(quick[4].runs, churn(1..=1, false));
        assert!(quick.iter().all(|step| step.wanted == Wanted::Clean));
    }
}
