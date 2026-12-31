# Phase three: what each task does

The state of each task is in `TRACKER.md`. The findings named here as C, P, R or D with a number are in `findings.md` beside this file; a worker reads the ones its task names before starting.

Every worker reads first: `CLAUDE.md`, `TRACKER.md` ("How the run decides", "Rules for every task"), its task below, the findings it names. Not the rest of `docs/` or `reports/` unless the task says so.

Every task ends with `tracker/phase-3/wNN.md`: what was done, the commits, the commands that show it with their last lines, the size in lines of product code against the expected, what differs from this plan and why, new findings. Forty lines at most; links, not pasted output.

## Targets

They are in `bench/targets.toml`, one row per scenario and metric, with the figures at the close of phase two in comments (W21; the table that stood here is in commit `7c4512b`). W24a's measurements may tighten them, never loosen a "must" without a line for the owner.

`C:\Code` has about 650,000 entries, the whole drive 2.7 million. Everything's figures are over all it holds (1.19 million entries); limited to `C:\Code` it holds 102,673 of them, so each ratio is stated with both counts.

**Corrected estimate** (D1): the engine holds about 28 bytes per entry beside the entries today, not 16. So a whole engine on blocks is about 70 to 73 after a sorted build, and 88 to 91 after 500,000 changes with packing, until W27 makes the 28 smaller. Conditions: Windows, a sorted build, nothing re-measured.

## Ground

### W33. The flaky socket test; every red run recorded
- **Findings:** R1, R2, R3.
- **Read:** `crates/kojast/tests/serve_facts.rs`; run 52634001441 (`gh run view 52634001441 --log-failed`); run 52559458029.
- **Do:** (1) `a_socket_whose_server_is_gone_refuses_and_its_name_stays` connected where a refusal was expected, on a commit that changed no code. The suspected cause: another test of the same program starts a child process at that moment, and the child holds a copy of the listening socket until it has replaced itself. Show the cause first: a test that makes the race certain (a child started between the bind and the drop, held open by the test), red. Then make the fact test independent of it without a wait that hopes, and write down what the fact means for the engine, which starts no children today. If the cause is another, say which and prove that one. (2) Find out why run 52559458029 was red (`a_folder_is_hidden_from_the_search_after_its_tag_appears`, Linux, a commit of text only) and whether its cause is fixed since; if not, fix it the same way.
- **Done when:** the fact tests of `serve_facts` pass 200 times in a row in the container; both red runs have their line in `w33.md`: run, test, cause, fix.
- **Expected:** tests only, under 80 lines.

### W21. Measuring as one command, with records and one file of targets
- **Findings:** D1, D4, D7, D14, D15, D20, D25, R4, R5, R19, R20, P14.
- **Read:** `tracker/week-2.md`, the rule on measuring and "Figures by task"; `bench/common.py`; `bench/windows/kojast_vs_everything.py`; `bench/linux/kojast_engine.sh` and `.py`; `docs/verification.md` section 3.4.
- **Do:**
  1. `pwsh tools/measure.ps1`: refuses on battery and when another program takes more than a tenth of a processor in a ten-second sample (`-InUse` goes on and marks the record); lets Docker's machine drop its file cache; warms the folder with two runs of `kojast index`; rests two minutes; runs the script in the foreground.
  2. A second `kojast` named by an option runs in turn with the first on the same tree: both figures and the ratio. The build of the phase's first commit is kept under `target/baseline/`.
  3. `bench/common.py`: `record(name, subject, unit, samples)` beside `say`. `finish` writes one JSON file per run beside the log, and one line to `bench/results/index.jsonl`, which is only ever added to. Fields: schema, run id (`date-commit-scenario-system`), started, commit, dirty, rustc, scenario, script and arguments, system, power, elevated, free memory in bytes, cache `warm`, `cold` or `unknown`, in use, tree, entries of each subject, tool versions, the log's name, and the metrics: name, subject, unit, n, median, min, max, the 95th and 99th percentile when n is at least 20, the samples. Units: `ms`, `s`, `bytes`, `count`, `bytes_per_entry`. **Sizes are stored in bytes;** text says MiB where it divides by 1024 squared. The names of busy programs stay out of the JSON.
  4. Measured too: the burst both ways (asked without pause; asked only after its last file); the scan three times with its least and greatest; the peak working set; `status` round trip; the slowest 1% where n allows; a question during a burst.
  5. `bench/targets.toml`: the table above, one row per metric name, with `must`, `stretch` and, where a ratio decides, `ratio`.
  6. `cargo xtask bench-report` rewrites the part of `bench/RESULTS.md` between two marks from the records: reference, the phase's start, now; `--check` fails when it is out of date. `cargo xtask bench-compare OLD NEW` exits 1 when a ratio passes its limit. `xtask` reads the records as JSON; it still does not depend on `kojast`.
  7. A log or record that exists is an error, never overwritten. The title of a log takes the commit, not "week-one engine". Scratch files go under `target/`, not `eval/`.
  8. The same for Linux.
- **Done when:** on a small made-up tree each refusal is shown (a busy machine, an existing file); the JSON of one run is read back by a test; `bench-report --check` is red on a table changed by hand. Then the orchestrator takes the phase's first rows: `C:\Code`, the whole drive, Linux, with the build of the phase's first commit as both old and new, which must give ratios within a fifth of 1.
- **Expected:** scripts, and about 300 lines in `xtask`. Second reader: yes (a measuring script).

### W34. The gate's mechanical checks; a scheduled full gate
- **Findings:** C12, D11, D18, D19, R8, R9.
- **Read:** `xtask/src/check.rs`, `xtask/tests/citations.rs`, `docs/engineering.md` section 2, `.github/workflows/ci.yml`.
- **Do:** new steps of `cargo xtask check`, each a test in `xtask` that reads the tree (no use of `git`, so it also runs in the container), each with a fault made by hand shown red:
  1. no path under a home folder (`C:\Users\<name>`, `/home/<name>`, `/Users/<name>`) in a tracked kind of file, apart from a short list of generic names; the owner's names are searched by the orchestrator, not written into the check;
  2. dependencies: the direct ones of `kojast`, `kojast-core` and `xtask` are on a list in the check; every licence in `Cargo.lock`'s packages, read from `cargo metadata`, is MIT, Apache-2.0, BSD, ISC, Zlib or Unicode;
  3. `unsafe` appears only in the files of a list;
  4. `.ok()`, `unwrap_or_default()` and `let _ =` in product code need a comment on the line or the line before that begins `// Dropped:` and says why; the existing ones get theirs or are repaired;
  5. `cfg(target_os` and `cfg(windows)` only in the files of a list.
  Then: `rust-version` in `Cargo.toml` says what `rust-toolchain.toml` builds. A scheduled job in CI, nightly and by hand, runs the full gate on Linux and Windows and each test file changed in the last day 20 times. `docs/engineering.md` section 2: what the gate checks, and apart from it what is not checked yet.
- **Done when:** the gate is green; each new step is red for its hand-made fault; the scheduled job has run once by hand.
- **Expected:** about 250 lines in `xtask`, none in the product except comments.

### W36. The documents say what is built; one list of decisions
- **Findings:** D2, D3, D5, D6, D7, D8, D12, D16, D17, D18, R6, R7, R14, C6, C16, P10.
- **Part one, at once:**
  1. `docs/decisions.md`, only ever added to: id, date, who (the owner, or "by the run" with its rule), the decision, the reason, what was rejected, a link. It takes in: `docs/architecture.md` sections 0 and 13; the gates G1 to G6; the design note of W16, "To decide"; the fourteen decisions in `TRACKER.md`; the owner's decisions recorded in the two archives; the product direction of `docs/knowledge.md` 5a.
  2. `docs/matches.md`: approved by the owner on 2026-12-29; decision 6's reason reworded as `tracker/week-1.md` (table under W5) asks; the line for "a space means and" as proposed under W12; the two "[to verify]" that W5 tested.
  3. `docs/architecture.md`: what is built, as it is (one crate until W23, events as hints, the states an answer has, the pipe), then "next: the compact index", which W24 fills. Sections on parts that are not built (helper, seven crates, the `Source` trait, base and delta, the request kinds that do not exist, the old build order) go to `reports/` as `Design proposal 2026-12-28.md`, marked historical. Stale figures corrected (149 s is 21.5 s).
  4. `docs/verification.md`: the checks that exist, and a short list "planned, not built". `docs/engineering.md`: principles and glossary kept; the gate table is W34's.
  5. `README.md`: how to build, `kojast watch --serve`, `kojast search`, what it cannot do. `reports/README.md`: one table of every report with date and status (current, superseded by, historical); no file is renamed. `CHANGELOG.md` (what changed for a user, by phase) and a short `SECURITY.md`.
  6. `CLAUDE.md`: one reading order, the same as `TRACKER.md`'s.
- **Part two, after W21:** `docs/knowledge.md` is split: results to `bench/RESULTS.md` (generated where a record exists; the older tables kept under "before the records", with D1 to D3 corrected and each informal figure marked); what the systems do (5e to 5j) to `docs/platform-facts.md`, one line per fact with its test; lessons (section 4) to `docs/lessons.md`, short, each with its source; targets deleted in favour of `bench/targets.toml`; research (sections 1, 3, 5b to 5d, 6, 7) to `reports/`, marked historical. What is left of `docs/knowledge.md` says where each part went. Every `knowledge.md` cited in code or tests is updated; `xtask/tests/citations.rs` must stay green.
- **Done when:** the gate is green; a reader given only `docs/` can say what is built and what is decided (checked by a fresh reader who answers ten questions the orchestrator sets, from the documents alone).
- **Expected:** documents only.

### W37. A security review of the `unsafe` blocks
- **Findings:** D24.
- **Do:** an independent reader, who changes nothing, reads `crates/kojast/src/feed/windows_calls.rs` and `crates/kojast/src/serve/windows_calls.rs` with their callers: each block's `SAFETY` claim against the documented contract of the call (lifetimes of buffers across overlapped reads, handle ownership and double close, lengths and alignment of what the system writes, the access list of the pipe and who can connect, what a hostile local client can send). Also the Linux socket: its folder, its mode, the check of the peer. The report is `reports/Security review 2026-12-30.md`: a summary of at most fifteen lines for the owner, then each block with a verdict.
- **Done when:** every block has a verdict. Anything unsound or exploitable becomes a task that is done before the close.

### W41. Names in output cannot mislead
- **Findings:** S1, S2. From the security review (`reports/Security review 2026-12-30.md`).
- **Do:** the text output quotes a path that holds a direction-changing or invisible character or a line separator, as it does for control characters. JSON output writes DEL, U+0080 to U+009F and the direction-changing characters as `\uXXXX`; the value stays the same. One list of such characters, used by both.
- **Done when:** tests red first, among them a name with U+202E; a JSON answer with such names reads back to the same bytes.
- **Expected:** under 80 lines.

### W22. What the cold review left
- **Findings:** C19, R12, X1, X7.
- **Read:** `tracker/week-2.md`, W20, "Confirmed and not fixed"; its "Notes and handoff", the surprise under W16.
- **Do:** (1) the one-shot walk treats a folder or entry that vanished during the walk as gone, as the engine does. (2) Churn holds the first scan open until its first question is answered. (3) `xtask/tests/citations.rs` asks for a cited test on the system the citing file is built for, and checks short names too. (4) Every read of an answer in `tests/watch.rs` has a limit that names the test. (5) Of the faults made by hand in W4, W14 and W16, those that guard a rule of `live.rs` become variants the gate builds; the others are listed. (6) One helper for "a folder that cannot be listed", in place of six. (7) The stale comments of finding X1 say what holds now. (8) Finding X7: the rule for what is dropped also sees `drop(` of a result.
- **Done when:** each has its test, red first; for (3) a citation of a test of the other system, made by hand, is red.
- **Expected:** under 150 lines of product code, and tests.

### W35. The live rules: a shallow re-list, and errors that pass
- **Findings:** C3, C4, C13, R15, R16. A design note first (one page, in `w35-note.md`), read by a second reader before any code; the change itself read by a second reader too.
- **Read:** `live.rs`, all of it; `lister.rs`; `feed/linux.rs`; `feed/windows.rs`; `docs/platform-facts.md`, "Linux and inotify" and "Windows and `ReadDirectoryChangesW`"; `tracker/week-1.md`, W5, the reliance on short names set by hand; `tracker/week-2.md`, W14.
- **Do:**
  1. **A folder whose times or access changed is not read again with all below it.** Today `touch` or `chmod` on a folder (Linux: `ATTRIB` on a folder) and a name that looks like a short name on Windows become `Unsure`, which gives up every watch below and lists the whole tree again; on the root that is a full scan. When the folder is still the same one (Linux: device and inode; Windows: the file id, by a fact test), it is listed again by itself, and only what its listing shows as changed goes further. The rules of `live.rs` gain this case in words first.
  2. **An error that is not a refusal does not remove a tree.** Today any listing error but "gone" is `Refused`: everything below is removed, the folder is called denied, and nothing asks again. The kind of the error is kept. A refusal by access is as now. Any other (too many open files, an interrupted call, an I/O error) leaves what is known below, marks the folder with its own reason so that the answer is `partial`, and is asked again a bounded number of times, counted.
  3. A lister that panics does not leave its folder waiting for ever: the engine ends with an error that names the folder.
  4. The Linux feed copies the bytes of a batch it read, not the whole 64 KB buffer.
  5. The reliance on short names set by hand (`tracker/week-1.md`, W5): a fact test, or its line under "relied on, not tested" with what could go wrong.
- **Done when:** each has its test red first, on the system it concerns; the faulted variants of the gate are still caught; churn 100 seeds on each system; the figure for "a `touch` on the root of `C:\Code`", old against new (events applied, folders listed, seconds until `live`).
- **Expected:** about 250 lines.

### W24a. A second experiment in the prototype
- **Findings:** P1, P2, P6, P9, P13. In `spikes/live-index` only; nothing in `crates/`.
- **Read:** `reports/Compact index experiment.md`; `spikes/live-index/src`; `live.rs` at `reconcile` and `put` for the order in which a scan fills the index.
- **Do, each with records by W21's `record`:**
  1. **Filled as a scan fills it:** folder by folder, in the order listings arrive from eight listers (taken from a recorded scan of `C:\Code` and of the whole drive, or made up to that shape), name by name as `live.rs` does. Private bytes per entry, structures apart; the time to fill. Then the same with "one folder's listing as one change", and with one packing after the scan.
  2. One buffer of fixed size per block (the report's first remedy, never tried): memory after 100,000, 500,000 and two million scattered changes, and `e`.
  3. Linux, in the container, on the corpus volume: the same figures; the default allocator.
  4. Ten million made-up entries, from the name and depth statistics of the real tree; and a tree where most names are not Latin.
  5. Search on several threads three ways: `rayon`, a pool of our own that is there when a question comes, threads started per question. Median and the slowest 1% for no match, `e`, `e` by size, with one and with eight clients asking at once.
  6. A folder of 10,000 children listed again; a listing in which nothing changed (it must not rewrite a block).
- **Done when:** the records exist, and `reports/Compact index experiment 2.md` gives each as a table (the first experiment, this one, the map) with a verdict for each point of W24. The prototype is then frozen: its `Cargo.toml` names the commit of `kojast` it was built against, and nobody keeps it compiling.
- **Expected:** prototype code only.

### W24. Design note: the blocks in the product. Gate A
- **Findings:** C1, C2, C9, C20, P1 to P5, P11, P18, P19.
- **Read:** both experiment reports; `spikes/live-index/src`; the opening comment of `live.rs`; `inbox.rs`; `watch.rs` at the answering of a question; `findings.md`, section "Code", the sketch of the boundary.
- **Do:** `reports/Design note, the blocks in the product.md`, three pages at most. Each point is settled by its rule, with the figure:

| Point | Rule |
|---|---|
| The block: columns, the bit for capitals, depth in place of a parent, wide sizes and times, names that are not ASCII, the limit of name bytes | As the prototype, unless W24a's point 2 lowers memory after 500,000 changes by a tenth without slowing `e` by a fifth: then one fixed buffer |
| The boundary (W23): what the engine asks of its index | Changes by path; one folder's listing as one change that leaves the touched names alone; remove below and keep the folder; search, view and order inside; rows with paths built only for rows sent; no place leaves a snapshot |
| Who answers a question | Until W26c the owner thread. From W26c the client's thread, from a snapshot |
| A snapshot and the truth of `complete` | One lock holds the count of what is unapplied and the latest state, so that neither is seen without the other. A test that makes the other order certain is red. Who looks at the root per question is said |
| What `complete` promises | "All the feed has delivered is applied." Said in the protocol's text. Waiting until caught up is next phase |
| Search on several threads | A pool of our own if it is under 150 lines and meets the slowest-1% must; otherwise `rayon`. A machine with one processor searches on the caller's thread |
| Packing | Not after the first scan; the depths are checked then. Afterwards when the structures hold more than 1.3 times what a fresh packing would, or after as many changes as there are entries, by ranges of 32 blocks, never holding a question more than 20 ms |
| Refused, failed, unwatched | Stay side tables by path: they are small, the root has no entry, a failed name is not an entry. Only `open`, which grows with every folder, becomes compact state (W27) |
| Linux: watch number to folder | A table of folders (parent, name), not three copies of each path. W27 builds it; the note sizes it |
| An answer written as it is made | What bounds it, and what the 32 MB limit of a client becomes |
| `tidy` and the order by size on blocks | Inside the index |
| The model check | In `kojast-core`'s own tests, run by the gate; the faulted variants as faults switched on in test code. A cheap check of depths (a depth rises by one at most, and only after a folder) at every packing |
| What saving will need from the layout | Named, not built |
| The text for `docs/architecture.md`, "next: the compact index" | In the note; W23 puts it in |

- **Done when:** Gate A in `TRACKER.md` holds, or says no go.

## Swap

### W30. Folders the engine cannot follow say so
- **Findings:** P8, C21. As drafted on 2026-12-29: fact tests first for a folder on another file system inside the root (Linux: another device number, which kinds bring no events; Windows: a drive mounted in a folder, a network path, as far as that can be made without admin; the rest listed as relied on). Then such a folder is listed and marked unwatched with a reason of its own, so that the answer is `partial` and says why. Listing them again on a timer is next phase.
- **Done when:** the facts are tests; the behaviour is tested where a fact test could make the case.
- **Expected:** about 300 lines. Second reader: yes.
- **Added at the close of the first run, 2026-12-30, each test first:** X34, a failed look at the root that is not "gone" or "another folder" names the root and is tried again, and does not end the engine; X36, a touch asks again only for what was refused or given up, not for every folder without a watch; X37, a panic of the thread that reads the feed ends the engine with an error; the three lesser points of W35's fourth reader (`tracker/phase-3/w35.md`); X25, a name like `a:b` on Windows; and the cause of X10 and X40 is looked for before anything else is merged.

### W23. A boundary in front of the index, and `kojast-core`
- **Findings:** C1, C10, C17, P5.
- **Do:** (1) a crate `crates/kojast-core` with `#![forbid(unsafe_code)]` and no dependency on a system: the index, search and the view (`index.rs`, `answer.rs`'s matching, `view.rs`), the live rules (`live.rs`), the event types. Saving and loading stay in `kojast`, as functions. `exact_path.rs` moves too, as `Row` needs it; `Entry`, `Kind` and `Row` keep `serde`. `kojast-core` may use `serde` and `memchr` (`packages.rs`; `docs/engineering.md` section 3). The files of the core with `cfg` for a system are `exact_path.rs`, `view.rs` and the tests of the search (`rules.rs`). `fault.rs` and the four features of the live rules move with `live.rs`; `kojast` has features of the same names that switch them on, and prints the warning, since the core prints nothing. `xtask/src/check.rs` runs the three tests as `-p kojast-core --lib live::tests::...`; the fourth, `watch::tests::...`, stays with `-p kojast`. (2) One concrete type `Index` in front of the map, as the note has it; nothing outside its module names the map; `Index.entries` is no longer public; search and `tidy` are inside. What `walk` returns and the file holds is `SavedIndex`, in `kojast`. The map inside `Index` is called `Map`; the blocks of W25 will be `Blocks`, with the same methods. The calls of `live.rs` are walked through again on the file as W35 and W30 left it. (3) The model (the map and the naive search) is a module of `kojast-core`'s test support, so that it outlives the map in the product. The model is `Map` itself. (4) `docs/architecture.md` gets the note's text. (5) `walk` keeps the last of a doubled name, folder by folder, before the folders are walked; `from_rows` refuses doubles and rows without their folder, and only loading a file can meet them. (6) The deliberate fault of the walk drops every hundredth entry that is no folder; `docs/verification.md` says so. (7) The trees made by hand in `acceptance.rs` get the folders they lack. (8) An entry without its folder is an error, `Misfit`, which `live.rs` passes on and which ends the engine.
- **Done when:** the gate is green; old against new by W21's command gives ratios within a fifth of 1; the tests that used the map directly use the boundary or the model. Tests, red first where today's code can show it: a refused folder that vanished during a loss leaves no `denied`; a later `Nothing` or `Unreadable` in a listing takes back an earlier entry of that name; a doubled folder is walked once.
- **Expected:** about 450 lines moved or changed, no behaviour new. Second reader: yes.
- **Added at the close of the first run, 2026-12-30 (this task was not started; it is the first of the next run):** it now has W38, W35, W25, W43 and W44 below it. (1) X23: `Sort` and `Found` move to the core and search stops building `Answer`, so that nothing in the core names the protocol. (2) `crates/kojast/src/blocks` and `pool.rs` move with it; `Wanted`, `Hits`, `Stop`, `Stopped`, `Threads`, `Caller`, `Misfit` and `TooManyWords` become the boundary's; the two copies of the `tidy` rules and of the splitting of a text become one (K91). (3) **X35, with a test for each:** whether anything is known below a folder; a name whose details failed is kept by a listing, under a name that says so and not `keep` for touched names; names in `failed` without an entry; what was removed below a refused folder; a `Misfit` of `put` passed on through `Live::apply` and `Live::listed`; `TooManyWords` and a stopped search as cases of `Refusal` (K69, K70). (4) X28: the model of the blocks' check calls the product's own `reconcile`. (5) The feed's tests no longer reach `crate::lister::denied` (X38). The tests named `watch::tests::…` in older text are `engine::tests::…` since W38. Linux is judged on the hosted machines until the owner has decided about Docker (X33, X43).
- **In two parts since the second run (K102), each with its gate on both systems and its figure:**
  - **W23a, the moves.** Point (1) of "Do", and (1) and (2) of "Added at the close": the crate, the files that go into it, the blocks and the pool, X23, the gate's commands. No behaviour changes and no expected output of a test changes. Done when: the gate is green; old against new gives ratios within a fifth of 1; the orchestrator has checked that every moved file is the old one but for its paths. Second reader: for what is not a move (X23, the one copy of the `tidy` rules).
  - **W23b, the boundary.** The rest: the type `Index` and points (2) to (8) of "Do", the six points of X35 with a test each, X28, the helper of X38. "Done when" as above. Second reader: yes.

### W38. `watch.rs` in three; one protocol module
- **Findings:** C5 (first half), C6, C7, C8, C11, C14, C18.
- **Do:** moves, and no change to what goes over the pipe: (1) `engine` (the loop that owns the index), `protocol` (request and reply as types shared by server and client, the error codes, the text that says what `complete` promises), `console` (the conversation on standard input and output). (2) The client builds its request from the type and reads an error by its code, not by the first bytes. (3) The trust fields are one struct, embedded, not copied by hand between three. (4) No module of the library names a command-line option. (5) The helper for starting a named thread has one home, and `watch`, `serve`, `ask` and `lister` no longer import each other in a circle.
- **Done when:** the gate is green; `tests/golden` and the acceptance tests pass with no expected output changed.
- **Expected:** about 400 lines moved, under 150 new. Second reader: yes (the protocol).

### W25. The blocks, ported test-first, checked against the map
- **Findings:** C2, P1, P9, P11, P12.
- **Do:** in `kojast-core`, behind the boundary, not yet used by the engine. Order: (1) the model check from `spikes/live-index/src/check.rs` and `model.rs`, as the first red test; (2) `bits`, `path`; (3) `block`; (4) `blocks`: find, insert, remove, split, join, pack, and a check of all depths without packing; (5) a listing as one change; a name in `keep` breaks a run of new names, as a known name does, since it may stand between them; doubled names cannot reach it; (6) search with total and limit, by path, by size, `tidy`; on the caller's thread, through the trait `Threads`. (7) A word within another word is dropped; more than 64 words left are an error line, which a client can see: the comment on `watch`, the protocol's text and `CHANGELOG.md` say so. (8) A change of an entry keeps the flag bits it does not know. (9) The file that turns bytes back into paths, `path.rs`, has `cfg` for a system and goes on the list in `rules.rs`. Each function comes with its test, without `expect`, casts that can cut, or a search that is quadratic in a block. Not ported: `rename`, `Dead`, `delta.rs`, `ask.rs`. Tested beyond the prototype: a block at its limit of name bytes; a folder of 10,000 children; a listing in which nothing changed rewrites nothing; many wide sizes in one block; a listing whose touched name stands between two new ones. The check drives map and blocks with the same random changes and compares every entry and every answer after each step; the gate runs it; faults switched on in test code (a wrong depth, a match that runs into the next name, a split at the wrong place, a capital lost, a listing that removes a touched name) are each caught.
- **Done when:** the check is green for 100 seeds of 200 steps on both systems and red for each fault; a timing in the test's own process on `C:\Code` and the whole drive on one thread is within 1.5 times the prototype's 'blocks, packed, one thread' (records `questions`); `tidy`, which has no figure there, is no slower than on the map; packing 32 blocks is timed on both trees and on the non-Latin tree, at most 20 ms.
- **Expected:** 1,300 to 1,500 lines. Second reader: yes.

### W44. The blocks at their usual limits, before the engine uses them
- **Findings:** X26, X27, X28 (the scan), by the second reader of W25. Added by the run on 2026-12-30.
- **Do:** by a worker who did not write the blocks. (1) A second random check against the map at the usual limits (512 entries, 60,000 name bytes) with made-up names of up to about 250 bytes, folders of several thousand children, answers in several shares, snapshots, packing by ranges, `scan_is_over` and `is_loose`. (2) Order and the first names of blocks can be checked outside tests, `is_sound`. (3) After a match that runs over a name's end the scan goes on at the name's end. (4) Six more faults, each found. (5) A test that pins what the blocks do with a name like `a:b` (X25; W30 repairs the engine).
- **Done when:** both checks are green for 100 seeds of 200 steps on both systems and red for each fault; the gate is green.
- **Expected:** tests mostly. Second reader: no (it is the second reading).

### W43. A pool of our own for searching
- **Findings:** P6; decision 7.
- **Read:** `spikes/live-index/src/pool.rs`, module `own`; the note, sections 1 and 2.
- **Do:** in `kojast`, a small pool of threads that is there when a question comes, as the second implementation of the core's `Threads`; the first is the caller's thread. The caller takes shares too. With one processor no thread is started and the caller's is used. A share that is lost gives `None`, never a wait without end, and the engine then ends with an error. The pool's threads end with it. No `expect`, no `unsafe`, no new dependency. Shadow mode asks through it.
- **Done when:** each has its test, red first: the shares come back in order; a share that panics gives `None`; eight callers at once each get their own shares; one processor; the pool ends its threads. They pass 20 times in a row on each system. With one client the slowest 1% of no match, `e` and `e` by size on `C:\Code` and the whole drive is inside the must; eight clients are recorded, and judged in W26c.
- **Expected:** under 150 lines of product code, or `rayon` by decision 7; and tests. Second reader: yes (threads).

### W26a. Shadow mode
- **Findings:** P7.
- **Do:** under a feature that only tests and `xtask` build, the engine holds the map and the blocks, applies every change to both and compares them. In churn, everything after every change. On `C:\Code`, after a change what it named, all below it, the blocks it touched and their neighbours, and the number of entries; everything at the end of the scan and of the burst. Every answer is asked of both. A difference ends it with an error that names the path. Not seen: a fault in `live.rs` itself, which both sides run, and on `C:\Code` damage elsewhere that heals before the end. Answers still come from the map.
- **Done when:** point 2 of Gate B.
- **Expected:** about 200 lines.
- **Added at the close of the first run, 2026-12-30:** does not start before each of the six points of X35 has its counterpart and test (W23). Calls `is_sound` (W44) after every change in churn and at the end of the scan and the burst. Removes `expect(dead_code)` from `blocks.rs` and `pool.rs` and marks single items that stay unused (X38). The timings of the blocks and of the pool on the real trees, which W25 and W43 left open, are taken here by W21's command.

### W26b. The engine answers from the blocks. Gate B
- **Do:** `watch`, `search --saved` and `index` use the blocks, still on the owner thread; the depths are checked after the first scan, and the index is packed when it is loose, 32 blocks at a time between messages; the saved file keeps its format, read into blocks.
- **Done when:** Gate B in `TRACKER.md`.
- **Expected:** about 350 lines changed. Second reader: yes, asked to make the ordering rules false on the new index.

## Harden

### W26c. Answers from a snapshot, off the owner thread
- **Findings:** C9, C20, P4, P6. As the note has it: one lock for count, state and age, and a second for the look at the root. Two tests come first, each with a hook between the two halves that must find the lock held: publishing the state and lowering the count; looking at the root and raising the count. Each is red when the halves take the lock one by one. A third: after an idle hour, by a clock that is passed in, the first answer that says `behind` is not an hour old. A search stops after 5 s with an error line. `inbox.rs` goes.
- **Done when:** the gate; a burst asked all the time, old against new (must: 3.3 s); eight clients at once, judged against the musts for the slowest 1%, which the prototype's pool misses on the whole drive (49.4 ms for `e`, 70.0 by size); measured: publishing, the look at the root under its lock, the memory held by snapshots.
- **Expected:** about 350 lines. Second reader: yes.

### W26d. Answers written as they are made; the map leaves the product
- **Findings:** P19. An answer for all rows is not made whole in memory; the bound is the note's. The shadow feature stays for the tests.
- **Done when:** the peak working set with all rows asked for, old against new (must: 1.25 times rest).
- **Expected:** about 250 lines.

### W27. What the engine holds beside the entries
- **Findings:** P2, P3, D1. First measure what a folder costs today on both systems. Then `open` as compact state, and on Linux the table of folders in place of three copies of each path.
- **Done when:** bytes per entry for the whole engine after the scan and after 500,000 scattered changes with packing, on `C:\Code`, the whole drive and the corpus, against the musts. Beside the index at most 11.6 bytes per entry may be left on the whole drive after 500,000 changes. On `C:\Code` the index alone holds 82.6 after two million: what is missed there is reported with its cause.
- **Expected:** about 300 lines. Second reader: yes.

### W28. Catching up after a burst, and after a loss
- **Findings:** C15, P15. (1) Several events for one path in one batch become one look at the disk; the 80,000 events of the measured burst are 20,000 files made and removed, so the gain is to be measured, not assumed. (2) When the root is listed again after a loss, folders already asked for are not listed twice, and requests that were voided leave the listers' queue. (3) The Linux forced loss on the corpus: how long the first status says `live` with the queue unread is measured and reported.
- **Done when:** the burst both ways and the forced loss, old against new.
- **Expected:** about 300 lines. Second reader: yes.

### W42. What the security review found in the service
- **Findings:** S6 to S11, X6, X11, X12. Second reader: yes; it touches the two `windows_calls.rs` files.
- **Do:** (1) each overlapped operation waits on an event of its own, and the pipe is a type of its own that cannot be cloned or used for two operations at once. (2) Linux: the runtime folder is opened once, the open folder is checked, and what is in it is opened relative to it, following no link; or a link above is refused. (3) Windows: only a pipe named `\\.\pipe\kojast-` and 32 hexadecimal digits is opened, and the folder of the engine files must belong to this user. (4) The refusal when elevated is asked for where a service is claimed, not only where it is made. (5) The four comments of S10. (6) S11 as a fact test if it can be made without admin. (7) The three places of X6.
- **Done when:** each has its test red first where a test can make the case; the fact tests of `serve_facts` pass 20 times on each system.
- **Expected:** about 250 lines.

### W39. A typed client for the library
- **Findings:** C5 (second half). `Client::connect` and `Client::search` over the pipe or socket, returning the reply as a type; `kojast search` uses it.
- **Expected:** about 150 lines.

### W40. A soak, and ten million entries
- **Do:** two million scattered changes against the engine with the memory read every 100,000; ten million made-up entries loaded as an index; the tree of non-Latin names. A check in the gate of the structures' bytes per entry on a made-up tree of 100,000 entries, which does not vary between runs. The soak runs with and without the packing by number of changes, on both systems; if that trigger gains nothing it goes. If packing does not hold the must, the record says so and names the next step, each distinct name stored once (K31). The non-Latin tree is reported, without a must.
- **Done when:** the records, against the musts.

### W32. Close
- **Do:** by the orchestrator. Every target on `C:\Code`, the whole drive and Linux, old against new and against Everything. A second cold review of the whole difference to `main`. `findings.md`: every line has its outcome. "For the owner" complete. A draft pull request from `phase-3` into `main`, with a list of what to look at first.

## Next phase, on purpose

W29 a search below a folder, with completeness judged for that folder, and the order by time as something a client can ask for. W31 the saved index in blocks, its loader fuzzed. Waiting until caught up. Listing unwatched folders again on a timer. A move as one event. Each distinct name stored once. Case rules by volume and not by system. `.gitignore`; "this project" as a scope. Folder totals. The agent trial. `CONTRIBUTING.md`, before anyone is invited. Asked for `e`, `é` is found too, with an option to be exact (K105). A round of deeper optimisation once the engine answers from the blocks and the third stretch is done (the owner, 2026-12-30). Between this phase and the next, a pass to put the repository in order: the readme and its short description, the documents, how a phase is run with agents, benchmarking, the helper scripts, the file tree (the owner, 2026-12-30). The owner's ideas: `IDEAS.md`.
