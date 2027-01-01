# Chunk 2 of the window's plan: notes for whoever builds next

Kept current with each commit. Read `tracker/desktop/plan.md` first, then `chunk-1.md`, "How to add" and "What a newcomer would get wrong"; this file says what they do not.

## For the next agent: where it stands

Draft pull request 156 into `phase-4`, commit titles `DK-C2: DK6, ...`, landing notes `tracker/phase-4/notes/DK-C2.md`. DK6 to DK12 are built. **The second reader said broken twice (`347d16b`, `12f6d81`). A second builder repaired six of its second list, A to K, and stopped at a green state on 2027-01-01; a third goes on from here.** The letters are the run's, for the reader's second comment on the pull request; tests and guarded lines are in "The repairs after the second look" below.

- **Done, green in the Linux container, each test seen red with its line out:** A `9694dc8`, E `6f71807`, I `e6397ff`, D `39e80a0`, G `09b5d62`.
- **Written and not proved: B `cb32e77`.** Its test is for Windows only and has run nowhere. To see it red a hosted Windows run needs the check out, and `every commit` runs on Linux: only `window, windows` at the head of a push shows it. A commit titled `DK-C2, red: ...` as the head of one push to `task/dk-c2`, and its repair in the next push, would do it (R8).
- **Not begun: C, F, H, J, K.** Nothing was taken back out.
- **C, beside the reader's case** (Kojast's own engine that was not asked within 3 s), three more ends that the README's list lacks: Kojast's own engine that lives by the record while nobody serves the folder (`what_to_do`, `(Found::None(_), is_ours)`); an engine just started that does not say its first line (`start_one`, `stopper.stop()`); and whatever is still held when an engine is started again after `News::Ended` (`search::begin` sends `StopEngine`, and `connect` begins with `let_go`).
- **H, as it was meant:** a fifteenth `Apart` for all files with `no: ["std as", "self as"]`, its fault `use std as s;`, and both forms in `OTHER_FORMS`. No file has either today.
- **J:** the comment at `shows` in `platform/screens.rs` says what X11 does with a place beside every screen, as the README does. Neither was tried.
- **E, left:** that a start with `--quit` ends with 1 (`main.rs`) has no test. It does so now also where the place of the one Kojast cannot be known ("nothing was ended"). No process of one's own refuses its end, so the test hands `end_each` an end that does nothing and looks at the real process. The README's sentence on `--quit` does not say yet that it can fail.
- **D took a second line:** Windows says where a hidden window is, so the place the system gave a `--background` window would have been kept over the real one while it waits to go back. `settings::placed` keeps nothing while `presence.goes_to` is set. That nothing flashes at sign-in needs a hand: no machine sees it.
- **G:** the size had the fault of the corner and is kept without the zoom too. On Windows `back_to` asks for the real screens, so its tests use places near 0, 0.
- **K:** the long run 53113823257 on `347d16b` ended red at 10:39 UTC: 2,874 rounds in two hours, and the window grew past 1 MB. Its figures are in "The long run" below; its pace is not yet made into a limit. The draft of the soak commit is the local branch `dk-c2-soak-draft` (`d0e6cc2`), on the second builder's disk only: untried, its limits guesses. The jobs `window` and `soak` build the pull request **as merged into `phase-4`**, not its head alone; `run.txt` should say so of its figures.
- **A, on another Unix:** the three tests of `engine/link/tests.rs` that look at a process are for Windows and Linux, so `Duration` and `Instant` are taken in for nothing elsewhere. Nothing builds there.
- **`task/dk-c2`:** pushed at `347d16b`, and nothing since. No run goes on it now; a push there while a long run goes cancels that run.
- **`task/dk-c2-wip`:** the repairs of the 13 findings, those of A, B, D, E, G and I, and these notes. The worktree `dk-c2` is at its head.
- **Only on that disk:** the branch `dk-c2-soak-draft`, one commit on `ae5964d`: `desktop/soak/`, its lines in `desktop/README.md` and the job's limit (200 minutes for the job, 163 in `soak.ps1`, both guesses). It is made anew on top of the repairs.
- **Not tried on a hosted machine:** everything after `347d16b`. The Windows code was linted only, and `tests/there_all_day.rs` with its new waits and its `--quit` with no window was never run. On `347d16b` the other jobs of `desktop.yml` and `ci` 53113823264 were green.

**The long run 53113823257** was on `347d16b`, so with finding 1 in it, and is over; see "The long run". **The pace for the limit:** 2,874 rounds in the 119 minutes read, of which the scan took the first 6 or 7 (the engine's memory stands still from minute 6). The job's limit is to be what 2,000 rounds need at that pace and a fifth, with the builds before them (about 5 minutes with the cache), 360 minutes at most.

**The pushes as planned:** (1) the rest of A to K, to `task/dk-c2-wip`; (2) the repairs to `task/dk-c2`, then `desktop.yml` and `ci.yml` green on both systems; (3) the soak commit alone, newest and last, which starts the run that counts, and nothing pushed until it is over; (4) its figures, the landing notes, the hosted full gate, `land.ps1 -DryRun`.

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
| 12 the long run | DK12-fix, a script can be played a number of rounds; DK12-fix, the long run is 2,000 rounds | `script/player.rs`, `self.rounds < most` | `a_script_is_played_as_many_rounds_as_it_says`; `soak.ps1` has no test of its own |
| 13 a fixed wait, a comment | DK7-fix, an engine on its way ...; DK6-fix | `tests/there_all_day.rs` waits for the first list | none: a wait |

**Two lines of `app/outside.rs` have no test:** that `Told::Alone` is sent where no other start can be heard and where there is no icon to have. What the window does then is tested.

**The place at the next start:** egui's points mean another number of pixels on another screen, and the toolkit says nothing of the screens before a window exists. So the window is made where the system puts it, and its first frame moves it to the same pixels as before; on Windows only if `MonitorFromRect` finds a screen under its upper edge, and on Linux always, since there the window's manager brings back what lies beside every screen. The cost is that the window may be seen for one frame at the other place.

**Left, with its cost:** on Windows a folder named in another case of letters (`c:\code` beside `C:\Code`) is another text, so a second start that names it so starts the engine of that folder again, and the index is read from its cache or made again. Comparing as the disk does needs the system to be asked, and a folder on Windows may tell cases apart.

## The repairs after the second look

The reader's second comment on pull request 156, by the run's letters. Each line was changed by hand in the Linux container and the test was red, except where it says otherwise.

| | Commit title | The line | Red |
|---|---|---|---|
| A | DK7-fix, the test of an engine after Quit looks before let_go | `engine/link/stopper.rs`, `if state.is_over` in `hold` | `an_engine_that_was_on_its_way_when_kojast_quit_is_ended_too` |
| E | DK7-fix, --quit says ended only of an engine that has ended | `engine/link/stopper.rs`, `Ok(_) => Err(..)` in `end_each` | `an_engine_that_could_not_be_ended_is_not_said_to_have_ended` |
| | | `main.rs`, `std::process::exit(1)` | none |
| I | DK8-fix, a window that is only made small lets go of nothing | `update/window.rs`, `if !presence.is_away` in `put_away` | `a_window_that_is_only_made_small_lets_go_of_nothing`, `escape_closes_a_page_first_and_otherwise_puts_the_window_away` |
| D | DK6-fix, the window goes back to its place when first shown | `update/window.rs`, `if presence.is_away` in `back` | `a_window_goes_back_to_its_place_when_it_is_first_shown_and_not_while_away` |
| | | `update/settings.rs`, `goes_to.is_none()` in `placed` | the same |
| | | `app.rs`, the commands of `Effect::BackTo` | `a_second_start_shows_the_window_as_it_was_left` |
| G | DK6-fix, the place is kept without the toolkit's zoom | `app/place.rs`, `points * zoom` in `of` | `a_place_is_the_same_pixels_whatever_the_zoom`, `where_the_window_is_is_kept_without_the_zoom` |
| | | `app.rs`, `zoom_factor()` in `hear` | `where_the_window_is_is_kept_without_the_zoom` |
| B | DK6-fix, a Windows test of a screen that is gone, not yet run | `app/place.rs`, `if !screens::shows(..)` in `back_to` | `a_window_does_not_go_back_to_a_screen_that_is_gone`: Windows only, **not run and not seen red** |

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

**The rules test (carried in 3):** each form that was green was planted in the real files and turned the test red: a view with `use ... Model as Whole`, with `&'a mut Model`, with `&mut crate::model::Screen`, with `std::fs::read`; `use egui_cpu::App as Program`; a second `App for` in `app.rs` and one in `view/app.rs`; `[dependencies.kojast-core]`; 13 fields with a comment after the brace, with a `where` clause, as a tuple; a second reader through `answers::read`; `{\"status\"...` in an ordinary string; `elapsed()` under `update/`; a string that holds `\n//` and one that holds `#[cfg(test)]`; `#[allow(clippy::too_many_lines)]`. **Left:** a line of the engine taken apart by hand with no word of the protocol in it is not seen; that needs a parser.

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
- **Not checked by any machine:** that the window comes to the front and has the keyboard, that the menu opens, a restart of the shell, sleep, a sign-in, Wayland, and how any of it looks. That is the list below.

**What went red on Windows only:** `one_kojast_however_often_it_is_started_and_its_engine_outlives_it`, on head `66b39d8` (run 53111657469). The fault came in with DK10 (`85bde7d`, whose own hosted run was green on Windows) and was the test's: it started two windows at nearly the same moment and took for granted which would be the first. It waits now (`DK10-fix`). The job for every commit runs on Linux alone, so DK11 (`ea0b5fa`) was never tested on Windows by itself.

## The long run

`desktop/soak/`: `day.script` is one round, `soak.ps1` repeats it for the minutes that `run.txt` says and reads the memory each minute by process id, the job `soak` runs it when the newest commit changes that folder. A newer push ends it: push nothing for two hours.

[measured, hosted Windows, 12 minutes, run 53111657469] The first scan of the whole of `C:\` took about 9 minutes, then 92 rounds of about 2.6 s. The window's private memory was 8.6 to 8.9 MB during the scan and 9.81 to 9.84 MB from minute 10; the engine's 144.6 MB. The job was red for its count of rounds only, which is meant for two hours. **The two hours run on the commit that says `minutes: 120`.**

[measured, hosted Windows, two hours, run 53113823257, on `347d16b` as merged into `phase-4`: the head that still had finding 1 of the first look] 2,874 rounds, and the window ended with 0. **Red: the window did not stay within 1 MB.** From minute 10 its private memory was between 9.71 and 10.78 MB, and it rose in steps: 9.90 at minute 10, 10.23 from minute 40 to 80, 10.61 at 90 and 100, 10.75 at 110, 10.71 at the end. The engine: 142.33 to 142.79 MB, level from minute 6. Handles: 225 throughout. Whether the steps are the rows that came back to a hidden window (finding 1) is not known: the run on the repaired head will say.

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
