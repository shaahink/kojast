# Kojast tracker

The state of the current phase. A session starts here.

**Phase four: the engine made solid for daily use.** Started on 2026-12-31. It has no fixed length and is safe to pause after every landing.

**Phase branch:** `phase-4`

**Start commit:** `e3a3da4`

Where to read:

- The plan, with every task: `tracker/phase-4/plan.md`. What is carried from phase three, entry by entry: `tracker/phase-4/carried.md`.
- The findings: `tracker/phase-4/findings.md`. **No finding is dropped silently.** Functional bugs are the open issues on GitHub (K160).
- What is found and measured and not yet built, for planning: `tracker/found-not-built.md`. It outlives the phase.
- Each task's evidence: its notes file, `tracker/phase-4/notes/<task>.md`.
- **Where the run stands now: the first lines of the phase's pull request into `main`.** This page is brought up to date at folds and marks.
- The earlier phases, frozen: `tracker/phase-3.md`, `tracker/week-2.md`, `tracker/week-1.md`. The owner's decisions 1 to 14 of phase three still hold and are in `tracker/phase-3.md`, "The owner's word".

## The state at the start

- Phase three is in `main` (pull request 20). The engine answers from the compact index, whoever asks makes the answer from a snapshot (W26c), and the desktop window is in `desktop/`.
- **Musts missed at the close of phase three** (`tracker/phase-3/gate-b.md`, `tracker/phase-3/w26c.md`):

| What | Figure | Must |
|---|---|---|
| Bytes an entry | 88 and 91 on Windows; 159 on Linux, which has no must in `bench/targets.toml`, only a stretch of 90 | 80 |
| The peak while all rows are answered, against rest | 3.35 times | 1.25 |
| The index right after a burst of 20,000 files, asked without pause | 5.9 s | 3.3 s |

- The slowest 1% with eight clients at once got worse (X70): 52 ms for `e` on `C:\Code` where it was 33. It is reported and judged by no must (R10).
- Open issues: 34 to 66, four of them `severity: high` (34 to 37), and 70, a wish. Each is placed in `carried.md`, table 2. Issue 47 stays open: W26c stops the making of the rows after 5 s (K141) and not the sort; the rest is W26d2's.
- `phase-4` was made from `main` at the start commit, with the protection of `phase-3`: the checks `linux` and `windows` are required.
- The machine: on mains, no restart pending, Docker and Everything answer, 77 GB free on drive C:. So three product workers (R2).
- The quiet record on Linux that phase three owed (K128) was taken at the opening: `2026-12-31-0114-e3a3da4-linux-linux`, W26b (`b02d64e`) against the start commit, whole and within the limits; what it shows of W26c is X102.

## The owner's word

Given on 2026-12-30. The rows are K170 to K177 in `docs/decisions.md`; what the planner decided, R1 to R22, is K178 to K199.

| # | Decided |
|---|---|
| O1 | Phase three is merged into `main`; the run makes `phase-4` from it. Done |
| O2 | No fixed length: one list in the right priority, and a pause at any moment is all right |
| O3 | The priority is the run's to set (R21) |
| O4 | Regular expressions wait (issue 70) |
| O5 | Versions from the next version onwards (V1) |
| O6 | Linux tests that need root run on GitHub's hosted machines, never on his |
| O7 | The latest Everything is tested: the portable build, without its service (E0) |
| O8 | The VPS is not used by this run |

**Only the owner:**

- Merges what has landed since into `main`: pull request 244, a draft until the run says that it is ready, by a merge commit and not a squash. The first 43 landings are in `main` since 2027-01-01 (pull request 82, `b4b541a`), merged by the run, once, on his word (K305); with them the versioning scheme (`docs/versions.md`, written by V1) and R1 to R22.
- Makes a release: a tag and its notes.
- Sets up access to the VPS, if he wants it for long Linux runs, and says whether it is in production.
- Gives a second Windows account for the tests that need one; switches on private vulnerability reporting on GitHub; decides whether folders that were given up are looked at again on a timer (issue 48).
- Confirms or reverses K287, K299 and K311: sizes past the stop line that the run accepted, and the time it set aside for W45-4.
- Gives the word for the engine's own tasks, which still wait since the pause (K302, K306): W45-5b first, then the task "client answers".
- For cloud agents that push (K304; GitHub is connected): has the protection of `main` bind administrators too, or says that a prompt which names one branch is enough, and lets the session link in commits be switched off. And copies the last message of two cloud sessions into issues 221 and 222, where the run got it cut short.
- Tries the window by hand for a first day: ten lines that no machine has checked, and one more since DK-F2: `kojast-desktop --quit` while the icon's menu is open (issue 178).

## How the run decides without the owner

**What it may never do:** touch `main` (done once, on the owner's word: K305); elevate; add a dependency to the product; end a process by name; delete a branch, a tag or a record; push before the outgoing diff is searched for paths under a home folder and for the owner's names.

**Everything it does can be taken back:** one pull request and one squashed commit per task on the phase branch. The phase ends as a draft pull request into `main` that only the owner merges.

**A choice the plan did not foresee** is made in this order: what keeps an answer honest; then what is simpler; then what is faster. It gets a line in `docs/decisions.md` marked "by the run", with the rule used (it goes there through the task's notes file, R4), so the owner can reverse it.

| When | Then |
|---|---|
| A task is red three times for one reason, or contradicts the plan | `blocked`, with the reason; its branch is kept; the run goes on with the next task that does not need it |
| A task has written twice its expected lines, or has worked two and a half hours from its first build place, whichever comes first (R19) | The worker stops at its next green state and reports what is left as a second task, `<id>-2`. What is green by itself lands. The second task is next for that seat if it holds the repair of an issue, and otherwise goes to the end of the list |
| A "must" is missed and the stop rule is not | The task is `merged, must missed`, with the figure and the cause, and the must has an issue beside its task (X223); the run goes on; it is first in the list for the owner |
| The machine is not quiet for a measurement | Wait, at most twenty minutes; then measure with the record marked "in use". Such a record decides no gate; the measurement is repeated before the gate |
| A run on CI is red | A line in the task's notes file: run, test, cause. One repeat is allowed to tell a flaky test from a fault, and both runs are named. A flaky test is repaired before anything else merges |
| **Until T3 has landed:** the step "churn, faulted" (X55) or a test named in X45, X65 or X74 is red | It is run once more, both runs are named, and the task lands if the second is green. This is the one exception to the row above (the plan, section 10) |
| A review finds something | Wrong answer, lost entry, false `complete`, or a rule of `live.rs` broken: fixed test-first before the merge. Anything else: a line under "Findings" in the task's notes file, with a task |
| Time | No hour ends the run (O2). It works down the list and can be paused after every landing |
| The drive | Under 10 GB free nothing is built (`tools/gate.ps1` refuses). When a task is merged the orchestrator removes its checkout's build output, on Windows and in Docker's volume (X33) |

## Rules for every task

Checked by the gate (from W34 on, where marked *W34*):

- Format, lints, tests, the compare and the churn, with their faulted runs still red.
- No `unwrap`, `expect`, `panic!`, `todo!`, `dbg!` outside tests. `unsafe` only in the two `windows_calls.rs` files (*W34*: the list is checked).
- A platform behaviour the code relies on has a fact test, cited by name in backticks.
- Dependencies only from the allowed list, licences only permissive (*W34*).
- Nothing from the owner's disk in a tracked file (*W34*, and by the orchestrator before every push).
- No `.ok()`, `unwrap_or_default()` or `let _ =` on an I/O result without a stated reason (*W34*).

By the worker and the orchestrator:

- **Test first, seen red.** The orchestrator runs the red commit itself: red for the stated reason and for no other test.
- **A check is shown to see its fault.** For a new test of a safety property the guarded line is taken out by hand and the test is shown red. A fault made that way is kept as a variant the gate can build, when it guards a rule of `live.rs` or of the index.
- **No test depends on timing.** Every wait has a limit that names the test. New tests of threads, feeds or connections pass 20 times in a row on each system.
- **No elevation.** Tests change files only under a temporary folder they made.
- **A second reader** for every task that changes the live rules, the threads, the protocol, the index, the checker or a measuring script. The reader gets the difference and the rules, never the worker's argument, and is asked for a sequence that makes a claim false.
- **A design note, reviewed before any code,** for W24 and W35 in phase three; in this phase for the search work and the saved index (R16).
- **A figure comes from a record** written by W21's command, taken by the orchestrator with no worker building. An estimate made from a prototype names the conditions it was measured under.
- **The figure comes before the next engine task starts.** Worse by more than a fifth than the row before: not merged until the cause is named.
- **Expected size is stated;** see the table above for what happens beyond it.
- **A count that differs is settled before the merge.**
- **A commit's first line has at most 72 characters.**
- Code under `spikes/` is not built by the gate. What comes over from `spikes/live-index` comes file by file, each function with its test, under the lints (decision 2 of phase three). GPL sources are never opened.

## How it is driven

The plan's section 5 says how, and section 6 how to pause, what a mark is, and how to take the run up again. In short, what differs from phase three:

- **Seats.** P1, P2 and P3 on product code, E on the experiments, T on the pipeline. A fresh agent for every task; second readers are extra. Opus is the default, and Fable is used where it pays off (K308).
- **Two build places.** Once T1 has landed, every `cargo`, `docker` and test command goes through `pwsh C:\Code\kojast\tools\slot.ps1 -- <command>`, as a background command. Until then only the pipeline tasks build.
- **Branches.** `task/<id>` is cut from the head of the phase branch by name, never from an unmerged task (R3).
- **Records.** A task writes no line into `CHANGELOG.md`, `docs/decisions.md`, a findings file or this page (R4). Its rows go into its notes file, with ids that name the task (R5), and are folded after every third landing and at every mark.
- **Red first, on the hosted machines:** a draft pull request at the red commit; the next push waits until that run has ended (R8).
- **Cloud sessions** only read so far, as second and cold readers, on a clone of the public repository (K300); what a builder there needs first is K304. What only Windows compiles needs a local reader. How a comment comes whole: `docs/lessons.md`, "Checking".
- **The second reader reads before the full gate is asked for** (K309). Its last look at a small difference can be the orchestrator's (K310).
- **No fold** while a landing or a dry landing is due (X217).
- **Landing:** one at a time (R20), by the ten steps of section 5; `tools/land.ps1` once T2 is in. Never with `--admin`.
- **Figures.** The quick look (K123) before a landing that could change speed. Full sessions only at marks (R22), the start commit against the head with Everything beside them (R11). A window is started outside the session's own processes, so that a lack of memory does not end it (X222).
- **The state file,** `target/run/state.md` in the main checkout: a line after every landing and every start of a worker, posted as a comment on the phase's pull request.
- **Running on both systems:** as in `tracker/week-2.md`, "Running on both systems".

## Tasks

Status: `todo`, `doing`, `done`, `merged, must missed`, `blocked: <why>`. Worked from the top (R18, R21). The tasks are in the plan: T1 to T6 in section 7, the others in section 8, the experiments in section 9.

| # | Task | Closes | Seat | Needs | Status |
|---|---|---|---|---|---|
| 1 | T1 the build lock | X33 rest | T | | done: `68bf98f`, pull request 80 |
| 1-2 | T1-2 five narrow points of the lock and the window; a session goes before every build | | T | T1 | done: `47206b6`, pull request 90 |
| 2 | T4 CI | X9 | T | | done: `68b9daa`, pull request 76 |
| 3 | T2 landing and folding | | T | its reader | done: `6fdb13e`, pull request 78 |
| 3-2 | T2-2 what the reader's third look left, and what use has shown since | | T | T2 | done: `63fa057`, pull request 121 |
| 3-3 | T2-3 what a checkout holds: a branch that adds up to nothing, a stash, a file marked `skip-worktree` (X-T2-6); what T2-2 and T5 left (X-T2-2-3, X-T2-2-6, X-T5-2, X-T5-3, X-T5-6, X179, X180); X192, X193; what T3-2 and its readers left (X-T3-2-2, X203); the long check of the blocks that nobody has to run (X210, #175, point 1); X-DK-C3-1, X-DK-C3-3; X228; #254 | | T | T2-2 | todo |
| 4 | V1 versions | O5 | P3 | T1, to build | done: `8784225`, pull request 85 |
| 4-2 | V1-2 the version of both sides in `status` and in the message of a mismatch | | P3 | W30b | done: `3258382`, pull request 113 |
| 5 | T3 the gate | X55, X45, X65 | T | T1, to build | done: `06986a7`, pull request 86 |
| 5-2 | T3-2 the step `churn` runs again with twice the folders when too few changes raced the scan, three attempts at most | the chance red of `churn` (X191, K270) | T | T3 | done: `8e30bea`, pull request 146 |
| 5-3 | T3-2-2 the repeat loop of the gate has tests of its own | | T | T3-2 | done: `4d3fafa`, pull request 149 |
| 6 | W30a a name the system cannot hold | #37: closed by the merge into `main` | P1 | W26c; T1 | done: `98f9212`, pull request 89 |
| 7 | W30b the root and the reading thread | #57 and #42: closed by the merge into `main`; #45 with W30b-2 | P2 | W26c; T1 | done: `5fd5b5e`, pull request 91; the rest is W30b-2 |
| 7-2 | W30b-2 the rest of issue 45 | #45: closed by the merge into `main` | P2 | W30b | done: `9118daf`, pull request 96 |
| 7-3 | W30b-3 a false `complete` after the folder above the root is moved away and back | #99 and #103: closed by the merge into `main` | P2 | W30b-2 | done: `e0f25ad`, pull request 108; the swap is W30b-4 |
| 7-4 | W30b-4 another folder at the path of the root for a moment (K237), and on Windows the root itself renamed away and back | #115; #44 on Windows; X187 | P2 | W30m, W45, W45-2 | todo: on the engine seat, after W45-4 and W45-5 (K276) |
| 8 | W26d1 a huge answer is refused early | #51: closed by the merge into `main`. Memory is bounded while answers are made; finished ones are held until read, up to 10 s and 32 MB each (X-W26d1-1); most of X69, X72 | P3 | V1 | done: `aa30303`, pull request 94 |
| 8-2 | W26d1-2 an answer that waited for its turn says how old it is; what else the cold reader found there (X122, X125 to X127, X129) | #102: closed by the merge into `main` | P3 | W26d1 | done: `fd102a9`, pull request 105 |
| 9 | EX1 Everything 1.5 (E0) and search below a folder, with filters (E1) | O7 | E | T1, for its measuring | done: `88e9e55`, pull request 92 |
| 9-2 | EX1-2 Everything 1.5 on the whole drive, at Mark 1's window | O7 | E | EX1; Mark 1's window | done: in Mark 1's window, pull request 106 (X131, X132) |
| | **Mark 1: the first measuring window, cold read, report** | | | | done: 2026-12-31, on `aa30303` |
| 10 | W30c folders on another file system say so | #65: closed by the merge into `main`; #35 on Linux: repaired, stays open for Windows (W30f) | P1 | W30a; T4 for `mounts` | done: `4e8352c`, pull request 107 |
| 11 | W45 the Windows feed | #36, #46: closed by the merge into `main`; what is left: #141 to #144 | the next free seat | its third point: W30a | done: `029b384`, pull request 110, with W45-3 in it (K245) |
| 11-2 | W45-2 a name with a backslash that comes by an event (K238, K243) | #37 for events: closed by the merge into `main`; what is left: #153 (a cost, by K280), #154 | the seat of W45 | W45 | done: `b883a8d`, pull request 117 |
| 11-3 | W45-4 a file saved through a short path can be missing for good (X178) | #128: closed by the merge into `main`; what is left: #158 (W45-7), #157 and #170 (W45-6); #204 is done by W45-5a | the seat of W45 | W45-2 | done: `0f074b1`, pull request 155, cut by K286; its reader holds at the fifth look (X215) |
| 11-4 | W45-5 an old size stays when a folder that is read in depth drops the question to a deeper file (found by Mark 4's cold read); with it what else goes wrong when a short name has gone (issue 196) | #152, #174, #143 | the engine seat | W45-5a, W45-5b | todo: before W30b-4 |
| 11-5 | W45-6 a file written through the handle that renamed it keeps an old size; with it a look for a folder in capitals that fails (issue 196) | #157, #170, #231 | the engine seat | W45-4 | todo |
| 11-6 | W45-7 folders that heed case: a file saved anew goes to the folder of another case (K286) | #158 | the engine seat | W45-4 | todo |
| 11-7 | W45-5a an old size of another file stays when a short name goes: the first small cut of W45-5 | #204: closed by the merge into `main`; what is left: #233 | the engine seat | W45-4 | done: `a0402c1`, pull request 224 |
| 11-8 | W45-5b an old size one folder down while a file above is being deleted: another cause than #204 | #206; #233 | the engine seat | W45-5a | todo: next on that seat, on the owner's word (K302); its way is accepted (K301), its red test is in pull request 223 |
| 12 | W30d the live rules, two points | #49, #50, #58: closed by the merge into `main` | P2 | W30b | done: `93d0bc0`, pull request 120 |
| 13 | W40s a small soak on the hosted machines | X15 and X73, both in part | T | T4 | done: `68e993d`, pull request 109 |
| 13-2 | W40s-2 what grows with changes on Windows, measured (K235) | | T | W40s | done: `a660d75`, pull request 124 |
| 13-3 | W40, the rest of the full soak | #166, #242 | T | W40s-2 | todo |
| 14 | EX2 a start from a saved index (E4), the whole path, "or" and "not" (E2, after DK-C4, K267), the note N2; N1 is written (pull request 138) | | E | | todo |
| | **Mark 2** | | | | done: cold read on 2026-12-31 at `e0f25ad`; for its figures those of the quiet round stand (X226) |
| 15 | W30m the table of mounts is watched | #34, #112: closed by the merge into `main` | P1 | W30c | done: `5390c20`, pull request 114, with W30m-2 in it (K245) |
| 15-2 | W30m-3 three gaps left by the mounted files | #131, #132: closed by the merge into `main` | P1 | W30m | done: `4f6d4dd`, pull request 135 |
| 16 | T5 the musts counted | X41, X147 | T | | done: `312d088`, pull request 127 |
| 17 | W42a Windows: the pipe and what a client accepts, in two halves (issue 196): who may serve, and, as W42a-2, the safety of the pipe | #53, #60; W42a-2: #59, #61, #64 | P3 | | todo |
| 18 | W26d2 rows written as they are made | X71, the peak must; #47: closed by the merge into `main` | P3 | W26d1 | done: `f1647de`, pull request 134; the must is met on the code tree: 1.03 times by path and 1.20 by size (X226) |
| 18-2 | W26d2-2 tests for five faults that no test sees, and two small ones beside them (K275) | X194, X197 | P3 | W26d2 | todo |
| 19 | W42b Linux: the folder where engines are found | #52, X12 | a free seat | | todo |
| 20 | W27b what the engine holds for each folder | the memory must, #240 | P2 | W30d | todo |
| | **Mark 3, after landing 20, and then a mark after every sixth landing** | | | | done: cold read on 2026-12-31 at `a0ab3ce` (X186); for its figures those of the quiet round stand (X226) |
| | **Mark 4, after landing 26** | | | | done: cold read on 2027-01-01 at `4d3fafa`, without `desktop/` (X206, X207, issue 152); for its figures those of the quiet round stand (X226) |
| | **Mark 5: the landed part goes into `main`** (K284, K296). No figures are taken at it | | | | done: cold read on 2027-01-01 at `41aed0c`, `desktop/` with it, in three parts (X213; issues 181 to 194). No wrong answer from the index beyond the open issues, and the window of chunk 1 does all that the window on `main` did. Its two repairs, DK-F1 and DK-F2, are in (K292). W45-4 landed after that reading and is in too (K296). Merged on 2027-01-01 as `b4b541a`, with the landings up to 43 (K305) |
| | **Mark 6, after landing 39** | | | | done: cold read on 2027-01-01 at `8daf960`, in two parts, by two cloud sessions on Linux (X219). **Both say "not sound":** the window 3 high, 4 medium, 6 low; the engine 0 high, 2 medium, 5 low; 65 faults planted, 42 caught. Issues 226, 227, 228, 230 and 231; its three high findings are repaired (DK-F5a, DK-F5b). Nothing was measured at it; the quiet round came four landings later (X226) |
| | M3-1 two tests that a planted fault left green, from Mark 3's cold read | | T | | done: `758a2e0`, pull request 133 |
| 21 | W28a catching up after a burst | the burst must, #241; with W28b: #161, #173 | P2 | W30b | todo |
| 22 | EX3 wildcards (E3), what "smaller" could mean (E5) | | E | | todo |
| 23 | W42c messages that print what they are given | #62, #63 | P3 | V1 | todo |
| 24 | W39 a typed client | X24 | chunk 3 of the desktop plan (K274) | W26d2 | done: `41aed0c`, in DK-C3, pull request 150 |
| 25 | W47 eight clients at once | X70 | a free seat | | todo |
| 26 | T6 a tree that does not change | | T | | todo |
| 27 | W30f Windows: a volume or network path in a folder; a share that stops answering can replace a good saved index | #35 on Windows, #118 | P1 | W30c | todo |
| 27-2 | W30g the walk that is made once: a folder moved, or swapped for a link, while it runs | #41, #162 | | | todo |
| 28 | W27c Linux: one table of folders | Linux memory | P1 | W30m | todo |
| 29 | E6 `e` also finds `é`; W26e the map leaves the product; W28b the listers' queue after a loss | W28b: #161, #173 | | | todo |
| 30 | DK1p the product's check stops reading the window's source | | window | | done: `e7cebf5`, pull request 139 |
| 31 | DK-C1 the window's clean-up, DK1a to DK3 (K271) | | window | DK1p | done: `9477fb1`, pull request 140 |
| 31-2 | DK-C1b the rest of it, DK4 and DK5 | | window | DK-C1 | done: `ee54f77`, pull request 147 |
| 32 | DK-C2 there all day | what is left: #159, #160 | window | DK-C1b | done: `b8d876d`, pull request 156, **with its long run red**: 1.14 MB against 1 MB (X208, K288) |
| 32-2 | DK12-2 what grows in the window's memory over the long run | #159; in the quiet round on the owner's machine it moved by 0.73 MB, within the limit | window | DK-C2 | todo |
| 32-3 | DK-F1 the window and a search that the engine refuses (K295) | #186, #187: closed by the merge into `main`; what was left: #202, done by DK-F5b, and #201, its last four points with #249 | window | DK-C3 | done: `97a3a83`, pull request 200 |
| 32-4 | DK-F2 the icon's menu holds no lock: the window froze while it was open | #190: closed by the merge into `main`; what is left: #199 | window | DK-C2 | done: `0f30e75`, pull request 197 |
| 32-5 | DK-F3a what was written into `settings.json` by hand is not lost | #193: closed by the merge into `main`; what is left: #234 | window | DK-C2 | done: `9c320f3`, pull request 219; the red tests were pull request 217, never merged |
| 32-6 | DK-F3b engines of the window's own that are left running or stay unknown | #191, points 2 to 4; #255, points 1 and 2 | window | DK-F4 | todo |
| 32-7 | DK-F4 whose engine it is, told by the number of its process; the first of three pieces | #218, point 1 of #191, point 3 of #228: repaired on the phase branch; what is left: #255 | window | DK-C3b-2 | done: `07e2db0`, pull request 251, at 413 lines for 140 expected (K311); the red tests were pull request 250, never merged |
| 32-7-2 | DK-F4-2 the scan's own figure, and two small points of Mark 6's reader: a folder's name that makes its engine "of another version", and a wait of the drawing thread. With #214 a sentence of `desktop/README.md` that is not true: "no task yet" for the scan's times | #214; #228, points 1 and 2 | window | DK-F4 | todo |
| 32-7-3 | DK-F4-3 guards for faults that no test of the window sees; tests only | #221; #228, point 4 | window | DK-F4 | todo |
| 32-8 | DK-F5a news of the start before is dropped, so rows of the folder before are not shown as the new one's (Mark 6) | #227: closed by the merge into `main`; what is left: in #249 and #221 | window | DK-C3b-2 | done: `341403c`, pull request 232; the red tests were pull request 229, never merged |
| 32-9 | DK-F5b one value for how the last question ended, in place of five (Mark 6) | #226 (high), #202: repaired on the phase branch, close at the merge into `main`; what is left: #249, and the last four points of #201 | window | DK-F5a | done: `f5b5780`, pull request 246; the red tests were pull request 245, never merged |
| 32-10 | What DK-F5b leaves: an earlier asking that ends the waiting, next rows asked for twice, guards | #249, #201 | window | DK-F5b | todo |
| 33 | DK-C3 the engine: the typed client and the question's form: W39, DK-E6, DK-E2a (K289) | X24; what is left: #171; #172 is done by W39-3 | engine | W26d2 | done: `41aed0c`, pull request 150; the red tests were pull request 148, never merged |
| 33-2 | DK-C3b-1 the window asks through the typed client: the first half of DK27 (K289, K297, K298) | what is left: #211 to #214, #218 | engine | DK-C2, DK-C3 | done: `73517f8`, pull request 210; the red tests were pull request 208, never merged |
| 33-3 | W39-3 what the client says and how long it waits | #181, #182, #172: closed by the merge into `main`; the comments of #184; what is left: #220 | engine | DK-C3 | done: `13e758a`, pull request 209; the red tests were pull request 207, never merged |
| 33-4 | DK-C3b-2 the window holds the library's types: the second half of DK27 | what is left: #221 | engine | DK-C3b-1 | done: `381b897`, pull request 215 |
| 33-5 | W39-2 what the library gives out can grow without breaking a client | what its reader found: #222 | engine | DK-C3b-2 | done: `1ed83ed`, pull request 216 |
| 33-6 | The task "client answers": "no engine" said too soon, a test that can be red by timing, what the reader of W39-2 found, what the client cannot name; with the rows of #177 that fit | #230, #220, #222, #213; #171 only if K-DK-C3-5 is taken back | engine | W39-2 | todo, on the owner's word (K302). Until #220 is repaired a red run of exactly `an_engine_that_begins_when_the_one_that_was_found_ends_is_asked` is read as its point 1 |
| 34 | DK-C4 the engine: the search forms, each a task and a landing of its own. The red tests of all four are pull request 247, never to be merged | | engine | DK-C3; a form that adds a field to the question, W39-2 (K289) | doing |
| 34-1 | DK-C4-1 search below a folder (DK-E2b), the chunk's check point | what is left: #252 | engine | DK-C3 | done: `b836184`, pull request 248 |
| 34-2 | DK-C4-2 endings and kinds (DK-E3) | | engine | DK-C4-1 | doing: pull request 253, with its reader |
| 34-3 | The orders by name and time (DK-E4), then size and time of change (DK-E5), one task each | | engine | DK-C4-2 | todo |
| 35 | DK-C5 the window: list, keys, columns, filters; its first commits what chunk 2 left, a start right after `--quit`, and false words in the window's README | #160, #192; #188, #194; #212 with DK26 | window | DK-C2; its last tasks DK-C4 | todo |
| 36 | DK-C6 the rest, and the one round of optimising, with every figure that is still owed | #176, #165; #252, point 1 | both | DK-C4, DK-C5 | todo |

Rows 30 to 36 are in `tracker/desktop/plan.md`, section 7.

**Open issues without a task** (K285; what each needs is in the issue; which ones belong together: issue 196):

- Answers that can be wrong: 154 (a name with a backslash stays hidden until its folder is listed again), 236 (is the release program still wrong about a short name, without the write through it? left from 204).
- The engine behind or slow, each confirmed on a quiet machine or in three hosted runs: 153 (many short-lived folders in a big folder), 237 (1.4 to 1.9 s after a short name goes beside 30,000 files), 239 (one more mount beside 10,000 on Linux, 103 to 126 ms).
- Search below a folder: 252 (what finding the folder costs is for DK-O1; a root that is not regular; gaps in the check).
- To be decided: 183 (is a word with a colon still one if it holds a combining mark).
- The window: 167 ("Live" for up to 30 s after its engine has ended; named at DK7 in the desktop plan), 189 (a frame each second on the page "No engine" after a click on All / Tidy), 199 (what the tests of the icon's menu do not see), 211 (an engine that is not to stay outlives a window that is ended from outside), 234 (what DK-F3a leaves open around the settings file), 255 (points 3 to 7: four long waits, and faults that no test sees).
- Checks: 163 (four kinds of fault that hardly any check would notice), 175 (checks of this phase that cannot see a fault; its point 1 is T2-3's), 177 (open findings of this phase, each with a proposal), 185 (what no mark's reader has run yet; the next one starts with it), 238 (a mount test that is red now and then, in a run that is no part of the gate).
- Documents, figures and wishes: 164 (limits for "Known": seven are in, one needs a try), 168 (views and questions asked for; rows F48 to F52 of `tracker/found-not-built.md`), 169 (four planned pages), 184 (sentences that are not true: its first point is done by DK-F1, the documents of the other two were corrected in fold 13, and the comments in the code by W39-3. The row of `desktop/README.md` on `process` was set right by DK-F4. What is left is a last look when DK25 lands).

**Who owns which file** is in the plan's section 8, under that heading, with six crossings settled there. A worker changes only the files its task owns. The point that crossing 3 left open is settled: `crates/kojast-core/src/problems.rs` has its form since `0427487` (W26c, pull request 71). The lists of problems are balanced trees whose nodes are shared with the snapshots, so a change after a snapshot copies the way to its place and not the whole list (K146). W30b has the file first, then W30d.

## For the owner

**Repaired: issue 226, the high fault that Mark 6 left in the window** (DK-F5b, `f5b5780`). A search without an answer now says so until a list comes, and "No more rows" goes with its list. Of weight high only issue 35 is open: changes on a network drive inside the folder, on Windows.

**Going on, by your word (K306):** the desktop work, since 2027-01-02. Landed since: DK-F5b, DK-C4-1 (search below a folder) and DK-F4 (whose engine it is). In work: DK-C4-2, endings and kinds (pull request 253). Then the two other forms of chunk 4, DK-F4-2, DK-F4-3, DK-F3b, issue 249, DK-C5 and DK-C6. The engine's own tasks wait for your word.

**To know, from these three landings:**

- The design note N1, which you had read, was changed to what is built: `read.below` is the folder in full and not relative to the root, and the root as the system resolves it also counts without its `\\?\` (K-DK-C4-1-2, K-DK-C4-1-3).
- DK-F4 took 413 lines for 140 expected (K311). An engine of Kojast's own that hangs is now ended after up to 26 seconds and not after 3, since it may be on its way in another window (K-DK-F4-6).
- Nobody has yet seen the new lines in a real window with a real engine.

**Repaired before the merge: issue 128, Windows** (W45-4, `0f074b1`, K296). A file that a program saved through a short path could be missing from the index for good, while the answer said `complete` and `live`. What is left are rarer cases, as old as it was: issues 157, 158, 170 and 231, and issue 206 beside them, each with its task. Issue 204 is repaired too (W45-5a).

**Landed with a finding, by your word (K285): issue 159.** In two hours of showing and putting away on hosted Windows the window's memory moved by 1.14 MB, where 1 MB is the limit. The cause is not known; its task is DK12-2. In the quiet round on your machine it moved by 0.73 MB, which is within the limit, and was still rising slowly at the end.

**Cloud agents, by your word (K300):** they work as readers, and read Mark 6. What they need before they may push is in the list "Only the owner".

**The quiet measuring round was taken on 2027-01-02,** on your word, at `8a6c0a3` (X226; the whole list is on issue 176). It stands for the figures of Marks 2, 3 and 4. The table is below, before that of Mark 1. Five of its 19 rows were not taken and two only in part; they and issue 165 are still owed, and DK-C6's round takes them (K278).

**Open by your word, to be decided later: issue 119, Linux.** What the engine cannot follow does not make the answer `partial` today: a file system of a kind that Kojast does not know, where changes from other computers can be missed, and a device, a pipe or a socket that is mounted over a file, whose time can be old. To say `partial` for all of it would do so in many containers all the time, and often for nothing elsewhere. What each costs: X-W30m-3, X-W30m-4 and X-W30m-3-1.

**Your word of 2027-01-01** (K252, K253, K260 to K267): the desktop window and the search forms of E1 are taken up, by `tracker/desktop/plan.md`, in six chunks; and after W45, W45-2 and W26d2 no new task of the list is started until you have had the report of their landings. Since then (K276 to K278): one engine seat works beside the desktop lanes, on the faults where an answer can be wrong, W45-4 first and then W30b-4, while the missed musts and the experiments wait until the desktop work is in. At most four agents run at a time (K283), on Opus, or on Fable where it pays off (K308). The landed part went into `main` after Mark 5 (K284, K305). Issues that belong together are connected now and then, and issue 196 is the map (K293).

Nothing here stops the run. What waits for you now is the list "Only the owner" above. What phase three left for you, with the answers you gave, is in `tracker/phase-3.md`, "For the owner".

**To plan from:** `tracker/found-not-built.md` has what a search could do, row by row, with what is built, what is measured and what is not, the figures beside Everything 1.5, and the findings that must not be lost.

### The quiet round, 2027-01-02: `8a6c0a3` against the start of the phase, `e3a3da4`

Three sessions in one window, none in use or disturbed; against the older build no figure got worse by more than its limit allows. All of their figures are in `bench/RESULTS.md`; the rows from "Peak" on are on issue 176. Reference is the must, or Everything 1.4.1 in the same session.

| | Reference | Before | Now |
|---|---|---|---|
| Code tree, 703,436 entries: first scan | | 3.84 s | 3.84 s |
| Search `e`, first 100 rows | 15.7 ms | 1.69 ms | 1.62 ms |
| Held for each entry, code tree and whole drive | must 80 | 89 and 92 bytes | 89 and 92 bytes: **missed**, #240 |
| Right after 20,000 files made | must 3.3 s; 0.97 s | 5.34 s | 5.66 s: **missed**, #241 |
| Whole drive, 2,857,627 entries: first scan | | 17.66 s | 17.92 s |
| Linux, 1,146,501 entries: first scan | | 6.58 s | 6.93 s |
| Peak while all rows are sent, over what is held, by path and by size | must 1.25 | 2.63 and 2.97 (`e7cebf5`) | 1.03 and 1.20: met |
| The process in the second million of changes over the first, two runs | must 1.05 | 0.994 to 1.17, hosted | 1.119 and 1.057: **missed**, #242 |
| Bytes an entry of the process after 500,000 changes, two runs | must 80 | | 93.7 and 105.0: **missed**, #242 |
| The window's memory over two hours of hide and show | may move 1 MB | 1.14 MB, hosted | 0.73 MB: met |

### Mark 1, 2026-12-31: `aa30303` against the start of the phase, `e3a3da4`

Ten landings. Three sessions in one window, none in use, disturbed or failed; `bench-compare` says "within the limits" for all three. Reference is Everything 1.4.1 in the same session, over all it holds (it holds other entries: its exclusion list). Middle values.

| | Reference | Before | Now |
|---|---|---|---|
| **Code tree, 659,689 entries** | | | |
| First scan | | 3.74 s | 3.69 s |
| Held for each entry (must 80) | | 90 bytes | 90 bytes |
| Search `e`, first 100 rows | 16.0 ms | 1.80 ms | 1.74 ms |
| Search with no match | 18.1 ms | 0.79 ms | 0.79 ms |
| Search `e` by size | 25.2 ms | 2.83 ms | 2.69 ms |
| One whole command | 163 ms | 11.6 ms | 11.5 ms |
| A new file is found after | 267 ms | 6.69 ms | 6.38 ms |
| Right after 20,000 files made (must 3.3 s) | 1.05 s | 5.84 s | 5.71 s |
| Right after a loss of events | | 3.22 s | 3.22 s |
| Peak while all rows are sent (must 1.25 times what is held) | | 204.7 MiB | 156.8 MiB, 2.63 times |
| **Whole drive, 2,767,758 entries** | | | |
| First scan | | 18.82 s | 18.52 s |
| Held | | 242.3 MiB | 243.5 MiB |
| Search `e`, first 100 rows | 16.9 ms | 6.28 ms | 6.15 ms |
| One whole command | 154 ms | 13.1 ms | 12.9 ms |
| **Linux, 1,146,501 entries** | | | |
| First scan | | 7.33 s | 7.38 s |
| Held for each entry (stretch 90) | | 159 bytes | 159 bytes |
| Search `e`, first 100 rows | | 2.94 ms | 2.78 ms |
| Right after a loss of events | | 7.02 s | 7.03 s |

**Musts that were missed at this mark,** each with its task: held for each entry on Windows, 90 to 92 bytes against 80 (W27b); right after a burst, 5.7 to 5.8 s against 3.3 (W28a); the peak while all rows are sent, 2.63 times against 1.25 (W26d2). The third is met since (the quiet round, above). Not measured at this mark: memory after 500,000 changes and after two million; both were taken in the quiet round. Of the second there were hosted figures before: on hosted Windows the process held x 1.17, 1.152, 1.045 and 0.994 in the second million of changes over the first, in four runs (W40s, W40s-2), where 1.05 is wanted; what the program itself holds, which the soak judges since W40s-2, x 1.007 and x 1.009.

1. **Three faults were found at this mark in which an answer can be wrong and say that it is right,** all by readers and none by a user. All three are repaired: issues 99 and 103 (the folder above the root renamed away and back; both older than this phase) since `e0f25ad`, and issue 102 (an answer that waited for its turn said `live`; new with W26d1) since `fd102a9`. What is left of the first two is issue 115 (task W30b-4).
2. **Ten landings cost nothing in speed or memory that a limit judges:** every such row is within its limit, and the peak while all rows are sent fell by a quarter on Windows. It did not fall on Linux (X135). One figure without a limit got worse, on two samples: the first answer while a scan runs, 0.64 ms against 0.44 on the code tree (X134).
3. **Two rules were bent by the run and are yours to confirm or reverse:** mend rounds take the hosted full gate in place of the local one (K207, against R7), and this mark was taken after the tenth landing and not the ninth (K220, K226).
4. **On Linux the first status after a loss says `live` once,** before the engine has read that events were lost, in every round and in both builds (X133). The bench counts it apart; it is not new.
5. **Everything 1.5 on the whole drive** (X131, against our build `e3a3da4`): 34 s from nothing against 18 s, searches for a text 15 to 25 ms against 3 to 6 ms, memory at rest 226 against 242 MiB. It leaves out one folder that is on the disk (X132), and after a restart it shows a stale index without saying so.

## Notes and handoff

- 2026-12-31, the opening: `phase-4` made from `main` at `e3a3da4`; the decisions K170 to K199, the findings from X100 and this page written; the tracker of phase three frozen as `tracker/phase-3.md`.
- 2027-01-01, after landing 26 (`029b384`): the session that leads the run is started anew (K268). Its hand-over file is `target/run/handover.md`, in the main checkout and not tracked.
- 2027-01-01, after landing 29: the session that leads the run was reset a second time and has taken the run up from the same hand-over file (K281). 29 landings, head `4d3fafa`.
- 2027-01-01, after landing 32: 32 landings, head `b8d876d`. Landing 30 is W45-2, 31 DK-C1b, 32 DK-C2; with them chunks 1 and 2 of the desktop plan are in, chunk 2 with its long run red (issue 159). In work: W45-4 (pull request 155) and chunk 3 (pull request 150). What the two audits found in the older documents is the second part of fold 12.
- 2027-01-01, after landing 35: 35 landings, head `97a3a83`. Landing 33 is DK-C3, 34 DK-F2, 35 DK-F1: chunk 3 of the desktop plan is in, without DK27 and W39-2, which are DK-C3b and next. Mark 5 is taken at `41aed0c` (X213), its two repairs are in, and the merge of pull request 82 is the owner's next step.
- 2027-01-01, after landing 36: 36 landings, head `0f074b1`. Landing 36 is W45-4, before the owner's merge by his word (K296). The merge of pull request 82 is his next step, when he is told that the head is green again.
- 2027-01-01, after landing 39: 39 landings, head `381b897`. Landing 37 is DK-C3b-1, 38 W39-3, 39 DK-C3b-2: the window asks every engine through the library's client, and DK27 is done. In work: W39-2 (pull request 216), DK-F3a (219), W45-5a (224). Pull request 82 is a draft again while they land.
- 2027-01-01, after landing 43: 43 landings, head `341403c`. Landing 40 is W39-2, 41 W45-5a, 42 DK-F3a, 43 DK-F5a. Mark 6 is taken at `8daf960` (X219). State: paused on the owner's word after DK-F5a (K302). Next, on his word: DK-F5b (issue 226), W45-5b (206) and the task "client answers" (230).
- 2027-01-02, after landing 46: 46 landings, head `07e2db0`. Pull request 82 is merged into `main` (`b4b541a`, K305) and the phase goes on in pull request 244, a draft. Landing 44 is DK-F5b, 45 DK-C4-1, 46 DK-F4; before them the records of the quiet round (`3de8f06`). In work: DK-C4-2 (pull request 253). Next: the two other forms of chunk 4, DK-F4-2, DK-F4-3, DK-F3b, issue 249, DK-C5, DK-C6. The engine's own tasks wait for the owner's word, and what is left of the measuring (issues 176 and 165) for DK-C6.
