```
task:     EX1
status:   stopped at green, the rest is EX1-2: Everything 1.5 on the whole drive, owed at Mark 1
gated:    spikes only
gate:     spikes only
lines:    spikes +3039 without results, 830 of them copied from crates/; product 0; worked 5:20 from the first build place, most of it waiting
closes:   none
differs:  1.5's whole-drive figures of the second window are void (it held every entry twice, by my setting); its first listing of C:\Code was disturbed and is not compared
```

E0 and E1 of section 9. Tables: `spikes/everything15/README.md`, `spikes/query/README.md`; figures: `results/` beside them.

## Changelog
none
## Decisions
| K-EX1-1 | 2026-12-31, by the run; rule: like is compared with like | 1.5 is measured with `follow_reparse_points=0` | By default it follows folder links and holds what is behind them again; Kojast does not | The default | `spikes/everything15/README.md` |

## Findings
| X-EX1-1 | EX1 | A search below one or five folders, an ending, a kind, a size, a time, and the first 100 rows by name, size or time are "build it" by Gate S on both trees, with no byte added [measured]. Putting every match in order is "drop it as designed": 804 ms by name for `e` on the whole drive. Rows from a place far down need another way | EX2, for the note N1 |
| X-EX1-2 | EX1 | `Blocks::end_of` walks the depths below a folder, 0.65 ms for 1.4 million entries; a binary search over the first path of each block gives the same place in under 0.001 ms, checked for every folder of both trees [measured] | open: the notes name no task |
| X-EX1-3 | EX1 | 1.5 without its service starts from its file and does not say that the file is old: a file made while it was off was not shown within 10 minutes, and it called itself loaded and not busy [measured]. Kojast's answer after such a start has to say it | EX2, for the note N2 |
| X-EX1-4 | EX1 | Given the whole drive, on a busy machine, 1.5 lacked 38 and then 37 paths for `index` that Kojast had; they were on the disk, made before 1.5's listing began, and the 37 are below one folder that was not moved either. Four other questions: the same paths. Cause not known; guess: a folder with a reparse mark that is no link, passed over with `follow_reparse_points=0` | EX1-2, at Mark 1 |

## Bugs for GitHub
none

## For the owner, in plain words (E0)
Reference is Everything 1.4 with its service / 1.5 without / Kojast.
- 1.5 runs without the service and without administrator rights; it asked for nothing, and 1.4 was not touched.
- Making its list of `C:\Code` from nothing: not asked / 8.6 to 8.7 s / 4.4 s.
- Memory for `C:\Code`: 165 MiB, for all it holds / 59 MiB / 62 MiB.
- Searching for `e` there: 9.7 ms / 6.8 ms / 2.1 ms. A change shows after 0.5 to 1.0 s / 0.4 to 0.9 s / under 0.1 s.
- Started again it is ready in a quarter of a second (1.4: 1.2 to 1.5 s for all it holds; Kojast has to look at everything again).
- But it then shows the disk as it was when it was closed: what changed meanwhile stays missing, and it does not say so. We waited up to ten minutes; it should look again once a day.
- For the whole drive, 1.5's figures are still to come: the first try was spoiled by a wrong setting of ours.

## For the orchestrator (EX1-2, at Mark 1)
From a checkout with `spikes/everything15`, 20 minutes [estimate], 60 at most; two sessions of `pwsh C:\Code\kojast\tools\window.ps1`:
1. `"python spikes/everything15/e0.py run --tree whole-drive --kojast C:\Code\kojast\target\baseline\e3a3da4\kojast.exe"`: all three programs again, as the drive has changed; it refuses if 1.5 holds anything twice. Output: `spikes/everything15/results/e0-whole-drive.json` there.
2. The same with `difference` in place of `run`: does the one folder of X-EX1-4 stay missing on a quiet machine? Prints counts only. Testing the guess needs the folder's attributes, which it does not read yet.
