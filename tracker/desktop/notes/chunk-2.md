# Chunk 2 of the window's plan: notes for whoever builds next

Kept current with each commit. Read `tracker/desktop/plan.md` first, then `chunk-1.md`, "How to add" and "What a newcomer would get wrong"; this file says what they do not.

## For the next agent: where it stands

Draft pull request 156 into `phase-4`, commit titles `DK-C2: DK6, ...`, landing notes `tracker/phase-4/notes/DK-C2.md`. DK6 to DK12 are built. The second reader said broken twice (`347d16b`, `12f6d81`), and **holds at its third look** (`c865dca`). **All of its second list, A to J, is repaired and on `task/dk-c2`; what is left is the landing.** K, the long run that counts, is **red** by its limit of 1 MB; the run ruled that the chunk lands with that as the finding X208 (issue 159), and that the cause is looked for by a task of its own, DK12-2. The letters are the run's; tests and guarded lines are in "The repairs after the second look" below.

- **K, the long run that counts, is red:** 53133018039 on `3ffe702`, 2,874 rounds in two hours, and the window moved by 1.14 MB after minute 10, where 1 MB is the limit. Nothing was changed to make it green. Figures: "The long run" below. **A later push shows green checks, since the job `soak` is then skipped: the red is of `3ffe702` and stands.**
- **What would name the cause:** "For DK12-2" below, with the place in the code.
- **The gate goes on the last commit that changes this file,** since `land.ps1` lets only `tracker/phase-4/notes/DK-C2.md` change after the gated one. A full gate started by hand cannot cancel a long run (read): the groups are `ci-workflow_dispatch-...-full-gate-...` and `desktop-refs/pull/156/merge`.
- **Left by the third look, for the first commits of chunk 5** (by the run; issue 160): `--quit` with `--new-instance` or `--script`, or where no settings folder is found, opens a window and ends nothing (`main.rs:97`, read); in the one frame in which the zoom changes the place is kept wrong, and the next frame puts it right (ran); under X11 a window that stays in front and gets no event grows by about 160 bytes a round, inside winit (ran).
- **Hosted:** the first run of everything after `347d16b` was on `fb9daf9`, and nothing was red: `desktop.yml` 53128602404 (`window` on both systems, and every commit) and `ci.yml` 53128602377. What came after changes tests, words and one comment, and is green on `c865dca`: 53130643663 and 53130643675.
- **D took a second line:** Windows says where a hidden window is, so the place the system gave a `--background` window would have been kept over the real one while it waits to go back. `settings::placed` keeps nothing while `presence.goes_to` is set. That nothing flashes at sign-in needs a hand: no machine sees it.
- **G:** the size had the fault of the corner and is kept without the zoom too. On Windows `back_to` asks for the real screens, so its tests use places near 0, 0.
- **A, on another Unix:** the three tests of `engine/link/tests.rs` that look at a process are for Windows and Linux, so `Duration` and `Instant` are taken in for nothing elsewhere. Nothing builds there.

**The checks in the Linux container,** from PowerShell (the first clippy is for the Windows code). Format first with `cargo fmt` on the host, through the lock too:

```
$w = '<the worktree>'
$in = 'cd /src/desktop && cargo fmt --check && cargo clippy --all-targets --locked --target x86_64-pc-windows-gnu -- -D warnings && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked --no-fail-fast'
pwsh C:\Code\kojast\tools\slot.ps1 -- docker run --rm -v "${w}:/src:ro" -v ifs-build:/build -v /tmp/kojast ifs-bench:tools bash -c "chmod 777 /tmp/kojast; exec setpriv --reuid 1000 --regid 1000 --clear-groups env HOME=/build/kojast-user CARGO_HOME=/build/kojast-user/cargo RUSTUP_HOME=/build/kojast-user/rustup CARGO_TARGET_DIR=/build/kojast-user/target-dk-c2-desktop TMPDIR=/tmp/kojast bash -c '$in'"
```

## The repairs after the second reader

The reader's comment is on pull request 156. Each test was seen red with the line changed.

| Finding | Commit title | The line | Red |
|---|---|---|---|
| 1 the window is not known to be hidden on Windows, and the rows come back | DK8-fix, the window knows by itself that it is away | `update/screen.rs`, `match open.presence.is_away` in `attention` | `a_window_that_is_away_is_hidden_whatever_the_system_says`, `a_window_started_away_is_shown_when_there_is_no_icon` |
| | | `engine/worker.rs`, the limits at `Wish::FirstPage` | `a_list_after_the_window_was_put_away_has_the_first_page_only` |
| | | `update/window.rs`, `if open.presence.is_away` in `news_taken` | `a_list_that_was_on_its_way_when_the_window_was_put_away_is_cut` |
| | | `update/window.rs`, `if !open.presence.is_away` in `toggle` | `a_window_that_is_away_is_hidden_whatever_the_system_says` |
| | | all three of the first rows at once: what the reader ran | `a_window_that_is_away_holds_the_first_page_though_the_index_changes` |
| 2 the place is kept and not used | DK6-fix, the window goes back to where it was | `app.rs`, `place::back_to` in `frame` | `a_second_start_shows_the_window_as_it_was_left` |
| | | `app/place.rs`, `points * place.scale` | `a_window_goes_back_to_its_pixels_whatever_a_point_is_now` |
| 3 a folder named without its way | DK10-fix, a folder is made whole where it is taken | `update/search.rs`, `sought.whole(root)` | `a_folder_is_made_whole_where_it_is_taken` |
| 4 a file that did not open | DK8-fix, tests of a close, ... | `app.rs`, `if has_opened` | `a_file_that_did_not_open_keeps_the_window_and_says_why` |
| 5 an engine on its way when another folder is chosen | DK7-fix, an engine on its way or left behind is ended, ... | `engine/link/stopper.rs`, `self.stop()` in `let_go` | `an_engine_on_its_way_when_another_folder_is_chosen_is_ended` |
| 6 three tests that were missing | DK8-fix, tests of a close, ... | `app.rs`, `Effect::KeepOpen` and `close_requested` | `closing_with_the_icon_there_hides_the_window_and_does_not_end_it` |
| | | `view/top.rs`, `presence.no_key` | `a_key_that_another_program_holds_is_said_in_a_line_of_the_window` |
| | DK7-fix, an engine on its way ... | `engine/link.rs`, `OF_ANOTHER` | `an_engine_of_another_protocol_is_known_by_the_librarys_own_words` (Linux) |
| 7 `--quit` with no window | the same | `engine/link/stopper.rs`, `let_go` in `end_left`; `started.rs`, `is_of` in `all_living` | `the_engines_that_are_left_are_ended_and_no_other_process` |
| 8 what ends an engine | DK7-fix, the README names all ... | the README | none: words |
| 9 `--background` where nothing brings the window back | with 1 | `update/window.rs`, `match open.presence.is_away` in `alone`; `app/outside.rs`, `Told::Alone` | `a_window_that_was_never_shown_is_shown_if_nothing_else_would_bring_it_back` |
| 10 the 3 s of a close | DK7-fix, an engine on its way ... | `engine.rs`, `stopper.stop() && ends()` | `a_window_that_closes_does_not_wait_for_an_engine_that_is_not_kojasts` |
| 11 `use std::{env, process}` | DK5-fix, the rules test reads what a use takes in | `tests/rules.rs`, `taken_in` | `the_kinds_of_code_are_kept_apart`, with that line planted in `view/top.rs` |
| 12 the long run | DK12-fix, a script can be played a number of rounds; DK12-fix, the long run is 2,000 rounds | `script/player.rs`, `self.rounds < most` | `a_script_is_played_as_many_rounds_as_it_says`; `soak.ps1` has no test of its own (tried by hand: "The long run") |
| 13 a fixed wait, a comment | DK7-fix, an engine on its way ...; DK6-fix | `tests/there_all_day.rs` waits for the first list | none: a wait |

**Two lines of `app/outside.rs` have no test:** that `Told::Alone` is sent where no other start can be heard and where there is no icon to have. What the window does then is tested.

**The place at the next start:** egui's points mean another number of pixels on another screen, and the toolkit says nothing of the screens before a window exists. So the window is made where the system puts it, and its first frame moves it to the same pixels as before; on Windows only if `MonitorFromRect` finds a screen under its upper edge, and on Linux always. What a window's manager on X11 does with a place beside every screen was not tried; on Wayland no program can place a window. The cost is that the window may be seen for one frame at the other place.

**Left, with its cost:** on Windows a folder named in another case of letters (`c:\code` beside `C:\Code`) is another text, so a second start that names it so starts the engine of that folder again, and the index is read from its cache or made again. On Linux it is so with a path that has `..` in it: no link is followed, so `/a/b/..` and `/a` are two folders (ran, by the reader). On Windows `..` is taken out (read). Comparing as the disk does needs the system to be asked, and a folder on Windows may tell cases apart.

## The repairs after the second look

The reader's second comment on pull request 156, by the run's letters. Each line was changed by hand in the Linux container and the test was red, except where it says otherwise.

| | Commit title | The line | Red |
|---|---|---|---|
| A | DK7-fix, the test of an engine after Quit looks before let_go | `engine/link/stopper.rs`, `if state.is_over` in `hold` | `an_engine_that_was_on_its_way_when_kojast_quit_is_ended_too` |
| E | DK7-fix, --quit says ended only of an engine that has ended | `engine/link/stopper.rs`, `Ok(_) => Err(..)` in `end_each` | `an_engine_that_could_not_be_ended_is_not_said_to_have_ended` |
| | DK7-fix, a --quit that fails ends with 1, tested and said | `main.rs`, `exit(1)` after "that it did not come" | `a_quit_that_could_not_end_an_engine_ends_with_1` (`tests/quit.rs`, Linux) |
| | | `main.rs`, `exit(1)` after "nothing was ended" | `a_quit_that_cannot_look_for_a_window_ends_with_1` (the same) |
| I | DK8-fix, a window that is only made small lets go of nothing | `update/window.rs`, `if !presence.is_away` in `put_away` | `a_window_that_is_only_made_small_lets_go_of_nothing`, `escape_closes_a_page_first_and_otherwise_puts_the_window_away` |
| D | DK6-fix, the window goes back to its place when first shown | `update/window.rs`, `if presence.is_away` in `back` | `a_window_goes_back_to_its_place_when_it_is_first_shown_and_not_while_away` |
| | | `update/settings.rs`, `goes_to.is_none()` in `placed` | the same |
| | | `app.rs`, the commands of `Effect::BackTo` | `a_second_start_shows_the_window_as_it_was_left` |
| G | DK6-fix, the place is kept without the toolkit's zoom | `app/place.rs`, `points * zoom` in `of` | `a_place_is_the_same_pixels_whatever_the_zoom`, `where_the_window_is_is_kept_without_the_zoom` |
| | | `app.rs`, `zoom_factor()` in `hear` | `where_the_window_is_is_kept_without_the_zoom` |
| B | DK6-fix, a Windows test of a screen that is gone, not yet run | `app/place.rs`, `if !screens::shows(..)` in `back_to` | `a_window_does_not_go_back_to_a_screen_that_is_gone`: Windows only. Red and then green on a Windows machine as a plain test, which opens no window; green on the hosted one |
| C | DK7-fix, the README names the other ends of an engine | the README | none: words |
| F | DK10-fix, the README on --quit beside --new-instance | the README | none: words |
| H | DK5-fix, why another name for std is left | a comment beside `OTHER_FORMS` | none: words |
| J | DK10-fix, two names of a folder, and a screen gone on Linux | the README, the comment at `shows` | none: words |

**E, how an end is made to fail:** `platform/process/unix.rs` ends a process by the `kill` of `sh`, so a `--quit` whose `PATH` has no `sh` ends nothing. The test needs no right and no process of somebody else. On Windows the exit code has no such test.

**I, which of the two:** a window that is made small lets go of nothing. It is not away (`Presence::is_away` stays false), so rule 8 of section 4, the first page only while hidden, holds as before for a window that is hidden. The thread is not sent `Wish::FirstPage` either, so a list that is renewed while the window is small keeps its rows.

## The planted faults: each test and the line it guards

For each fault the line was changed by hand, the test named was red, and the line was put back.

| Of | The line taken out or changed | Red |
|---|---|---|
| carried in 1 | `engine/fetch.rs`, `if self.is_overtaken(early)` | `a_busy_answer_is_not_asked_again_once_a_newer_search_waits` |
| | `engine/worker.rs`, the first arm of `gather` (`!held.early.is_empty()`) | `what_was_wished_while_the_engine_was_busy_is_done_at_once` and two more |
| | `engine/worker.rs`, `&& self.list.is_none()` at `Wish::More` | `more_rows_wished_beside_a_new_search_are_not_asked_for` |
| | `engine/worker.rs`, `now.or(held.made.take())` | `a_list_is_renewed_after_a_renewal_that_was_refused` |
| carried in 2 | `keys.rs`, `goes_by_the_views` | `ctrl_c_goes_by_the_selection_of_its_own_frame` |
| carried in 4 | `view/panel.rs`, `measured` at "Versions" | `steady_draws_a_fixed_word_for_what_changes` |
| carried in 5 | `app.rs`, `ctx.request_repaint_after(at - now)` at the end of a frame | `a_note_has_the_frame_that_ends_it` |
| **DK6** | `settings.rs`, `file: None` of a file that is not understood | `a_broken_file_gives_the_usual_settings_and_is_left_as_it_is` |
| | `settings.rs`, `(None, Some(_)) => Ok(None)` in `file_for` | `a_script_never_touches_the_real_file` |
| | `update/settings.rs`, the test of `not_before` | `what_is_chosen_is_kept_once_a_second_and_at_the_end` |
| | `app.rs`, `self.send(Message::Ending)` | `a_second_start_shows_the_window_as_it_was_left` |
| | `app.rs`, what was due before the frame began is left out | `a_note_has_the_frame_that_ends_it` |
| **DK7** | `engine/link/started.rs`, the beginning compared in `is_of` | `a_record_whose_process_started_at_another_time_is_not_ours` |
| | `update/window.rs`, `Some(Whose::Served) => vec![Effect::Close]` | `quit_leaves_an_engine_kojast_did_not_start` |
| | `model/engine.rs`, the pause in `Restarts::plan` | `an_engine_that_ended_is_started_again_after_a_growing_pause` |
| | `model/engine.rs`, `< MOST_STARTS` | `after_five_starts_in_ten_minutes_it_stops_and_says_so` |
| | `platform/process/unix.rs`, `if !process.lives()` in `end` | `a_process_is_ended_by_its_number_and_the_moment_it_began` |
| | `update/news.rs`, `if engine.phase != Phase::Running` | `the_end_of_an_engine_that_was_replaced_is_no_news` |
| | `engine/link/stopper.rs`, `if state.is_over` in `hold` | `an_engine_that_was_on_its_way_when_kojast_quit_is_ended_too`: blind after the repair of finding 5, and sees it again since A |
| **DK8** | `update/window.rs`, `presence.is_quitting` in `close_wished` | `a_close_with_the_tray_hides_and_cancels` |
| | `update/results.rs`, `is_answered` in `act` | `enter_opens_nothing_while_the_list_is_of_an_earlier_text` |
| | `update/window.rs`, `keep_first(FIRST_ROWS)` | `hiding_lets_go_of_rows_beyond_the_first_page` |
| | `update/screen.rs`, `put_away` in `escape` | `escape_with_text_in_the_box_puts_the_window_away_in_one_press` |
| | `view/top.rs`, `out.push(Message::TextSelected)` | `a_window_that_comes_back_has_its_text_selected` |
| **DK9** | `update/window.rs`, only `Attention::Focused` puts away in `toggle` | `the_key_from_anywhere_shows_the_window_and_puts_away_the_one_in_front` |
| | `platform/hotkey.rs`, a key without Ctrl, Alt or the Windows key is refused | `a_key_that_cannot_be_is_said_with_its_reason` |
| **DK10** | `platform/instance/unix.rs`, `held.try_lock()` | `a_second_start_is_told_to_the_first_and_a_third_is_first_when_that_has_ended` |
| | `platform/instance/unix.rs`, the socket of one that was ended is removed | the same |
| | `update/window.rs`, `sought.text.clone_from(text)` in `asked` | `what_another_start_was_asked_for_is_done_here` |
| | `update/window.rs`, `one.root != *root` in `asked` | the same |
| **DK11** | `platform/autostart/linux.rs`, the quotes in `line` | `the_line_takes_a_path_with_a_space_and_other_signs` |
| | `platform/autostart/linux.rs`, `ErrorKind::NotFound` in `remove_at` | `the_file_is_written_and_removed` |
| | `update/window.rs`, `open.presence.is_away` in `alone` | `a_window_that_was_never_shown_is_shown_if_nothing_else_would_bring_it_back` |
| | `update/settings.rs`, `!` in `sign_in_switched` | `the_start_at_sign_in_is_switched_in_the_panel_and_in_the_menu` |
| **DK12** | `script.rs`, `"hide" => alone(Step::Hide)` | `every_step_is_read` |

**The rules test (carried in 3):** each form that was green was planted in the real files and turned the test red: a view with `use ... Model as Whole`, with `&'a mut Model`, with `&mut crate::model::Screen`, with `std::fs::read`; `use egui_cpu::App as Program`; a second `App for` in `app.rs` and one in `view/app.rs`; `[dependencies.kojast-core]`; 13 fields with a comment after the brace, with a `where` clause, as a tuple; a second reader through `answers::read`; `{\"status\"...` in an ordinary string; `elapsed()` under `update/`; a string that holds `\n//` and one that holds `#[cfg(test)]`; `#[allow(clippy::too_many_lines)]`. **Left:** a line of the engine taken apart by hand with no word of the protocol in it is not seen; that needs a parser. Nor is `s::env` after `use std as s;`.

**All of it again, on `eac11f8`, since A had found one test blind** [ran, Linux container]: for every line of DK7 and DK8 in this table and in the two above it, the line alone was taken out and the 216 tests of the program run. 27 of the 29 lines were red by the test named here. Two were green, both of DK7, and both faults were the test's:

- `a_process_is_ended_by_its_number_and_the_moment_it_began` saw its line only by chance: it looked whether the process lives right after the end that should not have been, and the system takes a moment over an end. The process now has to take a line and end by itself with 0. Red five times of five.
- `an_engine_on_its_way_when_another_folder_is_chosen_is_ended` was green without `self.stop()` in `let_go`, since `settle` ends what has not ended after 2 s. It was red only when `let_go` was as it had been before the repair. It asks now whether the engine was told, and is red for both.

## What a newcomer would get wrong

1. **The product's own rules read `desktop/` too:** `xtask/tests/rules.rs` lets no path below a home folder stand in any file, not even a made-up one; `tools/outgoing.ps1` lets some such made-up paths by and the gate does not. Write `/made up`.
2. **Windows code is linted without Windows:** in the container, `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` (the target's `rust-std` was added to the toolchain in the build volume). It links nothing and runs no test: those are the hosted machine's.
3. **Tests that touch the desktop** (the icon, the key) do nothing unless `KOJAST_HOSTED` is set, which only the job `window` of `desktop.yml` does. Never set it on a person's machine.
4. **A test of the built window** is `desktop/tests/there_all_day.rs`. It needs `KOJAST_HOSTED`, on Linux `Xvfb` and `libxkbcommon-x11`, and gives the programs a folder of their own for the engines' place (`XDG_RUNTIME_DIR`, `LOCALAPPDATA`), so that it finds no engine but its own.
5. **A window made in a test adds no icon and reads no settings:** `App::new` does neither. `main.rs` calls `with_tray`, and hands in what `settings::of` read.
6. **A frame that is to come later** is named in `Model::changes_at` and asked for at the end of every frame. egui forgets a later request once one is asked for at once.
7. **Whether the window is hidden** is known from `Presence::is_away`, which the update sets itself. Windows says of a hidden window only that it has not the keyboard.
8. **An engine started with `--serve` cannot be told to end over its pipes.** The end of its input is not its end. It is ended by its process (`Stopper`), and only if Kojast started it.

## The settings

`settings.rs`, `Kept`: one JSON file; a field that is missing has its usual value. To add one: a field of `Kept` with its usual value in `Default`, a value that is not the usual one in `settings/tests.rs` (`chosen`), and either a line in `update/settings.rs` (`gather`), if another part of the model holds it, or a message that sets `settings.kept` itself. Nothing else writes the file.

## The record of engines

`engines.json` beside the settings, read and written only by `engine/link/started.rs`. `started::living(file, root)` says whether an engine is Kojast's own: the process it gives lives and began when the record says. `link::what_to_do` is the whole decision of what becomes of an engine that was found.

## The icon, the key, the other starts: one thread and one message

All of them come to the window as `Message::Tray(Told)`, through `app/outside.rs`, which wakes the window for each.

- **The icon's thread** (`platform/tray/windows_calls.rs`) has one hidden window of the class `Kojast tray`. It owns the icon, the key and the menu, and answers another start. `Told`: `IsThere` and `NotThere` (the icon), `Show`, `Toggle`, `AtSignIn` and `Quit` (what was chosen), `NoKey` (another program holds the key), `Asked` (another start). The only thing the window tells it is the line beside the icon (`Tray::says`).
- **Another start** (`platform/instance.rs`): `take(file, ask)` says `First` or `Second`. The name is `kojast-desktop-` and a hash of the whole path of the settings file, so another `--settings` is another Kojast. On Windows the first holds the object `Local\<name>` and is told by `WM_COPYDATA` to the hidden window titled with the name; on Linux it holds `<name>.lock` and listens at `<name>.sock` in `XDG_RUNTIME_DIR`. The text is a word (`show`, `toggle`, `search`, `quit`), the text searched for and the folder, with a zero byte between them (`Ask::as_text`, `Ask::read`). One that does not answer in 2 s is left alone, and the new window runs beside it.
- **`Presence`** (`model/screen.rs`): `can_return` says whether something would bring a hidden window back; without it putting away is making small.
- **Who runs alone:** a script, `--new-instance`, and a window that says what is wrong with its command line.

## What the hosted machines could check, and what not

- **Checked with the built programs, on both systems** (`there_all_day.rs`): a second start ends with 0 within 2 s and the first searches for its text; `kojast search` is answered by the window's engine; a window ended from outside leaves its engine; the next window takes that engine and starts no other; `--quit` ends both.
- **Checked on Windows only:** the shell takes the icon; a key that is held is refused the second time; a value under `Run` is written, read and removed; a process is ended by its number and its beginning.
- **Not checked by any machine:** that the window comes to the front and has the keyboard, a restart of the shell, sleep, a sign-in, Wayland, and how any of it looks. That is the list below. That the menu opens is checked on hosted Windows since DK-F2 (`platform/tray/windows_calls/tests.rs`).

**What went red on Windows only:** `one_kojast_however_often_it_is_started_and_its_engine_outlives_it`, on head `66b39d8` (run 53111657469). The fault came in with DK10 (`85bde7d`, whose own hosted run was green on Windows) and was the test's: it started two windows at nearly the same moment and took for granted which would be the first. It waits now (`DK10-fix`). The job for every commit runs on Linux alone, so DK11 (`ea0b5fa`) was never tested on Windows by itself.

## The long run

`desktop/soak/`: `day.script` is one round, `soak.ps1` repeats it for the minutes that `run.txt` says and reads the memory each minute by process id, the job `soak` runs it when the newest commit changes that folder. It builds the pull request as merged into `phase-4`, not its head alone. A newer push ends it: push nothing for two hours.

**What passes:** the window lasted the two hours, ended with 0, made at least 2,000 rounds, and its private memory moved by no more than 1 MB from minute 10 on. **Not judged,** which fails too: it was cut short, it ended with another code, or the engine's process was not there at a reading from minute 10 on. An engine that ended and was started again counts as not there.

**Not measured:** the icon, the key from anywhere, the settings file and an engine that serves others. A script has none of them.

**The job's limit is 150 minutes** [measured, 53113823257]: the builds and the cache took 5 minutes, the run 120, the whole job 125. `soak.ps1` gives up by itself at 135 minutes, which is inside it.

**How the verdict was tried, by hand, since `soak.ps1` has no place for a test:** `Get-Verdict` on made-up figures: a good run and one of exactly 2,000 rounds and 1.00 MB pass; 1,999 rounds and 1.01 MB are red; no engine, an engine missing at one reading, 95 minutes, and an end with 101 are not judged. Then the whole script, with its ten minutes made one, for three minutes on stand-in programs without a window: a whole run passed; an engine that ended, no engine, a window that ended early and too few rounds each ended with 1. The readings of a real window were tried by nothing but the hosted run.

**A reading while the window closes is none:** the two hours end on a whole minute, and 53113823257 ended 16 ms before its 120th reading. Without that, a good run could be red or not judged by chance. So an engine that ends in the last minute is not seen.

[measured, hosted Windows, 12 minutes, run 53111657469] The first scan of the whole of `C:\` took about 9 minutes, then 92 rounds of about 2.6 s. The window's private memory was 8.6 to 8.9 MB during the scan and 9.81 to 9.84 MB from minute 10; the engine's 144.6 MB. The job was red for its count of rounds only, which is meant for two hours.

[measured, hosted Windows, two hours, run 53113823257, on `347d16b` as merged into `phase-4`: the head that still had finding 1 of the first look] 2,874 rounds, and the window ended with 0. **Red: the window did not stay within 1 MB.** From minute 10 its private memory was between 9.71 and 10.78 MB, and it rose in steps: 9.90 at minute 10, 10.23 from minute 40 to 80, 10.61 at 90 and 100, 10.75 at 110, 10.71 at the end. The engine: 142.33 to 142.79 MB, level from minute 6. Handles: 225 throughout. The steps are not the rows that came back to a hidden window (finding 1): the run on the repaired head has them too.

[measured, hosted Windows, two hours, run 53133018039, on `3ffe702` as merged into `phase-4`, every finding of the first two looks repaired] 2,874 rounds in 120.0 minutes, and the window ended with 0. The script's verdict: **`red: the window did not stay within 1 MB`.** The first scan was over by about minute 8. From minute 10 on the window's private memory was between 9.69 and 10.83 MB, 1.14 MB apart; the engine's between 144.96 and 145.22 MB; 225 handles at every reading. Private memory in MB, both runs; "lowest, middle, highest" are of the ten readings from that minute on (nine in the last):

| Minute | `347d16b`, window | lowest, middle, highest | engine | `3ffe702`, window | lowest, middle, highest | engine |
|---|---|---|---|---|---|---|
| 10 | 9.90 | 9.71, 9.91, 9.96 | 142.36 | 9.77 | 9.69, 9.86, 9.94 | 144.99 |
| 20 | 9.98 | 9.88, 10.06, 10.13 | 142.33 | 10.04 | 9.94, 10.04, 10.23 | 144.96 |
| 30 | 10.13 | 9.97, 10.22, 10.23 | 142.33 | 10.19 | 9.96, 10.19, 10.24 | 144.96 |
| 40 | 10.23 | 9.89, 10.23, 10.23 | 142.37 | 9.95 | 9.92, 10.38, 10.50 | 144.96 |
| 50 | 10.11 | 9.89, 10.22, 10.23 | 142.37 | 10.50 | 10.25, 10.50, 10.50 | 144.96 |
| 60 | 10.23 | 9.91, 10.22, 10.23 | 142.37 | 10.50 | 10.10, 10.50, 10.50 | 144.96 |
| 70 | 10.22 | 10.16, 10.21, 10.23 | 142.37 | 10.07 | 10.07, 10.50, 10.50 | 144.96 |
| 80 | 10.23 | 10.23, 10.23, 10.61 | 142.37 | 10.51 | 10.19, 10.50, 10.52 | 144.96 |
| 90 | 10.61 | 10.22, 10.62, 10.63 | 142.37 | 10.66 | 10.32, 10.66, 10.67 | 144.96 |
| 100 | 10.61 | 10.55, 10.72, 10.75 | 142.37 | 10.68 | 9.70, 10.80, 10.83 | 144.96 |
| 110 | 10.75 | 10.38, 10.74, 10.78 | 142.77 | 10.80 | 10.75, 10.80, 10.81 | 144.96 |
| 119, the last | 10.71 | | 142.77 | 10.78 | | 145.22 |

**What the figures show.** It is the same growth in both runs, so no repair in between touched it. It comes in steps of 0.1 to 0.4 MB with level stretches between them, the longest from minute 49 to 88, some 950 rounds; a loss by the round would not stand still so long. The level was still at its highest in the last quarter of an hour, so two hours do not show where it ends.

**What they do not show: the cause.** The third look's candidate is the picture of all glyphs, which doubles in height when full (64 to 128 rows cost 1 MB on Windows, by reading). Two things in the figures speak against it as the whole of the growth, without ruling it out: no step is near 1 MB or 0.5 MB, and at minute 102 the window was back at 9.70 MB for one reading, which a picture that is kept would not allow unless it was emptied just then. The reader found no growth by the round in the code that both systems share (1,500 rounds on Linux, counted).

### For DK12-2: what grows in the window

Issue 159, finding X208. What else the chunk lands with is issue 160, for the first commits of chunk 5: the three points of the third look ("where it stands" above), and a second start that names its folder in another case of letters or with `..`.

Both runs by ten minutes are in the table above. What is asked: the size of the toolkit's picture of all glyphs, and the lengths of what the model holds, once a minute beside the memory. Nothing of this is built; the places are from reading the code.

- **The channel is there already:** `soak.ps1` starts the window with `--timing-log`, and `TimingLog::line` (`engine/timing_log.rs`) writes a line of microseconds since 1970, a word and its numbers, with tabs between them. A new word, such as `held`, goes into the same file. It does not disturb the count of the rounds, which takes only lines with the word `list` between tabs and `repor` in them.
- **Where to write it:** at the end of `App::frame` (`app.rs`), beside `script.play`. There the shell has the context (`ctx.fonts(|fonts| fonts.font_image_resolution())`, and `font_atlas_fill_ratio()` for how full it is), the model and the log. Frames also come while the window is hidden, as the script asks for them, so a look at the clock in each frame is enough and no frame has to be asked for. The rule on reading the clock leaves `app.rs` free; `update/` may not.
- **Where to keep the minute:** not in `App`, which is at the 12 fields that the rules test allows. In `TimingLog`, which writes nothing without a file, so an ordinary window does nothing more.
- **What to write:** the private memory as the window itself reads it at that moment (`process::Probe::this()`, `usage().private`), so that it stands beside the lengths and not up to a minute away from them; the picture's width, height and how full it is; the rows and the limit of `results.list`; `results.figures.count()`, which stops at 200; `results.words`; `engine.restarts.starts`; whether the window is away. The lists that the engine's thread holds (`engine/worker.rs`) are not seen from `App`: the thread has the same log and can write a line of its own.
- **How `soak.ps1` picks it up:** it prints the lines of that word when the window has ended, since the job keeps no file of the run: the log is gone with the machine. Each line has its own time, so it need not be read while the window runs.
- **The order of the commits:** the program first. `desktop/soak/` last and alone, since that is what starts a run of two hours, and a later push ends it.
- **What the answer says:** a step of the memory at a minute where the picture's height changes names the picture. A step where no length and no height changes rules out what was written, and the next places to look are the heap of Windows and what Windows keeps for a window.

## For the owner's hand: the first day

Nothing of this was done by a hand yet. Ten lines, each a thing that no script here can see:

1. Start `kojast-desktop.exe`, name a folder or a drive. The icon is beside the clock, and its tip says the state of the index.
2. In a full-screen program press Ctrl+Alt+Space: the window is in front and the box has the keyboard. Press it again: it is gone.
3. Type part of a name, press Enter: the file opens, and the window goes away.
4. Bring it back: the old text is selected, and typing replaces it.
5. Close the window with the cross: the icon stays; a click on it shows the window; a right click opens the menu, which closes at a click beside it.
6. Start the program a second time: the window that runs comes to the front, and there is one icon.
7. End `explorer.exe` in the Task Manager and start it again: the icon comes back.
8. Let the machine sleep and wake it: the key works, and the index says Live, or that the engine was started again.
9. Choose "Start at sign-in" in the menu, sign out and in: the icon is there and no window. No prompt for rights at any point.
10. Choose Quit in the menu: the icon, the window and `kojast.exe` are gone from the Task Manager.

## Left as it is

- **A crash between an engine's start and its line in the record** leaves an engine that Kojast takes for somebody else's: it is used, and Quit leaves it.
- **The start at sign-in is that of the usual settings.** A window with its own `--settings` shows the same switch.
- **A key is changed in the file only** (`key_from_anywhere`), and takes effect at the next start.
- **Five starts of an engine in ten minutes are the most,** with pauses of 1, 2, 4, 8 and 16 s, so the plan's longest pause of 60 s is never reached.
- **Another protocol** is known by words of the library's message (` of the protocol and `): the library has no kind for it. A test holds the library's own words against it. DK27 or W39 can give it one.

## A slip

Before the first commit, `docker ps`, `docker images`, `docker volume ls` and one `docker run --rm` that listed the build volume were run without `tools/slot.ps1`. They took seconds, and no session waited for them by the log of waits. Every command since went through the lock.
