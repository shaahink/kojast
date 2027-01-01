# Chunk 3 (DK-C3): the engine, its typed client and the question's form

Written by the builder of the chunk, and kept current with each commit. Nothing here is green
unless a hosted run is named beside it.

## For whoever goes on (written 2027-01-01, when the chunk was cut and made ready to land)

**Where the chunk stands.** On `task/dk-c3`, over `phase-4` at `9477fb1`, in the draft pull
request 150: W39 (`70becbc`), four repairs of what its second reader found (`67eb5eb`,
`383fa0e`, `1da8876`, `cfb8382`; "W39-fix" below), DK-E6 (`f7101fd`), DK-E2a (`bec34e2`) and
the repairs of what its reader found (`d92af24` to `58e8ae1`; "DK-E2a-fix" below). The second
look at W39 said **holds** at `e5c66b1`; its three small points are `cfb8382`. The reader of
DK-E2a said **holds** at `bec34e2`, and of its repairs at `58e8ae1`. A finding is repaired in
a new commit, `DK-C3: W39-fix, ...`; a pushed commit is never rewritten. `task/dk-c3-wip` is an
older copy of W39 in pieces and is of no use any more.

**The chunk is cut here by the run,** after DK-E2a and its repairs, and lands as it stands. Its
last two commits by the plan, DK27 and W39-2, become the task **DK-C3b,** cut from the head of
`phase-4` after this has landed (the plan's risk 15). Neither is begun.

| What | State |
|---|---|
| W39: `kojast search` and `kojast status` through the client | Done, `70becbc`; read twice, `holds` |
| The reader's findings, both looks | Repaired, each with a test seen red: "W39-fix" below. **Two things are said and not repaired:** a root that a person types on Windows is resolved on the disk, and waits 21 s if it is on a share that does not answer (X-DK-C3-5, issue 171), and a folder of engines on a share that does not answer is still told as "no engine" (X-DK-C3-6, issue 172) |
| DK-E6: `status` names the process and the scan's times | Done, `f7101fd`: "DK-E6" below |
| DK-E2a: the parser, `read`, `unsupported`, protocol 2 | Done, `bec34e2`; read twice, `holds` both times. Of the seven findings of the first look six are repaired, and the sentence of `docs/matches.md` that the second look found not quite true: "DK-E2a-fix" below. The seventh is the next row |
| The window's hosted check | Red from `bec34e2` to `ee6ec45` on the merge with `phase-4`, in one test, by the number 2 in one recorded picture. Chunk 2 (`b8d876d`) draws that line as a fixed word. Green on the merge with it at `48e20e3`: run 53151604432, all three jobs |
| The quick look's figures | Taken once, on a machine in use, and rough. Owed to the quiet round: issue 176 |
| The lines outside tests | `tracker/phase-4/notes/DK-C3.md`: 1,654 for the chunk, of 1,080 expected; the stop line for the chunk is 2,160. DK-E2a has 390 of 350 expected (its stop line is 700), and its repairs 28 |
| `tracker/phase-4/notes/DK-C3.md` | **At its forty lines.** A new row needs one taken out. The parser's own choices have no row there for that reason: "DK-E2a", "Decided" |

**Next:** this lands; then pull request 148, the red branch's, can be closed, since its tests are
all in here. Then DK-C3b, from the head of `phase-4`:

**What DK-C3b's builder needs to know** [read, `phase-4` at `b8d876d`; nothing of it was built]

*DK27, the window onto the client.* The plan's entry has the files. What of the library the window
uses today, and what takes its place:

| Today, under `desktop/src` | From the library |
|---|---|
| `query.rs`, `Want::line`: `kojast::request(&Query { .. })`, the struct built field by field | `Question::new(text).limit(..).view(..).sort(..).problems(1)`, given to `Client::search`. No line is made |
| `engine/status.rs`: the line for the status, written by hand | `Client::status(problems)` |
| `engine/answers.rs`, all of it: its own `Hello`, `Report`, `Found`, `Trust`, `State`, `Code`, `Refusal` | `Answered::engine()` for the first line, `Answered::read()` for a `Reply` or a `Report`, all read by methods; `Refused::code()` |
| `kojast::error_in` in `answers.rs` | An error is never an answer: it is `Why::Refused` |
| `kojast::ask` and `NotAnswered` in `engine/link.rs` (`served_roots`, and the first look for an engine) and `engine/link/served.rs` | `Client::new(folder, give_up).root(root)`, and `Unanswered::why()`, a `Why`. `NoEngine` and `WhichRoot` have the served roots, as now |
| `engine/link/own.rs` and `talk.rs`: the window's own engine is asked over its input | The same client, over the channel |

- **An engine that does not serve cannot be asked by the client.** With `--connect own`, or with no
  place for the record of engines, the window starts its engine without `--serve`, and that engine
  ends with its input. When every question goes over the channel it has to serve too, and then the
  end of its input is no longer its end: it must be ended by its process (`Stopper`). That is
  behaviour of chunk 2, and its tests say what it has to stay.
- **Another protocol has no case of its own** in `Why`: it is `Why::Failed`, with the words of
  `client/reach.rs`. The window looks for ` of the protocol and ` in them (`OF_ANOTHER` in
  `engine/link.rs`). `Why` is `#[non_exhaustive]`, so a case can be added without breaking anybody.
- **A deadline that passed is `Why::TimedOut`,** and no longer a `Failed` as in `NotAnswered`: the window's "a question
  went without an answer" comes of it, and its count of deadlines goes, since no thread is left.
- **The deadline is the client's, one for all its questions.** The window has two, 3 s to find an
  engine and 20 s for an answer, so it needs two clients. A `Client` holds no connection.
- **A root as the engine names it costs no question to the disk** (`Hello::resolved`). A root as
  it was typed is resolved first, and no deadline ends that (issue 171).
- **The exceptions in `desktop/tests/rules.rs` that go with it:** those that name DK27, and
  `FoundFields`, the struct with 17 fields. Those of DK25 and DK26 stay.

*W39-2, the old way is closed,* after DK27 and not before, or the window does not compile. Each
type gets `#[non_exhaustive]` or is no longer given out; which, is decided there, with the reader:

| Type | Why it is open today |
|---|---|
| `Query` (the core's `search.rs`) | Public fields and no constructor. The window builds it, and so do `kojast` itself (`answer.rs`) and its tests, `tests/acceptance.rs` among them. For a client `Question` has replaced it, and `Question::query` gives one out for a search of a saved index |
| `Kind` (`entry.rs`) | Matched in full by `desktop/src/view/look.rs`, which needs a fallback first |
| `Sort`, `View` | Chunk 4 adds orders |
| `State`, `Status`, `Reason` (`protocol.rs`) | The window has types of its own for them until DK27 and will match these after |
| `Trust`, `Taken`, `Problems`, `Problem`, `Row`, `Entry`: structs with public fields | Read by a client, and a field more stops whoever builds one. The window's tests build `Problems`, `Row` and `Entry` |
| `Unread` (the core's `question.rs`), in `Error::Query` | A third reason to refuse a text would break a full match |
| `ask`, `Asked`, `NotAnswered`, `request`, `error_in` | The form of 0.1.0. After DK27 nothing under `desktop/src` should need them; `engine/tests.rs` there asks with `ask` too |

`#[non_exhaustive]` binds other crates only, and `kojast` is one to `kojast-core`: what `kojast`
builds of the core's types has to be built by a function there. **Until W39-2 no engine commit adds
a field to `kojast::Query` or a case to an enum that the window matches.**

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
protocol 2 (back with DK-E2a). Nothing of the skeleton is out any more.

**Why `the_same_sign_in_quotes_is_searched_as_letters` was red on the red branch,** though it
reads like something that held already: it did hold. The engine before DK-E2a took what stands
in quotes as one word of plain letters, so `"!important"` found the file and the totals were
right. The test was red at its first text for one reason only: it also wants `read.words` in the
answer (in the red log: left `Null`, right `["!important"]`). Its own subject was shown red by
DK-E2a's deliberate fault, "a sign inside quotes is refused" ("DK-E2a" below).

**What `kojast status` prints** (so that no field is for the window alone): the state and the
entries; complete or partial with the reasons and the paths; the root as typed and as on the
disk (from the engine's first line); events applied, what waits, how often events were lost; the
last marker; the engine's version and protocol. With `--json`, the engine's own line. Since
DK-E2a `--json` also passes an error of the engine on with its `code`, as one line of JSON on
the error output before the words; without `--json` there are the words only.

## For the next chunk

**How a term is added to the parser and to `read` (as of DK-E2a), place by place.** After
DK-E2a every form of the design note is told apart and refused by name, so a form that is built
changes these and nothing else:

1. `crates/kojast-core/src/question.rs`, `not_a_word`: the branch that refuses it. The rules are
   tried in the order that `docs/matches.md` gives, and the order is part of them (a full path
   first, then a word with a colon, whose value may hold a sign, then `*.ending`, the signs, a
   separator). A built form returns what it read there and not a `NotBuilt`; its row leaves
   `FORMS` (or `SIGNS`) when nothing of it is refused any more.
2. The same file, `HowRead`: a new field, with `#[serde(default, skip_serializing_if = ...)]`, so
   that a text which does not name it leaves it out of the line and an older client passes it
   over; a method that reads it (B3: no public field); and `read`, which fills it.
3. `crates/kojast-core/src/search.rs`, `Wanted::new`: it calls `question::read` once and keeps
   the `HowRead` (`Wanted::read`). What the search needs of a new part is taken from it here.
   `words.rs` (`looked_for`) is only about words: which of those named are looked for.
4. `crates/kojast/src/protocol.rs`: nothing for a new part, since `Answer`, `AnswerWith` and
   `Reply` carry the whole `HowRead`, before `results`. A new code is a case of `Code`, a row of
   `Code::ALL` and of `Refusal::code`; `a_client_reads_how_the_text_was_read_and_that_a_sign_is_not_built`
   (`tests/client.rs`) reads the newest.
5. `crates/kojast/src/answer.rs`, `Reply::to_text`: the line `read as: ...` for people, after the
   rows. The JSON needs nothing.
6. `crates/kojast/src/main.rs`: the usage, which names what is not built.
7. The tests that hold the refused texts, each of which loses the text that is built and gains
   its answer: in `question.rs` the tables of the five tests of refusals and
   `every_word_that_is_named_stands_in_the_name_of_every_row`; `tests/watch.rs`,
   `what_is_not_built_is_an_error_with_its_code_and_in_quotes_it_is_letters` (the bytes of each
   error); `tests/acceptance.rs`, `a_saved_index_refuses_what_is_not_built_and_says_how_it_read_the_rest`;
   `tests/serve.rs` and `tests/client.rs`, which use the sign `|` and stay as they are until "or"
   is built.
8. The documents: the table of `docs/matches.md` ("Today"), `docs/architecture.md` section 6 (the
   row `read`) and section 7 (the row `unsupported`), the usage. `docs/versions.md` only after a
   release (its section "Protocol 2").

**Where the fixed questions live.** Three lists, and a new form wants a text in each:

- `xtask/src/shadow.rs`, `TEXTS` (twelve; with the orders, views and limits 48 questions, a count
  that `docs/verification.md` names). Churn in shadow mode and `cargo xtask shadow` ask them, and
  the map and the blocks must agree on each. The last text is a sign in quotes.
- `xtask/src/watcher.rs`, `misread`, which `Watcher::found` calls for every answer it reads: the
  answer must have `read`, and no word of `read.words` may be missing from the name of a row.
  **What a new part of `read` promises of each row is checked here.**
- `crates/kojast-core/src/blocks/check.rs`, `TEXTS`, and `check/made_up.rs` (`fixed_questions`,
  `some_text`): the blocks against the map, in the core's own tests. `some_text` cuts its texts
  out of made-up names, which hold signs; a part that would be refused is put in quotes.

**Where the deliberate faults live.** The gate's faulted steps are features of the `kojast` crate
that `xtask/src/check.rs` builds and runs (`churn::features`); they guard the live rules and the
index. **DK-E2a's faults are not among them:** they were made by hand, seen red and taken back,
and "DK-E2a" below names each line and the tests that went red. A form of chunk 4 whose fault is
in how the index is searched may want a feature; one in the parser does not need one, since the
core's tests see it in a second.

**What the client gives out since DK-E2a,** beyond the list below: `Reply::read()`, which is
`None` for an engine that does not say it and otherwise a `HowRead` with `words()`;
`Code::Unsupported`; `Refused::line()`, the error as a line of JSON with its code, which
`kojast search --json` and `kojast status --json` print; and the types `HowRead`, `Unread` and
`NotBuilt` (what `Error::Query` holds for a search of a saved index). `kojast::Query` and
`kojast::request` are as they were.

**The medians of the quick look:** under "DK-E2a" below, "The quick look", with how rough they
are: the plain searches are 7 to 18 in a hundred slower than at the chunk's start, once, on a
machine in use; under the fifth that stops a merge, and the cause is not named.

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

One commit, `bec34e2`; its hosted runs are in the table at the end of this part. The design note N1 is built as written for its rules of reading 2 and 3; rule 1 (a
folder) and the forms are told apart and refused by name.

**What it gives.**

- **One parser, in the core** (`question.rs`), for the engine and for a saved index alike. A text
  is split into terms; a term is a word or it is refused. `docs/matches.md` has the rules as a
  table, in the order in which they are tried.
- **`read` in every answer to a search,** before `results`: `{"words":[...]}`, and `{}` for a
  text that names nothing. The words are in lower case, the longest first, none twice, and also
  those that stand within another. `kojast search` prints `read as: "readme" "e"` after the rows.
- **The error code `unsupported`,** with words that name what is not built: `| (or) is not
  built; in quotes it is looked for as letters`, `ext: (an ending) is not built; ...`, `regex: is
  not built; ...`, `below a folder is not built: /srv/dir`.
- **Protocol 2.** `kojast --version`, the first line, the engine's file and `status` say 2.
- **`--json` passes an engine's error on** (K-DK-C3-6): one line of JSON with the `code` on the
  error output, before the line in words; nothing on the output.

**Decided, beyond what N1 says.** These have no row in `tracker/phase-4/notes/DK-C3.md`, which
is at its forty lines; `docs/matches.md` states each as a rule.

| What | Why | Rejected |
|---|---|---|
| The rules are the same on every system. A full path is known by its form alone: it begins with `/`, with two backslashes, or with an ASCII letter, a colon and a separator | A text reads the same for every engine and every client, and the parser stays without a question to the system. The cost: on Linux a file whose own name begins like `c:\` (a backslash is a letter of a name there) cannot be asked for by that beginning, in quotes or out of them; its other letters find it | Rules by the engine's system |
| Without quotes `c:` alone is a drive, so a folder. In quotes it is two letters. `c:x` is the word `c` with a colon and is refused as `c:` | N1: a drive is the one exception of rule 2, and quotes make letters of all but a full path | To take `c:x` for a path |
| "A letter" before a colon is a letter of any script; the letter of a drive is ASCII | A word with a colon in another script is as little meant as letters as `regex:`. Systems name drives `a` to `z` | ASCII for both |
| A colon makes a rule only after a word that stands at the start of the term: `12:30`, `a_b:c` and `.ext:rs` are words | N1's rule 2 as written | To refuse every colon, which would refuse times of day in names |
| The refusal names the first sign of a term, and for a word with a colon only that word, whatever follows: `size:>1mb` names `size:` | One thing to put into quotes is named; the order of the rules makes it the right one | To name every sign |
| `HowRead` is one type, made in the core and given out by the library: the engine writes it and a client reads it | No second list of its parts | A type for each side |
| `--json` prints the passed-on error on the error output, and the words after it | The output of a failed command stays empty, which the red test asks; a person who reads the screen still gets the words | The JSON alone; the JSON on the output |

**Differs from the plan.**

- **Files that the plan's list does not name,** each needed by the change and none under
  `desktop/`: `crates/kojast-core/src/lib.rs` and `crates/kojast/src/lib.rs` (the new module, and
  the three types given out); `crates/kojast/src/error.rs` (`Error::Query` holds `Unread` and not
  `TooManyWords`, since a search of a saved index now has two reasons to refuse a text);
  `crates/kojast/src/client/unanswered.rs` (`Refused::line`; the list names `client.rs`, which
  needed nothing); `crates/kojast/src/engine.rs` (tests only: the two tests of the bytes hold
  `read` and the number 2; their names, which the window's comments cite, are kept);
  `crates/kojast/tests/client.rs` and `tests/acceptance.rs` (tests); `xtask/src/watcher.rs` and
  `xtask/src/shadow.rs` ("the fixed questions of `xtask`"); `crates/kojast-core/src/blocks/check/made_up.rs`
  (tests only: its made-up texts held signs outside quotes, which are refused now);
  `docs/verification.md` (48 questions and twelve texts, and what `misread` checks); one row of
  the parts table in `docs/architecture.md`, section 3.
- **The deliberate faults are made by hand** and are no features of the crate (above, "Where the
  deliberate faults live").
- **A search of a saved index refuses the same texts with the same words, and gives no code:**
  it asks no engine, so there is no line to pass on; `--json` prints the words there.
- **`tests/serve.rs`: two older tests follow the change.** `another_process_gets_the_answer_that_standard_input_gives`
  expects the line `read as:` in the text; `an_answer_too_large_says_how_else_to_get_it_as_in_version_1`
  expects, with `--json`, the passed-on line before the words.
- **The test `a_fragment_said_again_is_looked_for_once_and_the_longest_first`** of `search.rs`
  moved with its subject into `question.rs` and is `a_word_said_again_is_named_once_and_the_longest_first`;
  `tracker/week-2.md` names it by the old name.
- **390 lines outside tests against 350 expected** (the stop line is 700): `question.rs` 236,
  `protocol.rs` 36, `watcher.rs` 37, the rest under 25 each; 99 went.

**Each test with the line it guards,** the lines as in `58e8ae1`. "Stub" is the red run before the rules were written, with
`not_a_word` answering "a word" for everything; a fault is one of the five below.

| Test | The line it guards | Seen red |
|---|---|---|
| `a_sign_outside_quotes_is_refused_and_named` (`question.rs`) | `question.rs:221`, the sign that is named | Stub |
| `a_word_and_a_colon_is_refused_whatever_the_word` | `question.rs:207` and `word_with_colon` (`241`) | Stub; and once more while the rules were written, when `a:` was taken for a drive: the test now asks `ab:` and the drive has its own (`Z:`) |
| `a_form_that_is_not_built_yet_is_refused_by_its_name` | `FORMS`, and `*.ending` at `question.rs:215` | Stub |
| `a_full_path_is_a_folder_in_quotes_too_and_refused_by_name` | `question.rs:200`, which stands before the quotes are looked at | Stub |
| `a_part_of_a_path_is_refused` | `question.rs:224` | Stub |
| `in_quotes_every_sign_is_a_letter` | `question.rs:204` | Fault 1 |
| `every_word_that_is_named_stands_in_the_name_of_every_row`: seven texts against ten made-up names, the words and the totals | `words.rs:27` and `search.rs:115`: what is named and what is looked for come from one reading | Faults 1 and 2 |
| `a_word_said_again_is_named_once_and_the_longest_first` | The order and the dropping of repeats in `read` | Not by this builder: the old test, moved |
| The three tests of `words.rs` | `looked_for` | Fault 2 |
| `a_sign_that_is_not_built_is_refused_and_named`, `the_same_sign_in_quotes_is_searched_as_letters`, `an_answer_says_how_it_was_read`, `the_first_line_says_protocol_2` (`tests/serve.rs`); `a_client_reads_how_the_text_was_read_and_that_a_sign_is_not_built` (`tests/client.rs`) | The engine and the client, end to end | On the red branch, `d7bed11`, hosted run 53095680016; the first, the second and the last again by faults 0 and 1 |
| `with_json_an_error_of_the_engine_is_passed_on_with_its_code` (`tests/serve.rs`): the passed-on line is the engine's own, byte for byte | `main.rs:443` | Fault 3, and fault 0 |
| `an_answer_too_large_says_how_else_to_get_it_as_in_version_1` | The same, for `too_large` | Fault 3 |
| `what_is_not_built_is_an_error_with_its_code_and_in_quotes_it_is_letters` (`tests/watch.rs`): the bytes of seven errors on the engine's own input | `protocol.rs:919` and the words of `NotBuilt` | Faults 0 and 1 |
| `a_saved_index_refuses_what_is_not_built_and_says_how_it_read_the_rest` (`tests/acceptance.rs`) | `answer.rs:88`, `128`, `166`; `error.rs` | Faults 0 and 1 |
| `a_word_of_read_that_a_row_lacks_is_seen_and_so_is_no_read` (`xtask/src/watcher.rs`) | `watcher.rs:399` | Fault 4 |
| `each_answer_is_byte_for_byte_that_of_version_1`, `odd_names_and_a_complete_answer_are_byte_for_byte_those_of_version_1` (`engine.rs`) | Where `read` stands on the line, and the number 2 | Not seen red: their bytes were changed with the code |

**The faults, each made by hand on Windows, seen and taken back** (the files compared byte for
byte with their copies afterwards):

| Fault | The change | What went red |
|---|---|---|
| 1, the plan's first: **a sign inside quotes is refused** | `question.rs:204` to `206` taken out (`if is_quoted { return None; }`) | `in_quotes_every_sign_is_a_letter` (`"a|b"`: "| (or) is not built"), `every_word_that_is_named_...`, `the_same_sign_in_quotes_is_searched_as_letters`, the test of `tests/watch.rs` at its quoted text, the test of `tests/acceptance.rs` |
| 2, the plan's second: **a word is listed in `read` that does not stand in a row's name** | `words.rs:27` turned, so that a word that is *not* within another is dropped from the search while `read` still names it | `every_word_that_is_named_...` (`"a|b" RS b.`: 2 rows and not 1), the three tests of `words.rs`; and **`cargo xtask churn --seed 1 --shadow` ended with 3:** "kojast watch names the word "d", which "bulk1" lacks". **`an_answer_says_how_it_was_read` stayed green:** its one file holds both of its words |
| 0: nothing is refused | `not_a_word` answers "a word" at once | The tests of `tests/serve.rs`, `tests/watch.rs`, `tests/client.rs` and `tests/acceptance.rs` that were written after the rules, and the red branch's two of the sign |
| 3: the error is not passed on | `main.rs:443` prints nothing | `with_json_an_error_of_the_engine_is_passed_on_with_its_code`, `an_answer_too_large_...` |
| 4: the watcher compares nothing | `watcher.rs:399` never finds a word | `a_word_of_read_that_a_row_lacks_is_seen_and_so_is_no_read` |

**Not done, and not checked.**

- **The window's hosted check is not green at this commit,** which the plan asks of it: "The
  window's check" below. Not repaired.
- **Linux was not run locally** at `bec34e2`, and so the long check of the blocks, which the gate
  does not run, was red there unseen: "DK-E2a-fix", finding 1.
- **Nothing was measured on a quiet machine.** The quick look below is rough by the brief.
- **A search of a saved index passes no code on** (above).
- **`misread` passes over a row whose name is not Unicode,** and compares in lower case letter
  by letter as the engine does. A client that marks a name must lower it the same way: a letter
  whose lower case is two letters (`\u{130}`) moves every later position.
- **No test asks 64 words through the new parser beyond those that were there** (`words.rs`,
  `tests/watch.rs`, `tests/acceptance.rs`, all green): the limit still counts the words that are
  looked for, not those that `read` names, so `read.words` can hold more than 64.
- **The window is not changed and not run here.** Its hosted check is the proof that it still
  builds and passes over `read` and the new code.

**The reader is asked** (the plan's list): a quoted sign (faults 1 and 0); a name with a colon on
Linux (found in quotes; refused outside them; the one hole is a name that begins as a full
path, in the table of what was decided); the 64 words (the line above); whether a mark by
`read.words` can ever be false (each word stands in the lowered name, by `misread` and the
core's test; where in the name as it is written is the window's to work out); what exists here
only for the window (nothing: `read` is printed by `kojast search`, the code by `--json`).

| Where | What | Result |
|---|---|---|
| Windows, locally, through the lock | The gate's format check, its two lint commands and its test command (`cargo test --locked --no-fail-fast -p kojast -p kojast-core -p xtask`), once: the library 194, the core 161, `tests/serve.rs` 20, `tests/client.rs` 8, `tests/watch.rs` 21, `tests/acceptance.rs` 35, `xtask` with the rules, the citations and the packages 151, the fact tests 62. Not the gate itself: no churn, no soak | Green. Red on the way: the core's random check of the blocks, whose made-up texts held a sign; two older tests of `tests/serve.rs` (above) |
| Linux, locally | Not run | |
| Hosted, the pull request's quick gate of `bec34e2` | Run 53117075283 | Green, both systems |
| Hosted, the integration tests 20 times (`-f run=tests-20`) | Run 53117134397 | Green, both systems |
| Hosted, the full gate (`-f run=full-gate`) | Run 53117121408 | Green, both systems ("the gate is GREEN" in each job's log) |
| Hosted, the window's check of `bec34e2` | Run 53117075291 | **Red in the two jobs of the merge, green in `every commit`:** below |

**The window's check.** Run 53117075291 has three jobs. `every commit`, which builds and tests
the window of this branch's own tree against this commit's engine, is green: that window passes
over `read` and the new code, as the plan says. `window, linux` and `window, windows`, which
test the pull request as merged into `phase-4` (at `ee54f77`, with chunk 1 of the window in it),
are red in one test of 140, the same on both systems:

    view::tests::each_designed_state_draws_its_recorded_picture
    4-panel.png: pixels that differ: 45; the first at 989 across and 219 down, the last 228 down

The cause [code, `phase-4` at `ee54f77`]: the state that this picture is drawn from names the
engine's protocol as `kojast::PROTOCOL` (`desktop/src/view/tests.rs`, `with_an_engine`), the
panel prints "protocol N" (`desktop/src/view/panel.rs`), and the recorded picture
`desktop/tests/pictures/4-panel.png` holds the 1. So any commit of the engine that raises the
number turns this picture red, and only a change under `desktop/` turns it green again: either
the picture is recorded again in a tree that has both (`KOJAST_RECORD_PICTURES`, as the test's
comment says), or the drawn state names a number of its own, so that no number of the engine
is in a picture. Neither is this task's to make: nothing under `desktop/` is changed here, and
this branch does not hold that tree (it is not rebased). The same state names the window's own
version, so a rise of the version will do the same. **Ruled by the orchestrator:** chunk 2 draws
that line as a fixed word and lands first. It has (`b8d876d`), and the two jobs are green at `48e20e3`.

**The quick look** (plan, section 6), once, rough: the owner's machine was in use, and nothing
was measured on a quiet machine. `pwsh tools/quick-look.ps1 -Builds 9477fb1,bec34e2 -Root <the
code tree of the benchmarks>`, as a session through the lock, four rounds of 15 questions each,
the builds made by `tools/measure.ps1 -Build`. The chunk's start against its last commit, so
W39 and DK-E6 are in the difference too. Medians of the four rounds:

| | The chunk's start, `9477fb1` | DK-E2a, `bec34e2` | Ratio |
|---|---|---|---|
| The first scan, s | 4.49 | 4.31 | 0.96 |
| Private memory after it, MB | 59.73 | 59.62 | 1.00 |
| A search with no match, ms | 0.65 | 0.72 | 1.11 |
| `e`, the first 100 rows, ms | 1.72 | 2.03 | 1.18 |
| `e` by size, 100 rows, ms | 3.41 | 4.02 | 1.18 |
| `e` with `tidy`, 100 rows, ms | 7.00 | 7.51 | 1.07 |

- **No question is worse by more than a fifth,** which is the line that stops a merge; two are
  close to it, at 0.3 and 0.6 ms more.
- **The cause is not named, and it is not known that there is one.** What DK-E2a adds to a
  search is the same for every text: the reading of the text, one copy of `read`, and about 25
  bytes of the line. The differences are not the same: 0.07 ms on the search with no match and
  0.3 to 0.6 ms on those with rows. In each round the newer build was asked second; in the
  first round it was the faster one on three of the four questions. So the figures do not tell a
  slower search from the order within a round or from the machine.
- **Not done:** a second take with the builds in the other order, which would tell; the brief
  allows one. DK-O1, the optimising round, measures on a quiet machine.

## DK-E2a-fix

The second reader read DK-E2a at `bec34e2` and said `holds`, with seven findings; the comment is
on pull request 150. Six are repaired here, and the seventh (the window's picture) is ruled. The
lines are as in `58e8ae1`.

| # | What was found | Repaired by | The test, and how it was seen red | The line it guards |
|---|---|---|---|---|
| 1 | The long check of the blocks at the usual limits was red on Linux: it asked a quoted part of a name that begins with two backslashes, a full path, which is rightly refused | `d92af24`, `b4f4d84`: every branch of `some_text` begins such a text at the last of these backslashes (`in_quotes`) | The long check itself, and `every_made_up_text_can_be_asked_for` in the ordinary tests: red in the container with that loop taken out by hand (`below a folder is not built`). Where a backslash separates it has no such name and only asks | `blocks/check/made_up.rs:253` |
| 2 | The comment on `watch`, the reference for the lines, was that of protocol 1 | `58e8ae1`: `read`, `unsupported`, and a text that is not built among what is an error | None: words | |
| 3 | A refusal put the typed term on the terminal as it was | `d8ca9b3`: escaped as `read as:` does it, in the words of `NotBuilt`, so for an engine and a saved index alike. A backslash and quotes stay as they are | `a_refusal_escapes_the_letters_that_a_terminal_acts_on`, and a fourth text in `a_saved_index_refuses_what_is_not_built_and_says_how_it_read_the_rest`. Both red on Windows before the change | `question.rs:79` |
| 4 | The lines "passed over: ..." stand before the line of JSON, which nothing said | `58e8ae1`: the usage and `docs/architecture.md`, section 7: a program takes the line that begins with `{`. The order is as it was | None: words | |
| 5 | The usage did not say that a saved index refuses the same texts | `58e8ae1`: it does, in words alone, with no code, also with `--json` | None: words; `a_saved_index_refuses_...` holds that it refuses | |
| 6 | No test saw `found` without its call of `misread` | `0da2aa9` | `an_answer_whose_read_is_wrong_is_not_taken_for_found`. Red on Windows with the call taken out by hand: "it was found" | `watcher.rs:268` |

**Finding 1, before and after,** in the Linux container, 100 seeds of 200 steps (`cargo test
--locked --release -p kojast-core --lib ... -- --ignored --nocapture`):

| Tree | Result |
|---|---|
| `8e8f28c`, before | Red after 210 s: `below a folder is not built: \\\\:` (as the error is printed, its backslashes doubled) |
| `d92af24` | Green: "seeds 1..=100 of 200 steps, no difference", with every test of `blocks::check`, in 384 s |

**What the check compares now, against what it asked at `f89b4f4`.** Counted in a copy of the
tree that made each text both ways from the same random numbers: of 40,000 made-up texts,

- 39,441 are the same, letter for letter;
- 559 (1.4 in a hundred) are written otherwise. These are all that `f89b4f4` asked and the
  parser refuses;
- of the 559, 555 name the same words as at `f89b4f4`, now in quotes, so they ask the same. At
  `bec34e2` a part with a sign and a space was asked as one word; it is two again;
- 4 (1 in 10,000) name other words: each held two backslashes at the beginning of a word, and now
  begins at the last of them. They are still a part of the same name.

So no kind is lost but the one that the product refuses: a word that begins with two
backslashes. A name that holds two is still made and still asked for, and 422 of the texts begin
with one backslash in quotes. `in_quotes` takes nothing else out, so a text in quotes that is
refused for any other reason still ends the check.

**Which hosted job runs it:** none of a pull request, and not the full gate. `blocks-full`, by
hand, and the nightly run (on `main`'s tree, so not on this one) do, on both systems.

| Commit | `linux`, `windows` | The window's check: until the last row `every commit` green, the two others red in the one picture test and in nothing else |
|---|---|---|
| `d92af24` | 53127656126: **red**, in `cfg_for_a_system_only_in_listed_files` alone: the new test had a `cfg(unix)`. Repaired by `b4f4d84` | 53127656131 |
| `b4f4d84` | 53128179172, green | 53128179022 |
| `d8ca9b3` | 53128633351, green | 53128633346 |
| `0da2aa9` | 53129238073, green | 53129238071 |
| `58e8ae1` | 53129931921, green | 53129931875 |
| `48e20e3`, after chunk 2 landed | 53151604446, green | 53151604432: **green, all three jobs** |

The full gate at `58e8ae1`: run 53129985592, green on both systems. `blocks-full`: run 53127651627 at
`d92af24` and run 53129999456 at `58e8ae1`, green on both systems.

**The reader's second look,** at `58e8ae1`: `holds`. Its own count of the 40,000 texts gives the
same figures as above. Two small points: (1) the sentence of `docs/matches.md` on what a refusal
escapes left out marks that stand on another letter, which a terminal does show; the sentence now
names them, and the spaces that are not the ordinary one, which are escaped too [run: a program of
five lines with `char::escape_debug`]. (2) Names with two backslashes inside are asked for by the
long check only by chance, as at `f89b4f4`; left.

**Not done, and not checked.** No figure was taken: a search runs through no changed line, only a
refusal does. The words of a refusal in JSON now hold the escape as text (`\\u{202e}`), not the
letter. The order of the lines under 4 has no test. Nothing under `desktop/` was changed or run
here but by the hosted check.
