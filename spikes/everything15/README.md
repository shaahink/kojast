# E0: Everything 1.5, portable, without its service

An experiment of phase four (`tracker/phase-4/plan.md`, section 9). Everything 1.5.0.1427b, x64, portable, from voidtools.com; its hash is the one voidtools publishes and its signature is valid, by voidtools PTY LTD. No file of it is in the repository.

**Answer.** Without its service and without rights 1.5 lists folders, answers and follows changes, on `C:\Code` and on the whole drive. What it cannot do is notice what changed while it did not run: it starts from its file in under a second (`C:\Code`), says that it is loaded and not busy, and shows the state of the day it was saved [measured].

**1.5's figures for the whole drive in the table below are void.** They were measured again in Mark 1's window: `results/e0-whole-drive.json`, and in words X131 and X132 in `tracker/phase-4/findings.md`.

## The table, `C:\Code`

| | 1.4 with its service | 1.5 without | Kojast (e3a3da4) |
|---|---|---|---|
| Administrator rights | its service has them | none, and none asked for [measured] | none |
| Entries held | 1,211,949, of which 113,229 below the root: it has an exclusion list [measured] | 730,409 [measured] | 730,408 [measured] |
| From nothing until searchable | not asked: it was not to be touched | 8.7 and 8.6 s; a first listing of 31.8 s was **disturbed for its first 30 s, not to be compared** [measured] | 4.4 s, once [measured] |
| Start from its own file | 1.2 to 1.5 s, whole index [measured before, `docs/lessons.md`] | 0.23 to 0.28 s, from 20.9 MB [measured] | has none |
| A file made while it was off | not asked | not shown: within 60 s of the start, three times of three, from a file saved a few minutes before; nor within 10 and 6 minutes, once each, from one saved 143 minutes before [measured, the last two on a busy machine] | is found by the new scan [code] |
| Private memory at rest | 164.7 MiB; its service cannot be read [measured] | 59.1 MiB [measured] | 61.5 MiB [measured] |
| `e`, first 100 rows | 12.7 ms; below the root 9.7 [measured] | 6.8 ms [measured] | 2.1 ms [measured] |
| No match | 15.4 ms; below the root 9.3 [measured] | 3.8 ms [measured] | 0.9 ms [measured] |
| The other ten questions | 2.4 to 22.3 ms; below the root 7.2 to 10.1 [measured] | 0.4 to 5.9 ms [measured] | 0.6 to 1.4 ms [measured] |
| A change is seen (median by kind) | 0.52 to 1.03 s [measured] | 0.37 to 0.91 s [measured] | 0.02 to 0.03 s [measured] |

The changes: a file made, made larger, renamed, removed; a folder made with a file in it, and renamed; five times each. Every one was seen by all three within 1.1 s.

## The whole drive

| | 1.4 with its service | 1.5 without | Kojast (e3a3da4) |
|---|---|---|---|
| Entries held | 1,205,621 [measured] | **void**; 2,822,700 with the right setting [measured, on a busy machine] | 2,811,841, and 105 folders refused [measured] |
| From nothing until searchable | not asked | **void**, owed at Mark 1 | 26.7 s, once [measured] |
| Private memory at rest | 153.4 MiB; its service cannot be read [measured] | **void**, owed at Mark 1 | 246.8 MiB [measured] |
| `e`, first 100 rows | 13.8 ms [measured] | **void**, owed at Mark 1 | 6.8 ms [measured] |
| No match | 17.0 ms [measured] | **void**, owed at Mark 1 | 3.0 ms [measured] |
| The other ten questions | 2.4 to 28.6 ms [measured] | **void**, owed at Mark 1 | 0.9 to 4.4 ms [measured] |
| A change is seen (median by kind) | 0.40 to 0.98 s [measured] | **void**, owed at Mark 1 | 0.07 to 0.10 s [measured] |

- **Why void.** 1.5 was given the drive as `C:\`. It made two roots of that name and held every entry twice, 5,610,070 in all; so its times, its memory and the changes it seemed never to show are those of twice the work, or of a check that expected one match. Given as `C:` it has one root and no path twice [measured]. The script now refuses to measure otherwise. The figures are kept, marked, in `results/e0-whole-drive-1.5-void.json`.
- **What stands.** The answer times and the memory of 1.4 and of Kojast: each was asked by itself, in turn, and 1.5 had nothing to do meanwhile. Their times until a change is seen are at most about 0.1 s too long, since every look also waited for 1.5's answers.
- Kojast's scan began at 07:45:11; git commands on a small repository may have run beside it until about 07:46.

### 1.5 beside Kojast, path by path

Untimed, with the right setting, builds running on the machine. On the quiet `C:\Code` the two agree on every path of five questions. On the whole drive they did not:

| Question | First comparison: 1.5 / Kojast | Second | Third |
|---|---|---|---|
| `readme` | 16,604 / 16,607 | 16,607 / 16,607 | 16,607 / 16,607 |
| `cargo.toml` | 1,954 / 1,961 | 1,961 / 1,961 | 1,961 / 1,961 |
| `package json` | 22,080 / 22,080 | 22,081 / 22,081 | 22,081 / 22,081 |
| `.rs` | 43,705 / 43,838 | 43,493 / 43,493 | 43,658 / 43,658 |
| `index` | 61,474 / 61,523 | 61,365 / 61,403 | 61,392 / 61,429 |

- All of it [measured]. What only 1.5 had, 8 paths in the first, was gone from the disk. What only Kojast had was on the disk, but for one path in the second.
- In the second, 37 of the 38 paths that 1.5 lacked for `index` were on the disk and made before its listing began, and it still lacked them 30 s later. In the third it lacked 37, all of them **below one folder, which was neither made nor moved after its listing began**. The four other questions were the same in both, path for path.
- **The cause is not known.** Files made, or a folder moved, while 1.5 lists do not explain the second and third. The next guess, and no more than that: the folder has a mark of the file system that is no link, as folders kept in a cloud have, and 1.5 passes over it when it is told not to follow links. How much else is below that folder was not counted. What the first comparison lacked beyond this is not explained either.

## What to know when reading it

- **The disturbed figure.** Tests of the lock scripts, processes started and ended, ran beside the first 30 s of the window, from 06:27:08. By the recorded start and the durations, 1.5's first listing ran from 06:27:19 to 06:27:50, and the next thing began at 06:27:55 at the earliest: no other figure began before 06:27:40. Nothing is concluded from the first listing against the later ones on this tree, so what a listing takes with nothing in the system's file cache is not known.
- Kojast's scan ran after the three listings of 1.5, with whatever they had left in the file cache.
- **Folder links.** 1.5's index of a folder follows links to folders unless told not to [claimed, voidtools' forum], and then holds what is behind them again: 1.15 million entries here in place of 0.72 [measured, on a busy machine]. The table is with `follow_reparse_points=0`. Then 1.5 and Kojast gave the same paths, one by one, for five of the fixed questions [measured].
- Both Everythings are asked by the same code, over window messages (`ipc.py`), and Kojast over the standard input of the script's child. The programs are asked in turns, 20 times each.
- Everything gives its rows by name and Kojast by path.
- 1.5 lists its folders again once a day [claimed, voidtools' page on folder indexing]. Whether that finds what changed while it was off was not waited for. Until then nothing in its answers says that they are old: it reports itself loaded and not busy [measured]. What changes while it runs is taken up, also after such a start [measured].
- It was ended and not told to exit, so it started each time from the file it wrote after its listing. When it exits by itself it saves again [claimed]; what changes after that is missed in the same way [estimate].

## How it was kept apart from 1.4

By voidtools' guide: an instance name of its own, its settings and its index beside the program, and names for a service and its pipe that do not exist, so that it cannot meet the service of 1.4. Installing a service and options that need rights are refused in its settings. While it runs, a guard ends it if a prompt for rights, a process that it started or a window of it appears; none did. It is ended through the handle it was started with. Afterwards the processes and the service of 1.4 were those from before, and it answered.

## Run it

```
python e0.py trial --tree code                        # does it come up; nothing is measured
python e0.py difference --tree code|whole-drive --kojast PROGRAM  # path by path against Kojast; counts only
python e0.py run --tree code|whole-drive --kojast PROGRAM [--rehearse]
python e0.py afterwards                               # is anything left, does 1.4 answer
```
