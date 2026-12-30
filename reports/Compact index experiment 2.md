# Compact index experiment 2 (W24a)

2026-12-30. Prototype: `spikes/live-index`, measured at `b5e1dcd`, frozen after it. All figures are medians from the 23 records listed at the end, unless marked.

## Result

- **Gate A's two numbers hold on both real trees.** The slowest standard question takes 2.1 ms on `C:\Code` and 7.0 ms on the whole drive (limit 20). The index alone, filled in scan order and packed, holds 54.9 and 55.3 private bytes per entry with a listing as one change, 57.6 and 62.9 name by name (limit 65).
- **Keep the block of the first experiment.** One fixed buffer per block holds 13 to 32% more memory after 500,000 changes, not less.
- **Apply a listing as one change.** It fills the whole drive in 4.0 s; name by name takes 14.0 s.
- **Our own pool** meets W24's rule, at 146 lines. With eight clients at once, threads help little.
- **Packing right after the scan does not do what the plan expects:** it raised private memory on every tree and hardly made questions faster. W24 has to look at that rule again.
- **Memory still grows under scattered changes.** On `C:\Code` it passes 80 bytes per entry somewhere between 500,000 and two million changes.

## How it was measured

- **Trees:** `C:\Code` 700,455 entries; whole drive `C:\` 2,770,735; corpus on Linux 1,146,498; the names of `C:\Code` made non-Latin, 700,455; made up from the whole drive, 10,000,482.
- **Scan order:** eight listers recorded the order in which listings arrived. The file was then replayed, a listing at a time.
- **The index alone:** private bytes (Linux: `RssAnon`) of a process with the index, minus the same process just before filling. Three processes each; one at ten million.
- **Structures:** what the index itself counts. The rest of the private bytes is the heap.
- **Questions** were asked inside the process, not over the pipe. They return the total and the first 100 rows. Blocks 101 samples, map 21 (6 at ten million). Every answer was compared with the map's.
- **The machine was quiet,** with one exception: the record of point 5 on Linux says `in_use` (16% load before it began).

## Points 1, 3 and 4: filled as a scan fills it

Private bytes per entry. The first experiment filled from a sorted list and measured after 20 questions: 42 on `C:\Code`, 46 on the whole drive.

| | `C:\Code` | Whole drive | Linux | Non-Latin | Ten million |
|---|---|---|---|---|---|
| Sorted fill, before; after 20 questions | 41.2; 44.0 | 45.4; 48.0 | 38.5; 39.3 | 67.1; 70.5 | 44.4; 46.7 |
| Name by name: filled | 48.2 | 52.5 | 47.6 | 81.7 | 50.2 |
| **then packed** | **57.6** | **62.9** | **53.5** | 86.8 | 59.5 |
| Listing as one change: filled | 46.7 | 50.7 | 39.9 | 77.7 | 48.1 |
| **then packed** | **54.9** | **55.3** | **45.9** | 79.5 | 57.9 |
| Structures: filled by listing; packed | 34.6; 34.2 | 42.7; 42.3 | 38.0; 37.7 | 56.0; 55.5 | 42.5; 42.1 |
| Map, name by name | 227.9 | 245.6 | 210.1 | 287.1 | 250.7 |

Everything holds 110.6 on 1.15 million entries (whole program, not the index alone).

| Time to fill, s (reading the file included) | `C:\Code` | Whole drive | Linux | Non-Latin | Ten million |
|---|---|---|---|---|---|
| Name by name | 2.9 | 14.0 | 4.2 | 6.1 | 56.3 |
| Listing as one change | 0.9 | 4.0 | 1.3 | 2.1 | 17.0 |
| Map, name by name | 4.7 | 22.2 | 5.0 | 6.0 | 86.7 |
| Packing | 0.2 | 0.9 | 0.3 | 0.7 | 3.5 |

**Packing a fresh index raises memory.** Filled in scan order, it is so on Windows and on Linux, by 1.8 to 10.4 bytes per entry, although the structures shrink a little. Twenty questions later it is still so.

- Known: packing makes fewer, fuller blocks (`C:\Code`: 2,005 become 1,369). It frees each old block after copying it, so old and new do not lie side by side as wholes.
- Likely, not shown: the new columns are longer than the holes the old ones leave, so the heap takes new room and keeps the holes. The fixed buffers fit this: with one size for all, packing lowered them by 7 to 25 bytes on Windows and changed nothing on Linux.
- Not measured: the heap by size of buffer, giving memory back on request, packing into a new process.

**Non-Latin names** (89% of names are not ASCII) cost 79.5 against 54.9. Of the 24.6 bytes, 21.3 are in the structures:

- 11.7 are the names' own bytes: 28.6 per name against 18.2, and a capital bit for each.
- 9.5 are the prototype's way of storing. A name with a capital that is not ASCII (17% of these names) is kept a second time in a buffer of its own. (Counted from the replay file, not in a record.)
- The remaining 3.3 are the heap.
- A better form: use the capital bit for every letter whose small form has as many bytes, so that only the rare rest is kept twice.

### Questions, ms

Blocks filled by listing and packed, all processors. "First" is the first experiment.

| | `C:\Code` first | now | map | Whole drive first | now | map | Linux | map | Non-Latin | Ten million | map |
|---|---|---|---|---|---|---|---|---|---|---|---|
| No match | 0.2 | 0.42 | 69 | 1.8 | 2.09 | 336 | 1.24 | 113 | 0.60 | 6.7 | 1,314 |
| `e` | 2.7 | 1.31 | 75 | 7.4 | 4.96 | 331 | 2.52 | 110 | 1.71 | 16.8 | 1,224 |
| `e` by size | | **2.10** | 256 | 8.5 | **6.98** | 1,047 | **3.62** | 376 | 2.42 | 25.0 | 5,282 |
| Common ending | | 1.22 | 80 | | 3.04 | 365 | 1.68 | 130 | 1.47 | 9.5 | 1,466 |
| Exact file name | 0.3 | 0.45 | 62 | 3.9 | 2.54 | 278 | 1.28 | 101 | 0.80 | 6.7 | 1,194 |
| `package json` | 0.6 | 0.67 | 72 | 5.2 | 2.37 | 349 | 1.54 | 116 | 0.62 | 6.7 | 1,299 |
| Below a folder | 0.2 | 0.23 | 6 | 1.3 | 0.28 | 28 | 0.83 | 14 | 0.23 | 0.4 | 28 |
| 100 largest | 1.3 | 1.24 | 290 | 5.8 | 3.29 | 1,640 | 2.06 | 481 | 1.27 | 10.7 | 5,984 |

- **Known for Everything:** 14 ms for no match and 13 ms for `e`, from a connected client, over 1.19 million entries. That is another session and another path, so it is no ratio.
- **The slowest 1%** of `e` by size: 2.7 ms on `C:\Code`, 10.0 on the whole drive, 34.5 at ten million.
- **One thread is not enough on the whole drive:** `e` 24.3 ms and `e` by size 33.6. A machine with one processor would miss 20 ms there. On `C:\Code` one thread takes 5.3 and 7.8.
- **Without packing** (name by name) the same questions take at most 14% longer; the most in time is 0.75 ms (`e` by size on the whole drive, 7.73 against 6.98).

## Point 2: one buffer of fixed size, and long use

Filled by listing, packed, then changes scattered over the whole tree. Private bytes per entry, structures in brackets.

| Changes | `C:\Code` first | blocks | 16 KB | 8 KB | map | Whole drive first | blocks | 16 KB | 8 KB | Linux blocks | 16 KB | 8 KB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| none | 42 | 57.0 (34.2) | 53.6 (34.1) | 50.1 (34.7) | 228 | 46 | 55.4 (42.3) | 57.2 | 54.7 | 45.9 (37.7) | 53.4 | 52.8 |
| 100,000 | 71 | 68.1 (37.7) | 78.3 (66.1) | 89.3 (68.4) | 236 | 69 | 67.7 (45.6) | 84.6 | 92.3 | 61.6 (41.2) | 74.5 | 73.6 |
| 500,000 | 76 | **67.6** (40.1) | **81.4** (69.3) | 93.2 (71.6) | 254 | 71 | **68.4** (46.3) | **90.3** | 103.3 | **66.6** (42.2) | **75.3** | 77.1 |
| two million | 93 | 82.6 (45.2) | 91.3 (78.0) | 104.5 (80.4) | 301 | | 69.7 (46.9) | 92.3 | 108.8 | 71.4 (45.0) | 80.0 | 82.6 |
| then packed | | 69.9 (42.2) | 67.7 (42.2) | 60.8 (43.0) | | | 65.8 (43.5) | 68.7 | 61.8 | 72.5 (41.8) | 80.0 | 82.6 |

| `e` after 500,000 changes, ms | blocks | 16 KB | 8 KB | map |
|---|---|---|---|---|
| `C:\Code` | 1.45 | 1.54 | 1.66 | 88 |
| Whole drive | 5.86 | 6.42 | 7.11 | 367 |
| Linux | 3.02 | 3.17 | 3.41 | 173 |

- **Why the fixed buffer loses:** a full buffer splits into two half-full ones, and each still costs a whole buffer. Its structures are near twice the blocks'. It keeps the heap tidy, but the empty halves cost more than that saves. It is smaller only right after packing, and only on Windows.
- **The 8 bytes that packing does not give back on `C:\Code`** (structures 42.2 against 34.2) are explained. The test's own new names are long, about 29 bytes. A replay of the changes shows the mean name going from 18.2 to 25.3 bytes, which with the capital bits is 8.0 bytes. By then 68% of the entries carry a name the test made. On the whole drive 24% do, and the names explain 1.17 of 1.2 bytes. (Counted from the replay file, not in a record.)
- **The growth on `C:\Code` from none to two million is 25.6 bytes per entry.** Of that, 8.0 are the longer names, 3.0 are blocks that are not full, and 14.6 are heap that no structure uses. The tree also lost 12% of its entries.
- **No end is shown on `C:\Code`.** From 500,000 to two million the index grew by 13% in bytes (45.4 to 51.1 million). On Linux it was 2%, on the whole drive nothing. There was no look between, so whether it levels off is not known, and the target "under 5% in the second half" cannot be judged.
- **Packing after long use** gives back 15% on `C:\Code`, 6% on the whole drive, nothing on Linux.

## Point 5: threads

400 samples each, median and slowest 1% in ms.

| | rayon | our own pool | started per question | one thread |
|---|---|---|---|---|
| **One client**, `C:\Code`: no match | 0.48, 0.57 | **0.44, 0.46** | 0.82, 0.91 | 1.04, 1.58 |
| `e` | 1.25, 1.46 | **1.15, 1.39** | 1.52, 1.73 | 4.45, 6.70 |
| `e` by size | 2.01, 2.46 | **1.92, 2.38** | 2.28, 2.76 | 6.77, 10.2 |
| Whole drive: no match | 2.02, 2.35 | **1.86, 2.12** | 2.16, 2.45 | 5.34, 7.31 |
| `e` | 4.79, 6.07 | **4.58, 5.70** | 4.88, 5.85 | 20.8, 28.2 |
| `e` by size | 7.02, 8.57 | **6.95, 8.54** | 7.52, 9.38 | 30.8, 38.6 |
| Linux (in use): `e` | 2.44, 3.73 | **1.95, 3.16** | 2.32, 3.88 | 8.10, 13.5 |
| Ten million: `e` | **17.1, 23.7** | 19.4, 25.1 | 21.2, 28.4 | 88.6, 129 |
| **Eight clients**, `C:\Code`: no match | 1.96, 2.31 | **1.90, 2.27** | 5.51, 6.60 | 2.13, 2.65 |
| `e` | 9.73, 12.0 | **8.88**, 12.6 | 12.6, 14.6 | 9.47, **10.6** |
| `e` by size | 17.9, 18.9 | 16.7, 18.9 | 21.0, 23.0 | **15.5, 16.3** |
| Whole drive: no match | 12.7, 14.3 | **10.2, 12.8** | 14.7, 17.2 | 11.5, 14.9 |
| `e` | 46.8, 54.2 | **33.6, 49.4** | 49.8, 54.0 | 45.7, 55.4 |
| `e` by size | 69.3, 75.7 | **53.6, 70.0** | 71.4, 74.7 | 65.5, 78.4 |
| Linux (in use): `e` | 18.8, 23.8 | **9.44, 19.0** | 19.9, 26.3 | 17.5, 23.9 |
| Ten million: `e` | 183, 214 | **145, 184** | 184, 208 | 179, 215 |

- **Eight clients already keep eight processors busy,** so more threads have nothing to add. On `C:\Code` `e` by size is quicker with one thread per client than with our pool.
- **Our pool's lead with eight clients** is up to 28% over `rayon` on the whole drive. At ten million with one client `rayon` leads by 12%.
- **On the whole drive eight clients at once miss 20 ms** in every way, for `e` and `e` by size.
- The first experiment and the map have no figures here.

## Point 6: listed again

| ms, except where said | Name by name (first prototype) | One change | Map |
|---|---|---|---|
| 10,000 children, nothing changed: `C:\Code` | 209, 40 blocks rewritten | **1.1, none** | 57 |
| Whole drive | 217, 40 | **1.2, none** | 71 |
| Linux | 169, 39 | **0.9, none** | 47 |
| 1% edited, ten gone, ten new: `C:\Code` | 241, 40 | **1.5, 31** | 62 |
| The whole tree again, nothing changed: `C:\Code` | 2.3 s, all 1,370 | **0.18 s, none** | 7.3 s |
| Whole drive | 14.6 s, all 5,431 | **0.96 s, none** | 32.5 s |
| Linux | 5.7 s, all 2,241 | **0.40 s, none** | 9.3 s |

## Verdict for each point of W24

| Point | By its rule |
|---|---|
| The block | **As the prototype.** The fixed buffer raises memory after 500,000 changes by 20% (`C:\Code`), 32% (whole drive) and 13% (Linux); the rule asked for a tenth less. For W25: the capital bit for letters that are not ASCII |
| The boundary | A folder's listing **is one change**: a little over 3 times faster to fill, and an unchanged listing rewrites nothing. A folder of 10,000 children listed again costs 1.1 to 1.5 ms. Names touched by events were not in the prototype |
| Who answers a question | Not decided by these figures. A search needs only a snapshot, and every way above ran on one |
| Snapshot and the truth of `complete`; what `complete` promises | Nothing measured; the rules stand |
| Search on several threads | **Our own pool:** 146 lines (limit 150), and with one client its slowest 1% is far inside the must (`e`, whole drive: 5.7 ms, limit 40). With eight clients on the whole drive it is not (`e` 49 ms, limit 40; `e` by size 70, limit 50), and neither is `rayon` (54, 76). The targets do not say how many clients they mean. One processor: on the caller's thread, and then the whole drive misses 20 ms |
| Packing | **The rule does not fit the figures.** Once after the scan costs 4.6 to 8.2 bytes per entry on the real trees (by listing) and saves at most 0.75 ms of a question. The limit of 1.3 on the structures never fires: after two million changes they are at 1.08 times a fresh packing, while private memory is at 1.5 to 1.8 times the structures. Proposal: do not pack after the scan; decide by private memory, on Windows. How an unpacked index then grows under changes was not measured. 20 ms are about 60,000 entries of packing (derived from 0.9 s for the whole drive; packing by ranges was not built) |
| Refused, failed, unwatched | Nothing measured; the rule stands |
| Linux: watch number to folder | For sizing: 144,740 folders in 1,146,498 entries (13%). Windows: 88,810 in 700,455 and 368,536 in 2,770,735 |
| An answer written as it is made; what saving will need | Nothing measured; the note settles them |
| `tidy`, order by size and time | By size is inside the index and holds: 7.0 ms on the whole drive. `tidy` and time were not built |
| The model check | 500 seeds, 100,000 changes, 16.5 million answers, no mismatch, both kinds of block and all four ways to share a search. That run was before the measuring code was added; ten seeds since, also clean. Skipping every fiftieth change was found in 5 of 5 seeds. No check of depths by itself |
| Text for `docs/architecture.md` | The figures above |

## Gate A's two numbers

| | Limit | `C:\Code` | Whole drive | Linux |
|---|---|---|---|---|
| Slowest standard question, median, ms | 20 | 2.1 (`e` by size) | 7.0 (`e` by size) | 3.6 (`e` by size) |
| Index alone, scan order, packed: name by name, as `live.rs` does now | 65 | 57.6 | 62.9 | 53.5 |
| the same, a listing as one change | 65 | 54.9 | 55.3 | 45.9 |

- **By these two numbers: go.** The margin on the whole drive is only 2.1 bytes if names go in one by one.
- **"Over 1.5 times Everything's"** cannot be judged here, because Everything was not in the session. Its known 13 and 14 ms are far above the blocks' figures.
- **The gate asks for the index alone, not the engine.** The engine holds about 28 bytes per entry beside it (finding D1). That would make 83 to 84 fresh and 96 after 500,000 changes, over the must of 80 until W27 [estimate].

## Not measured

- Everything in the same session, and any question over the pipe.
- Names that events touch during a listing; failed and refused entries.
- `tidy`, an order by time, packing by ranges.
- Ten million and non-Latin on Linux; changes on those two trees.
- Private memory between 500,000 and two million changes, or beyond.
- Why the heap keeps what it keeps.
- Real use: changes here are scattered evenly over the whole tree, which is harder than use.
- More than one process at ten million. The made-up trees keep shape, depths and lengths of names, but not how often a name repeats.
- `C:\Code` before the changes holds 57.0 in one record and 54.9 in another, for the same steps. Not explained.

## Records

In `bench/results/raw/`, each named `2026-12-30-<time>-b5e1dcd-prototype-<part>-<tree>-<system>.json`:

- `code-windows`: 012809 fill, 012942 questions, 013028 changes-memory, 013402 changes-questions, 013604 threads, 013639 listed-again
- `corpus-linux`: 013853 fill, 014101 questions, 014208 changes-memory, 014535 changes-questions, 014839 threads, 014928 listed-again
- `non-latin-windows`: 015023 fill, 015310 questions
- `whole-drive-windows`: 015740 fill, 020423 questions, 020731 changes-memory, 021328 changes-questions, 021843 threads, 022013 listed-again
- `ten-million-windows`: 022243 fill, 023158 questions, 023753 threads
