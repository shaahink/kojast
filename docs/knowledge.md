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

## Where the evidence is

- **Web and literature research:** `reports/Everything search open source alternative.md`, its notes in `research_notes/Everything search open source alternative/`; notes per tool from reading sources in `research_notes/Hands-on tool trials/`.
- **Logs of the tool trials:** `bench/results/windows-2026-12-28.log` (script `bench/windows/elevated_bench.ps1`), `bench/results/linux-2026-12-28.log` (`bench/linux/`). Everything's round trips: `bench/windows/everything_ipc.py`. Names: `bench/corpus_stats.py`.
- **Kojast's engine:** `tools/measure.ps1`; records and logs in `bench/results/raw/`. **First prototype:** `spikes/layout/`, `bench/results/layout-spike-2026-12-28.log`.
- **Outside this folder:** Docker volumes `ifs-corpus` (the recreated file tree, names only) and `ifs-build`, images `ifs-bench:base` and `ifs-bench:tools`, kept to measure against the same tree. The `ifs-` prefix is from the folder's name before 2026-12-28, `instant-file-search`.
- **Estimates of the first research report since measured:** a first index on Windows (said 1 to 5 s per million; 3.4 s for 2.5 million with a raw read, 14 to 48 s for the others) and a warm walk on Linux (said 0.2 to 2 s; 0.6 s). Its 50 to 60 bytes per entry was backed by arithmetic only.
