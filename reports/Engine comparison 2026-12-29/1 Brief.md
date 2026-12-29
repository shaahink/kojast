# Engine comparison, 2026-12-29: brief

Kojast's week-one engine and the installed Everything 1.4 were asked the same questions in one session on the owner's laptop. This brief says what was compared, how the data was collected and what came out, and puts questions to an independent reviewer. It gives no opinion on what to do next; that is the reviewer's part and then the response's.

## Progress

| Step | State | Where |
|---|---|---|
| 1. Engine measurement | done, on battery; to be repeated on mains with the script as corrected after the review | `bench/windows/kojast_vs_everything.py`, raw output in `bench/results/raw/kojast-vs-everything-engine-windows-2026-12-29.log` |
| 2. Brief | done | this file |
| 3. Independent review | done | `2 Review.md` |
| 4. Response: the review against our own reading, and proposed next steps | done | `3 Response.md` |
| 5. Owner's decisions | open | `3 Response.md`, part C |
| 6. Measurement through the windows (key to list on screen) | script written, not run: it needs the screen left alone | `bench/windows/gui_latency.py` |

## 1. What was compared

**Kojast, week-one engine.** Commit `c8db05b` on branch `week-1`, `crates/kojast`, 2,863 lines. It is the walking skeleton of `docs/architecture.md` section 0: built to show that an index can be kept true while the disk changes, on Linux and Windows without admin rights. It was not built for speed or memory, and the index layout of `docs/architecture.md` is not in it.

- Index: one sorted map from path (relative to the root) to kind, size and modified time (`index.rs`). Nothing is left out: no exclusion list.
- First scan: `walk.rs` lists folder by folder. In `watch` mode the root is watched first and listed after, so no change is missed (`watch.rs`, `live.rs`).
- Changes: `ReadDirectoryChangesW` on Windows, inotify on Linux (`feed/`). An event is a hint to list a folder again, and a listing loses to a later event (`live.rs`).
- Search: `answer.rs`. One pass over every entry; each name is lower-cased letter by letter and tested for containing the typed text. Names only, not folders; case ignored; the whole text is one needle, so a space is a character like any other. Every match is returned, in path order (or by size in the one-shot command). There is no limit, no count without rows, no other order.
- In `watch` mode, each search first copies the whole map (`watch.rs`, `fn index`).
- Ways to use it: `kojast watch --root DIR` stays open and answers `status` and `search TEXT` lines on its input with one line of JSON each; `kojast index` saves the index as one JSON file (`store.rs`) and `kojast search` loads that file for one answer.

**Everything 1.4.1.1032**, as installed on the same machine, with the owner's settings: an exclusion list of 47 folder patterns (build output, package folders, `.git` and the like), 1.19 million entries, all on C:. It is closed source. What `docs/knowledge.md` records of it: 105 bytes of private memory per entry and a 45 MB database file [measured]; restart in 1.2 to 1.5 s from its saved file [measured]; the library reports "fast sort" for name and size, so those orders are kept ready [measured]; a client asks for a window of rows and gets the total with it [measured]. That it reads the NTFS file table and change journal through a service running as SYSTEM is its documented design [claimed]; that service is why it sees a whole volume and why it is not a model for a tool without admin rights.

## 2. How the data was collected

One script, one run, both programs alive at once: `python bench/windows/kojast_vs_everything.py --root C:\Code --report FILE`. The raw file holds every single timing, the command, and the machine's state before and after. It holds counts and timings only, no file name or path.

- **The two do not hold the same entries.** Under the root Kojast holds 6 times as many as Everything, because of the exclusion list; Everything holds 1.9 times as many as Kojast over the whole drive. Everything's settings were not changed. So Everything is timed twice: over all it holds, and limited to the root with a path term before the text. Neither column is like for like.
- **Query times, Kojast:** a client that stays open writes `search TEXT` to the pipe of `kojast watch` and reads the answer. Two clocks: until the first byte of the answer, and until its last. Ten runs after one warm-up.
- **Query times, Everything:** the same client calls `Everything_QueryW` in Everything's SDK library and waits, as `bench/windows/everything_ipc.py` does: once for the first 100 rows by name, once for all rows. Ten runs after one warm-up.
- **Counts:** Everything's exclusion list is applied to Kojast's answer inside the script, and the remaining count is compared with Everything's count under the root. The empty search is also compared path by path.
- **A change on the disk:** a file is made and removed ten times for each program, one program at a time, and the program is asked without pause until it has the change.
- **One command at a time:** wall time of a whole `kojast index`, `kojast search` and `es.exe` run.
- **Memory:** private bytes, working set and its peak from the system's counters, at three moments. Everything's figure is for its whole index and its window; its service cannot be read without admin rights and is not in it.

Known weaknesses: the run was on battery; one machine; the file cache was warm; the client is Python; Kojast has no "first 100", so its nearest figure is the first byte of a full answer; orders differ (Kojast by path, Everything by name).

## 3. What came out

Copied from the raw file by `SUMMARY` and the sections named; nothing is retyped.

**Query times** (`SUMMARY`). Kojast searches 638,788 entries; "ev. all" is Everything over its 1.19 million; "ev. root" is Everything limited to the root, 102,321 entries.

```
SUMMARY, medians in milliseconds
Kojast holds 638788 entries; Everything 1193133, of which 102321 under the root.
search            kojast    kojast |   ev. all   ev. all |  ev. root  ev. root |   kojast  ev. all
                1st byte     whole | first 100     whole | first 100     whole |  matches  matches
cargo.toml         340.9     341.1 |      18.6      19.2 |      12.0      11.6 |       75     1245
readme             343.1     357.6 |      22.3      23.9 |      12.4      14.9 |     9544     2960
README             329.8     342.1 |      24.8      23.4 |      12.1      13.3 |     9544     2960
test               299.0     317.2 |      24.1      46.4 |      12.6      14.7 |    17600    32378
index              302.3     344.5 |      23.4      27.8 |      11.9      12.1 |    37214     7440
.rs                302.1     303.5 |      25.4      50.3 |      13.6      15.7 |      852    35958
.json              309.7     340.6 |      23.3      51.1 |      12.2      17.1 |    28925    47580
co                 278.8     331.0 |      21.9     132.8 |      12.9      21.5 |    50460   150308
e                  357.1    1086.9 |      16.1     619.0 |      13.7      53.1 |   478243   788615
package json       293.3     293.3 |      22.0      22.7 |      12.1      12.1 |        0     2938
zzqqxxyyzz         296.5     296.5 |      18.0      18.9 |      12.0      11.7 |        0        0
(empty)            388.7    1045.0 |       7.3     849.1 |      11.4      65.0 |   638790  1193162

Memory, private MB: kojast watch 156 after the scan, 321 after the questions, 308 at the end, peak working set 416; Everything 123, 123, 123.
Per entry held: kojast 256 bytes, Everything 109 bytes.
```

**Counts** (`COUNTS COMPARED`).

```
COUNTS COMPARED under the root
Kojast's matches, the same after leaving out what Everything's exclusion list leaves out, and Everything's
matches limited to the root. The last two should be equal if both see the same disk and match alike.
  search            kojast  after exclusions  everything  difference
  cargo.toml            75                75          75  +0
  readme              9544               421         421  +0
  README              9544               421         421  +0
  test               17600              4513        4513  +0
  index              37214               958         958  +0
  .rs                  852               591         591  +0
  .json              28925              9730        9730  +0
  co                 50460             10532       10532  +0
  e                 478243             67521       67521  +0
  package json           0                 0         153  -153
  zzqqxxyyzz             0                 0           0  +0
  (empty)           638790            102343      102323  +20

The empty search path by path, case ignored; the two answers are a few seconds apart:
  only in Kojast           20, of which on the disk now 20, of those folders 0
  only in Everything        0, of which on the disk now 0, of those folders 0
```

Checked by hand afterwards, and now part of the script: all 20 paths that only Kojast has are files with two hard links. Everything 1.4 holds one name of each such file; Kojast lists folders and so holds both. `package json` differs because Everything reads a space as "and" and Kojast as a character of the name.

**First scan, a change on the disk, one command at a time.**

```
  first line (root watched)  14 ms
  first scan finished        51.2 s, state live, 638788 entries, 0 folders refused, 0 entries failed, 0 unwatched
  file made, kojast          median      4.1  min      2.6  max      5.0   runs 2.6 3.9 3.5 4.3 4.5 4.1 4.2 5.0 4.6 4.1
  file removed, kojast       median      1.5  min      1.0  max     26.9   runs 1.0 1.6 11.8* 1.0 1.6 1.6 26.9* 1.5 1.3 1.0
  file made, everything      median    505.7  min    368.7  max    521.7   runs 368.7 500.1 505.6 504.9 501.1 517.8 508.3 521.7 510.7 505.9
  file removed, everything   median    507.0  min    494.8  max    518.9   runs 513.3 518.9 510.9 506.6 507.5 495.9 502.8 494.8 498.3 508.6
  kojast index: 4.3 s 4.4 s; the saved file is 97 MB
  kojast search cargo.toml   median   5589.6  min   5375.9  max   5611.6   runs 5475.5 5375.9 5589.6 5596.2 5611.6
  es.exe cargo.toml          median    306.9  min    298.1  max    352.4   runs 305.6 352.4 310.2 306.9 298.1
  es.exe, root cargo.toml    median    276.6  min    273.0  max    379.2   runs 276.6 275.9 273.0 309.7 379.2
  kojast search readme       median   5722.6  min   5659.6  max   5868.8   runs 5661.8 5659.6 5722.6 5868.8 5857.6
  es.exe readme              median    407.5  min    385.2  max    509.9   runs 444.5 407.5 385.2 404.1 509.9
  es.exe, root readme        median    284.6  min    277.2  max    299.0   runs 284.6 277.2 282.8 299.0 297.6
```

An earlier run of the same script 20 minutes before gave 40.5 s for the first scan and 4.7 s and 4.5 s for `kojast index`; its query figures were lost to a fault of the script (it read large answers slowly) and it was not kept in the repository.

**Memory.**

```
  kojast watch                       private   156.1 MB  working set   156.4 MB  peak working set   156.4 MB  processor    58.3 s  (1 of 1 processes readable)
  Everything                         private   123.5 MB  working set   147.6 MB  peak working set   412.0 MB  processor  1403.2 s  (1 of 2 processes readable)
  kojast watch                       private   321.2 MB  working set   315.1 MB  peak working set   415.5 MB  processor   123.8 s  (1 of 1 processes readable)
  Everything                         private   123.3 MB  working set   147.7 MB  peak working set   412.0 MB  processor  1460.5 s  (1 of 2 processes readable)
  kojast watch                       private   308.2 MB  working set   302.7 MB  peak working set   415.5 MB  processor   131.1 s  (1 of 1 processes readable)
  Everything                         private   123.3 MB  working set   147.8 MB  peak working set   412.0 MB  processor  1490.7 s  (1 of 2 processes readable)
```

The three pairs of lines are: after the first scan, after the questions, at the end.

## 4. Questions for the reviewer

Read the source (`crates/kojast/src`), the raw file and the script before answering. `docs/knowledge.md` holds every earlier measurement, `docs/architecture.md` section 0 the scope of version one, `TRACKER.md` the state of the week-one tasks.

1. **Is the measurement sound?** What in the method could make a figure wrong or misleading, and which figures should not be relied on? What should be measured that was not?
2. **Where does Kojast's time and memory go?** For each large figure (the query time that does not depend on the query, the time for large answers, the memory after the scan and after the questions, the first scan in `watch` against `kojast index`, the one-shot search), find the cause in the source, with file and line. Say which causes belong to the skeleton's simple index and which would survive a change of index.
3. **Correctness.** Do the counts show what they seem to show? Explain the differences that remain. What kinds of wrong answer could this comparison not have caught?
4. **The approach.** Judging by the evidence here and in `docs/knowledge.md`: is the way this engine indexes, follows changes and answers a base to build on, and which parts should be kept, changed or replaced? Compare with what is known of Everything's approach, within the scope of version one.
5. **Next actions.** List up to seven, ranked by how much they would tell or improve for the work they cost. For each: what to do, what it should change and by about how much, and how to check that with the existing script.
6. **Anything else** a careful engineer would want the owner to know before deciding.

Mark every statement as measured (with the line of the raw file), read in the code (with file and line), or your own estimate. Say plainly where the brief is wrong.
