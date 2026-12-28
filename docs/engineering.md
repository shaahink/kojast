# Kojast engineering rules

How the code is written, reviewed and documented. Each rule names the check that enforces it; a rule nothing enforces is listed under "By review" and kept short.

Status: proposed on 2026-12-28.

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

## 2. Code rules

### Enforced by `cargo xtask check`

| Rule | Check |
|---|---|
| Formatting is `rustfmt` defaults | `cargo fmt --check` |
| No warnings | `cargo clippy --workspace --all-targets -- -D warnings` |
| No `unwrap`, `expect`, `panic!`, `todo!` or `dbg!` outside tests | Workspace clippy lints, already in `Cargo.toml` |
| No `unsafe` outside files named in an allow-list | `unsafe_code = "deny"` at workspace level; each exception is a file-level `allow` with a reason, and the list is checked |
| Every `unsafe` block has a `// SAFETY:` comment | `clippy::undocumented_unsafe_blocks` |
| Public items are documented | `missing_docs` |
| Tests pass | `cargo test --workspace` |
| Licences are MIT, Apache-2.0, BSD, ISC, Zlib or Unicode; no GPL | `cargo deny check` |
| `kojast-core` has no OS dependency | A test that reads its dependency tree |
| `cfg(target_os)` only where allowed | A text check over the source tree |
| Docs do not drift | Section 4 |

`cargo xtask check` is the single gate. CI runs exactly that command on Windows, Linux and macOS, and so does anyone, human or agent, before saying a task is done.

### By review

- **A file opens with a comment saying what it is for** and what it deliberately leaves out.
- **Names come from the glossary** below. One concept, one word.
- **Functions fit on a screen.** A longer one needs a reason in its comment.
- **Comments say why, not what.** A measured reason cites `knowledge.md`.
- **Errors are typed in libraries** (`thiserror`) and carry what the caller needs to act. Binaries add context at the top.
- **No macros to save typing.** Macros only where a function cannot do the job.
- **No clever generics.** A concrete type until a second caller needs another.
- **A fix for a bug arrives with the test that would have caught it.**

### Glossary

| Word | Means |
|---|---|
| entry | One name in one folder: a file, a folder or a link. A file with two hard links is two entries |
| name | The last path component, without its folder |
| root | A folder tree the user asked to index: a drive, a mount, a home folder |
| source | Code that reports entries and changes for a root |
| event | One change reported by a source |
| cursor | A source's position in its change feed, saved so it can resume |
| base | The immutable, memory-mapped part of the index |
| delta | Changes applied since the base was written |
| merge | Folding the delta into a new base |
| window | The slice of results a client asked for: a row cap and a continuation token |
| generation | A per-client counter; a newer query cancels work for an older one |

## 3. Dependencies

Starting set. Adding one needs a line here saying why the standard library is not enough.

| Crate | Why |
|---|---|
| `memchr` | SIMD byte and substring search |
| `memmap2` | Mapping the index file; the one place `unsafe` is expected in the core's caller |
| `serde`, `serde_json` | Protocol and `--json` output |
| `thiserror` | Error types without boilerplate |
| `rustix` | Linux and macOS system calls with safe wrappers |
| `windows-sys` | Windows system calls |
| `proptest` (tests only) | Model-based tests |

Deliberately absent: an async runtime, a logging framework beyond a small leveled writer, a config language beyond TOML, a CLI framework until hand-parsing hurts.

## 4. Documentation

Few documents, each with one job, each kept true by a check where that is possible.

| Document | Job | Kept true by |
|---|---|---|
| `README.md` | What Kojast is, its state, how to try it | Every number links to an eval result |
| `docs/architecture.md` | System design and the decision table | Updated in the same change that alters a decision |
| `docs/engineering.md` | This file | |
| `docs/verification.md` | How correctness and performance are checked | Budgets are read from `eval/budgets.toml`, not copied |
| `docs/knowledge.md` | Measurements and lessons from research and from building | Appended after every step; wrong entries corrected in place |
| `docs/protocol.md` (with step 5) | The wire protocol | A test parses every JSON example in the file and round-trips it |
| `docs/index-format.md` (with step 2) | The index file layout | A test reads the documented offsets against a built file |
| `docs/usage.md` (with step 1) | Query syntax and commands | A test runs every example query; CLI help is compared with a stored copy |
| Rustdoc | How to call each public item | `missing_docs`; examples run as doctests |
| `CONTRIBUTING.md` (before going public) | How to build, check and send a change | |

A decision gets a row in the architecture decision table with its reason and what would reopen it. There is no separate folder of decision records until that table outgrows one screen.

## 5. Working with agents

Most of the code will be written by agents working through a plan. What that requires:

- **Every task states a command that passes or fails.** "Looks right" is not a result.
- **`cargo xtask check` passes before a task is reported done**, and the report shows the output.
- **Agents read `docs/knowledge.md` and the relevant section of `docs/architecture.md` first**, and add what they learned to `knowledge.md` afterwards.
- **GPL sources are for reading, never copying.** `anything`, `Anything`, `FSearch` and `Kerything` are GPL. MIT code taken from Cardinal, Lokii or goz keeps its copyright notice in `THIRD_PARTY.md`.
- **A task changes one crate where it can.** A change to the `Source` trait or the event types is its own task, reviewed by a person.
- **Elevated steps are batched into one script** and announced before the prompt appears; `sudo` is disabled on the development machine.
