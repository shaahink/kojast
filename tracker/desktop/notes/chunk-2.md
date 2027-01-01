# Chunk 2 of the window's plan: notes for whoever builds next

Kept current with each commit. Read `tracker/desktop/plan.md` first, then `chunk-1.md`, "How to add" and "What a newcomer would get wrong"; this file says what they do not.

## For the next agent: where it stands

Branch `task/dk-c2`, draft pull request 156 into `phase-4`, commit titles `DK-C2: DK6, ...`, landing notes `tracker/phase-4/notes/DK-C2.md`.

| Task | State |
|---|---|
| five repairs carried in from chunk 1 | done, hosted green |
| DK6 settings | done, hosted green but for a test that named a home folder (repaired by `DK6-fix`) |
| DK7 an engine that stays | done, hosted green |
| DK8 put away, the icon, Esc, Enter | done, hosted green; the hosted Windows machine took the icon |
| DK9 a key from anywhere | done here; **the check point**: 2,516 lines added (code 2,433, documents and notes 83), 270 removed, against 1,350 expected and 2,700 at most |
| DK10 to DK12 | to do |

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
| | `engine/link/stopper.rs`, `if state.is_over` in `hold` | `an_engine_that_was_on_its_way_when_kojast_quit_is_ended_too` |
| **DK8** | `update/window.rs`, `presence.is_quitting` in `close_wished` | `a_close_with_the_tray_hides_and_cancels` |
| | `update/results.rs`, `is_answered` in `act` | `enter_opens_nothing_while_the_list_is_of_an_earlier_text` |
| | `update/window.rs`, `keep_first(FIRST_ROWS)` | `hiding_lets_go_of_rows_beyond_the_first_page` |
| | `update/screen.rs`, `put_away` in `escape` | `escape_with_text_in_the_box_puts_the_window_away_in_one_press` |
| | `view/top.rs`, `out.push(Message::TextSelected)` | `a_window_that_comes_back_has_its_text_selected` |
| **DK9** | `update/window.rs`, `Attention::Background` beside `Hidden` in `toggle` | `the_key_from_anywhere_shows_the_window_and_puts_away_the_one_in_front` |
| | `platform/hotkey.rs`, a key without Ctrl, Alt or the Windows key is refused | `a_key_that_cannot_be_is_said_with_its_reason` |

**The rules test (carried in 3):** each form that was green was planted in the real files and turned the test red: a view with `use ... Model as Whole`, with `&'a mut Model`, with `&mut crate::model::Screen`, with `std::fs::read`; `use egui_cpu::App as Program`; a second `App for` in `app.rs` and one in `view/app.rs`; `[dependencies.kojast-core]`; 13 fields with a comment after the brace, with a `where` clause, as a tuple; a second reader through `answers::read`; `{\"status\"...` in an ordinary string; `elapsed()` under `update/`; a string that holds `\n//` and one that holds `#[cfg(test)]`; `#[allow(clippy::too_many_lines)]`. **Left:** a line of the engine taken apart by hand with no word of the protocol in it is not seen; that needs a parser.

## What a newcomer would get wrong

1. **The product's own rules read `desktop/` too:** `xtask/tests/rules.rs` lets no path below a home folder stand in any file, not even a made-up one; `tools/outgoing.ps1` lets some such made-up paths by and the gate does not. Write `/made up`.
2. **Windows code is linted without Windows:** in the container, `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` (the target's `rust-std` was added to the toolchain in the build volume). It links nothing and runs no test: those are the hosted machine's.
3. **Tests that touch the desktop** (the icon, the key) do nothing unless `KOJAST_HOSTED` is set, which only the job `window` of `desktop.yml` does. Never set it on a person's machine.
4. **A window made in a test adds no icon and reads no settings:** `App::new` does neither. `main.rs` calls `with_tray`, and hands in what `settings::of` read.
5. **A frame that is to come later** is named in `Model::changes_at` and asked for at the end of every frame. egui forgets a later request once one is asked for at once.
6. **An engine started with `--serve` cannot be told to end over its pipes.** The end of its input is not its end. It is ended by its process (`Stopper`), and only if Kojast started it.

## The settings

`settings.rs`, `Kept`: one JSON file; a field that is missing has its usual value. To add one: a field of `Kept` with its usual value in `Default`, a value that is not the usual one in `settings/tests.rs` (`chosen`), and either a line in `update/settings.rs` (`gather`), if another part of the model holds it, or a message that sets `settings.kept` itself. Nothing else writes the file.

## The record of engines

`engines.json` beside the settings, read and written only by `engine/link/started.rs`. `started::living(file, root)` says whether an engine is Kojast's own: the process it gives lives and began when the record says. `link::what_to_do` is the whole decision of what becomes of an engine that was found.

## A slip

Before the first commit, `docker ps`, `docker images`, `docker volume ls` and one `docker run --rm` that listed the build volume were run without `tools/slot.ps1`. They took seconds, and no session waited for them by the log of waits. Every command since went through the lock.
