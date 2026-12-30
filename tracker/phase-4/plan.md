# Phase four: the engine made solid for daily use

A plan for one unattended night of about ten hours. Written on 2026-12-30 at the close of phase three's second run, by a planner that built and measured nothing. It is to be carried out by a session that knows only this repository, so everything it needs is here or is named here.

Marks, as in `docs/lessons.md`: **[measured]**, **[code]**, **[claimed]**, **[estimate]**. A figure without a mark has its source beside it.

**Why "phase four" and not a third run of phase three.** Phase three's goal was that the engine answers from the compact index, and it does (Gate B, `tracker/phase-3/gate-b.md`). What is left of its third stretch is carried here by name, with the same task numbers. Phase three closes as it stands, with its missed musts written down; it does not stay open for them.

Contents: 1 summary for the owner · 2 his decisions · 3 decided by the run · 4 the state at the start · 5 how the night is driven · 6 the pipeline · 7 the tasks · 8 the experiments · 9 the timetable · 10 stops and risks · 11 what is cut first · 12 `IDEAS.md`, entry by entry · 13 the open issues, one by one · 14 the three lists that are not issues · 15 what the desktop window asked for · 16 what is left out.

**Who reads what.** The owner: sections 1 and 2. The orchestrator: all of it, once. A worker: section 5, its own task in section 6, 7 or 8, and "Where the lanes meet". A second reader: the rules of `TRACKER.md` and the line "Try to break" of its task.

## 1. For the owner, in plain words

**What the night is for.** Kojast became fast last night. Tonight it is made hard to break, because you will run it on your whole drive every day. Three things happen side by side:

1. **The known ways to break it are closed,** each with a test that fails first. The four bugs marked "high" on GitHub come first (a drive mounted over a folder, network folders, a hand-set short name, a name with a colon or backslash), then the ways the engine can end or hang (one failed look at its folder, a reading thread that dies unnoticed, a huge answer).
2. **What phase three postponed is taken up:** huge answers written row by row and not held whole in memory, catching up faster after many changes, less memory beside the entries, and what the security review found in the part other programs connect to.
3. **Your fear about search is answered with figures, not with a promise.** Small throwaway programs try each kind of question Everything has and Kojast lacks (below one folder or several, by ending, by a word in the path, "or" and "not", `*` and `?`, regular expressions, kind, size, time) on your real trees, beside Everything on the same machine. The same is done for a start without a scan (the saved index). Nothing of this goes into the product tonight. You get tables, and two short design notes to approve, so that the next run builds what the figures support.

Underneath, the way of working is repaired, because last night most time went into checking and measuring, not into writing code: one script lands a finished task, records are written per task and joined by a program (no more collisions in the shared documents), the one check that fails by chance is mended, and the hosted machines of GitHub do more of the long runs.

**What you find in the morning if it goes well** [estimate]:

- A branch `phase-4` with 15 to 20 small merged pull requests, every one green on both systems, and a draft pull request into `main` that closes 15 to 20 of the 33 open issues when you merge it.
- The four "high" issues repaired, or, where a system gives no way to test without administrator rights, marked honestly in every answer (`partial`, with the reason).
- One table of figures: Everything / the start of the night / now, for both real trees and Linux, taken at the end of the night with nothing else running.
- A report on search with a verdict for each kind of question (build it, rethink it, drop it), and one on the saved index. Two design notes for you to approve.
- A list "For the owner", shortest and most important first, starting with any target that is still missed and why.

**What the night will not do.** It builds no new search feature and no saved index (unless you choose so in decision 3). It does not touch `main`, asks for no administrator rights, installs nothing on your machine and adds no dependency to the product. It does not work on the desktop window. It does not try Everything 1.5 unless you set it up (decision 5). It will not reach every task below: section 11 says which go first.

**Before you go to bed (five minutes).** Mains power. Pause Windows Update for a day. Docker Desktop and Everything running. Close the desktop window, browsers and anything heavy. The run may stop the sync client for its measuring sessions and start it again, as you allowed on 2026-12-30 (K128). At least 40 GB free on drive C:.

## 2. Decisions for the owner before the run

Five. The first option of each is the one recommended. Whatever you answer is recorded in `docs/decisions.md` by the opening task. If you answer nothing, the run takes the recommended option where it needs nobody (D2, D3, D4), and for D1 and D5 the option that needs nothing from you (D1 B; D5 "no" twice).

**D1. Is phase three merged into `main` first?** (You said on 2026-12-30: once, after the switch; K106. The switch is in.)

| Option | What it means | Cost |
|---|---|---|
| **A. You merge pull request 20 tonight; the new work goes on a branch `phase-4` cut from `main`** | The nightly check on GitHub starts to run by itself (it runs only from `main`, X9). Phase four is a clean, small difference to read. Issues close when you merge phase four | Ten to twenty minutes of yours tonight: the pull request lists what to look at first. It must wait until W26c and the desktop window are in `phase-3` |
| B. No merge; the run goes on in `phase-3` | Nothing needed from you. One branch, no stacking | Pull request 20 grows from about 40 tasks to about 60 before you read it. The nightly check still does not run |
| C. No merge; `phase-4` is cut from `phase-3` | Two pull requests to merge later, in order | If the first is squashed, every commit of the second must be moved by hand. Not advised |

**D2. If the night cannot hold everything, what goes first?**

| Option | Order | Cost |
|---|---|---|
| **A. Hardening, then the experiments, then the missed targets** | The bugs that end the engine or give a wrong `complete`; then the search and saved-index experiments (they need little of the machine); then memory and the burst | The memory target (88 to 91 bytes an entry against 80) and the burst (5.9 s against 3.3) may still be missed in the morning. Both are honest today and neither is felt in ordinary use |
| B. Hardening, then the missed targets, then the experiments | Your words taken strictly ("hardening and the postponed stuff", then "also" the experiments) | The answer to "can Kojast search by path at all" may come a night later |
| C. The missed targets first | Figures first | Known bugs stay open while you start daily use |

Huge answers (W26d) count as hardening in every option: today an answer with every row of the whole drive by size is refused after 5 seconds (X71), and the desktop window can ask for that.

**D3. How far does the search work go tonight?**

| Option | What you get | Cost |
|---|---|---|
| **A. Experiments and a design note only** | A verdict with figures for every kind of question, and the form of the question on paper for you to approve. Building starts next run | Nothing new to type in the morning |
| B. As A, and then two built features if the experiments say "build": search below a folder, and by ending | `kojast search report --below DIR --ending pdf` works in the morning | Two tasks of four hours leave the night: W28a (the burst) and W27b (memory). And the form of the question is fixed before you have read the note |
| C. Build first, measure later | The feature earliest | Against the rule "a design note before code" that caught two faults in phase three; not advised |

**D4. Regular expressions and the rule on dependencies.** The product may use five crates and no other. A regular expression needs either a small matcher of our own or a crate.

| Option | What it means | Cost |
|---|---|---|
| **A. Tonight only measure, all three ways, in the throwaway folder `spikes/`; decide with the figures** | Our own small matcher, the crate `regex-lite` (no further crates [claimed]) and the crate `regex` (three further crates [claimed]) are timed on the same questions. The product is not touched | None tonight. A decision later |
| B. The rule stays for ever: only a matcher of our own | No new crate, ever | A matcher of 300 to 400 lines [estimate] that we must keep correct, and it will know fewer forms than Everything's |
| C. Allow `regex-lite` in the product now | One small crate | A decision without figures |
| D. Allow `regex` now | The fastest and most complete | Four crates more to trust and to build, without figures |

**D5. Things that need you or a right.** Each is yes or no; "no" is the default and costs nothing tonight.

| Question | If yes | If no (default) |
|---|---|---|
| a. May a job on GitHub's hosted Linux machine use `sudo` to mount a file system, for the tests of issues 34 and 35? Never on your machine | The two "high" issues about mounts get a real test of what Linux reports | Their logic is tested against a made-up table of mounts, and the fact about Linux is listed as "relied on, not tested" |
| b. Do you set up Everything 1.5 beside 1.4 before the run (a portable copy under its own instance name; one prompt for rights; about ten minutes)? | The search experiments ask 1.5 too | They ask 1.4 only; 1.5 waits for the start of the next run |

Still only yours, and not needed tonight: a second Windows account for the tests that need one; private vulnerability reporting on GitHub; whether folders the engine gave up are looked at again on a timer (issue 48; section 16).

## 3. Decided by the run, each with its reason

These are recorded in `docs/decisions.md` by the opening task as "by the planner of phase four", so that the owner can reverse them. Rule used: what keeps an answer honest, then what is simpler, then what is faster (`TRACKER.md`).

| # | Decided | Reason (short) |
|---|---|---|
| R1 | At most **two builds at one time**, kept by a lock and not by a rule in prose (T1). A measuring session takes both | Four processors and 16 GB. Three tests were red under load only (X45, X55, X65). `TRACKER.md` already says two |
| R2 | Up to **five workers** at a time after the first two hours, at most four of them on product code; they share the two build places | Reading, writing and waiting for hosted checks need no processor here. If the median wait for a build place passes 20 minutes, lane D pauses first |
| R3 | **No task is cut from an unmerged task.** Every task is cut from the head of the phase branch by name. A lane's next task starts when the files it owns are free | Squashed merges made every stacked branch a hand-made `rebase --onto` last night |
| R4 | **A task's pull request touches no shared document.** Its changelog lines, decisions and findings go into its own file `tracker/phase-4/notes/<task>.md`; a program joins them into `CHANGELOG.md`, `docs/decisions.md` and `tracker/phase-4/findings.md` at four fixed points (T2) | Every parallel pair of tasks collided in those files last night |
| R5 | **Ids without a shared counter.** A worker's decision is `K-<task>-1`, its finding `X-<task>-1`. Plain numbers are given by one hand only, the orchestrator's: from K150 and X90 on (K132 to K139, X66 to X68 and numbers up to X89 may be in use by tasks that were open at the close of phase three) | Reserved ranges cost attention and still collided. An id that names its task cannot collide |
| R6 | W30, W26d, W27 and W28 are **split** (W30a to W30f, W26d and W26e, W27b and W27c, W28a and W28b); X29 is done inside W45 | No task over two hours of a worker (W26c took 2 h 20 min and 2.4 times its lines). Split by the files each part owns |
| R7 | The owner's rule on gates (K129) **stays as it is**: the worker runs the full gate once on its last commit on both systems. What changes is that a push to the phase branch runs the full gate on the hosted machines by itself (T4) | It is the owner's decision. The hosted run was started by hand until now |
| R8 | **The red commit is shown red on the hosted machines:** the worker pushes it alone, waits for that run to end, and names the run. The orchestrator checks the run, and builds nothing for it | Two local builds per task saved; red is seen on both systems. Precedent: X39 |
| R9 | **No new tool tonight** (`cargo nextest`, `sccache`, `cargo-deny`). No rule forbids a tool, but none is written either; the gate first learns to say what each step costs (T3), and the choice is made on those figures | The product has five dependencies, so a build cache gains little [estimate]; a test runner is a change to the gate on three machines |
| R10 | **Eight clients at once are reported and judged by no must** until W47 has named the cause of the slow 1% (X70). The targets say "one client" | A must with an unknown cause would be missed every night and teach nothing |
| R11 | **Sessions compare the start of phase four with the head**, with Everything beside them: reference / before / now. The start of phase three stays in the older records | The owner's form for figures. It also takes the old engine, which once ended a Linux session for want of memory, out of the sessions |
| R12 | **A bug found tonight** that a user can meet becomes a GitHub issue at once, with the labels in use; a repaired issue gets a comment with the commit and the label `fixed, awaits merge`, and a line `Closes #N` in the phase's draft pull request | GitHub is the source of truth for bugs. It closes an issue only when the commit reaches `main` |
| R13 | Experiments live in `spikes/query` and `spikes/saved`, each a workspace of its own. They may copy from `crates/` at a named commit and may use crates the product may not. **Nothing is copied back wholesale**; what is built later is ported test-first, as phase three did | `CLAUDE.md`; decision 2 of phase three |
| R14 | An experiment decides by **Gate S** (section 8), written now | So that "build it" is not a matter of mood at six in the morning |
| R15 | The timer for folders that were given up (issue 48) is **not built**; it waits for the owner | The findings leave it to him, and it is activity while idle |

## 4. The state at the start, and what to check first

Each line is from the repository on 2026-12-30, 23:30, branch `phase-3` at `bd65f33`, or from the branch named.

- **Merged:** the engine answers from the compact index (W26b, pull request 32). Official figures: `tracker/phase-3/gate-b.md`.
- **To be treated as merged:** W26c, branch `task/w26c`, 14 commits on `bd65f33`. Whoever asks makes the answer from a snapshot; the owner thread applies, publishes and packs. It adds `crates/kojast/src/snapshot.rs` and `questions.rs`, deletes `inbox.rs`, and changes `engine.rs` by some 700 lines. Its file `tracker/phase-3/w26c.md` has the worker's figures; no record under `bench/` existed for them when this was written, and the file names no second reader. **If W26c is not in the phase branch when the run starts, stop: lanes A, B and C are planned on its files.**
- **To be treated as merged:** the desktop window, folder `desktop/`, a workspace of its own with some three hundred crates that the gate and CI do not build. On 2026-12-30 at 23:30 the branch on GitHub held only its non-drawing half; no `desktop/README.md` existed and so no list of what it wanted from the engine (section 15). No decision row records that `desktop/` stands outside the dependency rule.
- **Open issues:** 33, numbers 34 to 66, four of them `severity: high` (34 to 37).
- **Missed today** (`gate-b.md`; `w26c.md` on its branch): bytes an entry 88 and 91 on Windows, 159 on Linux, must 80. Peak with all rows 3.35 times rest, must 1.25. The index right after a burst of 20,000 files asked without pause: 5.9 s by the worker's figures, must 3.3. Eight clients on `C:\Code`: the slowest 1% of `e` 52 ms where it was 33 (X70). An answer with all rows of the whole drive by size is refused at 5 s (X71). An engine scans at every start, 18 s for the whole drive; nothing loads a saved index, and the saved file is JSON (`crates/kojast/src/store.rs`).
- **The gate** has 11 steps (`xtask/src/check.rs`), builds Kojast in 15 forms on Windows and 17 on Linux into 8 folders, and calls `cargo build` again for every seed [code]. Hosted, the step "The gate, full" took 107 s on Linux and 425 s on Windows at the median of three runs, the latest on Windows 729 s; the quick gate of a pull request takes 98 s and 198 s at the median of 25 [measured, `gh run list`, the last 40 runs]. No current figure for the full gate on this machine is in the repository; the ending run gave 10 to 12 minutes on Windows and 5 on Linux.
- **Each push to `phase-3` starts two hosted runs**, one as a push and one for the open pull request 20 [measured]. A pull request of documents alone runs the whole quick gate.
- **One red hosted run has no line anywhere:** 52780383250, by hand, `phase-3`, Linux, "The gate, full". The rule asks for one.

**The opening task (O1, the orchestrator, 20 minutes)** does, in this order:

1. `git fetch origin`. Check: W26c and `desktop/` are in the phase branch; pull request 20 is merged or not (D1). Make `phase-4` from `main` (D1 A) or go on in `phase-3` (D1 B). Below, "the phase branch" is whichever it is.
2. Check the machine: mains; 40 GB free; Docker runs a container; Everything answers; no restart pending; start the process that keeps the machine awake and write its id down. If `tools/` has no script for the quick look at speed, for the search of an outgoing difference, or for keeping awake (they lived outside the repository until now), the steps in section 5 are done by hand until T2 and T6 land.
3. Record the owner's answers to D1 to D5, and R1 to R15, in `docs/decisions.md` (K150 and on). Record run 52780383250 under the findings. Close the issues that W26c repaired, if its merge did not (likely issue 47: read X52 and K141 first).
4. Rewrite the head of `TRACKER.md` for phase four: the state, this plan as the plan, the task table of section 7 with every status `todo`, the rules of section 5 where they differ. Make `tracker/phase-4/findings.md` with the head of phase three's. This is one pull request of documents.
5. Make the label `fixed, awaits merge`. Open the draft pull request of the phase into `main` as soon as the branch has a commit of its own.
6. Build what the sessions compare: `pwsh tools/measure.ps1 -Build <the start of phase four>`.
7. **What phase three still owes:** a Linux record of its last commit that is not marked disturbed (K128), and official records for W26c if the ending run left none. If owed, they are taken in window 0 (section 9).

## 5. How the night is driven

`TRACKER.md`, "How the run decides without the owner" and "Rules for every task", hold as they stand. What is added or changed:

**Seats.** A, B, C, D are lanes of product code; E is the experiments; T is the pipeline, in the first two hours. One worker per seat, a fresh worker for every task, on Opus (not Fable: the owner's standing wish). Second readers are extra and short-lived.

**The two build places (R1).** Every `cargo`, `docker` and test command of a worker, a reader or the orchestrator goes through `pwsh tools/slot.ps1 -- <command>` once T1 has landed. Until then the rule is prose: nobody builds while a session measures, and the orchestrator says when. A worker that waits for a place writes or reads meanwhile; it may also push and let the hosted quick gate build for it.

**What a worker is given:** `CLAUDE.md`, `TRACKER.md`, its task here, the findings it names. And these rules, in every brief:

- Cut your branch `task/<id>` from the phase branch **by name**, after `git fetch origin`. A worktree is cut from `main` by default, which is wrong (X3).
- Change only the files your task owns. If you need another, stop and say so.
- Write no line into `CHANGELOG.md`, `docs/decisions.md`, a findings file or `TRACKER.md`. They go into your notes file.
- Push the red commit alone and wait until its hosted run has ended red (R8).
- End no process except by its id, and only one you started.
- Nothing from the disk of the machine goes into a tracked file: no real file name, no path under a home folder. Replay files, saved indexes and screenshots stay outside the repository.
- At one and a half times your expected size, say so. At twice, stop at the next green state (`TRACKER.md`).
- Push your branch at every green state, so that nothing is only on this machine.

**What a worker returns:** its notes file `tracker/phase-4/notes/<task>.md`, forty lines at most, beginning with this block, which a script and the orchestrator read first:

```
task:     W30a
status:   done | stopped at green, the rest is <new id> | blocked: <why>
head:     <commit>          red: <commit>, hosted run <id>, red in <tests>
gate:     windows GREEN <log>, linux GREEN <log>; hosted quick <run id>
lines:    product +N -M (expected E); tests +N
closes:   #37
differs:  none | <one line each>
```

Then: what was done; the commands that show it, with links and not pasted output; and four sections with fixed headings that T2's program reads: `## Changelog`, `## Decisions`, `## Findings`, `## Bugs for GitHub`.

**What the orchestrator reads back:** the block; "differs"; the findings; the reader's report. Not the diff as a whole: its core only, where the task changes the live rules, the index or the protocol.

**What is decided by a program and not by a model:** whether checks are green and the head is the commit that was gated (T2); whether the outgoing difference holds a private name (T2); whether a must is missed (T5); whether the machine is quiet (`tools/measure.ps1`); whether two builds run (T1); whether an experiment says "build" (Gate S, by its table).

**Second readers.** As in phase three: for every task that changes the live rules, the threads, the protocol, the index, a checker or a script that measures or merges. The reader gets the difference, the rules and the line "try to break" of the task, never the worker's argument. A reader who runs things finds what a reader who reads does not (the slower all-rows answer and the thin proof of packing were found by running), so a reader runs where the task says so, through a build place, with its harness kept outside the repository and named in the notes.

**Landing a task** (by `tools/land.ps1` once T2 has landed; by hand in this order until then): fetch; rebase on the phase branch; search the outgoing difference for home folders and the owner's names (the names are in a file outside the repository, named by an environment variable); push with lease; wait for the hosted checks, trying a `gh` call that timed out up to three times; squash-merge with a first line of at most 72 characters; comment on the issues it closes; remove the build output of its checkout on Windows and in Docker's volume. No branch is deleted.

**Speed.** A task that could change speed gets the quick look before its merge (K123): both release builds in turn, a first scan and four questions, three rounds, about three minutes, both build places held. Worse by more than a fifth: not merged until the cause is named. Official sessions are only in the three windows of section 9.

## 6. The pipeline: what saves time, in order of value for cost

Savings are estimates for a night of about twelve landed tasks. The first four pay back the same night and start in the first hour.

| # | Change | Saves [estimate] | Risk |
|---|---|---|---|
| T1 | A lock: two builds at a time, none during a session | One spoiled session (20 to 30 min) on some nights; fewer reds under load, each of which costs a repeated gate (15 min) | A worker that builds around it. A lock that is left behind: none, it is released when its process ends |
| T2 | Records per task, joined by a program; landing by one script | 10 to 15 min of the orchestrator per task: no conflicts in four shared files, no hand-made rebase, search, wait and merge. About 2 to 3 hours of attention a night | A script that merges at night. It refuses on anything unexpected and has a dry run; the hand-made order stays in section 5 |
| T3 | The gate: the step that is red by chance is mended (X55); two tests that are red under load are mended (X45, X65); one build per step and not per seed; the gate's whole output is kept in a file | About one gate in three was repeated for X55: 4 of 12 gates, an hour. 10 to 30 s a gate for the builds | A weaker check. The mended step is shown red for its fault first, and read by a second reader |
| T4 | CI: a push to the phase branch runs the **full** gate hosted (today it runs the quick gate twice); documents alone run the text rules only; long runs (100 shadow seeds, the blocks in full, the soak) can be started by hand as jobs of their own | 3 to 4 min per pull request of documents; no hand-started full run after each merge; the long runs cost this machine nothing | A required check that never reports, if a job is skipped and not ended early. The job ends green early and is never skipped |
| T5 | `bench-compare` counts the musts that are missed and says so in its last line and in one line a script can read (X41); the targets that stood only in comments become rows | The orchestrator no longer reads tables to find a missed must; a false "within the limits" cannot happen | Low |
| T6 | A made-up tree that never changes, made from a seed, for the quick look and as a fourth scenario; the quick look becomes a command | A steadier quick look: `C:\Code` holds this repository's own checkouts and build output, so the tree under measurement changes while workers build. One avoided session (25 to 30 min) on most nights | A made-up tree is not a real one. It decides no gate |
| later | `cargo nextest`; a build cache; churn seeds side by side; shorter sessions | Not known. T3's file of step times says where the gate's minutes go | See R9 |

### T1. Two builds at a time, none while measuring
- **Why:** lesson of three nights; X45, X55, X65; X33's leftover.
- **Do:** `tools/slot.ps1`, about 60 lines [estimate]: two named mutexes of the system; a build takes whichever is free and waits otherwise, saying so once a minute; a session takes both. A mutex is released when its process ends, so nothing is left behind. `tools/gate.ps1` and `tools/measure.ps1` take their places themselves. `tools/measure.ps1` refuses under 10 GB free, as the gate does (X33). Each wait is written, with its length, to a file under `target/`.
- **Owns:** `tools/slot.ps1`, `tools/gate.ps1`, `tools/measure.ps1`. **Not:** `xtask/`.
- **Red first:** a third build started while two hold their places is still waiting after ten seconds; a session started while a build runs waits.
- **Done when:** both shown; a session started with `-InUse` on a made-up tree still measures. **Expected:** 90 lines of script. **Second reader: yes** (a measuring script): try to hold a place for ever, and to build during a session.

### T2. Records per task, and landing by script
- **Why:** R3, R4, R5, R12.
- **Do:** (1) `cargo xtask notes fold`: for every file in `tracker/phase-4/notes/` it adds the rows under `## Changelog`, `## Decisions` and `## Findings` to `CHANGELOG.md`, `docs/decisions.md` and `tracker/phase-4/findings.md`, each row once, known by its id; existing rows are never rewritten. `cargo xtask notes check` is red when a notes file lacks its block or a row its id. The precedent is `bench-report`, which rewrites a part of a page from records (`xtask/src/bench.rs`). (2) `tools/land.ps1 -Task <id>`: the steps of "Landing a task" in section 5, with `-DryRun`; it refuses when a check is not green, when the head is not the commit the notes name as gated, or when the search finds something. (3) `tools/red.ps1`: pushes a red commit alone, waits for its hosted run, and says which tests were red.
- **Owns:** `xtask/src/notes.rs` (new), one arm in `xtask/src/main.rs`, `tools/land.ps1`, `tools/red.ps1`. **Not:** `xtask/src/check.rs`, `bench.rs`.
- **Red first:** a notes file with two rows folded twice gives two rows, not four; a row without an id is red.
- **Done when:** T1 or T4 is landed by the script, first dry, then for real. **Expected:** 150 lines in `xtask`, 200 of script. **Second reader: yes:** try to make it push a private name, merge on a red check, or fold a row twice.
- **If it has not landed by hour 2:** tasks are landed by hand; the notes files are written all the same and folded at the close.

### T3. The gate: no red by chance, and what each step costs
- **Why:** X55; X45 and X65; list (b) 1, 3, 4, 5.
- **Read:** `xtask/src/check.rs`, `churn.rs`, `index_dump.rs`; `docs/verification.md` section 2; X55 in `tracker/phase-3/findings.md`.
- **Do, in this order, stopping at a green state if the size runs out:** (1) "churn, faulted" no longer rests on a fault that a new listing heals. Either a second fault that nothing heals (the engine drops every fiftieth entry it is about to keep, whatever brought it), of which every seed must be red, with the old fault reported and never red; or the old fault over 20 seeds with at least 6 red. Choose by this rule: five rounds in a row on a busy machine give no red, and the step grows by at most 60 s. (2) `dot_net_gives_the_size_a_file_has_now_when_asked_by_path` waits for what it wants to see, or states the fact as "old or new". (3) One `cargo build` per step, not per seed; churn seed 1 is not run twice. (4) The gate writes its whole output to a file under `target/` and one line of step times to `target/gate-times.jsonl`.
- **Owns:** `xtask/src/check.rs`, `churn.rs`, `index_dump.rs`, `xtask/tests/listing_facts.rs`, the fault features in `crates/kojast/Cargo.toml` and `crates/kojast-core/src/fault.rs`. **Not:** `bench.rs`, `main.rs` beyond a flag.
- **Red first:** with the new fault built in, every seed is red; with the fault made to do nothing, the step is red.
- **Done when:** the full gate is green five times in a row on Windows while another build runs. **Expected:** 150 lines. **Second reader: yes** (the checker): find a fault of the engine that the mended step no longer sees and the old one saw.

### T4. CI: the full gate on a push, documents alone, long runs by hand
- **Why:** R7; X9; list (b) 12 and 17; the double runs.
- **Do:** in `.github/workflows/ci.yml`: a push to `main` or `phase-*` runs `cargo xtask check` (full) on both systems; a pull request runs the quick gate as now. A first step lists the changed paths; if all are documents (`*.md`, `tracker/`, `reports/`, `docs/`), the job runs `cargo test --locked -p xtask --test rules --test citations --test packages` and `cargo xtask bench-report --check`, and ends green. The job is never skipped, so the required checks always report. `workflow_dispatch` takes an input that starts one long run alone: `shadow-100`, `blocks-full`, `tests-20`, `soak`. A cache for the registry and the dependencies, by an action pinned to a commit. With D5a: a job `mounts` that may use `sudo`.
- **Owns:** `.github/workflows/ci.yml` only.
- **Red first:** a pull request that changes one document and puts a path under a home folder into it is red by the text rule, on the short way.
- **Done when:** that; a push to the phase branch shows the full gate on both systems; `gh workflow run ci.yml --ref <branch> -f run=shadow-100` runs that alone. **Expected:** 80 lines. **Second reader: yes:** find a change of code that takes the short way.

### T5. `bench-compare` counts the musts
- **Why:** X41; K108; R10; R11; list (b) 13.
- **Do:** the last line of `cargo xtask bench-compare` says how many musts are missed and names them; with `--line` it prints one line of JSON (red ratios, stop rule, musts missed, records that decide nothing). "WITHIN THE LIMITS" is said only when no must is missed. The gate's step "bench records" says when no record of the product exists. New rows in `bench/targets.toml`: memory on Linux; a change seen in under 1 s; a selective question under 10 ms at 2.7 million entries; a start from a saved index under 1 s (no figure yet); the time and the peak of an answer with all rows; eight clients, as figures without a must (R10). `phase_start` names the start of phase four; `bench-report` shows reference / before / now.
- **Owns:** `xtask/src/bench.rs`, `bench/targets.toml`, `xtask/tests/records/`. **Not:** `tools/measure.ps1` (T1).
- **Red first:** the test that today pins "within the limits" for a record that misses a must is turned round.
- **Done when:** on the three records of Gate B the last line counts three musts missed. **Expected:** 120 lines. **Second reader: yes** (a judge of figures): make it say "within the limits" with a must missed.

### T6. A tree that does not change, and the quick look as a command
- **Why:** K123 ("the script becomes a command"); `IDEAS.md`, "Steadier measurements"; the tree of `C:\Code` changes under the builds.
- **Do:** `cargo xtask tree make DIR --entries N --seed S` makes a tree of N entries from a seed and from statistics of names and depths that are in the repository already (the frozen prototype's made-up trees, `spikes/live-index`), with capitals, names that are not ASCII and folders that `tidy` hides; the same seed gives the same tree, and a second call checks and repairs it. `cargo xtask quick-look OLD NEW [ROOT]` is the look of K123 and prints medians and ratios. `tools/measure.ps1 -Scenario made-up` measures that tree; its records are marked as such and decide no gate.
- **Owns:** `xtask/src/tree.rs`, `xtask/src/look.rs` (new), arms in `main.rs` (after T2's merge), a scenario in `bench/session.py`.
- **Done when:** two calls with one seed give trees whose listings are equal; the quick look of one build against itself gives ratios within 0.9 to 1.1 three times in a row. **Expected:** 250 lines. **Second reader: no.**

## 7. The tasks

"Closes" names GitHub issues. "Hours" is a worker's time, an estimate; a reader, the gate and the landing add 30 to 45 minutes. The tier says what is cut first: 1 is never cut, 3 is done only if its lane is ahead.

| Task | Closes | Lane | Tier | Hours | Depends on |
|---|---|---|---|---|---|
| T1 the build lock | X33 rest | T | 1 | 1.0 | |
| T2 notes and landing | | T | 1 | 1.5 | |
| T3 the gate | X55, X45, X65 | T | 1 | 1.5 | |
| T4 CI | X9 | T | 2 | 1.0 | |
| T5 musts counted | X41 | T | 2 | 1.0 | T2 (one file) |
| T6 the tree and the quick look | | T | 3 | 1.5 | T2, T5 |
| W30a a name the system cannot hold | #37 | A | 1 | 1.5 | W26c merged |
| W45 the Windows feed | #36, #46, #37 (events) | A | 1 | 1.5 | W30a |
| W30c folders on another file system | #34, #35 (Linux), #65 | A | 1 | 2.0 | W30a |
| W27c Linux: one table of folders | memory must (Linux) | A | 3 | 1.5 | W30c |
| W28b the listers' queue after a loss | | A | 3 | 1.5 | W30c |
| W26d answers written as they are made | #51, X69, X71 | B | 1 | 2.0 | W26c merged |
| W30b the root and the reading thread | #45, #42 | B | 1 | 1.5 | W26d |
| W28a catching up after a burst | burst must | B | 2 | 2.0 | W30b |
| W26e the map leaves the product | | B | 3 | 1.0 | W28a |
| W30d the live rules, the lesser points | #49, #50, #57 | C | 2 | 1.5 | W26c merged |
| W27b what is held for a folder | memory must | C | 2 | 2.0 | W30d |
| W47 eight clients at once | X70 | C | 2 | 1.5 | W26d |
| W42a the pipe and its client | #53, #59, #60, #61, #64 | D | 2 | 2.0 | |
| W42b Linux: the folder where engines meet | #52, X12 | D | 2 | 1.25 | |
| W42c messages that print what they are given | #62, #63 | D | 3 | 1.0 | W42a |
| W39 a typed client | X24 | D | 3 | 1.5 | W26d, W42a |
| W30f Windows: a volume or network path in a folder | #35 (Windows) | D | 3 | 1.5 | W42a, W30c |
| W40 a soak, hosted | list (b) 8, 9, 11 | T, late | 3 | 2.0 | T4, T6 |
| E1 to E6, N1, N2 | section 8 | E | 1 to 3 | section 8 | |
| W48 the close | | orchestrator | 1 | 1.0 | |

**Where the lanes meet.** Files decide. Lane A owns `lister.rs`, `walk.rs` and the two feeds; lane B `engine.rs`, `snapshot.rs`, `questions.rs`, `protocol.rs`, `watch.rs`, the search of the blocks and `pool.rs`; lane C `crates/kojast-core/src/live.rs`; lane D `serve.rs`, `serve/`, `ask.rs`, both `windows_calls.rs`, `main.rs` and `answer.rs`. Five places cross a lane, and each is settled here:

1. W30b may change the function `check_root` in the two feed files and nothing else there; W45 and W30c leave that function alone.
2. W30c gives a folder its reason through what `live.rs` already takes for an unwatched folder. If it needs a new case in `live.rs`, it waits for W27b's merge.
3. W47 owns `pool.rs` from the merge of W26d on; W28a does not touch it.
4. W26d owns the writing of an answer in `protocol.rs` and the bound in `serve.rs`; W42a and W42c take `serve.rs` only for the refusal when elevated and for error lines, after W26d's merge.
5. T3 may put its new fault at one place in the code that applies a change, and lands before W30b starts on `engine.rs`. If it has not, W30b waits for it.

### Lane A: listings and feeds

#### W30a. A name the system cannot hold is a failed name, not the end
- **Closes:** #37 (X25, X51, K112, K74).
- **Read:** X25, X51; `crates/kojast-core/src/blocks/path.rs` (`name_bytes`), `blocks/listing.rs`, `index.rs` (`Misfit`); `crates/kojast/src/lister.rs`, `walk.rs`; the test `a_name_like_a_drive_is_put_but_not_listed`.
- **Do:** on Windows a name in a listing that cannot be a single name there (a colon, a backslash, as a disk written by another system can hold) is put into `failed_entries` with a reason that says so, before anything is joined to a path or listed. The folder's other names are indexed, the answer is `partial`, nothing ends. The same in `kojast index`. Whether Windows itself lists such a name is a fact that needs such a disk: it goes under "relied on, not tested" with what could go wrong.
- **Owns:** `lister.rs`, `walk.rs`, `blocks/listing.rs`, the making of `Misfit` in `index.rs`. **Not:** `live.rs`, `engine.rs`, the feeds.
- **Red first:** a made-up listing with `a:b` and `a\b` ends the engine today; then it names both and keeps the rest. The same for `kojast index`.
- **Done when:** the gate; 20 shadow seeds on each system without a difference; `kojast index` is not slower in the quick look. **Expected:** 100 lines.
- **Second reader: yes. Try to break:** reach an entry without its folder (`Misfit`) by another odd name: a dot or space at the end, `..`, a NUL, a name of separators only, a reserved name, a name with a stream (`file:stream`).
- **If inside its size:** `kojast index` calls every listing error but "gone" a refusal (list (c) 14); the walk tells them apart as the engine does.

#### W45. The Windows feed: the hand-set short name, the second form of a loss, odd names in events
- **Closes:** #36 (X29, K104), #46, the event side of #37.
- **Read:** X29, X38; `crates/kojast/src/feed/windows.rs` (`event`, `may_be_short`, `next_events`); the tests `a_change_through_a_short_name_set_by_hand_is_missed` (`tests/watch.rs`, ignored, asserts the wrong answer) and `a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set`.
- **Do:** (1) the small repair the owner chose (K104): a short name set by hand while the engine runs is followed; one set before the engine started stays a known limit, written in `CHANGELOG.md`, "Known". The ignored test is turned round and no longer ignored. (2) Lost changes that the system reports by the error `ERROR_NOTIFY_ENUM_DIR` are a loss, as an empty read is, and not the end of the engine. (3) An event that names `a:b` does not replace the path it is joined to; it becomes a failed name, as in W30a.
- **Owns:** `feed/windows.rs` but for `check_root`; `tests/watch.rs`, `tests/windows_facts.rs`. **Not:** `feed/windows_calls.rs` (lane D).
- **Red first:** the turned test; a feed that is given the error code; an event with `a:b`.
- **Done when:** the gate on Windows and Linux; the integration tests of `kojast` 20 times in a row on Windows. **Expected:** 70 lines.
- **Second reader: yes, by running on Windows. Try to break:** set, change and take away a short name in every order while files are written through both names; find an order that ends `complete` and `live` with a wrong size or a missing entry.
- **If inside its size:** a fact test of whether Windows reports a write through a memory map (list (c) 7).

#### W30c. Folders on another file system say so
- **Closes:** #34, the Linux half of #35, #65 (P8, C21, X63).
- **Read:** `tracker/phase-3/plan.md`, W30; `docs/platform-facts.md`, "Linux and inotify"; `feed/linux.rs`; `lister.rs`.
- **Do:** fact tests first, as far as they can be made without rights. (1) When a folder is listed and lies on another file system than its parent (another device number), its kind is asked for; a kind that brings no events for changes made elsewhere (network and similar kinds: the list is in the code, with its source) is listed and named in `unwatched_folders` with the reason "on another file system (kind)", so the answer is `partial` and says why. (2) A mount made after the watch began brings no event: the feed thread also waits on the system's table of mounts (`/proc/self/mountinfo`, which can be waited on), and when it changes, a folder below the root that has become or stopped being a mount point is listed again and marked as in (1). The logic is tested against a made-up table. The fact that the table wakes a waiter is tested where a mount can be made: with D5a in the hosted job `mounts`, else it is listed as "relied on, not tested" and the test says `SKIPPED` with its reason. (3) When watches run out, the reason shown is "the system's limit of watches is reached (`fs.inotify.max_user_watches`)", not "No space left on device".
- **Owns:** `feed/linux.rs` but for `check_root`, the Linux part of `lister.rs`, `tests/inotify_facts.rs`. **Not:** `live.rs` (see "Where the lanes meet", 2).
- **Red first:** a made-up table in which a mount appears below the root gives no listing today; a folder of a network kind is not named today.
- **Done when:** the gate on Linux; churn 20 seeds on Linux; the fact tests 20 times in a row. **Expected:** 220 lines, the largest task of the lane: at 330 it stops at green, and (2) becomes its own task.
- **Second reader: yes. Try to break:** a mount, an unmount and a second mount on one folder between two looks at the table; a mount on the root itself; a bind mount of the same device, which has the same device number; a table that changes while the first scan runs.

#### W27c. Linux: one table of folders in place of three copies of each path (tier 3)
- **Why:** P2; 159 bytes an entry on Linux, stretch 90. `feed/linux.rs` keeps each folder's path twice (`paths`, `watches`), and `live.rs` a third time.
- **Do:** measure first what each of the two tables holds on the corpus. Then a table of folders (the watch of the parent, the name), from which a path is built when an event needs it, as the design note sizes it (`reports/Design note, the blocks in the product.md`).
- **Owns:** `feed/linux.rs`. **Done when:** bytes an entry on the corpus, before and now, in the closing session. **Expected:** 150 lines. **Second reader: yes. Try to break:** a folder moved while events for names below it are in flight; a watch number used again by the system.

#### W28b. The listers' queue after a loss (tier 3)
- **Why:** C15, P15; list (c) 12 and 13. When the root is listed again after a loss, folders already asked for are not listed twice, and requests that were voided leave the queue. The forced loss on the corpus is measured: how long the first status says `live` with the queue unread.
- **Owns:** `lister.rs` after W30c. **Done when:** "right after a loss of events", before and now. **Expected:** 120 lines. **Second reader: yes.**

### Lane B: the engine and its answers

#### W26d. Answers written as they are made
- **Closes:** #51 (S5, P19), X69 (the time), X71, the must for the peak; the error code the desktop window lacks.
- **Read:** K82, K141, K37; X69, X71; `crates/kojast/src/questions.rs`, `protocol.rs` (`to_line`), `serve.rs` (the bound), `crates/kojast-core/src/blocks/search.rs`; the design note, section 2, "Bound of an answer".
- **Do:** as K82 decided and nobody built: rows are written through one buffer of 256 KB as they are made, and a path is built once per row and not from the start of its block each time. An answer that outgrows the buffer is counted first; over the client's bound (32 MB over the pipe) an error line comes before any row, with a code of its own, so that no client reads words to know it. No client gets half an answer. Say, as a decision, from when the 5 seconds of K69 count: they cover finding and ordering; once rows flow, a write that waits 5 seconds for its reader ends that connection. So an answer with all rows of the whole drive by size is given to a reader that takes it, and refused by its size, at once, to one that set a bound.
- **Owns:** `questions.rs`, the writing in `protocol.rs`, the bound in `serve.rs`, `console.rs`, `blocks/search.rs`. **Not:** `engine.rs`, `pool.rs`.
- **Red first:** a question whose answer is over the bound does all its work today before it is refused (count the rows made); the peak of the process with all rows asked for is over 1.25 times rest on a made-up tree of 200,000 files.
- **Done when:** the gate; on the made-up tree of X69 all rows of `e` take no longer than before the switch (355 ms by size, 245 by path) [the reader's figures]; the peak is at most 1.25 times rest in the closing session (must); all rows of the whole drive by size are answered over the engine's own output. **Expected:** 250 lines; at 375 it stops at green.
- **Second reader: yes, by running. Try to break:** a reader that takes one byte a second and so holds a snapshot (what does the engine hold meanwhile, and for how long?); a client that leaves in the middle; an answer of exactly the bound; eight such questions at once; a row that differs from the same row asked with a limit.

#### W30b. The root and the reading thread: an error that passes ends nothing, a dead thread is noticed
- **Closes:** #45 (X34), #42 (X37).
- **Read:** X34, X37, K95, K67, K143; `snapshot.rs` (the look at the root), `engine.rs`, `watch.rs` (the feed thread), `threads.rs`; the test `a_lister_that_panics_ends_the_engine_and_names_the_folder`.
- **Do:** (1) the engine ends only when the root is gone or is another folder. Any other error of the look names the root in `unwatched_folders` with the system's reason, makes the answer `partial`, and the look is tried again after a second. (2) A panic of the thread that reads the feed is caught and ends the engine with an error that says so, as for a lister.
- **Owns:** `engine.rs`, `snapshot.rs`, `watch.rs`, `threads.rs`, the function `check_root` in both feeds.
- **Red first:** a look at the root that fails once with an error that passes ends the engine today; a feed thread made to panic leaves answers `complete` and `live` today.
- **Done when:** the gate; the two tests 20 times in a row on each system. **Expected:** 150 lines.
- **Second reader: yes. Try to break:** the two locks of W26c (K65, K66): an answer that says `complete` between the failed look and the naming of the root; a root that fails, heals and is gone, in that order.
- **If inside its size:** for programs that use the library, the reading thread ends when `watch` returns (#66).

#### W28a. Catching up after a burst
- **Why:** the must of 3.3 s; `w26c.md`: 5.9 s asked without pause, 4.1 s hardly asked; its last line says "60,000 batches of one event each; 10 of the owner's 15 s in a burst are looks at the disk" [claimed: one line, no record].
- **Read:** `docs/architecture.md`, "Events are hints"; `engine.rs`, the loop that applies; K142; P15.
- **Do:** measure first, with the engine's own timing: batches, events in each, looks at the disk, and the time in looks, through one burst of 20,000 files. Then: the owner thread takes every batch that waits and makes one look for each path that several events name, since an event is a hint to look and the look reads what is there now. The order rules of `live.rs` are not changed.
- **Owns:** `engine.rs`. **Not:** `live.rs`, `pool.rs`, the feeds.
- **Red first:** a made-up feed that gives 1,000 events for 10 paths makes 1,000 looks today.
- **Done when:** the gate; 20 shadow seeds on each system; the burst both ways in the closing session against the must; if it is missed, `merged, must missed` with the measured share of the looks. **Expected:** 150 lines.
- **Second reader: yes, by running. Try to break:** an event for a file, then one for its folder, then one for the file again, joined in the wrong order; a loss of events between two batches that were joined.

#### W26e. The map leaves the product (tier 3)
- **Why:** W26d's second half in phase three's plan; K126. The map is held only by the shadow build and by tests. `Index::from_rows_in_a_map` and the map's search move to test support; the shadow feature stays.
- **Owns:** `crates/kojast-core/src/index.rs`, `index/map.rs`. **Done when:** the gate; no line of the map is built into `kojast` without the shadow feature. **Expected:** moves only. **Second reader: no.**

### Lane C: the live rules

#### W30d. The live rules: what a touch asks again, and what is named meanwhile
- **Closes:** #49 (X36), #50 and #57 (X39; `tracker/phase-3/w35.md`, "What is left").
- **Read:** `live.rs`, all of it; `tracker/phase-3/w35.md` and `w35-note.md`; K95, K96.
- **Do:** each test first, on the rules, without a disk. (1) A touch on a folder asks again only for what was refused or given up below it, not for every folder without a watch. (2) The root stays named, with its reason, while it is asked again. (3) A name that goes on failing during the first scan does not keep the state at `scanning`: the scan ends, the name is in `failed_entries`, the answer is `partial`.
- **Owns:** `crates/kojast-core/src/live.rs`. **Not:** anything in `crates/kojast`.
- **Done when:** the gate, with the faulted rules still each found; churn 20 seeds on each system. **Expected:** 120 lines.
- **Second reader: yes. Try to break:** a sequence that ends `complete` and `live` with a wrong index: asked, as in phase three, for the sequence itself.
- **If inside its size:** a name that failed stays named after it can be read again (#58).

#### W27b. What the engine holds for each folder
- **Why:** the must of 80 bytes an entry (88 and 91 today); P2, P3, D1. Beside the entries, `Live.open` holds one full path and one record for every folder [code, `live.rs`].
- **Read:** the design note, "Refused, failed, unwatched" and its sizing of `open`; `live.rs`, `open` and all its users; K113, K115.
- **Do:** measure first, on `C:\Code` and the corpus: what `open`, the side tables and the allocator each hold, in bytes an entry, written to the notes. Then `open` as compact state, as the note has it: only `open`, which grows with every folder, changes; `refused`, `failed` and `unwatched` stay tables by path.
- **Owns:** `live.rs`, after W30d's merge; a count in `crates/kojast/src/timing.rs`.
- **Red first:** a test of bytes held for each folder on a made-up tree of 100,000 entries, which does not vary between runs, over its limit today.
- **Done when:** the gate; no difference in 20 shadow seeds on each system; bytes an entry in the closing session against the must; the first scan not slower in the quick look (X44 was this very structure: four more searches in `open` cost 12%). **Expected:** 250 lines; at 375 it stops at green.
- **Second reader: yes, by running. Try to break:** drive the old and the new `Live` with the same random sequences, as the reader of X44 did, and find one difference.

#### W47. Eight clients at once: why the slowest wait so long
- **Why:** X70; X16; `IDEAS.md`, "throughput for multi agent scenarios". The median halved and the slowest 1% got worse; eight threads ask one pool of seven helpers on four processors [code].
- **Do:** measure first: the slowest 1% of `e` with 1, 2, 4 and 8 askers against the number of helpers each question may take. Then the smallest repair the figures point to: fewer helpers for each question while several are in flight, as K142 already does while changes wait. Over 60 lines, it is a finding with its figures, and no code.
- **Owns:** `pool.rs`, and the choosing of threads in `questions.rs` after W26d's merge.
- **Done when:** eight clients on `C:\Code`: the slowest 1% of `e` at most what it was before W26c (33 ms) with the median no worse than 1.2 times today's; one client no slower. **Expected:** 60 lines. **Second reader: yes** (threads): a question that never gets a helper; a helper that outlives its search.

### Lane D: the part other programs connect to

#### W42a. Windows: the pipe and what a client accepts
- **Closes:** #53 (S8), #59 (S6), #60 (S9), #61 (S11), #64 (S10).
- **Read:** `reports/Security review 2026-12-30.md`, findings 6, 8, 9, 11; `serve/windows.rs`, `serve/windows_calls.rs`, `feed/windows_calls.rs`, `ask.rs`, `serve.rs` (`Service::of_this_user`). The public issues 52 and 53 carry neutral text on purpose: the sequences stay in the review.
- **Do:** as phase three's W42, points 1, 3, 4 and 6: each overlapped operation waits on an event of its own, and the pipe is a type that cannot be cloned or used for two operations at once; a client opens only a pipe named `\\.\pipe\kojast-` and 32 hexadecimal digits, and the folder of the engine files must belong to this user; the refusal when elevated is asked for where a service is claimed, not only where it is made; S11 as a fact test if it can be made without rights, else listed as relied on; a write of no bytes does not end a connection.
- **Owns:** `serve/windows.rs`, `serve/windows_calls.rs`, `feed/windows_calls.rs`, `ask.rs`, the refusal in `serve.rs`.
- **Done when:** each has its test red first where a test can make the case; the fact tests of `serve_facts` 20 times in a row on Windows. **Expected:** 180 lines.
- **Second reader: yes** (the two `unsafe` files): each `SAFETY` claim against the documented contract of its call; a client that can be made to connect to a pipe that is not an engine's.

#### W42b. Linux: the folder where engines are found
- **Closes:** #52 (S7); X12.
- **Do:** the runtime folder is opened once, the open folder is checked, and what is in it is opened relative to it, following no link; or a link above it is refused. And `a_bad_file_costs_only_its_own_engine`, red once on Linux: its cause is shown or ruled out, and the test holds off child processes as the socket tests do (X4).
- **Owns:** `serve/linux.rs`, `serve/tests.rs`. **Done when:** tests red first; `serve_facts` 20 times in a row on Linux. **Expected:** 100 lines. **Second reader: yes:** a link swapped between the check and the use.

#### W42c. Messages that print what they are given (tier 3)
- **Closes:** #62 (X6), #63 (S10). The three places of X6 escape as results do; an error line is held to the bound of an answer.
- **Owns:** `main.rs` (`parse`), `answer.rs` (`shown`), error lines in `protocol.rs` after W26d. **Expected:** 80 lines. **Second reader: no.**

#### W39. A typed client for the library (tier 3)
- **Why:** C5, X24; the desktop window reads the fields of an answer by hand (section 15). `Client::connect` and `Client::search` over the pipe or socket, the reply as a type with public fields, an error by its code; `kojast search` uses it.
- **Owns:** `ask.rs` and the types in `protocol.rs`, after W26d and W42a. **Expected:** 150 lines. **Second reader: yes** (the protocol): bytes on the pipe unchanged, shown by the golden tests.

#### W30f. Windows: a volume or a network path inside the root says so (tier 3)
- **Closes:** the Windows half of #35. A folder that is a mount point of another volume, or lies on a network path, is listed and named in `unwatched_folders` with its reason, if a fact test shows that its changes bring no event; what cannot be made without rights is listed as relied on.
- **Owns:** the Windows part of `lister.rs` after W30c; one call in `feed/windows_calls.rs` after W42a. **Expected:** 120 lines. **Second reader: yes.**

### Late, and the close

#### W40. A soak, on the hosted machines (tier 3)
- **Why:** phase three's W40; X15, X53, X64, X69; list (b) 8, 9, 11.
- **Do:** `cargo xtask soak`: two million scattered changes against the engine on the made-up tree of T6, the memory read every 100,000, `is_sound` at the ends, packing in more than one step by the product's own rule counted. Started by hand as a hosted job (T4), so it costs this machine nothing. A check in the gate of bytes held per entry on a made-up tree of 100,000 entries.
- **Owns:** `xtask/src/soak.rs` (new). **Done when:** one hosted run on each system, its figures in the notes, against `memory_after_2m_changes`. **Expected:** 200 lines in `xtask`. **Second reader: no.**

#### W48. The close (the orchestrator, from hour 8)
1. The last fold of the notes; `TRACKER.md` with every status; `findings.md` with an outcome in every line.
2. Window 2 (section 9): the three sessions; `cargo xtask bench-compare --line` on each; `cargo xtask bench-report`. The table reference / before / now goes to the top of "For the owner".
3. A cold reader, who has seen none of the run, reads the whole difference of the phase and tries to make each claim false. A finding of the first kind (a wrong answer, a lost entry, a false `complete`) that cannot be repaired before the end becomes an issue and the first line for the owner.
4. Lines that went stale: `README.md`, "What it cannot do yet" (a window exists); `IDEAS.md`, the entry on throughput (W26c is built); `CHANGELOG.md`, "Known", gets the limits that are in no list (#54, list (c) 1).
5. The draft pull request into `main`: what to look at first; one line `Closes #N` for every repaired issue.
6. "For the owner", in the order to read: what is missed and why; what was decided by the run; the two design notes to approve; what was cut.

## 8. The experiments

In `spikes/query` (E1 to E3, E6) and `spikes/saved` (E4, E5). Seat E, one worker per experiment. An experiment is a small program that reads a saved index of a real tree (the file holds names of the disk and stays outside the repository, as `KOJAST_INDEX_FILE` does for the timings today) and a made-up tree, and prints figures.

**How each is measured against Everything on the same trees.** In the two measuring slots of section 9, with nothing building: the experiment's questions are timed in its own process on the index of `C:\Code` and of the whole drive, 20 samples each; the like question is asked of the running Everything 1.4 through its library (`bench/windows/everything_ipc.py`), over all it holds and limited to the root, 20 samples. Both go into one record made with `record` of `bench/common.py`, marked as a trial, so it decides no gate. Said with every table: Everything holds fewer entries than Kojast (1.21 million against 2.79 million, having 47 exclusion patterns), and timing in one's own process favours the experiment; the limits below leave room for both.

**Before a time counts, the answer must be right:** each experiment has a naive matcher over full paths, and its fast way must give the same rows on the made-up tree and on both real trees. One difference, and its figures are not reported.

**Gate S: what a result means.** For each kind of question, on both real trees:

| Verdict | When |
|---|---|
| **Build it** | The median is at most the must of an ordinary search on that tree (10 ms on `C:\Code`, 20 on the whole drive, 25 where all matches are ordered), and at most 1.0 times Everything's like question over all it holds, and the index needs no more than 2 bytes an entry for it |
| **Rethink** | Slower than that, but under 3 times Everything's: the note says what would close the distance and what it costs |
| **Drop it as designed** | Over 3 times Everything's, or more than 8 bytes an entry, or a right answer only by building a path for every entry |

| # | The question it answers | What is tried | Tier | Hours |
|---|---|---|---|---|
| E1 | Is a search **below one folder, or several,** as cheap as the share of the index they hold? What do **an ending, a kind, a size, a time** cost on top of a search? What does an order by name or by time cost? | Everything below a folder is one stretch of the index [code: `Blocks::below`, `blocks.rs`]; finding its end walks depths one by one today. Kind, size and time in seconds are in each entry [code: `block.rs`]; an ending is the end of a name. Tried: one folder, five folders, a folder given in another case on Windows; `ext:rs`, `ext:mp3;flac`; only folders; over 100 MB; changed today | 1 | 1.5 |
| E2 | Can a word be matched against the **whole path**, and a word with a separator in it, without building paths? What do **"or", "not" and groups** cost against today's "and"? | An entry knows its name and its depth, not its folder's text [code]. Tried: one pass in path order that keeps, for each depth, whether the folder there matched, started for each share from the first path of its block; an expression in place of the flat list of words | 1 | 2.0 |
| E3 | What do **`*` and `?`** cost, and **regular expressions** three ways (D4)? | A wildcard as a search for its longest fixed part, then a check. A small matcher of our own that runs in time linear in the name; `regex-lite`; `regex`. For each: time on ten patterns on names and on paths, lines of code, crates added (from `cargo metadata`), the size of the program | 2 | 1.5 |
| E4 | Can an engine **start from a saved index in under a second** (K108) and be right soon after, with no service and no rights? | The blocks written as columns with a header and a checksum; read back and checked in full (`is_sound`). Then catching up: one question for each folder's time of change in place of a listing; only folders whose time differs are listed. Counted: the size of the file; the time to write, to read, to check; the time to catch up after one hour and after the whole night (the index is saved at hour 1 and compared at hour 8, a real night of changes); **and what this misses:** entries whose size or time changed while their folder's time did not | 1 | 2.0 |
| E5 | What could "**smaller**" mean (the owner's 300 MB)? | Counted from the saved indexes, no timing: the share of entries below folders that tools make; what storing each distinct name once would save; what names that are not ASCII cost today | 2 | 0.75 |
| E6 | What does it cost that **`e` also finds `é`** (K105: "measured first")? | A folded copy against a table used while searching: time and bytes an entry on the tree of names that are not ASCII | 3 | 1.0 |

For E4 the reference is not a question to Everything but its start: 1.2 to 1.5 s from a file of 93 to 111 MB [measured, `docs/lessons.md`]. **Build it** when reading and checking the whole drive take at most 1.0 s and catching up at most a quarter of a first scan. **Rethink** when catching up takes half a scan or more: then a plain new scan behind an index that answers as `behind` is simpler. What it misses decides how an answer after such a start stays honest, which is the note's main point.

**Two design notes for the owner, before anything is built.** Each three pages at most, in `reports/`, read by a cold reader who tries to make it false, and listed first in "For the owner". No task of this plan builds from them.

- **N1, "What a question can say"** (from E1, E2, E3, E6): the form of the question in the protocol, so that a window and a typed search mean the same; which words of Everything's syntax Kojast takes and which not, each judged by the owner's test ("does it help find a file, or know that there is none?"); what `complete` means for a search below a folder; what is refused; rows from a place onward and the orders, which the desktop window asked for (section 15). The protocol's version must rise for a new field [code: unknown fields are errors, `protocol.rs`], and the map and the model checks must learn every new form, since they compare answers: the note sizes both.
- **N2, "The saved index, and a start without a scan"** (from E4, E5): the file; what is checked before it is trusted; the states an answer has between the start and being caught up; what stays wrong until a slower pass and how it is said; what Everything 1.5 claims to do here (`IDEAS.md`), as claims.

**Also an experiment, inside its task:** what a folder costs (W27b, W27c), where a burst's time goes (W28a), where the slowest 1% of eight clients goes (W47). Each measures before it builds and writes the figure down even if nothing is built.

**Not tried tonight:** Everything 1.5 beside 1.4 (D5b); other drives and file systems; file contents.

## 9. The night's timetable

Hours from the start; with a start at 00:30, hour 10 is 10:30. Times of tasks are estimates.

**Before every window:** both build places are taken by the session (T1), so nothing builds; the sync client is stopped, by its id, and started again after; the desktop window is not running; Docker's machine drops its file cache (the script does it); Everything is running and is the only other thing asked. A session that begins busy waits twenty minutes at most and is then taken as "in use", which decides nothing (`TRACKER.md`).

| Hours | What runs | What may land |
|---|---|---|
| 0:00 to 0:20 | O1, the opening | the tracker of phase four |
| 0:20 to 0:45 | **Window 0,** only if phase three owes a record: its Linux session (16 min [measured]), and W26c's if none is there (then up to 75 min). Meanwhile workers read and write, and build nothing: T1, T2, T3, T4; W30a, W26d, W30d; E1 | |
| 0:45 to 2:30 | The first wave builds. T5 follows T1 in its seat | T1, T4, T2 (by 1:45); T3, T5 (by 2:30) |
| 2:30 to 4:30 | W30a, W30d land; W45 (A), W27b (C), W42a (D) start; W26d lands by 3:00, then W30b (B). E2. T6 if a seat is free. **First fold of the notes at 2:30** | W30a, W30d, W26d, E1 |
| 4:30 to 5:20 | **Window 1:** one session of `C:\Code`, the start of the phase against the head (30 min [measured]), so that a must that W26d should meet is judged while there is time to repair. Then the first slot of the experiments (15 min). **Second fold at 4:30** | W45, W30b, W42a (before the window) |
| 5:20 to 7:00 | W30c (A), W28a (B), W47 (C, after W27b), W42b (D). E4, then E3 | W27b, W42b, E2, E4 |
| 7:00 | **No new task on product code starts.** What is open is finished or stopped at green. Tier 3 tasks that are tests or `xtask` only may still start. **Third fold** | W30c, W28a, W47 |
| 7:00 to 8:00 | Last landings. N1 and N2 are written and given to their readers. The hosted long runs are started by hand: 100 shadow seeds, the blocks in full | the last product task, by 8:00 |
| 8:00 to 8:20 | The full gate on the head of the phase, here on both systems, once | |
| 8:20 to 9:45 | **Window 2:** `C:\Code`, the whole drive, Linux, the start of the phase against the head, Everything beside the two of Windows (about 75 min [measured: 30, 17 to 25, 16]); then the second slot of the experiments (10 min). The cold reader and the readers of the notes read meanwhile, and build nothing | |
| 9:45 to 10:00 | W48: the last fold, the figures, "For the owner", the draft pull request | the close |

**The state of the repository if the run stops at the end of an hour.** Every hour is safe to leave for the same three reasons: the phase branch changes only by a squashed pull request that was green on both systems, so its head is always whole; every task branch is pushed at each green state, so no work is only on this machine; and a task's records land with its code, in its notes file, so what was done can be read from the branch and from `gh pr list` even if the shared documents were not yet folded.

| End of hour | The phase branch holds | Open, on pushed branches | Not yet done |
|---|---|---|---|
| 1 | the tracker of phase four; perhaps T1 | the first wave, each with its red commit | every figure |
| 2 | T1, T2, T4 | T3, T5; W30a, W26d, W30d near their gates | the fold |
| 3 | the pipeline; W30a, W30d, W26d | W45, W27b, W42a begun | |
| 4 | as before | the second wave near its gates | |
| 5 | the second wave (W45, W30b, W42a); one official record of `C:\Code` | the third wave begun | the experiments' first figures are in a trial record |
| 6 | as before, with W27b | W30c, W28a, W47, W42b | |
| 7 | the third wave, as far as it is green | what was stopped at green, named in its notes | N1, N2 |
| 8 | everything that lands | nothing that builds | the closing figures |
| 9 | as before; two of the three closing records | | the Linux record, the close |
| 10 | the close; the draft pull request | | what section 11 cut, each with its line |

If the run stops between two folds, `cargo xtask notes fold` brings the shared documents up to date from the notes files; nothing else is needed to take it up again.

## 10. Stop rules and risks

**The run stops and waits for the owner when:**

- W26c is not in the phase branch at the start (section 4).
- A check finds a wrong answer, a lost entry or a false `complete` on the head of the phase branch, and it is neither repaired test-first within ninety minutes nor undone by reverting the task that brought it. Until one of the two is done, no engine task merges.
- Something would need administrator rights, a second account, a push to `main`, or a new dependency in the product: that task is `blocked`; the run goes on with the others.
- The drive has under 10 GB free after the build output of every merged task is removed: nothing more is built; experiments that only count, the notes and the close go on.

**It works around:**

| When | Then |
|---|---|
| Docker does not start or its disk fails | Linux is judged on the hosted machines (as on 2026-12-30, X43). The run repairs nothing in Docker; the Linux session of window 2 is not taken and is owed, first in the owner's list |
| The hosted machines are unreachable for thirty minutes | Gates here only, one build at a time; the red commit is run here; merges go on |
| `gh` times out | Three tries, a minute apart, by the script |
| A session begins or ends busy | As `TRACKER.md` has it. A closing record that is disturbed is taken once more if the hour allows; otherwise it stands with its mark and decides nothing |
| A gate is red and then green | Both runs are named in the notes; it is run a third time; a test that is red now and then is repaired before anything else merges (`TRACKER.md`) |
| A task is red three times for one reason, or at twice its size | `blocked`, or stopped at green with the rest as a new task (`TRACKER.md`) |
| A must is missed and nothing above applies | `merged, must missed`, with the figure and the cause, first in the owner's list |
| The orchestrator's own memory of the run is cut short | It starts again from `TRACKER.md`, the notes files and `gh pr list`. Nothing it needs is kept only in its head: after each fold it writes four lines under "Notes and handoff" in `TRACKER.md` (what is open, in which seat, what was decided) |

**The three things most likely to go wrong:**

1. **Checking falls behind writing.** Four lanes want two build places, each task wants a full gate on two systems, a reader and a quick look. *What the plan does:* the lock makes the queue visible and logs each wait; the mended step saves the repeats; the hosted machines take the red commits and the long runs; no product task starts after hour 7; lane D pauses first (R2); and section 11 says what is cut.
2. **Two tasks meet in one file after all,** most likely in `engine.rs`, `live.rs` or a feed, all of which W26c has just rewritten. *What the plan does:* files are owned, lane by lane, and the five crossings are settled in advance; no task is cut from an unmerged one, so a meeting shows as an ordinary conflict in a rebase and not as a lost base; the landing script lists every file a task changed outside what it owns.
3. **A closing figure that cannot be trusted:** a task of the system takes a processor during a session (two of three records were disturbed on 2026-12-30), or the tree of `C:\Code` changes because checkouts are cleaned. *What the plan does:* the window is at the end of the night with both build places held and the sync client stopped; before and now are measured in turn inside one session, so the ratio holds when the absolute figure wobbles; a disturbed record keeps its mark, decides nothing and is taken again once; the made-up tree (T6) is a fourth scenario that does not change.

## 11. What is cut first

From the top, when a lane is behind at hour 5 or hour 7: E6 · W26e · W28b · W39 · W40 · W30f · W27c · W42c · T6 · E5 · then tier 2 in this order: E3 · W47 · W42b · W28a · W27b · T5 · T4 · W30d.

With D2 B (the missed targets before the experiments), E3 and E4 move before W28a and W27b in that list, and seat E gives its build place to lanes B and C from hour 5.

Never cut: T1, T2, T3; W30a, W45, W30b, W30c, W26d; E1, E2, E4 (with D2 A); W48. A task that is cut keeps its line in `TRACKER.md` as `todo` and is named in "For the owner".

## 12. `IDEAS.md`, entry by entry

| Entry | In this run, later, or not | Why |
|---|---|---|
| Security audit | **Partly this run:** W42a, W42b, W42c close what the review of 2026-12-30 found in the service. A second audit: later | The review's findings come before a new review |
| AI-agent friendly | Later. W39 (a typed client) is the piece in reach, tier 3 | The trial with a real agent needs search below a folder first (N1) |
| Seamless install on all platforms | Later | There is no release |
| Smart update | Later. What it means for the index after downtime is E4 | |
| Keyboard friendly; shortcuts | Later, with the design of the window | The window is a trial for now, by the owner's word |
| Integrations | Later; W39 is their base | |
| Everything import | Later. N1 lists which words of Everything's syntax Kojast would take | |
| Multi tab | Later, a question for the window | |
| Insights: sizes, cleaning | Later. E5 counts what tool-made folders hold, as a figure | Folder totals stay the owner's first wish after the engine |
| A tool mindset, with scoping | **This run, as an experiment:** E1 (below a folder), and scopes in N1 | |
| Consistency and modularity | **This run, for the way of working:** T1 to T6. The pass through the repository: later, between phases | |
| What people complain about in search | Later; research, no build | The orchestrator's attention is the scarce thing tonight |
| More modern, given AI | Later; research | |
| Safety of actions; permissions | Later | Kojast still changes no file for anyone |
| Guardrails against misuse | **Partly this run:** W26d bounds the work behind an answer (#51); W42. Names never shown to a scoped client: later, with scopes | |
| For agents: a small tool for one problem | **This run, as a test:** N1 judges every form of question by it | |
| Other systems: VPS, Docker, VM | Later. W30c is the honest first step: a folder on another file system says so | |
| Steadier measurements | **This run:** T6 (a tree that does not change); before and now in turn exists already | |
| A round of deeper optimisation | Later, as the owner said: after the edge cases. W47 and the three "measure first" steps collect what it will need | |
| A general file tool for agents | Later; E1 and E4 are its ground | |
| External and slow drives | Later; needs the drives and the owner. W30c and W30f are groundwork | |
| An index from remote sources | Not now | "A bit random", in the owner's words; nothing stands against it later |
| Order in the repository between phases | **Partly this run:** the scripts that lived outside the repository come in (T2, T6). The rest: later, after a merge | |
| Logging and diagnostics | Later. Section 15 lists what the window missed; T3 gives the gate its own times | It wants a design of its own |
| About 300 MB held; smarter indexing | **This run:** W27b and W27c (what is held beside the entries); E5 counts what other designs would save | |
| The latest version of Everything | D5b; by default at the start of the next run | Needs the owner once |
| Everything without its service | Later, with the entry above | Needs the owner |
| A service at all? | **Nothing in this plan needs one.** E4 is a start without a scan with no service and no rights | The owner leans to no |
| Hashing to skip parts of a new walk | **This run:** E4 measures the cheap sign, a folder's time of change, and counts what it misses | A hash of a listing does not save the listing |
| Throughput for many agents | **This run:** W47. Many questions in one request: later, in N1's list | |
| Sorting and filtering for the window | **This run, as an experiment:** E1 (orders by name and time; kind, size, time, ending) | |
| Search by path, by type in a path, in several paths | **This run:** E1, E2, E3 and N1 | The owner's fear, answered with figures |
| The desktop window with Everything's features | Later. It exists as a trial; what it missed is section 15 | |
| Tree snapshot | Later; the owner is asked what he means. E4 is the nearest reading | Two words |
| Everything's change logs | D5b | |

## 13. The open issues, one by one

| Issue | Tonight | | Issue | Tonight |
|---|---|---|---|---|
| 34 mount over a watched folder | W30c | | 51 the work behind a refused answer | W26d |
| 35 network drives | W30c (Linux), W30f (Windows, tier 3) | | 52 Linux, the engines' folder | W42b |
| 36 hand-set short name | W45 | | 53 Windows, what a client accepts | W42a |
| 37 colon or backslash | W30a, W45 | | 54 a rename refused while Kojast looks | no task; into "Known" (W48) |
| 38 hard links, 39 open files, 43 maps in containers | accepted limits; they stay open with their label | | 55 saving and reading at once | no task; N2 names it for the new file |
| 40 `tidy` and case by drive | later: case rules by volume | | 56 a saved index from another system | no task; N2 |
| 41 `kojast index` and a moved folder | later; a known limit (K57) | | 57 the root unnamed while tried | W30d |
| 42 a dead reading thread | W30b | | 58 a name that stays failed | W30d, if inside its size |
| 44 the root moved away and back | later; it needs a design: a look at the root for every batch would cost a burst dearly [estimate, from 0.4 ms a look] | | 59, 60, 61, 64 the pipe | W42a |
| 45 one failed look at the root | W30b | | 62, 63 messages | W42c (tier 3) |
| 46 the second form of a loss | W45 | | 65 "No space left on device" | W30c |
| 47 a search beyond 5 s | O1 checks whether W26c closed it; what is left is W26d's | | 66 a thread left behind | W30b, if inside its size |
| 48 a folder that stays given up | the owner's question (R15) | | | |
| 49 a touch with watches run out, 50 a file that keeps failing | W30d | | | |

## 14. The three lists that are not issues

They were drawn up with the issues on 2026-12-30 from the same sources. Where each point goes:

**(a) Targets missed.** The burst: W28a. Bytes an entry: W27b, W27c. The peak with all rows, and all rows slower than before the switch: W26d. Memory after long change: W40. Eight clients: W47, R10. A start from a saved index: E4, N2. `kojast index` a sixth slower (K126): no task; the cause is the saved file's form, which N2 replaces. Names that are not ASCII: E5 counts it; no must.

**(b) Weak or flaky checks.** 1 (X55), 3, 4, 5: T3. 2 (X20, the burst figure that wobbles): judged in window 2 with six bursts of 20,000; if the same build against itself is not within a fifth, the row decides nothing and says so. 6 (X12): W42b. 7 (X32): later. 8, 9, 11: W40. 10: later. 12, 17: T4. 13: T5. 14: W45. 15 (tests that print `SKIPPED` and pass): W30c's notes say where each of its fact tests ran; a count of skipped tests in the gate's last line is T3's, if inside its size. 16 (a real second user): the owner's. 18 (records marked disturbed): window 2. 19, 20: recorded, no task.

**(c) Not sure whether bugs.** 1 (a file made a moment ago and `complete`): into "Known" at the close; waiting until caught up is later. 2, 4, 5, 9: accepted and written down already. 3 (`é`): E6. 6: W42a reads it. 7: W45, if inside its size. 8: later, with other drives. 10: W30b's reader. 11: W45's notes, no repair. 12, 13: W28b. 14: W30a, if inside its size. 15, 16: recorded in `tracker/phase-4/findings.md` by O1, no task. 17: W42a's reader. 18: W40.

## 15. What the desktop window asked of the engine

The window was to leave a list, in `desktop/README.md`, of what it needed from the engine and could not have. **On 2026-12-30 at 23:30 that file did not exist on any branch.** O1 looks for it. If it is there, each of its points gets a line here by the rule below. If it is not, the list that follows stands, which was read out of the window's code and its own comments and is marked as an inference.

Rule for each point: if a task of this plan already gives it, name the task; if it is a form of question, it goes into N1; otherwise it is "later", with a line in `IDEAS.md`. Nothing is built for the window tonight.

| What the window lacked [inferred from its code] | Where it goes |
|---|---|
| Rows from a place onward (it asks again with ten times the limit) | N1 |
| Orders by name and by time, and reversed | E1, N1 |
| To be told of a change (it asks for `status` every 250 ms to 30 s) | later; N2 names what a start state would say |
| A typed client; a path type for names that are not Unicode | W39 (tier 3) |
| A code for "too large" (it reads the words of the refusal) | W26d |
| The engine's own time for a question; the length of the first scan; progress of a scan; which process serves and what it holds | later: diagnostics (`IDEAS.md`) |
| Which part of a name matched | N1 |
| Wildcards, paths, "or", "not" | E1, E2, E3, N1 |

## 16. What is left out, by name

| Left out | Where it is recorded |
|---|---|
| Any search feature in the product (W29), unless D3 B | this plan, D3; N1 |
| The saved index in the product (W31) | N2; `README.md`, "What it cannot do yet" |
| Folders that were given up or cannot be followed, looked at again on a timer (issue 48, C21) | R15; issue 48; for the owner |
| Issue 44 (the root moved away and back), issue 40 (case by volume), issue 41 | section 13; the issues |
| Waiting until caught up (C6) | `tracker/phase-3/plan.md`, "Next phase"; list (c) 1 |
| A move as one event; each distinct name stored once; `.gitignore`; "this project" as a scope; folder totals; `CONTRIBUTING.md` | `tracker/phase-3/plan.md`, "Next phase"; E5 for the names |
| `é` in the product (K105) | E6 measures; N1 |
| Everything 1.5 side by side; Everything without its service | D5b; `IDEAS.md` |
| macOS; other drives and file systems; a real second user | `README.md`; `IDEAS.md`; `TRACKER.md`, "For the owner" |
| The desktop window itself | section 15; `IDEAS.md` |
| A test runner, a build cache, seeds side by side, shorter sessions | R9; section 6, "later" |
| The pass to put the repository in order between phases | `IDEAS.md` |
| A churn step that holds access away while changes are made (X32); the questions `get` and `has_below` in shadow mode | list (b) 7 and 10; `tracker/phase-3/findings.md` |
| The agent trial; an MCP server; remote trees; actions on files | `IDEAS.md` |
