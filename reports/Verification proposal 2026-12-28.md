*This is the verification proposal of 2026-12-28, kept as history and unchanged below this line.*
*The checks that exist are in `docs/verification.md`; what is decided is in `docs/decisions.md`.*

# Kojast verification and evals

How we know the index is right and the numbers are real. Two kinds of check:

- **Tests** answer "is it correct?" They pass or fail and run on every change.
- **Evals** answer "how good is it?" They produce numbers, compared against budgets and against other tools.

Status: proposed on 2026-12-28 and revised the same day after the user-needs research (`reports/Kojast user needs and scale.md`). None of this exists yet. Marks are as in `knowledge.md`, plus **[to verify]**.

## 1. Every claim has a check

| Claim | Check that would fail if it were false |
|---|---|
| The index matches the disk | Churn run: zero differences against a fresh walk |
| It never reports ready too early | Churn run creates files during start-up |
| A missed change is noticed and repaired | Fault runs: overflow, journal wrap, killed helper; health must report each, and the index must converge |
| A damaged index file is never served | Corruption run: every mutated file is rejected or loads to the same contents |
| A crash loses nothing | Kill run: stop the daemon at random points, restart, compare |
| The same query gives the same answer on every system | One query suite, one expected output, run on all three |
| An empty answer is never wrong | Fault runs query during scanning, with a folder denied and with a volume offline; the status must say so each time |
| Unreachable never means empty | Offline run: unmount, drop and reconnect a volume; zero entries lost, each labelled offline meanwhile |
| A user is shown only what they could list | Visibility run: files created in a folder the test user cannot list must not appear |
| Every legal name survives | Name run: invalid Unicode, 255-unit names, both Unicode forms, names differing only in case |
| A scoped client learns nothing outside its scope | Scope run: counts, summaries and `why` are compared with a walk of the allowed roots only |
| Memory and speed are no worse than Everything | Evals against budgets, on the same trees used to measure Everything |
| No GPL code or dependency | Licence check; third-party notices file |

## 2. Tests, from fastest to slowest

### 2.1 Model tests for the core

A deliberately naive second implementation: a sorted map from path to metadata, searched by a plain loop. Random sequences of events are applied to both the model and the real index, and after every step the two must agree on contents, on query results and on all three sort orders. Sequences include merges at random points. goz tests its engine this way [code].

Runs in milliseconds, on every change, with `proptest`.

### 2.2 Simulation for the event contract

The `sim` source in `kojast-fs` plays a scripted or seeded-random file system and misbehaves on purpose:

- events repeated, or arriving after a newer one
- scan results for a folder that a live event has already deleted
- `Lost` in the middle of a scan
- a rename of a folder while its children are being scanned
- a cursor that turns out to be invalid at start

Because the core does no I/O, thousands of such histories run per second. Each ends by comparing the index with the simulated disk. A failing seed is saved as a permanent test.

### 2.3 Fuzzing the parsers

Everything that reads bytes it did not write: file-table records, journal records, the index file loader, protocol frames, the query parser. The NTFS parsers are pure functions, so they are fuzzed on Linux. A short fuzz run is part of CI; longer runs are scheduled.

### 2.4 The churn run

The main end-to-end test, one program, every platform. It runs against a real file system with a real source.

1. Create a tree in a temporary folder.
2. Start Kojast on it, and begin changing files before it reports ready.
3. Apply a few thousand operations from a seeded list:
   - create, delete, rename, move between folders
   - rename a folder with a deep subtree; move a subtree out of the root and back
   - replace a file by renaming another over it
   - change only the case of a name
   - hard links and symbolic links
   - bursts of 20,000 files (the size that pushed `anything` from 251 to 370 MB [measured])
   - names with non-ASCII characters, very long names, names differing only in case where the volume allows
   - names that are not valid Unicode: unpaired 16-bit units on NTFS, arbitrary bytes on Linux
   - a folder made unreadable and readable again; files created inside it meanwhile
4. Wait until the index reports `Live` and quiet.
5. Compare a full dump of the index with a fresh walk: names, parents, sizes, times.

Pass means **zero differences**. It also records how long each change took to become visible, which feeds the live-update eval.

Where it runs:

| Mode | Where |
|---|---|
| Plain mode, all three systems | CI's hosted Windows, Linux and macOS machines |
| Linux helper | A privileged container, locally and in CI |
| Windows helper | A freshly created virtual disk formatted as NTFS, on CI's Windows machines, which run as administrator [to verify]. Locally, one elevated script |
| macOS | CI only; there is no Mac on the development side |

### 2.5 Fault, kill and corruption runs

Variants of the churn run:

- **Fault:** shrink the watch limit so it is hit; overflow the event queue; wrap the change journal with a burst; stop the helper. The health report must name each fault, and the comparison must still end at zero.
- **Offline:** unmount a volume in the middle of a run, and drop a mount without warning. Its entries must stay, labelled offline; answers touching it must say `partial`; ejection must not be blocked; after reconnection the comparison must end at zero.
- **Kill:** stop the daemon without warning at random moments, including during a merge. After restart the comparison must end at zero.
- **Corruption:** flip, truncate and extend the index file. Kojast must reject it and rebuild, or load it to identical contents. It must not crash.

### 2.6 Parity with other tools

- **Windows:** entry count against Everything on the same volume, with every difference explained. `anything` was 5.2% short and nobody had checked [measured].
- **Linux:** entry count and full path list against `find`.
- **Query answers:** result counts for the standard query set against Everything and plocate.

The Windows check needs admin and is run by hand before a release, with the elevated steps in one script.

## 3. Evals

### 3.1 Trees

| Tree | Entries | Purpose | Where |
|---|---|---|---|
| CI tree | 100,000, generated from a seed | Regression gate on every change | Generated in CI |
| Real tree | 1,146,499 | Comparison with the tools already measured | Docker volume `ifs-corpus` |
| Full drive | about 2.68 million | Windows comparison with Everything, plain and elevated | The development machine |
| Large tree | 10 million, generated from the real tree's name and depth statistics | Release gate: every budget applies | Generated on demand |
| Very large tree | 30 million | Churn must still end at zero; timings recorded | Generated on demand |
| Limit check | 100 million, loaded as a synthetic index without a disk tree | No crash, no silent loss, limits behave | Generated on demand |
| Media shape | 1 million long, mostly unique names | The developer tree repeats 57.5% of names; this one does not | Generated |
| Non-Latin shape | 1 million names mostly outside ASCII | The lower-case trick keeps a second copy of such names | Generated |

### 3.2 What is measured

| Measure | How |
|---|---|
| Bytes per entry | Private bytes plus resident mapped bytes of the index file, idle, divided by entries. A mapped index barely shows in private bytes, so private alone would pass without proving anything. Live heap is reported too, and kernel watch memory beside it on Linux |
| First index | Start to `Live`, cold and warm cache, with the entry count |
| Restart | Start to first answered query with a saved index |
| Query time | Engine time, median and 99th percentile, for the standard set |
| Round trip | The same queries through the CLI, to see client overhead |
| Live update | Change on disk to change visible, from the churn run |
| Peak memory | During the first index and during a full-result export |
| Idle cost | CPU seconds per hour and bytes read per hour with no file activity, self-audit included |
| Bytes written | Per day of ordinary use, merges included |
| First query after idle | After hours idle, when mapped pages have been evicted |
| Coverage | Entries found against a reference; every refused folder counted and listed |
| Index file size | Bytes per entry on disk |

The standard query set, fixed so results stay comparable: a selective word (`kernel32`), a single letter (`e`), a common word (`test`), an extension (`.dll`), a prefix, a wildcard, a regular expression, a path term, and a query with no match. Each is run unsorted, by name, by size and by date.

### 3.3 Budgets

Kept in `eval/budgets.toml`; the table is a copy for reading. Reference figures are from `knowledge.md` and the layout prototype.

| Measure | Budget | Best other tool, measured | Prototype, measured |
|---|---|---|---|
| Bytes per entry, private plus mapped | 60 | 85 to 94 (Everything, all private) | 35.4 live heap, 42 resident, index only |
| First index, Windows with helper, 2.7M | 5 s, with entry-count parity | 14.4 s (Everything 1.5); 3.7 s (`anything`, 5.2% short) | not built |
| First index, Windows plain, 2.7M | 60 s to complete, results usable while scanning | none comparable | a plain walk took 149 s; the prototype's rate scales to about 64 s |
| First index, Linux, 1.1M | 10 s cold, 2 s warm | 36.9 s cold, 2.9 s warm (plocate) | 13.0 s cold; 2.2 to 4.1 s warm |
| Restart from saved index | 1 s | 1.2 s (Everything 1.5) | not built |
| Engine time, selective query, 1.1M | 5 ms | 3.9 ms at 2.7M (goz) | 1.3 to 3.9 ms, one thread |
| Engine time, worst query, 1.1M | 20 ms | not separable from client time | 31 ms, one thread |
| Engine time, worst query, 10M | 50 ms | not measured | not built; about 270 ms on one thread by scaling |
| Scoped query, 10M | 20 ms | not measured | not built; experiment 1 |
| First query after hours idle | 100 ms | not measured | not built |
| Live update visible | 1 s at the 99th percentile; 100 ms median where the platform allows | 4.6 s (EverythingX, Linux) | not built |
| Bytes written per day | to be set after the first measurement | not measured | not built |
| Churn differences | 0 | not applicable | not built |
| Entries lost when a volume goes offline | 0 | Everything drops them [claimed] | not built |

The 60 s plain-mode figure and the 10 million figures are engineering judgement, to be revised after the first real measurements.

The prototype misses two budgets as it stands: Linux first index, and the worst-case query. Both ran single-threaded in the slow part (the build sort, and the search), which is the planned fix.

### 3.4 Gating

- **Deterministic numbers gate every change:** entry counts, live heap bytes per entry, index file size, churn differences. These do not vary between runs, so any increase beyond the budget fails CI.
- **Timings gate on the development machine only.** CI machines are too noisy; there, timings are recorded and a change of more than 30% raises a warning.
- **Each eval run writes one JSON file** with the machine, the tree, the commit and every number, under `eval/results/`. The README's figures are generated from the latest file, never typed.
- **Comparison runs against other tools are repeated before any public claim**, at least three runs each, because the figures in `knowledge.md` are single runs.

## 4. CI

| Job | Systems | Runs |
|---|---|---|
| check | Windows, Linux, macOS | `cargo xtask check`: format, lints, tests, licences, doc checks |
| churn | Windows, Linux, macOS | Plain-mode churn, fault, kill and corruption runs |
| churn-privileged | Linux container; Windows virtual disk | Helper-mode churn |
| eval | Linux | CI tree; deterministic budgets gate, timings recorded |
| fuzz | Linux | Short run per parser on each change; long run nightly |

## 5. Done means

A build step from `architecture.md` section 15 is done when:

1. its pass condition holds, shown by command output;
2. `cargo xtask check` passes on all three systems;
3. no budget it touches has regressed;
4. `knowledge.md` has what was learned, and any design decision that changed is updated in `architecture.md`.
