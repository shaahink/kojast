# Chunk 3 (DK-C3): the engine, its typed client and the question's form

Written by the builder of the chunk, and kept current with each commit. Nothing here is green
unless a hosted run is named beside it.

## For whoever goes on (written 2027-01-01, at the check point of W39)

**Where the chunk stands.** W39 is one commit on `task/dk-c3`, `70becbc`, over `phase-4` at
`9477fb1` (DK-C1 is in it), in the draft pull request 150. **It is the check point: a second
reader reads it, and DK-E6 is pushed only when what they find is repaired.** A finding is
repaired in a new commit, `DK-C3: W39-fix, ...`; a pushed commit is never rewritten.
`task/dk-c3-wip` is an older copy of the same work in pieces and is of no use any more.

| What of W39 | State |
|---|---|
| `kojast search` and `kojast status` through the client | Done, in `70becbc` |
| The hosted checks of its commit | Green: the pull request's run 53099769243 (quick gate, both systems) and the window's check 53099769182; by hand on the same code the full gate and the integration tests 20 times ("W39" below) |
| Linux | Green on the hosted machines (full gate), and 20 rounds in the container |
| The new tests 20 times in a row on each system | Done: see "W39" below for which run did which tests |
| The lines against the 600 expected | Counted: see `tracker/phase-4/notes/DK-C3.md` |
| The second reader | **Not yet.** The orchestrator starts one |

**Next, in order:** (1) what the reader finds, each in a commit `DK-C3: W39-fix, ...`, test first;
(2) DK-E6, then DK-E2a, each its own commit with its tests from the red branch
(`git checkout task/dk-c3-red -- <file>` and take the test; the W39 tree left them out on
purpose), pushed alone, the hosted quick gate read before the next push and named here;
(3) before each push `git fetch origin`, a rebase only if nothing of the branch is pushed that
would be rewritten (so from now on: no rebase; the landing script rebases), and
`tools/outgoing.ps1`; (4) the chunk stops before DK27 and W39-2, which need chunk 2 landed.

**How to run things without the owner's machine.** The hosted runs stand in for nearly all of
it: `gh workflow run ci.yml --ref <a pushed branch> -f run=full-gate` is the full gate on both
systems, and `-f run=tests-20` the integration tests (`crates/kojast/tests/`) 20 times on both.
**The tests inside the crate (`src/serve/tests.rs`) are not in `tests-20`:** their 20 rounds are
run here, through `tools/slot.ps1`, on Windows as `cargo test --locked -p kojast --lib -- serve::
client::` and in the container with a build folder of this chunk's own,
`/build/kojast-user/target-dk-c3` (the command of `tracker/week-2.md`, "Running on both systems").
A round takes 9 s on Windows and 6 s in the container.

**Left for a `W39-fix` commit, with what the reader finds:** one line of the usage text is 104
wide where the others keep to 93 ("with --serve, kojast search and kojast status can ask it").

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

**What is where (as of W39):**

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

The commit: `70becbc`. Its tests were written first on `task/dk-c3-red` (`d7bed11`, hosted run
53095680016, red in 18 tests by name on both systems). W39 brings eleven of them green: the
six of `tests/client.rs`, the one of `kojast status`, and the four with a stand-in. The other
seven are DK-E6's (two) and DK-E2a's (five). **Two of the eleven differ in form from the red
branch,** the two of a deadline with a stand-in (below, "No test of a deadline"): they were
shown red again by a fault made by hand, and by nobody else yet.

**What a program gets from the library, all of it** (for the reader's question of B4):

| Name | What | Which command uses it |
|---|---|---|
| `Client::new`, `root`, `search`, `status` | Kept; holds no connection; one deadline for each question | `kojast search`, `kojast status` |
| `Question::new`, `limit`, `view`, `sort`, `problems`; `query` | The builder; `query` gives the same question for a saved index | `kojast search`, with and without `--saved` |
| `Answered<T>`: `engine`, `line`, `passed_over`, `read` | The first line, the engine's own line, who was passed over, the typed answer | `--json` prints `line`; the text for people is made from `read` and `engine` |
| `Unanswered`: `why`, `passed_over`; `Why` (`NoEngine`, `WhichRoot`, `Refused`, `TimedOut`, `Failed`; not to be matched in full) | Why there is no answer | The exit codes 3, 2 and 1 and the hints of both commands |
| `Refused`: `words`, `code`; `Code` (`TooLarge`, `Busy`; not to be matched in full) | An error line of the engine | The words are printed. **The `code` is printed by no command:** it has been in the protocol since W26d1, the library now gives it out as a type, and `tests/client.rs` reads it |
| `Hello`: `watching`, `resolved`, `protocol`, `version` | The engine's first line | `kojast status` prints all four |
| `Report`: `trust`, `entries`, `marker`, `events`, `lost`, `version`, `protocol`; `to_text` | The status | `kojast status` prints all of them |
| `Reply`: `trust`, `total`, `is_truncated`, `view`, `hidden`, `rows` | A search's answer, read by methods where the fields were kept to the library | `kojast search` prints all of them |

Nothing is there for the window alone. No `#[non_exhaustive]` is on `Query` or `Kind` (W39-2).
`ask`, `Asked` and `NotAnswered` are as they were for who calls them; what changed is that a
deadline leaves no thread, and that its words are now "no answer from the engine: its answer was
not whole in time" (or what else was waited for) in `NotAnswered::Failed`.

**How a deadline ends.** One `Instant` is made when the question begins and is handed to every
step. Looking for the engine: a loop with a pause of 5 ms that asks the clock. Connecting: on
Windows the open of a pipe never waits (all places taken is `ResourceBusy`, tried again); on
Linux the socket never waits, so a full queue is `EAGAIN` and not a wait without end
(`a_socket_that_never_waits_is_told_at_once_that_the_queue_is_full`). Reading and writing: on
Windows the client's end is opened for overlapped use and each call waits for its result until
the time, then cancels it and waits until it has ended
(`the_clients_end_of_a_pipe_stops_waiting_at_its_time_too`); on Linux `poll` with what is left
of the time. Past the time `Lines::next` gives `Why::TimedOut` and drops what had come of the
line; the connection is closed when the call returns, since nothing else holds it, and the
engine sees its client go. An engine that ends first is `Why::Failed`, "ended the connection
too early".

**Its tests, by name.**

- `tests/client.rs`, a crate outside the library, with a real engine on a thread:
  `a_question_made_by_the_builder_is_answered_and_read_by_methods`,
  `the_status_is_read_by_methods_and_names_as_many_problems_as_are_wanted`,
  `an_error_of_the_engine_is_told_by_its_code`,
  `no_engine_and_several_engines_are_told_apart_and_name_what_is_served`,
  `whatever_the_deadline_an_answer_is_whole_or_there_is_none`,
  `nine_clients_at_once_are_all_answered`.
- `src/serve/tests.rs`, with a stand-in for the engine:
  `a_deadline_that_passes_while_the_engine_still_writes_is_an_error_and_no_answer`,
  `a_silent_engine_costs_a_client_its_deadline_and_no_more`,
  `a_client_takes_no_cut_answer_for_a_whole_one`,
  `an_error_is_read_with_its_code_and_one_not_known_is_none`.
- `src/client.rs`: `an_error_that_does_not_say_why_is_still_an_error` (moved from `main.rs`),
  `nothing_of_the_client_starts_a_thread`.
- `tests/serve.rs`: `status_prints_the_state_the_entries_and_the_version`.
- The two fact tests named above, in `tests/serve_facts.rs`.

**No test of a deadline depends on the machine's speed.** The two with a stand-in first let it
do all it does (it says so over a channel), and only then begin a time of 50 ms for the one
step that is to be late; they ask through `reach` and `Lines`, which is what `Client` does,
because a `Client` begins its time itself. Before, they gave a `Client` 300 ms for all of it,
and a machine that stood still for that long before the stand-in had spoken would have failed
them. The test with the real engine takes either outcome for a short time, and only a time of
nothing must be late.

**Shown red by a fault made by hand** (Windows, locally): with a line that is not whole by its
time given out in `Lines::next`, the first two stand-in tests and
`whatever_the_deadline_an_answer_is_whole_or_there_is_none` are red ("a part was taken for an
answer"); with a thread started in `client/reach.rs`, `nothing_of_the_client_starts_a_thread`.
Neither fault is kept as a variant: they guard no rule of `live.rs` or of the index.

**What ran, and how often.**

| Where | What | Result |
|---|---|---|
| Hosted, by hand, on the code before the last change to the tests (`4e78dae`) | Full gate, run 53097818008 | Green on both systems; Linux 196 tests in the library, `tests/client.rs` 6, the Linux fact test among `serve_facts` |
| The same | `tests-20`, run 53097821439: the integration tests 20 times | Green on both systems |
| Hosted, by hand, on the same code as `70becbc` under `crates/` and `xtask/` (`c1dac33`) | Full gate, run 53099330236; `tests-20`, run 53099333641 | Green on both systems, both runs |
| Hosted, the pull request's runs of `70becbc` | The quick gate on both systems, run 53099769243; the window's check with its job for every commit, run 53099769182 | Green, both |
| Windows, locally | Format, the linter over the workspace, `serve::` and `client::` of the library (34 tests) 20 times in a row, `tests/client.rs` once | Green, 20 of 20 |
| Linux, in the container | `serve::` and `client::` of the library (34 tests) 20 times in a row | Green, 20 of 20 |

**Differs from the plan.** `serve/windows_calls.rs` is not changed: its calls already take any
pipe end opened for overlapped use. Files the plan's list for W39 does not name, each because
the change could not stay out: `serve.rs` (it asks the engine that holds a place through
`client/reach.rs`, where the engine's file now is), `snapshot.rs` (two lines: the version and
the protocol of a `Report` can be missing when it is read), `channel.rs` (a comment),
`serve/tests.rs` and `tests/serve_facts.rs` with `docs/platform-facts.md` (the tests of the
client against a stand-in, and the two facts the client rests on), `xtask/tests/rules.rs` (one
line: `tests/client.rs` has a cfg), `README.md` (one line names `kojast status`).

## DK-E6

Not begun.

## DK-E2a

Not begun.
