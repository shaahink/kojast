```
task:     DK-C2
status:   stopped at green, the rest is the run of 2,000 rounds, the second reader's second look and the full gate
gated:    none yet   red: none pushed on purpose; 66b39d8, hosted run 53111657469, red on Windows in one_kojast_however_often_it_is_started_and_its_engine_outlives_it
gate:     owed: the hosted full gate runs on the head after the second look
lines:    product none; window +3529 -271 (expected 1,350), documents +35 -8, notes +165; tests +2718 -209, the workflow +50 -2; worked in the container through the lock and on hosted machines
closes:   none
differs:  the window's code is past the stop line of 2,700 and accepted by the run, since nothing was left to split off: added in `platform/` 1,357, `engine/` 565, `update/` 437, `app/` 303, `settings.rs` 185, `model/` 167, `view/` 146, `soak/` 88, the rest 281; a channel's end may be in `app/outside.rs` too, since `app.rs` had to be split for its 400 lines, and the rules test names each file with its reason; the longest pause before an engine is started again is 16 s, not 60; the long run counts its rounds and its job may take 200 minutes, not 150; a second commit for each finding of the second reader
```
**What was done.** Chunk 2 of `tracker/desktop/plan.md`, "there all day": the settings are kept (DK6), the engine outlives the window and is known again by process and beginning (DK7), the window is put away beside the clock (DK8) and comes back by a key from anywhere (DK9), there is one Kojast (DK10), it can start at sign-in (DK11), and a day's use is played on a hosted machine (DK12). Before them, five repairs that chunk 1 left. Checks: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` in `desktop/`, and `desktop.yml`.

- **The second reader said broken at `347d16b`,** with 13 findings; each is repaired with its test seen red. Finding, commit, line and test stand in one table in `tracker/desktop/notes/chunk-2.md`, with those of each task, the run's figures and the ten lines for the owner's hand.
- **A slip:** four `docker` commands that only looked, before the first commit, ran without the lock. No harm was seen.
- **Not checked:** the window in front with the keyboard, the menu, a restart of the shell, sleep, a sign-in, Wayland, and the look of it. They need a hand.

## Changelog

- L-DK-C2-1, Added: the desktop window keeps its folder, view, order, size and place, and its engine stays when it closes, so the next start is on a live index.
- L-DK-C2-2, Added: on Windows an icon beside the clock and Ctrl+Alt+Space bring the window back from anywhere; a second start is handed to the first; it can start at sign-in.

## Decisions

| K-DK-C2-1 | 2027-01-01, by the run; rule: honest | The model knows by itself that the window was put away | Windows says of a hidden window only that it has not the keyboard | Asking the toolkit | `Presence::is_away` |
| K-DK-C2-2 | 2027-01-01, by the run; rule: honest | The window is made where the system likes and moved in its first frame, on Windows only to a place that is on a screen | A point is another number of pixels on another screen, and nothing tells of the screens before a window is there | A place given to the window to be made | `app/place.rs` |
| K-DK-C2-3 | 2027-01-01, by the run; rule: simpler | `--quit` with no window ends every engine of the record that still runs | The same check and the same way to end a process as Quit | Doing nothing | `stopper.rs`, `end_left` |

## Findings

| X-DK-C2-1 | DK-C2 | On Windows a folder named in another case of letters is another folder to a second start, which then starts the engine of it again | left: comparing as the disk does needs the system to be asked |
| X-DK-C2-2 | DK-C2 | An engine of another protocol is known only by words of the library's message; a test holds them together | DK27 |
| X-DK-C2-3 | DK-C2 | The long run measures no icon, key, settings file or served engine, since a script has none | DK-O1, the round on a real machine |
| X-DK-C2-4 | DK-C2 | The job for every commit runs on Linux only, so a fault of Windows alone is seen at a push and not at its commit | left: a second machine for each commit |

## Bugs for GitHub

none
