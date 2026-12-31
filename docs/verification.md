# Kojast verification

How we know that the index is right: the checks that exist, as of the start of phase three (2026-12-29), and how to run each. What "right" means is in `docs/matches.md`. The plan of 2026-12-28, most of which is not built, is `reports/Verification proposal 2026-12-28.md`.

## 1. The gate

| Command | Runs |
|---|---|
| `cargo xtask check` | On this system: format, lints, all tests, compare, compare with the fault, churn with seeds 2 to 10 (the tests run seed 1), churn with new files lost for seeds 1 to 3, churn with events ignored for seeds 1 to 9, churn in shadow mode with seeds 1 to 10, the same with one of two faults in the blocks with seeds 1 to 4, the tests of the live rules with a fault in each rule, and the check that the bench records and `bench/RESULTS.md` agree |
| `cargo xtask check --quick` | The same without the faulted steps, and churn with seed 2 only, in shadow mode with seeds 1 to 3 |
| `pwsh tools/gate.ps1` | The full gate on Windows, and on Linux in a container as an ordinary user. `-Quick` and `-System windows` or `linux` narrow it |

It goes on after a red step, prints one line per step at the end, and exits with 1 if any was red. The last line counts the tests that said `SKIPPED` and passed. A step builds each form of Kojast once, however many seeds it has.

The folder `run` of the target folder keeps the whole output of every gate in a file of its own, whose name is the last line shown, and in `gate-times.jsonl` one line for each gate with the seconds of every step. On Linux that folder is in Docker's build volume; the line of times is in the output too, after `step times:`.

**CI** (`.github/workflows/ci.yml`) runs the quick gate on hosted Linux and Windows machines, for pull requests and for pushes to `main` and `phase-*`. The Linux job also checks that the code compiles for macOS. Weekly, and when started by hand, a job on a real Mac compiles, walks a tree of six entries and searches the saved index. The job `nightly` runs the full gate on both systems, then the two random checks of the blocks in full, and then the integration tests of `kojast` 20 times, once a night on `main` and when started by hand on any branch (`gh workflow run ci.yml --ref BRANCH`).

## 2. The checks

| Check | What it shows | Command |
|---|---|---|
| Fact tests | That Linux and Windows behave as the code relies on, asked of the real system | `cargo test --locked -p kojast --test disk_facts --test inotify_facts --test windows_facts --test serve_facts --test map_facts`; for the listing tools `cargo test --locked -p xtask --test listing_facts` |
| Citations | That every fact test named in a comment exists, on a system that line is built for | `cargo test --locked -p xtask --test citations` |
| The rules of the code | That the tree keeps the rules listed in `docs/engineering.md` section 2: paths, `unsafe`, `cfg`, dropped errors, dependencies, licences, the compiler | `cargo test --locked -p xtask --test rules --test packages` |
| The live rules | That `live.rs` keeps its ordering rules, event by event, without a disk | `cargo test --locked -p kojast-core --lib live::` |
| The blocks against the map | That the compact index of `crates/kojast-core/src/blocks` holds the same entries and gives the same answers as the map after each of many random changes; a listing is applied to both by the rule of `live.rs` itself, with doubled names and names that could not be read; five faults switched on in test code are each found | a few seeds in the ordinary tests; 100 seeds of 200 steps with `cargo test --release -p kojast-core --lib blocks::check -- --ignored --nocapture`, other numbers with `KOJAST_CHECK_SEEDS` and `KOJAST_CHECK_STEPS` |
| The blocks at the usual limits | The same with blocks of 512 entries and 60,000 name bytes, made-up names of up to about 250 bytes, folders of several thousand children, and answers in several shares. Near the change after every step, everything after every tenth; its last line says what was compared how often. Six more faults are each found | two seeds in the ordinary tests; 100 seeds of 200 steps with `cargo test --release -p kojast-core --lib blocks::check::usual -- --ignored --nocapture`, other numbers as in the row above. The command of the row above runs both |
| The product as a user meets it | Commands, answers, the engine, its clients | `cargo test --locked -p kojast --test acceptance --test watch --test serve` |
| Compare | That the index of `kojast index`, held by the blocks, equals the disk, three ways | `cargo xtask compare ROOT`, with ROOT empty or missing |
| Churn | That the index of `kojast watch`, held by the blocks, equals the disk after changes made while it ran | `cargo xtask churn --seed N --ops 200` |
| Shadow mode in churn | That in the running engine the blocks hold the same entries as the map after every change, are sound, and give the same answer to every question | `cargo xtask churn --shadow --seeds 100`; on both systems `pwsh tools/gate.ps1 -Shadow churn` |
| Shadow mode on a real tree | The same through one first scan and one burst of 20,000 files, compared near each change and in full after the scan and the burst | `pwsh tools/gate.ps1 -Shadow tree`: `C:\Code` on Windows, the corpus on Linux; or `cargo xtask shadow ROOT --scratch DIR`, with DIR in ROOT |
| Compare and churn, faulted | That the two can see a fault | the same with `--with-deliberate-fault` |
| Rules, faulted | That the tests of the live rules see a fault in each | a step of `cargo xtask check` |

**Compare** builds a fixture with the awkward cases (links, junctions, a loop of links, hard links, open files, folders that refuse, odd names) and takes three lists of it: what the test driver made, what the system's own tools list (`find`; `dir` and .NET), and what Kojast has. The driver is checked against the system's tools first; if they disagree, the fault is in the test or the platform, and the exit code is 2, not 1. `xtask` uses neither `kojast` nor `kojast-core`, so the two share no code and no mistake in it.

**Churn** makes a tree and changes it from a seed: the first half while the first scan runs, the rest on a live index. The scan is held until the first change is made and the first question asked, so at least one change always falls into it. The step "churn" also wants, summed over its seeds, 5 changes a seed or more in the first scan; without that number the changes could all come after it and nobody would see. Then it writes a marker file, waits until the marker has come through the feed and nothing is pending, and compares the same three ways. A red seed can be run again: the seed alone decides the changes. A red result is never retried. An index that never comes to rest ends the run with exit code 5, since nothing was compared then.

**Shadow mode** is a build of the engine that holds its index twice, as the map and as the blocks, makes every change to both, and asks both every question (`crates/kojast-core/src/index/shadow.rs`, `crates/kojast/src/shadow.rs`). At the first difference it ends with an error that names the path or the question, and the check is red with exit code 4, which is for this alone. Only `xtask` builds it; the feature alone does not build. What is compared:

- *In churn,* after every change of the index: every entry, the number of them, and whether the blocks are sound (`is_sound`), which includes that the text searches read for a name is the name in lower case. The tree has names with capitals, with letters that are not ASCII, and `node_modules`, `.git` and `target` beside `Cargo.toml`, which `tidy` hides. Half of the changes to the disk are each followed by the question for the status and all by a search, each text by path and by size, with `all` and with `tidy`.
- *On a real tree,* after every change of the index: the entry it named and all below it, the blocks it can have written and their neighbours, and the number of entries. After the scan, after the burst and after its removal: everything, as in churn, and 44 questions. It also checks that the index has as many names of the burst as were made.
- *Packing:* after each step everything is compared. The product packs so seldom that no churn and no burst would come to it, so in shadow mode the index is packed after a 32nd part of as many changes as it has entries, and in churn after a 256th, 2 blocks at a time and not 32; and a step is made after each message and question, for changes and answers to come between two steps. The last line says how many steps there were, and how many changes between two (K127).
- *Every search:* rows, order, total, and what the view hid. The answer itself is made from a snapshot of the blocks, as in the product; the owner asks both the same question when its turn comes, of the index as it is then, and the client does not wait for that. So the search is compared, not the very answer that was sent (K140). A change is compared before a snapshot has it, on a real tree only near the change; a step of packing made while nothing waits is published just before the engine asks whether it agreed. That the blocks alone have no answer is a difference too. The blocks are asked as they were for the answer: by one thread while changes waited (K142), else through the pool, with as many threads as the machine runs at once, eight at the most. The last line says how many were asked by one.

What it cannot see: the rows that are sent, and a fault in how a snapshot is taken (`Index::snapshot`), as the owner's index is compared and not the snapshot (X73); a fault in what is published when, or in what an answer says of it (the tests of `snapshot.rs` and `engine.rs` look for that); a mistake in `live.rs`, which tells both sides the same (churn and the live rules look for that); the questions `get` and `has_below` that `live.rs` asks about one path only after an error or a refused folder, which no run of churn or of a real tree has met so far (they are compared in the tests of the core); in churn, what depends on names its tree does not have, which are those that are not valid Unicode and the other things `tidy` hides (the check of the blocks against the map in the core has them); for answers, what only another question than the eleven texts would show; and on a real tree damage far from every change that is gone again before the next full comparison.

**The faulted variants** are builds of Kojast that are wrong on purpose. For compare, the walk drops every hundredth entry that is no folder (a folder that is lost would be an error, because of what is in it); it must be found. For churn there are two.

- *New files are lost* (the step "churn, faulted"): once the first scan is over, the blocks lose each new entry that is no folder and has a name of a certain kind, one in eight, whether an event or a listing brought it. It hangs on the name, so the same file is lost each time it comes and reading its folder again does not heal it. Each of 3 seeds must find it, and none can miss it by chance: the script of each leaves such a file at a path that is new on the live index (`every_seed_of_the_gate_ends_with_a_file_that_the_fault_loses`). It shows that churn sees an entry that is missing for good after a change to a live index. It does not show that churn sees an old entry that stays or an old size; the tests of `xtask/src/compare.rs` look for those.
- *Events are ignored,* every fiftieth (the step "churn, events"): at least one of 9 seeds must find it. A seed can miss it, because a folder that is read again heals what was missed (X55); at the worst figures seen, 33 of 60 seeds, all nine miss it together once in 1,300 gates, if seeds are independent. It shows that churn can see one missed event of any kind, a creation, a change or a removal, and that the engine does not heal every loss by reading all again. A seed whose index never comes to rest counts as neither found nor red, as the event that is ignored can be the marker's own. By hand: build `kojast` with the feature `deliberate-fault-ignores-every-fiftieth-event` and give it to `cargo xtask churn --seed N --program FILE`.

For shadow mode there are two: with an odd seed the blocks go on with the old details of an entry that has changed, and with an even one their `tidy` hides nothing, which only answers show. Each of 4 seeds must find its fault, by exit code 4. Such a build is not possible by accident (`crates/kojast/Cargo.toml`).

**The faulted rules** are eight more such builds, each with one rule of `live.rs` broken (`crates/kojast-core/src/fault.rs`), and for each the one test that must then be red: a listing that wins over later events (rule 4), a new folder that is not read again and a void listing that counts (both rule 5), a passing error that counts as a refusal (rule 4), a touched folder that is not listed again and a refusal below it that stands (both rule 6), a folder that is watched only after it was listed (rule 3), and a folder in the place of another that is taken for the same (rule 6). The first six tests are in `kojast-core`; the last two are in `kojast`, whose features of the same names switch the faults on, and are built on Linux only: the feed of Windows watches the whole root at once, so there they change nothing.

These faults were first made by hand in phases one and two. The others made then guard no rule of `live.rs` and are not kept as builds:

- *In the feed of Windows* (`tracker/week-1.md`, W4, with the test that saw each): `watch` does not wait for the first read; an empty batch is dropped; any spelling of a name is accepted; short names are taken as they are; lost access is not asked for; a moved root is not asked for; access to the root is not asked for.
- *In the engine and its clients* (`tracker/week-2.md`, W16, "Faults put in on purpose", and the three checks taken out after its review): 23, in `serve.rs`, `ask.rs`, `inbox.rs`, which W26c removed, and `watch.rs`, which W38 has split since.

**Known to be wrong,** with the state still `live`: on Linux a file changed through a shared memory map keeps its old time until the map is gone, and on overlayfs after that too, until its next event or the next listing of its folder (X61; decisions 6 and 11 in `docs/matches.md`; `a_change_through_a_map_is_reported_when_the_map_is_gone`, `a_change_through_a_map_on_overlayfs_is_not_reported`), and a file system mounted over a watched folder brings no event (W30); on Windows a change made through a short name that was set by hand is missed, and the state stays `live` (X29; pinned by `a_change_through_a_short_name_set_by_hand_is_missed`, which is ignored in the gate; what Windows reports is in `a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set`). `tracker/week-1.md` has it under "relied on", with a reason that is not so: an ordinary user can set one.

**Relied on and not tested** is listed where it was found: `tracker/week-1.md` under W5, and `reports/Design note, asking the running engine.md`, section 10.

## 3. Measuring

What a touch on the root of a large tree costs is taken by `bench/touch_root.py`, on both systems, once with each program. The scripts are in `bench/`, their raw output in `bench/results/raw/`, the results so far in `bench/RESULTS.md`. Nothing fails on a timing.

The blocks are timed beside the map in the test's own process on one thread: `cargo test --release -p kojast --lib timing:: -- --ignored --nocapture --test-threads 1`. With `KOJAST_INDEX_FILE` naming a file that `kojast index --root DIR --index-file FILE` wrote, the tree is that one; the file holds names of the disk and stays outside the repository. Without it a tree is made up. It prints questions, counts and times, what a snapshot costs among them, and judges nothing.

The same blocks are asked through the pool of threads, 200 times for each of three questions, by `cargo test --release -p kojast --lib pool::tests::the_time -- --ignored --nocapture`, with the same `KOJAST_INDEX_FILE`; it prints the median and the slowest 1%.

The targets are in `bench/targets.toml`. One command measures a scenario and leaves one record, `tools/measure.ps1` (its arguments and exit codes are at its head); `cargo xtask bench-compare` judges a record against the targets, and against Everything where it was asked in the same session; `cargo xtask bench-report` writes `bench/RESULTS.md` from the records, and the gate's step `bench records` is red when a record and the page disagree.

Beside the official sessions there are three tools that decide no gate and leave no record. `tools/quick-look.ps1` starts two builds by turns on one tree and prints the first scan, the memory and four questions with the ratio of the second build to the first: a few minutes, to find a slowdown before a session is spent on it. `tools/burst.ps1` makes 20,000 files below a watched tree and prints how long after the last one the index is right, hardly asked or, with `-Flood`, asked without pause. `tools/keep-awake.ps1` keeps Windows awake for a run that nobody watches. Each says at its head how it is started.

Before a push, `tools/outgoing.ps1` searches the lines the push would add for paths below a home folder and for the names in a list that is kept outside the repository (below the user's home folder, or where `KOJAST_PRIVATE_NAMES` says). It ends with 1 if it finds one, and with 2 if it has no list, since a search that knows no names would call anything clean.

## 4. Planned, not built

The section is that of `reports/Verification proposal 2026-12-28.md`.

- A simulated file system that misbehaves on purpose (2.2)
- Fuzzing of everything that reads foreign bytes (2.3)
- Runs that kill the engine, damage the saved file or take a volume away (2.5)
- A standing comparison of counts with Everything and plocate; the bench scripts compare counts when they are run (2.6)
- Generated trees of 100,000, 10 million and 30 million entries, one of long unique names and one of non-Latin names (3.1)
