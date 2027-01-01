```
task:     DK1p
status:   done
gated:    5d3f38b   red: none: the task removes a check and adds no test
gate:     hosted full gate, run 53068958438: windows GREEN, linux GREEN
lines:    product none; tests +0 -20, documents +1 -1 (expected 20); worked 0:05 from the first build place, on hosted machines only
closes:   none
differs:  none
```
**What was done.** The small task before chunk 1 of the desktop window's plan (`tracker/desktop/plan.md`, section 7, "Before chunk 1: DK1p"). The product's check no longer reads the window's source.

- `xtask/tests/packages.rs` loses `the_desktop_speaks_the_protocol_of_the_engine`, which read `desktop/src/answers.rs` by its path, and `protocol_in`, which only that test used.
- `docs/versions.md`: the row of the protocol no longer names a copy of the number in the window. The two other lines of that page on the window are DK1a's.

**What takes its place** comes with DK1a, in chunk 1: the window uses `kojast::PROTOCOL`, the hosted `desktop.yml` builds it against the `crates/` of the same commit, and `the_window_has_no_protocol_number_of_its_own` in `desktop/tests/rules.rs` is red on a number of the window's own. **The gap:** between this landing and DK1a nothing compares the two numbers. Both are 1, and the first task that changes the engine's is DK-E2a, in chunk 3.

**For the reader.** No other test of the product names a file below `desktop/src`: `the_repository_has_one_version` reads `desktop/Cargo.toml`, and stays (`grep -rn desktop xtask/` shows that test alone). The text rules of `xtask/tests/rules.rs` walk every text of the repository, the window's among them, as before: they look for paths below a home folder and the like, not for anything of the window. Nothing was built on the owner's machine: `cargo fmt --check -p xtask` there, and the pull request's quick gate (run 53068952881) and the full gate on the hosted machines.

## Changelog

none

## Decisions

none

## Findings

none

## Bugs for GitHub

none
