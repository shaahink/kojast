# E0: Everything 1.5, portable, without its service

An experiment of phase four (`tracker/phase-4/plan.md`, section 9). Everything 1.5.0.1427b, x64, portable, from voidtools.com; its hash is the one voidtools publishes and its signature is valid, by voidtools PTY LTD. No file of it is in the repository.

**The whole drive is not measured yet.** What follows is `C:\Code` alone.

## The table, `C:\Code`

| | 1.4 with its service | 1.5 without | Kojast (e3a3da4) |
|---|---|---|---|
| Administrator rights | its service has them | none, and none asked for [measured] | none |
| Entries held | 1,211,949, of which 113,229 below the root: it has an exclusion list [measured] | 730,409 [measured] | 730,408 [measured] |
| From nothing until searchable | not asked: it was not to be touched | 8.7 and 8.6 s; a first listing of 31.8 s was **disturbed for its first 30 s, not to be compared** [measured] | 4.4 s, once [measured] |
| Start from its own file | 1.2 to 1.5 s, whole index [measured before, `docs/lessons.md`] | 0.23 to 0.28 s, from 20.9 MB [measured] | has none |
| A file made while it was off | not asked | not shown within 60 s of the start, three times of three [measured] | is found by the new scan [code] |
| Private memory at rest | 164.7 MiB; its service cannot be read [measured] | 59.1 MiB [measured] | 61.5 MiB [measured] |
| `e`, first 100 rows | 12.7 ms; below the root 9.7 [measured] | 6.8 ms [measured] | 2.1 ms [measured] |
| No match | 15.4 ms; below the root 9.3 [measured] | 3.8 ms [measured] | 0.9 ms [measured] |
| The other ten questions | 2.4 to 22.3 ms; below the root 7.2 to 10.1 [measured] | 0.4 to 5.9 ms [measured] | 0.6 to 1.4 ms [measured] |
| A change is seen (median by kind) | 0.52 to 1.03 s [measured] | 0.37 to 0.91 s [measured] | 0.02 to 0.03 s [measured] |

The changes: a file made, made larger, renamed, removed; a folder made with a file in it, and renamed; five times each. Every one was seen by all three within 1.1 s.

## What to know when reading it

- **The disturbed figure.** Tests of the lock scripts, processes started and ended, ran beside the first 30 s of the window, from 06:27:08. By the recorded start and the durations, 1.5's first listing ran from 06:27:19 to 06:27:50, and the next thing began at 06:27:55 at the earliest: no other figure began before 06:27:40. Nothing is concluded from the first listing against the later ones on this tree, so what a listing takes with nothing in the system's file cache is not known.
- Kojast's scan ran after the three listings of 1.5, with whatever they had left in the file cache.
- **Folder links.** 1.5's index of a folder follows links to folders unless told not to [claimed, voidtools' forum], and then holds what is behind them again: 1.15 million entries here in place of 0.72 [measured, on a busy machine]. The table is with `follow_reparse_points=0`. Then 1.5 and Kojast gave the same paths, one by one, for five of the fixed questions [measured].
- Both Everythings are asked by the same code, over window messages (`ipc.py`), and Kojast over the standard input of the script's child. The programs are asked in turns, 20 times each.
- Everything gives its rows by name and Kojast by path.
- 1.5 lists its folders again once a day [claimed, voidtools' page on folder indexing]. Whether that finds what changed while it was off was not waited for.

## How it was kept apart from 1.4

By voidtools' guide: an instance name of its own, its settings and its index beside the program, and names for a service and its pipe that do not exist, so that it cannot meet the service of 1.4. Installing a service and options that need rights are refused in its settings. While it runs, a guard ends it if a prompt for rights, a process that it started or a window of it appears; none did. It is ended through the handle it was started with. Afterwards the processes and the service of 1.4 were those from before, and it answered.

## Run it

```
python e0.py trial --tree code                        # does it come up; nothing is measured
python e0.py difference --tree code --kojast PROGRAM  # path by path against Kojast; counts only
python e0.py run --tree code|whole-drive --kojast PROGRAM [--rehearse]
python e0.py afterwards                               # is anything left, does 1.4 answer
```
