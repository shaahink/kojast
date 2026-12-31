# E1: a search below a folder, filters and orders

An experiment of phase four (`tracker/phase-4/plan.md`, section 9). Throwaway, nothing here is in the product. The blocks in `src/blocks` are copied from `crates/kojast-core/src/blocks` at e3a3da4; `src/blocks/block/filter.rs`, `src/blocks.rs` (the end of a folder, folders in another case) and `src/search.rs` are new.

**Answer.** A search below one folder or five costs about the share of the index they hold, and every filter and every order of the first 100 rows stays under its limit in Gate S on both trees, with no byte added to an entry [measured]. The one thing that Gate S drops as tried is putting *every* match in order: 804 ms by name for 1.9 million matches [measured].

## What was found

- **Where a folder ends.** The product walks the depths of all entries below it: 0.65 ms for a folder of 1,395,704 entries. A binary search over the first path of each block finds the same place in under 0.001 ms and keeps nothing more [measured; the same end for every folder of both trees].
- **Several folders** are stretches side by side; one inside another is dropped. Five folders with 274,265 entries: 0.65 ms for `e` [measured].
- **A folder typed in another case** is looked for level by level when no folder has exactly that path: up to 0.1 ms more [measured]. If two folders differ only in case, both are searched. Case is Unicode's lower case, as in the product's search, and not the table that NTFS keeps [code].
- **An ending** alone is compared with the end of every name: 6.5 ms on the whole drive. Looking for `.rs` as a word first and then checking that it is the end: 2.6 ms [measured]. This is the way to build it for one ending; for several (`ext:mp3;flac`, 9.3 ms) only the first way was tried.
- **Kind, size, time** are columns that are there already: 1.4 to 2.3 ms alone, and 0.6 to 1.6 ms on top of `e`, on the whole drive [measured].
- **An order** of the first 100 costs, on top of `e` on the whole drive, 5.4 ms by name, 2.2 by size, 2.3 by time [measured]. It is a pass over all matches that keeps the best 100, so "rows from a place onward" costs more the further down the place is: at the end it is the order of every match.
- Everything answers some questions without a word faster than Kojast (only folders, everything by name): its times there do not grow with what it holds [measured]; that it keeps such lists sorted is [claimed].

## How it was measured

- In one window with both build places held, 2026-12-31, from 06:32:48 to 06:34:36; tests that disturbed the first 30 s of that window were over by then. 20 samples after one that is not counted; medians. Eight threads, one for each the processor has.
- **Not the same clock.** Kojast: in this program's own process, from the question until 100 rows with their paths are built. Everything 1.4 with its service: over window messages, until the reply is in the asking process. The same questions asked of the engine itself, from another process, took 0.4 to 0.7 ms more on `C:\Code` (E0; its tree had grown by a tenth).
- **Not the same entries.** Kojast: two indexes saved at e3a3da4, 655,755 and 2,750,501 entries. Everything: all it holds, 1,211,955. The time for each million entries is in brackets, then the matches and the entries searched.
- **The folder both hold in full** (group `judged`) has 102,301 entries in each. For those rows "searched" is that folder; that Everything looks at no more than that is not known.
- Everything's order is by name, unless the question says another; Kojast's is by path, and by name in the group `judged`.
- **The answers are right:** `query-spike check` compares 2,000 random questions on made-up trees with a naive matcher over full paths, and `measure` compares every question of the table on the saved index before it times any: no difference. Four deliberate faults (`QUERY_FAULT`) are each seen by `check`.
- "Changed today" is from midnight UTC of the day the index was saved, 71 minutes before that.
- `ext:` here leaves folders out; that Everything means the same was not compared beyond the folder that judges, where the counts agree.

## The table, by Gate S

Milliseconds, median (for each million entries searched); matches of entries searched. All of it [measured]. Limits: 10 ms on `C:\Code`, 20 ms on the whole drive, 25 ms where all matches are ordered. Made by `python spikes/query/everything.py gate`, which also gives the verdict.

| Question | Everything 1.4 | Kojast, `C:\Code` | Kojast, whole drive | Gate S |
|---|---|---|---|---|
| plain: cargo.toml | 19.48 (16.07); 1,549 of 1,211,955 | 0.35 (0.53); 91 of 655,755 | 2.17 (0.79); 1,874 of 2,750,501 | reference |
| plain: readme | 18.33 (15.12); 3,109 of 1,211,955 | 0.51 (0.78); 9,553 of 655,755 | 2.26 (0.82); 16,566 of 2,750,501 | reference |
| plain: test | 20.38 (16.82); 32,635 of 1,211,955 | 0.61 (0.94); 17,858 of 655,755 | 2.48 (0.90); 84,741 of 2,750,501 | reference |
| plain: .rs | 21.82 (18.00); 40,561 of 1,211,955 | 0.77 (1.17); 1,219 of 655,755 | 2.49 (0.91); 41,732 of 2,750,501 | reference |
| plain: .json | 19.40 (16.01); 48,548 of 1,211,955 | 0.94 (1.43); 29,434 of 655,755 | 2.85 (1.04); 119,674 of 2,750,501 | reference |
| plain: co | 19.67 (16.23); 151,447 of 1,211,955 | 0.73 (1.12); 50,953 of 655,755 | 3.25 (1.18); 273,745 of 2,750,501 | reference |
| plain: e | 12.42 (10.24); 799,441 of 1,211,955 | 1.59 (2.42); 490,036 of 655,755 | 6.47 (2.35); 1,918,202 of 2,750,501 | reference |
| plain: package json | 19.12 (15.78); 2,941 of 1,211,955 | 0.70 (1.07); 11,849 of 655,755 | 2.42 (0.88); 22,070 of 2,750,501 | reference |
| plain: zzqqxxyyzz | 14.29 (11.79); 0 of 1,211,955 | 0.35 (0.54); 0 of 655,755 | 1.86 (0.68); 0 of 2,750,501 | reference |
| plain: (everything) | 2.07 (1.71); 1,211,955 of 1,211,955 | 0.22 (0.34); 655,755 of 655,755 | 0.28 (0.10); 2,750,501 of 2,750,501 | reference |
| filter: ext:rs | 3.37 (2.78); 27,300 of 1,211,955 | 1.62 (2.47); 1,034 of 655,755 | 6.46 (2.35); 27,903 of 2,750,501 | build it |
| filter: ext:rs, looked for as a word first | not asked | 0.88 (1.35); 1,034 of 655,755 | 2.62 (0.95); 27,903 of 2,750,501 | build it |
| filter: ext:mp3;flac | 3.89 (3.21); 335 of 1,211,955 | 2.27 (3.46); 52 of 655,755 | 9.30 (3.38); 335 of 2,750,501 | build it |
| filter: test ext:rs | 20.06 (16.55); 627 of 1,211,955 | 0.68 (1.03); 48 of 655,755 | 2.85 (1.04); 642 of 2,750,501 | build it |
| filter: only folders | 0.49 (0.41); 157,045 of 1,211,955 | 0.48 (0.73); 83,890 of 655,755 | 1.36 (0.49); 370,647 of 2,750,501 | build it |
| filter: e, only folders | 2.08 (1.72); 82,777 of 1,211,955 | 1.77 (2.71); 45,771 of 655,755 | 7.10 (2.58); 203,061 of 2,750,501 | build it |
| filter: over 100 MB | 2.24 (1.85); 320 of 1,211,955 | 0.68 (1.04); 7 of 655,755 | 2.26 (0.82); 374 of 2,750,501 | build it |
| filter: e, over 100 MB | 12.00 (9.90); 236 of 1,211,955 | 1.98 (3.02); 6 of 655,755 | 8.07 (2.93); 281 of 2,750,501 | build it |
| filter: changed today | 2.56 (2.11); 14,055 of 1,211,955 | 0.64 (0.97); 1,873 of 655,755 | 1.79 (0.65); 4,238 of 2,750,501 | build it |
| filter: e, changed today | 12.64 (10.43); 8,339 of 1,211,955 | 2.03 (3.09); 1,227 of 655,755 | 7.43 (2.70); 2,505 of 2,750,501 | build it |
| filter: changed in the last 7 days | not asked | 0.61 (0.92); 228,556 of 655,755 | 1.78 (0.65); 407,285 of 2,750,501 | build it |
| order: readme by name | 20.11 (16.59); 3,109 of 1,211,955 | 1.30 (1.98); 9,553 of 655,755 | 2.93 (1.06); 16,566 of 2,750,501 | build it |
| order: readme by size | 26.30 (21.70); 3,109 of 1,211,955 | 0.85 (1.30); 9,553 of 655,755 | 2.49 (0.91); 16,566 of 2,750,501 | build it |
| order: readme by time | 23.50 (19.39); 3,109 of 1,211,955 | 0.81 (1.24); 9,553 of 655,755 | 2.44 (0.89); 16,566 of 2,750,501 | build it |
| order: e by name | 12.29 (10.14); 799,441 of 1,211,955 | 4.30 (6.56); 490,036 of 655,755 | 11.82 (4.30); 1,918,202 of 2,750,501 | build it |
| order: e by size | 20.66 (17.05); 799,441 of 1,211,955 | 2.57 (3.91); 490,036 of 655,755 | 8.68 (3.15); 1,918,202 of 2,750,501 | build it |
| order: e by time | 17.17 (14.17); 799,441 of 1,211,955 | 2.31 (3.52); 490,036 of 655,755 | 8.78 (3.19); 1,918,202 of 2,750,501 | build it |
| order: (everything) by name | 2.08 (1.72); 1,211,955 of 1,211,955 | 2.97 (4.53); 655,755 of 655,755 | 7.56 (2.75); 2,750,501 of 2,750,501 | build it |
| order: (everything) by size | 2.57 (2.12); 1,211,955 of 1,211,955 | 1.33 (2.03); 655,755 of 655,755 | 3.63 (1.32); 2,750,501 of 2,750,501 | build it |
| order: (everything) by time | 2.55 (2.10); 1,211,955 of 1,211,955 | 1.04 (1.59); 655,755 of 655,755 | 2.51 (0.91); 2,750,501 of 2,750,501 | build it |
| order of every match: e by name | not asked | 165.20 (251.92); 490,036 of 655,755 | 804.13 (292.36); 1,918,202 of 2,750,501 | drop it as designed |
| order of every match: e by size | not asked | 52.22 (79.63); 490,036 of 655,755 | 219.05 (79.64); 1,918,202 of 2,750,501 | over its limit, not compared: no verdict / drop it as designed |
| order of every match: e by time | not asked | 51.20 (78.07); 490,036 of 655,755 | 176.97 (64.34); 1,918,202 of 2,750,501 | over its limit, not compared: no verdict / drop it as designed |
| below: e, below the largest folder | not asked | 0.61 (3.42); 138,987 of 178,411 | 2.78 (1.99); 917,882 of 1,395,704 | build it |
| below: readme, below the largest folder | not asked | 0.31 (1.72); 3,454 of 178,411 | 1.30 (0.93); 5,584 of 1,395,704 | build it |
| below: (everything), below the largest folder | not asked | 0.24 (1.35); 178,411 of 178,411 | 0.29 (0.21); 1,395,704 of 1,395,704 | build it |
| below: ext:rs, below the largest folder | not asked | 0.65 (3.65); 513 of 178,411 | 3.06 (2.19); 26,816 of 1,395,704 | build it |
| below: e, below a tenth of the index | not asked | 0.39 (5.83); 51,756 of 66,417 | 0.71 (2.88); 176,794 of 246,510 | build it |
| below: readme, below a tenth of the index | not asked | 0.26 (3.96); 882 of 66,417 | 0.32 (1.29); 644 of 246,510 | build it |
| below: (everything), below a tenth of the index | not asked | 0.18 (2.79); 66,417 of 66,417 | 0.17 (0.69); 246,510 of 246,510 | build it |
| below: ext:rs, below a tenth of the index | not asked | 0.19 (2.90); 0 of 66,417 | 0.55 (2.22); 0 of 246,510 | build it |
| below: e, below a tenth, typed in another case | not asked | 0.40 (6.01); 51,756 of 66,417 | 0.70 (2.84); 176,794 of 246,510 | build it |
| below: readme, below a tenth, typed in another case | not asked | 0.31 (4.66); 882 of 66,417 | 0.31 (1.26); 644 of 246,510 | build it |
| below: (everything), below a tenth, typed in another case | not asked | 0.26 (3.85); 66,417 of 66,417 | 0.18 (0.72); 246,510 of 246,510 | build it |
| below: ext:rs, below a tenth, typed in another case | not asked | 0.29 (4.44); 0 of 66,417 | 0.59 (2.41); 0 of 246,510 | build it |
| below: e, below a hundredth of the index | not asked | 0.23 (35.62); 3,822 of 6,428 | 0.27 (9.85); 24,238 of 26,852 | build it |
| below: readme, below a hundredth of the index | not asked | 0.05 (7.47); 8 of 6,428 | 0.05 (1.92); 1 of 26,852 | build it |
| below: (everything), below a hundredth of the index | not asked | 0.26 (40.29); 6,428 of 6,428 | 0.23 (8.55); 26,852 of 26,852 | build it |
| below: ext:rs, below a hundredth of the index | not asked | 0.06 (9.18); 0 of 6,428 | 0.09 (3.17); 0 of 26,852 | build it |
| below: e, below a thousandth of the index | not asked | 0.21 (319.57); 450 of 654 | 0.18 (64.16); 1,503 of 2,743 | build it |
| below: readme, below a thousandth of the index | not asked | 0.03 (38.23); 0 of 654 | 0.04 (13.49); 5 of 2,743 | build it |
| below: (everything), below a thousandth of the index | not asked | 0.19 (288.23); 654 of 654 | 0.15 (55.41); 2,743 of 2,743 | build it |
| below: ext:rs, below a thousandth of the index | not asked | 0.02 (32.11); 0 of 654 | 0.03 (9.84); 0 of 2,743 | build it |
| below: e, below 5 folders of about a fiftieth each | not asked | 0.43 (6.38); 44,926 of 67,513 | 0.65 (2.37); 191,972 of 274,265 | build it |
| below: readme, below 5 folders of about a fiftieth each | not asked | 0.27 (3.92); 247 of 67,513 | 0.30 (1.08); 2,702 of 274,265 | build it |
| below: (everything), below 5 folders of about a fiftieth each | not asked | 0.29 (4.33); 67,513 of 67,513 | 0.19 (0.71); 274,265 of 274,265 | build it |
| below: ext:rs, below 5 folders of about a fiftieth each | not asked | 0.29 (4.23); 28 of 67,513 | 0.61 (2.23); 0 of 274,265 | build it |
| judged: e | 10.04 (98.14); 59,842 of 102,301 |  | 1.50 (14.69); 59,842 of 102,301 | build it |
| judged: readme | 9.62 (94.05); 14 of 102,301 |  | 0.12 (1.17); 14 of 102,301 | build it |
| judged: zzqqxxyyzz | 9.31 (91.04); 0 of 102,301 |  | 0.07 (0.70); 0 of 102,301 | build it |
| judged: (everything) | 7.77 (75.97); 102,301 of 102,301 |  | 1.26 (12.29); 102,301 of 102,301 | build it |
| judged: ext:rs | 7.60 (74.30); 2 of 102,301 |  | 0.23 (2.24); 2 of 102,301 | build it |
| judged: ext:mp3;flac | 7.89 (77.09); 0 of 102,301 |  | 0.35 (3.46); 0 of 102,301 | build it |
| judged: only folders | 9.75 (95.31); 2,809 of 102,301 |  | 0.44 (4.33); 2,809 of 102,301 | build it |
| judged: over 100 MB | 9.24 (90.32); 4 of 102,301 |  | 0.11 (1.09); 4 of 102,301 | build it |
| judged: changed today | 7.66 (74.88); 0 of 102,301 |  | 0.09 (0.85); 0 of 102,301 | build it |
| judged: e by size | 18.00 (175.92); 59,842 of 102,301 |  | 0.71 (6.97); 59,842 of 102,301 | build it |
| judged: e by time | 12.33 (120.52); 59,842 of 102,301 |  | 0.66 (6.40); 59,842 of 102,301 | build it |

"No verdict": over its limit on `C:\Code`, and Everything was not asked for the order of every match, so there is nothing to compare. On the whole drive the same way is over three times its limit, which decides.

## Run it

```
cargo build --release
query-spike check
query-spike folders --index SAVED --out FILE        # outside the repository: it holds names of the disk
python everything.py pick --folders FILE --out FILE  # the folder both hold in full; outside as well
query-spike measure --index SAVED --tree code|whole-drive --judged FILE --results results/NAME.json
python everything.py measure --judged FILE --results results/NAME.json
python everything.py gate --kojast results/e1-code.json results/e1-whole-drive.json --everything results/e1-everything.json
```
