# Phase four: the engine made solid for daily use

A plan for one unattended night of about ten hours, whenever the owner starts it. Written on 2026-12-30 at the close of phase three's second run by a planner that built and measured nothing, and revised once after a cold critic read it against the code, the history and the settings on GitHub. It is carried out by a session that knows only this repository, so everything it needs is here or is named here.

Marks, as in `docs/lessons.md`: **[measured]**, **[code]**, **[claimed]**, **[estimate]**. A figure without a mark has its source beside it.

**Why "phase four".** Phase three's goal was that the engine answers from the compact index, and it does (Gate B, `tracker/phase-3/gate-b.md`). What is left of its third stretch is carried here by name, with the same task numbers. Phase three closes as it stands, with its missed musts written down.

**Beside this file:** `tracker/phase-4/carried.md` says, entry by entry, where each idea of the owner, each open issue, each point of the three lists that are not issues, and each want of the desktop window goes.

**Who reads what.** The owner: sections 1 and 2. The orchestrator: all of it, once. A worker: section 5 and its own task. A second reader: the rules of `TRACKER.md` and the line "Try to break" of its task.

Contents: 1 for the owner · 2 his decisions · 3 decided by the run · 4 the state at the start, and the opening · 5 how the night is driven · 6 the pipeline · 7 the tasks · 8 the experiments · 9 the timetable · 10 stops and risks · 11 what is left out.

## 1. For the owner, in plain words

**What the night is for.** Kojast became fast. Now it is made hard to break, because you will run it on your whole drive every day. Three things happen side by side:

1. **Known ways to break it are closed,** each with a test that fails first: a file name with a colon or backslash that ends the engine; a short name set by hand whose changes are missed; one failed look at the indexed folder that ends the engine; a reading thread that dies unnoticed; a huge answer that makes the engine do all the work, and hold hundreds of megabytes, before it refuses; folders on a network or another file system that the engine cannot follow and does not say so.
2. **A long run is tried on GitHub's machines:** two million changes against a running engine, with its memory read all the way, because the index grew with long use in the prototype and you start daily use now.
3. **Your fear about search is answered with figures.** Small throwaway programs try the questions Everything has and Kojast lacks (below one folder or several, by ending, by a word in the path, "or" and "not", kind, size, time) on your real trees, beside Everything on the same machine. The same for a start without a scan, from a saved index. You get tables, and two short design notes to approve.

The first hour goes into the way of working, because in the last runs most time went into checking and measuring, not into writing code: a lock so that builds do not disturb each other or a measurement, one script that lands a finished task, records written per task so that parallel tasks no longer collide, and the one check that fails by chance mended.

**What you find in the morning if it goes well** [estimate, from what the last run landed on this machine]:

- **About twelve merged pull requests,** each green on both systems, not more. Section 7 names the twelve; everything else in this plan runs only if the night is ahead, and nobody is promised it.
- **8 to 11 of the 33 open issues repaired.** Of the four marked "high": two repaired (the colon or backslash, the hand-set short name); one half (network folders on Linux say that they cannot be followed; Windows is not reached); one only if the night is ahead (a drive mounted over a watched folder).
- One table of figures: Everything / the start of the night / now, for both real trees and Linux, taken at the end with nothing else running.
- A report on search with a verdict for each kind of question (build it, ask the owner, rethink it, drop it), one on the saved index, and two design notes. Figures that came late are marked as a draft.
- A list "For the owner", most important first.

**What the night will not do.** It does not touch `main`, asks for no administrator rights, installs nothing and adds no dependency to the product. It does not work on the desktop window. With the recommended answer to D2 it does not work on the two missed targets (memory for each entry; catching up after many changes while being asked without pause): both are honest today and neither is felt in ordinary use.

**Two things I decided for you, because you had already said them. Say so if you want otherwise:**

- The search work is experiments and a design note; nothing of it is built into the product in this night (R16).
- Regular expressions are only measured, three ways, in the throwaway folder `spikes/`; the rule on dependencies is not touched (R17).

**Before you go to bed (five minutes).** Mains power. Pause Windows Update for a day. Docker Desktop and Everything running. Close the desktop window, browsers and anything heavy. The run may stop the sync client for its measuring sessions and start it again, as you allowed on 2026-12-30 (K128). At least 40 GB free on drive C:.

## 2. Decisions for the owner before the run

Three. If you answer nothing, the run takes what is marked "working plan" or "recommended", and "no" for D3. Your answers are recorded in `docs/decisions.md` by the opening task.

**D1. Do you merge phase three into `main` before the run?** You said on 2026-12-30 that you merge it once, after the engine was switched to the compact index. It is switched.

| Option | What it means | Cost |
|---|---|---|
| **B. No merge now; the run goes on in the branch `phase-3` (working plan)** | Nothing is needed from you. One branch; the night's twelve tasks join the same pull request | Pull request 20 has 38,026 added lines already and grows further before you read it. The nightly check on GitHub still does not run by itself, since it runs only from `main` |
| A. You have merged pull request 20 before the run starts | The run makes a branch `phase-4` from `main`. What you read later is the night alone. The nightly check runs by itself | Reading 38,026 lines is an evening, not ten minutes. It must wait until the last two tasks of phase three (answers made off the thread that applies changes; the desktop window) are in `phase-3` |

Not offered: a new branch on top of the unmerged one. If the first were squashed later, every commit of the second would have to be moved by hand.

**D2. After the first bugs, what takes the next places?** The night lands about twelve tasks. Four are the way of working, five are the bugs named in section 1, one is the long run, one is the experiments. This question is about the twelfth place and about what comes next if the night is ahead.

| Option | What takes the place | Cost |
|---|---|---|
| **A. More bugs (recommended).** A touch on a folder that keeps a large index busy on Linux; one failing file that keeps the first scan from ever ending. If ahead: watching for a drive mounted over a folder, then the security findings | The experiments run beside the bug work all night | The two missed targets are not worked on: memory for each entry (88 to 91 bytes against a target of 80) and catching up after 20,000 new files while being asked without pause (5.9 s against 3.3) |
| B. The missed targets. Catching up after many changes takes that place; memory is next | The experiments still run, but are the first to give way when the machine is short | Two known bugs of the first row stay open |
| C. The missed targets before the second half of the bugs | Figures first | Two "high" bugs stay open while you start daily use. Not advised |

Said plainly: your sentence was "hardening and the postponed stuff", and then the experiments. My recommendation keeps the experiments running beside the bugs and puts the missed targets after both. That is not the order of your sentence. The reason is that the experiments need a worker and little of the machine, while the targets need the same three places as the bugs.

**D3. Two things that need you or a right.** Each is yes or no; "no" costs nothing in the night.

| Question | If yes | If no (default) |
|---|---|---|
| a. May a job on GitHub's hosted Linux machine use `sudo` to mount a file system, for the test of "a drive mounted over a watched folder"? Never on your machine | That bug gets a real test of what Linux reports, if the night reaches it | Its logic is tested against a made-up table of mounts, and the fact about Linux is listed as "relied on, not tested" |
| b. Do you set up Everything 1.5 beside 1.4 before the run (a portable copy under its own instance name; one prompt for rights; about ten minutes)? | The search experiments ask 1.5 too | They ask 1.4 only; 1.5 waits for the run after |

Still only yours, and not needed for the night: a second Windows account for the tests that need one; private vulnerability reporting on GitHub; whether folders the engine gave up are looked at again on a timer (issue 48).

## 3. Decided by the run, each with its reason

Recorded in `docs/decisions.md` by the opening task as "by the planner of phase four", so that the owner can reverse them. Rule used: what keeps an answer honest, then what is simpler, then what is faster (`TRACKER.md`).

| # | Decided | Reason (short) |
|---|---|---|
| R1 | At most **two builds at one time**, kept by a lock (T1). A measuring session takes both | Four processors and 16 GB. Three tests were red under load only (X45, X55, X65) |
| R2 | At most **three workers on product code**, one on the experiments, one on the pipeline. In the first hour only pipeline tasks build | With two workers building, 4.7 GB of 15.7 were free [measured by the run before] |
| R3 | **No task is cut from an unmerged task.** Every task is cut from the head of the phase branch by name, and starts when the files it owns are free | Squashed merges made every stacked branch a hand-made `rebase --onto` |
| R4 | **A task's pull request touches no shared document.** Its changelog lines, decisions and findings go into its own file `tracker/phase-4/notes/<task>.md`; a script joins them into `CHANGELOG.md`, `docs/decisions.md` and `tracker/phase-4/findings.md` at fixed points (T2) | Every parallel pair of tasks collided in those files |
| R5 | **Ids without a shared counter.** A worker's decision is `K-<task>-1`, its finding `X-<task>-1`. Plain numbers are given by one hand only, the orchestrator's, **from K170 and X100** | Numbers below are taken by tasks that were open at the close of phase three. An id that names its task cannot collide |
| R6 | W30, W26d, W27, W28 and W40 are **split** (section 7); X29 is done inside W45 | Files decide. And the last five engine tasks came to 1.2 to 3.1 times their expected lines |
| R7 | The owner's rule on gates (K129) **stays**. The worker runs the full gate once on its last code commit, on both systems. When the rebase before a merge brought code, the full gate runs on the hosted machines and the landing waits for it; when it brought documents only, the quick checks are enough | It is the owner's decision. The cost is in the timetable |
| R8 | **The red commit is shown red on the hosted machines** through a draft pull request that the worker opens at that commit; the next push waits until that run has ended. The red commit's id is in the notes | A pushed task branch starts no run by itself: CI runs for pull requests and for pushes to `main` and `phase-*` only [code, `.github/workflows/ci.yml`] |
| R9 | **No new tool** (`cargo nextest`, `sccache`, `cargo-deny`) | The product has five dependencies, so a build cache gains little [estimate]; a test runner is a change to the gate on three machines. T3 first makes the gate say what each step costs |
| R10 | **Eight clients at once are reported and judged by no must** until the cause of the slow 1% is named (X70) | A must with an unknown cause teaches nothing. The targets say "one client" |
| R11 | **Sessions compare the commit the night starts from with the head**, with Everything beside them: reference / before / now | The owner's form for figures. The start already holds W26c, so no session of W26c alone is owed |
| R12 | **A bug found in the night** that a user can meet becomes a GitHub issue at once, with the labels in use; a repaired issue gets a comment with the commit and the label `fixed, awaits merge`, and a line `Closes #N` in the phase's pull request | GitHub is the source of truth for bugs, and closes an issue only when the commit reaches `main` |
| R13 | Experiments live in `spikes/query` and `spikes/saved`, each a workspace of its own. They may copy from `crates/` at a named commit and may use crates the product may not. **Nothing is copied back wholesale** | `CLAUDE.md`; decision 2 of phase three |
| R14 | An experiment's verdict comes from **Gate S** (section 8), written now | So that "build it" is not a matter of mood at six in the morning |
| R15 | The timer for folders that were given up (issue 48) is **not built**; it waits for the owner | The findings leave it to him, and it is activity while idle |
| R16 | **The search work is experiments and a design note.** No search feature is built into the product in this night | The owner asked for experiments. A design note before code caught two faults in phase three |
| R17 | **Regular expressions are measured three ways in `spikes/` only:** a small matcher of our own, the crate `regex-lite`, the crate `regex`. The product's rule on dependencies is untouched; the choice is put to the owner with the figures | He asked for experiments; a spike used a crate the product may not once before (`rayon`, in W24a) |
| R18 | **The night is planned for twelve landings.** Everything else is "if ahead", in a stated order | The second run of phase three landed eight code tasks in eleven hours on this machine |
| R19 | **When a task stops.** The expected lines in this plan are set at twice a first guess, which is what the last tasks came to. A worker stops at its next green state when it has written twice the expected lines, or has worked two and a half hours, whichever comes first. It reports what is left as a second task, `<id>-2`. What is done lands if it is green by itself; the second task is next for that seat if it holds the repair of an issue of the twelve, and otherwise goes to the end of "if ahead" | The old rule ("stop at twice") would have stopped four of the last five tasks in the middle. A clock, honest sizes, and a named second task do what it meant |
| R20 | **One landing at a time,** in the order in which tasks became ready; a task that a waiting task needs goes first | A landing changes the base of every other; two at once would each start a hosted run that the other makes worthless |

## 4. The state when the run starts, and the opening task

**As it stood on 2026-12-30 at 23:30** (branch `phase-3` at `bd65f33`). The opening task checks each line again, since the run may start a day or more later.

- **Merged:** the engine answers from the compact index (W26b). Official figures: `tracker/phase-3/gate-b.md`.
- **Expected to be merged by the start:** W26c. Whoever asks makes the answer from a snapshot; the owner thread applies, publishes and packs. It adds `crates/kojast/src/snapshot.rs`, `questions.rs` and `crates/kojast-core/src/problems.rs`, deletes `inbox.rs`, and rewrites much of `engine.rs`. **If it is not in the phase branch, stop:** every product task here is planned on its files.
- **Expected to be merged by the start:** the desktop window, folder `desktop/`, a workspace of its own that the gate and CI do not build. Its `README.md` lists thirteen things it wanted from the engine (`carried.md`, table 4).
- **Open issues:** 33, numbers 34 to 66, four of them `severity: high` (34 to 37).
- **Missed at the close of phase three** (`gate-b.md`; `tracker/phase-3/w26c.md`): bytes an entry 88 and 91 on Windows, 159 on Linux, must 80. Peak with all rows 3.35 times rest, must 1.25. The index right after a burst of 20,000 files asked without pause: 5.9 s [the worker's figure], must 3.3. Eight clients on `C:\Code`: the slowest 1% of `e` 52 ms where it was 33 (X70). All rows of the whole drive by size are refused at 5 s (X71). Eight clients that each ask for every row hold 1,261 MB where one holds 300 and rest is 90 [the reader of W26c; finding X72 once written]. An engine scans at every start, 18 s for the whole drive; the saved file is JSON and nothing loads it into an engine (`crates/kojast/src/store.rs`).
- **The gate** has 11 steps (`xtask/src/check.rs`), builds Kojast in 15 forms on Windows and 17 on Linux into 8 folders, and calls `cargo build` again for every seed [code].
- **CI** [code and settings, checked by the critic]: runs for pull requests, for pushes to `main` and `phase-*`, and by hand. Its concurrency group is the event, the schedule and the ref, with `cancel-in-progress`: two merges within one full run cancel the first, and two runs started by hand on one branch cancel each other. Branch protection (the checks `linux` and `windows` required) exists for `main` and `phase-3` only. GitHub deletes a branch when its pull request is merged. Hosted, the step "The gate, full" took 107 s on Linux and 425 s on Windows at the median of three runs, the latest 729 s; the whole job started by hand took 27 minutes the last time; the quick gate of a pull request takes 98 s and 198 s [measured, `gh run list`].
- **One red hosted run has no line anywhere:** 52780383250, by hand, `phase-3`, Linux, "The gate, full".
- **In `tools/`, landed before the night** (if one is missing, O1 says so and the step is done by hand as section 5 describes): the search of an outgoing difference for private names, which refuses to run without its list of names, kept outside the repository under the user's profile; the quick look at speed; the burst with and without a flood of questions; the keep-awake; the template of a notes file.

**The opening task (O1, the orchestrator, 20 to 30 minutes)**, in this order:

1. `git fetch origin`. Establish: is W26c in the phase branch (`crates/kojast/src/snapshot.rs` exists)? Is `desktop/README.md` there? Is pull request 20 merged? With D1 B the phase branch is `phase-3` and the phase's pull request is number 20. With D1 A, make `phase-4` from `main`, **copy the protection of `phase-3` to it before the first merge** (the checks `linux` and `windows` required), and open its draft pull request into `main`. If the protection cannot be set, stop.
2. The machine: mains; 40 GB free; Docker runs a container; Everything answers; no restart pending; the keep-awake started and its id written down; the scripts named above are in `tools/`.
3. The issues: `gh issue list --state open`. Any issue not in `carried.md`, table 2, is read and placed by the rule written there. Close what W26c repaired if its merge did not (likely issue 47: read X52 and K141 first).
4. Record the owner's answers to D1 to D3, and R1 to R20, in `docs/decisions.md` from K170. Record run 52780383250 under the findings, from X100. Add to `carried.md`, table 4, what the desktop's list holds beyond the thirteen.
5. Rewrite the head of `TRACKER.md` for phase four: the state, this plan, the table of section 7 with every status `todo`, the rules of section 5 where they differ. Make `tracker/phase-4/findings.md`. One pull request of documents.
6. Make the label `fixed, awaits merge`. Start the state file (section 5).
7. Build the commit the night starts from, as "before": `pwsh tools/measure.ps1 -Build <commit>`. With that build, **save an index of `C:\Code` and of the whole drive** with `kojast index`, beside the list of private names, outside the repository, and write the time down: the experiments read them, and E4 compares them with the disk at hour 6:30.
8. **Window 0 is assumed not to be needed.** Phase three owed one Linux record that is not marked disturbed (K128); the run before takes it if the machine allows. If `bench/results/index.jsonl` has no such record of the last commit of phase three, it is taken now, 16 minutes [measured], while nobody builds yet.

## 5. How the night is driven

`TRACKER.md`, "How the run decides without the owner" and "Rules for every task", hold as they stand, with R19 in place of the row on size. What is added:

**Seats.** P1, P2, P3 work on product code; E on the experiments; T on the pipeline. A fresh worker for every task, on Opus (not Fable: the owner's standing wish). Second readers are extra and short-lived.

**The two build places.** Once T1 is in, every `cargo`, `docker` and test command of a worker, a reader or the orchestrator goes through `pwsh tools/slot.ps1 -- <command>`. Until then only the pipeline tasks build, and product workers read and write. A worker that waits for a place writes meanwhile.

**Rules in every worker's brief:**

- Cut your branch `task/<id>` from the phase branch **by name**, after `git fetch origin`. A worktree is cut from `main` by default, which is wrong (X3).
- Change only the files your task owns. If you need another, stop and say so.
- Write no line into `CHANGELOG.md`, `docs/decisions.md`, a findings file or `TRACKER.md`. They go into your notes file, made from the template in `tools/`.
- Open a draft pull request at your red commit and wait until its hosted run has ended red, before you push again (R8; `tools/red.ps1` once T2 is in).
- End no process except by its id, and only one you started.
- Nothing from the disk of the machine goes into a tracked file, a pull request or a comment: no real file name, no path under a home folder. Replay files, saved indexes and screenshots stay outside the repository.
- Stop as R19 says. Push at every green state.

**The notes file,** `tracker/phase-4/notes/<task>.md`, forty lines at most, begins with this block (the template holds it):

```
task:     W30a
status:   done | stopped at green, the rest is W30a-2 | blocked: <why>
gated:    <the last commit that changes code>   red: <commit>, hosted run <id>, red in <tests>
gate:     windows GREEN <log>, linux GREEN <log>
lines:    product +N -M (expected E); tests +N; worked H:MM
closes:   #37
differs:  none | <one line each>
```

Then: what was done; the commands that show it, as links and not as pasted output; and four sections with fixed headings that the fold reads: `## Changelog`, `## Decisions`, `## Findings`, `## Bugs for GitHub`. Commits after the gated one may touch the notes file only.

**So that twelve landings fit into one session of the orchestrator:**

| Who | Its last message may hold | Everything else goes to |
|---|---|---|
| A worker | The block above, and at most three lines headed "for the orchestrator to decide" | its notes file |
| A second reader | `holds` or `broken`; one line for each finding: its kind (a wrong answer, a lost entry, a false `complete`, a rule of `live.rs` broken; or "other"), `ran` or `read`, and the file and line | a comment on the task's pull request, with no name from the disk in it |
| The landing script | One line: task, merged commit, issues, minutes | the state file |

| The orchestrator reads back | A script decides |
|---|---|
| The block; "differs"; the lines "to decide"; a reader's findings of the first kind, each checked against the code | Whether the checks are green and the head is what was gated (T2) |
| The core of a change to the live rules, the index or the protocol; not the whole difference | Whether the outgoing difference holds a private name (the script in `tools/`) |
| The verdict line of each measuring session | Whether a must is missed (T5, once in; until then the table is read); whether the machine was quiet (`tools/measure.ps1`) |
| | Whether two builds run (T1); whether an experiment says "build" (Gate S, by its table) |

**The state file.** After every landing, and whenever the orchestrator starts a worker or decides something, one line is added to `target/run/state.md` in the main checkout and posted as a comment on the phase's pull request: the time, the task, the merged commit, and what each seat does next. A session that lost its memory, or a new one, goes on from `TRACKER.md`, the last twenty lines of the state, and `gh pr list`. Nothing the run needs is kept only in the orchestrator's head.

**Second readers.** As in phase three: for every task that changes the live rules, the threads, the protocol, the index, a checker, or a script that measures or merges. The reader gets the difference, the rules and the line "Try to break", never the worker's argument. A reader who runs things finds what a reader who reads does not, so a reader runs where the task says so, through a build place, with its harness kept outside the repository and named in its comment.

**Landing a task** (by `tools/land.ps1` once T2 is in; by hand in this order until then). One at a time (R20).

1. Read the block. Every commit after the gated one touches only the notes file, or the landing stops.
2. Fetch; rebase on the phase branch; `git range-diff` of before and after must show every patch unchanged, or the landing stops and the task is gated again.
3. Search the outgoing difference for private names.
4. Push only the refspec `task/<id>:task/<id>`, with lease.
5. **If the rebase brought anything but documents: start the full gate on the hosted machines for the pushed head and wait for it** (K129). Else wait for the pull request's quick checks only. A `gh` call that timed out is tried three times.
6. Squash-merge with a first line of at most 72 characters. GitHub then deletes the task branch; the red commit stays reachable from the pull request, and its id is in the notes.
7. Comment on the issues it closes; set the label.
8. Remove the build output of that task's checkout: only a folder `target` that is not a link, directly below `.claude/worktrees/<that checkout>`, and its folder in Docker's build volume. Never `target/baseline`.
9. Add the line to the state file.

What a landing costs in waiting: about 4 minutes when the rebase brought documents only; 10 to 15 with the hosted full gate once T4 is in; 27 before that, when the whole job by hand is the only full run there is [measured]. The worker's seat is free meanwhile and takes its next task if its files are free.

**Speed.** A task that could change speed gets the quick look before its landing (K123; the script in `tools/`): both release builds in turn, a first scan and four questions, three rounds, about three minutes, both build places held. Worse by more than a fifth: not merged until the cause is named. Official sessions are only in the closing window.

## 6. The pipeline

Savings are estimates for a night of twelve landings. T1, T2 and T4 start at once in the first hour and own files that do not meet.

| # | Change | Saves [estimate] | Risk |
|---|---|---|---|
| T1 | A lock: two builds at a time, none during a session | One spoiled session (20 to 30 min) on some nights; fewer reds under load, each a repeated gate (15 min) | A deadlock, or a worker that builds around it. Both are tested for |
| T2 | Landing by one script; records folded from the notes | 10 to 15 min of the orchestrator for each landing, about two hours a night | The worst thing that runs unattended. See its limits below |
| T4 | CI: a push to the phase branch runs the full gate; documents alone take a short way; long runs by hand, each alone | A hosted full gate of 10 to 15 min for a landing in place of 27; 3 to 4 min for each pull request of documents | A required check that never reports. The jobs keep their names and are never skipped |
| T3 | The gate: the step that is red by chance mended (X55); two tests red under load mended; one build per step; step times kept | About one gate in three was repeated for X55 | A weaker check. Shown red for its fault first, and read |
| T5 | `bench-compare` counts the musts that are missed (X41). If ahead | The orchestrator no longer reads tables to find a missed must | Low |
| T6 | A made-up tree that never changes, as a fourth scenario. If ahead | A steadier quick look: `C:\Code` holds this repository's own checkouts, so the tree changes while workers build | Decides no gate |
| later | `cargo nextest`; a build cache; churn seeds side by side; shorter sessions | Not known; T3's step times say where the gate's minutes go | R9 |

### T1. Two builds at a time, none while measuring
- **Why:** X45, X55, X65; X33's leftover.
- **Do:** `tools/slot.ps1`, two named mutexes of the system, which are given back when their process ends. A build takes whichever is free; a session takes both, always in the same order. **The wrapper sets an environment variable, and a script that sees it takes no place itself,** so `slot.ps1 -- gate.ps1` holds one place and not two. **Every wait has a limit that ends in an error** with a message, never in going on: 60 minutes for a build place, 90 for a session's two. Each wait is written with its length to a file under `target/run/`. `tools/gate.ps1` and `tools/measure.ps1` take their places themselves when nobody took one for them. `tools/measure.ps1` refuses under 10 GB free (X33). `tools/window.ps1` runs sessions as one window: it takes both places, asks the sync client to stop, runs the sessions, and **starts the client again in a `finally`.**
- **Owns:** `tools/slot.ps1`, `tools/window.ps1`, `tools/gate.ps1`, `tools/measure.ps1`. **Not:** `xtask/`.
- **Red first,** as a script of tests under `tools/`: two wrapped commands that each call a script which takes a place both end (today's design would hold both places and wait for ever); a third build waits while two run; a wait past its limit ends with an error and a non-zero exit code; a session waits for a build.
- **Done when:** the four are green; the gate run through the wrapper is green once. **Expected:** 150 lines of script. **Second reader: yes:** hold a place for ever; build during a session; leave the sync client stopped.

### T2. Landing by script, and records folded from the notes
- **Do:** (1) `tools/land.ps1 -Task <id>`: the nine steps of section 5, with `-DryRun`. Its limits are part of the task: it pushes only the one refspec; it deletes only what step 8 names, after resolving the path; it merges only into the phase branch named in `TRACKER.md`, never `main`; it holds a lock so that one landing runs at a time; it refuses when a check is red, when a later commit touches more than the notes, when `git range-diff` shows a changed patch, or when the search finds something or cannot run. (2) `tools/red.ps1`: opens the draft pull request at the red commit, waits for its run, and says which tests were red. (3) `tools/fold.ps1`: for every notes file it adds the rows under `## Changelog`, `## Decisions` and `## Findings` to the three shared documents, each row once, known by its id; existing rows are never rewritten.
- **Owns:** the three scripts. No `cargo` at all, so it builds nothing in the first hour.
- **Red first,** on a throwaway repository: a branch with a code commit after the gated one is refused; a rebase that changes a patch is refused; a `target` that is a link is not followed; folding twice gives each row once.
- **Done when:** the four are green; T4 or T1 is landed by it, first dry, then for real. **Expected:** 350 lines of script. **Second reader: yes, by running on a throwaway repository:** make it push another ref, delete outside a checkout, merge on a red check, or fold a row twice.
- **If it is not in by hour 2:** landings go on by hand; the notes are folded by hand at the close.

### T4. CI: the full gate on a push, documents alone, long runs by hand
- **Why:** R7; X9; the state of CI in section 4.
- **Do,** in `.github/workflows/ci.yml` only: (1) a push to `main` or `phase-*` runs `cargo xtask check` in full on both systems; **its concurrency group holds the commit, and it is never cancelled,** so two merges close together both keep their runs. (2) A pull request runs the quick gate as now, in jobs that keep the names `linux` and `windows`, since the branch protection asks for them; a newer push cancels the older run of the same pull request, as now. (3) A first step lists the changed paths; if all are documents (`*.md`, `tracker/`, `reports/`, `docs/`), the job runs the text rules (`cargo test --locked -p xtask --test rules --test citations --test packages`) and `cargo xtask bench-report --check`, and ends green. It is never skipped. (4) Started by hand, an input `run` chooses one run alone: `full-gate`, `shadow-100`, `blocks-full`, `tests-20`, `soak`, and with D3 a `mounts`; **the input is part of the concurrency group,** so two long runs on one branch do not cancel each other. (5) A cache for the registry and the dependencies, by an action pinned to a commit.
- **Red first:** a pull request that changes one document and puts a path under a home folder into it is red by the text rule, on the short way.
- **Done when:** that; two runs started by hand on one branch with different inputs both end; after its landing, the first two merges within ten minutes of each other both keep their push runs (the orchestrator checks, and writes the two run ids into T4's notes). **Expected:** 120 lines. **Second reader: yes:** find a change of code that takes the short way; find a pair of runs that still cancel.

### T3. The gate: no red by chance, and what each step costs
- **Why:** X55; X45 and X65; `carried.md`, list (b) 1, 3, 4, 5.
- **Read:** `xtask/src/check.rs`, `churn.rs`, `index_dump.rs`; `docs/verification.md`, section 2.
- **Do, in this order, stopping at a green state if R19 says so:** (1) "churn, faulted" no longer rests on a fault that a new listing heals. Either a second fault that nothing heals (the engine drops every fiftieth entry it is about to keep, whatever brought it), of which every seed must be red, with the old fault reported and never red; or the old fault over 20 seeds with at least 6 red. Choose by this: the step alone, five times in a row while another build runs, is never red by chance, and it grows by at most 60 s. (2) `dot_net_gives_the_size_a_file_has_now_when_asked_by_path` waits for what it wants to see, or states the fact as "old or new". (3) One `cargo build` for a step, not one for each seed; churn seed 1 is not run twice. (4) The gate keeps its whole output in a file under `target/` and one line of step times in `target/run/gate-times.jsonl`.
- **Owns:** `xtask/src/check.rs`, `churn.rs`, `index_dump.rs`, `xtask/tests/listing_facts.rs`, the fault features in `crates/kojast/Cargo.toml` and `crates/kojast-core/src/fault.rs`. Its new fault goes at one place in the code that keeps an entry, and it lands before a product task takes that file, or waits for it.
- **Red first:** with the new fault built in, every seed is red; with the fault made to do nothing, the step is red.
- **Done when:** the mended step alone is right five times in a row while another build runs; then the full gate is green once on each system. **Expected:** 300 lines. **Second reader: yes:** find a fault of the engine that the mended step no longer sees and the old one saw.

### T5. `bench-compare` counts the musts (if ahead)
- **Do:** the last line of `cargo xtask bench-compare` says how many musts are missed and names them; with `--line` it prints one line of JSON. "WITHIN THE LIMITS" is said only when no must is missed. New rows in `bench/targets.toml`: memory on Linux; a change seen in under 1 s; a selective question under 10 ms at 2.7 million entries; a start from a saved index under 1 s (K108); the time and the peak of an answer with all rows; eight clients, as figures without a must (R10). `phase_start` names the commit the night starts from.
- **Owns:** `xtask/src/bench.rs`, `bench/targets.toml`, `xtask/tests/records/`.
- **Red first:** the test that pins "within the limits" for a record that misses a must is turned round.
- **Done when:** on the records of Gate B the last line names these rows as missed, and no other: on `C:\Code` `memory_per_entry`, `burst_made_asked_throughout`, `burst_made_asked_after`, `peak_resident_all_rows`; on the whole drive `memory_per_entry`; on Linux none, which has no must. **Expected:** 240 lines. **Second reader: yes:** make it say "within the limits" with a must missed.

### T6. A tree that does not change (if ahead)
- **Do:** `cargo xtask tree make DIR --entries N --seed S` makes a tree from a seed and from the statistics of names and depths that are in the repository already (`spikes/live-index`), with capitals, names that are not ASCII and folders that `tidy` hides; `tools/measure.ps1 -Scenario made-up` measures it; its records decide no gate.
- **Owns:** `xtask/src/tree.rs` (new), a scenario in `bench/session.py`. **Expected:** 400 lines. **Second reader: no.**

## 7. The tasks

### The twelve

Hours are from a seat taking the task to its landing: the worker, the gate on both systems, the reader and the landing [estimate, from 2.75 seat-hours for each code task in the second run of phase three]. Lines are expected lines of product code, already doubled (R19).

| # | Task | Closes | Seat | Lines | Hours | Needs |
|---|---|---|---|---|---|---|
| 1 | T1 the build lock | X33 rest | T | 150 | 1.0 | |
| 2 | T2 landing and folding | | T | 350 | 1.5 | |
| 3 | T4 CI | X9 | T | 120 | 1.25 | |
| 4 | T3 the gate | X55, X45, X65 | T | 300 | 2.5 | T1 in, to build |
| 5 | W30a a name the system cannot hold | #37 | P1 | 200 | 2.75 | W26c in |
| 6 | W30b the root and the reading thread | #45, #57, #42 | P2 | 300 | 3.0 | W26c in |
| 7 | W26d1 a huge answer is refused early | #51, most of X69, X72 | P3 | 300 | 3.0 | W26c in |
| 8 | W30c folders on another file system say so | #65; #35 on Linux | P1 | 200 | 2.75 | W30a landed |
| 9 | W45 the Windows feed | #36, #46, #37 for events | the next free seat | 150 | 2.75 | its third point: W30a landed |
| 10 | W30d the live rules, two points (with D2 B: W28a in its place) | #49, #50 | P2 | 200 | 2.75 | W30b landed |
| 11 | W40s a small soak on the hosted machines | X15; X73 | T | 300 | 2.5 | T4 landed |
| 12 | EX the experiments E1, E4, E2 and the notes, as one pull request | section 8 | E | | all night | |

The opening and the close are the orchestrator's own two pull requests of documents, beside the twelve.

**Who owns which file.** P1: `lister.rs`, `walk.rs`, `feed/linux.rs`. P2: `engine.rs`, `snapshot.rs`, `watch.rs`, `threads.rs`, `crates/kojast-core/src/live.rs`, `problems.rs`. P3: `questions.rs`, `protocol.rs`, the search of the blocks. W45: `feed/windows.rs`. The crossings, each settled here:

1. W30b owns the function `Place::look` in both feed files and nothing else there; W30c and W45 leave it alone.
2. W30a owns one test in `engine.rs`, `an_entry_that_has_no_place_in_the_index_ends_the_engine`, and nothing else there.
3. `crates/kojast-core/src/problems.rs` has one owner at a time: W30b, then W30d. W30a and W30c call it and do not change it. Its form was being changed at the close of phase three (the first change after a publish copied the whole list); the opening names the commit that settled it.
4. In `live.rs`, W30b owns what is about the root (`ask_for_root`, `root_is_left_alone`, `root_is_open`); everything else is W30d's, which starts after W30b has landed.
5. T3's new fault goes at one place in the code that keeps an entry; if a product task holds that file, T3 waits for its landing.

#### W30a. A name the system cannot hold is a failed name, not the end
- **Closes:** #37 (X25, X51, K112, K74).
- **Read:** X25, X51; `crates/kojast-core/src/blocks/path.rs` (`name_bytes`), `blocks/listing.rs`, `index.rs` (`Misfit`); `crates/kojast/src/lister.rs`, `walk.rs`; the tests `a_name_like_a_drive_is_put_but_not_listed` and `an_entry_that_has_no_place_in_the_index_ends_the_engine`.
- **Do:** a name that a listing gives and that cannot be one name on this system (on Windows a colon or a backslash, as a disk written by another system can hold; a separator of the system) goes into `failed_entries` with a reason that says so, before anything is joined to a path or listed. The folder's other names are indexed, the answer is `partial`, nothing ends. The same in `kojast index`. The test in `engine.rs` demands today that `nowhere/x` ends the engine: it is rewritten with the rule, and its second case, a name longer than a block (K88), stays an end. Whether Windows itself lists such a name needs such a disk: it goes under "relied on, not tested" with what could go wrong.
- **Owns:** `lister.rs`, `walk.rs`, `blocks/listing.rs`, the making of `Misfit` in `index.rs`, the one test in `engine.rs`. **Not:** `live.rs`, the feeds.
- **Red first:** a made-up listing with `a:b` and `a\b` ends the engine; then it names both and keeps the rest. The same for `kojast index`.
- **Done when:** the gate; 20 shadow seeds on each system without a difference; `kojast index` no slower in the quick look. **Expected:** 200 lines.
- **Second reader: yes. Try to break:** reach an entry without its folder (`Misfit`) by another odd name: a dot or space at the end, `..`, a NUL, a name of separators only, a reserved name, a name with a stream (`file:stream`).
- **If inside its size:** `kojast index` calls every listing error but "gone" a refusal (`carried.md`, list (c) 14).

#### W30b. The root and the reading thread: an error that passes ends nothing, a dead thread is noticed
- **Closes:** #45 (X34), #57, #42 (X37).
- **Read:** X34, X37, X39, K95, K67, K143; `snapshot.rs` (`look_at_root`, which ends everything on any error), `engine.rs` (`check_root`, `news_of_root`, `ask_for_root`), `Place::look` in `feed/linux.rs` and `feed/windows.rs`, `live.rs` (`ask_for_root`), `watch.rs` (the feed thread), `threads.rs`.
- **Part one, the root.** The engine ends only when the root is gone or is another folder. Any other error of the look is a state of its own, "the look failed": the root is named in `unwatched_folders` with the system's reason and stays named while it is tried, the answer is `partial`, and **only the look is tried again**, after a second. Today a root named as unwatched makes `ask_for_root` read the whole tree again in depth, so one passing error would cost a whole scan (18 s on the whole drive). When the look succeeds and the root is the same folder, the name is taken back and nothing is listed.
- **Part two, the thread.** A panic of the thread that reads the feed is caught and ends the engine with an error that says so, as for a lister.
- **Owns:** see "Who owns which file".
- **Red first:** a look that fails once with an error that passes ends the engine; **a test that counts listings: one passing error, no listing;** a feed thread made to panic leaves answers `complete` and `live`.
- **Done when:** the gate; the new tests 20 times in a row on each system. **Expected:** 300 lines. If R19 stops it after part one, part two is `W30b-2` and is next for that seat.
- **Second reader: yes. Try to break:** the two locks of W26c (K65, K66): an answer that says `complete` between the failed look and the naming of the root; a root that fails, heals and is gone, in that order; a root that is another folder when the look succeeds again.
- **If inside its size:** for programs that use the library, the reading thread ends when `watch` returns (#66).

#### W26d1. A huge answer is refused early, by counting, and few are made at once
- **Closes:** #51 (S5, P19); most of X69; X72; the code the desktop window lacks.
- **Read:** K82, K141, K37; X69, X71, X72; `crates/kojast/src/questions.rs`, `protocol.rs` (`to_line`), `crates/kojast-core/src/blocks/search.rs`; the design note `reports/Design note, the blocks in the product.md`, section 2, "Bound of an answer".
- **Do:** the half of K82 that fits one task. (1) An answer that outgrows 256 KB is counted before it is made; over the client's bound (32 MB over the pipe) an error line comes at once, with a code of its own, so that no program reads words to know it. Today every row is gathered first. (2) Each row's path is built once, not from the start of its block each time. (3) A bound on how many answers over 256 KB are made at one time; a further one waits its turn, and after the search's patience gets an error line with a code. Eight clients that each asked for every row held 1,261 MB where one held 300 and rest is 90, and all eight were then refused. **The signature of `Questions::answer` stays**, so no test in `engine.rs` and nothing in `serve.rs` changes.
- **Owns:** `questions.rs`, `protocol.rs`, `blocks/search.rs`. **Not:** `engine.rs`, `serve.rs`, `pool.rs`.
- **Red first:** a question whose answer is over the bound makes all its rows before it is refused (count them); eight such questions at once hold more than twice what one holds, on a made-up tree of 200,000 files.
- **Done when:** the gate; on that tree all rows of `e` take no longer than before the switch (355 ms by size, 245 by path) [the reader's figures]; eight at once hold at most twice what one holds. **Expected:** 300 lines.
- **Second reader: yes, by running. Try to break:** an answer of exactly the bound; one row longer than 256 KB; a client that leaves while it waits its turn (is the turn given back?); a row that differs from the same row asked with a limit.
- **Left to W26d2:** rows written as they are made, the must for the peak, and X71. An answer with every row over the engine's own output is still made whole.

#### W30c. Folders on another file system say so
- **Closes:** #65; the Linux half of #35, which stays open with a comment until Windows is done (P8, C21, X63).
- **Read:** `tracker/phase-3/plan.md`, W30; `docs/platform-facts.md`, "Linux and inotify"; `feed/linux.rs`; `lister.rs`.
- **Do:** fact tests first. What a device number and a kind of file system say can be asked of mount points the system already has, without any right. (1) When a folder is listed and lies on another file system than its parent, its kind is asked for; a kind that brings no events for changes made elsewhere (network and similar kinds: the list is in the code, with its source) is listed and named in `unwatched_folders` with the reason "on another file system (kind)", so the answer is `partial` and says why. (2) When watches run out, the reason shown is "the system's limit of watches is reached (`fs.inotify.max_user_watches`)", not "No space left on device".
- **Owns:** `feed/linux.rs` but for `Place::look`; the Linux part of `lister.rs`; `tests/inotify_facts.rs`. **Not:** `live.rs`, `problems.rs`: the reason goes through what an unwatched folder already takes.
- **Red first:** a made-up listing in which a folder is of a network kind is not named; a folder over the limit of watches is named with "No space left on device".
- **Done when:** the gate on Linux; churn 20 seeds on Linux; the fact tests 20 times in a row. **Expected:** 200 lines.
- **Second reader: yes. Try to break:** a bind mount of the same device, which has the same device number; a network folder that is the root itself; a folder that changes its file system between two listings.
- **Not in it:** a mount made after the watch began (#34). That is W30m.

#### W45. The Windows feed: the hand-set short name, the second form of a loss, odd names in events
- **Closes:** #36 (X29, K104), #46, the event side of #37.
- **Read:** X29, X38; `crates/kojast/src/feed/windows.rs` (`event`, `may_be_short`, `next_events`); the tests `a_change_through_a_short_name_set_by_hand_is_missed` (`tests/watch.rs`, ignored, asserts the wrong answer) and `a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set`.
- **Do:** (1) the small repair the owner chose (K104): a short name set by hand while the engine runs is followed; one set before the engine started stays a known limit, written under "Known". The ignored test is turned round and no longer ignored. (2) Lost changes that the system reports by the error `ERROR_NOTIFY_ENUM_DIR` are a loss, as an empty read is, and not the end of the engine. (3) After W30a has landed: an event that names `a:b` does not replace the path it is joined to; it becomes a failed name.
- **Owns:** `feed/windows.rs` but for `Place::look`; `tests/watch.rs`, `tests/windows_facts.rs`. **Not:** `feed/windows_calls.rs`.
- **Red first:** the turned test; a feed that is given the error code; an event with `a:b`.
- **Done when:** the gate on both systems; the integration tests of `kojast` 20 times in a row on Windows. **Expected:** 150 lines.
- **Second reader: yes, by running on Windows. Try to break:** set, change and take away a short name in every order while files are written through both names; find an order that ends `complete` and `live` with a wrong size or a missing entry.

#### W30d. The live rules: what a touch asks again, and a scan that ends
- **Closes:** #49 (X36), #50 (X39; `tracker/phase-3/w35.md`, "What is left").
- **Read:** `live.rs`, all of it; `tracker/phase-3/w35.md` and `w35-note.md`; K95, K96.
- **Do,** each test first, on the rules, without a disk: (1) a touch on a folder asks again only for what was refused or given up below it, not for every folder without a watch. (2) A name that goes on failing during the first scan does not keep the state at `scanning`: the scan ends, the name is in `failed_entries`, the answer is `partial`.
- **Owns:** `live.rs` but for the root's functions; `problems.rs` after W30b. **Not:** anything in `crates/kojast`.
- **Done when:** the gate, with the faulted rules still each found; churn 20 seeds on each system. **Expected:** 200 lines.
- **Second reader: yes. Try to break:** a sequence that ends `complete` and `live` with a wrong index: asked, as in phase three, for the sequence itself.
- **If inside its size:** a name that failed stays named after it can be read again (#58).

#### W40s. A small soak, on the hosted machines
- **Why:** the owner starts daily use on his whole drive. In the prototype the index alone grew from 57.0 to 82.6 bytes an entry after two million changes, and packing gave back only a part (X15); the product was never run that long. And shadow mode does not compare three things (X73, by the reader of W26c): the rows that are actually sent, the snapshot itself, and the search on one thread that is taken while the engine is behind.
- **Do:** `cargo xtask soak`: a tree of 200,000 entries made from a seed; the product's engine started over its own input and output, as churn starts it; two million scattered changes (fewer, said plainly, if a hosted hour does not hold them); a client that asks all the time, also while the engine is behind; every 100,000 changes the engine is let come to rest, **the rows it sends are compared with a naive search over the tree the soak itself made**, and the engine's private memory is read by its process id. Counted too, if the engine's own timing says them: the steps of packing by the product's rule. `xtask` shares no code with the product, so the comparison is independent. Started by hand as the hosted run `soak` on both systems, so it costs this machine nothing.
- **Owns:** `xtask/src/soak.rs` (new), one arm in `xtask/src/main.rs`, the lines of the run `soak` in `ci.yml` after T4 has landed.
- **Red first:** with the gate's faulted build of the engine (it ignores every fiftieth event) the soak is red within 100,000 changes.
- **Done when:** one hosted run on each system has ended; the notes hold the curve of bytes an entry at the start, after one and after two million changes, beside the target `memory_after_2m_changes`; reported, decides no gate. **Expected:** 300 lines in `xtask`.
- **Second reader: yes, by running. Try to break:** put a fault by hand into each of the three places of X73 in turn (the rows as they are written, a snapshot that is older than it says, the one-thread search) and see whether the soak goes red. What it misses becomes a finding, and the first line of the full soak's task.

### If the night is ahead, in this order

A task here starts only when a seat is free, its files are free, and it can land by hour 7:45. With D2 A the order is: **T5 · W30m · W42a · W26d2 · E3 · W42b · E5 · W27b · W42c · W39 · T6 · W30f · E6 · W26e · W28b.** W28a, W47 and W27c are not started in this night with D2 A.

With D2 B: W28a takes the tenth place of the twelve in place of W30d; the order is then **W27b · W30d · T5 · W30m · W47 · W42a · W27c · W26d2**, then as above; and the experiments are the first to give up a build place.

| Task | Closes | Owns | Lines | What it is |
|---|---|---|---|---|
| W30m the table of mounts is watched | #34 | `feed/linux.rs` after W30c | 250 | A mount made after the watch began brings no event. The feed thread also waits on `/proc/self/mountinfo`; when it changes, a folder below the root that became or stopped being a mount point is listed again and marked as in W30c. The logic is tested against a made-up table; the fact that the table wakes a waiter is tested in the hosted run `mounts` with D3 a, else listed as "relied on, not tested". Reader: a mount, an unmount and a second mount between two looks; a mount on the root; a table that changes during the first scan |
| W42a Windows: the pipe and what a client accepts | #53, #59, #60, #61, #64 | `serve/windows.rs`, both `windows_calls.rs`, `ask.rs`, the refusal in `serve.rs` | 350 | Phase three's W42, points 1, 3, 4 and 6 (`tracker/phase-3/plan.md`; `reports/Security review 2026-12-30.md`, findings 6, 8, 9, 11). The public issues 52 and 53 carry neutral text on purpose. Reader: each `SAFETY` claim against the contract of its call |
| W26d2 rows written as they are made | X71, the peak must, the rest of #47 | `questions.rs`, `protocol.rs`, `talk` in `serve.rs`, `console.rs`, and the tests in `engine.rs` that call `answer` | 400 | Rows go out through one buffer of 256 KB. A client has 10 seconds for a whole answer today; the task keeps a deadline for the whole answer, or sets a least rate, so that a reader that takes a byte a second cannot hold a place and a snapshot without end. Reader, by running: exactly that reader; a client that leaves in the middle |
| W42b Linux: the folder where engines are found | #52, X12 | `serve/linux.rs`, `serve/tests.rs` | 200 | The runtime folder is opened once and what is in it is opened relative to it, following no link. Reader: a link swapped between the check and the use |
| W27b what the engine holds for each folder | the memory must | `live.rs` after W30d; a count in `timing.rs` | 500 | Measure first what `open`, the side tables and the allocator hold. Then `open` as compact state, as the design note has it. Reader, by running: the old and the new `Live` under the same random sequences, as for X44, which was this structure and cost 12% of a scan |
| W28a catching up after a burst | the burst must | `engine.rs` after W30b | 300 | Measure first: batches, events in each, looks at the disk, the time in looks (`w26c.md` says "60,000 batches of one event each", with no record). Then one look for each path that several waiting events name, since an event is a hint to look. Reader, by running: events joined in the wrong order across a loss |
| W47 eight clients at once | X70 | `pool.rs`; the choosing of threads in `questions.rs` | 120 | Measure first: the slowest 1% with 1, 2, 4 and 8 askers against the helpers each may take. Then the smallest repair the figures point to; over 120 lines it is a finding with figures and no code |
| W42c messages that print what they are given | #62, #63 | `main.rs` (`parse`), `answer.rs` (`shown`), error lines in `protocol.rs` | 160 | X6, S10 |
| W39 a typed client | X24 | `ask.rs`, the types in `protocol.rs` | 300 | `Client::connect`, `Client::search`; the desktop window reads the lines by hand |
| W27c Linux: one table of folders | Linux memory | `feed/linux.rs` after W30m | 300 | P2: each folder's path is held three times |
| W30f Windows: a volume or network path in a folder | #35 on Windows | the Windows part of `lister.rs`; one call in `feed/windows_calls.rs` | 250 | Marked as in W30c, if a fact test shows that it brings no event |
| W26e the map leaves the product; W28b the listers' queue after a loss | | `index.rs`, `index/map.rs`; `lister.rs` | moves; 250 | As in `tracker/phase-3/plan.md`, W26d and W28 |

Each of these keeps the rules of the twelve: a test red first, the gate, a second reader where the rule on readers asks for one, a notes file.

### W48. The close (the orchestrator, from hour 7:45)
1. The last fold; `TRACKER.md` with every status; `findings.md` with an outcome in every line.
2. The closing window (section 9): the three sessions; `cargo xtask bench-report`. The table reference / before / now goes to the top of "For the owner". The musts that are missed are named row by row (by T5's line if it is in, else read from the table).
3. A cold reader, who has seen none of the run, reads the whole difference of the night and tries to make each claim false. A finding of the first kind that cannot be repaired before the end becomes an issue and the first line for the owner.
4. Lines that went stale: `README.md`, "What it cannot do yet" (a window exists); `IDEAS.md`, the entry on throughput (W26c is built); `CHANGELOG.md`, "Known", gets the limits that are in no list (#54; `carried.md`, list (c) 1).
5. The phase's pull request: what to look at first; one line `Closes #N` for every repaired issue.
6. Checked: the sync client runs again; the keep-awake is ended, by its id; no worker's process is left.
7. "For the owner", in the order to read: what is missed and why; what was decided by the run; the two design notes; what did not start.

## 8. The experiments

In `spikes/query` (E1, E2, E3, E6) and `spikes/saved` (E4, E5). One worker at a time in seat E, on one branch and one draft pull request for the night. An experiment is a small program that reads the two indexes the opening saved (they hold names of the disk and stay outside the repository) and a made-up tree, and prints figures.

**How each is measured against Everything on the same trees.** In two slots with nothing building (section 9): each question is timed in the experiment's own process on the index of `C:\Code` and of the whole drive, 20 samples; the like question is asked of the running Everything 1.4 through its library (`bench/windows/everything_ipc.py`), over all it holds, 20 samples. Both go into one record made with `record` of `bench/common.py`, marked as a trial, which decides no gate. **Beside every time stand the entries that were searched and the time for each million entries,** because Everything holds 1.21 million entries here and Kojast 2.79 million, and a ratio alone would mislead.

**A folder both hold in full.** For the one comparison that judges, E1 picks the largest folder for which Everything's count and Kojast's agree within 1%. If none has 100,000 entries, the comparison is said to be missing and no verdict rests on it.

**Before a time counts, the answer must be right:** each experiment has a naive matcher over full paths, and its fast way must give the same rows on the made-up tree and on both real trees. One difference, and its figures are not reported.

**Gate S.** "No slower than Everything" is no target and stops nothing (K108); it can only help a verdict. Each kind of question has a limit for its median on `C:\Code` and on the whole drive:

| Kind | Limit | Why |
|---|---|---|
| A filter or a scope on an ordinary search (below a folder, ending, kind, size, time) | 10 ms and 20 ms; 25 where all matches are ordered | The musts of an ordinary search (`bench/targets.toml`): a filter looks at what an entry already holds |
| A match on the whole path; "or", "not" | 20 ms and 40 ms | Twice an ordinary search: the same pass, with one more thing kept for each folder. Still under the 50 ms that a question may take during a burst |
| A wildcard | as an ordinary search | It is a search for its longest fixed part, then a check |
| A regular expression | 50 ms and 100 ms | It cannot use the fast search for a fixed text, is typed on purpose and seldom, and 100 ms is still an answer without a wait; a fiftieth of the 5 s after which a search is stopped |

| Speed | Memory it adds | Verdict |
|---|---|---|
| Under its limit, **or** no slower than Everything on the folder both hold in full | at most 2 bytes an entry | **Build it** |
| The same | over 2, at most 8 | **Ask the owner:** the note says what it costs in MB on the whole drive |
| Over its limit and slower than Everything there, but under 3 times the limit | at most 8 | **Rethink:** the note says what would close the distance |
| Over 3 times its limit; or over 8 bytes an entry at any speed; or a right answer only by building a path for every entry | | **Drop it as designed** |

| # | The question it answers | What is tried | In the twelve | Hours |
|---|---|---|---|---|
| E1 | Is a search **below one folder, or several,** as cheap as the share of the index they hold? What do **an ending, a kind, a size, a time** cost on top of a search? What does an order by name or by time cost? | Everything below a folder is one stretch of the index [code: `Blocks::below`]; finding its end walks depths one by one today. Kind, size and time in seconds are in each entry [code: `blocks/block.rs`]; an ending is the end of a name. Tried: one folder, five folders, a folder given in another case on Windows; `ext:rs`, `ext:mp3;flac`; only folders; over 100 MB; changed today | yes | 2.0 |
| E4 | Can an engine **start from a saved index in under a second** (K108) and be right soon after, with no service and no rights? | The blocks written as columns with a header and a checksum; read back and checked in full. Then catching up: one question for each folder's time of change in place of a listing; only folders whose time differs are listed. Counted: the size of the file; the time to write, to read, to check; the time to catch up, by comparing the indexes the opening saved with the disk at hour 6:30, after a night of real changes; **and what this misses:** entries whose size or time changed while their folder's time did not | yes | 2.5 |
| E2 | Can a word be matched against the **whole path**, and a word with a separator in it, without building paths? What do **"or", "not" and groups** cost against "and"? | An entry knows its name and its depth, not its folder's text [code]. Tried: one pass in path order that keeps, for each depth, whether the folder there matched, started for each share from the first path of its block; an expression in place of the flat list of words | yes | 2.5 |
| E3 | What do **`*` and `?`** cost, and **regular expressions** three ways (R17)? | A wildcard as a search for its longest fixed part, then a check. A small matcher of our own that runs in time linear in the name; `regex-lite`; `regex`. For each: time on ten patterns on names and on paths, lines of code, crates added (from `cargo metadata`), the size of the program | if ahead | 2.0 |
| E5 | What could "**smaller**" mean (the owner's 300 MB)? | Counted from the saved indexes, no timing: the share of entries below folders that tools make; what storing each distinct name once would save; what names that are not ASCII cost | if ahead | 1.0 |
| E6 | What does it cost that **`e` also finds `é`** (K105: "measured first")? | A folded copy against a table used while searching | if ahead | 1.5 |

For E4 the reference is Everything's own start: 1.2 to 1.5 s from a file of 93 to 111 MB [measured, `docs/lessons.md`]. **Build it** when reading and checking the whole drive take at most 1.0 s and catching up at most a quarter of a first scan. **Rethink** when catching up takes half a scan or more: then a plain new scan behind an index that answers as `behind` is simpler. What it misses decides how an answer after such a start stays honest, which is the note's main point.

**Two design notes for the owner, before anything is built.** Each three pages at most, in `reports/`, read by a cold reader who tries to make it false. **A note is written only from figures that are in hand; a part whose figures came late or not at all is marked "draft, not measured".** No task of this plan builds from them.

- **N1, "What a question can say"** (from E1, E2; E3 and E6 if they ran): the form of the question in the protocol, so that a window and a typed search mean the same; which words of Everything's syntax Kojast takes and which not, each judged by the owner's test ("does it help find a file, or know that there is none?"); what `complete` means for a search below a folder; rows from a place onward, the orders, and the matched parts of a name, which the desktop window asked for (`carried.md`, table 4). The protocol's version must rise for a new field [code: unknown fields are errors, `protocol.rs`], and the map and the model checks must learn every new form, since they compare answers: the note sizes both.
- **N2, "The saved index, and a start without a scan"** (from E4; E5 if it ran): the file; what is checked before it is trusted; the states an answer has between the start and being caught up; what stays wrong until a slower pass and how it is said; serving a saved index, which the window asked for; what Everything 1.5 claims to do here (`IDEAS.md`), as claims.

**Not tried:** Everything 1.5 beside 1.4 (D3 b); other drives and file systems; file contents.

## 9. The night's timetable

Hours from the start. Times of tasks are estimates; the measured parts are marked.

**Before every window and slot:** `tools/window.ps1` takes both build places, asks the sync client to stop and starts it again in a `finally`; the desktop window is not running; Docker's machine drops its file cache (the script does it); Everything is running and is the only other thing asked. A session that begins busy waits twenty minutes at most and is then taken as "in use", which decides nothing (`TRACKER.md`).

| Hours | What runs | Landings (one at a time) |
|---|---|---|
| 0:00 to 0:25 | O1, the opening: the state, the protection, the issues, the tracker, the "before" build, the two saved indexes | the tracker |
| 0:25 to 1:15 | **Pipeline only builds:** T1, T2, T4. The workers of W30a, W30b, W26d1, T3 and E1 read, and write their red tests and code, and build nothing. Window 0 falls here if it is owed (16 min) | |
| about 1:15 | T1 lands, by hand. **Product workers take their first build.** Red commits go up as draft pull requests | T1 |
| 1:15 to 2:15 | T4 lands (by T2's script, first dry). T2 lands. From here a landing with a hosted full gate waits 10 to 15 min, not 27 | T4, T2 |
| 2:15 to 4:15 | The first wave reaches its gates and readers. E1 ends; E4 begins. The pipeline seat goes from T3 to W40s | T3 (about 2:45), W30a (3:10), W30b (3:35), W26d1 (4:00) |
| about 4:15 | **First fold.** Then the experiments' first slot, 15 min: E1's questions and Everything's | |
| 3:15 to 7:00 | The second wave, each as its files come free: W30c after W30a, W45 in the next free seat, W30d after W30b. E4, then E2 | W40s (about 5:45); then its hosted runs are started, an hour each |
| 6:30 | E4 compares the saved indexes with the disk | |
| 6:40 to 7:00 | **The experiments' second slot,** 20 min: E4, E2, and E3 if it exists | W30c, W45, W30d (6:15 to 7:30) |
| 7:00 | **No new task on product code starts.** What is open is finished, or stopped at green (R19). N1 and N2 are written from the figures in hand and go to their reader | |
| 7:30 to 7:45 | The last landings. **Second fold.** The hosted long runs are started by hand, each alone: 100 shadow seeds, the blocks in full | EX; the last product task |
| 7:45 to 8:05 | The full gate on the head of the phase, here, on both systems, once. The cold reader begins to read | |
| 8:05 to 9:35 | **The closing window:** `C:\Code` (30 min), the whole drive (17 to 25), Linux (16), the start of the night against the head, Everything beside the two of Windows [measured lengths], with their rests | |
| 9:35 to 10:00 | W48: the last fold, the figures, "For the owner", the phase's pull request | the close |

Twelve landings wait, together, about two and a half hours for hosted checks [estimate: three at 27 or 4 minutes before T4 is in, nine at 10 to 15]. That waiting costs no seat: a seat takes its next task as soon as the files are free.

**The state of the repository if the run stops at the end of an hour.** Every hour is safe to leave for three reasons: the phase branch changes only by a squashed pull request that was green on both systems, so its head is always whole; every task is pushed at each green state, as a draft pull request, so no work is only on this machine; and a task's records land with its code, in its notes file, so what was done can be read from the branch, from `gh pr list` and from the state file even if the shared documents were not yet folded.

| End of hour | The phase branch holds | Open, as draft pull requests | Not yet done |
|---|---|---|---|
| 1 | the tracker of phase four | T1, T2, T4 near their end; the first wave's tests, unbuilt | every build of the product |
| 2 | T1, T4, perhaps T2 | the first wave, each with its red commit shown red | the fold |
| 3 | the three, and T3 | W30a, W30b, W26d1 at their gates | |
| 4 | W30a, W30b, W26d1 | the second wave begun; W40s | |
| 5 | as before, folded once; the experiments' first figures are in a trial record | W30c, W45, W30d | |
| 6 | W40s; its hosted runs are going | the second wave at its gates | |
| 7 | the second wave, as far as it is green | what was stopped at green, named in its notes; EX | N1, N2 |
| 8 | everything that lands; the full gate of the head is green here | nothing that builds | the closing figures |
| 9 | as before; two of the three closing records | | the Linux record, the close |
| 10 | the close; the phase's pull request with its `Closes` lines | | what did not start, each named for the owner |

If the run stops between two folds, `tools/fold.ps1` brings the shared documents up to date from the notes; nothing else is needed to take it up again.

## 10. Stop rules and risks

**The run stops and waits for the owner when:**

- W26c is not in the phase branch at the start, or the protection of a new phase branch cannot be set (section 4).
- A check finds a wrong answer, a lost entry or a false `complete` on the head of the phase branch, and it is neither repaired test-first within ninety minutes nor undone by reverting the task that brought it. Until one of the two is done, no engine task merges.
- The landing script did something outside its limits (pushed another ref, deleted outside a checkout, merged with a red check). Landings go on by hand, and it is the first line for the owner.
- Something would need administrator rights, a second account, a push to `main`, or a new dependency in the product: that task is `blocked`; the run goes on with the others.
- The drive has under 10 GB free after the build output of every merged task is removed: nothing more is built; experiments that only count, the notes and the close go on.

**It works around:**

| When | Then |
|---|---|
| Docker does not start or its disk fails | Linux is judged on the hosted machines (as on 2026-12-30, X43). The run repairs nothing in Docker; the Linux session of the closing window is not taken and is owed, first in the owner's list |
| The hosted machines are unreachable for thirty minutes | Gates here only, one build at a time; a red commit is run here; a landing whose rebase brought code runs the full gate here on both systems in place of the hosted one, and its notes say so |
| `gh` times out | Three tries, a minute apart, by the script |
| A wait for a build place ends in its error | The orchestrator looks at who holds the places, by the file of waits; nothing is ended by name |
| A session begins or ends busy | As `TRACKER.md` has it. A closing record that is disturbed is taken once more if the hour allows; otherwise it stands with its mark and decides nothing |
| A gate is red and then green | Both runs are named in the notes; it is run a third time; a test that is red now and then is repaired before anything else merges (`TRACKER.md`) |
| A task is red three times for one reason, or R19 stops it | `blocked`; or what is green lands and the rest is `<id>-2` |
| A must is missed and nothing above applies | `merged, must missed`, with the figure and the cause, first in the owner's list |
| The orchestrator's memory of the run is cut short | It goes on from `TRACKER.md`, the state file and `gh pr list` (section 5) |

**The three things most likely to go wrong:**

1. **A task grows to twice its size or its time.** Four of the last five engine tasks did. *What the plan does:* expected sizes are doubled already; R19 stops a worker by lines or by the clock, lands what is green, and names the rest; the twelve are chosen so that each closes its issues without the one after it; and nothing outside the twelve is promised.
2. **Checking and landing fall behind writing.** Three product seats want two build places; each task wants a full gate on two systems, a reader, a quick look, and a hosted full gate before it merges. *What the plan does:* the lock makes the queue visible and logs each wait; one landing at a time, so no hosted run is made worthless by another; the mended step saves the repeats; T4 brings the hosted full gate from 27 minutes to about 12; no product task starts after hour 7.
3. **A closing figure that cannot be trusted:** a task of the system takes a processor during a session (two of three records were disturbed on 2026-12-30), or the tree of `C:\Code` changes because checkouts are cleaned. *What the plan does:* the window is at the end with both build places held and the sync client stopped; before and now are measured in turn inside one session, so the ratio holds when the absolute figure wobbles; a disturbed record keeps its mark, decides nothing and is taken again once.

## 11. What is left out, by name

Where each idea, issue and listed point goes is in `carried.md`. Left out of the night altogether:

| Left out | Where it is recorded |
|---|---|
| Any search feature in the product (W29) | R16; N1 |
| The saved index in the product (W31) | N2; `README.md`, "What it cannot do yet" |
| Folders that were given up or cannot be followed, looked at again on a timer (issue 48, C21) | R15; the issue; for the owner |
| Issues 40, 41 and 44 | `carried.md`, table 2; the issues |
| The full soak with ten million entries (the rest of W40) | `tracker/phase-3/plan.md`, W40; W40s's notes |
| Waiting until caught up (C6); a move as one event; each distinct name stored once; `.gitignore`; "this project" as a scope; folder totals; `CONTRIBUTING.md` | `tracker/phase-3/plan.md`, "Next phase" |
| `é` in the product (K105) | E6 measures, if ahead; N1 |
| Everything 1.5 side by side; Everything without its service | D3 b; `IDEAS.md` |
| macOS; other drives and file systems; a real second user | `README.md`; `IDEAS.md`; `TRACKER.md`, "For the owner" |
| The desktop window itself; several roots in one engine | `carried.md`, table 4; `IDEAS.md` |
| A test runner, a build cache, seeds side by side, shorter sessions | R9; section 6, "later" |
| The pass to put the repository in order between phases | `IDEAS.md` |
| The agent trial; an MCP server; remote trees; actions on files | `IDEAS.md` |
