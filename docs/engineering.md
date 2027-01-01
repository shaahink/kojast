# Kojast engineering rules

How the code is written, reviewed and documented. Each rule names the check that enforces it; a rule nothing enforces is listed under "By review" and kept short.

Status: written on 2026-12-28 and followed since; brought up to date on 2026-12-29.

## 1. Principles

1. **Never silently wrong.** Correctness comes before speed. When the index might be stale or incomplete, the state says so.
   An answer states its own limits: complete, truncated or partial, and why. An empty answer is never ambiguous.
2. **People and programs are both first-class users.** Every feature is reachable from the protocol and the command line, with small, capped, scoped answers. A client sees only the roots it was granted, and Kojast never changes files on a client's behalf.
3. **Measure, do not claim.** Every performance statement in the README or docs has an eval that reproduces it. Budgets live in the repository and fail the build when broken.
4. **One way in.** Every change reaches the index as an event through one function. No back doors for "fast paths".
5. **The core is pure.** `kojast-core` does no I/O and starts no threads. Time, files and randomness are passed in.
6. **Platform code stays at the edge.** It sits behind the `Source` trait and does as little as possible.
7. **Privilege is small and optional.** The helper reads and streams. Everything else runs as the user.
8. **Keep it simple.** No abstraction before the second use. No trait with one implementation, except `Source`, whose second implementation is the simulator.
9. **Do not repeat a rule; do repeat a line.** Share logic that must stay identical, such as name ordering and case folding. Leave three similar lines alone.
10. **Few dependencies, all permissive.** Each one is listed with its reason.
11. **Untrusted bytes are parsed defensively.** Disk records, index files and protocol frames can all be malformed. Parsers return errors, never panic, and are fuzzed.

Not there yet: the `Source` trait and its simulator (6, 8), the helper (7), roots granted to a client (2), budgets that fail the build (3) and fuzzing (11) are not built. Platform code sits in `feed/` and `serve/`, with one module per system.

## 2. Code rules

### Enforced by `cargo xtask check`

Its steps are in `docs/verification.md`. The tests named here are in `xtask/tests/` and run in its step "tests".

| Rule | Check |
|---|---|
| Formatting is `rustfmt` defaults | Step "format": `cargo fmt --check` |
| No warnings in `kojast`, `kojast-core` and `xtask` | Step "lints": `cargo clippy --all-targets -- -D warnings`, and once more with the features `shadow-mode` and `counts` |
| No `unwrap`, `expect`, `panic!`, `todo!` or `dbg!` outside tests | Step "lints": `clippy::unwrap_used` and its like, denied in `Cargo.toml` |
| Every `unsafe` block has a `// SAFETY:` comment | Step "lints": `clippy::undocumented_unsafe_blocks` |
| Public items have a comment | Step "lints": `missing_docs` |
| `unsafe` only in the files of a list | `rules.rs`: `unsafe_only_in_listed_files`; and `unsafe_code`, denied in `Cargo.toml` and forbidden in `kojast-core` |
| `cfg` for a system only in the files of a list | `rules.rs`: `cfg_for_a_system_only_in_listed_files` |
| In product code, `.ok()`, `unwrap_or_default()`, `let _ =` and `drop(...)` of what a call returns have a comment `// Dropped:` that says why, on the line or alone on the line before | `rules.rs`: `what_is_dropped_says_why` |
| The library names no option of the command line; `main.rs` gives it the words | `rules.rs`: `the_library_names_no_option_of_the_command_line` |
| No path below a person's home folder in a text file; write `<name>` for the person | `rules.rs`: `no_path_below_a_home_folder` |
| Direct dependencies are on a list, for each of our packages | `packages.rs`: `direct_dependencies_are_listed` |
| Every package's licence can be met with MIT, Apache-2.0, BSD, ISC, Zlib or Unicode | `packages.rs`: `licences_are_permissive` |
| `rust-version` is the compiler of `rust-toolchain.toml` | `packages.rs`: `rust_version_is_the_toolchain` |
| A fact test that a comment names exists, on a system the comment's line is built for; a shorter name in backticks is a word of the code | `citations.rs`: `every_test_that_a_comment_names_exists` |
| Tests pass, and the index matches the disk | Steps "tests", "compare" and "churn", and the last two with a fault that they must find |
| The blocks hold what the map holds, in the running engine | Steps "shadow" and "shadow, faulted" |
| A rule of `live.rs` is guarded by a test | Step "rules, faulted": the rule is broken, and the test must be red |

A new crate gets a line in `MAY_USE` in `packages.rs`, and its name in the commands at the top of `xtask/src/check.rs`. The lists of files cover all of `crates/` and `xtask/`.

Not checked yet:

- `kojast-core` has no I/O and starts no threads outside its tests: by review. That it depends on nothing of a system is checked, by its line in `MAY_USE`.
- What the comment of a public item says: `missing_docs` sees only that there is one.
- An error dropped in another way, as with `drop(name)` of a result that has a name.
- That the documents are true: section 4, by review.
- Anything in `spikes/`, apart from paths and the licences of `spikes/layout`, which is in the workspace.
- `desktop/`, the window: a workspace of its own with the same lints and one more (a function has at most 60 lines), which the gate does not build. Only the rule on paths below a home folder walks its files. Its checks are `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` in that folder; `.github/workflows/desktop.yml` runs them on hosted Linux and Windows for every pull request that changes `desktop/` or `crates/`, and for each of its commits. The rules of its own code, and that it uses the engine only through the `kojast` library, are read from its files by `desktop/tests/rules.rs` (`desktop/README.md`, "How the code is arranged").

`cargo xtask check` is the single gate. CI runs its quick form, `--quick`, on Linux and Windows for every pull request: no faulted step and one churn seed. A pull request of documents alone runs only the text rules and the check of the records. The full gate runs on both systems for every push to `main` and `phase-*`, every night on `main` (a schedule runs only from there), and when it is started by hand, `gh workflow run ci.yml --ref BRANCH`. For macOS the Linux jobs of both gates check that the code compiles; a job on a real Mac runs weekly and by hand (`-f run=macos`). Anyone, human or agent, runs the gate before saying a task is done.

### By review

- **A file opens with a comment saying what it is for** and what it deliberately leaves out.
- **Names come from the glossary** below. One concept, one word.
- **Functions fit on a screen.** A longer one needs a reason in its comment.
- **Comments say why, not what.** A measured reason cites its fact test, or `bench/RESULTS.md`.
- **Errors are typed in libraries** (`error.rs`) and carry what the caller needs to act. Binaries add context at the top.
- **No macros to save typing.** Macros only where a function cannot do the job.
- **No clever generics.** A concrete type until a second caller needs another.
- **A fix for a bug arrives with the test that would have caught it.**

### Glossary

| Word | Means |
|---|---|
| entry | One name in one folder: a file, a folder or a link. A file with two hard links is two entries |
| name | The last path component, without its folder |
| root | A folder tree the user asked to index: a drive, a mount, a home folder |
| feed | The part that reports a root's changes, one per system |
| listing | The names in one folder at one moment, as `live.rs` gets them |
| source | Term of the proposal, not in the code: code that reports entries and changes for a root |
| event | One change reported by a feed: a hint to look at the disk |
| cursor | Term of the proposal, not in the code: a source's position in its change feed, saved so it can resume |
| block | Up to 512 neighbouring entries of the compact index, in path order. A change rewrites one block |
| snapshot | A copy of the list of blocks: the index as it was at one moment, while changes go on |
| packing | Writing the blocks anew, full and without spare room, to give memory back |
| base | Term of the earlier proposal, replaced by blocks: the immutable, memory-mapped part of the index |
| delta | The same: changes applied since the base was written |
| merge | The same: folding the delta into a new base |
| window | Term of the proposal, not in the code: the slice of results a client asked for: a row cap and a continuation token |
| generation | Term of the proposal, not in the code: a per-client counter; a newer query cancels work for an older one |

## 3. Dependencies

What the product and `xtask` use; `kojast-core` may use `serde` and `memchr` and nothing else. Adding one needs a line here saying why the standard library is not enough.

| Crate | Why |
|---|---|
| `serde`, `serde_json` | Protocol, `--json` output and the saved file. `xtask` uses `serde_json` only, `kojast-core` `serde` only (K77) |
| `rustix` | Linux system calls with safe wrappers |
| `windows-sys` | Windows system calls |
| `memchr` | SIMD byte and substring search, for the names of the compact index (`docs/decisions.md`, K46). `serde_json` already brings it. `kojast-core` only |

Considered, not used:

| Crate | Why it was considered |
|---|---|
| `memmap2` | Mapping the index file |
| `thiserror` | Error types without boilerplate |
| `proptest` (tests only) | Model-based tests |

Deliberately absent: an async runtime, a logging framework beyond a small leveled writer, a config language beyond TOML, a CLI framework until hand-parsing hurts.

## 4. Documentation

Few documents, each with one job, each kept true by a check where that is possible.

| Document | Job | Kept true by |
|---|---|---|
| `README.md` | What Kojast is, its state, how to try it | By review |
| `docs/architecture.md` | What is built | Changed in the pull request that changes the code |
| `docs/decisions.md` | Every decision, with its reason and what was rejected | Only ever added to |
| `docs/matches.md` | What "the index matches the disk" means | `xtask/src/decisions.rs` has its decisions; the fact tests it names |
| `docs/engineering.md` | This file | |
| `docs/verification.md` | The checks that exist, and what is planned | Changed with `xtask` |
| `bench/RESULTS.md` | Every figure of Kojast, and what was measured before the records | `cargo xtask bench-report --check` for the part made from records |
| `docs/platform-facts.md` | What the systems and their tools do | The fact test named in each line |
| `docs/lessons.md` | What was learned, each with its source | Added to after every step; wrong entries corrected in place |
| `reports/README.md` | Which report still holds | A line for each new report |
| `CHANGELOG.md`, `SECURITY.md` | What changed for a user; who can connect, and how to report a problem | By review |
| Rustdoc | How to call each public item | `missing_docs` |

Planned: `docs/protocol.md`, `docs/index-format.md`, `docs/usage.md`, each with a test that reads its examples, and `CONTRIBUTING.md`.

## 5. Working with agents

Most of the code will be written by agents working through a plan. What that requires:

- **Every task states a command that passes or fails.** "Looks right" is not a result.
- **`cargo xtask check` passes before a task is reported done**, and the report shows the last lines.
- **Agents start from `TRACKER.md`**, which says what to read for a task, and afterwards add what they learned to `docs/lessons.md` or `docs/platform-facts.md`.
- **GPL sources are for reading, never copying.** `anything`, `Anything`, `FSearch` and `Kerything` are GPL. Since phase three they are not opened at all (`TRACKER.md`). MIT code taken from Cardinal, Lokii or goz keeps its copyright notice in `THIRD_PARTY.md`.
- **A task changes one crate where it can.** A change to the live rules, the threads, the protocol or the index gets a second reader (`TRACKER.md`).
- **Elevated steps are batched into one script** and announced before the prompt appears; `sudo` is disabled on the development machine.
