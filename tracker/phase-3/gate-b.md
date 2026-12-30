# Gate B: the engine answers from the blocks

2026-12-30, judged by the orchestrator on `b02d64e`, the code of W26b. **The switch is merged; two musts are missed, the stop rule is not.** Old is `7c4512b`, the start of the phase. Medians; ms unless said.

**Point 1, the gate:** full, GREEN on both systems (`w26b.md`; Linux red once in "churn, faulted", X55, then green). **Point 2, shadow mode:** no difference in 100 churn seeds on each system and through a scan and a burst of `C:\Code` and of the corpus, packing included, on the tree of X58 (`w26b.md`).

**Point 3, the figures,** by W21's command, Everything 1.4.1.1032 in the Windows sessions, asked first:
| | `C:\Code`, 703,255 entries: Everything / old / new | Whole drive, 2,787,293: Everything / old / new | Linux corpus, 1,146,501: old / new |
|---|---|---|---|
| First scan, s | – / 7.55 / 3.84 | – / 34.86 / 18.17 | 11.08 / 7.02 |
| Held after the scan, MiB; bytes an entry | – / 180.8, 270 / 58.8, 88 | – / 749.2, 282 / 240.9, 91 | 363.1, 332 / 173.8, 159 |
| No match | 14.7 / 71.5 / 0.83 | 14.3 / 323.5 / 2.50 | 129.3 / 1.22 |
| `e`, 100 rows | 12.8 / 76.3 / 1.66 | 13.0 / 343.9 / 5.27 | 131.6 / 2.20 |
| `e` by size | 21.2 / 261.0 / 2.44 | 21.9 / 1,004.8 / 7.34 | 497.6 / 3.76 |
| The other ten questions | 5.2 to 19.9 / 65.5 to 84.1 / 0.62 to 1.25 | 4.9 to 22.8 / 270 to 532 / 0.85 to 3.62 | 108.6 to 146.9 / 0.68 to 1.71 |
| One command (`kojast search`) | – / 85.4 / 10.7 | – / 380.2 / 12.5 | 156.2 / 3.25 |
| A file made, seen; removed, seen | – / 163.9, 91.8 / 3.26, 1.57 | not made | 143.1, 158.5 / 2.03, 2.74 |
| 20,000 files made: right after the last, asked after; asked throughout, s | – / 6.59, 10.88 / **10.71, 16.73** | not made | 0.13, 0.28 / 0.00, 0.00 |
| A question during that | – / 176.6 / 1.36 | not made | 193.0 / 1.48 |
| Held after the bursts, MiB | – / 192.7 / 64.6 | not made | 525.6 / 174.9 |
| Right after a loss of events, s | – / 9.69 / 3.62 | not made | 18.14 / 6.76 |
| Peak with all rows asked for, MiB | – / 344.2 / 207.4 | not made | 585.3 / 367.8 |

Records: `2026-12-30-1904-b02d64e-code-windows`, `2026-12-30-1935-b02d64e-whole-drive-windows`, `2026-12-30-2003-b02d64e-linux-linux`. Everything holds 1,210,787 entries, having 47 exclusion patterns, and is asked over all of them; the two are asked over different connections, and its 100 rows are in order of name, Kojast's of path. **Two of the three records say "disturbed":** when the session of `C:\Code` ended OneDrive's service had 99% of a processor, and when that of Linux ended a task of the system's restore points had 61%; no section failed, and the six and twelve rounds agree with each other. The owner let the first stand (K128); the run let the second stand by the same reason, since it judges no stop rule, and takes it again at the close. The record of the whole drive is quiet. An earlier session on Linux was ended by the orchestrator's own tooling for want of memory in its fourth round and left no record; the old engine held up to 809 MiB there after a loss.

**Point 4, the stop rule: not met, by far.** Against Everything over all it holds, every one of the 13 questions takes 0.06 to 0.13 times as long on `C:\Code` and 0.14 to 0.41 times on the whole drive, where Kojast holds 2.3 times as many entries; 1.5 is allowed.

**Musts missed (K108, `bench/targets.toml`):**
- **The index is right later after a burst while a client asks without pause** (1.63 and 1.54 times the old; must 3.3 s). Cause, shown by two rounds each outside the records: with about 20 questions in all, old and new are right 3.6 to 3.8 s and 3.5 to 4.3 s after the last file; asked without pause, 7.5 s with 49 questions answered and 10.9 to 11.4 s with 9,000 to 9,500. The owner thread makes every answer, and now makes 190 times as many (X62). W26c takes answers off it and is the next task.
- **Bytes held for an entry:** 88 and 91 on Windows, 159 on Linux, where 80 is wanted (stretch 90 on Linux). The entries themselves are about 42; the rest is beside them (W27).
- **The peak with all rows asked for** is 3.35 times what is held at rest; 1.25 is wanted (W26d). As before the switch, where it was 1.88.

**Point 5, the readers.** The second reader of W26b, by reading: lesser points only; none of the six ordering rules could be made false on the blocks; a helper of the pool cannot outlive a search (X64). **Then by running,** on Windows, with a harness kept outside the repository: random calls through `Live` over the map and over the blocks, everything compared after each call and both against a made-up disk at rest, 2,012 sequences of 829,765 calls with 39,580 losses of events, 85,040 refusals and 94,409 void listings, **packing by the product's own rule** met 25,201 times: no difference. Packing in more than one step was met in the 12 large sequences only, 20 times; a fault put there by hand was missed until the trees were made large, and seen then. `kojast index` of one tree of 5,598 entries, 109 of them not valid Unicode, by the build before and the new one: the files are equal byte for byte. The pool at 1, 2, 3 and 8 threads with every row asked for: no difference in 22.4 million rows. **And one thing slower (X69):** an answer with every row of a large search takes longer, 432 ms where it took 355 by size and 371 where it took 245 by path, for 200,000 entries. The cold reader of the whole difference to `main`: one finding of the first kind, older than the phase and not in the new index: on Linux a file changed through a shared memory map keeps its old time in the index, since the system reports no such change (X61, before the third stretch); six of the second kind, in the documents, set right with this merge (X63).
