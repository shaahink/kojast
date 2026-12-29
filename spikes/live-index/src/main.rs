//! Throwaway experiment (W17): can a compact index take live changes and stay under 80
//! bytes per entry and 20 ms per query? See `reports/Compact index experiment.md`.
//!
//! `live-index-spike check [SEEDS] [STEPS] [--fault]` compares both variants with the
//! product's map on small generated trees.
//! `live-index-spike measure ROOT` walks a tree and prints sizes, counts and times, and
//! never a name. `memory ROOT ROUNDS` does only the last part of it, for the
//! blocks alone, with so many rounds of 100,000 changes.

mod ask;
mod bits;
mod block;
mod blocks;
mod change;
mod check;
mod delta;
mod hold;
mod measure;
mod model;
mod path;
mod random;
mod tried;

use check::{Counts, Fault};

/// Another allocator, to see how much of the memory is due to the system's.
#[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["check", ref rest @ ..] => {
            let mut numbers = rest.iter().filter_map(|arg| arg.parse().ok());
            let seeds = numbers.next().unwrap_or(500);
            let steps = numbers.next().unwrap_or(200);
            let is_faulted = rest.contains(&"--fault");
            check_seeds(
                seeds,
                steps,
                if is_faulted {
                    Fault::SkipEveryFiftieth
                } else {
                    Fault::None
                },
            );
        }
        ["measure", root] => measure::run(std::path::Path::new(root)),
        ["memory", root, rounds] => {
            let rounds = rounds.parse().expect("a number of rounds");
            measure::run_memory(std::path::Path::new(root), rounds);
        }
        // Started by `measure`, to hold one index in a process of its own.
        ["hold", what] => hold::run(what),
        _ => {
            eprintln!(
                "usage: live-index-spike check [SEEDS] [STEPS] [--fault] | measure ROOT | memory ROOT ROUNDS"
            );
            std::process::exit(2);
        }
    }
}

fn check_seeds(seeds: usize, steps: usize, fault: Fault) {
    let mut counts = Counts::default();
    let mut red = 0;
    for seed in 1..=seeds as u64 {
        if let Err(why) = check::run(seed, steps, fault, &mut counts) {
            red += 1;
            if red <= 3 {
                println!("MISMATCH {why}");
            }
        }
    }
    println!(
        "seeds {seeds}, of {steps} changes each: {red} with a mismatch\n\
         changes {}, answers compared {}, merges {}, changes made during a merge {}, \
         snapshots looked at again later {}, most entries in a tree {}",
        counts.changes,
        counts.answers,
        counts.merges,
        counts.changes_during_a_merge,
        counts.snapshots,
        counts.most_entries
    );
    if red > 0 {
        std::process::exit(1);
    }
}
