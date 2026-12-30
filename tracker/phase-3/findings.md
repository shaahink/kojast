# Phase three: the findings, and where each one goes

On 2026-12-29 four independent readers, none of whom had seen the work, read the repository: the code, the plan with the prototype, the two earlier phases, and the documents and records. The orchestrator checked the findings marked **[checked]** against the code, the logs or CI itself; the others are as the reader reported them. Nothing was built or measured for this.

A finding is closed by its task's evidence file, or stays here with its reason. A new finding gets a line under "Found during the run".

Outcome is one of: the task that takes it; `left: <why>`; `next phase`.

## Code (C)

| # | Finding | Where | Outcome |
|---|---|---|---|
| C1 | The boundary planned in front of the index offered "entries in path order" as the main read. Search and `tidy` would then build a path per entry from outside, millions per question; blocks hold no paths | `answer.rs:291-304`, `view.rs:98-186` | W24, W23 |
| C2 | The map-against-blocks check was planned in `xtask`, which must not depend on `kojast` ("the oracle must share no code with what it judges") **[checked]** | `xtask/Cargo.toml` | W25: the check lives in `kojast-core`'s tests |
| C3 | Every `Unsure` reads the whole tree below again. Linux: `touch` or `chmod` on a folder is `ATTRIB` on a folder, so every watch below is given up and listed anew; on the root a full scan; `cp -a` sets times folder by folder. Windows: a name that looks like a short name and cannot be resolved makes its folder `Unsure`; `x~1` made and deleted in the root in a loop keeps the engine from ever being live. Right in the end, slow, and `behind` meanwhile **[checked, by reading]** | `feed/linux.rs:161`, `feed/windows.rs:141-155`, `live.rs:285, 308-333` | W35 |
| C4 | Any listing error other than "gone" is `Refused`: everything known below is removed, the folder is called denied, and on Linux nothing below heals it, because it is no longer watched **[checked, by reading]** | `lister.rs:109-113`, `live.rs:219-233` | W35 |
| C5 | No typed way to ask a live engine from the library: `watch` takes a reader and a writer, `ask` returns bytes, `Reply` has private fields, the client builds its request by hand and knows an error by its first bytes | `watch.rs:155-160`, `ask.rs:123-129`, `answer.rs:492-540`, `main.rs:325-341` | W38, W39 |
| C6 | `complete` with age 0 means "all the feed has delivered", not "all that is on the disk". A client that makes a file and asks at once can get `complete` with no match | `watch.rs:581-583, 314-316`, `answer.rs:97-98, 220-223` | W38 says so in the protocol's text, W36 in the decisions. Waiting until caught up: next phase |
| C7 | `watch`, `serve`, `ask` and `lister` import each other, partly for one thread helper | `watch.rs:35-37`, `serve.rs:27-28`, `ask.rs:13-15`, `lister.rs:19` | W38 |
| C8 | `watch.rs` does six jobs: wiring, the engine loop, reading requests, trust and age, bounded JSON output, the conversation on standard input | `watch.rs:180, 272, 377, 440-476, 498-546, 601` | W38 |
| C9 | The owner thread reads the disk for every event and every question (the look at the root); one slow path holds everything | `watch.rs:279, 332, 660`, `feed/windows.rs:109-111, 159, 173-176` | W26c: questions leave that thread; looks for events stay on the writer |
| C10 | Public types show the map: `Index.entries` is a public `BTreeMap`; `Found` lends `&Path` and `&Entry`, which blocks cannot | `index.rs:74`, `answer.rs:193-200, 242` | W23 |
| C11 | Seven trust fields are copied by hand between `Trust`, `Answer` and `Reply` | `answer.rs:133-141, 204-243, 321-338, 476-484, 492-537` | W38 |
| C12 | Rules listed as checked by the gate are not: licences, the list of `unsafe` files, the `cfg` text check, the core's dependencies **[checked]** | `docs/engineering.md:24-38`, `xtask/src/check.rs:49-85` | W34 |
| C13 | Each batch of the Linux feed keeps its 64 KB buffer in a queue without bound, even for one event | `feed/linux.rs:189-195` | W35 |
| C14 | Text in the library names command-line options | `answer.rs:465, 472, 572`, `watch.rs:540` | W38 |
| C15 | Listing requests that were voided stay in the listers' queue; after a loss in the middle of a scan the new listing of the root waits behind them | `lister.rs:70` | W28 |
| C16 | `view.rs` decides case rules by system; the design says by volume | `view.rs:199` | next phase; W36 records it as a known limit |
| C17 | `tidy` depends on the map's order, on addresses in memory and on a NUL trick | `view.rs:85-186` | W23: the view moves inside the index |
| C18 | Hard for a new reader: `ask.rs` `reach` (73 lines of finding, retrying and mapping errors), `main.rs` `parse` (103 lines) | `ask.rs:284`, `main.rs:109` | `reach`: W38. `parse`: left until the next command is added; a parser framework is not worth one more option |
| C19 | Tests: the helper "a folder that cannot be listed" exists six times; polling every 5 ms with limits of 30 to 60 s; reads without a limit in `tests/watch.rs` | | W22 |
| C20 | A trap for snapshots: if the owner lowers the unapplied count before it publishes, or a reader takes the snapshot before it reads the count, an answer says `complete` falsely | `watch.rs:427-433` | W24 fixes the order, W26c tests it |
| C21 | The design promises that unwatched folders are walked again on a timer; nothing does | `docs/architecture.md` section 4 | next phase; W30 marks such folders, W36 moves the promise to the proposal |

**Left alone on purpose,** on the reader's advice: the rules and structure of `live.rs`; the feed seam; both `windows_calls.rs` files; `walk.rs` as a second, independent lister; no async runtime; no trait for the transport or the index; no separate crates for a daemon, the protocol or a helper yet; the long, flat fact-test files; `inbox.rs` until W26c shows what is left of it. No unjustified swallowed error was found in product code, and no logic doubled across systems that should be shared.

**The boundary the reader sketched,** for W24 to judge and W23 to build (a concrete type, not a trait):

```rust
impl Index {
    pub fn get(&self, path: &Path) -> Option<Entry>;
    pub fn put(&mut self, path: &Path, entry: Entry) -> Option<Entry>;
    pub fn remove(&mut self, path: &Path) -> usize;         // with all below
    pub fn clear_below(&mut self, folder: &Path) -> usize;  // a refused folder keeps its entry
    /// One change. Names in `keep` are left alone (rule 4 of `live.rs`).
    pub fn set_children(&mut self, folder: &Path, listed: Vec<(OsString, Entry)>,
                        keep: &BTreeSet<OsString>) -> ChildChanges;
    pub fn len(&self) -> usize;
    pub fn snapshot(&self) -> Snapshot;                     // shared, Send + Sync
}
impl Snapshot { pub fn search(&self, what: &Matcher) -> Hits<'_>; } // text, view, order, limit, below
impl Hits<'_> {
    pub fn total(&self) -> usize;
    pub fn hidden(&self) -> usize;
    pub fn rows(&self) -> impl Iterator<Item = Row> + '_;   // paths are built here only
}
```

## Plan and prototype (P)

| # | Finding | Where | Outcome |
|---|---|---|---|
| P1 | The prototype's 41 to 45 bytes per entry come from entries pushed in path order into blocks cut to size. The engine puts names in one by one as listings arrive from several listers, and a full block splits in half. Memory and time after a real scan were never measured **[checked, by reading]** | `spikes/live-index/src/hold.rs:165-189`, `blocks.rs:44-72, 143-148`, `live.rs:245-268` | W24a measures; W25 has a listing as one change; W26b packs after the scan |
| P2 | Linux has no design for the memory target: the engine holds 333 bytes per entry there; the feed keeps each folder's path twice and `live.rs` a third time; a mark on an entry cannot turn a watch number into a folder | `feed/linux.rs:50-51`, `live.rs:128` | W24a, W24, W27 |
| P3 | "Marks in place of paths" does not fit three of the sets it was meant for: a failed name is not an entry, the root has none, and each problem carries a reason | `live.rs:229-231, 275-278` | W24: side tables stay; only `open` becomes compact |
| P4 | A snapshot can give a false `complete` | | C20 |
| P5 | The boundary before the design note draws the wrong boundary, and its list of questions lacked three: a listing applied except for touched names, remove below and keep the folder, step over a folder's children | `live.rs:219-225, 245-268` | the note comes first; W23 |
| P6 | Threads started per question cost "a good part of a millisecond" by the prototype's own note, more than a search without a match (0.21 ms); eight clients would start 64 threads **[checked]** | `spikes/live-index/Cargo.toml` | W24a measures three ways; decision 7 |
| P7 | The switch as one task changed the index, the answering thread, the writing of answers, the saved file's reader and `xtask` at once | | W26a to W26d |
| P8 | Folders whose changes may bring no event, while the answer says `complete`, were tenth and optional; completeness is the first goal | | W30, before the swap's core |
| P9 | Not covered by the prototype: a folder of 10,000 children (`list_again` compares every name with every name); a listing of unchanged names rewrites and copies blocks; a linear search among wide sizes; the limit of 60,000 name bytes never reached by the check; `tidy`; an order by time; touched names; failed entries; remove below only; ten million entries; several clients at once; non-Latin names (66 and 78 bytes, structures alone) | `blocks.rs:259-268`, `block.rs:96` | W24a, W25 |
| P10 | The comparison of designs was mostly fair: the old design of section 7 (names in order, stored once) was never built; the delta variant was handicapped; on the whole drive the delta is smaller after changes (59.2 against 68.8). The choice stands on the slowest question (122 ms against 9), on snapshots and on simplicity, not on memory | `reports/Compact index experiment.md` | W36 records it with the decision |
| P11 | A depth in place of a parent is acceptable with a cheap check: a depth rises by one at most, and only after a folder | | W25: at every packing; the model check catches the rest |
| P12 | Of the ten faults made by hand for the prototype's check, one is left | `spikes/live-index/src/check.rs:199-203` | W25 makes them anew as faults switched on in test code |
| P13 | The prototype stops compiling when the product's map and search change, because they are its model | `spikes/live-index/src/model.rs:10-15` | W24a freezes it against a named commit; W23 keeps the model in `kojast-core`'s test support |
| P14 | The speed targets would have passed a result twice as slow as Everything; "no worse than 72 ms" for one command hides a regression; 80 bytes is looser than the project's own budget of 60; the trees are not equal (Everything has 102,673 entries below `C:\Code`, Kojast 649,565) **[checked]** | | the targets in `plan.md`; W21 states both counts beside each ratio |
| P15 | W28's premise: the 80,000 events are 20,000 files made and removed, so joining events saves less than it seemed | `tracker/week-2.md`, W15 | W28 |
| P16 | Rules that contradicted each other: W28 running without the blocks it needs; "the map is gone" against a lasting shadow build; "only the orchestrator's figures count" against a worker's timing as acceptance; documents not to be edited against documents kept true | | the rules in `TRACKER.md` |
| P17 | Rules that were missing: an estimate names its conditions; a missed "must" is not "done"; nothing is built twice on an unapproved gate | | the rules in `TRACKER.md`; the gates are approved |
| P18 | The saved index in blocks would fix a file format before the layout is settled, and speeds up only `search --saved` | | next phase; W24 names what saving will need |
| P19 | An answer written as it is made must keep a client's bound of 32 MB, which today turns into an error line | `watch.rs:526-546` | W24, W26d |

## How the two phases went (R)

| # | Finding | Outcome |
|---|---|---|
| R1 | The head of the phase branch was red on hosted Linux: `a_socket_whose_server_is_gone_refuses_and_its_name_stays`, run 52634001441, on a commit of text only **[checked]** | W33 |
| R2 | An earlier red run on a commit of text only (52559458029, `a_folder_is_hidden_from_the_search_after_its_tag_appears`) was never written down, and the next push was green **[checked: the run and the test]**. The reader's reading: the marker lost at start on Linux, found again by W14's repeats | W33; every red run gets a line |
| R3 | The draft said every red run on CI was a test that knew only this machine. Of ten red runs: four were such tests, three a queue for a Mac, one the deliberate proof, one a fault of the product, one a flaky test | the sentence is gone |
| R4 | What found faults of the product: independent readers asked for a failing sequence (the comparison, W14, W16 twice, the close), tests run many times, hosted CI, faults made by hand. A clean compare or churn never went red for a real reason; the orchestrator's repeat of the gate found thresholds and measurements, not faults | second readers for more kinds of task; hosted CI in place of a doubled local gate where no engine code changed |
| R5 | W16's two regressions were seen two hours after its merge; a stop rule (a first scan over 7 s) lay inside the noise of unchanged code (5.7 to 8.2 s) | the figure before the next engine task; stops by ratio of old to new in one session (W21) |
| R6 | `docs/matches.md` and six gates were unapproved while everything was built on them | approved by the owner on 2026-12-29; W36 |
| R7 | The design documents had not changed since the first commit, because only the owner could edit them | decision 10; W36 |
| R8 | 38 rules in prose, few of them checked by a program | W34; the rules in `TRACKER.md` are fewer |
| R9 | CI runs the quick gate, which leaves out the faulted steps **[checked]** | W34: a scheduled full gate |
| R10 | Both pull requests were merged within minutes, one of 24,727 added lines | a pull request per task; the phase's pull request carries a short list of what to look at first |
| R11 | Tasks that change completeness or what is kept on disk had no second reader planned | the rule on second readers |
| R12 | Counts that were never settled: W19, nine red tests by the worker and eleven by the orchestrator; W16's review, "seven points" over nine rows | left: the branches are squashed and the runs gone; the rule stays |
| R13 | The tracker archives are 96 and 130 KB, most of it pasted evidence, and were not read again: a red run and two wrong counts went unnoticed | one evidence file per task, forty lines |
| R14 | `CLAUDE.md` said to read all of `docs/knowledge.md` first; the tracker said not to read the rest of `docs/` | W36 |
| R15 | A short name set by hand can leave the index silently wrong; the one untested reliance that week one called unsafe | W35 |
| R16 | A lister that panics leaves its folder waiting for ever | W35 |
| R17 | A red and a green commit a minute apart prove little by their order | the orchestrator runs the red commit itself, as before |
| R18 | "Processes are ended by their id" cites a record that was not found | the rule stays; it costs nothing |
| R19 | "Everything: 10 ms" was the search limited to the root, over 102,673 entries | the targets give both |
| R20 | A worker's first run reached `docs/knowledge.md` as measured, while the raw files held the orchestrator's second | figures come from records only (W21, W36) |

## Documents, records and the repository (D)

| # | Finding | Outcome |
|---|---|---|
| D1 | **A unit error under the memory target.** The engine's memory is divided by 1024 squared and labelled MB (`bench/windows/kojast_vs_everything.py:73`); the prototype's by a million (`spikes/live-index/src/measure.rs:670`); `docs/knowledge.md` subtracted them. Beside the entries the engine holds 28.6 and 27.5 bytes per entry, not 16 and 14.5 (per folder about 221 and 206, not 126 and 108). A whole engine on blocks: about 70 to 73 at first, 96 to 107 after 500,000 changes, 88 to 91 after packing **[checked: both scripts, and the arithmetic; 163.3 MiB over 649,565 entries is 263.6, the map's 152.8 MB over 649,569 is 235.2]** | W21 stores bytes; W36 corrects the text; W27 is judged against the corrected figure |
| D2 | The same in older rows: Everything's 120.9 MiB over 1,146,042 entries is 110.6 bytes, not 105; "85 to 93" is 91.1 to 93.9 in its log | W36 |
| D3 | The W15 table in `docs/knowledge.md` is marked measured and cites raw files that hold other values (a whole-drive scan of 49.2 s in the table, 29.8 s in the file; Linux 10.4 against 10.7) | W36 |
| D4 | No record a program can read; `docs/verification.md` asks for one JSON file per run and figures that are never typed; `eval/` is empty **[checked]** | W21 |
| D5 | Decisions are in at least seven places | W36: `docs/decisions.md` |
| D6 | Stale against the code. `docs/architecture.md`: "nothing is built"; seven crates; the `Source` trait and `DirId`; base, delta and merge; states and a status that do not exist; requests that do not exist; a walk of 149 s (now a median of 21.5 s); the old build order. `docs/engineering.md`: a core crate that did not exist, checks that do not run, dependencies not used. `docs/verification.md`: "none of this exists yet", five CI jobs, JSON results. `docs/matches.md`: "awaiting the owner", two "[to verify]" since tested **[checked: architecture, engineering, verification]** | W36 |
| D7 | Three tables of targets that disagree (bytes per entry: 50 to 60, 60, 80) | W21: `bench/targets.toml`; W36 deletes the others |
| D8 | `docs/knowledge.md` is 11,700 words of results, facts, lessons, direction and targets, with seven figures from informal checks without a raw file | W36, part two |
| D9 | Evidence pasted into the tracker: W5 about 20 KB, W16 about 14 KB | per-task files |
| D10 | Raw files of W11 to W19 cite commits that only the `history/*` tags reach | the twenty tags stay; from now a figure is taken on a merged commit |
| D11 | The gate's table in `docs/engineering.md` | C12 |
| D12 | `README.md` has no command to build or run, and does not say that `kojast search` asks an engine started with `watch --serve` | W36 |
| D13 | `main` required no checks; a pushed tag started a second full run of CI | done at the opening: required checks, and CI for pull requests and for pushes to `main` and `phase-*` only |
| D14 | Raw files of the phase-two engine are titled "week-one engine" | W21 |
| D15 | Raw files lack a run id, the cache's state as a field, percentiles, the compiler's version, stated units, and on Linux the image | W21 |
| D16 | `bench/results/layout-spike-2026-12-28.log` is a transcript tidied by hand and backs the 35.4 bytes per entry of the first prototype | W36 marks it historical |
| D17 | Reports have no index and most do not say whether they still hold | W36: `reports/README.md`; no file is renamed |
| D18 | Missing for a public repository with a pipe and `unsafe`: a changelog, a security note, a licence check | W36, W34. `CONTRIBUTING.md`: next phase |
| D19 | `rust-version` says 1.85; only 1.101.0 is ever built | W34 |
| D20 | `eval/results/local/` is scratch space for the bench scripts | W21 moves it under `target/` |
| D21 | Half of the commit subjects are longer than 72 characters | a rule |
| D22 | "week-N" for a phase that takes a day | the branch is `phase-3`; the old names stay in the archives and tags |
| D23 | `week-2` (merged) and `ci-red-proof` were still there, locally and on GitHub | deleted at the opening |
| D24 | 25 `unsafe` blocks, read once by a cold reader | W37 |
| D25 | Raw files name the busiest programs at each run, which the owner accepted | the logs keep them; the JSON records do not carry them (W21) |

No path under the owner's home folder and no login name was found in a tracked file (a search by pattern, not a reading of every line, and not inside `tests/golden/*.bin`).

## Found during the run

| # | Found by | Finding | Outcome |
|---|---|---|---|
| S1 | W37, the security review | The text output escapes control characters only. A name with direction-changing or invisible characters, or U+2028, is printed as it is, so `kojast search` can show a program as if it were a PDF (`answer.rs:578-585`, used at `:460`). It breaks "safe output" of the design | W41 |
| S2 | W37 | With `--json`, DEL, U+0080 to U+009F and direction-changing characters in names reach the terminal unescaped (`main.rs:342-343`, `exact_path.rs:25-28`, `watch.rs:534`) | W41 |
| S3 | W37 | A question has no time limit, and many words that all sit at the end of long names cost seconds, during which nothing is applied and nobody is answered (`answer.rs:343-361, 384-403`, `watch.rs:278-282`) | W25: a word that is part of a longer one is dropped, and the number of words is bounded. W26c: a question has a deadline and answers with an error after it |
| S4 | W37 | A program of the same user can keep all eight places taken | left: accepted with gate G4 (the design note for asking the engine) |
| S5 | W37 | The bound of 32 MiB is applied when the answer is turned into bytes, after every row was gathered and every problem copied (`answer.rs:305-319, 66-71`, `watch.rs:558-564`) | W26d |
| S6 | W37 | The overlapped operations on the pipe and the folder have no event of their own; right only with one operation at a time, which the types do not enforce (`serve/windows_calls.rs:253-321`, `feed/windows_calls.rs:80-83`) | W42 |
| S7 | W37 | Linux: the runtime folder may be reached through a link whose owner is not checked, and the path is then used again by name (`serve/linux.rs:59-73, 91-98`, `serve.rs:193`). The usual `/run/user/<uid>` is safe | W42 |
| S8 | W37 | Windows: the folder of the engine files is trusted without a look, and the pipe's name in a file is opened whatever it is; the owner is checked only after (`serve/windows.rs:41-43, 144-150`) | W42 |
| S9 | W37 | The refusal when elevated is in `Service::of_this_user` only; a program that builds a `Service` itself is served (`serve.rs:93-104`, `watch.rs:168-177`) | W42 |
| S10 | W37 | Four comments that say too much or too little: `serve/windows.rs:136`; `serve/windows_calls.rs:339-340` (a write of no bytes also gives a length of 0); `serve.rs:63-64` (error lines are not held to the bound); `feed/windows_calls.rs:86-93` and `serve/windows_calls.rs:289-290` (nothing between the start and the wait may panic) | W42 |
| S11 | W37 | Suspected, not shown: a low-integrity program of the same user may open the pipe for reading only, read the root's path and hold a place for 5 s | W42: a fact test if the case can be made without admin; otherwise listed as relied on |
| X1 | W36, part one | Comments that are stale: `answer.rs:14, 17-18` (G1 and G6 "unapproved"); `lister.rs:98, 259` and `tests/watch.rs:405, 793` (gate G3 "of `TRACKER.md`"); `xtask/src/compare.rs:3` ("still open to change"); `watch.rs:12` ("one question and one message in turn"; `inbox.rs` shares by time); the head of `ci.yml` ("every push"); `bench/windows/everything_ipc.py:35` and `spikes/live-index/src/delta.rs:1` (sections that moved to the proposals) | W22 |
| X2 | W36, part one | GitHub's private vulnerability reporting is off for the repository, and `SECURITY.md` points to it | for the owner |
| X3 | the orchestrator | A worker's worktree is cut from `main`, not from the phase branch, and lies below `.claude/worktrees/` inside the repository | each worker cuts its branch from `phase-3` by name; checks that walk the tree skip `.claude` (W34) |
| X4 | W33 | A child that is being started holds a copy of every open file until it has become the other program: a listening socket still takes clients, and a `flock` would still be held, with the engine gone. The same test was red a third time for this cause (run 52639986119, on pull request 3; its repeat was green) | the engine starts no child process. If it ever does, these two facts are read again first: `a_socket_without_its_server_takes_clients_while_a_child_has_a_copy` |
| X5 | W41 | The Linux gate could judge one worktree by another's build: every checkout is mounted at `/src` and shared one target folder, and cargo decides by the time of a file. Seen: 20 of 20 runs of old code | fixed with W41: `tools/gate.ps1` gives each checkout its own target folder |
| X6 | W41 | Three places still print what they are given: an unknown or repeated option (`main.rs:120, 154`); the system's reason beside a path in the text output; and on Linux a name that itself begins and ends with a quote looks like a quoted one in text | W42 |
| X7 | W34 | `drop(...)` on a failed send or write passes the rule for what is dropped: twice in `ask.rs`, twice in `serve.rs`, each with a comment nearby | W22: the rule also reads `drop(` of a result, or the four are written so that the rule sees them |
| X8 | W34 | `spikes/layout` is a member of the main workspace: its licences are checked, its direct dependencies are not, and cargo warns that it does not take the workspace's lints | W23, which changes the workspace: it leaves the members, as `spikes/live-index` is on its own |
| X9 | W34 | GitHub runs a schedule only from `main`: the nightly full gate starts once the phase is merged, and judges `main`. Until then the run starts it by hand on the phase branch | the run, after W34 and before the close; for the owner |
| X10 | W21 | `a_file_is_replaced_by_a_rename_in_one_step` (`tests/disk_facts.rs`) was red once on Windows, "Access is denied", while other workers built; green 20 of 20 alone. Cause not known | watched: a second time and it gets the treatment of W33 (the nightly job's 20 runs are the watch) |
| X11 | the run, nightly run 52648239766 | The first nightly run by hand was red on both systems. Linux: one seed of the faulted churn "could not compare: no change was made during the first scan" (exit 3), which is point 2 of W22. Windows: the full gate was green, and the step that runs the integration tests 20 times was red every time in the same seven tests that take a right away, because it ran under Bash | W22 for the churn. The step runs in PowerShell (fixed at once). That a program started from the Bash of Git for Windows by an administrator may list what its user is denied is noted for W42, with the refusal when elevated |
| X12 | W22 | `serve::tests::a_bad_file_costs_only_its_own_engine` was red once on Linux ("is held by an engine and is not understood"), then green alone and 20 more times. Perhaps the cause of W33: a child started at `feed/linux.rs:270` holds a copy of the lock for a moment. Not shown | W42: shown or ruled out, and the test holds off children as the socket tests do |
| X13 | W22 | `tests/serve.rs:115, 133` read an answer without a limit, as `tests/watch.rs` did before W22 | W38, which moves the protocol that these tests read |
| X14 | W22 | The rule for what is dropped cannot see a result that already has a name (`drop(name)`) | left: said in `docs/engineering.md` under "not checked yet" |
| X15 | W24a | Memory of the blocks under long change grows and packing gives back only a part: on `C:\Code` the index alone holds 57.0 bytes per entry fresh, 67.6 after 500,000 changes, 82.6 after two million, 69.9 packed after; the whole drive 68.4, 69.7, 65.8; Linux 66.6, 71.4, 72.5. Whether it levels off was not measured | W27 (what is beside the index) and W40 (the soak judges the packing triggers on both systems); if packing does not hold the must, each distinct name stored once (K31) |
| X16 | W24a | With eight clients asking at once the threads gain little: the slowest 1% on the whole drive is 49.4 ms for `e` and 70.0 by size with our own pool (`rayon` 54.2, 75.7), over the musts of 40 and 50; at ten million entries the median for `e` is 145 ms. The targets do not say how many clients they mean | W26c judges eight clients again, when answers leave the owner thread; `bench/targets.toml` says "one client" where it means one |
| X17 | W24a | Names that are not ASCII cost 79.5 bytes per entry packed where the same tree with its own names costs 54.9: 11.7 are the names' own bytes, 9.5 second copies of names with capitals that are not ASCII, 3.3 heap | W40 reports it, without a must. The better form, the bit for capitals also for those letters, is for the next phase |
| X18 | W24a | Packing a fresh index raises private memory on every tree, by 4.6 to 9.8 bytes per entry; likely the allocator, not shown | decided in the note of W24: no packing after the first scan |
| X19 | W24a | One record of the experiment was taken in use (threads on Linux, 16% load), and its script's check of a quiet machine is weaker than W21's | no gate figure rests on it; the prototype is frozen, so the check is not repaired |
| X20 | W21 | The same build measured against itself gives 0.64 to 1.11 s for `burst_made_asked_after` on a quiet machine (ratios 0.75 and 1.32 against a limit of 1.2), with bursts of 2,000 files; every other row is within 0.95 to 1.03 when quiet | the row decides no gate until it is steady; taken with four rounds or bursts of 20,000 files in the next quiet window, then judged or left as recorded |
| X21 | W21 | `es.exe` on the path is a launcher that adds about 90 ms, so the old figure of 230 ms for one command of Everything is too high by about that much | W21 asks the real program; the phase's figures use the new one |
| X22 | W21 | Everything matches `é` when asked for `e` and Kojast does not (4,500 against 5,000 on the trial tree) | recorded as a difference in each record (`matches_difference`); whether Kojast should fold marks is a question for the owner, next phase |
| X23 | W38 | After the split, search takes `Sort`, `Found`, `Answer`, `Trust` from `protocol.rs` and `protocol.rs` takes `Entry`, `Row`, `View`, `Problem` from the index side; two crates cut there would need each other | W23: `Sort` and `Found` move with search, and search stops building `Answer` |
| X24 | W38 | For a typed client: the fields of `Reply` are not public, `Report` cannot be read back, `ask` gives an error line as `Ok`, `reach` (C18) is unchanged, and the text client reads a large answer twice | W39 |
| X25 | W25 | On Windows a name of one letter and a colon, such as `a:b`, which a disk written by Linux can hold, is read as a drive: the blocks refuse it in a listing (`blocks/path.rs:33`) and take it in `put`; the map stores it without its folder (`live.rs:267`, `walk.rs:169`), and a folder named `c:x` makes `root.join` point outside the root (`walk.rs:167`, `lister.rs:64`). Not tried on a disk | W30: such a name is `failed` with its reason before anything is joined or listed, for events and listings alike; a fact test shows whether Windows lists such a name |
| X26 | W25 | The random check of the blocks runs with small blocks (2 to 9 entries, every fifth seed 65 to 200), 34 names, names under 90 bytes and one thread; the real limits (512 entries, 60,000 name bytes), a folder of over 512 children, several shares, `scan_is_over`, `is_loose` and every `Misfit` are met by hand-written tests only, and no fault covers join, pack, odd names, wide sizes, a snapshot or the merging of shares | done in W44: 100 seeds of 200 steps with no wrong answer on Windows (the worker's machine) and on hosted Linux (run 52691928635, the first full run of the new check there); one fault in `is_loose` mended |
| X27 | W25 | Nothing in the product would see entries in a wrong order: `check_depths` (`blocks.rs:291`) checks depths only, and `is_sound` exists in tests only (`blocks/tests.rs:38`). No way to a wrong order was found | `is_sound` is in the product since W44; W26a calls it in shadow mode |
| X28 | W25 | The model restates `put`, `remove` and `reconcile` by hand and never meets `Unreadable`, `Nothing` or doubled names, so a mistake in that restating passes the check; and after a match that runs over a name's end the scan goes on one byte later (`blocks/block.rs:420`), which for a block of one repeated letter and a very long word is tens of thousands of searches before `Stop` is asked | W23 gives the check the product's own `reconcile` through the boundary; the scan goes on at the name's end, with its test, before W26a |
| X29 | W35 | Windows: a change made through a short name SET BY HAND is missed while the answer says `complete` and `live`: a write through it keeps the old size, a file made in a folder through it gets no entry, a delete through it leaves the entry. `fsutil file setshortname` works without admin on a file of the user's own, which phase one held to be impossible. Older than this phase (`feed/windows.rs:143`: a name without `~` is taken as it is) | open, for the owner: a repair of about 15 lines covers names set while the engine runs; names set before it started need an open or a listing for many ordinary names, to be measured first. Fact test: `a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set` |
| X30 | W36 | The unit error of D2 was wider than recorded: the figures for anything (149, now 157), goz (101 to 105, now 106 to 110) and five sizes of saved indexes had it too | corrected in `bench/RESULTS.md`, "Before the records", from the logs |
| X31 | W36 | Six targets of the old knowledge file are not in `bench/targets.toml` or only in part: a first index on Windows under 5 s; a restart from a saved index under 1 s; a first index on Linux under 10 s cold and 2 s warm; a selective question under 10 ms at 2.7 million; a change visible in under 1 s; no slower than Everything on any standard question | for the owner: which of them are targets of this product; listed in `tracker/phase-3/w36b.md` |
| X32 | W35 | Churn hardly sees a fault in rules 4 and 6: with `refusal-below-stands` built in, 0 of 10 seeds are red on Windows and 1 of 10 on Linux; with `touched-folder-is-not-listed`, 2 of 10 on Windows. The tests of `live.rs` and the gate's faulted rules are what guard them | recorded; a churn operation that holds access away while changes are made below is next phase |
| X33 | the run | At 05:08 the drive filled: every checkout had its own build output on Windows and, since W41, its own build folder in Docker's volume, with fifteen checkouts and nobody watching free space. Docker's data disk took write errors; on restart its bootstrap reported no file system and tried to format the disk, and failed only because the disk was still attached. Docker was stopped and left for the owner; Linux verdicts after 05:08 are the hosted machines' | for the owner: copy the disk file before Docker is started. Then: one build folder in the container keyed by commit and not by checkout; `tools/gate.ps1` and `tools/measure.ps1` refuse under 10 GB free; finished worktrees lose their build output when their task is merged |
