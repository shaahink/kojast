# Where the knowledge base went

This file held every result, fact and lesson of phases one and two. On 2026-12-30 it was split, so that each kind of knowledge has one home (W36, `tracker/phase-3/w36b.md`). **Nothing is added here.** The page is kept so that an old reference, such as "`docs/knowledge.md` 5g", can be followed.

| Former section | Now in |
|---|---|
| Opening: the marks, the test machine | `docs/lessons.md` (marks); `bench/RESULTS.md`, "Before the records" (machine) |
| 1. Verdict of the tool trials | `reports/Research before the build, 2026-12.md`, section 1 |
| 2. What was measured | `bench/RESULTS.md`, "Before the records", corrected. New figures: records, through `tools/measure.ps1` |
| 3. The development machine as one data point | the research report, section 3 |
| 4. Lessons by area | `docs/lessons.md`, shortened and corrected |
| 5. Targets that would beat everything measured | deleted: `bench/targets.toml` has the targets |
| 5a. Product direction | `docs/decisions.md`, K1 to K4 |
| 5b. User feedback on Everything | the research report, section 5b |
| 5c. AI agents as users | the research report, section 5c |
| 5d. Findings from the user-needs research | the research report, section 5d; what the systems do also in `docs/platform-facts.md` |
| 5e. Listing tools as an oracle | `docs/platform-facts.md`, "Listing tools" |
| 5f. What inotify really does | `docs/platform-facts.md`, "Linux and inotify" |
| 5g. What ReadDirectoryChangesW really does | `docs/platform-facts.md`, "Windows and `ReadDirectoryChangesW`" |
| 5h. Files and folders in general | `docs/platform-facts.md`, "Files and folders in general" |
| 5i. GitHub's hosted runners | `docs/platform-facts.md`, "Hosted runners" |
| 5j. Pipes, sockets and held files | `docs/platform-facts.md`, "Pipes, sockets and held files" |
| 6. Reusable MIT-licensed code | the research report, section 6 |
| 7. Not yet known | the research report, section 7 |
| 8. Where the evidence is | below |

**Still below, until it is moved:**

## 8. Where the evidence is

| What | Where |
|---|---|
| Literature and web research report | `reports/Everything search open source alternative.md` |
| Notes behind that report | `research_notes/Everything search open source alternative/` |
| Source-reading notes per tool | `research_notes/Hands-on tool trials/` |
| Windows results log | `bench/results/windows-2026-12-28.log` |
| Linux results log | `bench/results/linux-2026-12-28.log` |
| Everything's query round trips: script and raw output | `bench/windows/everything_ipc.py`, `bench/results/raw/w9-everything-ipc-windows-2026-12-29.log` |
| Kojast's engine: scripts for `C:\Code` beside Everything, a whole drive, and Linux; raw output | `bench/common.py`, `bench/windows/kojast_vs_everything.py`, `bench/windows/kojast_whole_drive.py`, `bench/linux/kojast_engine.sh`; `bench/results/raw/engine-w*` |
| Windows elevated benchmark script | `bench/windows/elevated_bench.ps1` |
| Linux scripts and image | `bench/linux/` (`Dockerfile`, `make_corpus.py`, `baseline.sh`, `tools.sh`, `followup.sh`) |
| Name statistics script | `bench/corpus_stats.py` |
| Layout prototype and its results | `spikes/layout/`, `bench/results/layout-spike-2026-12-28.log` |

The project folder was renamed from `instant-file-search` to `kojast` on 2026-12-28; the Docker names keep the old `ifs-` prefix.

Outside this folder: Docker volumes `ifs-corpus` (the recreated file tree, names only, no content) and `ifs-build`, and images `ifs-bench:base` and `ifs-bench:tools`. They are kept so our own tool can be measured against the same tree.

Three estimates in the earlier research report are now replaced by measurements: Windows first index (it said 1 to 5 s per million; measured 3.4 s for 2.5M with a raw read, 14 to 48 s for the others), Linux walk (it said 0.2 to 2 s warm; measured 0.6 s), and bytes per entry (it said 50 to 60; the name statistics support that).
