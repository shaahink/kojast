# Kojast tracker, phase two (archive)

**Closed on 2026-12-29 and kept as the record of phase two.** The current list is `TRACKER.md`. The sections "Owner's requirements to carry forward", "Gates" and "For the owner" were carried on in `tracker/phase-3.md`; where the two differ, that file is right. Where another file says "`TRACKER.md` under W10" to "W20", it means this file.

The working list for the current phase. A session starts here, takes the first task that is `todo` and not blocked, and updates this file before it stops.

**Phase: two. Make the skeleton honest and usable, then test the compact index.** Source: `reports/Engine comparison 2026-12-29/` (`3 Response.md`, part C, is the list of proposals).

**Goal of the phase:** answers that never say more than the index knows; a search that is bounded and fast enough for daily use; one command that asks the running engine; and a measured go or stop for the compact index.

Week one is closed. Its tasks, evidence and notes are in `tracker/week-1.md`; each task's step-by-step history is under the tags `history/week-1/wN`.

## Read before starting

1. `CLAUDE.md`
2. `docs/architecture.md` section 0 (scope and open faults)
3. `reports/Engine comparison 2026-12-29/3 Response.md`
4. The task's own "Read" line. Do not read the rest of `docs/` or `reports/` unless a task says so.

## Rules for every task

Carried from week one:

- **Test first, seen red.** The acceptance check is written and shown failing before the code that makes it pass. Both outputs go under the task's Evidence, trimmed.
- **No silent loss.** Every I/O error is counted and reported. No `.ok()`, `unwrap_or_default()` or `let _ =` on an I/O result.
- **No elevation.** If a task needs admin, stop and mark it `blocked: owner`.
- **Stay inside the fixture root.** Tests create and change files only under a temporary folder they made.
- **Do not grow code from `spikes/`.** Do not open the source of GPL tools (anything, FSearch, Kerything).
- **Dependencies allowed without asking:** `serde`, `serde_json`, `rustix`, `windows-sys`. Anything else is `blocked: owner`. Code under `spikes/` is exempt.
- **A platform behaviour the code relies on gets a fact test.** Code cites it by name in backticks; `xtask/tests/citations.rs` fails if there is no such test.
- **Do not edit `docs/`** except to add measured results to `docs/knowledge.md`. A design change is proposed under Notes.
- **Stop and ask** when a fact test contradicts the design, a check is red three times for the same reason, or a task has taken twice the effort expected.

New in phase two:

- **No test may depend on timing.** A test that needs "during the scan" or "before the event" makes that state certain (a held scan, a stopped program, a marker) and says how. Two week-one tests were red for this reason alone.
- **The detectors must still detect.** After any change to `watch`, `live`, the feeds or the compare: `cargo xtask compare ROOT --with-deliberate-fault` exits 1, and the faulted churn is red for at least 5 of seeds 1 to 10 (`cargo xtask check` does both).
- **`unsafe` stays in `feed/windows_calls.rs`** or one new file like it, each block with its `SAFETY` comment, and is listed for the owner.
- **Nothing from the owner's disk goes into a tracked file.** Raw files hold counts and timings only: no file name, no path below the root. Anything with names goes to `private/` or `eval/results/local/`. Before every push the orchestrator searches the outgoing diff for paths under `C:\Users` and for the owner's names.
- **One answer shape.** W11, W12 and W19 change what an answer looks like (W19 adds two fields), and W16 bounds the lists of refused, failed and unwatched folders, which W15 found to make answers of up to 21.5 MB. They change `xtask` and the bench scripts in the same commit; no other task changes the shape.
- **A figure counts only when measured by the orchestrator** on mains with no worker running: release build, the script's own run counts, median of 10. Never straight after a gate or a build: first the Linux machine of Docker is told to let go of its file cache (`wsl -d docker-desktop sh -c "sync; echo 3 > /proc/sys/vm/drop_caches; echo 1 > /proc/sys/vm/compact_memory"`; after a gate it holds about 4 GB of this machine's 16), then two runs of `kojast index` on the same root with `--index-file` under `target/` bring the folder back into the file cache, then two minutes of rest. The script is run in the foreground: a measurement left in the background while the session waits was stopped by the system for want of memory. If the first scan is still more than 1.5 times the row before with no reason in the code, the run is repeated once and both files are kept. Between two runs of unchanged code this machine has given 259 to 323 ms for the same search, so a difference under a fifth is not a result. On battery the raw file's name ends in `-battery`, the figure is marked provisional, and it is repeated at the close (W20).

## Running on both systems

- **Windows:** natively, from the repository root.
- **Linux:** in Docker, image `ifs-bench:tools`. The repository is mounted read-only and the tests run as an ordinary user (uid 1000), because root can read every folder and the unreadable-folder tests then fail on purpose:
  `docker run --rm -v "C:/Code/kojast:/src:ro" -v ifs-build:/build -v /tmp/kojast ifs-bench:tools bash -c 'install -d -o 1000 -g 1000 /build/kojast-user /tmp/kojast && cd /src && exec setpriv --reuid 1000 --regid 1000 --clear-groups env HOME=/build/kojast-user CARGO_HOME=/build/kojast-user/cargo RUSTUP_HOME=/build/kojast-user/rustup CARGO_TARGET_DIR=/build/kojast-user/target TMPDIR=/tmp/kojast cargo test --locked -p kojast'`
  From Git Bash, prefix with `MSYS_NO_PATHCONV=1`. `-v /tmp/kojast` gives the fixtures an ext4 volume (`docs/matches.md`, decision 10).
- **The gate:** `pwsh tools/gate.ps1 [-System windows|linux|both] [-Quick]` runs `cargo xtask check` on Windows and in the container: format, lints, tests, compare, compare faulted, churn seeds 1 to 10 and churn faulted. About 4 minutes on Windows and 45 seconds in the container. For one system, from inside it: `cargo xtask check [--quick]`.
- **CI:** `.github/workflows/ci.yml` on every push: `cargo xtask check --quick` on hosted Linux and Windows, and a check on the Linux runner that the code compiles for macOS. The job on a real Mac (compile, walk a tree) runs weekly and by hand, not on a push: decided with the owner on 2026-12-29, since macOS is not in version one and its runners are often short.
- **Trap:** file-change events do not arrive reliably for folders mounted from Windows. Linux fixture trees must live inside the container, under `/tmp`.
- **Toolchain:** `rust-toolchain.toml` pins 1.101.0 on both systems.

## How the phase is driven

- **Branches.** `week-2` is cut from `week-1`, which is now in `main`. Each task is done on `task/wN`, cut from `week-2`, with as many commits as it needs, the red test first. The orchestrator squash-merges it into `week-2` as one commit and keeps the steps as the tag `history/week-2/wN`. Nobody but the owner touches `main`.
- **One worker per task, in series,** in the main checkout. The worker gets this file, the task, and nothing else by default.
- **The orchestrator checks every task itself** before merging: the gate on Windows and in the container, the red output really red for the stated reason, the diff read for the rules above, and the task's "Done when". A worker's report is not evidence.
- **Then the number.** After each merge that touches the engine, the orchestrator runs `bench/windows/kojast_vs_everything.py` on `C:\Code` and keeps the raw file as `bench/results/raw/engine-wN-windows-DATE.log`. One row per task goes into the table under "Figures by task".
- **Then the push.** `week-2` is pushed after each merge, after the search for private paths. CI must be green on Linux and Windows before the next merge is pushed. CI does not hold up the next worker, only the next push.
- **Owner gates do not stop the run.** Each gate below has a default that is built, marked as built on an unapproved choice, and can be turned by changing one named place.
- **When a task stops** (red three times, twice the effort, a contradiction): it is marked `blocked` with the reason, its branch is kept, and the run goes on with the next task that does not depend on it.

### For an orchestrator who takes over

Everything needed is in this file: the Status line of each task says where the run is, "Figures by task" has every official figure, and the top of "Notes and handoff" has what the last worker left. What is not obvious from those:

- **A worker's brief** names the branch to cut, what to read and in which order, what is known and measured, what is expected where the task leaves room, the tests wanted (red first, none that depends on timing), how to prove it, what to write under Evidence, when to stop, and what the report must hold. It says that the orchestrator checks everything and takes the official figure, that nothing is pushed, and that nothing from the owner's disk goes into a tracked file. Workers run on Opus.
- **Checking a task:** confirm the red commit fails for the stated reason; read the core of the change; run `pwsh tools/gate.ps1`; then measure by the rule under "Rules for every task"; add "Checked by the orchestrator" and the figures to the Evidence and a row to "Figures by task"; tag `history/week-2/wN`; squash-merge; search the outgoing diff for private paths; check that the last CI run was green on Linux and Windows; push the branch and the tag.
- **A second reader for anything that touches `live.rs`, the feeds or the lister.** In W14 the tests, sixty churn seeds on two systems and the worker's own argument were all green with two faults present. A reviewer who had not seen that argument, asked only to construct a sequence of changes, events and listings that leaves the index wrong, found both by reading. Give the reviewer the diff and the rules, not the conclusion, and tell it to run nothing while the machine is measuring.
- **Do not edit the main checkout while a worker runs.** For a small change to `week-2` meanwhile, use a temporary `git worktree`, and keep out of files the worker will change.
- **W16 and W17 may run side by side,** W17 in a worktree of its own, since it touches only `spikes/`. Its timings are then taken again by the orchestrator on a quiet machine.
- **The owner** follows from another device, wants the run to finish on its own and will repeat the tests himself. His ideas for later go into `IDEAS.md` in his own words.

Order and what depends on what:

| Order | Task | Needs |
|---|---|---|
| 1 | W18 the gate as one command | |
| 2 | W10 baseline on mains (done first) | mains power |
| 3 | W11 honest answers | W18 |
| 4 | W12 limit, total, space as "and" | W11 |
| 5 | W13 cheaper search | W12 |
| 6 | W19 ignore view, first slice | W13 |
| 7 | W14 faster first scan in `watch` | W18 |
| 8 | W15 harder measurements | W11, W14 |
| 9 | W16 one command asks the running engine | W12 |
| 10 | W17 compact live index, an experiment | W13 (as the model) |
| 11 | W20 close: figures on mains, cold review | all that are done |

## Tasks

Status is one of `todo`, `doing`, `done`, `blocked: <who or what>`.

### W18. The gate as one command
- **Status:** done, 2026-12-29.
- **Why:** eleven tasks are checked on two systems by a worker and again by the orchestrator. The week-one commands are long, were pasted by hand, and the Docker line is easy to get wrong.
- **Read:** "Running on both systems" above; `docs/engineering.md` section 2, which names `cargo xtask check` as the single gate; `tracker/week-1.md`, Evidence of W3 and W4, for the commands.
- **Do:** `cargo xtask check`, for the system it runs on. Steps, each printed with its exit code and time: format check, lints, tests with `--no-fail-fast`, compare, compare with the deliberate fault (must exit 1), churn seeds 1 to 10 (all exit 0), churn with the deliberate fault for seeds 1 to 10 (at least 5 red; it was 7 when the task was written, see the Evidence). `--quick` leaves out the two faulted steps and runs churn seed 1 only. It goes on after a red step, ends with one line per step, and exits non-zero if any step was red. Then `tools/gate.ps1` (PowerShell 7), a thin wrapper: `-System windows|linux|both`, default `both`, the Linux half being the Docker command above with `cargo xtask check` at its end. The Linux and Windows jobs of CI call `cargo xtask check --quick` in place of their five steps, so the local gate and CI cannot drift; the macOS job is left as it is. No new dependency. Of the other rows in the table of `docs/engineering.md` section 2, none is added here.
- **Done when:** the gate is green on `week-2` on both systems and in CI; with one test made to fail by hand it is red and names the step; a faulted step that wrongly passes (tried by making the fault do nothing) turns the gate red. Outputs pasted, trimmed.
- **Evidence:** 2026-12-29. The gate is `xtask/src/check.rs`; `tools/gate.ps1` starts it on both systems.
  - **Red first** (commit "tests for the gate's verdict, red", with stubs that say yes to everything): `cargo test --locked -p xtask --bin xtask check::`

    ```
    a_clean_step_passes_only_if_every_run_exits_0 ... FAILED               Some(1)
    a_faulted_compare_passes_only_if_it_exits_1 ... FAILED                 Some(0)
    a_faulted_churn_passes_if_at_least_7_of_10_seeds_exit_1 ... FAILED     0 red: left: true, right: false
    a_faulted_churn_that_could_not_judge_one_seed_is_red ... FAILED        Some(2)
    a_step_that_ran_nothing_is_red ... FAILED                              Clean
    one_red_step_makes_the_gate_red ... FAILED                             [false, true, true]
    the_full_gate_has_seven_steps_and_the_quick_one_five ... FAILED        left: []
    test result: FAILED. 0 passed; 7 failed
    ```

  - **Green, both systems:** `pwsh tools/gate.ps1`, exit 0. 138 tests on Windows, 119 on Linux.

    ```
    full gate on windows:
      format            passed     0.3 s  exit 0
      lints             passed     1.0 s  exit 0
      tests             passed    35.0 s  exit 0
      compare           passed     3.0 s  exit 0
      compare, faulted  passed     3.5 s  exit 1  (wanted: exit 1, 1 or more times)
      churn             passed    87.9 s  exit 0 0 0 0 0 0 0 0 0 0
      churn, faulted    passed    97.3 s  exit 1 1 1 0 1 1 1 0 1 1  (wanted: exit 1, 7 or more times)
    the gate is GREEN
    full gate on linux:
      format            passed     0.6 s  exit 0
      lints             passed     1.0 s  exit 0
      tests             passed    14.4 s  exit 0
      compare           passed     0.2 s  exit 0
      compare, faulted  passed     0.9 s  exit 1  (wanted: exit 1, 1 or more times)
      churn             passed    11.0 s  exit 0 0 0 0 0 0 0 0 0 0
      churn, faulted    passed    11.8 s  exit 1 1 1 1 0 1 1 1 1 1  (wanted: exit 1, 7 or more times)
    the gate is GREEN
    gate on windows: exit code 0
    gate on linux: exit code 0
    ```

  - **A test made to fail by hand** (`red >= 7` turned into `red >= 8` in a test of `check.rs`; not committed): `pwsh tools/gate.ps1 -Quick`, exit 1. The container said the same, tests 9.7 s.

    ```
    quick gate on windows:
      format            passed     0.3 s  exit 0
      lints             passed     0.7 s  exit 0
      tests             FAILED    31.5 s  exit 101
      compare           passed     2.7 s  exit 0
      churn             passed     9.6 s  exit 0
    the gate is RED
    ```

  - **Faults that do nothing** (`count % 100 != 0` turned into `count > 0` in `walk.rs`, `events % 50 == 0` into `events == 0` in `watch.rs`; not committed): `pwsh tools/gate.ps1`, exit 1. The other five steps passed on both systems. The wording in brackets was made clearer after this run.

    ```
    full gate on windows:
      compare, faulted  FAILED     3.3 s  exit 0  (wanted: 1 or more of 1)
      churn, faulted    FAILED   101.9 s  exit 0 0 0 0 0 0 0 0 0 0  (wanted: 7 or more of 1)
    the gate is RED
    full gate on linux:
      compare, faulted  FAILED     0.8 s  exit 0  (wanted: 1 or more of 1)
      churn, faulted    FAILED    11.9 s  exit 0 0 0 0 0 0 0 0 0 0  (wanted: 7 or more of 1)
    the gate is RED
    ```

  - **CI on the merged commit `ed1546b`:** green on all three systems at once, https://github.com/shaahink/kojast/actions/runs/52536367773: Linux 34 s, Windows 74 s, macOS 28 s. The second build of the tests in a folder of their own did not make the jobs slower than in week one.
  - **Checked by the orchestrator, and one change:** the tests were run at the red commit and failed, all seven. The faulted churn now has to be red for 5 of 10 seeds, not 7. Which events the fault ignores depends on how the scan and the changes fall together: on Windows 33 of 40 faulted runs were red (7 and 9 of 10 in week one, 9 and 8 here), so asking for 7 would fail about one honest gate in fourteen. A churn that has stopped seeing the fault is red for none, as the run above shows. The full gate on that commit, both systems, exit 0: faulted churn red for 8 of 10 on Windows and 9 of 10 on Linux; 230 s and 35 s.
  - **A running `xtask.exe` cannot be replaced.** Tried: with `xtask` changed while its old program ran, `cargo test -p kojast -p xtask --no-run` said `failed to remove file ...\xtask.exe`, `Access is denied. (os error 5)`. So the tests step builds in a target folder of its own, `gate-tests` beside the running program, on both systems; the price is a second build of two small crates. Lints build no program and use the usual folder. Compare and churn are run as child processes of the current program, so that each has a real exit code and a crash in one cannot end the gate.

### W10. Baseline on mains
- **Status:** done, 2026-12-29.
- **Read:** `reports/Engine comparison 2026-12-29/1 Brief.md` sections 2 and 3.
- **Do:** by the orchestrator, no worker. Build release, run the corrected script on `C:\Code` with the laptop plugged in and nothing else running. Add the figures to `docs/knowledge.md` section 2, marked measured, with the raw file named. This is the first row of "Figures by task".
- **Done when:** the raw file says mains, and the counts agree as in the brief: ten of twelve searches equal after exclusions, `package json` differing, the empty search differing only by hard-link names.
- **If still on battery when its turn comes:** run it as `-battery`, mark the row provisional, go on, and repeat it in W20.
- **Evidence:** 2026-12-29, mains, not elevated, commit `9458fa2` (`crates/` as in week one). `cargo build --locked --release -p kojast`, then `python bench/windows/kojast_vs_everything.py --root C:\Code --report bench/results/raw/engine-w10-windows-2026-12-29.log`. Raw file: that one. Figures: `docs/knowledge.md` section 2, "Kojast's week-one engine against Everything, on one folder".
  - The raw file says `power mains Online`. Counts: ten of twelve searches equal after exclusions; `package json` 0 against 153; the empty search 20 more in Kojast, all 20 files with more than one name.
  - Not quite idle at the start: a background download used 6.5 s of processor time in the 10 s sample before the run, none in the sample after it. The figures are close to those on battery, so the run was kept.
  - It was run before W18, since it needs neither the gate nor a worker and the machine was idle.

### W11. Honest answers
- **Status:** done, 2026-12-29.
- **Why:** a search one second into the first scan answered `"status":"complete"` with 12 of 75 results. This is a fault, not a speed figure.
- **Read:** `2 Review.md` section 3, "A fault the comparison could not catch"; `docs/architecture.md` section 9, the row "Status".
- **Do:** every answer of `watch` carries the scan state, the pending count and the unwatched folders. `status` is `complete` only when the root is live with nothing unwatched, refused or failed; otherwise `partial`, with every reason that applies: `scanning`, `behind`, `degraded`, `denied`, `failed`. An empty answer says which. The one-shot `search` keeps its meaning and gains the same field names. `xtask` and the bench scripts are changed in the same commit.
- **Done when:** a new test that searches while the first scan is held, and one that searches while a folder is unwatched, were red and are green on both systems; neither waits for a moment to pass. The gate is green.
- **Evidence:** 2026-12-29. Red: commit "W11: tests for honest answers, red". Green: the commit after it.
  - **The shape.** An answer to `search` has, in this order: `status`, `state`, `reasons`, `pending`, `unwatched`, `root`, `taken_at`, `age_seconds`, `refused`, `failed`, `results`. The first five are new or judged anew, and the `status` line of `watch` now begins with the same five; its other fields are as before, so there `refused` and `failed` are still counts. `Trust::judge` in `answer.rs` is the one place that decides them. Examples, from the release build on Windows (the first is the fault of the review asked again, one second into the scan of `C:\Code`):

    ```
    scanning  {"status":"partial","state":"scanning","reasons":["scanning"],"pending":2148,"unwatched":[],"root":"C:\\Code","taken_at":1798553626,"age_seconds":1,"refused":[],"failed":[],"results":[]}
    behind    {"status":"partial","state":"behind","reasons":["behind"],"pending":1,"unwatched":[],...,"results":[{"path":"readme",...}]}
    degraded  {"status":"partial","state":"degraded","reasons":["degraded","denied"],"pending":0,"unwatched":[{"path":"","error":"Access is denied. (os error 5)"}],...,"refused":[{"path":"","error":"Access is denied. (os error 5)"}],"failed":[],"results":[]}
    denied    {"status":"partial","state":"live","reasons":["denied"],"pending":0,"unwatched":[],...,"refused":[{"path":"sub","error":"Access is denied. (os error 5)"}],...}
    live      {"status":"complete","state":"live","reasons":[],"pending":0,"unwatched":[],...,"results":[]}
    saved     {"status":"complete","state":"saved","reasons":[],"pending":null,"unwatched":null,...}
    ```

    `failed` is the same with `"reasons":["failed"]` and the entry under `failed`; only tests made it. For people, `kojast search` and `kojast index` say `status: partial (denied), folders refused: 1, entries failed: 0`.
  - **Choices.**
    - `state` is one word, the first that applies in the order scanning, behind, degraded, live. `reasons` names all, except that `behind` is not given beside `scanning`: folders always wait during a scan, and `pending` gives the number.
    - A refused folder leaves `state` at `live`, since its changes and those of the rest are followed as far as they can be; `status` is `partial`. So `live` alone does not mean complete.
    - A saved index has the state `saved`, a fifth word: nobody follows it, so none of the four is true, and a missing field could be taken for an old program. `pending` and `unwatched` are `null` and not `0` and `[]`, which would claim that nothing waits and all is watched. Its `status` keeps its meaning: complete if the walk saw everything, as of `taken_at`.
    - `xtask`'s reader refuses an answer that contradicts itself (complete with a reason, a refused folder without `denied`, a state that is no reason). The bench script stops if a counted answer came from the first scan. `spikes/ui` and `gui_latency.py` needed no change: the spike skips fields it does not know [read, not built], the script reads the spike's log and no answer.
  - **How the states are made certain.**
    - *Scan held, both systems* (`a_search_during_the_first_scan_says_so_and_a_later_one_is_complete`): `kojast::watch`, the function behind the command, with an input and an output of the test's own. `watch` writes its first line before it asks for the first folder. The test's output does not take that line until the input is read a second time, which happens only when the search is in the queue. So the search comes before every listing, and finds nothing although `file` is there. No hook in the product.
    - *Scan held, the program itself, Linux only* (`the_program_says_that_its_first_scan_is_not_finished`): its output is a pipe already full to the last byte. The pipe is read only after the program has taken in a second line of 4 MB, and so has queued the first. On Windows filling a pipe for certain needs a system call through `unsafe`, so there the program itself is not tested during a scan; what is left untested is that `main.rs` passes its input and output on.
    - *Unwatched, both systems* (`a_search_while_the_root_is_unwatched_says_so`): listing the root is denied. It is the only folder an ordinary user can leave unwatched: any other that cannot be watched cannot be listed either, becomes `denied`, and is no longer wanted. The test asks for the status until it says `degraded`; the root then stays unwatched, so the search cannot come too early. `state` may be `behind` for a moment after that, from the change of access itself, so the test checks the reason and not the word.
    - *All else*, `degraded` without `denied` and several reasons at once included: tests in `watch.rs` on a `Live` stepped by hand. Each also checks that the `status` line says the same as the answer.
  - **Red**, `cargo test --locked --no-fail-fast -p kojast`, the same on both systems but for the last line, which is Linux only. The two functions the tests call hold the old code, unchanged.

    ```
    a_search_during_the_first_scan_is_partial_whatever_it_finds ... FAILED                left: String("complete")
    a_search_with_changes_still_to_apply_is_behind ... FAILED                             left: String("complete")
    a_search_while_a_folder_is_unwatched_is_degraded_and_names_it ... FAILED              left: String("complete")
    a_search_of_a_live_index_with_no_problem_is_complete ... FAILED                       left: Null (no state)
    a_refused_folder_and_an_unreadable_entry_are_reasons_of_their_own ... FAILED          left: Null (no state)
    every_reason_that_applies_is_given ... FAILED                                         left: Null (no state)
    an_answer_from_a_saved_index_has_the_fields_of_a_live_one ... FAILED                  left: Null (no state)
    unreadable_folder_is_refused_and_the_answer_is_partial ... FAILED                     left: Null (no reasons)
    a_search_during_the_first_scan_says_so_and_a_later_one_is_complete ... FAILED         left: String("complete")
    a_search_while_the_root_is_unwatched_says_so ... FAILED                               left: Null (no unwatched)
    the_program_says_that_its_first_scan_is_not_finished ... FAILED                       left: String("complete")
    ```

    `a_dump_that_contradicts_itself_is_an_error` in `xtask` came with the code; it was seen red afterwards, with its check switched off by hand (`accepted: {"status":"complete",...`, not committed). With the code, one count in `every_reason_that_applies_is_given` proved wrong (the query also matched a folder's name); the folder was renamed in the second commit.
  - **Green**, `pwsh tools/gate.ps1`, exit 0, on the code commit. 148 tests on Windows, 130 on Linux.

    ```
    full gate on windows:
      tests             passed    35.6 s  exit 0
      compare           passed     2.5 s  exit 0
      compare, faulted  passed     4.7 s  exit 1  (wanted: exit 1, 1 or more times)
      churn             passed    82.6 s  exit 0 0 0 0 0 0 0 0 0 0
      churn, faulted    passed   112.1 s  exit 1 1 1 0 1 1 1 1 1 0  (wanted: exit 1, 5 or more times)
    the gate is GREEN
    full gate on linux:
      tests             passed    16.0 s  exit 0
      compare           passed     0.2 s  exit 0
      compare, faulted  passed     2.1 s  exit 1  (wanted: exit 1, 1 or more times)
      churn             passed    11.4 s  exit 0 0 0 0 0 0 0 0 0 0
      churn, faulted    passed    12.8 s  exit 1 1 1 1 1 1 1 1 1 1  (wanted: exit 1, 5 or more times)
    the gate is GREEN
    ```

    Format and lints passed too. Each test named above, and the one in `xtask`, 20 times in a row, one at a time: 20 of 20 on Windows and on Linux.
  - **The bench script** compiles, and its lines that read an answer were run against the release build on a folder with three entries. It was not run whole.
  - **Checked by the orchestrator:** at the red commit `543def6` ten tests failed, the three end-to-end ones among them, for the stated reason. The full gate at the last code commit, both systems, exit 0 (faulted churn red for 6 of 10 seeds on Windows, 10 of 10 on Linux). By reading: the search of `watch` does the same work per entry as before; only the judging of trust moved.
  - **The figure, and a lesson about measuring.** `bench/results/raw/engine-w11-windows-2026-12-29.log`, mains: no match 308.5 ms, first scan 46.4 s, one-shot 5.4 s, 156 and 324 MB. The searches are 19% slower than in W10's run (259.0 ms) with no change in the code they run; the same code gave 296.5 ms on battery, so this is the spread between runs of this machine, not an effect of W11. A first run, started the moment the gate had ended, gave 86.8 s for the first scan and 323.1 ms: kept as `engine-w11-windows-2026-12-29-right-after-the-gate.log`. The gate's builds and the container had pushed the folder's details out of the system's file cache. The rule for measuring is changed accordingly.

### W12. Limit, total, and a space as "and"
- **Status:** done, 2026-12-29, on G1 and G2 unapproved. The measured parts are at the end of the Evidence.
- **Read:** `docs/architecture.md` sections 7 ("Search", the default query) and 9 (rows "Size", "Summary first"); `3 Response.md` part B, "Where we do not simply follow the review".
- **Do:** an answer always gives `total`, the number of matches, and `truncated` when rows were left out. Rows are cut to a limit; a request may give its own, and 0 means all. Matches are counted without building rows that will not be sent. A query is split at spaces into fragments, all required, in any order, each matched against the name as before; a fragment in double quotes keeps its spaces. The bench script asks for all rows where it compares counts and for the default where it times.
- **Gate G1 and G2** below. Built as: default limit 100, one constant, `DEFAULT_LIMIT` in `answer.rs`.
- **Done when:** tests for limit, total, truncation, fragments in any order and a quoted fragment were red and are green on both systems; the gate is green; and in the script the whole answer for `e` and for the empty search takes no more than 1.5 times its first-byte time, and `package json` has Everything's count after exclusions.
- **Evidence:** 2026-12-29. Red: commit "W12: tests for limit, total, fragments and requests in JSON, red". Green: the commit after it. **Built on G1 and G2, both unapproved:** that there is a default limit, and that a space means "and".
  - **The fields**, in every answer to a search, live or saved, just before `results`: `total`, the matches found; `truncated`, true exactly when `results` has fewer rows than that; `limit`, the limit applied, 0 for none. `status` keeps W11's meaning: this answer is cut and complete (release build, a folder of 135 entries):

    ```
    {"status":"complete","state":"live","reasons":[],"pending":0,"unwatched":[],"root":"ROOT","taken_at":1798555021,"age_seconds":0,"refused":[],"failed":[],"total":130,"truncated":true,"limit":1,"results":[{"path":"file 1","kind":"file","size":2,"modified":1798555021}]}
    ```
  - **The request forms.**

    ```
    kojast search QUERY               DEFAULT_LIMIT       kojast search QUERY --limit N     N rows, 0 for all
    search TEXT                       DEFAULT_LIMIT       {"search":"TEXT","limit":0}       the same in `watch`; without "limit", DEFAULT_LIMIT
    {"search":"file","limt":1}   ->   {"error":"request not understood: unknown field `limt`, expected `search` or `limit` at line 1 column 23"}
    file --limit 2, for people   ->   130 matches, 2 shown; --limit 0 shows all
    ```
  - **The fragments.**
    1. Spaces separate them; empty ones are dropped; each must be in the name, in any case, any order.
    2. One that begins with `"` goes on to the next `"`, spaces included, or to the end if it is not closed, so the list does not jump while the closing quote is still to be typed.
    3. Any other `"` is a letter (`5"` finds `5" disk`); between quotes it is written twice, so `""""` finds a quote.
  - **Turning G1** is the one line `DEFAULT_LIMIT` in `answer.rs`. Tried with 0 (no limit unless asked for) and with 7: all tests of `kojast` pass, the help text follows, and the bench script reads the limit from the answer.
  - **Choices.**
    - A line of `watch` that begins with `{` is JSON. An unknown field, a missing `search`, a `null` or negative limit, a field given twice, or text after the object is an error: a misspelt `limit` passed over would give a cut answer nobody asked for. JSON also makes a text with a line break searchable.
    - Only the space separates, not a tab or another white space. Two fragments may match the same letters: `json son` finds `package.json`.
    - After a closing quote the next fragment begins, with or without a space.
    - In path order the rows after the limit are only counted. In size order the matches are held as references while they are sorted; a path is copied only for a row that is sent.
    - On the command line the shell takes away its own quotes, so a quoted fragment is written `'"two words"'`. The help says so.
    - `spikes/ui` had to change, by one line: with the plain `search` line its window would have shown 100 rows and called them all the matches. It now asks for all. It was built, not opened. Its marking of the typed text in the rows still looks for the whole text, so with two fragments nothing is marked [read].
    - The bench script takes counts and paths from a request for all rows, once per search and untimed, and times `search TEXT`. It checks rows, `total`, `truncated` and `limit` against each other. **Its "whole answer" is therefore not the figure of earlier rows** under "Figures by task", which timed all rows; the script says so.
  - **Existing tests changed.** The calls of `search` in `acceptance.rs`, and of `find` in the tests of `watch.rs`, now pass a limit, 0, which is what they had. The answer made by hand in `xtask/src/index_dump.rs` has the new fields. No existing check was altered: none searched for a text with a space that matched, and no test that uses the plain `search` line reaches 100 rows. `Watcher::dump` and `index_dump::take` ask for all rows.
  - **Red**, `cargo test --locked --no-fail-fast -p kojast` and `-p xtask`: these eleven, the same on both systems, and no other. In the red commit `search` takes the limit and ignores it, and `DEFAULT_LIMIT` exists; nothing else is there.

    ```
    a_space_means_and_and_the_order_does_not_matter ... FAILED                     left: ["package json"]  right: ["package.json", "my Package (JSON).txt", "package json"]
    a_fragment_in_quotes_keeps_its_spaces ... FAILED                               left: []  right: ["my package json.txt"]
    a_quote_that_is_not_closed_runs_to_the_end ... FAILED                          left: []  right: ["my package json.txt"]
    a_quote_inside_a_word_or_doubled_in_quotes_is_a_letter ... FAILED              left: []  right: ["5\" disk"]
    a_limit_cuts_the_rows_and_the_answer_says_so ... FAILED                        left: ["a1", "a2", "a3", "a4"]  right: ["a1"]
    a_limit_in_size_order_keeps_the_largest ... FAILED                             left: ["d", "b", "c", "e", "a"]  right: ["d"]
    a_cut_answer_tells_people_how_many_there_are_and_how_to_get_them ... FAILED    (no such line)
    the_command_line_has_a_default_limit_and_takes_another ... FAILED              left: (Null, Null, Null)  right: (Number(105), Bool(true), Number(100))
    a_plain_search_has_the_default_limit_and_a_request_in_json_its_own ... FAILED  left: [Null, Null, Null, 105]  right: [105, true, 100, 100]
    a_request_that_is_not_understood_is_an_error_and_not_a_guess ... FAILED        ("unknown command")
    a_dump_without_all_its_rows_is_an_error ... FAILED                             accepted: ..."total":1,"truncated":true...
    ```
    On Windows the red run of `xtask` was its `index_dump` tests only; on Linux all but its churn and compare tests.
  - **Green**, `pwsh tools/gate.ps1`, exit 0, on the code commit, first run. 159 tests on Windows, 141 on Linux. The two new tests that start `watch`, 20 times in a row: 20 of 20 on both.

    ```
    full gate on windows:
      tests             passed    29.8 s  exit 0
      compare           passed     2.4 s  exit 0
      compare, faulted  passed     4.3 s  exit 1  (wanted: exit 1, 1 or more times)
      churn             passed    81.3 s  exit 0 0 0 0 0 0 0 0 0 0
      churn, faulted    passed    86.5 s  exit 1 1 1 0 1 1 1 0 1 0  (wanted: exit 1, 5 or more times)
    the gate is GREEN
    full gate on linux:
      tests             passed    13.6 s  exit 0
      compare           passed     0.2 s  exit 0
      compare, faulted  passed     1.7 s  exit 1  (wanted: exit 1, 1 or more times)
      churn             passed    10.7 s  exit 0 0 0 0 0 0 0 0 0 0
      churn, faulted    passed    42.1 s  exit 1 1 1 1 1 1 0 1 1 1  (wanted: exit 1, 5 or more times)
    the gate is GREEN
    ```
  - **The bench script** compiles. Its class `Kojast`, with the two functions that read an answer, and its exclusions were run against the release build on a folder of 135 entries: `package json` 3 names, `"package json"` 1, the empty search 135 with 100 rows sent by default; an error answer stops it. It was not run whole, and the lines that need Everything were not run.
  - **Checked by the orchestrator:** at the red commit `89d5b2e` eleven tests failed for the stated reasons. The full gate at the last code commit, both systems, exit 0 (faulted churn red for 10 of 10 seeds on Windows, 7 of 10 on Linux).
  - **The measured half of "Done when"**, `bench/results/raw/engine-w12-windows-2026-12-29.log`, mains, after two plain walks and two minutes of rest. The default request for `e`: first byte 299.8 ms, whole answer 299.9 ms; for the empty search 259.5 and 259.6 ms. Before, with every row sent, they were 314 and 929, and 348 and 1,197. `package json`: 11,849 matches, 153 after exclusions, Everything 153. All twelve searches now have equal counts but the empty one, which keeps its 20 second names of hard-linked files. First scan 38.6 s; no match 301.3 ms; one-shot 5.2 s; memory 156 MB after the scan and 303 MB after the questions, the latter because the script still asks once per search for every row, to count and compare them.

### W13. Cheaper search
- **Status:** done, 2026-12-29
- **Read:** `3 Response.md` section A1; `2 Review.md` section 2, first two rows.
- **Do:** no copy of the map per search; names compared without a new string per name; output through one large buffer. Measure before and after with the script. **Then stop:** no further tuning of the map in this phase, whatever the figure.
- **Done when:** results are equal to before for every query of the script (counts, and paths for the empty search); the gate is green; on mains the no-match row is under 150 ms and private memory after the questions is under 200 MB. If a figure is missed after these three changes, record it and close the task as done with the miss stated: the cure is W17, not more tuning.
- **Evidence:** 2026-12-29. Red: commit "W13: tests that matching keeps its meaning and an answer is one write, red". Then one commit per change.
  - **The changes.**
    1. *Names compared without a new string* (`name_contains`, `contains`, `lower_letters` in `answer.rs`). An all-ASCII name is compared byte by byte, ignoring case; any other letter by letter over the same lower-case letters as before, and a match may begin at any of them. Only a name that is not valid Unicode still gets a string of its own, from `to_string_lossy`.
    2. *No copy.* A search takes `Searched`, which borrows the entries; the rows of an `Answer` are `Found`, a path and an entry borrowed from the index (24 bytes a row), and are written from there.
    3. *One buffer*, `OUTPUT_BUFFER` in `answer.rs`, 256 KB: around the output of `watch` for its whole life, and around the one-shot answer. Flushed at the end of each answer.
  - **Red**, the same three on both systems and no other. The new matching was wrong on purpose: it took only the first of several lower-case letters.

    ```
    matching_agrees_with_the_model_on_nasty_names ... FAILED        "İstanbul" with ["İstanbul"]  left: false  right: true
    matching_agrees_with_the_model_on_generated_names ... FAILED    "Kİ\u{307}ßЖİẞ\\" with ["İ\u{307}", "\u{307}ẞ"]  left: false  right: true
    an_answer_is_one_write_and_one_flush ... FAILED                 lines, writes, flushes: left: (5, 342, 5) (Linux: 5, 300, 5)  right: (5, 5, 5)
    ```
  - **Green**, `pwsh tools/gate.ps1`, exit 0, on the last code commit `c807a4d`, first run. 306 tests on the two systems together, none failed. Faulted churn red for 8 of 10 seeds on Windows and 9 of 10 on Linux.
  - **The model** is the old matching, kept in the tests of `answer.rs`. The table crosses every text, alone and with a part that is not Unicode, with every text and every part of its lower case, one and two fragments at a time; the generator makes 6,000 pairs from a fixed seed, and the test checks that neither "match" nor "no match" is rare among them.
  - **Whole answers, byte for byte**, against a build of `week-2`, both programs running at once, without `taken_at` and `age_seconds`; half of the requests with the default limit, half with 0:

    | Tree | Requests equal | With matches | Rows compared |
    |---|---|---|---|
    | made for this, odd names, Windows (80 entries) | 58 of 58 | 54 | 658 |
    | the same on Linux (89 entries) | 58 of 58 | 54 | 718 |
    | `C:\Code` | 26 of 26 | 16 | 1,169,327 (179 MB) |

    No request had to be repeated. The one-shot `search`, JSON and text, by path and by size, on one saved index of `C:\Code`: 6 of 6 outputs equal but for the age, 233 MB.
  - **Informal figures**, by the worker, one run each, shortly after builds, ten searches after one to warm up, medians; memory in MiB after the scan, and after 22 searches and one request for all rows. The first three rows are of one run, the last of the next, in which the build before W13 gave 293, 284 and 1,191 ms:

    | Build | No match, ms | `e`, ms | All rows, ms | Private memory |
    |---|---|---|---|---|
    | before | 290 | 286 | 1,231 | 156 / 213 |
    | and 1, no new string | 185 | 177 | 1,131 | 156 / 213 |
    | and 2, no copy | 61 | 69 | 1,075 | 156 / 157 |
    | and 3, one buffer | 56 | 63 | 356 | 156 / 157 |

    After eight more requests for all rows: 158 MiB.
  - **Different in meaning:** nothing found. In the library, `Answer` now borrows from the index, and its rows are `Found` where they were `Row`; the helper `result_paths` in `acceptance.rs` was changed to that type, and no check was altered.
  - **Checked by the orchestrator:** at the red commit `c289e7e` the two model tests and the one-write test failed, and no other. The matching was read: for a name that is all ASCII it compares bytes without regard to case, which is what lower-casing letter by letter gives for such a name; for any other it walks the same lower-case letters as before, and a match may begin at any of them. The full gate at the last code commit, both systems, exit 0 (faulted churn red for 9 of 10 seeds on Windows, 8 of 10 on Linux).
  - **The figures**, `bench/results/raw/engine-w13-windows-2026-12-29.log`, mains, after the Linux machine had dropped its cache, two plain walks and two minutes of rest. No match: 62.0 ms (target under 150; 301.3 before). All twelve searches: 46.6 to 72.5 ms. Private memory: 157 MB after the scan, 158 MB after the questions (target under 200; 303 before), peak working set 183 MB (404 before). Counts as in W12: equal for all but the empty search, which keeps its 20 second names of hard-linked files. A new file is returned by a search 52 ms after it is made (220 ms before), against a median of about 200 to 330 ms for Everything. First scan 42.9 s and one-shot search 4.9 s, which this task did not touch. **Both targets met; the map is not tuned further in this phase.**

### W19. Ignore view, first slice
- **Status:** done, 2026-12-29, on G6 unapproved. Built on G6 unapproved. Added by the orchestrator when hardening the plan; the owner may cut it.
- **Why:** with a limit of 100 in path order, useful rows drown: `readme` has 9,544 matches under `C:\Code` and 421 outside build and package folders. The owner's requirement (below) is a view at query time that counts what it hides.
- **Read:** "Owner's requirements to carry forward" below; `docs/architecture.md` section 13, decision 10.
- **Do:** a request may name a view. `all` hides nothing. `tidy` hides, with everything below them: folders named `.git`, `node_modules`, `target`, `__pycache__`, `.venv`, `bin` and `obj` beside a project file, folders holding a `CACHEDIR.TAG`; and the files `Thumbs.db` and `.DS_Store`. Nothing is left out of the index. The answer gives `hidden`, the number of matches the view hid, and `total` counts only what is shown. The list is one table in one file. `.gitignore` and `.ignore` files are not read in this slice: that needs a crate (gate G6).
- **Gate G6** below. Built as: the default view is `all`.
- **Done when:** tests on a fixture tree were red and are green on both systems: `total + hidden` under `tidy` equals `total` under `all` for every query tried; a hidden folder's own name is hidden with it; the gate is green. In the script, `readme` under `tidy` is reported beside Everything's 421, with the difference explained by counts only.
- **Evidence:** 2026-12-29. Red: commit "W19: tests for a view that hides and counts, red", after a commit that only makes what a search asks for one value (`Query`). Green: the commit after it, `c1a85a0`. **Built on G6, unapproved:** that the default view is `all`.
  - **The table**, `TIDY` in `crates/kojast/src/view.rs`. A hidden folder is hidden with its own name and everything below it.

    | Hidden | Rule | Why this rule |
    |---|---|---|
    | folder `.git` | by name | git's own name; as a file (a work tree) it is shown |
    | folders `node_modules`, `__pycache__`, `.venv` | by name | no ordinary words |
    | folder `target` | a file `Cargo.toml` or `pom.xml` beside it | an ordinary word |
    | folders `bin`, `obj` | a file `*.csproj`, `*.fsproj` or `*.vbproj` beside it | ordinary words |
    | folder of any name | a file `CACHEDIR.TAG` directly in it | it says so itself; also finds a `target` with no project file beside it |
    | files `Thumbs.db`, `.DS_Store` | by name | made by the system |

    Names are compared exactly on Linux and without regard to ASCII case on Windows.
  - **The request forms and the fields.** `view` is the one applied, `hidden` the matches it hid; both stand after `limit` (release build, a folder made for this):

    ```
    kojast search QUERY --view tidy        {"search":"TEXT","limit":N,"view":"tidy"}        without a view, and for `search TEXT`: DEFAULT_VIEW

    {"search":"readme","limit":1,"view":"tidy"}   ->   ..."total":3,"truncated":true,"limit":1,"view":"tidy","hidden":2,"results":[{"path":"app\\readme",...}]}
    {"search":"readme","view":"none"}             ->   {"error":"request not understood: unknown variant `none`, expected `all` or `tidy` at line 1 column 32"}
    for people                                    ->   3 matches, 1 shown; --limit 0 shows all
                                                       2 more hidden by the view tidy; --view all shows them
    ```
  - **How it is found.** One look through the entries for `CACHEDIR.TAG`, since the tag sorts after some of what it hides. Then the pass there was: a hidden folder is remembered until the first entry after it, and only folders outside hidden ones are judged. The names beside a `target`, `bin` or `obj` are gone over in the map, skipping what is below each. Nothing is kept between searches and nothing is read from the disk.
  - **Red**, `cargo test --locked --no-fail-fast -p kojast` and `-p xtask` (on Windows, of `xtask` its `index_dump` tests only): these nine, the same on both systems, and no other. In the red commit `View` exists and is ignored.

    ```
    tidy_hides_what_its_table_says_with_everything_below_and_nothing_else ... FAILED   left: [..., "basic/bin", ...]  right: (without it)
    tidy_agrees_with_the_model_on_generated_trees ... FAILED                           left: [".git ", ".git \\.DS_Store", ...]  right: [".git ", ".git \\.DS_Store", "b", ...]
    the_root_itself_is_never_hidden ... FAILED                                         left: [".git", ".git/c", ...]  right: ["CACHEDIR.TAG", ...]
    what_a_view_hides_is_counted_whatever_is_asked ... FAILED                          (no such field)
    names_are_compared_as_the_system_does ... FAILED                                   left: ["a", "a/Node_Modules", ...]  right: ["a", "b", ...]
    a_link_with_the_name_of_a_hidden_folder_is_shown ... FAILED                        left: Null  right: 0
    the_command_line_takes_a_view_and_tells_people_what_it_hid ... FAILED              (unknown option)
    a_folder_is_hidden_from_the_search_after_its_tag_appears ... FAILED                left: [Null, Null, Null]  right: ["tidy", 3, 0]
    a_dump_without_all_its_rows_is_an_error ... FAILED                                 accepted: an answer with "hidden":1
    ```
    The four lines with an unknown view, added to `a_request_that_is_not_understood_is_an_error_and_not_a_guess`, were already errors in the red commit, because `view` itself was unknown; they were not seen red.
  - **Green**, `pwsh tools/gate.ps1`, exit 0, on `c1a85a0`, first run. 322 tests on the two systems together, none failed.

    ```
    full gate on windows:                                    full gate on linux:
      tests             passed    35.5 s                       tests             passed    19.7 s
      compare           passed     2.8 s                       compare           passed     0.2 s
      compare, faulted  passed     5.7 s  exit 1               compare, faulted  passed     2.9 s  exit 1
      churn             passed    99.6 s  ten times 0          churn             passed    15.4 s  ten times 0
      churn, faulted    passed   114.8 s  9 of 10 red          churn, faulted    passed    15.5 s  9 of 10 red
    the gate is GREEN                                        the gate is GREEN
    ```
  - **The model** in the tests asks of every entry, and of every folder above it, what it is, and compares with 400 generated trees whose names sort closely around those of the table (`target `, `target!`, `target.d`).
  - **With the default view answers are what they were.** Against a build of `week-2`, without `taken_at` and `age_seconds` and with `"view":"all","hidden":0,` cut out, byte for byte: `watch`, the twelve searches of the script with the default limit and with 0, 24 of 24 equal on the test's tree and 24 of 24 on `C:\Code` (1,289,061 rows); one-shot `search` on the test's tree, text and JSON, by path and by size, 64 of 64.
  - **Turning G6** was tried: with `DEFAULT_VIEW` set to `View::Tidy` and nothing else changed, the quick gate on Windows is green and the help text follows.
  - **Informal cost**, by the worker, release build, `C:\Code`, 641,719 entries, medians of 40 with the two builds asked in turn, ms:

    | Search | `week-2` | `all` | `tidy` |
    |---|---|---|---|
    | no match | 61.5 | 62.8 | 88.9 |
    | `e` | 64.1 | 68.3 | 98.1 |
    | (empty) | 52.0 | 56.2 | 87.4 |

    In a run before, medians of ten for all twelve searches: `all` 53 to 76, `tidy` 82 to 103. So `tidy` adds about 30 ms. `all` was 1 to 4 ms slower than `week-2` in this run, less than a difference this machine can prove.
  - **Counts on `C:\Code`.** `total` + `hidden` under `tidy` was `total` under `all` for all twelve searches.

    | Search | `all` | `tidy` | hidden | after the exclusion list | in both | only `tidy` shows | only the list shows |
    |---|---|---|---|---|---|---|---|
    | `readme` | 9,544 | 429 | 9,115 | 421 | 421 | 8 | 0 |
    | `package json` | 11,849 | 157 | 11,692 | 153 | 153 | 4 | 0 |
    | `cargo.toml` | 75 | 74 | 1 | 75 | 74 | 0 | 1 |
    | (empty) | 641,806 | 103,710 | 538,096 | 102,645 | 99,841 | 3,869 | 2,804 |

    So for `readme` the 429 are the 421 of the list and 8 more, which lie in folders on the owner's list for which the table has no rule. Of the 2,804 that only the list shows, 2,536 are in or are a `target`, 203 a `bin`, and 65 are hidden by a tag alone. Taken from a saved index, with the list applied by the script's own functions; Everything itself was not asked.
  - **Choices.**
    - No line was added to the tracker's list.
    - A link, or a Windows junction, with a hidden name is shown: it is one row and nothing is below it. A project file or a tag counts only if it is a file.
    - The root is never hidden, not even with a `CACHEDIR.TAG` in it: whoever indexes a folder wants to see into it. What lies directly in it is judged as anywhere else.
    - `bin` and `obj` are hidden beside the project files of .NET only; C++ projects use other names, and a `bin` beside anything else is often a person's own.
    - The signature in a `CACHEDIR.TAG` is not checked: it is content, and nothing is read from the disk during a search.
    - While the first scan runs, a neighbour may not be in the index yet, so more may be shown than later. The answer says `scanning` then.
    - `xtask` asks with the default view, as told. Should the default become `tidy`, its compare of a real tree with such folders stops with an error that says how many were hidden.
    - The bench script names `all` in its request for all rows, so it does not depend on G6. Its timed request stays the default one.
  - **Existing tests changed.** `search` in `acceptance.rs` is now a helper around `kojast::search` with the view `all`; the tests in `watch.rs` pass a `Query`. No existing check was altered.
  - **The bench script** compiles. Its new method and table were run for all twelve searches against a real `watch` on a folder made for this; it was not run whole.
  - **Checked by the orchestrator:** at the red commit `3643d49` the tests of the view failed, eleven in all, and no others. `view.rs` was read: the run of a hidden folder ends at the first path that is not below it, found by one lookup in the map, and a neighbour is looked for only among the names in the folder's own parent. The full gate at the last code commit, both systems, exit 0 (faulted churn red for 9 of 10 seeds on Windows, 10 of 10 on Linux).
  - **The figures**, `bench/results/raw/engine-w19-windows-2026-12-29.log`, mains, after the usual rest. With the default view a search costs what it did: no match 63.0 ms (62.0 after W13), memory 157 and 158 MB. The owner was using the machine during this run (a browser and sound were among the busiest programs), and the rows in the middle of the table are up to a third slower than W13's for both programs alike. The time under `tidy` is not in the script; the worker's informal figure is 89 ms without a match.
  - **`tidy` beside the owner's exclusion list in the other tool**, counts only: `readme` 429 shown and 9,115 hidden, against 421 after that list; `package json` 157 against 153; `test` 4,563 against 4,513; the empty search 103,711 against 102,645, of 641,798. So a fixed table of ten rules lands within about 1% to 15% of a list of 47 patterns kept by hand, on this folder. Where it shows more, the folders are on the owner's list and have no rule here; where it shows fewer (`.json` 9,711 against 9,731, `co` 10,509 against 10,558), it hides something that list keeps.

### W14. Faster first scan in `watch`
- **Status:** done, 2026-12-29, on G3 unapproved.
- **Read:** `2 Review.md` section 2, the row on the scan, and section 4, the row "Lister in `watch`"; the opening comment of `crates/kojast/src/live.rs` (the ordering rule); `docs/matches.md` decision 6.
- **Do:** several listers, each listing still carrying its point in the feed, so the ordering rule is unchanged. Details are taken from the folder listing where the system gives them there, and asked per entry only where it does not. The rule itself is not changed; if it has to be, stop.
- **Gate G3** below. Built as: a file open during the scan may show an old size until its next event, as `the_listing_of_an_open_file_is_old_until_the_file_is_asked` shows and decision 6 allows.
- **Done when:** the gate is green, faulted steps included, on both systems; churn seeds 1 to 60 green once each on both; the live unit tests of `live.rs` unchanged and green; on mains the first scan of `C:\Code` in `watch` is under 12 s.
- **Evidence:** 2026-12-29. Red: commits "fact tests on stale listings, and tests of several listers, red" and "a marker made right after the first line is missed on Linux, red". Green: the commit after each. **Built on G3, unapproved:** a file that is open during the scan may show an old size and time until its next event. The one place to turn it back is `list` in `crates/kojast/src/lister.rs`: `look(&item.path())` instead of `seen(item.metadata())`; `a_file_is_not_opened_when_its_folder_is_listed` then goes red on purpose.
  - **The design.** `lister.rs` is new. Up to 8 threads (`MOST_LISTERS`, fewer if the machine has fewer) take folders from one queue, read them, and hand each finished listing, with the point it was asked for with, into the one queue where events arrive too. One thread applies everything, as before. At most 64 finished listings wait (`ROOM`); a lister with one more waits with it. The bound counts listings, not entries, so one huge folder is still held whole. The rules in `live.rs` are not changed, nor is any code in that file. A folder is still watched before it is asked for.
  - **Why a late listing still loses.** Its point is the moment the applying thread asked for it, not when a lister began or finished. From then until the listing is applied, `live.rs` notes every name in that folder that an event touches, and the listing says nothing about those names. A change that the listing missed happened after it was asked for, so its event is applied after that moment: either before the listing, and then the name is noted, or after it, and then the event corrects it. This does not depend on who read the folder or how long it took.
  - **Listings that finish out of order.** Each is compared only with events for names in its own folder since its own point, so the order between folders decides nothing. Two listings of one folder have different points, and only the newest point is accepted. A listing whose folder was renamed, removed or asked for again meanwhile is void, as before.
  - **What had to be true for taking details from the listing,** now two fact tests in `windows_facts.rs`: a listing that is old about an open file is always followed by an event about it (`a_listing_that_is_old_about_a_file_is_followed_by_an_event`, 258 orders of steps), and what an event said is in a listing taken after it (`a_listing_after_the_last_event_of_a_name_is_final`). Without the first, a size could stay wrong for good, since closing a file is not always reported.
  - **Where each detail comes from now, when a folder is listed:**

    | | Windows | Linux |
    |---|---|---|
    | Size, time | the listing | a call per entry, by its name in the open folder |
    | Kind, link or junction | the listing (attributes and link type) | the same call |
    | Exact spelling | the listing | the listing |
    | Short names | not in a listing; only events have them, handled in `feed/windows.rs` as before | none |
    | Refused folder | the error of the listing, `refused` | the same |
    | Entry whose details cannot be read | hardly possible now: nothing is opened. A time out of range is still `failed` | `failed`, as before |
    | Entry that vanished | stays in the listing; its delete event follows | no entry, as before |

    An event still makes Kojast look at the one name by its path, on both systems.
  - **Two things that go further than G3 says.** (1) Hard links: after a write through one name, the listing has the old size under the others, and a scan no longer puts that right. Decision 5 exempts those names. On this folder one of 553,090 files, a hard-linked one, had a wrong time and none a wrong size, by one comparison of listing and path; earlier scans had asked for every file, so this may be too good. (2) The time of a folder can be older than by path; decision 2 leaves it out of the compare.
  - **An older fault, found and fixed here** (`feed/linux.rs`). At the start the root was watched, the first line was written, and then the root's watch was removed and made again, which drops the events that wait. The index was right, but a sync marker made in that moment never came through the feed. On `week-2` without W14 the test `a_folder_is_hidden_from_the_search_after_its_tag_appears` failed for this reason in 1 of 20 runs of `tests/watch.rs`; with the listers and one more test that asks so early, 8 of 20. Now a watch that is there is kept (`a_second_watch_of_a_folder_keeps_the_events_that_wait`), and `a_marker_made_as_soon_as_the_root_is_watched_is_not_missed` makes the moment certain.
  - **Red**, trimmed. The first three against one lister that asks per entry and has no bound:

    ```
    a_file_is_not_opened_when_its_folder_is_listed ... FAILED           left: Some(5000)  right: Some(0)
    as_many_folders_are_listed_at_once_as_there_are_listers ... FAILED  2 listers: timed out waiting on channel
    finished_listings_do_not_pile_up ... FAILED                         more than 64
    a_marker_made_as_soon_as_the_root_is_watched_is_not_missed ... FAILED (Linux)  "marker":null ... "state":"live"
    ```

    Never red against the old code, because it was right there too: `a_file_that_was_open_during_the_scan_is_right_after_it_is_closed`, `every_folder_is_handed_over_once_whatever_the_number_of_listers`, `listings_handed_over_late_and_out_of_order_lose_to_the_events_before` (red when broken by hand, below), and the fact tests. No existing test was changed; none encoded the size of an open file.
  - **Green.** The full gate at the last code commit, `f49d3d5`, exit 0 on both; faulted churn red for 9 of 10 seeds on Windows and 10 of 10 on Linux. An earlier quick gate was red on Linux, from the older fault above.
  - **Churn**, 200 changes, seeds 1 to 60 once each: all exit 0 on both systems. On Windows no change was refused in any of the 60, against 32 refusals in 13 of seeds 11 to 60 in week one. Seeds 1 to 10 with 3,000 changes on Linux: all exit 0.
  - **Repeats:** `tests/watch.rs` and the unit tests of `xtask`, 20 times in a row on each system, the second ten with every core kept busy: no failure. In the last runs on Windows a container was working as well.
  - **Broken by hand, on Linux, not kept.** (1) A listing wins over later events: `a_listing_loses_to_a_later_delete`, `a_listing_loses_to_a_later_create_and_a_later_edit` and the new `listings_handed_over_late_and_out_of_order_lose_to_the_events_before` red; churn 8 of 30 seeds (12 in week one). (2) A folder watched only when its listing is applied: `files_made_in_a_new_folder_before_it_is_watched_are_found` and `kept_seeds_stay_green` red, no test in `crates/kojast`; churn 29 of 30 seeds (8 in week one, perhaps broken in another way).
  - **Informal timings**, release build, `C:\Code`, from the start until `status` says `live`: 7.2, 7.5, 6.5 and 6.5 s, file cache warm (a first run, straight after the build, was not recorded because the timing script broke). The code before, once, in between: 37.8 s. `kojast index` right after each: 4.0 to 4.6 s. All of them had 641,996 entries, none refused, failed or lost.
  - **Not verified:** a cold file cache; memory; the scan's speed on Linux; files written through a mapping into memory; any file system but NTFS and ext4. If a lister thread panicked, its folder would stay pending and the index would never say `live`; no message says why.
  - **Checked by the orchestrator:** at the first red commit three lister tests failed and no others. `lister.rs` and the changes to `watch.rs` and `feed/linux.rs` were read. The full gate at the worker's last code commit, both systems, exit 0.
  - **An independent review of the change** (a reader who had not seen the worker's reasoning, asked to construct a sequence that leaves the index wrong) found two faults; both were confirmed in `live.rs` and fixed by the orchestrator, test first (commit "tests for two faults an independent review found, red": 2 of 3 new unit tests failed), then the fix.
    1. **A refusal that was overtaken.** On Windows a folder that may be listed again is reported only as an edit of the folder. If a lister was refused, and the edit was applied before that refusal was handed over, the folder stayed refused, with everything below it missing and the state `live`, until the next event about the folder itself. The fault is older than W14, but a finished listing now can wait behind 64 others, so the window grew from microseconds to as long as the applying thread is behind. Now a refusal loses to any later event about the folder itself, and the folder is asked for once more (rule 4 in `live.rs`, extended by one sentence). A second refusal with no event before it stands.
    2. **A first scan that never ended.** If the last folder the first scan waited for was deleted before its listing came, nothing waited any more, but the state stayed `scanning` with `pending` 0 until some other folder was listed. Older than W14. Now the scan is over whenever nothing waits after an event.
  - **After the fixes:** the full gate on both systems, exit 0 (faulted churn red for 8 of 10 seeds on Windows, 10 of 10 on Linux); churn seeds 11 to 60 with 200 changes, all exit 0 on both systems (1 to 10 are in the gate).
  - **What the review also said, not acted on:** a lister that panicked would leave its folder waiting for ever, and since the listers share one queue the next request no longer fails as it did with one lister (no way to panic was found in `list`); `a_file_is_not_opened_when_its_folder_is_listed` could fail if another program, a virus scanner for one, made Windows refresh the folder entry of the open file between the write and the listing; `a_listing_after_the_last_event_of_a_name_is_final` checks sizes only, the time is covered by the other fact test.
  - **The figures**, `bench/results/raw/engine-w14-windows-2026-12-29.log`, mains, an idle machine, after the usual rest: **first scan 8.2 s** for 642,003 entries (38.4 to 45.9 s before; target under 12 s; the plain walk of `kojast index` takes about 4 s). Memory 161 MB after the scan and 163 after the questions (157 and 158 before), peak working set 188 MB. Searches as before: no match 61.6 ms. Counts as before.

### W15. Harder measurements
- **Status:** done, 2026-12-29
- **Read:** `2 Review.md` section 1, "Missing", and section 5, action 4.
- **Do:** add to `bench/windows/kojast_vs_everything.py`: a burst of 20,000 files made and removed under `eval/results/local/`, with the time until the index is quiet and right; a search during the first scan (it must not say `complete`); the feed's event and loss counts; counts compared for every query path by path, not only for the empty one; memory per entry after the questions as well as after the scan. Add `bench/linux/kojast_engine.sh`: the Kojast half of the script in the container on the volume `ifs-corpus` (1.15 million entries, ext4), with the watch limit and how many folders went unwatched. One run of `watch` on the whole system drive, mains only: scan time, entries, memory, one no-match query.
- **Done when:** a raw file with each of these exists and the figures are in `docs/knowledge.md`. No threshold: this task makes numbers, it does not judge them.
- **Evidence:** 2026-12-29. No code under `crates/` or `xtask/` changed. The client of `watch`, the burst, the questions during the scan and the checks are in `bench/common.py`, shared by the three scripts. A section that fails is named in the report, and the script exits with 1; every `kojast` is stopped and the burst's folder removed then too.
  - **How each section knows that its answer is right:**

    | Section | What is timed or counted | The check |
    |---|---|---|
    | Burst | 20,000 files made, then removed, in a new folder under `eval/results/local/`. The clock stops at the first search with the right count that does not say `behind` | The count is exact (20,001, then 1) and includes a marker file made last, since events come in order. 2 s later the count must be the same. Not the `.kojast-sync-` marker: that has to be directly in the root, which is the owner's folder |
    | The same for Everything | A burst of its own, to the first search that returns the exact count | As above, without `behind`, which it does not say |
    | Search during the scan | A second `watch`, asked at once and every second, for everything and for a name that does not exist | At least two answers while `scanning`; each says `partial` with that reason; and no `complete` with under 99 % of the final entries, so a wrong `state` would show too |
    | Feed's counts | `events` and `lost` of `status` after the scan, the questions, the burst | Read as they are |
    | Path by path | Each search's matches in both programs, exclusions applied, as sets | What only one has, looked up on the disk: there, folder, hard link |
    | Linux searches | As on Windows | Each count equals that of a separate walk by the script; a difference fails the section |
    | Linux, 10,000 watches | Scan, watches held, folders unwatched | Held + unwatched = folders in the tree; the answer must say `degraded` |

  - **Figures**, one run each: `engine-w15-windows-2026-12-29.log`, `engine-w15-linux-2026-12-29.log`, `engine-w15-whole-drive-2026-12-29.log` in `bench/results/raw/`.

    | Windows, `C:\Code`, mains | |
    |---|---|
    | First scan; entries | 5.7 s; 642,035 |
    | No match; `e`, whole answer; one-shot search | 60.6 ms; 63.3 ms; 5.2 s |
    | Private MB (bytes per entry) after scan, questions, burst | 162 (265), 163 (266), 172 (280) |
    | Burst made: right after the last change | Kojast 3.24 s, Everything 0.69 s (making took 9.5 and 9.1 s) |
    | Burst removed: the same | Kojast 0.07 s, Everything 0.96 s (removing took 3.8 and 4.1 s) |
    | Events applied after scan, questions, burst; lost | 1, 1, 80,170; 0 |
    | Answers during the scan that said `complete` | 0 of 12 |
    | Path by path, only in Kojast; only in Everything | 0 and 0 for eleven searches; 20 and 0 for the empty one, all 20 hard links |

    | Linux, `ifs-corpus`, container | |
    |---|---|
    | First scan; entries; folders | 10.4 s; 1,146,500; 144,743 |
    | No match; `e`, whole answer | 111.0 ms; 119.4 ms |
    | Anonymous MB (bytes per entry) after scan, questions, burst | 364 (333), 364 (333), 369 (338) |
    | Burst made, removed: right after the last change | 0.12 s, 0.13 s |
    | Events applied after scan, questions, burst; lost | 0, 0, 80,014; 0 |
    | Answers during the scan that said `complete` | 0 of 20 |
    | Watches allowed, held, folders unwatched | 1,048,576, 144,743, 0 |
    | With 10,000 allowed | 134,743 unwatched; `partial`, `degraded`; scan 10.8 s; no match 198 ms, an answer of 21.5 MB |

    | Windows, whole `C:\`, mains, not elevated | |
    |---|---|
    | First scan; entries | 49.2 s; 2,707,988 |
    | Folders refused; entries failed; unwatched | 105; 0; 0 |
    | Private MB (bytes per entry) | 725 (281) |
    | No match, median of 10 | 329.2 ms |
    | Events applied; lost | 4,232; 0 |
    | The answer says | `partial`, `live`, `denied` |

  - **The checks fail when they should** (a trial outside the repository; there is no place for tests of the Python scripts). A stand-in for `kojast` that says `complete` while it scans: `FAILED: an answer during the scan did not say `partial`; ... said `complete` with less than 99 % of the entries`. An index that never sees one of 50 files: `FAILED: not right 300 s after the burst: 50 matches, not 51`, and the folder was gone afterwards. Exit code 1. A folder with one file, one folder, two names of one file and one path that is gone: 5 paths, 4 there, 1 folder, 2 linked.
  - **How it was measured:** Linux first, then the caches of Docker's machine dropped, `kojast index` twice, two minutes of rest, the Windows script, a minute, the whole drive. The worker's tool moves a command to the background after 180 s, so the Linux and the Windows run ended there, not in the foreground; neither was stopped. A browser was in use at the start of the whole-drive run.
  - **Not measured:** a cold cache (the warm-up hides it, and the whole drive was as it happened to be); a search while a burst is being made (only one question was needed after each half, so the counter of answers that were too sure was hardly tested by Kojast); a loss of events, since none came; Everything on the whole drive; the corpus itself changing, since it is mounted read-only: the burst went to an empty volume beside it, under the same watched root.
  - **Checked by the orchestrator:** nothing under `crates/` or `xtask/` changed, so the gate was not run again. The three raw files were searched for paths and names: only the roots given on the command line. All three runs were repeated on mains at the merged engine, and the raw files in the repository are those repeats. Every section passed in each.
  - **The repeats, beside the worker's run:**

    | | `C:\Code` | Linux corpus | Whole `C:\`, not elevated |
    |---|---|---|---|
    | Entries | 642,048 | 1,146,500 | 2,708,025 |
    | First scan | 5.7 s (worker 5.7) | 10.7 s (10.4) | 29.8 s (49.2, with a browser busy) |
    | Folders refused / unwatched | 0 / 0 | 0 / 0 | 105 / 0 |
    | No match | 61.7 ms | 113.6 ms | 325 ms |
    | Memory after scan / after the burst | 162 / 171 MB | 363 / 367 MB | 725 MB, no burst |
    | Bytes per entry after the scan | 264 | 332 | 281 |
    | 20,000 files made: right after the last one | 3.30 s (the other tool 1.20 s) | 0.13 s | |
    | 20,000 files removed: right after the last one | 0.06 s (the other tool 0.90 s) | 0.11 s | |
    | Events applied in the burst, lost | 80,018, 0 | 80,012, 0 | |
    | Answers saying `complete` during the scan | 0 of 12 | 0 of 20 | |

  - **What these say, for the tasks that follow:**
    1. **A question waits behind the events on Windows.** After a fast writer the first answer came about 3 s late, and it then said `behind` with the right count. Questions and events share one queue. W16 decides what a client waits for.
    2. **An answer names every refused and every unwatched folder.** On the whole drive that is 9.8 kB in every answer; with too few watches on Linux (10,000 allowed, 134,743 folders unwatched) a search without a match answered 21.5 MB. W16 bounds these lists.
    3. **The reason given for a folder that could not be watched on Linux is "No space left on device",** which is the system's wording for "no watch left". Left as it is; noted for the owner.
    4. **Memory grew by 9 MB on Windows and 4 MB on Linux after one burst and stayed,** with the same number of entries. One burst only; whether it grows again is not known. W20 repeats the burst three times.
    5. **The first scan varies:** 5.7 s here and 8.2 s after W14, on the same engine. Both are under the target.
  - **The second Linux run** needs the container's system-call filter and its cover over `/proc/sys` switched off for that one container, to set a low watch limit without root. Nothing outside the container changes.

### W16. One command asks the running engine
- **Status:** done, 2026-12-29, on G4 unapproved. Official figure: a one-shot search of `C:\Code` takes 72 ms, median of 5, on mains (target 0.5 s); see "Figures by task", with two things that got worse.
- **Read:** `docs/architecture.md` sections 3 (the last paragraph, on pipes), 8 and 9; `2 Review.md` section 4, rows "One thread…" and "Standard input…".
- **Do:** first a design note, `reports/Design note, asking the running engine.md`, one page: who starts the engine; a named pipe on Windows and a Unix socket on Linux that only the engine's user can open, and how that is made so and tested; what a slow or silent client can and cannot hold up; what `kojast search` says when no engine runs or it serves another root; a version line. A second, independent reviewer reads the note before code is written. Then the code.
- **Gate G4** below. Built as: the user starts the engine (`kojast watch --root DIR --serve`); `kojast search` never starts one, and without one it says so and uses the saved file only when asked to.
- **Done when:** tests were red and are green on both systems: a second process gets the same answer as the engine's own input gives; a client that connects and never reads does not delay the index or another client; two engines for one user and root cannot both serve. What cannot be tested without a second account is listed as relied on, not tested. The gate is green. On mains, one-shot search of `C:\Code` is under 0.5 s.
- **Evidence:** 2026-12-29, on `task/w16`. Built as `reports/Design note, asking the running engine.md` has it after the review.
  - **What it looks like** (a folder with one file; paths shortened to `DIR`):

    ```
    $ kojast watch --root DIR --serve
    {"watching":"DIR","resolved":"\\\\?\\DIR","protocol":1}
    $ kojast search readme --json
    {"status":"complete","state":"live","reasons":[],"pending":0,"unwatched_folders":{"count":0,"first":[]},"root":"DIR",
     "taken_at":1798571791,"age_seconds":0,"refused_folders":{"count":0,"first":[]},"failed_entries":{"count":0,"first":[]},
     "total":1,"truncated":false,"limit":100,"view":"all","hidden":0,"results":[{"path":"readme.txt","kind":"file",...}]}
    $ kojast search readme --root OTHER        (exit code 3)
    kojast: no engine is running for "OTHER"; start one with: kojast watch --root DIR --serve, or search the saved
    index with --saved
    engines are running for:
      "DIR"
    $ kojast watch --root DIR/../DIR --serve   (exit code 1)
    kojast: an engine already serves "DIR"
    ```

    Requests, one line each: `status`; `search TEXT`; `{"search":"s","sort":"size","limit":5,"view":"tidy","problems":0}`; `{"status":true,"problems":0}`. Only `search` is required in the third; an unknown field is an error.
  - **Red:** the acceptance tests were committed before the code. Windows: library 30 passed, 22 failed; `acceptance` 22 and 3; `serve` 0 and 10; `watch` 11 and 4. Linux: 27 and 22; 23 and 3; 1 and 9; 11 and 5. The reasons were "not built", `unknown option --serve`, and missing new fields. Two passed too early on Linux: `the_saved_file_and_an_engine_are_not_asked_for_together` (the usage text had the words) and the refusal of a client of another user (the system layer came with the fact tests).
  - **Green:** the new tests and `watch` 20 times in a row on each system: 20 of 20 on Windows (88 tests), 20 of 20 on Linux (80). An earlier set on Windows had one red run of 20, four tests at once: folders of stopped runs were in the way of a process with the same number. That was shown by making such folders; the tests now pass them by. `pwsh tools/gate.ps1`, the full gate: `gate on windows: exit code 0`, `gate on linux: exit code 0`, ten churn seeds clean on each. With the deliberate fault, `compare` was red on both and churn on 8 of 10 seeds on Windows and 9 of 10 on Linux, which the gate accepts.
  - **Faults put in on purpose,** 20, one at a time, each noticed by at least one test: one place only; no deadline for asking, for reading; no bound on a line, on an answer; a foreign engine asked; the version not looked at; a cut answer accepted; `watching` compared instead of `resolved`; a second engine that does not ask the first; questions only after messages, and the reverse; a wake-up lost; an age that never moves; an engine that ends with its input; a file held but not exclusively; error 232 ending a place; lists not cut; bad UTF-8 ending the input; disconnecting without waiting for the client.
  - **A fault that the first green run hid, and repetition found.** `Inbox::take` looks for a question, then for a message. A question that came between the two had its wake-up thrown away, and then waited for the next event of the disk, for ever in a quiet folder. The first runs of the whole suite were green on Windows; a later one hung. Now a thrown-away wake-up makes the next wait end at once. `a_question_between_two_looks_is_not_slept_over` forces that order and was red first. Then 77,371 questions in 40 s while files changed: none lost.
  - **How a state in a test is made certain, not waited for:** a client that does not read is stuck because its answer (over 1 MB) is larger than what the system keeps, and one byte of it has arrived; a stuck client's deadline is an hour, with an outer limit that fails the test; a question between two looks is made by calling the two looks; whose turn it is, and the age, are tested without threads or a clock. Three tests were not certain at first and failed in the repeats: they asked before the first scan was over, disconnected before the client had read, or left a line unread, which is an error at the other end on Linux.
  - **Choices.** Two queues, with a wake-up through the one the owner waits on: a lock and condition variable would have changed every sender. `pending` is counted before a batch is sent, so no answer overlooks one that was read. `taken_at`: now if live, else the last live moment, else the start of the engine. Two threads for the engine's own input and output, so that a parent that does not read holds up only itself; a line is asked once the answer before it is written.
  - **Different from the note:** the engine's file also has `watching`, so that messages show the root as typed. Nothing else is known to differ.
  - **Existing tests changed:** `refused`, `failed` and `unwatched` to the new names; `watch` takes its output by value, so three tests hand it over or share it; one test of `xtask` for a dump that contradicts itself has the new form and one more case, fewer folders named than counted.
  - **Scripts:** in `kojast_vs_everything.py` the timed one-shot search asks the engine all the other questions went to, and the saved file has lines of its own (`kojast, engine, ...` and `kojast, saved file, ...`). It, `kojast_whole_drive.py` and `kojast_engine.py` were run on tiny folders. With 12 watches allowed and 30 folders unwatched, a search with no match answers 1.0 kB, and the answer for all reasons names all 30. `spikes/ui` reads the new shape and compiles; it was not started.
  - **`unsafe` for the owner to look at:** 22 blocks and one `unsafe fn`, all in `crates/kojast/src/serve/windows_calls.rs`: this process's token, its user and kind of login; a SID as text; random bytes; making a pipe with its access list; a pipe's owner; and connect, read, write, cancel and disconnect. The one to read closely is `run`, which starts an operation, waits, cancels at the deadline and then waits until it has ended before the buffer is given back.
  - **Relied on, not tested:** a real second user is refused, and one's pipe is recognised (only the comparison is tested); remote clients are refused; the user's folder on Windows is closed to others; `--serve` is refused when elevated beside ordinary programs (that an ordinary program is told apart is tested), and a hosted Windows runner is not such a case. macOS compiles and was not run.
  - **Stated exceptions:** root or an administrator can get in. Eight stuck clients delay a ninth by 5 to 10 s. Two engines for one root can both serve if they do not see the same folder (`XDG_RUNTIME_DIR` or `LOCALAPPDATA` set differently), or if one outlives `/run/user/<uid>`.
  - **Size:** about 1,660 lines of product code net, without comments, blank lines and tests (1,299 in new files), where 700 to 900 had been estimated; 1,500 before the review of the code. The largest parts are `ask.rs` (314), `windows_calls.rs` (278) and `serve.rs` (266). `unsafe` is as before, 22 blocks and one `unsafe fn`.
  - **An independent review of the code** (a reader who had not seen the worker's reasoning) found seven points, all confirmed in the code by the orchestrator. Tests first, red (two commits: 9 of 66 library tests on Windows and 8 of 62 on Linux, then one more on both), then the fix.

    | Fault | The test, and what it forces | Fix |
    |---|---|---|
    | A client that never stops sending kept its place for ever | `what_a_client_goes_on_sending_is_dropped_until_the_deadline_only`: a source that always has bytes, a deadline that has passed. `a_client_that_never_stops_sending_gives_up_its_place`: a real one, one place; red on Windows only, since on Linux the sender can fall behind for a moment | The loop looks at the clock after each read |
    | One line with 32,000 times the same letter could occupy the owner for very long | `a_fragment_said_again_is_looked_for_once_and_the_longest_first` | Repeats are dropped. Also the longest are looked for first; neither changes an answer. A name of n letters has at most n different parts of each length, so no limit on their number is needed |
    | Questions without pause starved the index: one message for each | `after_a_question_messages_get_as_much_time_as_it_took` and `a_question_that_comes_alone_waits_for_one_message_at_most`, with durations as values | The owner says how long each thing took; after a question come messages for as long as it did. An owner that forgets to say so fails every debug run |
    | Errors were dropped with `--serve` | `an_input_or_output_that_breaks_is_said_and_the_engine_goes_on`, `why_no_client_can_be_answered_is_said` (places that can never get a client), `the_same_complaint_is_written_once` | Said once on standard error, by a thread of its own, since whoever has the other end may not read |
    | A batch was counted only after it was recorded | `a_batch_is_counted_before_it_is_recorded`: the record notes the count while it is written | Counted as soon as it is read |
    | `an_engine_says_nothing_to_a_client_of_another_user` passed without the check | Whoever is let in is now told "welcome". With the comparison taken out by hand: `left: "welcome"`, `right: ""` | The test |
    | `a_client_past_its_deadline_gives_up_its_place` could fail by timing on Windows | With the first client delayed by hand for 300 ms the old test failed ("No process is on the other end of the pipe") and the new one passed | The silent client only connects; nothing it does has to be in time |
    | An answer could reserve twice its bound | `an_answer_takes_no_more_room_than_its_bound` | Doubled up to the bound only. The note has the worst case |
    | One bad file failed or held up every search without `--root` | `a_bad_file_costs_only_its_own_engine`: not understood, a later version, empty, not to be opened | Passed over and named. The version is the first thing in the file |

    Two tests the reader missed were added and passed at once, so the check of each was taken out by hand, and each was then red: `two_roots_with_one_file_are_not_taken_for_each_other` (`claim` and `ask`) and `an_engine_that_says_it_serves_another_root_is_sent_nothing`. The first needs no stand-in for the hash: it puts what an engine writes for one root under the name of the other, which is the same state.
  - **Questions without pause, on `C:\Code`** (one informal run each, a search with no match asked as soon as the last was answered): before, 165,595 entries after 60 s and still scanning; after, all 648,914 in 21.6 s, with 560 questions answered on the way, the slowest in 295 ms.
  - **Green after the review:** the new and changed tests with the rest of the library, `serve`, `serve_facts` and `watch`: 20 of 20 on Windows (101 tests) and on Linux (93). `pwsh tools/gate.ps1`: `gate on windows: exit code 0`, `gate on linux: exit code 0`; with the deliberate fault, churn was red on 8 of 10 seeds on Windows and 8 on Linux.
  - **Not measured:** no official figure was taken, since the machine was busy.
  - **Checked by the orchestrator:** at the first red commit `86236db` 39 tests failed, for "not built" or for the old shape, and the fact tests passed; at the second, `dad4796`, the nine library tests of the review failed and no others. `inbox.rs`, the loop of `Watcher::serve` and the fixes after the review were read. The full gate before the review (`6fd0d57`) and at the last code commit, both systems, exit 0: faulted churn red for 9 of 10 seeds on each, then for 9 on Windows and 7 on Linux.
  - **Tried on `C:\Code`,** release build, the machine in use: without an engine `kojast search` says so and exits with 3; an engine was live 13 s after its start; a second one for `c:\code` was refused at once; after the first was stopped, 3 again. Informal: `kojast search` with no match, 15 times, 105 to 157 ms, median 124 ms, where the saved file takes 5.4 s. **The official figure is still to be taken** on a quiet machine; its row in "Figures by task" follows then.
  - **CI was red on Windows for the merged commit, from a test and not from the product.** `a_pipe_names_one_user_and_refuses_everybody_else` compared the text form of the pipe's descriptor, and on a hosted runner the user is the built-in administrator, whom that form writes as `LA` and not as a SID: `left: "…O:LAD:P(A;;0x12019f;;;LA)"`. The owner and the one entry were right. The test now has .NET print the owner, whether the list is protected, and each entry with its user as a SID in full; fixed by the orchestrator in the commit after the merge.

### W17. Compact live index, an experiment under `spikes/`
- **Status:** done, 2026-12-29. The report says **go**, with one list of small blocks changed in place and not with base, delta and merge; the decision is the owner's (G5). Its timings were taken with the machine in use; the orchestrator's repeat on a quiet machine confirms the figures.
- **Read:** `docs/architecture.md` section 7 and the open faults in section 0; `docs/knowledge.md` section 2, "Our own layout prototype"; `2 Review.md` section 4, last paragraph.
- **Do:** under `spikes/live-index`, a workspace of its own: an index with parent links and names in order that takes live changes. Driven by recorded sequences of changes, checked after each step against the product's map as the model: equal answers for name search, "everything below this folder", and size order. Tried with: a folder move with 100,000 entries below it; 100,000 mixed events; a merge of the delta into the base while changes go on. Sizes: the entries of `C:\Code` (about 640,000) and of the system drive (about 2.7 million), names read from the disk at run time and never written to a tracked file.
- **Done when:** `reports/Compact index experiment.md`, short: bytes per entry live and after a merge, query times (no match, `e`, a two-fragment query, below-a-folder), time for the folder move and the merge, each against the targets of 80 bytes per entry and 20 ms per query; what broke; and one word, go or stop, with the reason. The raw output is beside it in `bench/results/raw/`.
- **Gate G5** below: the report is the owner's go or stop. Nothing in `crates/` is built from it in this phase.
- **Evidence:** 2026-12-29. The report is `reports/Compact index experiment.md`, the raw output `bench/results/raw/compact-index-w17-2026-12-29.log`, the prototype `spikes/live-index` (a workspace of its own; it uses the product's map, walk and search as its model). Nothing under `crates/` or `xtask/` changed.
  - **What was built:** two variants. *Blocks:* all entries in path order in blocks of up to 512, names in lower case side by side, a bit per byte for capitals, columns for depth, size, time and kind; no parent number (the parent is the nearest entry before that is one less deep); a change rewrites one block, and a copy of the list of blocks is a snapshot. *Delta:* the design's way, a base that never changes, a map of new entries and a merge. Both search on all threads.
  - **The worker's figures,** medians of 21, the first 100 rows and the total; bytes are the private memory of a process that holds only the index. **Rough:** W16's worker was compiling and testing throughout, and the same search swung by a factor of two; the ratios to the map, taken in the same process, are safer.

    | | Target | `C:\Code`, 646,374 entries: blocks / delta / map | Whole `C:\`, 2,728,467 entries: blocks / delta / map |
    |---|---|---|---|
    | Bytes per entry, fresh | 80 | 42 / 42 / 237 | 46 / 47 / 255 |
    | with 100,000 changes in | 80 | 71 / 79.5 / 244 | 69 / 57 / 257 |
    | after 500,000 changes | 80 | 76 / 92 / 263 | 71 / 64 / 264 |
    | No match, ms | 20 | 0.2 / 0.2 / 79 | 1.8 / 1.9 / 514 |
    | `e`, ms | 20 | 2.7 / 2.0 / 82 | 7.4 / 8.2 / 437 |
    | `package json`, ms | 20 | 0.6 / 0.6 / 85 | 5.2 / 5.6 / 888 |
    | Below a folder, ms | 20 | 0.2 / 0.2 / 23 | 1.3 / 0.6 / 66 |
    | The 100 largest, ms | 20 | 1.3 / 1.4 / 262 | 5.8 / 6.2 / 2,051 |
    | `e` with 100,000 changes in, ms | 20 | 1.9 / 9.3 / 110 | 7.5 / 14.5 / 543 |
    | A folder moved, as one change, ms | | 0.2 / 233 / 871 | 0.2 / 118 / 689 |
    | The same as the product sees it today (removed, then each name again), ms | | 1,115 / not measured / 1,319 | 942 / not measured / 1,061 |
    | Merge, with everything standing still for (start + end), ms | | none / 335, 12 + 52 / – | none / 2,735, 25 + 184 / – |
    | Build from the walk's result, ms | | 226 | 1,788 |

  - **Checked against the product's map** by the worker: 500 seeds of 200 changes on made-up trees, 6.6 million answers (name search, below a folder, size order), 5,615 merges, 30,951 changes made during a merge, no mismatch; and on both real trees entry by entry. The check was tried with ten faults put in by hand, missed one (a match running from one name into the next), got three more search texts, and then caught all ten.
  - **Limits the report states.** (1) Memory grows with scattered changes: over 80 bytes per entry after about 700,000 of them on `C:\Code`, 93 after two million; the structures hold less, the rest is room the Windows heap keeps. (2) The index is not the whole engine: with the folder bookkeeping of `live.rs`, about 70 at first and about 100 after 100,000 scattered changes [the worker's estimate]. (3) One question missed 20 ms: `e` by size on the whole drive after changes, 23 to 25 ms. (4) The move in 0.2 ms needs the feed to report a move as one event; today it is a removal and a new listing. (5) Not in the prototype: refused and failed folders, the view `tidy`, the ordering rules of `live.rs`, saving and loading, an order by time; Linux was not run.
  - **Tried and dropped:** base, delta and merge (as small, but questions slow down as the delta fills, a folder move fills it, and a merge nearly doubles the memory and stops everything for up to 0.2 s); each distinct name stored once (smaller, and the next step if memory matters more); other block sizes; the allocator mimalloc; cutting buffers in steps.
  - **Checked by the orchestrator:** the report and `check.rs` were read; the comparison is with `kojast::search` on the product's own map, after every change. No `unsafe`; the dependencies are `memchr`, `rayon` and, only for one trial, `mimalloc` (code under `spikes/` is exempt from the rule on dependencies). The report, the raw file and the code were searched for paths and names from the measured trees: only the two roots. After W16 was merged one line of `model.rs` had to follow (a request has a new field). Built against the merged engine: `live-index-spike check 100 200`, no mismatch in 1.32 million answers; with `--fault`, 20 of 20 seeds red.
  - **Repeated by the orchestrator on a quiet machine,** 2026-12-29 after 22:30, on mains (`compact-index-w17-repeat-2026-12-29.log`, `compact-index-w17-repeat-whole-drive-2026-12-29.log`; the table is in `docs/knowledge.md`, "The compact index prototype, repeated"). The worker's figures hold, and the times are lower. Blocks, `C:\Code` and whole drive: 40.9 and 45.2 private bytes per entry built, 78.5 and 68.8 after 500,000 changes, 59.2 and 63.5 after packing anew; no match 0.21 and 1.78 ms, `e` 1.08 and 4.63 ms, the 100 largest 1.09 and 3.63 ms. **Limit (3) above did not repeat:** `e` by size on the whole drive after changes is 8.9 ms. On one thread `e` on the whole drive is 21.9 ms.
  - **What the engine holds beside the entries, on Windows:** 10.5 MB on `C:\Code` and 39.3 MB on the whole drive (the engine's private memory less that of the map alone), so 16 and 14.5 bytes per entry, at most 126 and 108 bytes per folder. A whole engine on blocks would then hold about 57 to 60 bytes per entry at first, 83 to 95 after 500,000 scattered changes, and 75 to 78 after packing anew [estimate, by adding]: **the 80 bytes hold for the whole engine only if blocks are packed anew now and then.** The worker's estimate in limit (2) was higher. Linux, with a watch per folder, was not measured.
  - **To weigh with G5,** from an outside reading of the code the owner had made the same evening: `answer.rs`, `view.rs` and `watch.rs` use the map directly, and `tidy` relies on its order, so an interface in front of the index comes before any change of layout; and a rename stays "removed, then listed again" until `live.rs` learns of moves.

### W20. Close
- **Status:** done, 2026-12-29. The pull request from `week-2` is open; only the owner merges it.
- **Do:** by the orchestrator. Every provisional figure is measured again on mains. One reviewer who has seen none of the run reads the whole diff of `week-2` against `week-1` for faults; what is confirmed is fixed as its own commit or listed for the owner. The section "For the owner" below is brought up to date: gates with what was built, new `unsafe`, reliances without a fact test, what stopped. A pull request from `week-2` is opened.
- **Done when:** the gate and CI are green on the last commit of `week-2`, and the list for the owner is complete.
- **Evidence:**
  - **A cold review of the phase** (a reader who had seen none of the run) found, among others, the six points below, which are fixed on `task/w20`. Tests first, red on Windows and on Linux in one commit, except the fifth, which is a test that could miss its fault and was tried with the fault put in by hand; then the fixes.

    | Fault | The test, and what it forces | Fix |
    |---|---|---|
    | The outside checker accepted `complete` and `live` beside work pending and folders not watched | `a_dump_that_contradicts_itself_is_an_error`: 19 more answers that contradict themselves, all 19 accepted before, and 8 honest ones that must pass, among them `scanning` with nothing pending | `parse` reads both fields, and `is_honest` asks for what `Trust::judge` always gives; why each condition holds is said there |
    | No step of the gate showed the checker a folder that is really unwatched | `an_index_with_an_unwatched_root_says_so_to_the_checker`: a running `kojast watch` whose root may no longer be listed; every index read on the way to `degraded` goes through the checker. Without the `degraded` branch of `Trust::judge`, by hand, red on both systems: `the index dump contradicts itself: partial, live, ["denied"], pending and unwatched Some((0, 1))` | The test |
    | `watch --record-feed` with the file inside the root fed itself without end on Linux | `a_record_of_the_feed_below_the_root_is_refused_and_not_made`: directly, deeper, relative, through `..`, and through a link on either side; a folder beside the root whose name begins like it is accepted. The input is empty, so the old program ended too, with 0 and the file made | Refused before the file is made, by the folders as the system resolves them |
    | An option given twice was accepted, and all but the last were passed over | `an_option_given_twice_is_an_error_that_names_it`: every option, for each command that takes it; a value or a query that looks like an option is none | An error with exit code 2 |
    | "`--limit 0` shows all" is not so for an answer over the bound of an engine | `an_answer_too_large_is_an_error_and_not_cut` (the error names the saved index) and `the_help_says_how_much_an_engine_sends_and_how_to_get_the_rest` (the figure is that of `Bounds`) | The words of both |
    | `finished_listings_do_not_pile_up` could stay green without the bound | The listers are ended when the room is full and nothing more is taken: with the bound no more is handed over, without it all the rest is. `there_is_room_for_so_many_listings_and_no_more` has the size. By hand, without the wait for room: `more than 64 finished, 0 taken`, `left: 192`, 3 of 3; with ten times the room: `left: 640` | The tests; the channel is made in a function of its own, `room` |
    | `feed/windows_calls.rs` said it was the only file with `unsafe` | None | The sentence names the second file |

  - **The checker tried end to end,** with the `degraded` branch taken out of `Trust::judge` by hand. The step "tests" is red, by the test in the second row and by the product's own (three library tests and four of `tests/watch.rs` on Windows). `compare` and churn (seeds 1 to 3) stay green also with the new rules: nothing they do leaves a folder unwatched when the index is read. The checker as it was before accepted the same answer.
  - **What the reader looked for and did not find:** a sequence that leaves the index wrong (several listers, late and void listings, a loss during the scan, replaced folders), a wrong `pending` or age, a lost wake-up in the question queue, a count that disagrees between the views or the sort orders, a way past the claim of a place or the client's checks, a deadline that does not look at the clock, an unsound `unsafe` block, a dropped result that hides a disk error, or a home path or user name in a tracked file.
  - **Confirmed and not fixed, for the next phase:** (1) the one-shot walk records a folder that vanished during the walk as refused, and an entry as failed, where the engine says "gone" (`walk.rs`, older than this phase; it errs towards `partial`); (2) churn ends with an error (exit 3) if no `status` was answered during the first scan, which is now fast: it fails loudly and never passes wrongly, and nothing holds the scan open for it; (3) `xtask/tests/citations.rs` accepts a cited test that exists only for the other system, and does not check a cited name of fewer than four words; (4) for the owner to decide: the raw files under `bench/results/raw/` name the busiest programs on the machine at each run and its start time (no path under a home folder, no user name).
  - **Measured at the close,** 2026-12-29 after 22:00, on mains, no worker running, the machine left alone; every section of every script passed.
    - *`C:\Code` against Everything, with three bursts:* the last row of "Figures by task" and the notes below it.
    - *Recovery after lost events* (`bench/windows/kojast_recovery.py`, new; raw file `recovery-w20-windows-2026-12-29.log`): the engine was held for 7.1 s while 20,000 files were made on `C:\Code`; the feed lost events once. The loss was in a status 0.34 s after the engine went on, and the index was right and said so after **7.77 s, where the first scan of the same tree took 5.65 s**. No answer said it was up to date while the index was wrong. Peak working set 239 MB, where it is 165 MB after a scan. So listing again from the root costs about 1.4 first scans here and 74 MB for a while; on the whole drive it was not tried.
    - *The whole drive* (`engine-w20-whole-drive-2026-12-29.log`, and `…-second-…` two minutes later): 2,718,390 entries, 104 folders refused, 730 MB (282 bytes per entry), a search without a match 320 and 309 ms, its answer 1.4 kB where W15's was 9.8 kB. **First scan 58.9 s, then 29.3 s** (W15: 29.8 s): the first run met a file cache that was not warm for the drive. The engine is as fast as it was; a scan with nothing cached has never been measured and is at least twice the figure quoted so far.
    - *Linux:* not measured again; no engine code for Linux changed after W16's gate, and the forced loss was tried there only on a small tree by the script's writer (it passed, with a loss forced).
  - **Checked by the orchestrator:** at the red commit `368eba0` five tests failed, for the stated reasons, and no other; the changes to `index_dump.rs` and `main.rs` were read. The full gate at the last commit, both systems, exit 0 (faulted churn red for 8 of 10 seeds on Windows and 9 on Linux). A first run of this check in the background was stopped by the system for want of memory while the owner used the machine; it was repeated in the foreground.

## Figures by task

Filled by the orchestrator from the raw files; `C:\Code`, medians. Before: `bench/results/raw/kojast-vs-everything-engine-windows-2026-12-29.log`, on battery, with the script as it was before the review.

| After | Power | No match, ms | `e` whole answer, ms | First scan in `watch`, s | One-shot search, s | Private MB after scan / after questions | Raw file |
|---|---|---|---|---|---|---|---|
| week one | battery | 296.5 | 1086.9 | 51.2 | 5.6 | 156 / 321 | `kojast-vs-everything-engine-windows-2026-12-29.log` |
| W10, the same code | mains | 259.0 | 928.5 | 45.9 | 5.5 | 156 / 320 | `engine-w10-windows-2026-12-29.log` |
| W11 honest answers | mains | 308.5 | 986.6 | 46.4 | 5.4 | 156 / 324 | `engine-w11-windows-2026-12-29.log` |
| W12 limit, total, "and" | mains | 301.3 | 299.9 (the first 100 rows, from here on) | 38.6 | 5.2 | 156 / 303 | `engine-w12-windows-2026-12-29.log` |
| W13 cheaper search | mains | 62.0 | 64.0 | 42.9 | 4.9 | 157 / 158 | `engine-w13-windows-2026-12-29.log` |
| W19 ignore view (default view timed) | mains, machine in use | 63.0 | 63.8 | 38.4 | 5.0 | 157 / 158 | `engine-w19-windows-2026-12-29.log` |
| W14 several listers | mains | 61.6 | 65.7 | 8.2 | 5.2 | 161 / 163 | `engine-w14-windows-2026-12-29.log` |
| W15 harder measurements (same engine as W14) | mains | 61.7 | 65.9 | 5.7 | 5.4 | 162 / 162, 171 after a burst | `engine-w15-windows-2026-12-29.log` |
| W16 one command asks the engine, with W20's fixes (649,565 entries, 7,500 more) | mains | 60.6 | 65.8 | 5.8 | 0.072 through the engine; 5.5 through the saved file | 163 / 165; 172, 173, 174 after bursts 1, 2, 3 | `engine-w16-windows-2026-12-29.log` |

Read from the W16 row's file, and not in the columns:
- **One-shot search:** 72 ms (`cargo.toml`) and 83 ms (`readme`), where `es.exe` takes 230 and 334 ms. The target was 500 ms.
- **Memory after a burst grows once.** 163.4 MB after the scan, then 172.3, 173.0 and 173.5 after three bursts of 20,000 files with the same entries held. W15's question is answered: about 9 MB the first time, half a megabyte after.
- **Worse than W15: right 6.6, 6.9 and 7.2 s after the last file of a burst, where it was 3.3 s** (Everything: 1.1 s). In W15 the first question waited those 3 s and the run took 2 searches; now a question is answered at once with `behind`, and the run took 55, none of them wrong. The rule in `inbox.rs` gives the feed as much of the owner's time as each question took, so a client that asks without pause halves the speed of catching up: 55 searches of 65 ms are 3.6 s. This fits and is not proved; a burst that is not asked about until its end would prove it. It is the price of point 3 of the design note's "To decide".
- **Worse than W15: peak working set 326 MB, where it was 188,** reached during the untimed questions for all rows and given back (private 165 MB after them). Since W16 the whole answer is made into bytes before it is written (`to_line` in `watch.rs`, read in the code); a client over the pipe is bounded at 32 MB, the engine's own input is not. No fix was tried.

## Gates: what the owner decides, and what is built meanwhile

| Gate | Decision | Built meanwhile | To turn it |
|---|---|---|---|
| G1 (W12) | Is the limit a default, or only on request? | Default 100, as `docs/architecture.md` section 9 and the review say; the answer always gives the total and says it was cut | `DEFAULT_LIMIT` in `answer.rs` |
| G2 (W12) | A space as "and" changes what matches, so `docs/matches.md` gains a line; the page is still unapproved | Built as `docs/architecture.md` section 7 says; the line for the page is proposed under Notes, the page is not edited | The owner edits the page |
| G3 (W14) | A file open during the scan may show an old size until its next event | Built so; decision 6 allows it | Ask per entry again, at the old scan time |
| G4 (W16) | The design note | Built on the note after an independent review of it; marked as built on an unapproved note | Depends on what the owner changes |
| G5 (W17) | Go or stop for the compact index. The report says go, with blocks changed in place; that would replace "base plus delta" in `docs/architecture.md` section 7. *The owner, 2026-12-29: "I wonder if we can try with prototype into kojast for next round"; the next phase is planned on that.* | Nothing in `crates/` | |
| G6 (W19) | Which view is the default; whether the `ignore` crate may be added to read `.gitignore` | Default `all`; no crate, no `.gitignore` | `DEFAULT_VIEW` in `answer.rs`; a later task |

## Left for later, on purpose

- **Reading `.gitignore` and `.ignore`**, "this project" as a scope, hidden and system attributes: after G6.
- **The run through the windows** (`bench/windows/gui_latency.py`) and changes to `spikes/ui`: after W13, with the owner present, since it needs the screen left alone.
- **Saved index and start after downtime:** after W17 settles the layout.
- **The agent trial** (experiment 5 of `docs/architecture.md` section 14; the review's action 6): after W16, which gives an agent a command worth trying. It needs the owner's list of tasks.
- **Folder totals and largest folders:** with the compact index.
- **Steadier measurements**, and the owner's other ideas for later: `IDEAS.md`.

## Owner's requirements to carry forward

Stated by the owner on 2026-12-28.

- **No late surprise on speed.** The moment the compact index replaces the naive one, compare with Everything on the same tree and the same queries, for search time and for how it feels while typing. If Kojast is clearly slower and the cause is the design, stop and rethink before building further. Known and accepted: without admin, the first index on Windows is slower than Everything's, which uses a privileged service.
- **Reports are a strength to keep.** Largest files come free from the size order and stay in version one. Largest folders and folder totals are the first addition after the skeleton, measured before the index format is fixed.
- **Git and common conventions**, always as a query-time view that counts what it hides, never by leaving entries out of the index:
  - developers: `.gitignore` and the `.ignore` files used by `fd` and `ripgrep`; knowing where repositories are; "this project" as a scope.
  - everyone: hidden and system attributes on Windows, dot-files on Unix, cache folders marked with `CACHEDIR.TAG`, OS clutter such as `Thumbs.db` and `.DS_Store`, package caches and temp folders.
  - a default view of "my files" for ordinary users and "everything" one switch away.

## For the owner

Open from week one; details in `tracker/week-1.md` under the task named.

1. **Approve or change `docs/matches.md`** (W1): ten decisions. Decision 6's reason is worded too strongly (table under W5).
2. **Confirm the corrected fact test** (W7): `a_rename_in_a_folder_is_an_old_and_a_new_name` accepts one extra record that Windows Server 2025 sends.
3. **Review the three `unsafe` blocks** in `crates/kojast/src/feed/windows_calls.rs`.
4. **Review `.github/workflows/ci.yml`.** Delete the branch `ci-red-proof` when seen.
5. ~~Merge `week-1` into `main`~~: merged by the owner on 2026-12-29 (pull request 1); the branch `week-1` is removed.
6. **Kojast can make other programs' folder renames fail for a moment on Windows.** Accept for the skeleton, or design out. W14 opens far fewer files, which should make it rarer; not yet measured.
7. **The target row in `docs/knowledge.md` section 5** (W9): keep or reword.
8. **Stale figures in documents only you edit:** 149 s for a plain walk in `docs/architecture.md` and `docs/verification.md` (now a median of 21.5 s); `docs/verification.md` 3.3 on Everything's time.
9. **W6(b):** needs a true standard Windows account. **W8:** five days of your own use.
10. **`README.md` on `main` still says "design stage"** until `week-2` is merged. The description on GitHub now says "early stage".

From phase two (branch `week-2`; only the owner merges it). Details under the task named.

11. **The six gates** in the table "Gates" above. Each default is built and marked unapproved; the last column says where to turn it. G2 needs your line in `docs/matches.md`, G5 your go or stop.
12. **The design note for W16** (`reports/Design note, asking the running engine.md`, "To decide", five points): exit code 3 and plain `search` no longer reading the saved file; no runtime folder on Linux means refuse, not `/tmp`; answer at once and say `behind`, not wait; `--serve` refuses when elevated; the numbers (8 clients, 5 s, 10 s, 30 s, 32 MB, 10 paths), each one constant.
13. **What changed for a user** (W16, W20): `kojast search QUERY` asks the running engine and ends with exit code 3 if there is none; `--saved` or `--index-file` reads the saved file. An option given twice is an error. `watch --record-feed` refuses a file inside the root.
14. **Review the new `unsafe`** (W16): 22 blocks and one `unsafe fn`, all in `crates/kojast/src/serve/windows_calls.rs`, beside the three of week one. A cold reader found none unsound; that is one reading.
15. **Relied on, not tested** (W16): a real second user is refused; remote clients are refused; your folder under `%LOCALAPPDATA%` is closed to others; `--serve` refuses when elevated beside ordinary programs. The first needs a second account (as point 9). macOS compiles and was never run.
16. **W16 came to about 1,660 lines of product code,** where 700 to 900 were estimated. Two independent reviews (the note, then the code) found 7 and 7 faults, all fixed with a test first.
17. **W17 says go, with a layout the architecture does not have:** blocks changed in place, not base, delta and merge. If you say go, `docs/architecture.md` section 7 is yours to change. Its figures are for the index alone; what the engine holds per folder comes on top (W17, "Still to come").
18. **The raw files under `bench/results/raw/` are public and name the busiest programs on the machine at each run,** and its start time. No path under a home folder, no user name. Keep, or take the names out of the scripts and the files; out of the history too means rewriting it. *Decided by the owner, 2026-12-29: "As long as it's not personal let it go." They stay.*
19. **Confirmed and left as they are** (W20, cold review): the one-shot walk calls a folder that vanished "refused"; churn ends with an error when the first scan is over before its first question; the citation check accepts a test of the other system.
20. **For the next phase, from the outside reading of 2026-12-29** (first entry under "Notes and handoff"): an interface in front of the index before any change of layout; what recovery after lost events costs (W20 measures it); repeated events for one path on Windows; folders on another file system or a network inside the root; a search limited to a folder, with completeness judged for that folder. And its warning about the process: six gates and `docs/matches.md` are unapproved, and each task builds on them.
21. **Two figures got worse with W16, and nothing was done about them** ("Figures by task", below the table): the engine is right 6.6 to 7.2 s after a burst when it is asked all the time, where it was 3.3 s; and the peak of memory is 326 MB where it was 188 MB, when all rows are asked for on the engine's own input. Both follow from point 12: answering at once, and an answer made whole before it is written. Fix before merging, or with the next phase. *The owner, 2026-12-29: with the next phase.*
22. **Measured for the first time at the close** (W20): after a loss of events on `C:\Code` the index is right again after 7.8 s, 1.4 first scans, with 74 MB more at the peak; and a first scan of the whole drive takes 59 s when the file cache is not warm, 29 s when it is.

## Notes and handoff

Each session appends here: date, what was done, what is half-done, anything surprising, any proposed design change.

- 2026-12-29, late: **phase two is closed.** Every task is done and on `week-2`; the figures of the close are under "Figures by task", W20 and in `docs/knowledge.md`; the pull request is open for the owner. Nothing is half-done. The owner asked for a plan of a third phase: the compact index of W17 built into the product, the two figures that got worse with W16, the findings of the reviews, and what the two phases taught about the way of working and measuring. That plan is drafted apart from this file and waits for him.

- 2026-12-29, night: W16 and W17 are merged into `week-2`; W16 is pushed. Half-done, all of it waiting for a quiet machine (the owner was using it): W16's official figure and its row in "Figures by task"; W17's timings again, with what the engine holds per folder; then W20.
  - *For W20, from an outside reading of the code the owner had made:* recovery after lost events has never been measured on a real tree. `reconcile` in `live.rs` copies every path below a folder to find its direct children, and folders already asked for are not cancelled when the scan starts again from the root. W20 measures it on `C:\Code` (a loss forced by holding the engine during a burst) and changes nothing.
  - *For the next phase, from the same reading, none of it started:* an interface in front of the index; the two costs above; merging repeated events for one path on Windows (80,000 events for 40,000 changes, 3.3 s behind after a burst); a folder on another file system or a network inside the root is not marked as unwatched, though its changes may bring no event; a search limited to a folder, with completeness judged for that folder, since on a whole drive without admin the answer is never `complete`.
  - *Proposed for `docs/architecture.md` section 7,* if the owner says go on G5: blocks changed in place instead of base, delta and merge; see W17's Evidence.

- 2026-12-29: W16 done, on G4 unapproved: `kojast watch --serve`, and `kojast search` asks it. Half-done: the official figures, which are the orchestrator's.
  - *Changed for users:* plain `kojast search QUERY` no longer reads the saved file; `--saved` or `--index-file` does. Exit code 3 says that no engine runs for the root.
  - *For W20:* `status` has counts and a few paths now; `{"status":true,"problems":0}` names all. `Kojast(..., serve=True)` in `bench/common.py` starts an engine that others can ask; it is stopped, not closed, at the end. Such an engine takes the place of any other for that root, so an owner's own engine on `C:\Code` has to be stopped before the script runs.
  - *For the agent trial:* `kojast search QUERY --root DIR --json`, and "start one" on exit code 3. An answer can say `behind` right after a burst; asking again is the way to wait. There is no field `wait`.
  - *For whoever changes `watch.rs`:* an answer is made into bytes by the owner of the index and written by others. The owner has to tell the inbox how long each thing took. A new kind of wake-up must keep the rule in `inbox.rs`: what is met and thrown away has to end the next wait.
  - *Surprise:* the tests in `tests/watch.rs` read an answer without a limit, so a lost answer hangs the run and names no test. A limit there would have named the fault above at once.
- 2026-12-29, evening: a new orchestrator session took over from this file after W15 was merged and pushed (CI green on Linux and Windows). In flight: W16, whose design note is under independent review before any code, and W17 in its worktree. The rule "One answer shape" now names W16, since W15 handed it the bounding of the lists.

- 2026-12-29: W15 done: bursts, questions during the scan, paths compared for every search, Linux, the whole drive. No engine code changed. No wrong count, no `complete` during a scan, no lost events. Half-done: the official figures, which are the orchestrator's.
  - *For W16 and W17:* on Windows the engine falls behind a fast writer. After 20,000 files made in 9.5 s it was right 3.2 s after the last one (Everything: 0.7 s), and the first question waited those 3 s, since questions stand in the same queue as events. It got a right answer late, not a `behind` answer at once. A client of W16 needs to expect that wait. Making and removing a file came to 4 events together, each with one look at the disk.
  - *For W16:* every answer names every unwatched folder. With too few watches on Linux that is 21.5 MB for a search that finds nothing, and `status` is as long. A count with the first few names would do; `refused` has the same shape (105 folders on the whole drive, 9.8 kB).
  - *For the owner or a later task:* the reason given for an unwatched folder is "No space left on device (os error 28)", which sends a user to the disk and not to the watch limit.
  - *For W17:* on the whole drive the naive map takes 725 MB and 329 ms for a search with no match, 2.7 million entries.
  - *Memory grew by 9 MB in the burst and stayed* (163 to 172 MB on Windows, 364 to 369 on Linux) with the same number of entries. One burst only; whether it grows again with the next was not measured.
- 2026-12-29: W14 done, on G3 unapproved: several listers (`lister.rs`), details from the folder listing on Windows. Half-done: the official figures, which are the orchestrator's.
  - *For the owner, with G3:* the scan also no longer corrects the size and time of the other names of a hard-linked file, which decision 5 of `docs/matches.md` exempts. And point 6 of "For the owner" (failed renames in other programs) is now measured: none in 60 churn runs, 32 in 50 before. An event still opens the one file it names, so it is rarer, not impossible.
  - *For W15:* a cold cache and the peak of memory during the scan were not measured. A burst is still followed one event and one look at a time.
  - *Surprise:* on Linux, a sync marker made right after the first line of `watch` could be missed. Older than W14, fixed, see its Evidence.
- 2026-12-29: W19 done, on G6 unapproved: a request names a view, `all` or `tidy`; the answer has `view` and `hidden`. Half-done: the official figures, which are the orchestrator's.
  - *For a task that reads `.gitignore`:* the place is `view.rs`; `answer.rs` asks it about every entry in path order and about a match once more, for a file. Four things do not fit yet. (1) The rules are in the content of files, and a search reads nothing from the disk, so the parsed rules have to be kept beside the index and renewed when an event names such a file; `tidy` needs nothing kept. (2) Rules apply below the folder of their file, so the pass needs a stack of them, not one remembered folder. (3) `!` can show again what an earlier line hid, though not inside a hidden folder, so "hidden until the run ends" still holds for folders. (4) git also reads files outside the root (a `.gitignore` above it, the user's own, `.git/info/exclude`), which the index may not have. A file that sorts after what it decides about, as `.gitignore` does after `.a`, needs a look ahead, as `CACHEDIR.TAG` has.
  - *For W16:* the request to carry over has a third field, `view`, and is `Query` in the library (text, order, limit, view); `Request` in `watch.rs` is its JSON form and still has no order. An older engine answers a request with `view` with an error about an unknown field, and never with rows that were not filtered; an engine with fewer views says "unknown variant". A client that leaves `view` out gets the engine's `DEFAULT_VIEW`, not its own, so the command should send the view it means. The help says what the default is, from the same constant.
  - *A view costs one more look through all entries*, about 30 ms here. With the compact index the tags and the folder names can be found by name, once.
- 2026-12-29: W13 done: a search copies nothing, makes no string per name, and answers through one buffer. Half-done: the official figures, which are the orchestrator's.
  - *For W19:* the place for a view is the chain in `search_trusting` in `answer.rs`: entries become `Found`, then are filtered by `name_contains`. A match has its whole path, borrowed, and the map (`Searched::entries`) can be asked about any folder above it. Entries come in path order, so all that is below a folder follows it in one run, and one remembered "hidden folder" answers for the whole run without a look upwards per match; but the folder itself may not match, so either the check comes before the name's, for every entry, or a match asks for its folders. What depends on a neighbour (`CACHEDIR.TAG`, a project file beside `bin`) may sort after the names it decides about, so it may not have been seen yet: it needs a look into the map. In path order the matches after the limit are only counted, so `hidden` has to be counted in the same pass. An entry costs about 90 ns now [informal measurement], so a new string or a chain of map lookups per entry would show.
  - *For W16:* an `Answer` borrows from `Live`, so it has to be written, or turned into bytes, before the next event is applied. As it is, a reader that does not read holds up the index once the pipe is full, as before W13. To answer a slow client, turn the answer into bytes first and let another thread write them: 7 kB by default, but 98 MB for all rows of this root, so that needs a bound. `answer` in `watch.rs` expects a buffered output and flushes it; a client's connection needs a `BufWriter` of its own. One-shot search uses the same `Answer`.
  - *Untouched:* saving an index still makes a copy of each path, one at a time while it writes (`rows` in `index.rs`), and `to_text` still builds the whole text before it is written.
- 2026-12-29: W12 done, on G1 and G2 unapproved: `total`, `truncated` and `limit` in every answer, `--limit N`, a line of JSON as a request to `watch`, a space as "and", quotes for a text with spaces. Half-done: the two measured parts of its "Done when", which are the orchestrator's.
  - *For `docs/matches.md`, if G2 is approved* (the page now covers what is in the index, not what a search matches, so this is a section of its own): "**What a search matches.** A query is split at spaces; an entry matches if its name, not its folder, contains every part, in any order, ignoring case. A part in double quotes keeps its spaces; a quote that is not closed runs to the end; a quote inside a word is an ordinary letter, and between quotes it is written twice."
  - *For `docs/architecture.md` section 9*, beside W11's proposal to make `truncated` a field: the row "Size" speaks of a continuation token. There is none; more rows come by asking again with a higher limit.
  - *For W13:* `search_trusting` in `answer.rs` still makes one lower-cased string per name, now in `name_contains`, and `find` in `watch.rs` still copies the map; neither was touched. The first fragment that is missing ends the look at a name. In size order there is a list of references to all matches, 16 bytes each: a new cost, small beside the map's copy, and only the one-shot search sorts by size. A default answer is about 7 kB, so one large output buffer shows only in a request for all rows, which the script no longer times. For "results equal to before", compare answers to `{"search":TEXT,"limit":0}`.
  - *For W16:* the request to carry over is the JSON line, `Request` in `watch.rs`. It refuses unknown fields, so a newer client that adds a field gets an error from an older engine: the version line has to settle that. It has no sort order yet, which one-shot `--sort size` will need. And a line that is not valid UTF-8 still ends `watch` with an error, as before W12 [read in the code]: fine for its own input, not for a client on a pipe. There is no bound on the length of a line either.
- 2026-12-29: W11 done: every answer of `watch` and of the one-shot `search` says `status`, `state`, `reasons`, `pending`, `unwatched`, from one function. Nothing half-done. For W12: `Trust` says how far the index can be trusted and does not know about rows, so `total` and `truncated` belong in `Answer` beside it, and a cut answer from a live index stays `complete`, as W12 has a field of its own for the cut. Proposed for `docs/architecture.md` section 9, row "Status": there `truncated` is a third status, but an answer can be both cut and partial, so make it a field; and add the reasons `behind`, `degraded` and `failed`, which are built. Open: a search of the index file never says that a saved index is out of date, only its age.
- 2026-12-29: W18 done: `cargo xtask check [--quick]`, `tools/gate.ps1`, and CI's Linux and Windows jobs through the same program. Half-done: CI has not run on it. Two things to know. In CI the compare now builds its tree in the system's temp folder, where churn already did, not in `RUNNER_TEMP`. And which seeds find the churn fault changes from run to run: 9 then 8 of 10 on Windows, 9 and 9 on Linux, against a limit of 7, so a red faulted churn with 6 may be chance and not a broken detector.
- 2026-12-29: phase two opened. `week-2` cut from `week-1`. The engine comparison (reports, scripts, the raw file measured on battery) and the try-out window `spikes/ui` are committed. The week-one task branches are now the tags `history/week-1/wN`. The week-one tracker moved to `tracker/week-1.md`, unchanged but for a line at its top. `spikes/layout` was formatted, so plain `cargo fmt --check` passes. No task started.
