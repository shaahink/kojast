# Compact index experiment (W17)

2026-12-29. Prototype: `spikes/live-index`. Raw output: `bench/results/raw/compact-index-w17-2026-12-29.log`.

## Verdict: **go**

- Go with one list of small blocks that takes changes in place, not with the base, delta and merge of `docs/architecture.md` section 7.
- Speed is far inside the target: 0.2 to 9 ms where the map takes 23 to 2,000. One question missed 20 ms, on the whole drive after many changes.
- 80 bytes per entry holds for the index at first and after 500,000 changes, but **not without end** (93 after two million), and **probably not for the whole engine** until its list of watched folders is made smaller too.

**All times are rough.** Another worker was compiling and testing on the machine throughout, and the same search swung by a factor of two. The ratios to the map, taken in the same process, are safer than the times. Sizes are not affected.

## What was built

1. **Blocks** (the winner). All entries in path order, in blocks of up to 512: names in lower case side by side, a bit per byte for capitals, and columns for depth, size, time and kind.
2. An entry has no parent number. Its parent is the nearest entry before it that is one less deep, so everything below a folder is one unbroken run, and nothing is renumbered when entries come, go or move.
3. A change rewrites one block. A copy of the list of blocks is a snapshot, so questions go on while changes are made. There is no merge.
4. **Delta** (the design's way). The same blocks as a base that never changes, a mark for each entry that is gone, a sorted map of new entries, and a merge in a second thread that writes a new base.
5. Both search on all 8 threads. "Map" is the product's own map with `kojast::search`.

## Results

Milliseconds are medians of 21, whole answer with the first 100 rows. Bytes per entry are the private memory of a process that holds only the index.

| | Target | `C:\Code`: blocks | delta | map | Whole `C:\`: blocks | delta | map |
|---|---|---|---|---|---|---|---|
| Entries | | 646,374 | | | 2,728,467 | | |
| **Bytes per entry**, after 20 questions | 80 | **42** | 42 | 237 | **46** | 47 | 255 |
| with 100,000 changes, after 20 more questions | 80 | **71** | 79.5 | 244 | **69** | 57 | 257 |
| after a merge | 80 | no merge | 69 | | no merge | 54 | |
| after 500,000 changes (delta: merged every 100,000) | 80 | **76** | 92 | 263 | **71** | 64 | 264 |
| **Queries**, nothing changed: no match | 20 | **0.2** | 0.2 | 79 | **1.8** | 1.9 | 514 |
| `e` | 20 | **2.7** | 2.0 | 82 | **7.4** | 8.2 | 437 |
| `package json` | 20 | **0.6** | 0.6 | 85 | **5.2** | 5.6 | 888 |
| a rare name | 20 | **0.3** | 0.4 | 72 | **3.9** | 3.4 | 963 |
| below a folder (178,411; 101,190 entries) | 20 | **0.2** | 0.2 | 23 | **1.3** | 0.6 | 66 |
| the 100 largest | 20 | **1.3** | 1.4 | 262 | **5.8** | 6.2 | 2,051 |
| **With 100,000 changes in:** no match | 20 | **0.8** | 7.0 | 148 | **3.3** | 9.3 | 565 |
| `e` | 20 | **1.9** | 9.3 | 110 | **7.5** | 14.5 | 543 |
| the 100 largest | 20 | **1.9** | 12.7 | 413 | **14.7** | 43.4 | 3,609 |
| **That folder moved**, as one change | | **0.2** | 233 | 871 | **0.2** | 118 | 689 |
| as the product sees it: removed, then each name again | | **1,115** (a) | (b) | 1,319 | **942** (a) | (b) | 1,061 |
| `e` meanwhile, median and worst | 20 | **1.9, 2.9** | (b) | | **7.6, 10.6** | (b) | |
| **100,000 mixed changes**, nobody asking | | **1,261** | 1,126 | 1,133 | **1,380** | 873 | 1,370 |
| `e` meanwhile, median and worst | 20 | **6.6, 47** | (b) | | **10.2, 14** | (b) | |
| **Merge**, nothing else going on | | none | 335 | | none | 2,735 | |
| while changes go on | | | 556 | | | 4,352 | |
| of it, everything stands still (start + end) | | | 12 + 52 | | | 25 + 184 | |
| `e` meanwhile, median and worst | 20 | | 6.5, 54 | | | 14, 191 | |
| peak memory, MB | | | 75 | | | 275 | |
| **Build** from the walk's result, after a walk of 3.9 s; 44 s | | **226** | | | **1,788** | | |

(a) With another thread asking `e` all the time, which slows the changes; the map had nobody asking. (b) Not measured.

- **Missed 20 ms:** `e` sorted by size on the whole drive took 8.5 ms at first and 25 and 23 ms in two later rounds. Plain `e` there takes 29 to 49 ms on one thread, so the target needs the parallel search.
- **What the structures hold** is less than the process: 34 bytes per entry at first, 38 after 100,000 changes, against 42 and 71. The rest is room the Windows heap keeps between buffers of changing sizes. Packing all blocks anew brought 76 back to 66 only.
- **Most of the gap for the 100 largest is the product's full sort:** without it the map needs 9 ms on `C:\Code`.

## Checked against the map

500 seeds of 200 changes each on made-up trees of up to 488 entries: 100,000 changes, 6.6 million answers compared, 5,615 merges, 30,951 changes made during a merge. **No mismatch.** On the two real trees every entry was compared after each stage, also with none.

The check itself was tested with ten faults put in by hand. It missed one, a match running over the end of one name into the next; three texts were added, and all ten are now caught. The changes are made to the model by a few lines copied from `live.rs`, not by `live.rs` itself.

## What broke or surprised

- **Memory grows with scattered changes.** On `C:\Code` it passes 80 bytes after about 700,000 changes spread over the whole tree and is at 93 after two million, still rising slowly (part of that is that entries became fewer). Real use keeps to fewer folders [estimate].
- **The index is not the whole engine.** `kojast watch` holds 265 bytes per entry (W15) and the map alone 237 here. The other 28 or so are mostly the paths of watched folders in `live.rs` [estimate]. Added to the blocks: about 70 at first and **about 100 after 100,000 scattered changes**.
- **Names in other scripts took 141 ms** in a first version (that run is not in the raw file). Now stored in lower case, they take 2 ms. With every Latin letter made Cyrillic the structures alone hold 66 bytes per entry on `C:\Code` and 79 on `C:\`, so such a machine would miss 80.
- **The move costs nothing; learning of it does.** The product sees a removal and reads the folder again. The 0.2 ms need the feed to report a move as one event.

## Tried and dropped

- **Base, delta and merge:** as small, but questions slow down with the delta, a folder move fills it, and a merge nearly doubles the memory and stops everything for up to 0.2 s.
- **Each distinct name once** (27% of names are distinct): 13.5 bytes per entry for names where the blocks need 22, and `e` three times as fast on one thread. Dropped because changes would need a table of names with counts; the next step if memory matters more.
- **Blocks of 64 to 2,048 entries:** 256 to 512 is the balance between memory and the cost of a new name.
- **Against the growth of memory:** cutting buffers in steps gave no gain; the allocator mimalloc was worse (80 to 86 after changes).

## Not in the prototype

Refused and failed folders; the view `tidy`; the ordering rules, watches and listings of `live.rs`; saving and loading; an order by time; cancelling a search. Linux was not run. Nothing here is a finished index.

## What it would take

- **Size:** the blocks and their search are about 1,100 lines here, to be written again with tests. Then `live.rs`, `answer.rs`, `view.rs` and `store.rs` move from a map of paths to it. Two or three tasks the size of W14 [estimate].
- **Keep** the map as the model in the tests, and this check.
- **Risks, largest first:** (1) memory after long use: try one buffer of fixed size per block, not tried here; (2) the folder list in `live.rs`: give a folder a mark in the index instead of its path; (3) a wrong depth misplaces everything after it without an error, so the check must run in the gate; (4) saving: blocks can be written one by one, but no format was tried.
- **For the owner:** this replaces "base plus delta" in section 7 of the design.
