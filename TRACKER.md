# Kojast tracker

The working list for the current phase. A session starts here, takes the first task that is `todo` and not blocked, and updates this file before it stops.

**Phase: three. The compact index in the product.** **DRAFT of 2026-12-29: nothing is started. The run begins when the owner has answered "Before the run" below.**

**Goal of the phase:** the engine answers from the compact index of W17 (blocks changed in place) and no longer from a map of paths, with everything phase two made true still true and still checked: an answer never says more than the index knows, nothing is lost silently, the detectors detect. Measured against Everything on the same tree, in the same session.

Phases one and two are closed. Their tasks, evidence and notes are in `tracker/week-1.md` and `tracker/week-2.md`; each task's steps are under the tags `history/week-N/wN`.

## Before the run: the owner's word

The run does not start on defaults this time: an outside reading named the six unapproved gates as the largest risk of the way of working, and this phase builds on all of them.

| | Decision | Proposed | If the answer is no |
|---|---|---|---|
| D1 | **Go for the compact index, with blocks changed in place** and not base, delta and merge (G5). On 2026-12-29: "I wonder if we can try with prototype into kojast for next round." | Go. The design note of W24 proposes the new text for `docs/architecture.md` section 7; the owner edits the document | The phase is only W21, W22, W23 and W28 |
| D2 | **Two new dependencies:** `memchr` (searching bytes; the prototype uses it) and `rayon` (searching on all threads) | `memchr` yes. `rayon` no: the standard library's scoped threads do what the prototype needs | Without `memchr` the search is written by hand and measured against the prototype's; a miss of the target by that cause is reported, not worked around |
| D3 | **The gates of phase two** (`tracker/week-2.md`, "Gates"): G1 a default limit of 100; G3 a file open during the scan may show an old size until its next event; G4 the design note for asking the engine, with its five points; G6 the default view is `all`, no `.gitignore` yet | Accept all four as built. G2 (a space as "and") needs the owner's line in `docs/matches.md` | The task that turns a gate comes first in the order |
| D4 | **The targets** in the table under "Targets" | As written | |
| D5 | **How far the run goes:** W21 to W28 are the phase; W29 to W31 are taken in order if the night is long enough | As written | |
| D6 | **The machine** is on mains and left alone until the run reports; Docker Desktop and Everything stay running | | Tasks are built and checked; every figure waits |

## Targets

`C:\Code` (about 650,000 entries) and the whole drive (2.7 million), on mains, through the engine as a user meets it. "Now" is the close of phase two (`docs/knowledge.md` section 2).

| | Everything | Now | Target | Stop and report if |
|---|---|---|---|---|
| No match, connected client, `C:\Code` | 10 ms | 61 ms | 20 ms | over 30 ms and the cause is the layout |
| `e`, first 100 rows | 10 ms | 66 ms | 20 ms | the same |
| No match, whole drive | not measured | 309 ms | 20 ms | |
| One command, whole program run | 230 ms | 72 ms | no worse | over 100 ms |
| Private bytes per entry, the whole engine, after the scan | 108 | 264 | 80 | over 108 |
| after 100,000 scattered changes | | not measured | 80, with packing anew | |
| First scan in `watch` | | 5.8 s | no worse | over 7 s, three runs |
| Right after a burst of 20,000 files, asked all the time | 1.1 s | 6.6 to 7.2 s | 3.3 s (as before W16); 1.5 s after W28 | |
| Peak working set, all rows asked for | 419 MB | 326 MB | 1.25 times what it holds at rest | |
| Right again after a loss of events | | 7.8 s, first scan 5.65 s | no slower than a first scan | |

**The owner's requirement** (2026-12-28, "No late surprise on speed"): the moment the compact index replaces the map (W26), compare with Everything on the same tree and the same queries. If Kojast is clearly slower and the cause is the design, the run stops there and reports.

## Read before starting

1. `CLAUDE.md`
2. `docs/architecture.md` section 0, and section 7 knowing that D1 replaces its first part
3. `reports/Compact index experiment.md`, and `docs/knowledge.md` section 2 from "The engine at the close of phase two" to "The compact index prototype, repeated"
4. The task's own "Read" line. Do not read the rest of `docs/` or `reports/` unless a task says so.

## Rules for every task

Carried from phases one and two, unchanged:

- **Test first, seen red.** The acceptance check is written and shown failing before the code that makes it pass.
- **No silent loss.** Every I/O error is counted and reported. No `.ok()`, `unwrap_or_default()` or `let _ =` on an I/O result.
- **No elevation.** If a task needs admin, stop and mark it `blocked: owner`.
- **Stay inside the fixture root.** Tests create and change files only under a temporary folder they made.
- **Do not grow code from `spikes/`.** The blocks are written again in `crates/`, with tests; the prototype is read for what it learned. Do not open the source of GPL tools (anything, FSearch, Kerything).
- **Dependencies allowed without asking:** `serde`, `serde_json`, `rustix`, `windows-sys`, and what D2 allows. Anything else is `blocked: owner`.
- **A platform behaviour the code relies on gets a fact test,** cited by name in backticks.
- **Do not edit `docs/`** except to add measured results to `docs/knowledge.md`. A design change is proposed under Notes or in a design note.
- **No test may depend on timing.** A test that needs a state makes it certain and says how.
- **The detectors must still detect** (`cargo xtask check` runs the faulted compare and the faulted churn).
- **`unsafe` stays in the two `windows_calls.rs` files.** The index has none.
- **Nothing from the owner's disk goes into a tracked file.** Before every push the outgoing diff is searched for paths under a home folder and for the owner's names. The line "busiest programs" stays in raw files (the owner, 2026-12-29: "As long as it's not personal let it go").
- **One answer shape.** Only W29 and W30 change what an answer looks like, each with `xtask` and the bench scripts in the same commit.

New in phase three, each from something that went wrong in the first two (the record is cited in `tracker/week-2.md`):

- **A check is shown to see its fault.** For every new test of a safety property, the worker takes the guarded line out by hand, shows the test red, and puts that output under Evidence. Three tests of phase two were green without their check, and the outside checker accepted 19 of 19 contradictory answers.
- **Faults made by hand are kept.** Each becomes a variant the gate can build (as the faulted compare and churn are), not a line in a report. Those of W4 and W14 were thrown away.
- **Every wait in a test has a limit that names the test.** New tests of threads, feeds or connections pass 20 times in a row on each system before the report. A lost wake-up in W16 hung a run and named nothing.
- **The model stays.** The map of paths remains in the tests and in `xtask` as what the blocks are compared with, entry by entry, after every change. In the product it is gone after W26.
- **A wrong depth misplaces everything after it without an error.** So the comparison with the model runs in the gate from W25 on, and a faulted variant with one wrong depth must be caught.
- **Each task states what it expects:** lines of product code and the files it touches. The worker reports at one and a half times and stops at twice. W16 came to 1,660 lines where 700 to 900 were expected, and nobody stopped.
- **A design note, reviewed before any code,** for W24 (the whole index) and for any task that changes threads, the protocol or the order of events. The review of W16's note found seven faults before a line was written.
- **A second reader** for every task from W25 to W28, and for any change to the checker or to a measuring script. The reader gets the diff and the rules, never the worker's argument, and is asked for a sequence that makes a claim false.
- **A count that differs is settled before the merge.** If the worker says nine tests were red and the orchestrator sees eleven, that is looked into, not written down twice.
- **Processes are ended by their id.** No worker ends a program by name; in phase two one did, and it would have ended the owner's own.

## Measuring

- **One command measures:** `pwsh tools/measure.ps1` (W21). It refuses on battery and when another program takes more than a tenth of a processor in a ten-second sample; lets Docker's machine drop its file cache; warms the folder with two runs of `kojast index`; rests two minutes; runs the script in the foreground; and writes a raw file that it never overwrites, with the commit, the power, the entries, and whether the tree was warm.
- **Old and new in one session.** The release build of the phase's first commit is kept under `target/baseline/`. A measurement runs it and the new build in turn on the same tree and reports both and the ratio. The tree grows by itself (638,835 to 649,565 entries during phase two), so rows of different days are not compared; ratios of one session are.
- **A figure counts only when the orchestrator took it** with no worker running and nothing else started meanwhile: not a build, not a gate. A gate and a measurement both run in the foreground and alone; twice in phase two the system stopped one that ran in the background.
- **Under a fifth is not a result** for a search. A scan is run three times and quoted with its least and greatest: single scans differed by 5.7 to 8.2 s on unchanged code, and by a factor of two with a cool file cache.
- **A burst is measured twice:** asked without pause, and asked only after its last file. The first way alone doubled the time in phase two and looked like a slower engine.
- **A column keeps its meaning.** When a figure starts to mean something else (as `e` did at W12 and the one-shot search at W16), it gets a new column.
- **The figure comes before the next engine task starts.** A task whose figure is worse by more than a fifth than the row before is not merged until the cause is named. W16's two losses were seen only at the close, three tasks' worth of time later. If the machine is in use, the task waits, and a task that touches no engine code is taken meanwhile.
- **Linux is measured too,** on the corpus volume, at W26 and at the close. Phase two's close measured Windows only.

## Running on both systems

As in `tracker/week-2.md`, "Running on both systems": Windows natively, Linux in the container as an ordinary user, `pwsh tools/gate.ps1 [-System windows|linux|both] [-Quick]`, CI on hosted Linux and Windows on every push, toolchain 1.101.0.

## How the phase is driven

- **Branches.** `week-3` is cut from `week-2`, which the owner merged into `main` on 2026-12-29 (pull request 2). Each task is done on `task/wN` cut from `week-3`, the red test first. The orchestrator squash-merges it and keeps the steps as the tag `history/week-3/wN`. Nobody but the owner touches `main`.
- **One worker at a time in the main checkout,** on Opus. A second may run only in a worktree of its own on files the first does not touch (a measuring script, a design note's review), and no timing taken meanwhile is quoted.
- **The orchestrator checks every task itself** before merging: the red commit red for the stated reason and for no other test, the core of the change read, the full gate on both systems, the second reader's findings verified one by one, the task's "Done when", the figure. A worker's report is not evidence.
- **CI before the merge.** The task branch is pushed and seen green on hosted Linux and Windows before it is squashed into `week-3`. Every red run on CI so far was a test that knew only this machine; phase two met one after the merge.
- **A cold review twice:** after W26, when the product stands on the new index, and at the close. A reader who has seen none of the run reads the whole diff against `week-2` and tries to make each claim false.
- **When a task stops** (red three times for one reason, twice the size, a contradiction, a "stop and report" of the targets): it is marked `blocked` with the reason, its branch is kept, and the run goes on with the next task that does not need it. After W26 stops, nothing that needs the blocks goes on.
- **The owner** follows from another device and wants the run to finish on its own. He gets the figures of each task as a table: Everything, the phase's start, now. His ideas for later go into `IDEAS.md` in his own words.

Order and what depends on what:

| Order | Task | Needs | Expected size (product code) |
|---|---|---|---|
| 1 | W21 measuring as one command, old against new | | scripts only |
| 2 | W22 what the cold review left | | under 100 lines, and tests |
| 3 | W23 a boundary in front of the index | | about 300 lines moved, none new in behaviour |
| 4 | W24 design note for the blocks in the product, reviewed | W23 | a note |
| 5 | W25 the blocks, beside the map, checked against it | W24 | about 1,100 lines |
| 6 | W26 the engine answers from the blocks | W25 | about 600 lines changed |
| | cold review | W26 | |
| 7 | W27 what the engine holds beside the entries | W26 | about 300 lines |
| 8 | W28 catching up after a burst, and after a loss | W26 | about 400 lines |
| 9 | W29 a search below a folder | W26 | about 250 lines |
| 10 | W30 folders the engine cannot follow say so | W23 | about 300 lines |
| 11 | W31 the saved index in blocks | W27 | about 400 lines |
| 12 | W32 close | all that are done | |

## Tasks

Status is one of `todo`, `doing`, `done`, `blocked: <who or what>`.

### W21. Measuring as one command, old against new
- **Status:** todo
- **Read:** `tracker/week-2.md`, the rule on measuring and "Figures by task" with its notes; `bench/common.py`; `IDEAS.md`, the entries on steadier measurements.
- **Do:** `tools/measure.ps1` as "Measuring" above describes it. In `bench/windows/kojast_vs_everything.py` and `bench/common.py`: an option that names a second `kojast` to run in turn with the first, with both figures and the ratio in the summary; the burst both ways; the scan three times; the peak working set and the entries in the summary; a raw file that exists already is an error. The same for `bench/linux/kojast_engine.sh`. No engine code.
- **Done when:** run on a small made-up tree, each refusal is shown (battery cannot be shown; a busy machine and an existing file can). Then the orchestrator takes the phase's first rows with it: `C:\Code`, the whole drive, Linux, with the build of `week-2` as both old and new, which must give ratios within a fifth of 1.
- **Evidence:**

### W22. What the cold review left
- **Status:** todo
- **Read:** `tracker/week-2.md`, W20, "Confirmed and not fixed"; and its "Notes and handoff", the surprise under W16.
- **Do:** (1) the one-shot walk treats a folder or entry that vanished during the walk as gone, as the engine does, and not as refused or failed. (2) Churn holds the first scan open until its first question is answered, so that a fast scan cannot end the run with an error. (3) `xtask/tests/citations.rs` asks for a cited test on the system the citing file is built for, and checks short names too. (4) Every read of an answer in `tests/watch.rs` has a limit that names the test. (5) The faults made by hand in W4, W14 and W16, as far as their descriptions in the two archives allow, become variants the gate builds; what cannot be made again is listed.
- **Done when:** each has its test, red first; for (3) a citation of a test of the other system, made by hand, is red.
- **Evidence:**

### W23. A boundary in front of the index
- **Status:** todo
- **Read:** `crates/kojast/src/index.rs`, `live.rs`, `answer.rs`, `view.rs`, `watch.rs`, `store.rs`, and the uses of the map in `xtask`.
- **Do:** today `answer.rs`, `view.rs`, `watch.rs`, `lister.rs` and `live.rs` reach into `BTreeMap<PathBuf, Entry>` directly, and `tidy` relies on its order. Put one type in front of it with the few questions they really ask (entries in path order from a place on; what is below a folder; one entry; add, change, remove, remove all below; how many), and move every use behind it. The map stays as the one thing behind it. No behaviour changes, no answer changes.
- **Done when:** nothing outside the new module names the map; the gate is green with no test changed except for names; old against new by W21's command gives ratios within a fifth of 1.
- **Evidence:**

### W24. Design note: the blocks in the product
- **Status:** todo
- **Read:** `reports/Compact index experiment.md`, all of it; `spikes/live-index/src` for what it does, not to copy; the opening comment of `live.rs` (the ordering rules); `inbox.rs`; `docs/architecture.md` sections 6 and 7.
- **Do:** `reports/Design note, the blocks in the product.md`, two pages at most, then an independent review of it before any code. It settles:
  1. the block: what is side by side, the bit for capitals, depth in place of a parent, sizes over 4 GiB, names that are not ASCII;
  2. who owns the index, and how a question reads it while changes are made (a copy of the list of blocks as a snapshot): which thread answers, what `pending` and `taken_at` mean then, and that a question no longer costs the feed its turn (the cause of the slower catching up in W16);
  3. how an answer is written without being made whole in memory (the cause of the peak of 326 MB), and what bounds it;
  4. where refused, failed and unwatched folders live, and the folders the lister still has to read, as marks on entries and not as paths (W27 builds it; the note decides it);
  5. when blocks are packed anew, and what that costs a question that is running;
  6. the view `tidy` and the order by size on blocks;
  7. searching on several threads without `rayon`, and what a machine with one processor does;
  8. what of the model check runs in the gate and which faulted variants it must catch;
  9. what W31 will need from the layout, so that saving does not force a second layout;
  10. the text proposed for `docs/architecture.md` section 7 and for the open faults in section 0 that this closes.
- **Done when:** the review's findings are each answered in the note or built into it, and the orchestrator has verified those that are about existing code.
- **Evidence:**

### W25. The blocks, beside the map, checked against it
- **Status:** todo
- **Read:** the note of W24; `answer.rs` for what a search must return.
- **Do:** the index of the note as a module of `crates/kojast` behind the boundary of W23, not yet used by the engine: build from a walk, every change the boundary has, search by fragments with total and limit in path and size order, below a folder. In `xtask`, a check that drives the map and the blocks with the same random changes and compares every entry and every answer after each step, part of `cargo xtask check`, with faulted variants (a wrong depth, a match that runs from one name into the next, a block split at the wrong place, a capital lost) that it must catch.
- **Done when:** the check is green for 100 seeds of 200 steps on both systems and red for each faulted variant; a timing in the test's own process on `C:\Code` and the whole drive (the worker's, rough) is within twice the prototype's.
- **Evidence:**

### W26. The engine answers from the blocks
- **Status:** todo
- **Read:** the note of W24; `live.rs`, `watch.rs`, `inbox.rs`, `lister.rs`, `serve.rs`.
- **Do:** `watch`, `search --saved` and `index` use the blocks; the map is left only in the tests and in `xtask`. Questions are answered from a snapshot as the note says. An answer for all rows is written as it is made. The saved file keeps its present format for now (W31), read into blocks.
- **Done when:** the full gate is green on both systems with the faulted compare and churn still red; a second reader has tried to make the ordering rules false on the new index; then the figures, old against new and against Everything, on `C:\Code`, the whole drive and Linux. **The stop of "Targets" is judged here.**
- **Evidence:**

### W27. What the engine holds beside the entries
- **Status:** todo
- **Read:** W17's Evidence in `tracker/week-2.md` ("What the engine holds beside the entries"); `live.rs` (`open`, `refused`, `failed`, `unwatched`), `feed/linux.rs` (the watches).
- **Do:** first measure, on both systems, what a folder costs today beside its entry (on Windows about 110 to 126 bytes; on Linux never measured, with a watch per folder). Then the marks of the note in place of paths, and packing anew by the note's rule.
- **Done when:** bytes per entry for the whole engine after the scan and after 100,000 scattered changes, on `C:\Code`, the whole drive and the Linux corpus, against the target of 80; what does not meet it is said with its cause.
- **Evidence:**

### W28. Catching up after a burst, and after a loss
- **Status:** todo
- **Read:** `tracker/week-2.md`, W15's notes on the burst and W20's recovery figures; `feed/windows.rs`; `live.rs` at `reconcile` and at `Event::Lost`; `lister.rs`.
- **Do:** (1) several events for one path in one batch become one look at the disk (a burst of 20,000 files brought 80,000 events). (2) `reconcile` finds a folder's children as a run of the index, without copying every path below it. (3) When the root is listed again after a loss, folders already asked for are not listed twice. Each with its test first; (2) and (3) touch the ordering rules and get the second reader.
- **Done when:** the burst both ways and the forced loss, old against new; the Linux forced loss on the corpus, where the first status after the engine goes on has said `live` with nothing pending while the queue was unread: how long that lasts is measured and reported, not changed.
- **Evidence:**

### W29. A search below a folder
- **Status:** todo
- **Read:** `answer.rs` (`Trust::judge`), `ask.rs`, `main.rs`.
- **Do:** `kojast search QUERY --below DIR` and the field in a request: only entries below that folder, and `status`, the reasons and the counts of refused, failed and unwatched folders judged for that folder alone. On a whole drive without admin an answer is never `complete`; for a folder of one's own it can be. An answer says which folder it speaks for.
- **Done when:** tests red first on both systems, among them: a refused folder outside DIR does not make an answer for DIR `partial`, one inside does; DIR that is not in the index is an error and not an empty answer.
- **Evidence:**

### W30. Folders the engine cannot follow say so
- **Status:** todo
- **Read:** `docs/knowledge.md` sections 5f, 5g and 5h; `feed/linux.rs`, `feed/windows.rs`.
- **Do:** fact tests first: what a folder on another file system inside the root looks like to the code on Linux (another device number; which kinds bring no events) and on Windows (a drive mounted in a folder, a network path), as far as that can be made without admin; what cannot be made is listed as relied on. Then such a folder is listed and marked as unwatched with a reason of its own, so that the answer is `partial` and says why.
- **Done when:** the facts are tests; the behaviour is tested where a fact test could make the case; the rest is listed for the owner.
- **Evidence:**

### W31. The saved index in blocks
- **Status:** todo
- **Read:** `store.rs`, `index.rs`; point 9 of W24's note.
- **Do:** the saved file holds the blocks as they are in memory, with a version in front and a check of each block, written to a temporary file and renamed. `search --saved` reads it without building anything. A file of the old format is refused with a message that says to index again.
- **Done when:** a file cut short, with a changed byte, or of another version is refused and not half-read (tests red first); `kojast search --saved` on `C:\Code`, whole program run, old against new (now 5.5 s).
- **Evidence:**

### W32. Close
- **Status:** todo
- **Do:** by the orchestrator. Every figure of "Targets" on `C:\Code`, the whole drive and Linux, old against new and against Everything, with W21's command. The second cold review. "For the owner" brought up to date. A pull request from `week-3`.
- **Done when:** the gate and CI are green on the last commit of `week-3`, and the list for the owner is complete.
- **Evidence:**

## Figures by task

Filled by the orchestrator from the raw files of `tools/measure.ps1`. Each row is one session: the build of the phase's first commit and the build after the task, in turn, on the same tree.

| After | Entries | No match, ms: old / new | `e`, ms: old / new | First scan, s (least to greatest of 3): old / new | Burst, right after, asked all the time / only at the end, s | Private MB after the scan: old / new | Peak MB | Raw file |
|---|---|---|---|---|---|---|---|---|

## Left for later, on purpose

- **A move as one event.** The blocks move a folder of 178,000 entries in 0.2 ms, but the engine learns of a move as a removal and a new listing. It needs the feeds to pair the old and the new name and `live.rs` to have a rule for it; a phase of its own.
- **Each distinct name stored once:** the next step if memory matters more (13.5 bytes per entry for names where the blocks need 22).
- **Reading `.gitignore` and `.ignore`**, "this project" as a scope, hidden and system attributes: after G6.
- **The run through the windows** (`bench/windows/gui_latency.py`) and changes to `spikes/ui`: with the owner present.
- **The agent trial** (experiment 5 of `docs/architecture.md` section 14): needs the owner's list of tasks.
- **Folder totals and largest folders:** after W27.
- **A scan with nothing in the file cache,** after a restart: needs the owner at the machine.
- **Connecting to other systems** (a VPS, Docker, a VM) and the owner's other ideas: `IDEAS.md`.

## Owner's requirements to carry forward

Stated by the owner on 2026-12-28; the full wording is in `tracker/week-2.md`.

- **No late surprise on speed:** built into W26 and "Targets".
- **Reports are a strength to keep.** Largest files stay; the order by size is in W25. Folder totals come after W27.
- **Git and common conventions** always as a view at query time that counts what it hides, never by leaving entries out of the index.

## For the owner

Open from phases one and two: points 1 to 4 and 6 to 10 in `tracker/week-1.md` as carried in `tracker/week-2.md`, and points 11 to 22 there. Of those, this phase takes up 19 (W22), 20 (W23, W28, W29, W30) and 21 (W24, W26); "Before the run" above asks for 11, 12 and 17. Still only the owner's: the review of the `unsafe` blocks (3 and 14), `docs/matches.md` (1), what is relied on and not tested (15). Pull request 2 (`week-2` into `main`) was merged by the owner on 2026-12-29.

Phase three adds to this list as it goes.

## Notes and handoff

Each session appends here: date, what was done, what is half-done, anything surprising, any proposed design change.

- 2026-12-29, late: this plan was drafted after the close of phase two, from the owner's request for a third phase: the compact index into the product, the two figures that got worse with W16, the findings of the reviews, and what the two phases taught about working and measuring. Nothing is started. The branch `week-3` holds only this file and the archive `tracker/week-2.md`.
