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

## 1. Verdict of the tool trials

**No existing tool is a good enough base to join. Start a new project, and reuse MIT-licensed parts and the design lessons below.**

| Tool | Licence | Why not build on it |
|---|---|---|
| goz 0.9.0 (Rust, Windows) | MIT | Best engineered core, but NTFS assumptions run through it, it saves no index, and its scan was the slowest measured |
| anything 0.8.3 (HrshD1eux, Rust, three platforms) | GPL-3.0 | Fastest Windows scan, but highest memory; macOS and Linux are a thin single-threaded walk; service exposes all filenames and file contents to any user |
| Anything 0.2.0 (PierrunoYT, Rust) | GPL-3.0 | Single-process desktop app; no daemon, CLI or live updates outside Windows [code] |
| Lertaro 5.15 (C#, Windows) | MIT | A launcher and file-dialog companion more than an Everything clone; not run here because even its portable build installs a SYSTEM service |
| FSearch 0.3.3 (C/GTK3, Linux) | GPL-2.0 | Linux only; one allocation per entry; slow index build |
| EverythingX 1.3.0 (Go, macOS/Linux) | MIT | SQLite index of full paths: 627 MB on disk for 1.1M entries, token search instead of substring |
| Cardinal, Lokii (Rust, macOS) | MIT | macOS only; could not be run (no Mac). Lokii is the better back-end reference |

GPL caution: anything, Anything, FSearch and Kerything are GPL. Their ideas are free to use; copying their code would put this project under the GPL.

## 3. The development machine as one data point

The owner's own Everything usage (run history, settings, exclusion list) was read on 2026-12-28 and is kept outside the repository. What it implies for the product, stated without the personal detail [measured, one user]:

- An exclusion list for developer folders (`node_modules`, `.git`, build output, package caches) removed 57% of entries on this machine: 2.68M down to 1.15M. Such rules should not be the default at index time, since omission is what makes a file unfindable; the design applies ignore rules at query time instead (`architecture.md`, decision 10).
- Run history exists and is already a ranking signal; Everything does not use it to order results.
- The index is reached through a taskbar front end, so an IPC that existing front ends can use matters.
- Size sort and date sort must be instant; regex and the advanced toggles were unused and can come later.
- Use was light: on average under one opened item a day over five years.

### Shape of the file names on this machine

[measured] on the 1,146,498 entries of the installed index (`bench/corpus_stats.py`).

| Property | Value |
|---|---|
| Name length, UTF-8 | mean 21.3 bytes, median 17, p99 88, max 234 |
| Name length, UTF-16 | mean 42.6 bytes (twice UTF-8) |
| Full path length | mean 105.7 bytes |
| Non-ASCII names | 0.03% |
| Distinct names | 42.5% of entries, holding 49.8% of name bytes |
| Distinct after case folding | 483,236 against 486,757: folding saves under 1% |
| Depth | mean 9, max 19 |
| Children per folder | median 2, p99 91, max 10,051 |
| Extensions | 3,542 distinct; the top 10 cover 57% of files |
| Sizes | 4 files over 4 GiB; 30,771 empty |

Layout arithmetic from these numbers [estimate]:

| Design | Bytes per entry |
|---|---|
| Full paths stored | 119 |
| Each name stored once per entry, parent index, 40-bit size, 32-bit time | 39 |
| Names deduplicated | 28 |
| Each pre-sorted order | +4 |

With three sort orders that is 40 to 51 bytes per entry, before the file-ID map, child lists and hash tables that live updates need. **A target of 50 to 60 bytes per entry is realistic, against 89 to 149 measured for every existing tool.** That is the "less memory" claim, and it holds only if names are stored once, in UTF-8, without a second folded copy.

The prototype has since measured 35.4 bytes per entry for a static index (section 2). It beats the arithmetic by numbering entries in name order, which removes the per-entry name column and the name-order array.

## 5. Targets that would beat everything measured

[estimate] on this machine and disk.

| Measure | Best measured today | Target |
|---|---|---|
| Bytes per entry, private | 85 to 94 (Everything) | 50 to 60 |
| First index, Windows, 2.7M entries | 3.7 s (anything, incomplete) | under 5 s with entry-count parity |
| Restart from saved index | 1.2 s (Everything 1.5) | under 1 s |
| First index, Linux, 1.1M entries | 36.9 s cold, 2.9 s warm (plocate) | under 10 s cold, under 2 s warm |
| Engine time, selective query | 3.9 ms (goz) | under 10 ms at 2.7M entries |
| Query round trip from a client that stays open, 1.17M entries, first 100 rows by name | Everything 1.4: 17.6 ms `kernel32`, 13.9 ms `e`, 15.8 ms no match (section 2, all queries) | no slower on any standard query |
| Live update visible | not timed on Windows (goz polls the journal every 50 ms [code]); 4.6 s on Linux (EverythingX) | under 1 s on all three |

## 5a. Product direction

Decided by the project owner on 2026-12-28.

- **Name:** Kojast, Persian for "where is it?". Free on crates.io and without a notable GitHub project on that date; trademarks, domains and package managers were not checked.
- **Pitch:** Everything, on every OS, with an index you can trust. After the user-needs research the weight is on the last clause: complete, current, and explicit about what it cannot see, for people and for AI agents alike.
- **Speed and memory need only be near Everything's.** The reasons to exist are reliability, the same tool on three systems, live updates, large-file and disk-use views, and platform-specific integrations.
- **Audience:** Linux and macOS users with no equivalent; people working across systems; programs that want an index to query; anyone wanting an open, auditable tool. On Windows alone Everything already serves well.
- Design, engineering rules and the verification plan are in `architecture.md`, `engineering.md` and `verification.md`.

## 5b. User feedback on Everything

All [claimed]: what users and the developer wrote (voidtools forum, Hacker News, GitHub), read on 2026-12-28. Reddit and AlternativeTo could not be retrieved. Sources and counts are in `research_notes/Kojast user needs and scale/everything_feedback.md`.

- **Valued:** as-you-type results, an index current within moments, complete results, plain sorting with no web results, a hotkey, small footprint.
- **Complaints:** content search, network, cloud, exFAT and removable volumes, offline shares wiped on rescan, blocked drive ejection, memory on very large indexes, all filenames visible to all users.
- **Demand:** tags and properties, taskbar, launcher and file-dialog integration, a CLI, searching archives, dark mode, Linux and macOS.
- **On Linux and macOS:** people miss live updates, file actions on results (drag, rename, move), no rescan wait at launch and Everything-like syntax.
- **Status:** Everything 1.5 went beta on 2026-10-06, after an alpha from March 2021.
- **Trust incidents:** code-signing certificate abused (May 2025), CVE-2025-12683 (service pipe open to all local users), Mimic ransomware using Everything's API.

## 5c. AI agents as users

All [claimed]: web and repository research on 2026-12-28, nothing run. Sources, confidence marks and gaps are in `research_notes/Kojast user needs and scale/agent_perspective.md`.

- **Current practice:** terminal agents mostly search live (ripgrep, find, glob), newest first, with result caps (50 to 100 where stated) and a search subagent. Cursor built a local regex index because `rg` can exceed 15 s in large monorepos.
- **Cost:** in one 300-run study, reading and searching took 56% of tool turns and 47% of tokens. No source isolates filename discovery.
- **Failures seen:** search timeouts on large ignored trees, one of them reported as "no files found"; hangs on Windows.
- **Existing tools:** the reference filesystem MCP server walks live, with no result limit and a 100,000-entry cap that errors. Everything wrappers are small (375 stars at most). None found offers "changed since" or per-client scoping.
- **Interface lessons:** counts and summaries before rows, small caps with a cursor, errors that say how to fix the query, ignore rules as a query-time switch, never an ambiguous empty result. CLI costs less context than MCP, and MCP does not paginate tool results.
- **Safety:** file names are a demonstrated prompt-injection channel; agent sandboxes limit writes more than reads, and local MCP servers run outside them.
- **Not validated:** no requirement above has been tested with a real agent.

## 5d. Findings from the user-needs research

Full report: `reports/Kojast user needs and scale.md`; notes in `research_notes/Kojast user needs and scale/`. Figures marked with a dagger there were seen only in search summaries. The design consequences are applied in `architecture.md` and `verification.md`.

- **Plain mode on Windows reaches almost everything, in about 20 s once the drive has been read recently** [measured, five runs in a row, 2026-12-29]: `kojast index` without admin on the whole system drive took a median of 21.5 s (19.4 to 44.3 s) to walk and save. The first run was the slowest, 44.3 s; the other four took 19.4 to 23.0 s. About 2 to 4 s of each run was saving. It found a median of 2,681,482 entries (2,681,476 to 2,681,487), was refused at 105 folders every time, and no entry failed. What lies below a refused folder is unknown.
  - Machine state: on mains, 2.7 to 3.2 GiB of RAM free, Defender real-time protection on, little other load. The file cache cannot be dropped without admin, so its state before the first run is unknown and **there is no cold figure**: after a restart it may be slower than 44 s. One machine, one drive.
  - Raw file: `bench/results/raw/w6a-plain-walk-windows-2026-12-29.log`; script: `bench/windows/plain_walk.ps1`.
  - Earlier single run, different walker, 2026-12-28: 149 s, 2,656,154 entries, also 105 refused folders. Why it was slower was not looked into; do not use it as Kojast's figure.
  - Everything 1.4 counted 2,682,619 entries on the same drive a day earlier (section 2). Not a like-for-like comparison: another day, and hard links and links may be counted differently. The installed Everything has an exclusion list and `es.exe` has no count switch, so no count was taken on the day.
- **The unprivileged journal call works without admin but carries no names** [measured, undocumented call]: 204,600 records, file and parent ids only. Enough to know which folders to re-list after downtime.
- **A recursive watch reports names from folders the user cannot list** [measured]: 174 of 180 events under `C:\Windows`. The index must drop events for folders it could not list, or it will differ from a fresh walk.
- These three were measured under a filtered administrator account (not elevated; the Administrators group is present for deny only [measured, 2026-12-29]); repeat under a true standard account.
- **Names are not always valid Unicode** on NTFS or Linux, so "stored in UTF-8" was wrong; store lossless bytes.
- **macOS 27.3 steers users from Full Disk Access to per-folder grants**, which background daemons normally cannot hold [claimed]. Needs a real Mac.
- **Scale:** no population data newer than 2009. Reported Everything indexes reach 4.7M, 6.7M and about 100M entries, with trouble during mass updates at the top [claimed]. Tiers adopted: budgets at 10M, usable at 30M, no silent loss at 100M [estimate].
- **Private memory is the wrong measure for a mapped index**; count private plus mapped.
- **How people search** [claimed, studies from 2003 to 2015]: search is 4 to 15% of retrievals for ordinary users and about half for a small group; queries average 1.6 words; typed operators are rare; date sort is preferred.
- **What users praise in Everything:** as-you-type results, a live index, complete results, plain ordering. **What they complain about:** offline and network volumes losing entries, blocked ejection, disk writes, memory at very large sizes, names visible to all users.
- **Every platform's built-in search failed quietly**: scope was narrowed to contain cost, and then files that exist could not be found with no explanation.
- **Competitors moved in 2026** [claimed]: Windows Search began matching inside filenames; Raycast says it ships its own filename indexer on Mac and Windows, reading the NTFS file table. "Faster than the built-in search" has an expiry date; Linux coverage, completeness, an open protocol and visible honesty remain distinctive.
- **Agents:** the dangerous failure is a false "nothing found"; needs are status, small capped answers, scope, ignore rules at query time, aggregates and "changed since". None of this is tested with an agent yet.

## 6. Reusable MIT-licensed code

| Source | Part | Use |
|---|---|---|
| Cardinal | `cardinal-syntax` (2,084 lines, no dependencies) | Everything-style query parser |
| Cardinal | `search-cancel`, `query-segmentation` | Cancellation tokens, path-segment matching |
| Lokii | `scanner/macos_bulk.rs`, `platform/fsevents.rs` | macOS crawl and FSEvents, nearly standalone |
| goz | `goz-core` USN and file-layout parsers, no `unsafe` | Windows change-journal parsing; property tests against a naive evaluator as a testing model |

## 7. Not yet known

- Lertaro and Kerything were not run. Nothing was run on macOS.
- FSearch's query latency was not captured.
- Everything's engine time alone. Its round trip without process start is measured (section 2), but that still includes the IPC.
- Why anything indexes 5.2% fewer entries than Everything.
- Cold-boot timings, GUI idle memory for any toolkit, and behaviour at 10M entries.
- Whether Everything's main source will be published (announced May 2025, not done as of December 2026).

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
