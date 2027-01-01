# Chunk 3 (DK-C3): the engine, its typed client and the question's form

Written by the builder of the chunk, and kept current with each commit. Nothing here is green
unless a hosted run is named beside it.

## For whoever goes on (written 2027-01-01, when the builder's session was ended)

**Nothing may be pushed to `task/dk-c3` that is not green.** The red run is read by the
orchestrator (hosted run 53095680016 of `d7bed11` on `task/dk-c3-red`, pull request 148: the same
18 tests red on both systems, no failure to compile, nothing else red), so pushing is allowed once
a commit is clean. The work in progress is on `task/dk-c3-wip`, which is only a copy so that it is
not on one disk alone: it is not the branch that lands, and it has no pull request.

**Where W39 stands.** `task/dk-c3-wip` is `phase-4` at `8e30bea` and four commits: the notes, two
of work in progress, and a last one that holds what was not checked yet. Before the first push to
`task/dk-c3` they become one commit, `DK-C3: W39, ...`.

| What | State |
|---|---|
| The client (`client.rs`, `client/reach.rs`, `client/unanswered.rs`), no thread in it | Written. Ran green on Windows, locally, before the last changes: `tests/client.rs` 6 of 6, `serve::` in the crate 32 of 32 with the 4 new ones, `tests/serve.rs` 14 of 14, `tests/serve_facts.rs` 10 of 10 with the new fact |
| `kojast status`, and `kojast search` through the client (`main.rs`, `answer.rs`) | Written. `status_prints_the_state_the_entries_and_the_version` was green on Windows, locally, before the last changes |
| The last changes: one `Question` in `main.rs` for the engine and the saved index; `reach::ask`; `client/unanswered.rs` cut out of `client.rs`; the documents and the README | Checked on Windows, locally, after this head was first written: the run that had been started ended with the format check, the linter over the workspace and all tests of `kojast` and `xtask` green (the library 187, `tests/client.rs` 6, `tests/serve.rs` 14, `tests/serve_facts.rs` 10, the rules 10, the citations 4). It ran the code of commit `2d57fa6`; only these notes changed after it began. No hosted run has seen it |
| Linux | **Nothing of W39 has run on Linux**, not even the linter (only the red branch was linted in the container). `serve/linux.rs` connects by `rustix` with a socket that never waits; the fact test `a_socket_that_never_waits_is_told_at_once_that_the_queue_is_full` has never run, and its count of 2 in the queue is what the kernel's code says, not yet seen |
| The new tests 20 times in a row on each system | Not done |
| The lines against the 600 expected | Not counted. `git diff --stat 8e30bea -- crates/kojast/src ':!crates/kojast/src/serve/tests.rs'` is the place to begin; `ask.rs` lost some 310 |
| The draft pull request of `task/dk-c3` | Not opened: nothing is pushed there |
| The W39 part of these notes, and the block in `tracker/phase-4/notes/DK-C3.md` | Not written beyond this head |

**Next, in order:** (1) lint and all tests on Windows through `tools/slot.ps1`, again if anything was changed; (2) the same for
Linux in the gate's container (`tools/gate.ps1 -System linux -Quick`), and repair what the fact
test shows; (3) the tests of `rules.rs` and `citations.rs` in `xtask`: comments name fact tests in
backticks, and `tests/client.rs` is on the list of files with a cfg; (4) the new tests 20 times on
each system; (5) one commit, `tools/outgoing.ps1`, push to `task/dk-c3`, the draft pull request
`DK-C3: the engine, its typed client and the question's form`, the hosted quick gate; (6) the
check point to the orchestrator: the public surface as a list, what is for the window alone, how a
deadline ends on each system, the lines; a second reader reads there. Then DK-E6 and DK-E2a, each
its own commit, with their tests from the red branch (`git checkout task/dk-c3-red -- <file>` and
take the test; the W39 tree left them out on purpose).

**What W39 left out of the red branch's skeleton on purpose,** to come back with their tasks:
`Report::process`, `scan_began`, `scan_ms` and their tests (DK-E6); `Reply::read`, `HowRead`,
`Code::Unsupported`, and the tests of the signs, of `read` and of protocol 2 (DK-E2a).

**Why `the_same_sign_in_quotes_is_searched_as_letters` is red on today's code,** though it reads
like something that holds already: it does hold. Today's engine takes what stands in quotes as
one word of plain letters, so `"!important"` finds the file and the totals are right. The test is
red at its first text for one reason only: it also wants `read.words` in the answer, a field that
DK-E2a adds (in the red log: left `Null`, right `["!important"]`). Its own subject is shown red by
DK-E2a's deliberate fault, "a sign inside quotes is refused".

**What `kojast status` prints** (so that no field is for the window alone): the state and the
entries; complete or partial with the reasons and the paths; the root as typed and as on the
disk (from the engine's first line); events applied, what waits, how often events were lost; the
last marker; the engine's version and protocol. With `--json`, the engine's own line. What the
command line does not print: the `code` of an error, only its words; a program reads it from
`Why::Refused`.

## For the next chunk

**What is where (as W39 is being built; corrected when it is pushed):**

- `crates/kojast/src/client.rs`: what a program uses. `Client` (kept; holds no connection),
  `Question` (a builder), `Answered<T>` (the engine's first line, its own line of the answer, and
  `read()` for the typed form), `Unanswered` and `Why` (no engine, which root, refused with a
  `Code`, timed out, failed).
- `crates/kojast/src/client/reach.rs`: finding an engine and talking to it, on the thread that
  asks: the engine's file, the connection, the first line, one line read whole by a deadline.
- `crates/kojast/src/ask.rs`: only the form of 0.1.0 (`ask`, `Asked`, `NotAnswered`), a thin layer
  over `reach.rs`. The window uses it until DK27; W39-2 decides what becomes of it.
- `crates/kojast/src/serve/windows.rs`, `serve/linux.rs`: the client's end of the channel is a
  type with `read` and `write` that take a deadline, as the engine's end has had.
- The types of the answers (`Hello`, `Reply`, `Report`, `Code`) are in `protocol.rs`: one type for
  both sides, read by methods.

**What a newcomer would get wrong:**

- A client does not keep a connection. The engine answers one question for each connection.
- `Answered::line()` is the engine's own line; `kojast search --json` prints it unchanged. Typing
  costs nothing unless `read()` is called.
- An error line of the engine is never an `Answered`: it is `Why::Refused`, with the words and the
  code. A code that this program does not know reads as none.
- Until W39-2 no engine commit may add a field to `kojast::Query` or a case to an enum the window
  matches (`NotAnswered`, `Kind`). That is why the client has its own error type.

**Decided before any code, and why:**

| What | Why |
|---|---|
| No thread in the client at all; every wait ends by the system's own call | A thread that waits is what the old `ask` could leave behind. Windows: the client's end of the pipe is opened for overlapped use and read with the calls the engine already has (`serve/windows_calls.rs`). Linux: a socket that never waits, and `poll`. No new dependency |
| A deadline that passes is `Why::TimedOut`, whatever had come | A part of a line is never given out, so rows that look like a whole answer cannot come of it. The connection is closed; the engine sees its client go |
| `Answered<T>` keeps the line and reads it when asked | `kojast search --json`, and any program that passes the line on, pays nothing for types |
| A new error type, not new cases of `NotAnswered` | The window matches `NotAnswered`; B3 |
| `Question` wraps the request as it is written on the line | No second list of fields to keep the same |
| No call for the first line alone | Nothing on the command line would use it (B4); every answer carries it |

## W39

Not pushed yet. Differs from the plan so far: `serve/windows_calls.rs` is not changed (its calls
already take any pipe end opened for overlapped use); `README.md` names `kojast status` in one
line, which the plan does not list; `xtask/tests/rules.rs` lists `tests/client.rs` (one line).
`serve.rs` asks the engine that holds a place through `client/reach.rs`, not through `ask`.
New fact tests: `the_clients_end_of_a_pipe_stops_waiting_at_its_time_too` (Windows, seen green
locally), `a_socket_that_never_waits_is_told_at_once_that_the_queue_is_full` (Linux, not run yet).

## DK-E6

Not begun.

## DK-E2a

Not begun.
