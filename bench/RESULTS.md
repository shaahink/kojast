# Figures of Kojast, from the records

Medians. The reference is Everything 1.4 in the same session as "Now", over all it holds, and in brackets limited to the
root; the counts beside each run say how many entries that is. Memory is private memory on Windows and anonymous
memory on Linux. MiB is 1024 times 1024 bytes. The targets are in `targets.toml`, the records in `results/raw/`, how
they are made in `../tools/measure.ps1`. Records that decide nothing (in use, disturbed, a trial,
changed scripts, a section that failed) are left out.

<!-- bench-report: begin. Written by `cargo xtask bench-report`. -->

### code, windows

- Everything: `2026-12-31-1246-aa30303-code-windows`, 1206277 entries, 108083 entries in the root
- Phase's start: `2026-12-31-1246-aa30303-code-windows`, build old, 659689 entries
- Now: `2026-12-31-1246-aa30303-code-windows`, 659689 entries

| Median | Everything | Phase's start: build old of `2026-12-31-1246-aa30303-code-windows` | Now |
|---|---|---|---|
| first_scan, s | – | 3.74 | 3.69 |
| memory_after_scan, MiB | – | 56.9 | 56.7 |
| memory_per_entry, bytes per entry | – | 90 | 90 |
| resident_after_scan, MiB | – | 59.8 | 59.6 |
| burst_made_asked_after, s | 1.05 | 5.84 | 5.71 |
| burst_removed_asked_after, s | 0.63 | 0.00 | 0.00 |
| burst_made_asked_throughout, s | 1.03 | 5.60 | 5.80 |
| burst_removed_asked_throughout, s | 0.54 | 0.00 | 0.00 |
| question_during_burst, ms | 12.3 | 1.99 | 1.99 |
| memory_after_burst, MiB | – | 59.8 | 59.9 |
| recovery, s | – | 3.22 | 3.22 |
| peak_resident_all_rows, MiB | – | 204.7 | 156.8 |
| search_cargo_toml, ms | 19.0 (11.8) | 1.01 | 0.95 |
| search_readme, ms | 22.4 (12.1) | 1.14 | 1.05 |
| search_readme_upper, ms | 22.1 (12.1) | 1.13 | 1.03 |
| search_test, ms | 23.7 (12.4) | 1.13 | 1.07 |
| search_index, ms | 23.2 (12.1) | 1.21 | 1.13 |
| search_rs, ms | 24.5 (12.7) | 1.24 | 1.14 |
| search_json, ms | 23.0 (12.5) | 1.29 | 1.25 |
| search_co, ms | 22.1 (12.7) | 1.22 | 1.14 |
| search_e, ms | 16.0 (12.5) | 1.80 | 1.74 |
| search_package_json, ms | 22.4 (11.9) | 1.20 | 1.09 |
| search_no_match, ms | 18.1 (11.7) | 0.79 | 0.79 |
| search_everything, ms | 5.18 (9.16) | 0.57 | 0.52 |
| search_e_by_size, ms | 25.2 | 2.83 | 2.69 |
| status, ms | – | 0.16 | 0.16 |
| one_command, ms | 162.8 | 11.6 | 11.5 |
| memory_after_questions, MiB | – | 58.1 | 57.3 |
| file_made_seen, ms | 267.1 | 6.69 | 6.38 |
| file_removed_seen, ms | 423.8 | 2.52 | 2.40 |
| first_answer_during_scan, ms | – | 0.44 | 0.64 |
| memory_now, MiB | 156.6 | no figure | – |
| memory_now_per_entry, bytes per entry | 136 | no figure | – |
| peak_resident_lifetime, MiB | 419.3 | no figure | – |

### linux, linux

- Everything: not asked in the session of "Now"
- Phase's start: `2026-12-31-1322-aa30303-linux-linux`, build old, 1146501 entries
- Now: `2026-12-31-1322-aa30303-linux-linux`, 1146501 entries

| Median | Everything | Phase's start: build old of `2026-12-31-1322-aa30303-linux-linux` | Now |
|---|---|---|---|
| first_scan, s | – | 7.33 | 7.38 |
| memory_after_scan, MiB | – | 174.3 | 174.2 |
| memory_per_entry, bytes per entry | – | 159 | 159 |
| resident_after_scan, MiB | – | 177.3 | 177.3 |
| burst_made_asked_after, s | – | 0.00 | 0.00 |
| burst_removed_asked_after, s | – | 0.00 | 0.00 |
| burst_made_asked_throughout, s | – | 0.00 | 0.00 |
| burst_removed_asked_throughout, s | – | 0.00 | 0.00 |
| question_during_burst, ms | – | 2.87 | 2.89 |
| memory_after_burst, MiB | – | 175.2 | 174.9 |
| recovery, s | – | 7.02 | 7.03 |
| peak_resident_all_rows, MiB | – | 368.4 | 369.8 |
| search_cargo_toml, ms | – | 1.20 | 1.13 |
| search_readme, ms | – | 1.36 | 1.26 |
| search_readme_upper, ms | – | 1.28 | 1.24 |
| search_test, ms | – | 1.42 | 1.35 |
| search_index, ms | – | 1.38 | 1.34 |
| search_rs, ms | – | 1.31 | 1.22 |
| search_json, ms | – | 1.44 | 1.36 |
| search_co, ms | – | 1.95 | 1.80 |
| search_e, ms | – | 2.94 | 2.78 |
| search_package_json, ms | – | 1.46 | 1.40 |
| search_no_match, ms | – | 1.05 | 1.07 |
| search_everything, ms | – | 0.43 | 0.37 |
| search_e_by_size, ms | – | 4.43 | 4.30 |
| status, ms | – | 0.17 | 0.19 |
| one_command, ms | – | 2.83 | 2.78 |
| memory_after_questions, MiB | – | 175.9 | 175.8 |
| file_made_seen, ms | – | 7.21 | 7.18 |
| file_removed_seen, ms | – | 6.96 | 6.42 |
| first_answer_during_scan, ms | – | 0.23 | 0.31 |

### whole-drive, windows

- Everything: `2026-12-31-1312-aa30303-whole-drive-windows`, 1207150 entries, 1207149 entries in the root
- Phase's start: `2026-12-31-1312-aa30303-whole-drive-windows`, build old, 2767758 entries
- Now: `2026-12-31-1312-aa30303-whole-drive-windows`, 2767758 entries

| Median | Everything | Phase's start: build old of `2026-12-31-1312-aa30303-whole-drive-windows` | Now |
|---|---|---|---|
| first_scan, s | – | 18.82 | 18.52 |
| memory_after_scan, MiB | – | 242.3 | 243.5 |
| memory_per_entry, bytes per entry | – | 92 | 92 |
| resident_after_scan, MiB | – | 243.2 | 244.0 |
| search_cargo_toml, ms | 21.1 (26.6) | 2.95 | 2.85 |
| search_readme, ms | 22.8 (29.9) | 3.12 | 2.94 |
| search_readme_upper, ms | 23.6 (30.6) | 3.14 | 3.00 |
| search_test, ms | 26.9 (34.8) | 3.49 | 3.49 |
| search_index, ms | 26.4 (35.6) | 3.46 | 3.45 |
| search_rs, ms | 25.4 (33.2) | 3.19 | 3.10 |
| search_json, ms | 23.8 (30.7) | 3.53 | 3.43 |
| search_co, ms | 23.6 (30.8) | 4.04 | 4.09 |
| search_e, ms | 16.9 (24.2) | 6.28 | 6.15 |
| search_package_json, ms | 22.6 (29.1) | 3.16 | 3.06 |
| search_no_match, ms | 18.5 (24.7) | 2.59 | 2.53 |
| search_everything, ms | 5.10 (10.6) | 0.85 | 0.77 |
| search_e_by_size, ms | 26.7 | 8.99 | 8.63 |
| status, ms | – | 0.19 | 0.20 |
| one_command, ms | 153.9 | 13.1 | 12.9 |
| memory_after_questions, MiB | – | 244.1 | 243.8 |
| first_answer_during_scan, ms | – | 0.53 | 0.57 |
| memory_now, MiB | 157.6 | no figure | – |
| memory_now_per_entry, bytes per entry | 137 | no figure | – |
| peak_resident_lifetime, MiB | 419.3 | no figure | – |

23 records of a prototype are in `results/raw/` too and have no row here: see `reports/Compact index experiment 2.md`.
<!-- bench-report: end -->

## Before the records

What was measured before `tools/measure.ps1` wrote records: section 2 of the old `docs/knowledge.md`, moved here whole on 2026-12-30. No row is added here; a new figure comes from a record.

- **Marks.** [measured], [code], [claimed] and [estimate] are explained in `docs/lessons.md`. [measured] here means the machine below, a single run unless stated, so treat differences under about 20% as noise.
- **Informal** marks a figure taken by hand, on a machine in use, or with a script that no longer exists or without a raw file. It decides nothing.
- **Units.** MB of memory or of a file is 1024 times 1024 bytes, as the scripts divide, except in the two tables of our prototypes, where it is a million.
- **Scripts** that still exist have changed since: `tools/measure.ps1` starts those that measure Kojast.
- **Corrections** are made in place and say what stood there. D1 to D3 and D16 are findings in `tracker/phase-3/findings.md`.
- **Test machine:** i7-1185G7 (4 cores, 8 threads), 15.7 GB RAM, one NVMe NTFS volume C: (455 GB), Windows 11. Linux tests ran in Docker Desktop's WSL2 VM (kernel 6.6, 8 vCPU, 7.8 GB) on an ext4 volume.
- **Elsewhere:** a plain walk of the whole system drive without admin, a median of 21.5 s, is in `reports/Research before the build, 2026-12.md`, section 5d.

### Windows: full C: drive, 2.68 million entries

| | Everything 1.4.1.1032 | Everything 1.5.0.1427b | anything 0.8.3 | goz 0.9.0 |
|---|---|---|---|---|
| Entries indexed | 2,682,619 | 2,683,514 | 2,543,063 | 2,684,497 to 2,707,255 |
| First index ready | 26.1 s | 14.4 s | 3.7 s | 47.9 s one-shot, 90.3 s as daemon |
| Restart with saved index | 1.5 s | 1.2 s | not measured | same as first index (saves nothing) |
| Private memory, idle | 229 to 250 MB | 240 to 244 MB | 380 MB | 273 to 285 MB |
| Bytes per entry, private | 91.1 | 93.9 | 157 | 106 to 110 |
| Saved index on disk | 111 MB (43.5 B/entry) | 93 MB (36.3 B/entry) | 192 MB (79 B/entry) | none |
| Scan method | not documented | not documented | raw `$MFT` read | `FSCTL_QUERY_FILE_LAYOUT` |

Taken on 2026-12-28 with `bench/windows/elevated_bench.ps1`; log: `bench/results/windows-2026-12-28.log`. All [measured], single runs. The goz daemon's column is **informal**: the machine was visibly loaded during that run. Notes that change how to read the table:

- **Bytes per entry** (corrected 2026-12-30: was 85 to 93, 89 to 94, 149, 101 to 105; finding D2). The old row took MiB for a million bytes. The figures for Everything are the log's own, at one moment; its least and greatest memory give 89.3 to 97.8 for 1.4 and 93.7 to 95.4 for 1.5 [estimate, arithmetic from the row above]. anything and goz had the same fault, which D2 does not name. So had the saved index (was 41.5, 34.6 and 75).

- **anything indexed 139,556 fewer entries (5.2%) than Everything.** The cause was not isolated; hard links and undisclosed built-in exclusions [code] are the likely ones. A fast scan that misses entries is not a win.
- **goz reported drift within eight minutes** on a busy disk: 76,678 placeholders, 2,331 unreconciled hard-link changes, 484 stale slots. Its status output still showed pending work 7.6 minutes after start.
- **Working set is misleading.** goz trimmed its working set to 95 MB while holding 273 MB private. Lertaro empties its working set after 3 s idle [code].
- **Self-reported memory is misleading.** anything reported 329 MB against 380 MB private on Windows, and 58.7 MB against 251 MB resident on Linux.
- **Peak memory is driven by results, not the index.** Both Everything versions peaked at 850 to 878 MB paged while exporting every path and running sorted queries, about 3.5 times their idle size.
- The installed Everything (with the exclusion list, 1,146,042 entries) uses 120.9 MB private, 110.6 bytes per entry (corrected 2026-12-30: was 105; finding D2), and a 45 MB database.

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

Taken on 2026-12-28; log: `bench/results/windows-2026-12-28.log`. All [measured], goz's column **informal** (the machine was in use), and **these columns are not comparable with each other.** Everything's figure is a whole `es.exe` process run, most of it process start: from a client that stays open, the installed 1.4 answers most of these queries in 6 to 35 ms, IPC included, on a smaller index (next heading). goz's in-process engine answered `kernel32` in 3.9 ms; the same query through its CLI took 59 ms to the first page and 176 ms wall. The machine was also visibly loaded during the goz daemon run. The only safe conclusions: all three engines answer well inside a keystroke interval at 2.7M entries, and client overhead dominates what a user of the CLI sees.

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
- Repeating one query was no faster than alternating it with others, so these are not answers from a cache [**informal**: by hand, 2026-12-29, not in the raw file].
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
- **Mains against battery made little difference here:** no match 259 against 297 ms, first scan 45.9 against 51.2 s (and 40.5 s in a run before that, **informal**: it was not saved).
- **Informal** in part: the machine was not quite idle at the start: a background download used most of one core in the 10 s sample before the run.
- **The first scan in `watch` took 86.8 s, not 46 s, when started straight after five minutes of builds and a container run**, and 46.4 s again in the next run [measured, `engine-w11-windows-2026-12-29-right-after-the-gate.log` and `engine-w11-windows-2026-12-29.log`]. The likely cause is that the folder's details had left the system's file cache [estimate]. So this scan costs about twice as much when the cache is cold, and a scan time means nothing without the state of the cache.
- **Since 2026-12-29 (W12) a space means "and" and an answer is cut to 100 rows with the total given.** `package json` then has 153 matches after exclusions, as Everything has, and the whole answer for `e` takes 300 ms, the time of the pass, where sending all 479,663 rows took 929 ms [measured, `engine-w12-windows-2026-12-29.log`].
- **Without the copy of the map and without a new string per name (W13), a search takes about 56 ms where it took about 290**, some 90 ns per entry [**informal**: 2026-12-29, 641,647 entries, single runs after builds, no raw file]. The strings were about 105 ms of it, the copy and its freeing about 125 ms. How the remaining 90 ns divide between walking the map, finding the last part of the path and comparing was not measured.
- **The private memory that stayed after searches was the copy of the map:** without it, 156 MiB after the scan and 157 after a request for all rows, against 213 before [**informal**: the same runs, no raw file].
- **Output in small pieces was two thirds of the time of a large answer:** all rows, 98 MB, took 1,075 ms, and 356 ms through a buffer of 256 KB [**informal**: the same runs, read by a Python client, no raw file].
- **Since W13 (2026-12-29) a search of the naive map takes 47 to 73 ms on 641,344 entries, 62 ms without a match, and memory stays at 158 MB after any series of searches** [measured, `engine-w13-windows-2026-12-29.log`]. Three changes did it: no new string per name, no copy of the map per search, one large output buffer. That is about 97 ns per entry held, against about 16 ns for Everything over the entries it holds, IPC included. The map is not tuned further.
- **The first scan in `watch` takes about 7 s instead of about 38 (W14)**, with eight listers and the details taken from the folder listing: 7.2, 7.5, 6.5 and 6.5 s, against 37.8 s for the code before, run in between [**informal**: 2026-12-29, 641,996 entries, warm file cache, no raw file]. `kojast index` took 4.0 to 4.6 s and had the same number of entries each time.
- **W14, measured by the orchestrator (2026-12-29, mains, idle machine): first scan 8.2 s for 642,003 entries**, against 38 to 46 s; memory 161 MB after the scan (157 before) [measured, `engine-w14-windows-2026-12-29.log`]. An independent reading of the change found two faults in the rules of `live.rs`, both fixed with a test: on Windows a refusal to list a folder could be applied after the edit event that said the folder may be listed again, and stood; and a first scan never ended if the last folder it waited for was deleted before its listing came. Lesson (code): a rule about names in a folder says nothing about events on the folder itself, and a bounded hand-over makes an old window wide. Lesson (method): the tests, 60 churn seeds on two systems and the worker's own argument were all green with both faults present; a reader asked to build a failing sequence found them in minutes.
- **What the listing said was right for all but one of 553,090 files** of that folder, compared with asking for each by path: no wrong size, one wrong time, of a file with several hard links; 103,271 files have those [**informal**: 2026-12-29, one run, no raw file]. Earlier scans had asked for every file and so may have put old details right.
- **A view that hides build and package folders (W19) leaves 429 of 9,544 matches for `readme`**, where the owner's exclusion list leaves 421, all of them among the 429; of all 641,806 entries it leaves 103,710. It adds about 30 ms to a search that takes about 60, and hides nothing from the index [**informal**: 2026-12-29, no raw file; the two counts for `readme` are also in `engine-w15-windows-2026-12-29.log`].
- **After a gate run, Docker's Linux machine held 4.1 GB of this machine's 15.7 GB**, and a measurement started then was stopped for want of memory. Telling it to drop its file cache gave 2.5 GB back within 20 s [**informal**: by hand, no raw file]. Do that before any measurement that follows work in the container.
- **The same search on unchanged code gave 259, 297, 309 and 323 ms in four runs** (mains, battery, mains, mains straight after builds). Treat a difference under a fifth between two runs as noise.

### Kojast's engine on three trees, with bursts and questions during the scan (W15)

[measured] on 2026-12-29, the naive index after W14, one run each, medians of 10 searches. Raw files: `bench/results/raw/engine-w15-windows-2026-12-29.log`, `engine-w15-linux-2026-12-29.log`, `engine-w15-whole-drive-2026-12-29.log`. Linux and the whole drive were taken with scripts removed in phase three; `tools/measure.ps1` replaces them. Windows on mains, not elevated. Linux is the corpus volume in the container, ordinary user, 8 processors. File cache warmed for the first two, not for the whole drive.

**The table and the notes under it now give what the raw files hold** (corrected 2026-12-30: was the worker's first run, which has no raw file; finding D3). The old values are in the note "The worker's first run" below.

| | Windows, `C:\Code` | Linux, `ifs-corpus` | Windows, whole `C:\` |
|---|---|---|---|
| Entries | 642,048 | 1,146,500 | 2,708,025 |
| First scan in `watch` | 5.7 s | 10.7 s | 29.8 s |
| Folders refused, entries failed, folders unwatched | 0, 0, 0 | 0, 0, 0 | 105, 0, 0 |
| No match, whole answer | 61.7 ms | 113.6 ms | 325.1 ms |
| Memory after the scan (Windows private, Linux anonymous) | 162 MB, 264 bytes per entry | 363 MB, 332 | 725 MB, 281 |
| after the questions | 162 MB, 265 | 363 MB, 332 | 725 MB |
| after the burst | 171 MB, 278 | 367 MB, 336 | not made |
| 20,000 files made: the making; right after the last change | 9.4 s; 3.30 s | 1.15 s; 0.13 s | |
| the same files removed | 3.8 s; 0.06 s | 0.45 s; 0.11 s | |
| Events applied for the burst; losses | 80,018; 0 | 80,012; 0 | |

- **Everything on the same kind of burst:** right 1.20 s after the last file was made and 0.90 s after the last was removed (corrected 2026-12-30: was 0.7 and 1.0; finding D3). On Windows Kojast needed 3.3 s after the making: the first question waited those 3 s for its answer, behind the events that stood before it in the same queue [read in the code]. On Linux it kept up.
- **Every answer during the first scan said `partial` with the reason `scanning`:** 12 of 12 on Windows, 20 of 20 on Linux, asked every second. The first after the scan said `complete` with every entry.
- **Path by path, all twelve searches have the same matches in Kojast and Everything** once Everything's exclusions are applied. The empty search has 20 more in Kojast, all of them files with several hard links. On Linux all twelve counts equal those of a separate walk of the tree.
- **Watches on Linux:** 144,743 held, one per folder, of 1,048,576 allowed. With 10,000 allowed, 134,743 folders went unwatched, and the index still had every entry and said `partial`, `degraded`. That answer names every unwatched folder: 21.5 MB for a search with no match, 185 ms instead of 114 (corrected 2026-12-30: was 198 and 111; finding D3). Every folder gives the reason "No space left on device", the system's words for the watch limit. Since W16 an answer counts them all and names ten.
- **A low watch limit can be tried without root:** `unshare --user --map-root-user`, then write to `/proc/sys/user/max_inotify_watches`. In Docker that needs `seccomp=unconfined` and `systempaths=unconfined`, but no capability.
- **The first scan of `C:\Code` took 5.7 s here and 8.2 s after W14, on the same engine code.** Single scan times differ by more than the fifth seen between searches.
- **The worker's first run, informal: it has no raw file.** `C:\Code`: 642,035 entries, scan 5.7 s, no match 60.6 ms, 162, 163 and 172 MB (265, 266, 280 bytes per entry), right 3.2 s after the making (9.5 s) and 0.1 s after the removal (3.8 s). Linux: scan 10.4 s, no match 111.0 ms, 364, 364 and 369 MB (333, 333, 338), making 1.0 s, removal 0.5 s, right 0.1 s after each, 80,014 events. Whole drive: 2,707,988 entries, scan **49.2 s** with a browser busy, no match 329.2 ms, 725 MB. Only the whole-drive scan differs by more than a few percent.
- So a scan of a whole drive of 2.7 million entries without admin takes half a minute to about a minute; how warm the file cache is decides which (29.3 and 58.9 s under the next heading).
- Not measured: a cold file cache, a search while a burst is being made, and a burst large enough to make the feed lose events (Linux keeps 16,384 waiting events here).

### The engine at the close of phase two: asked by a second process, three bursts, a forced loss (W16, W20)

[measured] on 2026-12-29 after 22:00, Windows, on mains, not elevated, the machine left alone, one run each. Raw files: `bench/results/raw/engine-w16-windows-2026-12-29.log`, `recovery-w20-windows-2026-12-29.log`, `engine-w20-whole-drive-2026-12-29.log` and `engine-w20-whole-drive-second-2026-12-29.log`. The recovery and the whole drive were taken with scripts removed in phase three; `tools/measure.ps1` replaces them. `C:\Code` had 649,565 entries.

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
- **What the engine holds beside the entries, on Windows:** the engine has 171.2 million bytes (163.3 MiB) where the map alone has 152.8 million (`C:\Code`, 83,560 folders), and 765.4 (729.9 MiB) against 690.6 million (whole drive, 363,033 folders): 18.4 and 74.8 million, so **28.6 and 27.5 bytes per entry**, or about 221 and 206 bytes per folder if all of it is counted to the folders (corrected 2026-12-30: was 16 and 14.5 per entry, 126 and 108 per folder, from MiB less millions; finding D1).
- **[estimate] So a whole engine on blocks would hold about 70 to 73 bytes per entry at first and 96 to 107 after 500,000 scattered changes,** or 88 to 91 after packing anew (corrected 2026-12-30: was 57 to 60, 83 to 95, 75 to 78; finding D1). So the target of 80 does not hold after many changes, not even with packing (was: "holds only with packing now and then"), until what stands beside the index shrinks (task W27). The growth is room the Windows heap keeps, not the structures (34 to 46 bytes per entry throughout).
- **Linux was not run** in this experiment; the second one did (`reports/Compact index experiment 2.md`). There the engine holds 332 bytes per entry (W15) with a watch for each of 144,743 folders; the map alone was not measured there, so what a folder costs is not known.

### Linux: 1,146,499 entries recreated from the real Windows tree

Taken on 2026-12-28 with the scripts in `bench/linux/`; log: `bench/results/linux-2026-12-28.log`. Single runs.

| Step | Cold cache | Warm cache | Notes |
|---|---|---|---|
| `find` (1 thread, names only) | 39.5 s | 2.1 s | |
| `find` with size and mtime | 53.0 s | 4.2 s | `stat` adds about a third cold, doubles warm |
| `fd` (8 threads) | 6.0 s | 0.61 s | 1 thread warm: 1.78 s |
| plocate `updatedb` | 36.9 s | 2.9 s | 21.1 MB database (19.3 B/entry; corrected 2026-12-30: was 18.4, MiB taken for a million bytes) |
| FSearch 0.3.3 index | 63.0 s | 8.5 s | 54 MB database (49.4 B/entry; corrected 2026-12-30: was 47, the same); warm run used 31 s of CPU |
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

**Historical** (finding D16). [measured] on 2026-12-28 with `spikes/layout`, a throwaway program: a parallel walk, then the layout from the arithmetic in section 3 of `reports/Research before the build, 2026-12.md`, then brute-force search. **Informal:** the log, `bench/results/layout-spike-2026-12-28.log`, is a transcript tidied by hand, the raw output was not kept, and the machine was in use. MB is a million bytes here. The index being built is another one: blocks in path order (`docs/decisions.md`, K31).

| | Linux, the recreated tree | Windows, the code folder |
|---|---|---|
| Entries | 1,146,499 (matches the tree exactly) | 629,186 |
| Walk with size and time, 8 threads | 11.9 s cold, 1.13 s warm | 15.2 s, not elevated, cache state unknown |
| Build the index, one thread | 1.1 to 3.0 s | 0.64 s |
| Index memory, live heap | 40.6 MB, **35.4 bytes per entry** | 19.1 MB, 30.3 bytes per entry |
| Resident memory, whole process | 47.0 MB anonymous, 42 bytes per entry | not read |
| Peak heap while building | 148.6 MB | 68.1 MB |

Everything holds the same 1.15M entries in 120.9 MiB private, 110.6 bytes per entry (corrected 2026-12-30: was 105; finding D2). The prototype's figure is for a static index: no live-update structures, no folder-id map, no case information for search.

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

Seen on 2026-12-28; the journal's size is in `bench/results/windows-2026-12-28.log`.

- The NTFS change journal is 32 MB, the Windows default [measured].
- **During compiling it held only 12.5 minutes of history** [measured]: the oldest record was 12.5 minutes old while two Rust builds and Docker were running. goz's author estimates 4.5 MB per hour for ordinary use, about 7 hours [claimed].
- Consequence: journal replay cannot be the only way to catch up. A full rescan must be fast and routine. With a raw `$MFT` read it is, at about 3.4 s here.
- goz and Lertaro both create or enlarge the journal without asking [code]. On this disk goz would have grown it from 32 MB to about 111 MB permanently. The trial used a patched build that does not.
