# Phase four: the engine made solid for daily use

A plan for one unattended run without a fixed length: one list in order of priority, worked down for as long as the run goes, and safe to pause after every landing. Written on 2026-12-30 at the close of phase three by a planner that built and measured nothing; revised after a cold critic, after the owner's decisions of that evening, and after a reader walked it as the session that must carry it out. That session knows only this repository, so everything it needs is here or is named here.

Marks, as in `docs/lessons.md`: **[measured]**, **[code]**, **[claimed]**, **[estimate]**. A figure without a mark has its source beside it.

**Why "phase four".** Phase three's goal was that the engine answers from the new, smaller index, and it does (Gate B, `tracker/phase-3/gate-b.md`). What is left of its third stretch is carried here by name, with the same task numbers.

**Beside this file:** `tracker/phase-4/carried.md` says, entry by entry, where each idea of the owner, each open issue, each point of the three lists that are not issues, and each want of the desktop window goes.

**Who reads what.** The owner: sections 1 and 2. The orchestrator: all of it, once. A worker: section 5 and its own task. A second reader: the rules of `TRACKER.md` and the line "Try to break" of its task.

Contents: 1 for the owner · 2 what he decided · 3 decided by the run · 4 the state at the start, and the opening · 5 how the run is driven · 6 pausing, marks, taking up again · 7 the pipeline · 8 the list · 9 the experiments · 10 stops and risks · 11 what is left out.

## 1. For the owner, in plain words

**What this run is for.** Kojast became fast. Now it is made hard to break, because you will run it on your whole drive every day. The run has no fixed length: it works down one list, most important first, and you can pause it at any moment. Whatever it has finished by then is merged, checked on Windows and Linux, and safe to leave; the top of the phase's pull request says where it stands and what is next.

**The list, in the order it is worked:**

1. **The way of working** (four small tasks): a lock so that builds do not disturb each other or a measurement; one script that lands a finished task; records written per task so that parallel tasks no longer collide; the one check that fails by chance mended. In the last runs most time went into checking and measuring, not into writing code.
2. **Versions.** From here on Kojast has a version number: `kojast --version`, a changelog headed by version, and what phase three delivered named 0.1.0. The scheme is one page and is yours to approve by merging; the run makes no tag. The commands for your release are written out for you.
3. **Known ways to break the engine, each closed with a test that fails first:** a file name with a colon or backslash in it, which ends the engine; one failed look at the indexed folder, which ends the engine; a huge answer for which the engine does all the work, and holds hundreds of megabytes, before it refuses; folders on a network or another file system that the engine cannot follow and does not say so; a file with an old-style short name (like `PROGRA~1`) set by hand, whose changes are missed; a small change that makes the engine re-read far too much on Linux; one unreadable file that keeps the first scan from ever ending.
4. **Everything 1.5, as you asked:** the portable build, as a second, separate copy beside your installed 1.4, without its service and without administrator rights, measured beside 1.4 and Kojast: time until it can be searched, memory, the same questions, and what it cannot do without the service.
5. **Your fear about search, answered with figures.** Small throwaway programs try the questions Everything has and Kojast lacks (below one folder or several, by ending, by a word in the path, "or" and "not", kind, size, time) on your real trees. The same for starting from an index kept in a file, so that the engine need not read the whole drive at every start. You get tables and two short design notes. Nothing of this is built into the product yet.
6. **A long run on GitHub's machines:** two million changes against a running engine, with its memory read all the way.
7. **Then, for as long as the run goes:** a drive mounted over a watched folder; the security findings; the two missed targets (memory for each entry; catching up after many changes while being asked without pause); the rest.

**Where you look first.** The first lines of the phase's pull request on GitHub. They are rewritten as the run goes: what is merged and which issues it repaired, what is in work, what is next, which targets are missed, and what waits for you. If the run died, they still say where it stood.

**Figures** come at marks, not at an hour: a full measurement (Everything / the start of the run / now, for both real trees and Linux) after the first nine landings, after the next five, then after every six, and once more before a pause if you announce one.

**Decided for you by the run, because you said "with the right priority". Say so if you want otherwise:**

- Bugs come before the two missed targets; the experiments run beside the bugs, because they need a worker and little of the machine.
- The search work is experiments and a design note; nothing of it goes into the product until you have read the note.

**What the run will not do.** It does not touch `main`, asks for no administrator rights (if a prompt for rights appears, that task stops), installs nothing on your machine but the portable Everything 1.5 in a folder outside the repository, and adds no dependency to the product. It does not work on the desktop window. It does not use the VPS.

**Before you start it (five minutes).** Merge pull request 20. Mains power. Pause Windows Update for a day. Docker Desktop and Everything running. Close the desktop window, browsers and anything heavy. The run stops OneDrive for its measurements and starts it again, as you allowed on 2026-12-30. At least 40 GB free on drive C:.

## 2. What the owner decided on 2026-12-30, and what only he can do

| # | Decided | Where in the plan (for the run) |
|---|---|---|
| O1 | **He merges phase three into `main`** (pull request 20). The run makes the branch `phase-4` from `main` | Section 4. The opening also copes with "not merged after all": then it goes on in `phase-3` |
| O2 | **No fixed length.** "I don't care about how long is the run. But with right priority, then if tomorrow I decided to pause it it will be alright" | One list in order (section 8); safe after every landing; pausing and taking up again (section 6) |
| O3 | **The priority is the run's to set** | R21 |
| O4 | **Regular expressions wait.** GitHub issue 70 holds them | No experiment on them; no row in Gate S |
| O5 | **Versioning from the next version onwards** | Task V1, fourth in the list |
| O6 | **Linux tests that need root run on GitHub's hosted machines, with `sudo`.** Never on his machine | The hosted run `mounts` (T4); the real tests of W30c and W30m |
| O7 | **The latest Everything is tested by the run:** the portable build, without its service | Task E0, first for the experiments' seat |
| O8 | **The VPS is not used by this run** | Below |

**Only the owner:**

- Merge pull request 20 before the start; merge phase four when he chooses. Merging phase four approves the versioning scheme (`docs/versions.md`, written by V1) and the decisions of section 3.
- The release: a tag and its notes, by the commands in `docs/versions.md`. This changes his decision 12 ("no more tags are made") for release tags only, and is his to make.
- The VPS: if he wants it as a second place for long Linux runs, he sets up access limited to a test user and says whether the machine is in production. The tests mount file systems as root and make hundreds of thousands of files, so the run does not go looking for a way in.
- A second Windows account for the tests that need one; private vulnerability reporting on GitHub; whether folders that the engine could not read and stopped trying are looked at again on a timer (issue 48).

## 3. Decided by the run, each with its reason

Recorded in `docs/decisions.md` by the opening task as "by the planner of phase four", so that the owner can reverse them. Rule used: what keeps an answer honest, then what is simpler, then what is faster (`TRACKER.md`).

| # | Decided | Reason (short) |
|---|---|---|
| R1 | At most **two builds at one time**, kept by a lock (T1). A measuring session takes both | Four processors and 16 GB. Three tests were red under load only (X45, X55, X65) |
| R2 | At most **three workers on product code**, one on the experiments, and the pipeline's. Two product workers while less than 40 GB are free. Until T1 has landed only pipeline tasks build | With two workers building, 4.7 GB of 15.7 were free; one finished engine task holds 4.9 GB on Windows and 4.5 in Docker [measured by the run before] |
| R3 | **No task is cut from an unmerged task.** Every task is cut from the head of the phase branch by name, and starts when the files it owns are free | Squashed merges made every stacked branch a hand-made `rebase --onto` |
| R4 | **A task's pull request touches no shared file of records:** not `CHANGELOG.md`, `docs/decisions.md`, a findings file or `TRACKER.md`. Its rows go into its own file `tracker/phase-4/notes/<task>.md`; a script joins them at fixed points (T2). A task does own its tests and the passages of `docs/` that describe its code. Where `CLAUDE.md` says that decision rows go into the task's own pull request, R4 wins; T2 changes that sentence to match | Every parallel pair of tasks collided in those files |
| R5 | **Ids without a shared counter.** A worker's decision is `K-<task>-1`, its finding `X-<task>-1`. Plain numbers are given by one hand only, the orchestrator's, **from K170 and X100** | Numbers below are taken. An id that names its task cannot collide |
| R6 | W30, W26d, W27, W28 and W40 are **split** (section 8); X29 is done inside W45 | Files decide. And the last five engine tasks came to 1.2 to 3.1 times their expected lines |
| R7 | The owner's rule on gates (K129) **stays**. The worker runs the full gate once on its last code commit, on both systems. When the rebase before a merge brought code, the full gate runs on the hosted machines and the landing waits for it; when it brought documents only, the quick checks are enough. T2 and T4, which change no code that the local gate builds, owe the hosted full gate instead of the local one | It is the owner's decision |
| R8 | **The red commit is shown red on the hosted machines** through a draft pull request that the worker opens at that commit; the next push waits until that run has ended. The red commit's id is in the notes | A pushed task branch starts no run by itself: CI runs for pull requests and for pushes to `main` and `phase-*` only [code, `.github/workflows/ci.yml`] |
| R9 | **No new tool** (`cargo nextest`, `sccache`, `cargo-deny`) | The product has five dependencies, so a build cache gains little [estimate]; T3 first makes the gate say what each step costs |
| R10 | **Eight clients at once are reported and judged by no must** until the cause of the slow 1% is named (X70) | A must with an unknown cause teaches nothing |
| R11 | **Sessions compare the commit the run starts from with the head**, with Everything beside them: reference / before / now | The owner's form for figures |
| R12 | **A bug that the run finds** and that a user can meet becomes a GitHub issue at once, with the labels in use, and may enter the list by the rule in `carried.md`, table 2. A repaired issue gets a comment with the commit and the label `fixed, awaits merge`, and a line `Closes #N` in the phase's pull request | GitHub is the source of truth for bugs, and closes an issue only when the commit reaches `main` |
| R13 | Experiments live in `spikes/query`, `spikes/saved` and `spikes/everything15`, each a workspace of its own. They may copy from `crates/` at a named commit and may use crates the product may not. **Nothing is copied back wholesale** | `CLAUDE.md`; decision 2 of phase three |
| R14 | An experiment's verdict comes from **Gate S** (section 9), written now | So that "build it" is not a matter of mood |
| R15 | The timer for folders that were given up (issue 48) is **not built**; it waits for the owner | The findings leave it to him, and it is activity while idle |
| R16 | **The search work is experiments and a design note.** No search feature is built into the product before the owner has read the note | He asked for experiments. A design note before code caught two faults in phase three |
| R17 | Withdrawn: the owner decided that regular expressions wait (O4, issue 70) | |
| R18 | **No number of landings is promised.** The list is worked in its order; a later item starts before an earlier one only when the earlier one waits for a file or a landing | The second run of phase three landed eight code tasks in eleven hours; the owner may pause at any moment |
| R19 | **When a task stops.** The expected lines in this plan are set at twice a first guess, which is what the last tasks came to. A worker stops at its next green state when it has written twice the expected lines, or has worked two and a half hours **counted from its first build place**, whichever comes first. It reports what is left as a second task, `<id>-2`. What is done lands if it is green by itself. The orchestrator starts the second task when the first part has landed: next for that seat if it holds the repair of an issue, and otherwise at the end of the list | The old rule ("stop at twice") would have stopped four of the last five tasks in the middle |
| R20 | **One landing at a time,** in the order in which tasks became ready; a task that a waiting task needs goes first | A landing changes the base of every other; two at once would each start a hosted run that the other makes worthless |
| R21 | **The priority** (O3): the way of working; versions; the bugs a user can meet; the experiments beside them; the long run; then the security findings, the missed targets, and the rest | So that a pause at any point leaves the most useful part done. The missed targets are honest today and not felt in ordinary use |
| R22 | **Marks** in place of hours (section 6): a measuring window and a cold read after the ninth landing, after the fourteenth, then after every sixth, and before an announced pause | There is no "hour 8" any more |

## 4. The state when the run starts, and the opening task

**As it stood on 2026-12-30** (branch `phase-3` at `0eb2eb3`). The opening checks each line again, **by files and by GitHub, not by the tracker's table**.

- **Merged:** the engine answers from the new index (W26b). Official figures: `tracker/phase-3/gate-b.md`.
- **Expected to be merged by the start:** W26c. Whoever asks makes the answer from a snapshot; one thread applies changes, publishes and packs. It adds `crates/kojast/src/snapshot.rs`, `questions.rs` and `crates/kojast-core/src/problems.rs`, deletes `inbox.rs`, and rewrites much of `engine.rs`. Every product task here is planned on its files.
- **Expected to be merged by the start:** the desktop window, folder `desktop/`, a workspace of its own that the gate and CI do not build. Its `README.md` lists thirteen things it wanted from the engine (`carried.md`, table 4).
- **Open issues:** 33 bugs, numbers 34 to 66, four of them `severity: high` (34 to 37); and issue 70, regular expressions, for later.
- **Missed at the close of phase three** (`gate-b.md`; `tracker/phase-3/w26c.md`): bytes an entry 88 and 91 on Windows, 159 on Linux, must 80. Peak with all rows 3.35 times rest, must 1.25. The index right after a burst of 20,000 files asked without pause: 5.9 s [the worker's figure], must 3.3. Eight clients on `C:\Code`: the slowest 1% of `e` 52 ms where it was 33 (X70). All rows of the whole drive by size are refused at 5 s (X71). Eight clients that each ask for every row hold 1,261 MB where one holds 300 and rest is 90 (X72). An engine scans at every start, 18 s for the whole drive; the saved file is JSON and nothing loads it into an engine (`crates/kojast/src/store.rs`).
- **Versions** [code]: every manifest says `0.0.0`, each by itself; `kojast` has no `--version`; the protocol's number is 1 (`protocol.rs`), the saved file's format 1 (`store.rs`); `CHANGELOG.md` is headed by phases; the tags are the 21 `history/*`, and decision 12 says no more are made.
- **The gate** has 11 steps (`xtask/src/check.rs`), builds Kojast in 15 forms on Windows and 17 on Linux into 8 folders, and calls `cargo build` again for every seed [code].
- **CI** [code and settings]: runs for pull requests, for pushes to `main` and `phase-*`, and by hand. Its concurrency group is the event, the schedule and the ref, with `cancel-in-progress`: two merges within one full run cancel the first, and two runs started by hand on one branch cancel each other. Branch protection (the checks `linux` and `windows` required; administrators not bound by it) exists for `main` and `phase-3` only. GitHub deletes a branch when its pull request is merged, and refuses to merge a draft. Hosted, the step "The gate, full" took 107 s on Linux and 425 s on Windows at the median of three runs, the latest 729 s; the whole job started by hand took 27 minutes the last time; the quick gate of a pull request takes 98 s and 198 s [measured, `gh run list`].
- **One red hosted run has no line anywhere:** 52780383250, by hand, `phase-3`, Linux, "The gate, full".
- **In `tools/`** [code, pull request 69]: `outgoing.ps1` (searches what a push would add for paths below a home folder and for the names in a list kept outside the repository; exit 0 nothing, 1 found, 2 it has no list and searched nothing), `quick-look.ps1`, `burst.ps1`, `keep-awake.ps1`, `gate.ps1`, `measure.ps1`. **Not there:** a template for the notes file (T2 makes it), the lock, the landing.

**The opening task (the orchestrator), in this order, before any worker starts:**

1. `git fetch origin`. **The phase branch.** If pull request 20 is merged: make `phase-4` from `main`, **copy the protection of `phase-3` to it before the first merge** (the checks `linux` and `windows` required), and stop if that cannot be done. If it is not merged after all: the phase branch is `phase-3` and the phase's pull request is number 20. The main checkout stays on the phase branch.
2. **W26c.** If `crates/kojast/src/snapshot.rs` is in the phase branch, go on. If not, and the notes of `task/w26c` show both gates green and its reader's findings answered: land it first, by hand, by the steps of section 5. Otherwise start only the pipeline tasks and the experiments, look again each hour, and start product tasks once it has landed.
3. **The desktop.** If `desktop/` is not in the phase branch, go on without it, and read its list from `desktop/README.md` on the branch `task/desktop`.
4. **The machine.** Mains; no restart pending; Docker runs a container; Everything answers; `pwsh tools/outgoing.ps1 -Range HEAD..HEAD` ends with 0; if it ends with 2 it has no list of names, nothing may be pushed, and the run stops and says so. The keep-awake is started for 24 hours and its process id written down; it is started again before it ends. OneDrive: the path of its program is read from the running process and kept in `target/run/` only, never posted. **The drive:** remove the folder `target` and the Docker build folder of every checkout whose task is merged (61 GB were free on 2026-12-30); below 40 GB after that, two product workers (R2).
5. **The issues:** `gh issue list --state open`. Any issue not in `carried.md`, table 2, is read and placed by the rule written there. Close what W26c repaired if its merge did not (likely issue 47: read X52 and K141 first).
6. **The records.** The owner's decisions O1 to O8 and R1 to R22 into `docs/decisions.md`, from K170. Run 52780383250 into the findings, from X100. The head of `TRACKER.md` rewritten for phase four: the state, this plan, the list of section 8 with every status `todo`, the rules of section 5 where they differ. `tracker/phase-4/findings.md` made. One pull request of documents; when it is merged, the phase's draft pull request into `main` is opened (with `phase-3`, number 20 is used) and its first lines written (section 6).
7. The label `fixed, awaits merge`. The state file started (section 5).
8. **The "before" build:** `pwsh tools/measure.ps1 -Build <start>`, where `<start>` is the head of the phase branch before step 6. With it, **an index of `C:\Code` and one of the whole drive are saved** with `kojast index --index-file`, in a folder outside the repository, and the time written down: the experiments read them.
9. **The Linux record that phase three owes** (K128). Look in `bench/results/index.jsonl` for a record of the scenario `linux` whose new build is `<start>` or a commit with the same tree (`git rev-parse <commit>^{tree}`), and that is neither in use nor disturbed. Only if there is none, take it now, as a background command, 16 minutes [measured], against `b02d64e`, the code of W26b that Gate B judged:
   `pwsh tools/measure.ps1 -Build b02d64e` and then `pwsh tools/measure.ps1 -Scenario linux -Bursts 6 -Old target/baseline/b02d64e/kojast -New target/baseline/<start>/kojast -Wait 20`
   OneDrive is stopped for it and started again, as section 6 says for every window.

## 5. How the run is driven

`TRACKER.md`, "How the run decides without the owner" and "Rules for every task", hold as they stand, with R19 in place of the row on size and the exception of section 10 for tests that are red by chance. What is added:

**Seats.** P1, P2, P3 work on product code; E on the experiments; T on the pipeline, where T1, T2 and T4 start at once. A fresh worker for every task, on Opus (not Fable: the owner's standing wish). Second readers are extra and short-lived.

**The two build places.** Once T1 has landed, every `cargo`, `docker` and test command of a worker, a reader or the orchestrator goes through the lock **by its full path in the main checkout**, `pwsh C:\Code\kojast\tools\slot.ps1 -- <command>`, because a checkout cut before T1 landed does not hold the script. **Always as a background command:** a wait for a place can outlast a foreground call, and a wrapper that is ended frees its place while its build may go on. Nobody ends a wrapper. After every landing the orchestrator runs `git pull --ff-only` in the main checkout. Until T1 has landed only the pipeline tasks build, and product workers read and write.

**Rules in every worker's brief:**

- Cut your branch `task/<id>` from the phase branch **by name**, after `git fetch origin`. A worktree is cut from `main` by default, which is wrong (X3).
- Change only the files your task owns. If you need another, stop and say so. If two tasks need one file, the earlier in the list keeps it; the other stops at green and waits.
- Write no line into the shared files of records (R4). Your rows go into your notes file.
- **Before every push:** `pwsh C:\Code\kojast\tools\outgoing.ps1 -Repo <your worktree>`. Unless it ends with 0, no push. The text of a pull request, a comment or a commit message holds no name from the disk: only ids of tasks, commits, branches and tests, and figures.
- Open a draft pull request at your red commit and wait until its hosted run has ended red, before you push again (R8; `tools/red.ps1` once T2 is in).
- End no process except by its id, and only one you started. Run nothing during a measuring window.
- Nothing from the disk of the machine goes into a tracked file: no real file name, no path under a home folder. Replay files, saved indexes and screenshots stay outside the repository.
- Stop as R19 says. Push at every green state.

**The notes file,** `tracker/phase-4/notes/<task>.md`, forty lines at most, begins with this block (T2 puts the template into `tools/notes-template.md`; until then it is copied from here):

```
task:     W30a
status:   done | stopped at green, the rest is W30a-2 | blocked: <why>
gated:    <the last commit that changes code>   red: <commit>, hosted run <id>, red in <tests>
gate:     windows GREEN <log>, linux GREEN <log>
lines:    product +N -M (expected E); tests +N; worked H:MM from the first build place
closes:   #37
differs:  none | <one line each>
```

Then: what was done; the commands that show it, as links and not as pasted output; and four sections with fixed headings that the fold reads: `## Changelog`, `## Decisions`, `## Findings`, `## Bugs for GitHub`. Commits after the gated one may touch the notes file only.

**So that many landings fit into one session of the orchestrator:**

| Who | Its last message may hold | Everything else goes to |
|---|---|---|
| A worker | The block above, and at most three lines headed "for the orchestrator to decide" | its notes file |
| A second reader | `holds` or `broken`; one line for each finding: its kind (a wrong answer, a lost entry, a false `complete`, a rule of `live.rs` broken; or "other"), `ran` or `read`, and the file and line | a comment on the task's pull request |
| The landing script | One line: task, merged commit, issues, minutes, GB free | the state file |

| The orchestrator reads back | A script decides |
|---|---|
| The block; "differs"; the lines "to decide"; a reader's findings of the first kind, each checked against the code | Whether the checks are green and the head is what was gated (T2) |
| The core of a change to the live rules, the index or the protocol; not the whole difference | Whether what goes out holds a private name (`tools/outgoing.ps1`) |
| The verdict line of each measuring session | Whether a must is missed (T5, once in; until then the table is read); whether the machine was quiet (`tools/measure.ps1`) |
| | Whether two builds run (T1); whether an experiment says "build" (Gate S, by its table) |

**The state file,** `target/run/state.md` in the main checkout. After every landing, and whenever the orchestrator starts a worker or decides something, one line is added and posted as a comment on the phase's pull request: the time; what landed, with its merged commit; what is next; and **for every worker that is alive its agent id, task, worktree, branch and pull request.** A session whose memory was summarised reads the last line to know who is alive. Until T2 is in, a line holds ids, branch names and numbers only, no free text; from then on the script checks the text against the list of names before it posts.

**Second readers.** As in phase three: for every task that changes the live rules, the threads, the protocol, the index, a checker, or a script that measures or merges. The reader gets the difference, the rules and the line "Try to break", never the worker's argument. A reader runs where the task says so, through a build place, with its harness kept outside the repository and named in its comment.

**Landing a task** (by `tools/land.ps1` once T2 is in; by hand in this order until then). One at a time (R20).

1. Read the block. Every commit after the gated one touches only the notes file, or the landing stops.
2. Fetch; rebase on the phase branch; `git range-diff` of before and after must show every patch unchanged, or the landing stops and the task is gated again.
3. `tools/outgoing.ps1` on the outgoing difference: 0, or the landing stops.
4. Push only the refspec `task/<id>:task/<id>`, with lease.
5. **If the rebase brought anything but documents: start the full gate on the hosted machines for the pushed head and wait for it** (K129): `gh workflow run ci.yml --ref task/<id>`, with `-f run=full-gate` once T4 is in.
6. Read the jobs `linux` and `windows` of the `pull_request` run **of this exact head, by the run's id**. Both must have ended in success; a skipped job is not green.
7. `gh pr ready`, then `gh pr merge --squash` with a first line of at most 72 characters. **Never `--admin`:** administrators are not bound by the protection, so it would merge over a red check. GitHub then deletes the task branch; the red commit stays reachable from the pull request, and its id is in the notes.
8. Comment on the issues it closes; set the label.
9. Remove the build output of that task's checkout: only a folder `target` that is not a link, directly below `.claude/worktrees/<that checkout>`, and its folder in Docker's build volume. Never `target/baseline`.
10. `git pull --ff-only` in the main checkout; the line in the state file, with the GB free.

What a landing costs in waiting: about 4 minutes when the rebase brought documents only; 10 to 15 with the hosted full gate once T4 is in [estimate]; 27 before that [measured].

**The queue.** Landings one at a time do queue: four tasks ready together wait up to an hour. While a task waits to land, its seat is not idle and not free: its worker may start the next task of the list from the phase branch **only if that task owns none of the waiting task's files**; otherwise it reads for its next task and writes that task's red tests without building.

**Speed.** A task that could change speed gets the quick look before its landing (K123): `pwsh tools/quick-look.ps1 -Builds <start>,<its commit> -Root <a tree>`, three rounds, about three minutes, both build places held. Worse by more than a fifth: not merged until the cause is named. Official sessions are only at marks.

## 6. Pausing, marks, and taking the run up again

**Every landing leaves a state that is safe to leave,** for three reasons: the phase branch changes only by a pull request that was green on both systems, so its head is always whole; every task is pushed at each green state, as a draft pull request, so no work is only on this machine; and a task's records land with its code, in its notes file, so what was done can be read from the branch even when the shared documents were not yet folded.

**The fold,** after every third landing and at every mark: `tools/fold.ps1` joins the notes into `CHANGELOG.md`, `docs/decisions.md` and the findings, as one pull request of documents, and **rewrites the first lines of the phase's pull request**, which is the one place the owner opens:

```
State: running | paused at <time> | stopped: <why>.   Start <commit>, head <commit>, <n> landings.
Merged: <task> (#issue, #issue) · <task> · ...
In work: <task> (draft pull request <n>) · ...       Next: <task>, <task>, <task>
Missed musts: <row: figure against must> · ...       or: not measured since <mark>
For the owner: <at most five lines, most important first>
```

**A mark** is reached after the ninth landing, after the fourteenth, then after every sixth, whichever tasks they were (the list in section 8 shows where that falls if its order holds), and when the owner announces a pause and at least three tasks have landed since the last mark. At a mark, in this order:

1. No new build starts; workers go on writing. The fold.
2. The hosted full gate of the head is green, read by its run id (after T4 every push to the phase branch runs it); before T4, `pwsh tools/gate.ps1` here.
3. `pwsh tools/measure.ps1 -Build <head>`.
4. **The measuring window,** about 75 to 90 minutes [measured lengths: 30, 17 to 25, 16, with their rests], through `tools/window.ps1`, each session a background command. OneDrive is stopped with `<its program> /shutdown` (if only its sync service runs, that process by its id) and started again from the noted path in a `finally`; the desktop window is not running; Everything is running and is the only other thing asked. With `$a = 'target/baseline/<start>'` and `$b = 'target/baseline/<head>'`:
   `pwsh tools/measure.ps1 -Scenario code -Bursts 6 -Everything -Old $a/kojast.exe -New $b/kojast.exe -Wait 20`
   `pwsh tools/measure.ps1 -Scenario whole-drive -Everything -Old $a/kojast.exe -New $b/kojast.exe -Wait 20`
   `pwsh tools/measure.ps1 -Scenario linux -Bursts 6 -Old $a/kojast -New $b/kojast -Wait 20`
   A session that begins busy is taken after twenty minutes as "in use", which decides nothing. The experiments' questions are asked in the same window, after the three (section 9).
5. **A cold reader,** who has seen none of the run, reads the difference since the last mark and tries to make each claim false. **It runs nothing while the window measures.** A finding of the first kind that is not repaired at once becomes an issue and the first line for the owner.
6. `cargo xtask bench-report`; the table reference / before / now and the musts that are missed, row by row, go into the first lines of the pull request and into "For the owner" in `TRACKER.md`. Lines that went stale are corrected: `README.md`, "What it cannot do yet"; `CHANGELOG.md`, "Known".
7. Checked: OneDrive runs again; no session's process is left.

**When the owner announces a pause:** no new task starts; each worker stops at its next green state and pushes; what is `done` lands; a mark is taken if three tasks landed since the last one, and otherwise only the fold. Then the keep-awake is ended by its id, and the state says `paused`.

**Taking the run up again** (a new session, after a pause or a death):

1. Read `TRACKER.md`, sections 5 to 8 of this plan, the first lines of the phase's pull request, and the last thirty lines of the state (the file, or the comments on the pull request if the file is gone).
2. `git fetch origin`; `git pull --ff-only` in the main checkout; `gh pr list --state open`.
3. The workers of the old session are gone, whatever the state says. For each open draft pull request, read its notes block. `done`, and the head is the gated commit but for the notes: land it. Otherwise a fresh worker takes the branch from its last pushed commit, in a fresh worktree cut from that branch, with the task's text and the notes as its brief. Work in an old worktree that was never pushed is not trusted: it is looked at, and pushed only if it builds and `outgoing.ps1` ends with 0.
4. The machine, as in the opening, step 4: OneDrive runs (a window that was cut short leaves no record and nothing to undo, but may have left OneDrive stopped); no engine or session of the old run is left, looked for by the ids in the state; the build output of merged tasks removed; the keep-awake started.
5. If a fold is owed, fold. Then go on at the first item of the list that is neither merged nor open.

## 7. The pipeline

T1, T2 and T4 start at once and own files that do not meet. Savings are estimates for twelve landings.

| # | Change | Saves [estimate] | Risk |
|---|---|---|---|
| T1 | A lock: two builds at a time, none during a session | One spoiled session (20 to 30 min) now and then; fewer reds under load, each a repeated gate (15 min) | A deadlock, or a worker that builds around it. Both are tested for |
| T4 | CI: a push to the phase branch runs the full gate; documents alone take a short way; long runs by hand, each alone | A hosted full gate of 10 to 15 min for a landing in place of 27; 3 to 4 min for each pull request of documents | A required check that never reports. The jobs keep their names and are never skipped |
| T2 | Landing by one script; records and the owner's first lines folded from the notes | 10 to 15 min of the orchestrator for each landing | The worst thing that runs unattended. See its limits |
| T3 | The gate: the step that is red by chance mended (X55); two tests red under load mended; one build per step; step times kept | About one gate in three was repeated for X55 | A weaker check. Shown red for its fault first, and read |
| T5 | `bench-compare` counts the musts that are missed (X41). Later in the list | The orchestrator no longer reads tables to find a missed must | Low |
| T6 | A made-up tree that never changes, as a fourth scenario. Later in the list | A steadier quick look: `C:\Code` holds this repository's own checkouts, so the tree changes while workers build | Decides no gate |

### T1. Two builds at a time, none while measuring
- **Why:** X45, X55, X65; X33's leftover.
- **Do:** `tools/slot.ps1`, two named mutexes of the system, which are given back when their process ends. A build takes whichever is free; a session takes both, always in the same order. **The wrapper sets an environment variable, and a script that sees it takes no place itself,** so `slot.ps1 -- gate.ps1` holds one place and not two. **Every wait has a limit that ends in an error** with a message: 60 minutes for a build place, 90 for a session's two. Each wait is written with its length to a file under `target/run/`. A wrapper that is ended takes the command it started with it; what holds for a build inside Docker, whose container can outlive the wrapper, is found out and written in the notes. `tools/gate.ps1` and `tools/measure.ps1` take their places themselves when nobody took one for them. `tools/measure.ps1` refuses under 10 GB free (X33). `tools/window.ps1` runs sessions as one window: it takes both places, stops OneDrive as section 6 says, runs the sessions, and **starts it again in a `finally`.**
- **Owns:** `tools/slot.ps1`, `tools/window.ps1`, `tools/gate.ps1`, `tools/measure.ps1`. **Not:** `xtask/`.
- **Red first,** as a script of tests under `tools/`: two wrapped commands that each call a script which takes a place both end (today's design would hold both places and wait for ever); a third build waits while two run; a wait past its limit ends with an error and a non-zero exit code; a session waits for a build; an ended wrapper leaves no command running.
- **Done when:** the five are green; the gate run through the wrapper is green once on each system. **Expected:** 180 lines of script. **Second reader: yes:** hold a place for ever; build during a session; leave OneDrive stopped.

### T4. CI: the full gate on a push, documents alone, long runs by hand
- **Why:** R7; X9; the state of CI in section 4; O6.
- **Do,** in `.github/workflows/ci.yml` only: (1) a push to `main` or `phase-*` runs `cargo xtask check` in full on both systems; **its concurrency group holds the commit, and it is never cancelled,** so two merges close together both keep their runs. (2) A pull request runs the quick gate as now, in jobs that keep the names `linux` and `windows`; a newer push cancels the older run of the same pull request, as now. (3) A first step lists the changed paths; if all are documents (`*.md`, `tracker/`, `reports/`, `docs/`), the job runs the text rules (`cargo test --locked -p xtask --test rules --test citations --test packages`) and `cargo xtask bench-report --check`, and ends green. It is never skipped. (4) Started by hand, an input `run` chooses one run alone: `full-gate`, `shadow-100`, `blocks-full`, `tests-20`, `soak`, `mounts`; **the input is part of the concurrency group,** so two long runs on one branch do not cancel each other. `mounts` is Linux only: it builds the test file `crates/kojast/tests/mount_facts.rs` as the ordinary user and runs it with `sudo`; while the file does not exist it says so and ends green. (5) A cache for the registry and the dependencies, by an action pinned to a commit.
- **Red first:** a pull request that changes one document and puts a path under a home folder into it is red by the text rule, on the short way.
- **Done when:** that; two runs started by hand on one branch with different inputs both end; the hosted full gate is green on its last commit (R7); after its landing, the first two merges within ten minutes of each other both keep their push runs (the orchestrator checks, and writes the two run ids into T4's notes). **Expected:** 140 lines. **Second reader: yes:** find a change of code that takes the short way; find a pair of runs that still cancel.

### T2. Landing by script, and records folded from the notes
- **Do:** (1) `tools/land.ps1 -Task <id>`: the ten steps of section 5, with `-DryRun`. Its limits are part of the task: it pushes only the one refspec; it deletes only what step 9 names, after resolving the path; it merges only into the phase branch named in `TRACKER.md`, never `main`, never with `--admin`; it holds a lock so that one landing runs at a time; it refuses when a check is red or skipped, when a later commit touches more than the notes, when `git range-diff` shows a changed patch, or when `outgoing.ps1` does not end with 0. (2) `tools/red.ps1`: opens the draft pull request at the red commit, waits for its run, and says which tests were red. (3) `tools/fold.ps1`: for every notes file it adds the rows under `## Changelog`, `## Decisions` and `## Findings` to the three shared documents, each row once, known by its id, existing rows never rewritten; and it writes the first lines of the phase's pull request from the state and the notes (section 6). (4) Every text these scripts post is checked against the list of names first. (5) `tools/notes-template.md`. (6) The sentence of `CLAUDE.md` on where decision rows go, changed to R4.
- **Owns:** the three scripts, the template, that sentence. No `cargo` at all, so it builds nothing.
- **Red first,** on a throwaway repository: a branch with a code commit after the gated one is refused; a rebase that changes a patch is refused; a `target` that is a link is not followed; folding twice gives each row once; a text with a name of the list is not posted.
- **Done when:** the five are green; the hosted full gate is green on its last commit (R7); **its reader says it holds; only then** it lands a task for real, after one dry landing. **Expected:** 400 lines of script. **Second reader: yes, by running on a throwaway repository:** make it push another ref, delete outside a checkout, merge on a red or skipped check, or fold a row twice.
- **Until it is in:** landings go by hand; the notes are folded by hand at the first mark.

### T3. The gate: no red by chance, and what each step costs
- **Why:** X55; X45 and X65; `carried.md`, list (b) 1, 3, 4, 5.
- **Read:** `xtask/src/check.rs`, `churn.rs`, `index_dump.rs`; `docs/verification.md`, section 2.
- **Do, in this order, stopping at a green state if R19 says so:** (1) "churn, faulted" no longer rests on a fault that a new listing heals. Either a second fault that nothing heals (the engine drops every fiftieth entry it is about to keep, whatever brought it), of which every seed must be red, with the old fault reported and never red; or the old fault over 20 seeds with at least 6 red. Choose by this: the step alone, five times in a row while another build runs, is never red by chance, and it grows by at most 60 s. (2) `dot_net_gives_the_size_a_file_has_now_when_asked_by_path` waits for what it wants to see, or states the fact as "old or new". (3) One `cargo build` for a step, not one for each seed; churn seed 1 is not run twice. (4) The gate keeps its whole output in a file under `target/` and one line of step times in `target/run/gate-times.jsonl`.
- **Owns:** `xtask/src/check.rs`, `churn.rs`, `index_dump.rs`, `xtask/tests/listing_facts.rs`, the fault features in `crates/kojast/Cargo.toml` and `crates/kojast-core/src/fault.rs`. Its new fault goes at one place in the code that keeps an entry; if a product task holds that file, T3 waits for its landing.
- **Red first:** with the new fault built in, every seed is red; with the fault made to do nothing, the step is red.
- **Done when:** the mended step alone is right five times in a row while another build runs; then the full gate is green once on each system. **Expected:** 300 lines. **Second reader: yes:** find a fault of the engine that the mended step no longer sees and the old one saw.

### T5. `bench-compare` counts the musts (later in the list)
- **Do:** the last line of `cargo xtask bench-compare` says how many musts are missed and names them; with `--line` it prints one line of JSON. "WITHIN THE LIMITS" is said only when no must is missed. New rows in `bench/targets.toml`: memory on Linux; a change seen in under 1 s; a selective question under 10 ms at 2.7 million entries; a start from a saved index under 1 s (K108); the time and the peak of an answer with all rows; eight clients, as figures without a must (R10). `phase_start` names the commit the run starts from.
- **Owns:** `xtask/src/bench.rs`, `bench/targets.toml`, `xtask/tests/records/`.
- **Red first:** the test that pins "within the limits" for a record that misses a must is turned round.
- **Done when:** on the records of Gate B the last line names these rows as missed, and no other: on `C:\Code` `memory_per_entry`, `burst_made_asked_throughout`, `burst_made_asked_after`, `peak_resident_all_rows`; on the whole drive `memory_per_entry`; on Linux none, which has no must. **Expected:** 240 lines. **Second reader: yes:** make it say "within the limits" with a must missed.

### T6. A tree that does not change (later in the list)
- **Do:** `cargo xtask tree make DIR --entries N --seed S` makes a tree from a seed and from the statistics of names and depths that are in the repository already (`spikes/live-index`), with capitals, names that are not ASCII and folders that `tidy` hides; `tools/measure.ps1 -Scenario made-up` measures it; its records decide no gate.
- **Owns:** `xtask/src/tree.rs` (new), a scenario in `bench/session.py`. **Expected:** 400 lines. **Second reader: no.**

## 8. The list

Worked from the top (R18, R21). "Needs" is what must have landed first. Lines are expected lines of product code, already doubled (R19). The opening and each fold are the orchestrator's own pull requests of documents and are not counted as landings.

| # | Task | Closes | Seat | Lines | Needs |
|---|---|---|---|---|---|
| 1 | T1 the build lock | X33 rest | T | 180 | |
| 2 | T4 CI | X9 | T | 140 | |
| 3 | T2 landing and folding | | T | 400 | its reader |
| 4 | V1 versions | O5 | P3 | 200 | T1, to build |
| 5 | T3 the gate | X55, X45, X65 | T | 300 | T1, to build |
| 6 | W30a a name the system cannot hold | #37 | P1 | 200 | W26c; T1 |
| 7 | W30b the root and the reading thread | #45, #57, #42 | P2 | 300 | W26c; T1 |
| 8 | W26d1 a huge answer is refused early | #51, most of X69, X72 | P3 | 300 | V1 |
| 9 | EX1 Everything 1.5 (E0) and search below a folder, with filters (E1) | O7 | E | | T1, for its measuring |
| | **Mark 1: the first measuring window, cold read, report** | | | | |
| 10 | W30c folders on another file system say so | #65; #35 on Linux | P1 | 200 | W30a; T4 for `mounts` |
| 11 | W45 the Windows feed | #36, #46, #37 for events | the next free seat | 150 | its third point: W30a |
| 12 | W30d the live rules, two points | #49, #50 | P2 | 200 | W30b |
| 13 | W40s a small soak on the hosted machines | X15; X73 | T | 300 | T4 |
| 14 | EX2 a start from a saved index (E4), the whole path, "or" and "not" (E2), the notes N1 and N2 | | E | | |
| | **Mark 2** | | | | |
| 15 | W30m the table of mounts is watched | #34 | P1 | 250 | W30c |
| 16 | T5 the musts counted | X41 | T | 240 | |
| 17 | W42a Windows: the pipe and what a client accepts | #53, #59, #60, #61, #64 | P3 | 350 | |
| 18 | W26d2 rows written as they are made | X71, the peak must, the rest of #47 | P3 | 400 | W26d1 |
| 19 | W42b Linux: the folder where engines are found | #52, X12 | a free seat | 200 | |
| 20 | W27b what the engine holds for each folder | the memory must | P2 | 500 | W30d |
| | **Mark 3, and then a mark after every sixth landing** | | | | |
| 21 | W28a catching up after a burst | the burst must | P2 | 300 | W30b |
| 22 | EX3 wildcards (E3), what "smaller" could mean (E5) | | E | | |
| 23 | W42c messages that print what they are given | #62, #63 | P3 | 160 | V1 |
| 24 | W39 a typed client | X24 | P3 | 300 | W26d2 |
| 25 | W47 eight clients at once | X70 | a free seat | 120 | |
| 26 | T6 a tree that does not change | | T | 400 | |
| 27 | W30f Windows: a volume or network path in a folder | #35 on Windows | P1 | 250 | W30c |
| 28 | W27c Linux: one table of folders | Linux memory | P1 | 300 | W30m |
| 29 | E6 `e` also finds `é`; W26e the map leaves the product; W28b the listers' queue after a loss | | | | |

**The first stretch, as order.** T1, T2 and T4 start at once. The workers of V1, W30a, W30b, T3 and E0 start with them, read, and write their red tests and code, and build nothing. T1 lands first, by hand; from then product workers take build places, and their red commits go up as draft pull requests. T4 lands next, so that a hosted full gate for a landing takes 10 to 15 minutes and not 27. T2 lands when its reader says it holds. W26d1's worker starts when V1 is at its gate, since both are P3's.

**Who owns which file.** P1: `lister.rs`, `walk.rs`, `feed/linux.rs`. P2: `engine.rs`, `snapshot.rs`, `watch.rs`, `threads.rs`, `crates/kojast-core/src/live.rs`, `problems.rs`. P3: `questions.rs`, `protocol.rs`, `main.rs`, the search of the blocks, the service. W45: `feed/windows.rs`. The crossings, each settled here:

1. W30b owns the function `Place::look` in both feed files and nothing else there; W30c and W45 leave it alone.
2. W30a owns one test in `engine.rs`, `an_entry_that_has_no_place_in_the_index_ends_the_engine`, and nothing else there.
3. `crates/kojast-core/src/problems.rs` has one owner at a time: W30b, then W30d. W30a and W30c call it and do not change it. Its form was being changed at the close of phase three (the first change after a publish copied the whole list); the opening names the commit that settled it.
4. In `live.rs`, W30b owns what is about the root (`ask_for_root`, `root_is_left_alone`, `root_is_open`); everything else is W30d's, which starts after W30b has landed.
5. T3's new fault goes at one place in the code that keeps an entry; if a product task holds that file, T3 waits.
6. In `protocol.rs`, V1 owns `Hello`, `hello` and the constant `PROTOCOL`; the rest is W26d1's, which rebases over V1.

### V1. Versions

- **Why:** the owner, 2026-12-30: "we need to have versioning too as we go from next version onwards". The state is in section 4.
- **Read:** the four manifests and `desktop/Cargo.toml`; `crates/kojast/src/main.rs` (`parse`, `usage`); `protocol.rs` (`Hello`, `PROTOCOL`), `ask.rs` (where the two numbers are compared); `store.rs` (`FORMAT`); `CHANGELOG.md`; decisions K51, K98 and K103 on tags.
- **The scheme: proposed, the owner approves by merging.** The task writes it into `docs/versions.md`, one page, with that sentence at its top:
  1. **One version for the repository,** in `[workspace.package]` of the root manifest; `kojast`, `kojast-core` and `xtask` take it with `version.workspace = true`. `desktop/` is a workspace of its own and carries the same number; a text rule in `xtask` is red when the two differ.
  2. **What phase three delivered is 0.1.0,** named after the fact: the changelog's section "Unreleased: phase three" becomes `## 0.1.0, <the date of its merge>`, and the tag goes on that merge commit. At 0.1.0 the program prints no version; the page says so. The sections of phases one and two stay as they are, as history before versions.
  3. **A phase branch carries the next version with `-dev`:** now `0.2.0-dev`. `kojast --version` prints `kojast 0.2.0-dev (protocol 1)`, so a build from a branch never claims to be a release. The last pull request before the owner merges a phase removes `-dev` and dates the changelog's heading; the opening of the next phase sets the next `-dev`.
  4. **What raises which part, while the first number is 0:** the second number with every phase merged into `main`; the third with a repair merged into `main` between phases. 1.0.0 is the owner's word, when there is an installer and a protocol he promises to keep.
  5. **The protocol's number is a number of its own** and rises by one when an engine or a client of the older number would refuse or misread a line: a new field in a request (requests refuse unknown fields [code]), a field taken away or changed in meaning. It rises at most once between two releases. A field added to what the engine sends, which an older client passes over, does not raise it; the worker checks this for the first line against the code before relying on it. The saved file's `FORMAT` follows the same rule. Each version's section in the changelog names both numbers.
  6. **The first line an engine sends names its version,** beside the protocol's number; `status` and the message of a mismatch name both sides. **The desktop window** shows its own version and, once connected, the engine's version and protocol, and refuses an engine of another protocol with both numbers named. The window's part is written in the page and is not built in this task.
  7. **A release is made by the owner,** when he has merged into `main`; the run makes no tag. The page holds the exact commands, for 0.1.0 with the merge commit written in:
     `git switch main; git pull --ff-only`
     `git tag -a v0.2.0 -m "Kojast 0.2.0"; git push origin v0.2.0`
     `cargo xtask release-notes 0.2.0 > target/notes.md; gh release create v0.2.0 --verify-tag --title "Kojast 0.2.0" --notes-file target/notes.md`
     Release tags `v*` change decision 12 ("no more tags are made") for releases only; the page says that this is his to decide.
- **Do:** the manifests; `--version` in `main.rs`; the version in the first line; `cargo xtask release-notes <version>`, which prints that version's section of the changelog; the rule on the two manifests; the changelog's headings (the one exception to R4: headings only); `docs/versions.md`; a line in `README.md`.
- **Owns:** the `version` lines of the five manifests; `parse` and `usage` in `main.rs`; crossing 6; `xtask/src/release.rs` (new) and one arm in `xtask/src/main.rs`; one test in `xtask/tests/packages.rs`; `docs/versions.md`.
- **Red first:** `kojast --version` is an error today; the rule is red while the manifests each hold a number of their own; `release-notes 0.1.0` on a changelog without that heading.
- **Done when:** the gate on both systems; the page is one page. **Expected:** 200 lines. **Second reader: yes:** find a way in which two builds of different code print the same version and protocol; find a field whose addition the rule in point 5 judges wrongly.

### W30a. A name the system cannot hold is a failed name, not the end
- **Closes:** #37 (X25, X51, K112, K74).
- **Read:** X25, X51; `crates/kojast-core/src/blocks/path.rs` (`name_bytes`), `blocks/listing.rs`, `index.rs` (`Misfit`); `crates/kojast/src/lister.rs`, `walk.rs`; the tests `a_name_like_a_drive_is_put_but_not_listed` and `an_entry_that_has_no_place_in_the_index_ends_the_engine`.
- **Do:** a name that a listing gives and that cannot be one name on this system (on Windows a colon or a backslash, as a disk written by another system can hold; a separator of the system) goes into `failed_entries` with a reason that says so, before anything is joined to a path or listed. The folder's other names are indexed, the answer is `partial`, nothing ends. The same in `kojast index`. The test in `engine.rs` demands today that `nowhere/x` ends the engine: it is rewritten with the rule, and its second case, a name longer than a block (K88), stays an end. Whether Windows itself lists such a name needs such a disk: it goes under "relied on, not tested" with what could go wrong.
- **Owns:** `lister.rs`, `walk.rs`, `blocks/listing.rs`, the making of `Misfit` in `index.rs`, the one test in `engine.rs`. **Not:** `live.rs`, the feeds.
- **Red first:** a made-up listing with `a:b` and `a\b` ends the engine; then it names both and keeps the rest. The same for `kojast index`.
- **Done when:** the gate; 20 shadow seeds on each system without a difference; `kojast index` no slower in the quick look. **Expected:** 200 lines.
- **Second reader: yes. Try to break:** reach an entry without its folder (`Misfit`) by another odd name: a dot or space at the end, `..`, a NUL, a name of separators only, a reserved name, a name with a stream (`file:stream`).
- **If inside its size:** `kojast index` calls every listing error but "gone" a refusal (`carried.md`, list (c) 14).

### W30b. The root and the reading thread: an error that passes ends nothing, a dead thread is noticed
- **Closes:** #45 (X34), #57, #42 (X37).
- **Read:** X34, X37, X39, K95, K67, K143; `snapshot.rs` (`look_at_root`, which ends everything on any error), `engine.rs` (`check_root`, `news_of_root`, `ask_for_root`), `Place::look` in `feed/linux.rs` and `feed/windows.rs`, `live.rs` (`ask_for_root`), `watch.rs` (the feed thread), `threads.rs`.
- **Part one, the root.** The engine ends only when the root is gone or is another folder. Any other error of the look is a state of its own, "the look failed": the root is named in `unwatched_folders` with the system's reason and stays named while it is tried, the answer is `partial`, and **only the look is tried again**, after a second. Today a root named as unwatched makes `ask_for_root` read the whole tree again in depth, so one passing error would cost a whole scan (18 s on the whole drive). When the look succeeds and the root is the same folder, the name is taken back and nothing is listed.
- **Part two, the thread.** A panic of the thread that reads the feed is caught and ends the engine with an error that says so, as for a lister.
- **Owns:** see "Who owns which file".
- **Red first:** a look that fails once with an error that passes ends the engine; **a test that counts listings: one passing error, no listing;** a feed thread made to panic leaves answers `complete` and `live`.
- **Done when:** the gate; the new tests 20 times in a row on each system. **Expected:** 300 lines. If R19 stops it after part one, part two is `W30b-2` and is next for that seat.
- **Second reader: yes. Try to break:** the two locks of W26c (K65, K66): an answer that says `complete` between the failed look and the naming of the root; a root that fails, heals and is gone, in that order; a root that is another folder when the look succeeds again; a lister that panics and closes the connection without a reason.
- **If inside its size:** for programs that use the library, the reading thread ends when `watch` returns (#66).

### W26d1. A huge answer is refused early, by counting, and few are made at once
- **Closes:** #51 (S5, P19); most of X69; X72; the code the desktop window lacks.
- **Read:** K82, K141, K37; X69, X71, X72; `crates/kojast/src/questions.rs`, `protocol.rs` (`to_line`), `crates/kojast-core/src/blocks/search.rs`; the design note `reports/Design note, the blocks in the product.md`, section 2, "Bound of an answer"; `docs/versions.md`, point 5.
- **Do:** the half of K82 that fits one task. (1) An answer that outgrows 256 KB is counted before it is made; over the client's bound (32 MB over the pipe) an error line comes at once, with a code of its own, so that no program reads words to know it. Today every row is gathered first. (2) Each row's path is built once, not from the start of its block each time. (3) A bound on how many answers over 256 KB are made at one time; a further one waits its turn, and after the search's patience gets an error line with a code. Eight clients that each asked for every row held 1,261 MB where one held 300 and rest is 90, and all eight were then refused. **The signature of `Questions::answer` stays**, so no test in `engine.rs` and nothing in `serve.rs` changes. Whether the code raises the protocol's number is judged by V1's rule and said in the notes.
- **Owns:** `questions.rs`, `protocol.rs` but for crossing 6, `blocks/search.rs`. **Not:** `engine.rs`, `serve.rs`, `pool.rs`.
- **Red first:** a question whose answer is over the bound makes all its rows before it is refused (count them); eight such questions at once hold more than twice what one holds, on a made-up tree of 200,000 files.
- **Done when:** the gate; on that tree all rows of `e` take no longer than before the switch (355 ms by size, 245 by path) [the reader's figures]; eight at once hold at most twice what one holds. **Expected:** 300 lines.
- **Second reader: yes, by running. Try to break:** an answer of exactly the bound; one row longer than 256 KB; a client that leaves while it waits its turn (is the turn given back?); a row that differs from the same row asked with a limit.
- **Left to W26d2:** rows written as they are made, the must for the peak, and X71.

### W30c. Folders on another file system say so
- **Closes:** #65; the Linux half of #35, which stays open with a comment until Windows is done (P8, C21, X63).
- **Read:** `tracker/phase-3/plan.md`, W30; `docs/platform-facts.md`, "Linux and inotify"; `feed/linux.rs`; `lister.rs`.
- **Do:** fact tests first. (1) When a folder is listed and lies on another file system than its parent, its kind is asked for; a kind that brings no events for changes made elsewhere (network and similar kinds: the list is in the code, with its source) is listed and named in `unwatched_folders` with the reason "on another file system (kind)", so the answer is `partial` and says why. (2) When watches run out, the reason shown is "the system's limit of watches is reached (`fs.inotify.max_user_watches`)", not "No space left on device".
- **The real test** (O6), in `crates/kojast/tests/mount_facts.rs`, ignored but in the hosted run `mounts`, which runs it with `sudo`: a `tmpfs` and a bind mount below a watched folder report what the code expects (device number, kind); and, if the hosted machine can export a folder over NFS to itself, a change made on the server's side brings no event to a watch on the mounted side. If it cannot, that last fact goes under "relied on, not tested" with what was tried. Never on the owner's machine.
- **Owns:** `feed/linux.rs` but for `Place::look`; the Linux part of `lister.rs`; `tests/inotify_facts.rs`, `tests/mount_facts.rs`. **Not:** `live.rs`, `problems.rs`: the reason goes through what an unwatched folder already takes.
- **Red first:** a made-up listing in which a folder is of a network kind is not named; a folder over the limit of watches is named with "No space left on device".
- **Done when:** the gate on Linux; churn 20 seeds on Linux; the fact tests 20 times in a row; the run `mounts` has ended once, its id in the notes. **Expected:** 200 lines.
- **Second reader: yes. Try to break:** a bind mount of the same device, which has the same device number; a network folder that is the root itself; a folder that changes its file system between two listings.
- **Not in it:** a mount made after the watch began (#34). That is W30m.

### W45. The Windows feed: the hand-set short name, the second form of a loss, odd names in events
- **Closes:** #36 (X29, K104), #46, the event side of #37.
- **Read:** X29, X38; `crates/kojast/src/feed/windows.rs` (`event`, `may_be_short`, `next_events`); the tests `a_change_through_a_short_name_set_by_hand_is_missed` (`tests/watch.rs`, ignored, asserts the wrong answer) and `a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set`.
- **Do:** (1) the small repair the owner chose (K104): a short name set by hand while the engine runs is followed; one set before the engine started stays a known limit, written under "Known". The ignored test is turned round and no longer ignored. (2) Lost changes that the system reports by the error `ERROR_NOTIFY_ENUM_DIR` are a loss, as an empty read is, and not the end of the engine. (3) After W30a has landed: an event that names `a:b` does not replace the path it is joined to; it becomes a failed name.
- **Owns:** `feed/windows.rs` but for `Place::look`; `tests/watch.rs`, `tests/windows_facts.rs`. **Not:** `feed/windows_calls.rs`.
- **Red first:** the turned test; a feed that is given the error code; an event with `a:b`.
- **Done when:** the gate on both systems; the integration tests of `kojast` 20 times in a row on Windows. **Expected:** 150 lines.
- **Second reader: yes, by running on Windows. Try to break:** set, change and take away a short name in every order while files are written through both names; find an order that ends `complete` and `live` with a wrong size or a missing entry.

### W30d. The live rules: what a touch asks again, and a scan that ends
- **Closes:** #49 (X36), #50 (X39; `tracker/phase-3/w35.md`, "What is left").
- **Read:** `live.rs`, all of it; `tracker/phase-3/w35.md` and `w35-note.md`; K95, K96.
- **Do,** each test first, on the rules, without a disk: (1) a touch on a folder asks again only for what was refused or given up below it, not for every folder without a watch. (2) A name that goes on failing during the first scan does not keep the state at `scanning`: the scan ends, the name is in `failed_entries`, the answer is `partial`.
- **Owns:** `live.rs` but for the root's functions; `problems.rs` after W30b. **Not:** anything in `crates/kojast`.
- **Done when:** the gate, with the faulted rules still each found; churn 20 seeds on each system. **Expected:** 200 lines.
- **Second reader: yes. Try to break:** a sequence that ends `complete` and `live` with a wrong index: asked, as in phase three, for the sequence itself.
- **If inside its size:** a name that failed stays named after it can be read again (#58).

### W40s. A small soak, on the hosted machines
- **Why:** the owner starts daily use on his whole drive. In the prototype the index alone grew from 57.0 to 82.6 bytes an entry after two million changes, and packing gave back only a part (X15); the product was never run that long. And shadow mode does not compare three things (X73): the rows that are actually sent, the snapshot itself, and the search on one thread that is taken while the engine is behind.
- **Do:** `cargo xtask soak`: a tree of 200,000 entries made from a seed; the product's engine started over its own input and output, as churn starts it; two million scattered changes (fewer, said plainly, if a hosted hour does not hold them); a client that asks all the time, also while the engine is behind; every 100,000 changes the engine is let come to rest, **the rows it sends are compared with a naive search over the tree the soak itself made**, and the engine's private memory is read by its process id. `xtask` shares no code with the product, so the comparison is independent. Started by hand as the hosted run `soak` on both systems, an hour each, so it costs this machine nothing.
- **Owns:** `xtask/src/soak.rs` (new), one arm in `xtask/src/main.rs`, the lines of the run `soak` in `ci.yml`.
- **Red first:** with the gate's faulted build of the engine (it ignores every fiftieth event) the soak is red within 100,000 changes.
- **Done when:** one hosted run on each system has ended; the notes hold the curve of bytes an entry at the start, after one and after two million changes, beside the target `memory_after_2m_changes`; reported, decides no gate. **Expected:** 300 lines in `xtask`.
- **Second reader: yes, by running. Try to break:** put a fault by hand into each of the three places of X73 in turn and see whether the soak goes red. What it misses becomes a finding, and the first line of the full soak's task.

### After mark 2

Each keeps the rules above: a test red first, the gate, a second reader where the rule on readers asks for one, a notes file.

| Task | Owns | What it is |
|---|---|---|
| W30m the table of mounts is watched (#34) | `feed/linux.rs` after W30c; `tests/mount_facts.rs` | A mount made after the watch began brings no event. The feed thread also waits on `/proc/self/mountinfo`; when it changes, a folder below the root that became or stopped being a mount point is listed again and marked as in W30c. The logic is tested against a made-up table; that a mount brings no event and that the table wakes a waiter is tested for real in the hosted run `mounts`. Reader: a mount, an unmount and a second mount between two looks; a mount on the root; a table that changes during the first scan |
| W42a Windows: the pipe and what a client accepts | `serve/windows.rs`, both `windows_calls.rs`, `ask.rs`, the refusal in `serve.rs` | Phase three's W42, points 1, 3, 4 and 6 (`tracker/phase-3/plan.md`; `reports/Security review 2026-12-30.md`, findings 6, 8, 9, 11). The public issues 52 and 53 carry neutral text on purpose. Reader: each `SAFETY` claim against the contract of its call |
| W26d2 rows written as they are made | `questions.rs`, `protocol.rs`, `talk` in `serve.rs`, `console.rs`, the tests in `engine.rs` that call `answer` | Rows go out through one buffer of 256 KB. A client has 10 seconds for a whole answer today; the task keeps a deadline for the whole answer, or sets a least rate, so that a reader that takes a byte a second cannot hold a place and a snapshot without end. Reader, by running: exactly that reader; a client that leaves in the middle |
| W42b Linux: the folder where engines are found | `serve/linux.rs`, `serve/tests.rs` | The runtime folder is opened once and what is in it is opened relative to it, following no link. Reader: a link swapped between the check and the use |
| W27b what the engine holds for each folder | `live.rs` after W30d; a count in `timing.rs` | Measure first what `open`, the side tables and the allocator hold. Then `open` as compact state, as the design note has it. Reader, by running: the old and the new `Live` under the same random sequences, as for X44, which was this structure and cost 12% of a scan |
| W28a catching up after a burst | `engine.rs` after W30b | Measure first: batches, events in each, looks at the disk, the time in looks (`w26c.md` says "60,000 batches of one event each", with no record). Then one look for each path that several waiting events name, since an event is a hint to look. Reader, by running: events joined in the wrong order across a loss. Near it: #161, a busy whole drive that loses events again and again |
| W42c messages that print what they are given | `parse` in `main.rs` after V1, `answer.rs` (`shown`), error lines in `protocol.rs` | X6, S10 |
| W39 a typed client | `ask.rs`, the types in `protocol.rs` | `Client::connect`, `Client::search`; the desktop window reads the lines by hand |
| W47 eight clients at once | `pool.rs`; the choosing of threads in `questions.rs` | Measure first: the slowest 1% with 1, 2, 4 and 8 askers against the helpers each may take. Then the smallest repair the figures point to; over 120 lines it is a finding with figures and no code |
| W30f Windows: a volume or network path in a folder | the Windows part of `lister.rs`; one call in `feed/windows_calls.rs` | Marked as in W30c, if a fact test shows that it brings no event |
| W27c Linux: one table of folders | `feed/linux.rs` after W30m | P2: each folder's path is held three times |
| W26e; W28b | `index.rs`, `index/map.rs`; `lister.rs` | As in `tracker/phase-3/plan.md`, W26d and W28. W28b: see #161 too |

## 9. The experiments

In `spikes/everything15` (E0), `spikes/query` (E1, E2, E3, E6) and `spikes/saved` (E4, E5). One worker at a time in seat E. An experiment is a small program that reads the two indexes the opening saved (they hold names of the disk and stay outside the repository) and a made-up tree, and prints figures. **Its results are JSON files of its own under `spikes/<name>/results`,** with figures and the fixed questions only, no name or path from the disk: `begin` and `record` of `bench/common.py` refuse unless `measure.ps1` started them. It may call `bench/windows/everything_ipc.py`.

**When they measure.** In a measuring window, after the three sessions, or in a slot of their own of 15 to 20 minutes through `tools/window.ps1` when two experiments are ready and no mark is near. Each question: 20 samples in the experiment's own process on the index of `C:\Code` and of the whole drive; the like question asked of the running Everything 1.4, over all it holds, 20 samples. **Beside every time stand the entries that were searched and the time for each million entries,** because Everything holds 1.21 million entries here and Kojast 2.79 million, and a ratio alone would mislead.

**A folder both hold in full.** For the one comparison that judges, E1 picks the largest folder for which Everything's count and Kojast's agree within 1%. If none has 100,000 entries, the comparison is said to be missing and no verdict rests on it.

**Before a time counts, the answer must be right:** each experiment has a naive matcher over full paths, and its fast way must give the same rows on the made-up tree and on both real trees. One difference, and its figures are not reported.

### E0. Everything 1.5, portable, without its service (O7)

- **Do, in this order:** (1) Download the portable build of Everything 1.5 from voidtools.com into a folder outside the repository. (2) **Before it is started:** `Get-AuthenticodeSignature` says `Valid` and the signer is voidtools; if not, the task stops. (3) Read voidtools' own guide on running 1.5 beside 1.4 (the forum's upgrade guide) and start it **under an instance name of its own**: the two share the unnamed instance otherwise [claimed], and the installed 1.4 and its service must stay untouched. No service is installed, and no administrator rights: **if a prompt for rights appears, the task stops and says so.** Without them it must list folders, as Kojast does. (4) Measure, in a slot with both build places: the time from nothing until it can be searched, for `C:\Code` and for the whole drive; its private memory at rest; the fixed questions of the bench, asked the same way of 1.4, 1.5 and Kojast (through `es.exe` with the instance's name, or the library, whichever reaches both). (5) What it cannot do without the service: make, rename and delete a file below the indexed folder and see whether and when an answer changes. (6) End it by its process id; check that nothing of it is left running and that 1.4 still answers.
- **If it cannot be made to index the drive without rights, that is the finding.**
- **Result:** a table reference (1.4 with its service) / 1.5 without / Kojast, in `spikes/everything15/README.md`, with every figure marked; no file of Everything goes into the repository. The plain-words lines for the owner go into the first report.

### Gate S

"No slower than Everything" is no target and stops nothing (K108); it can only help a verdict. Each kind of question has a limit for its median on `C:\Code` and on the whole drive:

| Kind | Limit | Why |
|---|---|---|
| A filter or a scope on an ordinary search (below a folder, ending, kind, size, time) | 10 ms and 20 ms; 25 where all matches are ordered | The musts of an ordinary search (`bench/targets.toml`): a filter looks at what an entry already holds |
| A match on the whole path; "or", "not" | 20 ms and 40 ms | Twice an ordinary search: the same pass, with one more thing kept for each folder. Still under the 50 ms that a question may take during a burst |
| A wildcard | as an ordinary search | It is a search for its longest fixed part, then a check |

| Speed | Memory it adds | Verdict |
|---|---|---|
| Under its limit, **or** no slower than Everything on the folder both hold in full | at most 2 bytes an entry | **Build it** |
| The same | over 2, at most 8 | **Ask the owner:** the note says what it costs in MB on the whole drive |
| Over its limit and slower than Everything there, but under 3 times the limit | at most 8 | **Rethink:** the note says what would close the distance |
| Over 3 times its limit; or over 8 bytes an entry at any speed; or a right answer only by building a path for every entry | | **Drop it as designed** |

| # | The question it answers | What is tried |
|---|---|---|
| E1 | Is a search **below one folder, or several,** as cheap as the share of the index they hold? What do **an ending, a kind, a size, a time** cost on top of a search? What does an order by name or by time cost? | Everything below a folder is one stretch of the index [code: `Blocks::below`]; finding its end walks depths one by one today. Kind, size and time in seconds are in each entry [code: `blocks/block.rs`]; an ending is the end of a name. Tried: one folder, five folders, a folder given in another case on Windows; `ext:rs`, `ext:mp3;flac`; only folders; over 100 MB; changed today |
| E4 | Can an engine **start from a saved index in under a second** (K108) and be right soon after, with no service and no rights? | The blocks written as columns with a header and a checksum; read back and checked in full. Then catching up: one question for each folder's time of change in place of a listing; only folders whose time differs are listed. Counted: the size of the file; the time to write, to read, to check; the time to catch up, by comparing the indexes the opening saved with the disk some hours later; **and what this misses:** entries whose size or time changed while their folder's time did not |
| E2 | Can a word be matched against the **whole path**, and a word with a separator in it, without building paths? What do **"or", "not" and groups** cost against "and"? | An entry knows its name and its depth, not its folder's text [code]. Tried: one pass in path order that keeps, for each depth, whether the folder there matched, started for each share from the first path of its block; an expression in place of the flat list of words |
| E3 | What do **`*` and `?`** cost? | A wildcard as a search for its longest fixed part, then a check. Ten patterns on names and on paths. Regular expressions are not tried (O4, issue 70) |
| E5 | What could "**smaller**" mean (the owner's 300 MB)? | Counted from the saved indexes, no timing: the share of entries below folders that tools make; what storing each distinct name once would save; what names that are not ASCII cost |
| E6 | What does it cost that **`e` also finds `é`** (K105: "measured first")? | A folded copy against a table used while searching |

For E4 the reference is Everything's own start: 1.2 to 1.5 s from a file of 93 to 111 MB [measured, `docs/lessons.md`], and what E0 measured for 1.5. **Build it** when reading and checking the whole drive take at most 1.0 s and catching up at most a quarter of a first scan. **Rethink** when catching up takes half a scan or more: then a plain new scan behind an index that answers as `behind` is simpler. What it misses decides how an answer after such a start stays honest, which is the note's main point.

**Two design notes for the owner, before anything is built** (R16). Each three pages at most, in `reports/`, read by a cold reader who tries to make it false. **A note is written only from figures that are in hand; a part whose figures are not yet measured is marked "draft, not measured".**

- **N1, "What a question can say"** (from E1, E2; E3 and E6 when they ran): the form of the question in the protocol, so that a window and a typed search mean the same; which words of Everything's syntax Kojast takes and which not, each judged by the owner's test ("does it help find a file, or know that there is none?"); what `complete` means for a search below a folder; rows from a place onward, the orders, and the matched parts of a name, which the desktop window asked for (`carried.md`, table 4). The protocol's number must rise for a new field in a request (`docs/versions.md`), and the map and the model checks must learn every new form, since they compare answers: the note sizes both.
- **N2, "The saved index, and a start without a scan"** (from E4 and E0; E5 when it ran): the file and its format's number; what is checked before it is trusted; the states an answer has between the start and being caught up; what stays wrong until a slower pass and how it is said; serving a saved index, which the window asked for; what Everything 1.5 does here, as measured by E0.

**Not tried:** regular expressions (issue 70); other drives and file systems; file contents.

## 10. Stop rules and risks

**The run stops and waits for the owner when:**

- The protection of a new phase branch cannot be set (section 4).
- A check finds a wrong answer, a lost entry or a false `complete` on the head of the phase branch, and it is neither repaired test-first within ninety minutes nor undone by reverting the task that brought it. Until one of the two is done, no engine task merges.
- The landing script did something outside its limits (pushed another ref, deleted outside a checkout, merged with a red or skipped check). Landings go on by hand, and it is the first line for the owner.
- `tools/outgoing.ps1` found a private name in something that is already public. Nothing more is pushed until the owner has seen it; it is the first line for him.
- `tools/outgoing.ps1` ends with 2 (it has no list of names): nothing can be pushed.
- The drive has under 10 GB free after the build output of every merged task is removed: nothing more is built; experiments that only count, the notes and the fold go on.

A task, not the run, is `blocked` when it would need administrator rights (a prompt for rights counts), a second account, a push to `main`, or a new dependency in the product.

**It works around:**

| When | Then |
|---|---|
| W26c is not merged at the start | The opening, step 2 |
| The landing refuses; or a branch marked `done` is red or does not build | Back to its worker, or to a fresh one with the log; the next ready task lands meanwhile; the third time the task is `blocked` |
| A hosted check has not ended after 45 minutes, or `gh` failed three times a minute apart | Start it once more; then the next row |
| The hosted machines are unreachable for thirty minutes | Gates here only, one build at a time; a red commit is run here; a landing whose rebase brought code runs the full gate here on both systems in place of the hosted one, and its notes say so |
| Docker does not start, its disk fails, or it gives no answer for five minutes | Linux is judged on the hosted machines (as on 2026-12-30, X43). The run repairs nothing in Docker; the Linux session of a window is not taken and is owed, first in the owner's list |
| Two workers need one file | The earlier task in the list keeps it; the other stops at green and waits |
| A worker's process was ended by another | Its run counts as not run and is repeated; the finding names who ended what |
| A wait for a build place ends in its error | The orchestrator looks at who holds the places, by the file of waits; nothing is ended by name |
| A session begins or ends busy | As `TRACKER.md` has it. A record that is disturbed is taken once more at that mark; otherwise it stands with its mark and decides nothing |
| A gate is red and then green | Both runs are named in the notes; it is run a third time; a test that is red now and then is repaired before anything else merges (`TRACKER.md`). **The exception, until T3 has landed:** the step "churn, faulted" (X55) and the tests named in X45, X65 and X74 are run once more, both runs are named, and the task lands if the second is green |
| A task is red three times for one reason, or R19 stops it | `blocked`; or what is green lands and the rest is `<id>-2` |
| A must is missed and nothing above applies | `merged, must missed`, with the figure and the cause, first in the owner's list |
| The orchestrator's memory of the run is cut short, or the session ends | Section 6, "Taking the run up again" |

**The three things most likely to go wrong:**

1. **A task grows to twice its size or its time.** Four of the last five engine tasks did. *What the plan does:* expected sizes are doubled already; R19 stops a worker by lines or by the clock, lands what is green, and names the rest; each of the first fourteen closes its issues without the one after it.
2. **Checking and landing fall behind writing.** Three product seats want two build places; each task wants a full gate on two systems, a reader, a quick look, and a hosted full gate before it merges; and landings queue. *What the plan does:* the lock makes the queue visible and logs each wait; one landing at a time, so no hosted run is made worthless by another; the mended step saves the repeats; T4 brings the hosted full gate from 27 minutes to about 12; a seat whose task waits to land has a rule for what it does. With no fixed end, a queue costs time and no promise.
3. **A figure that cannot be trusted:** a task of the system takes a processor during a session (two of three records were disturbed on 2026-12-30), or the tree of `C:\Code` changes because checkouts are cleaned. *What the plan does:* a window holds both build places with OneDrive stopped and workers told to run nothing; before and now are measured in turn inside one session, so the ratio holds when the absolute figure wobbles; a disturbed record keeps its mark, decides nothing and is taken again once.

## 11. What is left out, by name

Where each idea, issue and listed point goes is in `carried.md`. Left out of this run altogether:

| Left out | Where it is recorded |
|---|---|
| Any search feature in the product (W29) | R16; N1 |
| Regular expressions, also as an experiment | O4; GitHub issue 70 |
| The saved index in the product (W31) | N2; `README.md`, "What it cannot do yet" |
| Folders that were given up or cannot be followed, looked at again on a timer (issue 48, C21) | R15; the issue; for the owner |
| Issues 40, 41 and 44 | `carried.md`, table 2; the issues |
| The full soak with ten million entries (the rest of W40); the VPS as a place for it | #166; `tracker/phase-3/plan.md`, W40; W40s's notes; section 2, "Only the owner" |
| A release, a tag, an installer | Section 2, "Only the owner"; `docs/versions.md` |
| Waiting until caught up (C6); a move as one event; each distinct name stored once; `.gitignore`; "this project" as a scope; folder totals; `CONTRIBUTING.md` | `tracker/phase-3/plan.md`, "Next phase" |
| `é` in the product (K105) | E6 measures; N1 |
| macOS; other drives and file systems; a real second user | `README.md`; `IDEAS.md`; `TRACKER.md`, "For the owner" |
| The desktop window itself, also showing the engine's version; several roots in one engine | `carried.md`, table 4; `docs/versions.md`; `IDEAS.md` |
| A test runner, a build cache, seeds side by side, shorter sessions | R9 |
| The pass to put the repository in order between phases | `IDEAS.md` |
| The agent trial; an MCP server; remote trees; actions on files | `IDEAS.md` |
