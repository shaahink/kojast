```
task:     DK-C2
status:   done
gated:    fa382be   red: none pushed on purpose; 66b39d8, hosted run 53111657469, red on Windows in one_kojast_however_often_it_is_started_and_its_engine_outlives_it
gate:     hosted full gate, run 53148261163: windows GREEN, linux GREEN; before it THE LONG RUN IS RED, twice, against its limit of 1 MB: the window's private memory moved by 1.07 MB on 347d16b (desktop.yml, run 53113823257) and by 1.14 MB on 3ffe702 (run 53133018039)
lines:    product none; window +3616 -271 (expected 1,350), documents +38 -8; tests +2984 -209, the workflow +53 -2, all against `phase-4` at ee54f77; worked in the container through the lock and on hosted machines
closes:   none
differs:  the long run is red by 0.14 MB, cause not named: X208, issue 159, task DK12-2 (the plan's DK12 allows a finding with its figure); its job `soak` is skipped on the head, so the pull request's green checks do not speak of it; three small findings of the reader's third look and the limits of a second start by case or `..` are issue 160, for chunk 5's first commits; the window's code is past the stop line of 2,700 and was accepted by the run at about 3,530, since nothing was left to split off; the 87 lines since then are the repairs of the second look and the long run's verdict; most is in `platform/` 1,350, `engine/` 544 and `update/` 420; a channel's end may be in `app/outside.rs` too, since `app.rs` had to be split for its 400 lines, and the rules test names each file with its reason; the longest pause before an engine is started again is 16 s, not 60; the long run asks for two hours and 2,000 rounds, both; a second commit for each finding of the second reader
```
**What was done.** Chunk 2 of `tracker/desktop/plan.md`, "there all day": the settings are kept (DK6), the engine outlives the window and is known again by process and beginning (DK7), the window is put away beside the clock (DK8) and comes back by a key from anywhere (DK9), there is one Kojast (DK10), it can start at sign-in (DK11), and a day's use is played on a hosted machine (DK12). Before them, five repairs that chunk 1 left. Checks: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` in `desktop/`, and `desktop.yml`.

- **The second reader said broken twice, and holds at its third look (`c865dca`):** at `347d16b` with 13 findings, at `12f6d81` for one test that a repair had made blind and nine smaller points (A to J). All are repaired, each in a commit of its own, a behaviour with its test seen red. Then the 29 guarded lines of DK7 and DK8 were taken out again one by one: 27 red, two tests repaired (`33a60cc`, `fb6e974`). Finding, commit, line and test stand in `tracker/desktop/notes/chunk-2.md`, with the ten lines for the owner's hand. The builders changed by the owner's rules, each handing over at the head of that file.
- **Hosted, on `c865dca`:** `desktop.yml` 53130643663 (the window on both systems, every commit) and `ci.yml` 53130643675, green. **The long run:** 53113823257 on `347d16b` was red: 2,874 rounds, and the window moved by 1.07 MB after minute 10. **The one that counts, 53133018039 on `3ffe702`, is red too:** 2,874 rounds in 120 minutes, the window between 9.69 and 10.83 MB, the engine between 144.96 and 145.22 MB, 225 handles throughout. A later push skips that job, so green checks on the head do not speak of it.
- **A slip:** four `docker` commands that only looked, before the first commit, ran without the lock. No harm was seen. **Not checked:** the window in front with the keyboard, the menu, a restart of the shell, sleep, a sign-in and whether the window flashes there, Wayland, and the look of it. They need a hand.

## Changelog

- L-DK-C2-1, Added: the desktop window keeps its folder, view, order, size and place, and its engine stays when it closes, so the next start is on a live index.
- L-DK-C2-2, Added: on Windows an icon beside the clock and Ctrl+Alt+Space bring the window back from anywhere; a second start is handed to the first; it can start at sign-in.

## Decisions

| K-DK-C2-1 | 2027-01-01, by the run; rule: honest | The model knows by itself that the window was put away | Windows says of a hidden window only that it has not the keyboard | Asking the toolkit | `Presence::is_away` |
| K-DK-C2-2 | 2027-01-01, by the run; rule: honest | The window is made where the system likes and moved when it is first shown, on Windows only to a place that is on a screen | A point is another number of pixels on another screen, and nothing tells of the screens before a window is there | A place given to the window to be made | `app/place.rs` |
| K-DK-C2-3 | 2027-01-01, by the run; rule: simpler | `--quit` with no window ends every engine of the record that still runs | The same check and the same way to end a process as Quit | Doing nothing | `stopper.rs`, `end_left` |

## Findings

| X-DK-C2-1 | DK-C2 | On Windows a folder named in another case of letters, and on Linux one named with `..` or through a link, is another folder to a second start, which then starts the engine of it again | issue 160: comparing as the disk does needs the system to be asked |
| X-DK-C2-2 | DK-C2 | An engine of another protocol is known only by words of the library's message; a test holds them together | DK27 |
| X-DK-C2-3 | DK-C2 | The long run measures no icon, key, settings file or served engine, since a script has none | DK-O1, the round on a real machine |
| X-DK-C2-4 | DK-C2 | The job for every commit runs on Linux only, so a fault of Windows alone is seen at a push and not at its commit | left: a second machine for each commit |
| X-DK-C2-5 | DK-C2 | If Kojast ends between an engine's start and its line in the record, that engine is taken for somebody else's: it is used, and Quit leaves it | left: the moment is short, and the panel says it |
| X-DK-C2-6 | DK-C2 | Two lines of `app/outside.rs` have no test: that the window is told when no other start can be heard and when there is no icon to have | left: what the window does then is tested |
| X-DK-C2-7 | DK-C2 | On hosted Windows the window's private memory grows by about 1 MB in two hours of use, in steps of 0.1 to 0.4 MB, before and after the repairs (1.07 and 1.14 MB); the cause is not known | X208, issue 159: DK12-2, first a reading each minute from inside the window, then the run again |
| X-DK-C2-8 | DK-C2 | `--quit` with `--new-instance` or `--script` opens a window and ends nothing; a place kept in the one frame in which the zoom changes is wrong until the next; under X11 a window in front without events grows by 160 bytes a round inside winit | issue 160: chunk 5, its first commits |

## Bugs for GitHub

none
