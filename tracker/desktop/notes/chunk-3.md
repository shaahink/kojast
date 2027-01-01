# Chunk 3 (DK-C3): the engine, its typed client and the question's form

Written by the builder of the chunk, and kept current with each commit. Nothing here is green
unless a hosted run is named beside it.

## For whoever goes on (written 2027-01-01, after DK-E6; DK-E2a is next, for a fresh builder)

**Where the chunk stands.** On `task/dk-c3`, over `phase-4` at `9477fb1`, in the draft pull
request 150: W39 (`70becbc`), four repairs of what its second reader found (`67eb5eb`,
`383fa0e`, `1da8876`, `cfb8382`; "W39-fix" below), and DK-E6 (`f7101fd`). The reader's second
look said **holds** at `e5c66b1`; its three small points are `cfb8382`. A finding is repaired in
a new commit, `DK-C3: W39-fix, ...`; a pushed commit is never rewritten. `task/dk-c3-wip` is an
older copy of W39 in pieces and is of no use any more.

| What | State |
|---|---|
| W39: `kojast search` and `kojast status` through the client | Done, `70becbc`; read twice, `holds` |
| The reader's findings, both looks | Repaired, each with a test seen red: "W39-fix" below. **Two things are said and not repaired:** a root that a person types on Windows is resolved on the disk (X-DK-C3-5), and a folder of engines on a share that does not answer is still told as "no engine" (X-DK-C3-6) |
| DK-E6: `status` names the process and the scan's times | Done, `f7101fd`: "DK-E6" below |
| DK-E2a: the parser, `read`, `unsupported`, protocol 2 | **Not begun.** What is known for it: "DK-E2a" below |
| The lines outside tests | `tracker/phase-4/notes/DK-C3.md`: 1,236 for the chunk so far, of 1,080 expected; the stop line for the chunk is 2,160, and for W39 with its repairs 1,300 (it has 1,169) |
| `tracker/phase-4/notes/DK-C3.md` | **At its forty lines.** A new row needs one taken out: X-DK-C3-2 goes when DK-E2a prints an error's `code` |

**Next, in order:** (1) DK-E2a, one commit with its tests from the red branch's first commit
(`git checkout d7bed11 -- <file>` into a scratch copy and take the test; the W39 tree left them
out on purpose), pushed alone, the hosted quick gate and the window's check read before the next
push and named here; (2) before each push `git fetch origin` and `tools/outgoing.ps1`; no
rebase, since the branch is pushed (the landing script rebases in its own clone; a trial merge
with `phase-4` at `ee54f77` had no conflict at `cfb8382`: `git merge-tree --write-tree
origin/phase-4 HEAD`); (3) a second reader reads DK-E2a before the chunk lands; (4) the chunk
stops before DK27 and W39-2, which need chunk 2 landed.

**The red branch, `task/dk-c3-red`, has three more commits over `d7bed11`:** the tree of W39 as
pushed, the red test of the first repair alone (`cdbba11`), and the same over `phase-4` as it
was then (`8719284`). Its pull request 148 cannot merge with `phase-4` any more, so it gets no
run of its own: a red commit is run there by hand, `gh workflow run ci.yml --ref
task/dk-c3-red -f run=full-gate`. **The red tests of DK-E2a are at `d7bed11`,** not at the head
of that branch, and were read red by the orchestrator (run 53095680016).

**How to run things without the owner's machine.** The hosted runs stand in for nearly all of
it: `gh workflow run ci.yml --ref <a pushed branch> -f run=full-gate` is the full gate on both
systems, and `-f run=tests-20` the integration tests (`crates/kojast/tests/`) 20 times on both.
**The tests inside the crate (`src/serve/tests.rs`) are not in `tests-20`:** their 20 rounds are
run here, through `tools/slot.ps1`, on Windows as `cargo test --locked -p kojast --lib -- serve::
client::` and in the container with a build folder of this chunk's own,
`/build/kojast-user/target-dk-c3` (the command of `tracker/week-2.md`, "Running on both systems").
A round takes 9 s on Windows and 6 s in the container.

**What W39 left out of the red branch's skeleton on purpose,** to come back with their tasks:
`Report::process`, `scan_began`, `scan_ms` and their tests (back with DK-E6, `f7101fd`);
`Reply::read`, `HowRead`, `Code::Unsupported`, and the tests of the signs, of `read` and of
protocol 2 (DK-E2a, still out).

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

**What the deadline does not end** (since the reader's first look this is said, where W39 said
"one deadline, for all of it"): a question to the disk about the root. See "W39-fix", 1.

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

## W39-fix

The second reader read W39 at `e51560e` and said `broken`, by its finding 1; its comment is on
pull request 150. Two commits repair it: `67eb5eb` (points 2 to 6) and `383fa0e` (point 1). A
third, `1da8876`, narrows the repair of point 1 by the orchestrator's ruling on it: only the root
as it is on the disk is found by its text. Every test below was seen red on Windows, locally,
with the line it guards taken out or turned by hand; the lines are as in `cfb8382`.

| # | What was found | Repaired by | The test | The line it guards |
|---|---|---|---|---|
| 1 | A question resolved its root on the disk before any deadline held: 21 s for a share that does not answer, with a deadline of 0 or of 1 s (the reader, Windows) | `383fa0e`, narrowed by `1da8876`: a root written as it is on the disk, which is how an engine's file names it, is found by its text and the disk is not asked (`named`, `client/reach.rs`). What is left is said, not bounded: see below | `a_root_that_an_engine_names_is_found_without_asking_the_disk_about_it`. **Red first on the hosted machines:** run 53103601471 of `8719284` on the red branch, by hand, red in this test and in no other, on both systems (the test then named the root both ways; since `1da8876` as it is on the disk alone) | `client/reach.rs:331`, the look by the text before the root is resolved |
| 1 | The ruling on that repair: the root as the engine's user wrote it is not to be found by its text | `1da8876` | `a_root_as_it_was_written_for_an_engine_is_asked_of_the_disk`. Red before the change, with the match against `watching` still in: "somebody is held up", at the test's limit of 60 s | `client/reach.rs:303`: only the file that has the name for the client's own words is looked at |
| 1 | The same, where that file is another root's (two roots with the same hash) | `1da8876` | `a_root_whose_file_is_another_roots_is_asked_of_the_disk` | `client/reach.rs:305`: `if engine.resolved == written` |
| 2 | The look at the clock between two reads had no test | `67eb5eb` | `a_client_whose_time_has_passed_reads_no_more_though_more_is_there` | `client/reach.rs:138` |
| 2 | The same before each write | `67eb5eb` | `a_client_whose_time_has_passed_sends_nothing` | `client/reach.rs:157` |
| 3 | The test that no thread is started did not look where the waiting is done | `67eb5eb`: it reads `client.rs`, `ask.rs`, `channel.rs`, every file under `client/` and `serve/` by listing them (not `serve/tests.rs`), and `folder_on_disk` of `walk.rs`; a code line may name a thread only as `use std::thread;` or `thread::sleep(` | `nothing_of_the_client_starts_a_thread` | Red with a thread started in `Client::read` of `serve/windows.rs`. It checks itself against `use crate::threads as t;` |
| 4 | `kojast status` without an engine advised `--saved`, which it refuses | `67eb5eb` | `status_prints_the_state_the_entries_and_the_version` | `main.rs:138` |
| 5 | A ninth client was told other things on the two systems | `67eb5eb`: a first line that is not whole in time adds "perhaps it has too many clients" | `a_silent_engine_costs_a_client_its_deadline_and_no_more`, and on Linux `a_client_too_many_waits_and_gives_up_by_itself` | `client/reach.rs:422` |
| 6 | `docs/architecture.md` said that `ask` uses `channel` | `67eb5eb` | | |

**The reader's second look** said `holds` at `e5c66b1`, with four points; `cfb8382` takes the
first three, and the fourth is left as the reader advises (the thread test looks for the
letters `thread` and `spawn`, so a call into a module that starts threads under another name
would pass; no such call is there).

| # | What was found | Repaired by | The test | The line it guards |
|---|---|---|---|---|
| 1 | "One wait the deadline does not end" was false: the folder of the engines is asked of the disk too (the reader: 21 s with that folder on a share that does not answer) | `cfb8382`: the head of `client/reach.rs`, `Client::new`, `ask`, and `docs/architecture.md` section 7 name both | | |
| 2 | In that case the client said "no engine is running" of a folder it could not look at: `exists()` makes "no" of every error | `cfb8382`: `try_exists`, its error told as `Failed`, "cannot look at". **This does not reach the reader's own case,** see below | `a_folder_that_cannot_be_looked_at_is_not_one_without_engines`, with a name that has a NUL in it. Red by hand with `exists()` back, and only by its words: the listing that followed gave `Failed`, "cannot list", of such a folder before too | `client/reach.rs:323` |
| 3 | "As it is on the disk" can be read as `C:\...` on Windows | `cfb8382`: half a sentence on `Client::new` and on `ask` | | |

**What `try_exists` does not repair** (X-DK-C3-6). For a folder on a machine that does not
answer, Windows gives the error 53, "The network path was not found", for the question and for
the listing alike [measured here, one run, an address that nobody has: the question took
21.05 s, the listing then none]. The standard library counts 53 as "not found", so `try_exists`
says "not there" as `exists` did, and the client still says "no engine is running", after the
system's 21 s. Only an error that is not "not found" is told as `Failed` now, and of those the
listing told already. To say of error 53 that the folder could not be reached needs the
system's own code, in `serve/windows.rs`; not done, and put to the orchestrator.

**What is left of finding 1, and is said and not repaired** (the orchestrator's rulings; the
decision row, K-DK-C3-5, is in `tracker/phase-4/notes/DK-C3.md`). A root that is not written as
it is on the disk has to be resolved, on the thread that asks, and the system takes its own
time for that. To give up earlier needs a thread, and none is started. `docs/architecture.md`
section 7, the heads of `client.rs` and `client/reach.rs`, `Client::new`, `ask` and `claim` say
so. `claim` asks for the root as it is on the disk, so it gets the repair for nothing when the
other engine's file already names the root; its code is not changed.

**Why only the root on the disk** (the ruling on `383fa0e`, which found also the root as it was
written for the engine). An engine answers for the folder it resolved and says so when that
folder goes (W30b, W30b-3). Of a link in the words it was given it promises nothing: with a link
turned since its start, a client that went by those words got the old folder's rows for a path
that now names another folder, under `complete` and `live`, where before W39 it got "no engine".
So such words are resolved on the disk again, as before W39. What the words of the root on the
disk still rest on: that the engine notices another folder put at its root's path, which on
Windows it does not yet (issue 115, W30b-4; X-DK-C3-4).

**Who the text helps, and who not.** It helps a program that names the root as the engine's
first line gave it (`Hello::resolved`), `claim`, and on Linux a person who writes the full path
of a folder with no link in it. **On Windows it does not help a person who types a root:** there
the root on the disk is in the `\\?\` form (`folder_on_disk`; code), which nobody types, so
`kojast status --root` for a share that does not answer is resolved first and waits the
system's time as before `383fa0e` (the reader's 21 s; not measured again). To take `C:\x` for
`\\?\C:\x` would compare words only. The orchestrator ruled it out for now (honest, then simpler, then
faster), and the reader sees no reason of honesty against that; it is a candidate for the
optimising round (X-DK-C3-5).

**How the file is found now.** The name of an engine's file is made of its root on the disk,
so `named` looks at the one file that has the name for the client's own words, and lists no
folder. Two engines cannot name the same root on the disk, since only one holds a file: the
test of `383fa0e` for two that name one root is gone with the line it guarded.

**Why the tests of point 2 use no engine that drips.** The reader proposed one. That its next
byte is always there before the client looks cannot be had without a clock: on Linux a read of
a socket that is empty for a moment ends the wait by itself, and the test would be green with
the look at the clock taken out. So the part of an answer lies ready, the time has passed
before the client asks, and afterwards the whole part must still be in the connection.

**Two tests that can pass without running what they name, and stay as they are.**
`whatever_the_deadline_an_answer_is_whole_or_there_is_none` may see no late answer but the one
with 0 ms: which outcome a short time gives is the machine's, and to ask for a late one would
let a clock decide. The late answer in the middle of a line is shown without a clock by
`a_deadline_that_passes_while_the_engine_still_writes_is_an_error_and_no_answer`.
`nine_clients_at_once_are_all_answered` does not show that nine were ever there together: a
crate outside the library cannot hold a place, only ask. That a client too many waits is shown
inside the crate, where places are held by hand: `a_ninth_client_waits_until_one_of_eight_in_line_is_refused`
and `a_client_too_many_waits_and_gives_up_by_itself`.

**What ran.**

| Where | What | Result |
|---|---|---|
| Hosted, the pull request's runs of `67eb5eb` | Quick gate 53104614203; the window's check 53104614196 | Green, both systems |
| Hosted, the pull request's runs of `383fa0e` | Quick gate 53105261871; the window's check 53105261794 | Green, both systems |
| Windows, locally, on each of the two commits | Format, the linter over the workspace, `serve::` and `client::` of the library 20 times in a row (36 tests, then 38), `tests/serve.rs`, `tests/client.rs`, the rules and the citations of `xtask` once | Green, 20 of 20 both times |
| Linux, in the container, on `383fa0e` | `serve::` and `client::` of the library 20 times in a row | Green, 20 of 20 (38 tests) |
| Hosted, the pull request's runs of `1da8876` | Quick gate 53108046651; the window's check 53108046639 | Green, both systems |
| Windows, locally, on `1da8876` | Format, the linter, `serve::` and `client::` of the library (39 tests), `tests/serve.rs`, `tests/client.rs`, the rules and the citations of `xtask` once; the 39 tests 20 times in a row on the same code before one comment line was added, which the rule `what_is_dropped_says_why` asked for (red once, locally, before any push) | Green, 20 of 20 |
| Linux, in the container, on `1da8876` | `serve::` and `client::` of the library 20 times in a row | Green, 20 of 20 (39 tests) |
| Hosted, the pull request's runs of `cfb8382` | Quick gate 53110268850; the window's check 53110268857 | Green, both systems |
| Windows, locally, on `cfb8382` | Format, the linter, `serve::` and `client::` of the library 20 times in a row (40 tests), `tests/serve.rs`, `tests/client.rs`, the rules and the citations once | Green, 20 of 20 |
| Linux, in the container, on `cfb8382` | Not run: the hosted Linux job ran its new test once | |
| Not run | The integration tests 20 times on the repaired code (`tests-20`): the repairs change one assertion of `tests/serve.rs` and no test of a connection there. The faults by hand were made on Windows only | |

## DK-E6

The commit: `f7101fd`. Its two tests come from the red branch (`d7bed11`, red there in the
hosted run 53095680016) as they were written.

**What it gives.** Three fields at the end of the answer to `status`, each left out of the line
when there is nothing to say, so an older client reads the line as before and the protocol's
number stays (`docs/versions.md`):

| Field | What | From where |
|---|---|---|
| `process` | The number of the engine's process | `std::process::id()` where the report is made (`snapshot.rs`) |
| `scan_began` | When the first scan began, in seconds since 1970 UTC | The clock when the owner of the index is made (`Watcher::new`, `engine.rs`) |
| `scan_ms` | How long the first scan took, in milliseconds. Absent while it runs | From that moment to the first state the owner publishes with everything listed (`publish`, `engine.rs`): the end is the moment an answer can be `live`, not the last listing |

`Report::process`, `scan_began`, `scan_ms` read them; `kojast status` prints `, process N` on
its line of the engine and a line `first scan: began 3 minutes ago, took 12 ms` (the age by the
asking machine's clock; no length while the scan runs, when the state says `scanning`). So
none is for the window alone. The first state of an engine, before its owner has published,
names the process and no time: a `status` in those first milliseconds has no `scan_began`.

**Differs from the plan.** `snapshot.rs` is not in DK-E6's list and gets seven lines: the
engine's only way into an answer is the state it publishes, and the report is made there. The
red branch's skeleton changed it too. `client.rs`, which the list names, needed nothing: a
`Report` is read by its own methods. Two tests in `engine.rs` that hold the bytes of an answer
now hold the three fields too, one with the times and one without.

| Test | The line it guards |
|---|---|
| `status_names_the_engines_process_and_the_times_of_its_scan` (`tests/serve.rs`): the engine's own answer, `kojast status --json` and the text for people | `snapshot.rs:99` to `101`; `engine.rs:273` and `277`; `answer.rs:196`, `203`, `206` |
| `the_status_names_the_engines_process_and_the_times_of_its_scan` (`tests/client.rs`): the three methods of `Report` | The same, read through the library |
| `each_answer_is_byte_for_byte_that_of_version_1`, `odd_names_and_a_complete_answer_are_byte_for_byte_those_of_version_1` (`engine.rs`) | The order and the names of the fields on the line, with and without the times |

No fault was made by hand for DK-E6: its tests were red on the red branch for want of the
fields. Nothing tests the text while a scan still runs (a line without its length).

| Where | What | Result |
|---|---|---|
| Hosted, the pull request's runs of `f7101fd` | Quick gate 53110899623; the window's check 53110899613 | Green, both systems |
| Windows, locally | Format, the linter, all tests of the library (194), `tests/serve.rs` (15), `tests/client.rs` (7), the rules and the citations, once | Green. Red once before the commit: the two tests of the bytes, and the rule `what_is_dropped_says_why` |
| Linux, locally | Not run: the hosted Linux job stands in | |

## DK-E2a

Not begun. What is known for whoever builds it:

- **The plan:** `tracker/desktop/plan.md`, "Chunk 3", DK-E2a, and the note N1,
  `reports/Design note, what a question can say.md`, which is built as written.
- **Its red tests,** at `d7bed11`: in `tests/serve.rs` `a_sign_that_is_not_built_is_refused_and_named`,
  `the_same_sign_in_quotes_is_searched_as_letters`, `an_answer_says_how_it_was_read`,
  `the_first_line_says_protocol_2`; in `tests/client.rs`
  `a_client_reads_how_the_text_was_read_and_that_a_sign_is_not_built`. The skeleton there has
  `Reply::read`, `HowRead` and `Code::Unsupported` with bodies that answer "not built".
- **`--json` passes an error's `code` on** (K-DK-C3-6, from the reader of W39): today it prints
  the words only, and `Refused::code` is printed by no command.
- **The window's hosted check must stay green at that commit:** a field of an answer and a code
  are added, which the window of chunk 1 passes over; `kojast::Query` and `kojast::request` are
  not changed. The protocol's number rises to 2 there, once.
- **The quick look** (plan, section 6) is owed on that commit. The owner's machine is in use:
  take it once, mark it rough and say so; no measuring on a quiet machine before the optimising
  round.
- **Two deliberate faults, seen red:** a sign inside quotes is refused; a word is listed in
  `read` that does not stand in a row's name.
- **A second reader reads it** before the chunk lands: it changes the protocol's number and the
  parser.
- **The two tests in `engine.rs` that hold the bytes of version 1** will need the number 2.
