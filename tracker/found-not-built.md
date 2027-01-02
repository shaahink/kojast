# Found and measured, and not yet built

A ledger for planning, as of 2027-01-02 (`07e2db0`). **Nothing in it is in the product unless its row says "built".** It outlives the phase that began it.

- **A row is added** by a fold, from a task's notes, with the next free number. A number is never used again.
- **A row leaves** when a task builds it: it then moves to "Built since", at the end, and names the commit.
- **Marks:** [measured], [code] is read in the source, [claimed] is somebody's word not tested here, [estimate].
- **Everything's syntax is [claimed],** from what is known of its documentation, unless a row says "asked". What was asked of 1.5 are twelve plain searches (E0); filters and orders were asked of 1.4 (E1).
- **Figures** are medians in milliseconds, `C:\Code` / whole drive, 655,755 and 2,750,501 entries, first 100 rows, inside the experiment's own process, all [measured] in `spikes/query/README.md` (E1) unless a row names another file. Limits are those of Gate S (`tracker/phase-4/plan.md`, section 9).
- **Before any row on what a question can say is built:** the note N1 settles its form (`reports/Design note, what a question can say.md`, read by the owner, K266), the protocol's number rises (`docs/versions.md`), and the checks that compare answers learn it. The last column names only what comes on top.

## 1. Capabilities

### Built

| Id | What a user can do | Everything 1.5 | Kojast today | State | Figures | Evidence | To build |
|---|---|---|---|---|---|---|---|
| F1 | Find a part of a name, in any case | `readme`, asked | `kojast search readme`; accents count (F29) | built | `readme` 0.51 / 2.26; limit 10 / 20 | `crates/kojast-core/src/search.rs` | |
| F2 | Several words, all must match | `package json`, asked | The same, in any order; 64 words at most | built | 0.70 / 2.42; limit 10 / 20 | `crates/kojast-core/src/words.rs` | |
| F3 | Words in quotes as one | `"tax 2026"` | The same | built | not timed | `crates/kojast-core/src/words.rs` | |
| F4 | A limit on the rows, with the count of all | `count:20` | `--limit N`, 0 for all; `total` counts all | built | those of F1 | `crates/kojast/src/main.rs` | |
| F5 | First rows by path, or by size with the largest first | `sort:path`, `sort:size` | `--sort path`, `--sort size`; no other order or direction (F21, F37) | built | `e` by size 2.57 / 8.68; limit 10 / 20 | `Sort` in `crates/kojast-core/src/search.rs` | |
| F6 | Answers as JSON, for programs | `es.exe -json` | `--json`; the engine always answers in JSON | built | not timed | `crates/kojast/src/protocol.rs` | |
| F7 | Live changes without administrator rights | Yes, on Windows, without its service [measured] | Windows and Linux | built | part 2 | `spikes/everything15/README.md` | |
| F8 | Other programs can ask a running engine | Window messages, asked; a pipe in 1.5 | A pipe or a socket, for the same user only; version and protocol's number named | built | not timed | `docs/architecture.md`, section 7; `docs/versions.md` | |
| F9 | Search a saved index as it was | File lists | `kojast index`, then `--saved` | built | not timed | `crates/kojast/src/store.rs` | |
| F10 | Leave out what tools make | None known; exclusion lists by hand | `--view tidy`, which counts what it hid | built | not in E1 | `crates/kojast-core/src/view.rs`; issue 40 | |
| F11 | Be told how far to trust the answer | Not said when its index is old [measured, X131] | `complete` or `partial`; `live`, `behind`, `degraded`, `scanning`, or `saved` | built | | `crates/kojast/src/protocol.rs`; the known faults are in `CHANGELOG.md`, "Known" | |

### Measured in E1, "build it", no byte added to an entry (X-EX1-1)

The desktop plan is `tracker/desktop/plan.md` (K252). Its chunk 4 builds these forms as the note N1 has them, one landing each. Search below one folder (F12, F14, F22) has landed and stands under "Built since".

| Id | What a user could do | Everything 1.5 | Kojast today | State | Figures | Evidence | To build |
|---|---|---|---|---|---|---|---|
| F13 | Below several folders | `<"C:\a\" \| "C:\b\"> e` | No | measured, build it | five folders, `e`: 0.43 / 0.65; limit 10 / 20 | `spikes/query/README.md`, "below" | F12 is built for one folder; a second one in a text is refused |
| F15 | One ending | `ext:rs`; asked of 1.4 | No: `.rs` is found anywhere in a name | **to be built**, by the owner's word of 2027-01-01, see the desktop plan | looked for as a word first 0.88 / 2.62; the plain way 1.62 / 6.46; limit 10 / 20 | the same, "filter" | Look for the word, then check that it ends the name |
| F16 | Several endings | `ext:mp3;flac`; asked of 1.4 | No | **to be built**, by the owner's word of 2027-01-01, see the desktop plan | 2.27 / 9.30, the plain way only; limit 10 / 20 | the same | The faster way of F15 was not tried for several |
| F17 | Only folders, or only files | `folder:`, `file:`; the first asked of 1.4 | No | **to be built**, as the note N1 has it (K266), see the desktop plan | only folders 0.48 / 1.36; only files not timed, the same look; limit 10 / 20 | the same | A look at a column |
| F18 | By size | `size:>100mb`; asked of 1.4 | No | **to be built**, by the owner's word of 2027-01-01, see the desktop plan | 0.68 / 2.26; limit 10 / 20 | the same | "Larger than" was tried, a range not |
| F19 | By time of change | `dm:today`, `dm:last7days`; the first asked of 1.4 | No | **to be built**, by the owner's word of 2027-01-01, see the desktop plan | today 0.64 / 1.79; 7 days 0.61 / 1.78; limit 10 / 20 | the same | Whose midnight "today" is: E1 took UTC |
| F20 | A filter on top of a word | `e size:>100mb`; asked of 1.4 | No | **to be built**, by the owner's word of 2027-01-01, see the desktop plan | 0.2 to 0.4 / 0.6 to 1.6 more than `e` alone; limit 10 / 20 for the whole | the same | With F17 to F19 |
| F21 | First 100 rows by name or by time | `sort:name`, `sort:dm`; asked of 1.4 | No; by size is F5 | **to be built**, by the owner's word of 2027-01-01, see the desktop plan | `e` by name 4.30 / 11.82, by time 2.31 / 8.78; limit 10 / 20 | the same, "order" | A pass that keeps the best 100 |

### Measured, and dropped as designed

| Id | What a user could do | Everything 1.5 | Kojast today | State | Figures | Evidence | To build |
|---|---|---|---|---|---|---|---|
| F23 | Every match in order, and so rows from a place far down an ordered list | Its window does | Only with `--limit 0`, by path or size; no "from row N" | measured, dropped as designed | `e` by name 165 / 804, by size 52 / 219, by time 51 / 177; limit 25. On `C:\Code` by size and time: over the limit, no verdict | `spikes/query/README.md`, "order of every match" | **Another design.** Everything's times for an order without a word do not grow with what it holds [measured, 1.4]; that it keeps such lists sorted is [claimed] |

### Experiment planned, not run

| Id | What a user could do | Everything 1.5 | Kojast today | State | Figures | Evidence | To build |
|---|---|---|---|---|---|---|---|
| F24 | "Or", "not", groups | `a \| b`, `!a`, `< >` | No | experiment planned: EX2 (E2), after chunk 4 of the desktop plan, "not" first (K267) | none; limit 20 / 40 | plan, section 9 | |
| F25 | Match the whole path | `path:`, or a word with `\` | No: names only | experiment planned: EX2 (E2), after chunk 4 of the desktop plan (K267) | none; limit 20 / 40 | plan, section 9 | |
| F26 | Start from a saved index, without a scan | Yes: 0.23 to 0.28 s / 0.69 to 0.77 s [measured] | No: a full scan at each start | experiment planned: EX2 (E4) | wanted under 1 s (K108) | X131; plan, section 9; note N2 | **On one condition (X-EX1-3): it says that the file is old until it has caught up.** 1.5 does not |
| F27 | Wildcards beyond an ending | `*`, `?` | No | experiment planned: EX3 (E3) | none; limit 10 / 20 | plan, section 9 | |
| F28 | A smaller index | | 90 bytes an entry on Windows (part 3) | experiment planned: EX3 (E5) | none | plan, section 9 | |
| F29 | `e` also finds `é` | Yes | No (K105 wants it) | experiment planned: E6 | none | K105; plan, section 9 | Costs memory or time, not known which |

### The data is in the index, not measured

| Id | What a user could do | Everything 1.5 | Kojast today | State | Figures | Evidence that it is held | To build |
|---|---|---|---|---|---|---|---|
| F30 | A name that begins with a text | `startwith:` | No | data is in the index, not measured | none | names and where each ends [code: `blocks/block.rs`] | As F15, at the other end |
| F31 | By the length of a name | `len:` | No | the same | none | the same | Bytes are held; characters have to be counted |
| F32 | By depth | `depth:` | No | the same | none | the column `depths` [code] | |
| F33 | Empty folders | `empty:` | No | the same | none | the next entry is no deeper [code] | A folder that could not be listed looks empty: leave out what is named as a problem |
| F34 | Match case | `case:` | No | the same | none | a bit for each ASCII capital; other names are kept exactly [code] | Search as now, then compare |
| F35 | Whole words | `ww:` | No | the same | none | names [code] | What ends a word |
| F36 | How much one folder holds | Yes | No (K8 wants totals first of all additions) | the same | none | sizes, and all below a folder is one stretch [code] | A sum over F12's stretch; hard links count twice |
| F37 | The other direction: smallest, oldest or last name first | `sort:size-ascending` | No | the same | none | those of F5 and F21 [code] | |

### Needs more held for each entry, or another structure

An entry on Windows takes 90 bytes and the must is 80, so whatever adds bytes starts from a must that is missed.

| Id | What a user could do | Everything 1.5 | Kojast today | State | Figures | Evidence | To build |
|---|---|---|---|---|---|---|---|
| F38 | By time of making or of last use | `dc:`, `da:` | No: the time of change alone | needs more held for each entry | none | `Entry` in `crates/kojast-core/src/entry.rs` | 4 bytes each [estimate] |
| F39 | By attributes, as hidden or read-only | `attrib:` | No: file, folder, link or other | needs more held for each entry | none | the same | |
| F40 | Order folders by what they hold | `sort:size` with folder sizes indexed | No | needs another structure | none | `IDEAS.md`, folder totals | A total for each folder, kept right at every change |
| F41 | Files of equal name or size | `dupe:`, `sizedupe:` | No | needs another structure | none | | The data is held; all matches must be put in groups, as in F23 |
| F42 | Properties: length of a song, size of a picture | Indexed on request | No | needs more held for each entry | none | | Files must be opened |
| F43 | Regular expressions | `regex:` | No | needs a matcher. **Waits by the owner's word (O4, K173): no experiment** | none; 50 / 100 proposed | issue 70, with three ways to do it | One of the three: a crate more, or 300 to 400 lines [estimate] |
| F44 | Several roots or drives in one engine | Yes | No: one engine, one root | needs another structure | none | `tracker/phase-4/carried.md`, table 4 | |
| F45 | Keep the entries of a drive that is unplugged | Offline volumes are kept | No: the engine ends when its root goes | needs another structure | none | `README.md`, "What it cannot do yet" | With F26 |
| F46 | A first listing from the file system's own table | Yes, with rights or its service | No: folders are listed one by one | needs another structure, and administrator rights | none for Kojast | `docs/lessons.md` | An optional helper; the owner leans to no service |

### Asked for, and not planned (issue 168)

Asked for in `tracker/week-2.md` and `tracker/phase-3/plan.md`, "Next phase". What each costs was not measured. A view hides when the question is asked and counts what it hides; nothing is left out of the index.

| Id | What a user could do | Everything 1.5 | Kojast today | State | Figures | Evidence | To build |
|---|---|---|---|---|---|---|---|
| F48 | See "my files" first, with everything one switch away | not known | No: the default view is `all`, and the only other is `tidy` (F10) | not planned: K30 keeps `all` as the default | none | issue 168; K30 | A rule for dot-names, package caches and temp folders; for hidden and system files on Windows more held for each entry (F39) |
| F49 | Leave out what `.gitignore` and the `.ignore` files of `fd` and `ripgrep` name | not known | No: they are not read | not planned: K30, which also leaves out the crate `ignore` | none | issue 168; K30 | The files would have to be read and their rules followed |
| F50 | Search "this project" | not known | No | not planned; half of it is F12 | none | issue 168; K252 for F12 | Finding the project's folder: knowing where repositories are |
| F51 | Be told of a move as one event | not known | No: a name that goes and a name that comes | not planned; no decision names it | none | issue 168; `tracker/phase-3/plan.md`, "Next phase" | not known |
| F52 | Ask, and wait until the index has caught up | not known | No: a file made a moment ago can be missing under `complete`, and who needs its own change asks again | not planned: K54 left it for a later phase | none | issue 168; K54 | not known |

### Outside this ledger

| Id | What | State |
|---|---|---|
| F47 | The contents of files (1.5 indexes them on request [claimed]); the window's own features: tabs, preview, bookmarks, renaming many files, servers over HTTP and FTP | not the engine's job |

## 2. Beside Everything 1.5

All [measured] on 2026-12-31. Reference is 1.4.1 with its service, over all it holds (about 1.2 million entries: it has an exclusion list); 1.5 is build 1427, portable, without service or rights; Kojast is `e3a3da4`. Files: `spikes/everything15/README.md` and `results/` beside it, X131.

| | 1.4 with its service | 1.5 without | Kojast |
|---|---|---|---|
| **`C:\Code`, 730,000 entries** | | | |
| From nothing until searchable | not asked | 8.6 and 8.7 s | 4.4 s, once |
| Private memory at rest | 164.7 MiB | 59.1 MiB | 61.5 MiB |
| `e`, first 100 rows | 12.7 ms | 6.8 ms | 2.1 ms |
| No match | 15.4 ms | 3.8 ms | 0.9 ms |
| A change is seen (median by kind) | 0.52 to 1.03 s | 0.37 to 0.91 s | 0.02 to 0.03 s |
| Ready after a restart | 1.2 to 1.5 s (`docs/lessons.md`) | 0.23 to 0.28 s, with an old index | has no file: scans again |
| **Whole drive, 2.76 million entries** | | | |
| From nothing until searchable | not asked | 34.2 and 34.3 s | 18.4 s, once |
| Private memory at rest | 139.9 MiB | 225.8 MiB | 241.7 MiB |
| `e`, first 100 rows | 12.6 ms | 17.5 ms | 6.4 ms |
| No match | 15.2 ms | 14.8 ms | 2.7 ms |
| Everything it holds, first 100 rows | 2.2 ms | 0.42 ms | 0.79 ms |
| A change is seen (median by kind) | 0.50 to 1.01 s | 0.39 to 0.91 s | 0.04 to 0.05 s |
| Ready after a restart | not asked | 0.69 to 0.77 s, with an old index | has no file: scans again |

Two things found about 1.5:

- **After a restart its index is old and it does not say so.** A file made while it was off was not shown in any start; on `C:\Code` it was waited for up to 10 minutes (X-EX1-3, X131).
- **It leaves out one folder that is on the disk,** with 37 matches for `index`, also on a quiet machine. Why is not known (X-EX1-4, X132).

## 3. Findings that are no capability

- **On Windows the process shows about three times what the program holds,** as the system's heap keeps what was given back [measured, hosted; W40s-2, `a660d75`].
  - Our own bytes: 36 to 37 an entry over four million changes, the second million x 1.007 to x 1.010 of the first, all of it explained by longer names in the test (runs 53031243665 and 53031248539). No leak of ours was seen; one below about 0.3 bytes a change would not be.
  - The heap keeps 78 to 89 bytes an entry that nobody uses (run 53038678813).
  - Reading the feed into one buffer that is used again cut what is asked for in a million changes from 173 to 42 GiB, and the process did not shrink (run 53038970353).
  - **Not tried, and the first thing to try:** fewer copies of changed blocks for each published state (X-W40s-2-3, for W40).
- **Musts that are missed** [measured, the quiet round of 2027-01-02, `TRACKER.md`], each with its task and its issue: 89 and 92 bytes an entry on Windows against 80 (W27b, #240); right after a burst of 20,000 files in 5.66 s against 3.3 (W28a, #241); the process in the second million of changes x 1.119 and x 1.057 of the first against 1.05, and 93.7 and 105.0 bytes an entry after 500,000 changes against 80 (W40, #242). The peak while all rows are sent, missed at Mark 1, is met: 1.03 times what is held by path and 1.20 by size against 1.25 (W26d2, `f1647de`).
  - `cargo xtask bench-compare` names the missed ones itself since T5 (`312d088`), and apart from them the musts without a figure: `memory_after_2m_changes` and `memory_per_entry_after_500k_changes` on the code tree, and `start_from_saved_index` (F26) on both Windows trees. No session measures the first two; the quiet round took them by the soak. On hosted Windows the process held x 1.17, 1.152, 1.045 and 0.994 in the second million of changes over the first, in four runs (W40s, W40s-2), where 1.05 is wanted; what the program itself holds, which the soak judges since W40s-2, x 1.007 and x 1.009.
- **Issue 128, Windows,** a file saved through a short path that could be missing for good: repaired by W45-4 (`0f074b1`). What is left of it: issues 157, 158, 170 and 231. Issue 204 is repaired by W45-5a (`a0402c1`).
- **Slow, and right** [measured on a quiet machine or in three hosted runs]: after a short name goes beside 30,000 files the engine is behind for 1.42 to 1.91 s, where it was under 0.1 (#237); 20 short-lived folders a second beside as many files keep it behind all the while (#153); one more mount beside 10,000 on Linux is followed after 103 to 126 ms, where it was 62 to 88 (#239).
- **Left by the readers of landings 44 to 46:** in the window, next rows asked for twice and an earlier asking that ends the waiting (#249), engines that stay unknown and four long waits (#255); in the search below a folder, a beginning that is found by stepping over every neighbour, 1.8 to 2.7 ms among 100,000 folders on a machine in use, and a check that asks for only some of the folders (#252). In the checks: a wrong row told as "could not compare" (#254), and a mount test that is red now and then (#238).
- **Issue 122, Linux:** a new mount with the same line in the table of mounts can be missed [code, not reproduced]. No task.
- **`kojast --help` and `kojast search --help` are refused** as an unknown option, with exit code 2 and the usage text [measured, the build of `e0f25ad`]. No task.
- **What agents do with files** was studied for the owner on 2026-12-31. Its summary is part 4 of this ledger; the counts behind it stay outside the repository.

## 4. What coding agents ask about files, and what that means for Kojast

In the repository by the owner's word of 2027-01-01. A study for the next plan, not a capability: nothing here is built or decided. Its proposals are numbered A1 to A5 so that a plan can cite them.

2026-12-31. From some tens of thousands of tool calls in one developer's coding-agent transcripts, counted by a script that printed only counts and shapes; the rest from general knowledge. One machine and few projects: the shares are indications. Kinds were guessed from the commands. Times are upper bounds, from small samples for the searches.

**Answer.** Yes, as a small command for "where is it", "what is newest" and "is it really not there", above all outside the current repository. No, as a replacement for an agent's everyday file tools: most of what agents do is reading known files, and inside a repository today's tools are fast enough.

### Findings

1. **Searches an index could answer are about 3% of file questions** (name, kind, age, size, number, tree). Reading known files and looking for text in them are about two thirds.
2. **They cost well under 1% of tool time.** An index will not make agents visibly faster on average.
3. **The tail is slow, and lies outside the repository:** 0.5 s in the middle inside the project, about 7 s elsewhere below the home folder, with tens of seconds at worst.
4. **A saved call is worth more than a faster one:** between a result and the next call pass 3.7 s in the middle.
5. **Agents used the shell, not the special tools.** Glob was a rounding error beside `find`, `ls` and `Get-ChildItem`. Half of the shell calls with a file question held more than one kind.
6. **Three in ten searches for a file by name threw the error text away,** so an empty answer could not be told from a refused folder. Kojast's `complete`/`partial` answers exactly this.
7. **Agents cut answers themselves:** a third of name searches and four fifths of "the newest" ended in `head` or the like, without a total. More than a quarter left out tool folders by hand.
8. **Half of all folder listings were of a folder already listed in the same session,** but walking folder by folder and hunting for one name were rare.
9. **Part of a name is asked more often than an ending,** and "the newest" more often than either.
10. **The missing piece is the search below a folder.** Experiment E1 measured it as cheap. It is in the product since 2027-01-02 (`b836184`), after this study.

### The main table

Kojast: *today* is built; *E1* is measured in an experiment and was not built then (the search below a folder is since `b836184`); *E2, E3* are experiments to come.

| Question | How often | Today's tool, median / slowest tenth | Kojast | Gain for an agent |
|---|---|---|---|---|
| Read or edit a known file | about half | Read, `cat`: under 0.1 / 0.4 s | never | none |
| Text in files | about a quarter | ripgrep, `git grep`: 0.2 to 0.3 / 1 to 3 s | never | none |
| Changed since a commit | 7% | git: 0.6 / 3.4 s | never | none |
| What is in this folder | 6% | `ls`: 0.3 / 1.4 s | E1, children only still to add | small |
| Does this path exist | 5% | `test -f`, `stat`: 0.4 / 3 s | nearly today | none |
| Everything below a folder | 1% | `git ls-files`: 0.4 / 1.2 s | E1 | small in a repository |
| Newest, changed lately | 0.6% | `ls -t`, `find`: 0.9 / 12 s | E1 | **large** across big trees |
| How many files | 0.5% | `find`, `wc -l`: 0.6 / 3.5 s | today for a name; E1 below a folder | middling |
| Where is a file, by name | 0.5% | `find`: 0.7 to 1 / 7 to 15 s | today over one root; E1 below a folder; E2 paths; E3 `*` | **large** outside the repository |
| All files of a kind | 0.2% | `find`, Glob: 0.5 / 1.2 s | roughly today; E1 exactly | small in a repository |
| What is big | 0.2% | `du`, sorting: too few timed | files: today and E1; folder totals: no experiment | large, if totals are built |
| Anywhere on this machine | rare; common for desktop agents | avoided, or up to minutes | today, if an engine runs on the drive | **largest** |

### Judgement

- **Command line first, a thin MCP server later.** Agents with a shell chain and pipe; a command costs no tokens until it is used. MCP is for agents without a shell, which are also those that look for documents across a machine.
- **The answer's form:** JSON Lines, the trust in the first line (agents cut off the end), paths relative to the folder asked about, 50 rows and the total, tool folders hidden and counted, an exit code that tells "none" from "none, but some folders could not be read".
- **The engine must already run.** A first scan takes 3.7 s for 660,000 entries and 18.5 s for 2.75 million: longer than `find` takes in one repository.
- **Agents must be told about it,** in two lines of their instructions, for use outside the repository. Inside one, `git ls-files` and Glob stay right.
- **Risks:** a false "complete" makes an agent write a second file; an index of a whole drive shows an agent, and its provider, every file name; secret files show up by name; a file name can carry an instruction. Folders an agent may ask about should be set by the owner.

### Proposals

A1. **Replay before building.** Ask the counted questions of today's tools and of the E1 prototype on the same tree. Takes a script and a measuring window. Measure: right rows, time, size of the answer, the share that can be asked at all (at least 80%).
A2. **E1's forms in the product:** below a folder, exact name, ending, time, newest first, count only, children only. Takes a new protocol number and the checks for each form. Measure: the speed limits already set, and the replay.
A3. **An answer made for agents on the command line,** as above, with `--help` and several questions in one call. Takes client work, no new index. Measure: bytes for each answer; whether agents judge "missing" rightly when a folder was refused or the index is behind.
A4. **An engine that is simply there,** started from a saved index and honest until it has caught up. Takes experiment E4 first. Measure: time to the first honest answer; no false "complete" under churn.
A5. **A trial with real agents, which decides about MCP.** Some twenty tasks with and without Kojast. Takes 2 and 3. Measure: tasks right, calls, tokens, and how often the agent chose it unasked.

## Built since

The figures are E1's, in the experiment's own process; the built forms were not yet measured on a real tree (DK-O1).

| Id | What a user can do | Figures | Built by |
|---|---|---|---|
| F12 | Search below one folder: `C:\dir report`, `"/srv/my dir" report` | 0.02 to 0.65 / 0.03 to 3.06, by the share it holds; limit 10 / 20 | DK-C4-1, `b836184` |
| F14 | Type that folder in another case; of folders that differ only in case all are searched | up to 0.1 more | DK-C4-1, `b836184` |
| F22 | Nothing new to see: where a folder ends, found by binary search. Where it begins is not (#252) | under 0.001 against 0.65, for 1.4 million entries | DK-C4-1, `b836184` |
