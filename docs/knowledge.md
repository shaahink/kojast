# Knowledge base: Kojast

Everything learned so far, kept in one place so each later step can reuse it. Add to this file after every research or build step; correct entries that turn out wrong instead of appending contradictions.

Last updated 2026-12-29. Each fact is marked by how it was obtained:

- **[measured]** run on this machine on 2026-12-28, single run unless stated, so treat differences under about 20% as noise
- **[code]** read from a tool's source, not run
- **[claimed]** stated by a vendor or project author, not checked
- **[estimate]** arithmetic or judgement

Test machine: i7-1185G7 (4 cores, 8 threads), 15.7 GB RAM, one NVMe NTFS volume C: (455 GB), Windows 11. Linux tests ran in Docker Desktop's WSL2 VM (kernel 6.6, 8 vCPU, 7.8 GB) on an ext4 volume.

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

## 2. What was measured

### Windows: full C: drive, 2.68 million entries

| | Everything 1.4.1.1032 | Everything 1.5.0.1427b | anything 0.8.3 | goz 0.9.0 |
|---|---|---|---|---|
| Entries indexed | 2,682,619 | 2,683,514 | 2,543,063 | 2,684,497 to 2,707,255 |
| First index ready | 26.1 s | 14.4 s | 3.7 s | 47.9 s one-shot, 90.3 s as daemon |
| Restart with saved index | 1.5 s | 1.2 s | not measured | same as first index (saves nothing) |
| Private memory, idle | 229 to 250 MB | 240 to 244 MB | 380 MB | 273 to 285 MB |
| Bytes per entry | 85 to 93 | 89 to 94 | 149 | 101 to 105 |
| Saved index on disk | 111 MB (41.5 B/entry) | 93 MB (34.6 B/entry) | 192 MB (75 B/entry) | none |
| Scan method | not documented | not documented | raw `$MFT` read | `FSCTL_QUERY_FILE_LAYOUT` |

All [measured]. Notes that change how to read the table:

- **anything indexed 139,556 fewer entries (5.2%) than Everything.** The cause was not isolated; hard links and undisclosed built-in exclusions [code] are the likely ones. A fast scan that misses entries is not a win.
- **goz reported drift within eight minutes** on a busy disk: 76,678 placeholders, 2,331 unreconciled hard-link changes, 484 stale slots. Its status output still showed pending work 7.6 minutes after start.
- **Working set is misleading.** goz trimmed its working set to 95 MB while holding 273 MB private. Lertaro empties its working set after 3 s idle [code].
- **Self-reported memory is misleading.** anything reported 329 MB against 380 MB private on Windows, and 58.7 MB against 251 MB resident on Linux.
- **Peak memory is driven by results, not the index.** Both Everything versions peaked at 850 to 878 MB paged while exporting every path and running sorted queries, about 3.5 times their idle size.
- The installed Everything (with the exclusion list, 1,146,042 entries) uses 120.9 MB private, 105 bytes per entry, and a 45 MB database.

Raw `$MFT` reading: the table is 3.28 GB (1 KB records, about 3.44M records, 78% in use). anything read and parsed it in 3.4 s, roughly 1 GB/s and 750,000 entries/s. That is 4 times faster than Everything 1.5's first build and 14 times faster than goz's ioctl pass on the same disk.

### Query times on Windows

| Query | Everything 1.5, `es.exe` round trip | anything, engine-reported | goz, "first page" via CLI |
|---|---|---|---|
| `kernel32` | 101 ms | 37 ms | 59 ms |
| `e` | 103 ms | 101 ms | 204 ms |
| `ext:dll` | 80 ms | 30 ms | 191 ms |
| `*.dll` | 86 ms | 113 ms | 101 ms |
| regex `^test.*\.py$` | 229 ms | 74 ms | 181 ms |
| no match | 105 ms | 40 ms | 123 ms |

All [measured], but **these columns are not comparable with each other.** Everything's figure is a whole `es.exe` process run, most of it process start: from a client that stays open, the installed 1.4 answers most of these queries in 6 to 35 ms, IPC included, on a smaller index (next heading). goz's in-process engine answered `kernel32` in 3.9 ms; the same query through its CLI took 59 ms to the first page and 176 ms wall. The machine was also visibly loaded during the goz daemon run. The only safe conclusions: all three engines answer well inside a keystroke interval at 2.7M entries, and client overhead dominates what a user of the CLI sees.

### Everything's query round trip: the numbers to match

[measured] on 2026-12-29 with `bench/windows/everything_ipc.py`; median of 10 runs after one warm-up, milliseconds of wall time. Installed Everything 1.4.1.1032 with its exclusion list, 1,169,850 entries, all on C:. Raw output with every timing: `bench/results/raw/w9-everything-ipc-windows-2026-12-29.log`.

**These are query round trips over IPC from a long-lived client, not engine times.** Each covers the request, the search and sort, and copying the reply, with names and paths, into the client. No process start is in them. Compare Kojast with them the same way: a client that stays open, the same tree.

| Query | Results | Order | First 100, median | Full reply, median |
|---|---|---|---|---|
| `kernel32` | 55 | default | 19.4 ms | 20.1 ms |
| `kernel32` | 55 | name | 17.6 ms | 16.6 ms |
| `kernel32` | 55 | size, descending | 22.9 ms | 23.0 ms |
| `e` | 774,627 | default | 13.5 ms | 510.5 ms |
| `e` | 774,627 | name | 13.9 ms | 511.7 ms |
| `e` | 774,627 | size, descending | 21.3 ms | 747.5 ms |
| `test` | 32,011 | default | 24.8 ms | 43.7 ms |
| `test` | 32,011 | name | 20.8 ms | 41.7 ms |
| `test` | 32,011 | size, descending | 27.4 ms | 52.4 ms |
| `ext:dll` | 91,900 | default | 5.9 ms | 62.1 ms |
| `ext:dll` | 91,900 | name | 5.9 ms | 58.8 ms |
| `ext:dll` | 91,900 | size, descending | 11.5 ms | 83.5 ms |
| `startwith:readme` | 2,508 | default | 7.1 ms | 7.3 ms |
| `startwith:readme` | 2,508 | name | 6.0 ms | 7.2 ms |
| `startwith:readme` | 2,508 | size, descending | 10.2 ms | 11.5 ms |
| `*.dll` | 91,900 | default | 6.9 ms | 61.3 ms |
| `*.dll` | 91,900 | name | 6.7 ms | 65.7 ms |
| `*.dll` | 91,900 | size, descending | 12.1 ms | 83.0 ms |
| `regex:^test.*\.py$` | 7,077 | default | 31.4 ms | 34.4 ms |
| `regex:^test.*\.py$` | 7,077 | name | 35.1 ms | 35.9 ms |
| `regex:^test.*\.py$` | 7,077 | size, descending | 41.5 ms | 54.8 ms |
| `windows\system32` | 30,369 | default | 100.7 ms | 117.8 ms |
| `windows\system32` | 30,369 | name | 101.8 ms | 117.1 ms |
| `windows\system32` | 30,369 | size, descending | 123.8 ms | 144.7 ms |
| `zzqqxxyyzz` | 0 | default | 15.8 ms | 15.8 ms |
| `zzqqxxyyzz` | 0 | name | 15.8 ms | 16.2 ms |
| `zzqqxxyyzz` | 0 | size, descending | 21.9 ms | 21.6 ms |

- "First 100" asks for 100 rows and also gets the total count. "Full reply" asks for every row. No limit was hit, even at 774,627 rows.
- **"Default" and "name" are the same request.** The library's default order is name, ascending, so the two rows show the noise between two sets of ten. Everything reports fast sort for name and for size.
- How far to trust them: an earlier run of the same script the same night, with a light polling loop of ours probably still running, gave medians mostly within 15%, but up to 40% higher in single cases (`bench/results/raw/w9-everything-ipc-windows-2026-12-29-earlier-run.log`). Do not read a small difference as real.
- An empty search, which matches everything, took about 7 ms for the first 100, and the fastest query, `ext:dll`, 5.9 ms, so fixed costs (request, reply, thread start) are at most about 6 ms.
- The slowest first page is the path term, at about 101 ms, not the single letter (about 14 ms). Size order added 4 to 8 ms to most first pages and about 22 ms to the path term.
- The size of the reply dominates the full times: about half a second for `e` by name, three quarters by size.
- Repeating one query was no faster than alternating it with others, so these are not answers from a cache [measured, informal check, not in the raw file].
- For every query and order the total equalled the number of rows `es.exe` printed, and the first 100 paths were the same in the same order.
- Not measured: date order, the 2.7M-entry index without exclusions, Everything 1.5, and the first query after idle.

### Kojast's week-one engine against Everything, on one folder

[measured] on 2026-12-29 on mains with `bench/windows/kojast_vs_everything.py`, root `C:\Code`, one session, both programs alive; medians of 10 runs after one warm-up. Raw output: `bench/results/raw/engine-w10-windows-2026-12-29.log`. An earlier run on battery, with the script before its corrections, is `kojast-vs-everything-engine-windows-2026-12-29.log`. How it was measured, an independent review and the response: `reports/Engine comparison 2026-12-29/`.

**This is the skeleton with its naive index, the starting line of phase two, not a figure for the product.** The two do not hold the same entries: Kojast 638,835 under the root, Everything 102,328 of them (its exclusion list leaves out the rest) and 1,193,242 in all.

| | Kojast, week one | Everything 1.4 |
|---|---|---|
| A search with no match, whole answer | 259 ms | 14 ms over all it holds, 10 ms limited to the root |
| A selective name (`cargo.toml`), first byte | 282 ms | first 100 rows: 15 ms, 14 ms in the root |
| `e`, first byte and whole answer | 314 ms and 929 ms (478,287 rows) | first 100: 13 ms; all 788,721 rows: 511 ms |
| The empty search, whole answer | 1,197 ms (638,835 rows) | all rows: 802 ms |
| First scan of the root in `watch` | 45.9 s | not comparable: it reads the volume through its service |
| The same folder by `kojast index` | 3.5 and 3.8 s, a 97 MB file | |
| One command for one search | 5.3 to 5.5 s (`kojast search`, loads the file) | 0.26 to 0.38 s (`es.exe`) |
| Private memory after the scan | 156 MB, 255 bytes per entry | 123 MB, 108 bytes per entry |
| Private memory after the questions | 320 MB, 302 MB at the end | 119 MB |
| A new file: until the index has it | 3.7 ms made, 1.5 ms removed | |
| A new file: until a search returns it | 220 ms made, 230 ms removed | 201 ms made, 329 ms removed; single runs from 9 to 1,013 ms |

- **Kojast's search time does not depend on what is typed:** 248 to 314 ms to the first byte for all twelve searches. It is one pass over every entry.
- **Counts agree where both look.** After Everything's exclusions are applied to Kojast's answers, ten of twelve searches have equal counts. `package json` gives 0 against 153, because Kojast reads a space as a character. The empty search has 20 more in Kojast, all of them second names of hard-linked files, which Everything 1.4 does not hold.
- **Everything looks at the disk about once a second:** its time to return a change is spread evenly from 9 to 1,013 ms. Kojast has a change in its index within 5 ms; its 220 ms is the time of one search.
- **Mains against battery made little difference here:** no match 259 against 297 ms, first scan 45.9 against 51.2 s (and 40.5 s in an unsaved run before that).
- The machine was not quite idle at the start: a background download used most of one core in the 10 s sample before the run.
- **The first scan in `watch` took 86.8 s, not 46 s, when started straight after five minutes of builds and a container run**, and 46.4 s again in the next run [measured, `engine-w11-windows-2026-12-29-right-after-the-gate.log` and `engine-w11-windows-2026-12-29.log`]. The likely cause is that the folder's details had left the system's file cache [estimate]. So this scan costs about twice as much when the cache is cold, and a scan time means nothing without the state of the cache.
- **Since 2026-12-29 (W12) a space means "and" and an answer is cut to 100 rows with the total given.** `package json` then has 153 matches after exclusions, as Everything has, and the whole answer for `e` takes 300 ms, the time of the pass, where sending all 479,663 rows took 929 ms [measured, `engine-w12-windows-2026-12-29.log`].
- **Without the copy of the map and without a new string per name (W13), a search takes about 56 ms where it took about 290**, some 90 ns per entry [informal measurement, 2026-12-29, 641,647 entries, single runs after builds, no raw file]. The strings were about 105 ms of it, the copy and its freeing about 125 ms. How the remaining 90 ns divide between walking the map, finding the last part of the path and comparing was not measured.
- **The private memory that stayed after searches was the copy of the map:** without it, 156 MiB after the scan and 157 after a request for all rows, against 213 before [informal measurement, the same runs].
- **Output in small pieces was two thirds of the time of a large answer:** all rows, 98 MB, took 1,075 ms, and 356 ms through a buffer of 256 KB [informal measurement, the same runs, read by a Python client].
- **Since W13 (2026-12-29) a search of the naive map takes 47 to 73 ms on 641,344 entries, 62 ms without a match, and memory stays at 158 MB after any series of searches** [measured, `engine-w13-windows-2026-12-29.log`]. Three changes did it: no new string per name, no copy of the map per search, one large output buffer. That is about 97 ns per entry held, against about 16 ns for Everything over the entries it holds, IPC included. The map is not tuned further.
- **The first scan in `watch` takes about 7 s instead of about 38 (W14)**, with eight listers and the details taken from the folder listing: 7.2, 7.5, 6.5 and 6.5 s, against 37.8 s for the code before, run in between [informal measurement, 2026-12-29, 641,996 entries, warm file cache, no raw file]. `kojast index` took 4.0 to 4.6 s and had the same number of entries each time.
- **W14, measured by the orchestrator (2026-12-29, mains, idle machine): first scan 8.2 s for 642,003 entries**, against 38 to 46 s; memory 161 MB after the scan (157 before). An independent reading of the change found two faults in the rules of `live.rs`, both fixed with a test: on Windows a refusal to list a folder could be applied after the edit event that said the folder may be listed again, and stood; and a first scan never ended if the last folder it waited for was deleted before its listing came. Lesson (code): a rule about names in a folder says nothing about events on the folder itself, and a bounded hand-over makes an old window wide. Lesson (method): the tests, 60 churn seeds on two systems and the worker's own argument were all green with both faults present; a reader asked to build a failing sequence found them in minutes.
- **What the listing said was right for all but one of 553,090 files** of that folder, compared with asking for each by path: no wrong size, one wrong time, of a file with several hard links; 103,271 files have those [informal measurement, 2026-12-29, one run]. Earlier scans had asked for every file and so may have put old details right.
- **A view that hides build and package folders (W19) leaves 429 of 9,544 matches for `readme`**, where the owner's exclusion list leaves 421, all of them among the 429; of all 641,806 entries it leaves 103,710. It adds about 30 ms to a search that takes about 60, and hides nothing from the index [informal measurement, 2026-12-29, no raw file].
- **After a gate run, Docker's Linux machine held 4.1 GB of this machine's 15.7 GB**, and a measurement started then was stopped for want of memory. Telling it to drop its file cache gave 2.5 GB back within 20 s [measured]. Do that before any measurement that follows work in the container.
- **The same search on unchanged code gave 259, 297, 309 and 323 ms in four runs** (mains, battery, mains, mains straight after builds). Treat a difference under a fifth between two runs as noise.

### Kojast's engine on three trees, with bursts and questions during the scan (W15)

[measured] on 2026-12-29, the naive index after W14, one run each, medians of 10 searches. Raw files: `bench/results/raw/engine-w15-windows-2026-12-29.log`, `engine-w15-linux-2026-12-29.log`, `engine-w15-whole-drive-2026-12-29.log`. Windows on mains, not elevated. Linux is the corpus volume in the container, ordinary user, 8 processors. File cache warmed for the first two, not for the whole drive.

| | Windows, `C:\Code` | Linux, `ifs-corpus` | Windows, whole `C:\` |
|---|---|---|---|
| Entries | 642,035 | 1,146,500 | 2,707,988 |
| First scan in `watch` | 5.7 s | 10.4 s | 49.2 s |
| Folders refused, entries failed, folders unwatched | 0, 0, 0 | 0, 0, 0 | 105, 0, 0 |
| No match, whole answer | 60.6 ms | 111.0 ms | 329.2 ms |
| Memory after the scan (Windows private, Linux anonymous) | 162 MB, 265 bytes per entry | 364 MB, 333 | 725 MB, 281 |
| after the questions | 163 MB, 266 | 364 MB, 333 | 725 MB |
| after the burst | 172 MB, 280 | 369 MB, 338 | not made |
| 20,000 files made: the making; right after the last change | 9.5 s; 3.2 s | 1.0 s; 0.1 s | |
| the same files removed | 3.8 s; 0.1 s | 0.5 s; 0.1 s | |
| Events applied for the burst; losses | 80,018; 0 | 80,014; 0 | |

- **Everything on the same kind of burst:** right 0.7 s after the last file was made and 1.0 s after the last was removed. On Windows Kojast needed 3.2 s after the making: the first question waited those 3 s for its answer, behind the events that stood before it in the same queue [read in the code]. On Linux it kept up.
- **Every answer during the first scan said `partial` with the reason `scanning`:** 12 of 12 on Windows, 20 of 20 on Linux, asked every second. The first after the scan said `complete` with every entry.
- **Path by path, all twelve searches have the same matches in Kojast and Everything** once Everything's exclusions are applied. The empty search has 20 more in Kojast, all of them files with several hard links. On Linux all twelve counts equal those of a separate walk of the tree.
- **Watches on Linux:** 144,743 held, one per folder, of 1,048,576 allowed. With 10,000 allowed, 134,743 folders went unwatched, and the index still had every entry and said `partial`, `degraded`. That answer names every unwatched folder: 21.5 MB for a search with no match, 198 ms instead of 111. Every folder gives the reason "No space left on device", the system's words for the watch limit. Since W16 an answer counts them all and names ten.
- **A low watch limit can be tried without root:** `unshare --user --map-root-user`, then write to `/proc/sys/user/max_inotify_watches`. In Docker that needs `seccomp=unconfined` and `systempaths=unconfined`, but no capability.
- **The first scan of `C:\Code` took 5.7 s here and 8.2 s after W14, on the same engine code.** Single scan times differ by more than the fifth seen between searches.
- **The raw files hold a second run of each, by the orchestrator; the table above is the worker's first.** The second gave: `C:\Code` scan 5.7 s, no match 61.7 ms, right 3.30 s after the making and 0.06 s after the removal (Everything 1.20 and 0.90 s), 162 MB and 171 after the burst; Linux scan 10.7 s, no match 113.6 ms, 0.13 and 0.11 s, 363 and 367 MB; whole drive scan **29.8 s** for 2,708,025 entries against 49.2 s in the first run, when a browser was busy, 725 MB, no match 325 ms. So only the whole-drive scan time differs by more than a few percent, and a scan of a whole drive of 2.7 million entries without admin takes half a minute to under a minute with a warm cache.
- Not measured: a cold file cache, a search while a burst is being made, and a burst large enough to make the feed lose events (Linux keeps 16,384 waiting events here).

### The engine at the close of phase two: asked by a second process, three bursts, a forced loss (W16, W20)

[measured] on 2026-12-29 after 22:00, Windows, on mains, not elevated, the machine left alone, one run each. Raw files: `bench/results/raw/engine-w16-windows-2026-12-29.log`, `recovery-w20-windows-2026-12-29.log`, `engine-w20-whole-drive-2026-12-29.log` and `engine-w20-whole-drive-second-2026-12-29.log`. `C:\Code` had 649,565 entries.

- **One command that asks the running engine takes 72 ms** (`kojast search cargo.toml`, the whole program run, median of 5; `readme` 83 ms). Loading the saved file for the same question takes 5.5 s, and `es.exe` asking Everything 230 ms.
- **From a client that stays connected nothing changed:** no match 60.6 ms, `e` 65.8 ms, first scan 5.8 s, 163 MB after the scan.
- **Memory after a burst grows once.** 163.4 MB after the scan, then 172.3, 173.0 and 173.5 MB after three bursts of 20,000 files made and removed.
- **Since W16 the engine is right later after a burst if it is asked all the time: 6.6, 6.9 and 7.2 s after the last file, where it was 3.3 s.** Then the first question waited 3 s; now each is answered at once and says `behind` (55 answers a burst, none wrong). A question earns the feed as much of the index's time as the question took [read in the code, `inbox.rs`], so questions without pause halve the speed of catching up. [estimate] 55 searches of 65 ms are 3.6 s, which is the difference; no run without the questions was made.
- **Peak working set 326 MB, where it was 188 MB,** during the questions for all rows. Since W16 an answer is made whole in memory before it is written [read in the code, `to_line`, now in `protocol.rs`]; a client on the pipe is bounded at 32 MB, the engine's own input is not.
- **A loss of events, forced:** the engine was held for 7.1 s while 20,000 files were made, and the feed lost events once. It said so 0.34 s after it went on, and was right and said so after 7.8 s; the first scan of that tree took 5.65 s. No answer claimed to be up to date while the index was wrong. Peak working set 239 MB against 165 MB. On Linux the same was tried on a small tree only (8,000 files overflow a queue of 16,384 events; 5,000 do not); there the first status after the engine went on said `live` with nothing pending while the queue was unread, which the engine cannot know.
- **The whole drive: 58.9 s for the first scan, and 29.3 s two minutes later** (2,718,390 entries, 104 folders refused, 730 MB, no match 320 and 309 ms). The difference is the file cache. An answer without a match is 1.4 kB now, 9.8 kB before the lists were bounded.

### The compact index prototype, repeated on a quiet machine (W17)

[measured] on 2026-12-29 after 22:30, `spikes/live-index`, the variant with blocks changed in place; medians of 21 in one process, the total and the first 100 rows. Raw files: `bench/results/raw/compact-index-w17-repeat-2026-12-29.log` and `compact-index-w17-repeat-whole-drive-2026-12-29.log`. The first run, with another build going on, is `compact-index-w17-2026-12-29.log`; the report is `reports/Compact index experiment.md`.

| | `C:\Code`, 649,569 entries: blocks / the product's map | Whole `C:\`, 2,718,395 entries: blocks / map |
|---|---|---|
| Private bytes per entry, built | 40.9 / 235 | 45.2 / 254 |
| after 100,000 scattered changes | 72.0 / 241 | 67.4 / 255 |
| after 500,000 | 78.5 / 263 | 68.8 / 263 |
| after packing all blocks anew | 59.2 | 63.5 |
| No match, ms | 0.21 / 73 | 1.78 / 353 |
| `e`, ms | 1.08 / 70 | 4.63 / 375 |
| `package json`, ms | 0.52 / 74 | 2.11 / 356 |
| The 100 largest, ms | 1.09 / 161 | 3.63 / 1,413 |
| `e`, the 100 largest, with 100,000 changes in, ms | 2.22 / 250 | 8.85 / 936 |
| `e` on one thread, ms | 4.37 | 21.9 |
| A folder moved as one change, ms | 0.22 / 989 | 0.16 / 608 |
| Build from the walk's result, one thread, ms | 210 | 966 |

- **Every question is under 20 ms on all threads, on both trees,** also the one that missed it in the first run (`e` by size on the whole drive after changes: 8.9 ms now, 23 to 25 then). On one thread `e` on the whole drive is over (21.9 ms, by size 28.6).
- **What the engine holds beside the entries, on Windows:** the engine has 163.3 MB where the map alone has 152.8 MB (`C:\Code`, 83,560 folders), and 729.9 against 690.6 MB (whole drive, 363,033 folders): 10.5 and 39.3 MB, so 16 and 14.5 bytes per entry, or 126 and 108 bytes per folder if all of it is counted to the folders.
- **[estimate] So a whole engine on blocks would hold about 57 to 60 bytes per entry at first and 83 to 95 after 500,000 scattered changes,** or 75 to 78 after packing anew. The target of 80 holds only with packing now and then. The growth is room the Windows heap keeps, not the structures (34 to 46 bytes per entry throughout).
- **Linux was not run.** There the engine holds 332 bytes per entry (W15) with a watch for each of 144,743 folders; the map alone was not measured there, so what a folder costs is not known.

### Linux: 1,146,499 entries recreated from the real Windows tree

| Step | Cold cache | Warm cache | Notes |
|---|---|---|---|
| `find` (1 thread, names only) | 39.5 s | 2.1 s | |
| `find` with size and mtime | 53.0 s | 4.2 s | `stat` adds about a third cold, doubles warm |
| `fd` (8 threads) | 6.0 s | 0.61 s | 1 thread warm: 1.78 s |
| plocate `updatedb` | 36.9 s | 2.9 s | 21.1 MB database (18.4 B/entry) |
| FSearch 0.3.3 index | 63.0 s | 8.5 s | 54 MB database (47 B/entry); warm run used 31 s of CPU |
| anything 0.8.3 walk | 108.3 s | 16.3 s | single-threaded |
| EverythingX 1.3.0 index | 136 s | not run | 627 MB database plus 150 MB write-ahead log |

| Tool | Resident memory with index loaded | Live updates observed |
|---|---|---|
| anything daemon | 251 MB, 370 MB after a 20,000-file burst | Works once armed (144,741 inotify watches, one per folder). It reports ready before the watches exist, so a file created in that gap never appeared |
| FSearch GUI (under Xvfb) | 249 MB | Not tested; query timing could not be captured |
| EverythingX daemon | 29 MB (index is on disk) | New file visible after 4.6 s, deletion after 10 s, 20,000-file burst within 10 s; whole-filesystem fanotify worked in a privileged container |

All [measured]. plocate answered `kernel32` in 6 ms, `e` (1.14M matches, count only) in 206 ms and a regex in 162 ms. EverythingX returned 33,991 results for `e` where plocate counts 1,142,706, because it matches tokens, not substrings.

**The gap on Linux is index-build overhead, not the filesystem.** A parallel walk reads the whole tree in 6 s cold and 0.6 s warm. Every indexer tested takes 6 to 23 times longer cold.

### Our own layout prototype

[measured] with `spikes/layout`, a throwaway program: a parallel walk, then the layout from the arithmetic in section 3, then brute-force search. Log: `bench/results/layout-spike-2026-12-28.log`.

| | Linux, the recreated tree | Windows, the code folder |
|---|---|---|
| Entries | 1,146,499 (matches the tree exactly) | 629,186 |
| Walk with size and time, 8 threads | 11.9 s cold, 1.13 s warm | 15.2 s, not elevated, cache state unknown |
| Build the index, one thread | 1.1 to 3.0 s | 0.64 s |
| Index memory, live heap | 40.6 MB, **35.4 bytes per entry** | 19.1 MB, 30.3 bytes per entry |
| Resident memory, whole process | 47.0 MB anonymous, 42 bytes per entry | not read |
| Peak heap while building | 148.6 MB | 68.1 MB |

Everything holds the same 1.15M entries in 120.9 MB private, 105 bytes per entry. The prototype's figure is for a static index: no live-update structures, no folder-id map, no case information for search.

Where the 35.4 bytes go: distinct names 11.0, two offsets per distinct name 3.4, parent 4, size 4, time 4, folder flag 1, size order 4, time order 4.

Engine time for one query on the Linux tree, one thread, median of 15:

| Query | Distinct names matched | Entries | Case-insensitive over original names | Over a lower-cased copy |
|---|---|---|---|---|
| `kernel32` | 18 | 55 | 14.0 ms | 1.9 ms |
| `e` | 342,797 | 761,260 | 31.7 ms | 30.7 ms |
| `test` | 15,465 | 31,077 | 11.9 ms | 3.1 ms |
| ends with `.dll` | 15,530 | 91,882 | 7.8 ms | 3.9 ms |
| starts with `readme` | 119 | 2,275 | 6.8 ms | 1.3 ms |
| no match | 0 | 0 | 1.1 ms | 1.1 ms |

- **A lower-cased name store was up to 8 times faster to search, with no gain on two of seven queries** (single runs; the baseline is the prototype's own hand-written matcher). The case-insensitive method scans for the needle's rarest byte in both cases; on a tree full of hash-like names no byte is rare, so it keeps stopping to compare.
- **The worst case is a one-letter query**, at 31 ms on one thread. It needs parallel chunks to reach a keystroke-safe time.
- First 100 rows with full paths: 0.1 to 0.2 ms in name order. In size order 0.1 to 0.7 ms, except 16 ms for `e`, where the prototype marks 761,260 entries one bit at a time.
- Finding an entry from its folder and name, as a change record needs, took 0.4 to 1.1 microseconds with no extra map.
- The Windows figures for the same queries were 3 to 14 times lower, on 629,186 entries and a name store 2.8 times smaller. They are different trees on different systems, so compare within one tree only.
- With one thread the prototype's walk took 13.9 s warm against 4.2 s for `find`. That is the prototype handing every folder between two threads, not the cost of walking.

### The change journal on this machine

- The NTFS change journal is 32 MB, the Windows default [measured].
- **During compiling it held only 12.5 minutes of history** [measured]: the oldest record was 12.5 minutes old while two Rust builds and Docker were running. goz's author estimates 4.5 MB per hour for ordinary use, about 7 hours [claimed].
- Consequence: journal replay cannot be the only way to catch up. A full rescan must be fast and routine. With a raw `$MFT` read it is, at about 3.4 s here.
- goz and Lertaro both create or enlarge the journal without asking [code]. On this disk goz would have grown it from 32 MB to about 111 MB permanently. The trial used a patched build that does not.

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

## 4. Lessons by area

### Index layout and memory

- Store parent links, never paths. A folder rename then touches one entry [code: goz, Kerything].
- Store names as UTF-8 and intern them; search the distinct names, then fan out to entries [code: goz, Lertaro].
- Do not keep a second lower-cased copy. goz keeps a raw copy only when it differs from the folded one [code]. Folding barely helps deduplication (under 1% here), but it sped search by up to 8 times in single runs [measured], so store names lower-cased with one bit per byte for the original case [estimate: about 1.4 bytes per entry, not built].
- Number entries in name order. Entries sharing a name become neighbours, so a matched name is a range of ids and no per-entry name column is needed [measured: prototype].
- Folder-and-name lookup needs no hash table: binary search the sorted names, then scan the small group [measured: 0.4 to 1.1 microseconds].
- Use column arrays indexed by a 32-bit id. One allocation and 8-byte pointers per entry is what puts FSearch at about 104 bytes [code].
- Keep per-entry links small. goz spends 24 of its 57 fixed bytes on child and same-name links that most entries do not need [code].
- 32-bit sizes and times with a small overflow map are enough: 4 files in 1.1M exceed 4 GiB [measured; idea from anything].
- Grow arenas by a fraction, not by doubling. anything's reported index memory doubled from 58.7 to 117.3 MB after four file changes [measured].
- Return large freed blocks to the OS [code: goz].

### Windows back end

- Read the raw `$MFT` with one sequential reader feeding parallel parsers. It gives names, sizes, dates and hard links in one pass [measured: anything; code: Lertaro].
- Verify completeness against Everything's entry count on the same volume before trusting any scanner.
- Handle the awkward records: extension records holding the size of fragmented files, update-sequence fix-ups, reused record numbers, hard links [code: Lertaro has bugs in the first two].
- Capture the journal position before scanning and replay afterwards [code: goz, anything].
- Compare the saved position with `FirstUsn`; `LowestValidUsn` is 0 on a live journal and hides wraps [code: Lertaro].
- Journal records carry no size or date. Batch the follow-up lookups; goz does them one at a time [code].
- Never resize or create the journal without asking.
- A folder whose name ends in a dot is not listed correctly through an ordinary path: the file inside `trail.` was missed. Opening the root in its `\\?\` form (`fs::canonicalize` in Rust) fixes it [measured 2026-12-29: `cargo test -p kojast fixture_tree`, red when `walk` uses `std::path::absolute` instead].

### Linux back end

- Walk in parallel with `getdents64` and `statx`. The 8-thread walk is 6.6 times faster cold than one thread [measured].
- Arm change notification before scanning and buffer events until the scan ends. anything gets this wrong [measured]; FSearch gets it right per folder [code].
- Without root: per-folder watches. This tree needs 144,741 [measured]. The limit of 1,048,576 seen in the test was the Docker VM's setting, not a usual one: since kernel 5.11 the default is derived from memory, and by that formula a tree this size may not fit on an 8 to 16 GB machine [estimate, corrected 2026-12-28]. The watches would also hold roughly 170 to 260 MB of kernel memory, four to six times the index [estimate]. Past the limit, re-walk unwatched folders on a timer and say so; a warm walk of the whole tree took 1.13 s [measured].
- With a root helper: whole-filesystem fanotify works [measured: EverythingX]. Keep the helper to two capabilities.
- Queue overflow must trigger an automatic rescan [code: EverythingX does; FSearch ignores it].
- There is no persistent change log. After downtime, compare folder modification times and re-read only changed folders; that misses size changes to existing files, which can be refreshed for visible rows [estimate, from the code read].
- Reading ext4 metadata directly is possible [code: Kerything] and was not tested here.

### macOS back end (source reading only, nothing run)

- Crawl with `getattrlistbulk`, falling back to `readdir` [code: Lokii].
- Store the FSEvents event ID and the volume's journal UUID together; neither Cardinal nor Lokii does so fully for the boot volume [code].
- Advance the saved ID only after changes are applied. Cardinal logs a "must rescan" request and moves past it, losing those changes [code].
- Guard against triggering iCloud downloads [code: Lokii].
- Work without Full Disk Access and show what is missing; record "denied" per folder instead of treating it as empty.

### Query engine

- Brute-force SIMD substring search over distinct names is fast enough: goz's engine took 3.9 ms for a selective query over 2.68M entries [measured]; the prototype took 1.3 to 3.9 ms on one thread at 1.15M [measured].
- Separate names with a zero byte and "starts with" and "ends with" become ordinary substring searches for a needle with a zero byte at one end [measured to work].
- Search in parallel chunks; a one-letter query costs 31 ms on one thread at 1.15M entries [measured].
- Keep result sets as small references and build paths only for rows that are shown [code: goz].
- Pre-sort name, size and date orders. Sorting at query time, or in the UI as Lertaro does, is where the time goes [code].
- Cancel per client with a generation number, checked in chunks; one global cancel flag reports cancelled searches as "0 results" [code: anything].
- Substring semantics must not depend on term length [measured: EverythingX].
- A character-presence mask per name is a cheap prefilter [code: Lertaro, Lokii].

### Persistence and start-up

- Everything restarts in 1.2 to 1.5 s from a 93 to 111 MB file [measured]. That, not first-index speed, is the number users feel daily.
- goz saves nothing and pays 48 to 90 s at every start [measured].
- A read-only memory-mapped base plus a small delta and tombstones gives instant start and evictable memory [code: Lokii, Kerything, Lertaro].
- Do not rewrite the whole file on compaction; Lertaro rewrites about 190 MB for 4,096 changes [code].
- Validate a saved index fully before trusting it [code: PierrunoYT].
- Serve the old index while a rebuild runs, then swap [code: FSearch, goz].

### Privilege and security

- Every privileged daemon reviewed serves every filename to any local user: Everything by design, goz, anything, Kerything, EverythingX [code]. Filtering results by the caller's permissions is an open gap and a real differentiator.
- anything's service will also test file contents on behalf of any user [code]. Content search must run as the user.
- Keep the privileged part tiny and read-only; run plugins and the UI as the user. Lertaro loads plugins inside its SYSTEM service [code].
- Offer a true one-session elevated mode. "Portable" builds that install a service, autostart and folder locks cause recurring permission bugs [code: Lertaro].
- Clients should verify who owns the pipe before trusting it [code: goz].

### GUI and product

- Lertaro's fast adoption (about 1,600 stars in five months) appears to come from integration, not speed: search inside Open/Save dialogs and file managers, launcher functions, ranked fuzzy matching, pinyin [code, inference].
- Most issue numbers cited in its code concern UX and integration [code].
- A native virtual list fetches rows on demand in blocks; goz's GUI holds 5 to 6 MB [claimed].
- Never send whole result sets across a webview boundary; request windows by offset [code: Cardinal].
- Emulating Everything's IPC lets existing front ends such as EverythingToolbar work unchanged [code: Lertaro does this].

### Benchmarking method

- Compare bytes per entry using private bytes, on the same volume, with entry counts stated.
- Time the engine separately from the client. A whole `es.exe` run takes 80 ms or more on this machine, most of it process start; the same kind of query from a client that stays open takes 6 to 35 ms, search included (section 2). `anything-cli` runs took 15 to 20 ms, so the cost belongs to `es.exe`, not to the machine.
- Output is slow: streaming 1.0M paths to a console took 112 s, exporting them to a file 8 s [measured].
- Build a `stats --json` and `--timing` switch into our own tool from the first version.
- `es.exe` 1.1.0.9 has no result-count switch and prints its whole help text on an unknown switch. The SDK library gives the total with any query, even one that asks for no rows.
- Raw-volume tools need admin, and `sudo` is disabled on this machine: batch elevated work into one prompt.
- Heavy builds churn the disk and wrap the change journal; pause them during timed runs.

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

## 5e. Listing tools as an oracle

All [measured] on 2026-12-29, Windows 11 NTFS with `cmd` and PowerShell 7.6.4, and Docker image `ifs-bench:tools` on ext4 with GNU find 4.9.0. Asserted by `cargo test --locked -p xtask --test listing_facts` unless marked.

- **`dir /s` silently skips what is inside a folder named with a trailing dot.** `cmd /c dir /s /b /a C:\R` lists `trail.` but not `trail.\inside`, exit 0; `dir /s /b /a \\?\C:\R` lists both.
- **`find -printf %T@` is not a plain decimal before 1970.** After `touch -d '1969-12-31 23:59:58.5Z' f`, `find f -printf %T@` prints `-2.5000000000`; `stat -c %.9Y f` prints `-1.500000000`. The number before the point is the second rounded down, and the rest is added to it.
- **`find` quotes a refused folder without loss only under `LC_ALL=C`**: `find: '/r/\330\263 it\'s\n\377': Permission denied`, exit 1. Under a UTF-8 locale the quote marks change and an apostrophe is not escaped [one manual run].
- **`cmd /u /c dir /s /b /al` on a tree without links** prints "File Not Found" on stderr and exits 1, the same as for a folder it may not list or that is missing. With `/a` an empty folder is exit 0 and prints nothing.
- **`dir` and .NET list paths over 260 units** when the root is in the `\\?\` form (measured with `LongPathsEnabled=1` only), and .NET's text encoders replace an unpaired 16-bit unit.

## 5f. What inotify really does

All [measured] on 2026-12-29 in Docker image `ifs-bench:tools`, ext4, kernel 6.6.87.2 (WSL2), by `cargo test --locked -p kojast --test inotify_facts`, which asserts each of them.

- **Events of all folders come in the order of the changes.** 8,000 events over 20 folders, made by one program, arrived in exactly that order.
- **An overflow is one event with watch number -1, placed after the last event that was kept.** What came before it is complete, everything after it until the queue is read is lost, and new events then arrive normally. The queue held 16,384 here (`/proc/sys/fs/inotify/max_queued_events`).
- **Setting only the modified time is reported as `MODIFY`; setting the access time with it is `ATTRIB`.** Changing a file's length is a `MODIFY` at once, while the file is still open.
- **A watch belongs to the folder, not to its path.** It follows a rename, and watching the folder again under its new path gives the same number. After a watch is removed the next one gets a higher number.
- **A rename onto an existing file reports no delete** for the file that was replaced.
- **A change of access to a folder is reported twice**, by its parent with the name and by the folder's own watch without one. A folder that may not be read cannot be watched.
- **A folder says nothing when a folder above it is moved.** Its watch goes on, so a program has to ask whether the path still leads to it, for example by device and inode number.
- **The creation and the closing of one file can come in two reads.** Whoever sees a marker file created has all earlier changes, but its own `CLOSE_WRITE` may still be on its way [seen in a log of `kojast watch`, 3 of 38 rounds; not asserted].
- **Watching a folder again that is watched already keeps the events that wait; removing the watch and adding it again loses them** for a program that no longer knows the old number. Kojast did the second at its start, so a change in the first moments could be in the index and yet never come through the feed.
- **Equal events in a row are joined only while unread**: two writes are one `MODIFY`, but a write after a read is a new one.
- **An event arrives when the change is already on the disk**, and changes by eight threads at once come in the order of each thread and before a later one.
- **A test that changes a tree during a scan needs folders that take long to list.** With only small folders, a build in which listings wrongly win over later events stayed green for 60 seeds; with 12 folders of 300 files, 12 of 30 seeds went red [one series each, `cargo xtask churn` against a product broken by hand].

## 5g. What ReadDirectoryChangesW really does

All [measured] on 2026-12-29 on Windows 11, build 10.0.26300.10253, NTFS, not admin, by `cargo test --locked -p kojast --test windows_facts`, which asserts each of them unless marked. One handle on the root, everything below included, 64 KB reads.

- **Opening the folder captures nothing; the first read does.** A folder made after the handle was opened and before the first read was issued is never reported. From the first read on, changes between two reads are kept. A plain read cannot say when it has been issued; an overlapped one can.
- **An overflow is a successful read of zero bytes**, with no error code. Code that loops over the bytes of a buffer drops it silently. What is kept between reads has the size of the first read's buffer; a larger later one does not help. The feed goes on by itself after that read.
- **Names come as the program that made the change spelled them, if that was the short 8.3 form**, and this holds for every folder on the way: `ALONGF~1\ALONGF~1.TEX`, never the long names. Another case is put right by the system.
- **After a rename from `a` to `A`, the old name still finds the file.** To know whether an entry is gone, its exact name must be asked for: `GetFinalPathNameByHandleW` gives it, also for a link itself and for the one hard link that was opened.
- **A rename within a folder is an old and a new name in one read; a move to another folder is a removal and an addition.** Either is one event (or pair) for a whole tree.
- **After the pair of a renamed folder, Windows Server 2025 also reports the new name as "modified"** (build 10.0.26100, hosted runner, 3 of 3 runs, https://github.com/shaahink/kojast/actions/runs/52436928363 and https://github.com/shaahink/kojast/actions/runs/52438645664). Windows 11 build 10.0.26300 does not (190 of 190 runs). A renamed file had no such event on either. Cause not looked into.
- **Nothing is said about the root itself**: not that it was moved, nor that its access changed. The feed of a moved root goes on. A deleted root ends the read with "Access is denied".
- **A change of access to a folder is only "modified"**, like any other change to it.
- **Names below a folder that the user cannot list are reported.**
- **A new junction is "added" and then "modified"**; in between it is an empty folder.
- **A folder cannot be renamed while anything below it is open**, even if opened with no access rights and all sharing. So an indexer that looks at files makes other programs' renames fail with "Access is denied" now and then: in 13 of 50 churn runs of 200 changes each, 32 refusals in all, each gone when tried again [`cargo xtask churn --seed N --ops 200`, N from 11 to 60; not asserted].
- **Most of what arrives says only that something was modified.** In the recorded session that is 1,503 of 1,756 records, 1,229 of them for names two levels below the root, mostly folders made shortly before the watching began [`tests/golden/windows/feed.bin`; not asserted, cause not looked into].
- **Closing a file is not always reported**, but then nothing changed since the last event about it: in 18 orders of writing, setting time or length, asking and closing, the size and time seen by path at the last event were the final ones. A plain write to an open file can stay unreported until the file is closed or somebody asks about it.
- **A listing that is old about an open file is always followed by an event about it.** In 258 orders of writing, setting time or length, asking, renaming and a second handle, each followed by a listing, no listing stayed wrong without an event after it. And a listing taken after the last event of a name has its final size (300 files made while the feed was read). So a scan need not open every file. Not tried: writing through a file mapped into memory.
- **The first look at a new folder is reported once**, as a change to it; more looks are not. This may be the cause of the many modified folders above [inference].
- **A denial of listing makes `icacls` touch what is directly in the folder too**: each child is reported as modified, the root itself is not.
- **Short names made by the system** have at most eight units with `~` and a number at the end, and an extension of at most three (310 names tried).
- **A file that another program opened for itself alone can still be asked for its name and size.** One that denies everything cannot, but its folder's listing names it.

## 5h. Files and folders in general

All [measured] on 2026-12-29 on the systems of 5f and 5g, by `cargo test --locked -p kojast --test disk_facts`.

- **A deleted name can be used again at once on Windows**, even while the file or folder is still open (deleted by Rust's standard library, NTFS, Windows 11).
- **An open file's size in its folder's listing is old on NTFS** until somebody asks for the file by its path, or it is closed.
- **Names that did not change are in every listing** taken while two threads create, rename and delete others in the same folder of 3,000: no counterexample in 200 listings per run.
- **A rename over an existing file is seen as one step** by a program that reads it all the time, on both systems.
- **A path below what is now a file** is "not a directory" on Linux and "not found" on Windows.

## 5i. GitHub's hosted runners

All [measured] on 2026-12-29 in run https://github.com/shaahink/kojast/actions/runs/52436928363: two attempts on Windows, one on Linux and macOS.

| | Linux | Windows | macOS |
|---|---|---|---|
| Image | `ubuntu-26.04`, 20261214.36.1, kernel 7.0.0-1024-azure | `windows-2025` (with VS 2026), 20261213.340.1, build 10.0.26100 | `macos-26` (arm64), 26.7.3 |
| User | `runner`, uid 1001, not root | `runneradmin`, elevated (High Mandatory Level); the backup and restore rights are held but disabled | `runner`, uid 501, in group admin |
| Temp folder | `/tmp` and `RUNNER_TEMP`, both ext4 | `TEMP` on C:, spelled with a short name (`RUNNER~1`); `RUNNER_TEMP` on D:; both NTFS | `RUNNER_TEMP`; the data volume is APFS |
| Whole job | 37 s | 78 s and 66 s | 28 s, after 10 min in the queue |
| Test step | 12 s | 36 s | none |

- **Elevation does not get in the way of the unreadable-folder tests on Windows.** They deny listing to Everyone, and that refuses an elevated administrator too while the backup right is disabled.
- **Windows Server 2025 reports one more event for a renamed folder** than Windows 11 does: see 5g.
- **A macOS runner is not always to be had.** The wait was about 10 minutes in two of five runs and seconds in two; in the fifth, 52443563634, GitHub gave up after 15 minutes ("The job was not acquired by Runner of type hosted", with a notice about capacity for macOS arm64) and the run was red without the job having started. Run again, it began at once and was green.
- Windows here has `LongPathsEnabled=1`, as the development machine has.

## 5j. Pipes, sockets and held files, for asking a running engine

All [measured] on 2026-12-29 on the systems of 5f and 5g, by `cargo test --locked -p kojast --test serve_facts`, as an ordinary user. No second account was used.

- **A named pipe whose access list names somebody else refuses its own maker**, with error 5. A pipe cannot be given an owner we are not (1307), so a foreign server can only be imitated by comparing with another user.
- **A pipe is "busy" (231), not free, between two clients**: after a disconnect, until the server waits again. A client has to try again.
- **What a client has not read when the server disconnects is lost.** So the server has to wait until the client closes.
- **A client that came and went before the server waited** gives the server error 232 at its next wait; after a disconnect the pipe works on.
- **A server that dies in the middle of an answer looks like an ordinary end** to the client, on both systems. Only a missing end of line shows it.
- **A file held for writing on Windows, shared for reading only,** can be read by others and not be held twice. But who tests whether it is held, holds it for a moment, so an engine has to try more than once.
- **`flock` goes with its process; a socket's name does not:** connecting to what is left is refused.
- **On Linux, a client that closes with something unread** gives the other end "connection reset" and not an ordinary end (seen in a test, no fact test of its own).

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
