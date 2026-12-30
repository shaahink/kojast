# Cold review of phase three: the checks, the figures and the documents, 2026-12-30

*Added by the run: the review is printed as its reader wrote it, by a reader who had seen nothing of the phase. What became of each finding is in `tracker/phase-3/findings.md`, X40 to X42; most were statements of the run that were wrong or missing, and are corrected in the same pull request as this file.*


Read at `83a9ebd` on `phase-3`, with W35 at `744b6e8` and W44 at `5fd3906`. State of CI as of 06:09 UTC. Nothing was built or run.

**May the owner rely on what the run reports?** Mostly yes on correctness, not yet on speed, and not on the word "done" by itself. A green full gate means what it says, and the prototype's figures match their records. But no official measurement of the product exists, and Gate A's "go" lacks one of its conditions. One red run of the phase branch was never written down. A disk hazard is missing from the owner's list. The phase's goal is not reached: the engine still answers from the map. The task table says so; no summary does.

## Findings

**1. The owner's list omits a risk of losing data.** Certain.
- Where: `TRACKER.md:149-156`; finding X33, which is only on `origin/task/w35`.
- What: X33 says Docker tried to format its data disk after the drive filled. It asks the owner to copy the disk file before starting Docker. The volume with the Linux corpus is presumably on that disk. "For the owner" does not mention it on any branch.
- Repair: make it item 1. Add X29 (a wrong answer marked `complete`), X22 and X31, which also wait for the owner.

**2. No official figure of the product was taken, yet W21 is "done" and engine tasks were merged after it.** Certain.
- Where: `TRACKER.md:120`; `bench/RESULTS.md`, "No record yet"; `plan.md:38`.
- What: all 23 records are of the prototype. W21's "Done when" asks for first rows on `C:\Code`, the whole drive and Linux. The rule at `TRACKER.md:99` asks for a figure before the next engine task. W22 and W38 changed the walk and the engine loop and were merged without one. `w21.md` leaves the rows to the orchestrator; the task table does not say they are open.
- Repair: write "done, baseline rows open". Measure `7c4512b` against the head before merging to `main`.

**3. Gate A's "go" lacks its stop rule, and the named command cannot supply it directly.** Certain.
- Where: `TRACKER.md:57-62`; `tools/measure.ps1`.
- What: point 2 says "go", though its stop rule is open. The tracker says W21's command will settle it. That command measures builds of `kojast`, which still use the map. `bench-compare` would judge the map, at about 61 ms against 14, and be red. The prototype's figures must be compared by hand, across sessions. They were timed inside the process, Everything over a connection, which favours the prototype. The note says this; the tracker does not. The older figures for Everything suggest a pass.
- Repair: write "open". Name the hand comparison and its bias.

**4. A red run of `phase-3` was never recorded, and work was merged on top.** Certain.
- Where: run 52653995171, 01:22 UTC, the push after W22.
- What: `an_engine_whose_root_was_moved_away_gives_up_its_place` failed on Windows with "Access is denied". Neither the run nor the test is named in any document. `TRACKER.md:51` requires a line for every red run, and the repair of a flaky test before the next merge. X10 is the same error in another test and is only "watched".
- Repair: add the finding, joined with X10, and find the cause.

**5. W44 claims a result on Linux that does not exist yet.** Certain at 06:09.
- Where: `findings.md`, X26, on `origin/task/w44`: "done in W44, on Windows and on hosted Linux; no wrong answer".
- What: that text was committed before any hosted Linux run. The first quick gate was then red, because a test expected Windows's number. The full run was cancelled; its replacement was still running. `w44.md` itself says the full run on Linux is open.
- Repair: wait for run 52691928635, then name it, or write "Linux open".

**6. A green pull request is only the quick gate.** Certain.
- Where: `ci.yml`; `docs/engineering.md`, end of the table in section 2.
- What: required checks run no faulted step and one churn seed. "The full one every night" is not true yet: schedules run from `main`, whose workflow lacks that job until the merge. Protection does not bind administrators and does not require a branch to be up to date. The full gate was green by hand on W43's head, which is the content of `phase-3` now.
- Repair: correct the sentence. Run the full gate by hand on the final head and cite it.

**7. "WITHIN THE LIMITS" can be printed with every "must" missed.** Certain.
- Where: `xtask/src/bench.rs`, `judge` and `compare`.
- What: only `ratio`, `stop` and missing figures are red. A missed "must" is a note, with exit code 0. This is documented, but the last line misleads. The targets for Linux memory and for 1.5 s after W28 are only in comments. The step `bench records` checks that page and records agree; it is green with no product record at all.
- Repair: print "N musts missed" in the last line, and "no product record" in the gate.

**8. The slowest-1% targets do not say "one client", though a finding says they do.** Certain.
- Where: X16 in `findings.md`; `bench/targets.toml`.
- What: the file does not contain the word "client". Eight clients miss the must on the whole drive: 49.4 ms against 40, and 70.0 against 50.
- Repair: add the condition to each row.

**9. W35 changes what a user sees, and `CHANGELOG.md` is silent.** Certain.
- What: errors that are not refusals move from `denied` to `failed` or `unwatched`. Old entries may stay below such a folder. A lister that panics now ends the engine. W38 also made `search --json` fail on a line that is not JSON, unrecorded there.
- Repair: add the lines before W35 is merged.

**10. Some "Done when" clauses are unmet or have no evidence.** Certain that nothing is recorded.
- W36: a fresh reader answering ten questions. No trace.
- W25 and W43: timings on the real trees. The table says so for both.
- W34: `w34.md` still says the nightly job "has not run yet". It ran red, then green.
- W24 and W37 have reports but no evidence file.
- Repair: one line for each.

**11. A tag was made against the owner's decision 12.** Certain.
- What: `history/phase-3-w24a-prototype` is public. Decision 12 says no more are made. Pull request 10 mentions it; no decision row does. The records cite a commit that the squashed branch does not contain, so the tag is needed.
- Repair: a decision row. Do not delete the tag.

**12. Smaller errors.** Certain.
- `README.md` links its memory figures to `plan.md`, which no longer has them.
- `docs/architecture.md` does not list `pool.rs`.
- X18 says packing costs 4.6 to 9.8 bytes on every tree. The records give 1.8 to 10.4. The conclusion holds.
- Rule tests skip any folder named `target` or `private` at any depth. No tracked folder has such a name today.

## The most likely disappointment in a month

The owner merges and finds a tool that uses as much memory and searches as slowly as before. About 1,500 lines of blocks and a pool sit beside the engine, unused. The hard parts are all ahead: the boundary, shadow mode, the switch, snapshots. The memory target is the likeliest miss. After two million changes on `C:\Code` the index alone holds 82.6 bytes per entry, against 80 for the whole engine.

## Decisions by the run that the owner should read first

| K | Decision | Why look |
|---|---|---|
| K80 | Shadow mode compares only a part on `C:\Code` | Narrows Gate B, which stands in for the owner's own stop |
| K79 | Own pool kept; slowest 1% judged with one client for now | Narrows decision 7 after a miss with eight clients |
| K60, K61 | No packing after the scan; a new trigger later | Overturns the plan's rule; the trigger was never measured |
| K74 | An entry without its folder ends the engine | With X25, a name like `a:b` on Windows could stop it once blocks are used |
| K70, K69 | At most 64 words; a search stops after 5 s | New errors a user can meet; both numbers are chosen |
| K95, K96 | Passing errors keep old entries, named as such | Changes the meaning of `denied`, `failed` and `unwatched` |
| K57 | A folder moved during `kojast index` can be missed while the index says `complete` | A known false `complete`, against the first goal |
| K77 | The core may use `serde` | Narrows decision 8 |

None is irreversible. K80, K79 and K77 change terms the owner had set, so they need an explicit yes.

## Looked at and found sound

- **Faulted rules.** The four named tests exist. A renamed test runs nothing, exits 0 and turns the step red. A failed build is red. A test compares the features in `Cargo.toml` with the gate's list.
- **Rule tests.** Exact file lists catch a file that moved. Empty input is guarded in the main scans. All long test names cited in the main documents exist, except X29's, which comes with W35.
- **Prototype figures.** Bytes per entry (54.9, 55.3, 45.9, 57.9) and slowest medians (2.10, 6.98, 3.62, 25.0 ms) agree between records, report, note and tracker.
- **Older figures.** Linux scan and memory, the whole-drive scans, 72 ms for one command, the bursts, the recovery and the first prototype repeat match their raw logs.
- **Targets.** No "must" was loosened in number. The stop rule in the file is stricter than Gate B's text.
- **Findings sampled in the tree.** D12, D19, C12, C14, C19, X1, X5, X7, X13 and X21 are fixed as stated.
- **Linux after 05:08.** `w35.md`, `w43.md` and `w44.md` say plainly what did not run. The full gate later passed on hosted Linux for W35 and W43.
- **Hygiene.** `main` was not touched. No attribution lines, home-folder paths or host names were found. One squashed commit per pull request.

## Not covered

- Product code, and whether the tests assert the right things.
- Running any check: the gate was judged by reading.
- The bench scripts line by line, and the second reviewers' own reports.
- Every row of `findings.md` and `bench/RESULTS.md`; only samples were checked.
- W44's full Linux run, which had not ended.
