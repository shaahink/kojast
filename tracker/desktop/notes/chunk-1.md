# Chunk 1 of the window's plan: notes for whoever builds next

Kept current with each commit. Read `tracker/desktop/plan.md` first; this file says what the plan does not.

## For the next agent: where it stands

**The chunk is split in two** (the coordinator's decision, after DK1a came to four times its expected lines):

- **`DK-C1`** = DK1a, DK1b, DK2, DK3. Landed on `phase-4` as one commit (pull request 140). Its landing notes: `tracker/phase-4/notes/DK-C1.md`.
- **`DK-C1b`** = DK4, DK5. Branch `task/dk-c1b`, rebased once over `phase-4` when `DK-C1` had landed; commit titles `DK-C1b: DK4, ...`; draft pull request 147 into `phase-4`; its own landing notes `tracker/phase-4/notes/DK-C1b.md`, which also name the hosted runs of its last heads. This file goes on for both.

| Task | State |
|---|---|
| DK1p | landed on `phase-4` |
| DK1a | committed, pushed, hosted green |
| DK1b | committed, pushed; repaired by the commit `DK1b-fix` (below); hosted green from the repair on |
| DK2 | committed, pushed, hosted green: the six pictures equal to those of the repair's commit |
| DK3 | committed, pushed, hosted green: the six pictures equal to those of the repair's commit. All nine of its tests that were tried with a fault planted went red |
| the rebase | done over `phase-4` at the fold after W26d2 and W45; the commit `DK1a-fix` makes one comment true of the engine as W26d2 left it (below) |
| the check point | reported; the coordinator's answers are in this file where they belong (the exception of rule 3, the table of bounds, the sizes, the 20 s) |
| the second reader | said **holds** at its second look; at the first, **broken** for one thing, a note that could be over before it was drawn (under DK3 below): repaired, red first. The reader's comment is on pull request 140. What of it is done here, and what is left for DK4, DK5 and DK27, is in "What the second reader found" below |
| `DK-C1` | landed |
| DK4 | done, three commits: the files where the plan has them (a move); the views in the form `fn(&Model, &mut Ui, &mut Vec<Message>)` with the shell as `app.rs` and tests that run frames; the six recorded pictures, drawn without a window. Hosted green on both systems and for every commit (`desktop` 53098702684, `ci` 53098702710), with the six pictures of the script equal to the base's for the last time |
| DK5 | done as the plan lists it, one commit and one repair (`DK5-fix`, a test of `process.rs` that depended on timing). **Stopped there for its size:** left are four tests of old faults in the engine's thread and the line "Versions" of the panel's picture (under "Left undone") |

**What a newcomer would get wrong:**

1. **The size rule.** For `DK-C1` the coordinator counted code and documents, without tests and without the workflow; for `DK-C1b` tests were counted in. Ask which holds before the first commit, and count at each commit: the plan's sizes for chunk 1 were low by two to four times in every task.
2. **The plan's lists of files leave things out.** Expect, in every task: the workflow (`.github/workflows/desktop.yml`), `desktop/README.md`, `desktop/tests/rules.rs`, the scripts under `desktop/scripts/`, and test helpers in `engine/tests.rs`. DK1a's list did not name `worker.rs`, `window.rs`, `window/bars.rs`, `middle.rs`, `panel.rs`, `says.rs` and `query.rs`, all of which a refusal by its code had to reach.
3. **A repair of a pushed commit is a new commit** (`DK-C1b: DK5-fix, ...`), never a rewrite, and it is named after the newest task it touches. A commit whose hosted run is red on purpose is titled `<task>, red: ...`, and the job `every commit` of `desktop.yml` knows such a title: it builds and lints the commit and lets it off its tests, names it in a warning with the tests that fail (or "its tests pass here"), and counts it apart in its last line. The head of a pull request is never let off, whatever its title. No file names a commit of the branch by its id: a rebase and the landing change the ids.
4. **Each push of the branch cancels the `desktop.yml` run before it** (its concurrency group). Let a run end before the next push if its result is wanted.
5. **Builds on the owner's machine go through `tools/slot.ps1`** and wait in a queue; nothing under `desktop/` may be edited while a check of it waits or runs, since `tests/rules.rs` reads the files when it runs. No window is opened on the owner's screen, and since DK5 none on a hosted machine either: the views are checked by the recorded pictures, which need no window.
6. **The window's lints deny `unwrap`, `expect`, `panic` in tests too:** tests return `Result` and use `assert!`.
7. **egui follows every frame that is asked for at once with one more of its own** (`request_repaint` counts two). A test that says "the frame after asked for no other" is wrong by one frame; `app/tests.rs` steps over it by name.
8. **The window is checked on Linux in the gate's container,** where the build is warm and the owner's Windows session is left alone: the image `ifs-bench:tools`, the worktree mounted read-only at `/src`, the volume `ifs-build` with a build folder for the worktree (`CARGO_TARGET_DIR`), as `tools/gate.ps1` starts it, and `cargo fmt --check`, clippy and `cargo test` in `/src/desktop`. `cargo fmt` itself runs on the host. Windows is checked by the hosted job. A fault is planted by changing a file on the host and running the built test program in the container again; `tests/rules.rs` needs no rebuild for that, since it reads the files when it runs.
9. **The rules test reads text.** A forbidden name in a comment at the end of a line of code turns it red; say it another way. Code that stands after a module of tests in the same file is read like any other. An exception that is needed no more turns it red too: take its entry out of `APART` and its row out of the README.

## How the script's pictures are played

**Since DK5 no step of `desktop.yml` plays them:** the views are checked by the recorded pictures (under DK4). What follows is how the script was played from DK1b to DK4, and how it is played by hand for what only a real window shows. Its step of the workflow is in the history of `desktop.yml`, before the commit of DK5.

- `desktop/tests/same_pictures.rs` has two tests that a usual run leaves out (`--ignored`): `the_six_states_are_played` makes a tree of made-up names with fixed times in a temporary folder, starts the built window twice with `--script` (`scripts/no-folder.script`, then `scripts/six-states.script` with an engine of its own) and writes six PNG files into the folder named by `KOJAST_PICTURES`; `the_pictures_of_the_two_folders_are_the_same` compares that folder with `KOJAST_PICTURES_BEFORE` pixel by pixel and says where the first difference is.
- **The hosted Windows machine opens a window** and plays all six in about seven seconds. The Linux job does not play them (no display was tried).
- The step of `desktop.yml` ("The six pictures, as they were and now", Windows only) makes a worktree of the other side under the runner's temporary folder, plays the six states there into the folder "before" with the build folder of the checkout (`CARGO_TARGET_DIR`), plays them at the pull request's own commit into "now", and compares.
- **The other side is found, not named** (the coordinator's decision: the plan's "DK2's commit writes the id of DK1b's commit into the step" does not survive a rebase or the landing, which squashes). It is the pull request's base, if the base has `desktop/scripts/six-states.script`; while it has not, it is the newest commit of the pull request whose title begins `DK-C1: DK1b`, which is the repair `DK1b-fix`. So a later repair of DK1b that changes a picture on purpose becomes the other side by its title. **For `DK-C1b`** the base has the script once `DK-C1` has landed, and nothing need change. DK5 takes the step out.
- **Seen red for a picture that differs:** the commit `DK-C1, red: ...` writes "Index." for "Index" in the bottom bar on purpose, and its hosted run (53080867431) is red in this step: the other side was found by its title, and each of the six pictures differs in 233 to 1,267 pixels, all in the bottom bar. The commit after it puts the label back.
- **What made two plays of one commit differ** (found on the hosted machine, not by reading): the row under the system's pointer is drawn lighter, and each new window opens at another place under the pointer. From the step `steady` on, the window is told nothing of the system's pointer (`Pressed::input_hook`, since DK4 in `script/hands.rs`). A note in the bottom bar stays for 2.5 s by the clock, so `steady` leaves notes out too. If a later task adds anything that is timed by the clock, moves by itself, or depends on where the window is, `steady` must cover it.
- The text cursor does not blink (set in `view/look.rs`); the help window fades in, so the scripts wait 400 ms before a picture.

## Where each old file went

| Before | Now |
|---|---|
| `answers.rs` | `engine/answers.rs`, its tests in `engine/answers/tests.rs` |
| `link.rs` | `engine/link.rs` (which engine: `connect`, `serving`, `Start`, `Engine`, `Whose`, `Link`), `engine/link/own.rs` (a child: `Own`, `Stopper`, the greeting), `engine/link/served.rs`, `engine/link/talk.rs` |
| `worker.rs` | `engine.rs` (what goes between window and thread: `Wish`, `News`, `List`, `Source`, `Seen`, `Asked`, `Cause`), `engine/worker.rs` (the loop: `gather`, `take_turn`, `renews`, and `Held`, what it holds between two turns), `engine/fetch.rs` (one list), `engine/status.rs`, `engine/timing_log.rs`, `engine/tests.rs` |
| the fields of `Window` | `model/search.rs`, `model/results.rs`, `model/engine.rs`, `model/screen.rs`; `model.rs` holds the four and the table of bounds (in its head, as a table of the documentation) |
| `take_news`, `take_status`, `take_list` | `update/news.rs` |
| `start`, `search`, `choose`, the view | `update/search.rs` |
| `move_by`, `act`, `ask_for_more`, the timing of a list's first frame | `update/results.rs` |
| `toggle_panel`, Esc's ladder, the note, the attention | `update/screen.rs` |
| `keys`, and the keys' text on the help page | `keys.rs` |
| the tests of `window.rs` | `window/tests.rs`, since DK4 `app/tests.rs` (frames of the whole window) and `view/tests.rs` (what the views draw and say, and the recorded pictures) |
| **DK4:** `window.rs` | `app.rs` |
| `window/bars.rs` | `view/top.rs` (the search box's bar), `view/status_bar.rs`, `view/help.rs` |
| `window/middle.rs` | `view/pages.rs` (what stands in the list's place) |
| `window/table.rs` | `view/list.rs` |
| `window/panel.rs` | `view/panel.rs`, `view/panel/index.rs`, `problems.rs`, `memory.rs`, `timings.rs` |
| `window/look.rs` | `view/look.rs` |
| `window/open.rs` | `platform/open.rs` |
| `window/player.rs`, `window/picture.rs` | `script/player.rs`, `script/picture.rs`; the pointer kept out of a steady script: `script/hands.rs` |
| `Window::draw` | `view::draw` in `view.rs` |
| the thread's start and its end in `Window::new` and `on_exit` | `engine::start`, `engine::wait_for` |
| `table::Act`, `table::Scroll` | `message::Act`, `model::Scroll` |
| **DK5:** the tests inside `query.rs`, `listing.rs`, `format.rs`, `says.rs`, `keys.rs`, `script.rs`, `view/list.rs`, `engine/link/own.rs` | beside each, in `query/tests.rs` and so on, unchanged |
| `Player::step` (120 lines) | `Player::step`, `Player::waits`, and the functions `hands_of` and `asked_by` in `script/player.rs` |

`app.rs` is the shell: it holds the model, the ends of the channels, the script's player, and a frame (`App::frame`: `hear`, then `view::draw`, then the views' messages to the update). A view has the form `fn(&Model, &mut Ui, &mut Vec<Message>)`: it reads `model...` and pushes what the person did into `out`. The table of modules is in the head of `main.rs`; the README has none (DK5 adds "How the code is arranged" there).

## How to add

**A message.** (1) A variant of `Message` in `message.rs`, named for what happened. (2) An arm in `update.rs` that hands it to a function under `update/`, which takes the parts of the model it changes by name and returns `Vec<Effect>`. (3) A test in `update/tests.rs`: a model made by hand (`model()`, `with_rows(n)`), the message, then what the model holds and which effects came back. (4) Whoever saw it happen says it: a view pushes it into `out`, `keys.rs` gives it as a row's message, the shell sends it in `App::hear`. (4a) A view that says something in every frame keeps the window from sleeping: say it once, and let the model hold that it was said (as `Results.in_view` does for `RowsInView`, and `Screen.box_selects` for `BoxSelects`); `the_list_says_what_it_drew_once_and_no_view_speaks_in_a_quiet_frame` is red otherwise. (5) `tests/rules.rs` is red if the function names the type `Model` at all, and if no test in `update/tests.rs` names `Message::<the variant>`.

**An effect.** (1) A variant of `Effect` in `message.rs`: something done outside, with what it needs. (2) An arm in `App::carry_out` (`app.rs`) that does it. (3) If it can fail, the failure comes back as a message through `App::say`, which gives it the moment it is known (as `handed` does for a file that could not be opened). (4) The update's test compares the returned effects, so `Effect` stays `PartialEq`. (5) No effect reads the model.

**A key.** (1) A row of `KEYS` in `keys.rs`: the chord, whether it needs a list, what it does (a message or steps), and its two texts for the help page. (2) If its entry is new on the page, its keys as written go into `LINES`, on the line they share. (3) Rows are looked for in the table's order, a key with something held down before the same key alone. (4) `every_key_has_its_line_in_the_help_and_no_key_is_bound_twice` is red otherwise. (5) The README's table of keys is by hand, still.

**A picture.** (1) A state in `states()` of `view/tests.rs`, reached by what an engine tells (`list_from`, `seen_from`, with lines as the engine writes them) and by messages, after `Message::Steady`. (2) Its name there; only made-up names in it (`TREE`). (3) `KOJAST_RECORD_PICTURES=DIR cargo test each_designed_state` writes what is drawn into `DIR`: look at it, then put it into `desktop/tests/pictures/`. A picture that shows a path joined by the system needs one for each separator, as the list's has (`LISTS`): the second is recorded on the other system, and the gate's container is the Linux one. (4) The test is red for a picture in the folder that no state draws. (5) What a real window alone shows (the pointer, the focus, a fade) is a `shot` in `desktop/scripts/six-states.script`, played by hand.

## Each task

### DK1a: the window is true to today's engine and checked hosted

- **Found:** the window as it was on `phase-4` built and passed on this machine and on both hosted systems with no system package added; it was stale in meaning only (no `code`, no `version`, its own protocol number).
- **Decided:** a refusal is told by its `code`, never by its words: `too_large` ends the asking for more rows, `busy` is asked again three times (`BUSY_ASKS_AGAIN`), a code the window does not know is shown by its words once. A refused search keeps the rows of the earlier text, named as such, so that the list does not come and go at each key.
- **Differs from the plan:** nothing in what it does; four times the expected lines (tests 520, workflow 117, code and documents about 300 against 220).
- **Tests:** `the_version_of_the_first_line_is_kept`, `a_refusal_is_told_by_its_code_whatever_its_words`, `an_error_with_a_code_it_does_not_know_is_shown_by_its_words`, `an_answer_says_whether_it_tells_how_it_was_read` (`engine/answers/tests.rs`); `an_engine_of_another_protocol_is_refused_with_both_numbers` (`engine/link/own.rs`); `a_busy_answer_is_asked_again_and_then_said`, `a_refusal_with_a_code_of_a_later_engine_is_told_once_by_its_words` (`engine/tests.rs`); `an_answer_that_says_how_it_was_read_gets_no_line_about_plain_letters` (`query.rs`); `the_window_has_no_protocol_number_of_its_own` (`tests/rules.rs`). All seen red with a fault planted.
- **One test and its line:** `a_busy_answer_is_asked_again_and_then_said` guards the arm `Some(Code::Busy)` of `ask_until_shown` in `engine/fetch.rs`.
- **After W26d2** (rows are written as they are made; the protocol's number stays 1): the window needed no change of code. It already takes a line without its end for no answer (`engine/link/talk.rs` for its own engine; the library's client for one that serves), and `too_large` and `busy` mean what they did. What changed is the engine's bound: 5 s to the first byte, then the rows as they are made, with 10 s in all of waiting for the client. So the 20 s the window waits for a served engine (`PATIENCE` in `engine/link.rs`) are no longer the sum of the engine's bounds but the window's own; the comment there says so (`DK1a-fix`). **Not known:** whether a largest answer of a served engine can take over 20 s to make; nothing was timed.

### DK1b: pictures of six states, by the script

- **Decided:** `steady` is one type, `format::Steady`, that a view asks (`steady.figure(text)`, `steady.when(seconds)`); the panel's figures go through one function, `measured`. The drawing was split out of the frame (`Window::draw`), so that a test draws the window into no window and reads every text (`window/tests.rs`, `drawn`).
- **Differs from the plan:** the pictures are played on the hosted machine only, not on the agent's (the owner's screen is not used); `scripts/no-folder.script` is beside `six-states.script`, since a window without a folder cannot get one from a script. Both accepted by the coordinator. The repair `DK1b-fix` is told above.
- **Tests:** `steady_draws_a_fixed_word_for_what_changes`, `a_steady_script_keeps_the_pointer_of_the_system_out` (`window/tests.rs`); `two_folders_with_one_differing_pixel_are_told_apart` (`tests/same_pictures.rs`); the two left out of a usual run.
- **One test and its line:** `steady_draws_a_fixed_word_for_what_changes` guards `window.model.screen.steady.figure(value)` in `measured` (`window/panel.rs`).

### DK2: the engine's side in small files

- **Decided:** what the loop holds between two turns is one struct (`Held`), so that gathering, a turn and the renewing are functions; `Cost` and `Question` carry what the asking for one list needs. Nothing changes in what the window does.
- **Differs from the plan:** `engine/answers/tests.rs` is a file of its own (the plan names `engine/answers.rs` alone), by the rule that a file over 250 lines has its tests beside it.
- **Tests:** as they were, with other `use` lines; the six pictures equal on the hosted machine.
- **Moved:** about 2,150 lines, as expected; about 130 new.

### DK3: a model in parts, messages and one update

- **The model:** `Model { search, results, engine, screen }`. `Search` 7 fields, `Results` 10 (with `Scroll` 2 and `Waiting` 3 inside), `Engine` 6 (with `Health` 5), `Screen` 7. `Window` has 11, none of them chosen, said by the engine or about the list.
- **The update:** `update(&mut Model, Message, now) -> Vec<Effect>` in `update.rs` is one `match` of 26 arms, each one line that hands on; the file has under 60 lines. `now` is the beginning of the frame; nothing under `update/` or `model/` reads a clock.
- **Decided:**
  - A view changes a copy of a text field and sends `TextChanged` or `RootChanged` with what the field then holds.
  - The table's wish to scroll is ended by `RowsInView`, which the list sends after it drew: so no view changes the model.
  - The key for copying is two rows of the table (`Chord::Copy`), though it arrives as an event and not as a key.
  - `List` had 15 fields: four of them are now `Source` (the index an answer was read from).
  - **Rule 3 has one named exception,** the struct `FoundFields` in `engine/answers.rs`, by its name: it has the 17 fields of the engine's answer, and splitting it with `serde(flatten)` would make every answer be read twice. It goes with DK27, and the rule's text says so. Accepted by the coordinator.
  - The table of bounds is a table in the head of `model.rs`, not a constant: nothing in the program would read a constant, and the product's lints refuse what is never read. Accepted by the coordinator, with this for DK5: **its rule reads the table and fails if a bound in the code is not in the table.**
- **Differs from today in what it does** (each too small for a picture): a note about a written picture or about a file that could not be opened now asks for the frame that takes it away again (before, only a copied path did); a script's command is carried out before the keys of the same frame, not among them (a script never gives both to one frame); Ctrl+Enter and Enter pressed in one frame both act (before, only the first).
- **Tests:** `update/tests.rs`, at least one for each of the 26 messages, among them the seven the plan names; `keys.rs`: `every_key_has_its_line_in_the_help_and_no_key_is_bound_twice`, `the_help_is_set_in_columns` (the page's text is letter for letter what was written by hand), `the_keys_of_a_frame_are_read_in_the_tables_order_and_the_steps_are_one_move`, `the_key_for_copying_is_told_apart_by_shift`; `tests/rules.rs`: `no_struct_has_over_twelve_fields` (seen red on `Window` with 43 fields, on `List` with 15 and on `FoundFields` with 17), `no_function_under_update_takes_the_whole_model`.
- **One test and its line:** `escape_closes_the_help_then_empties_the_box_then_closes_the_panel` guards the ladder in `update/screen.rs`, `escape`: take out its first branch (`if open.is_help_open`) and the test is red.
- **A fault of DK3, found by the second reader and repaired (`DK3-fix`, red first):** the shell gave every message the beginning of the frame as its time, also the one that says how an effect ended. "Not opened" is said after the look at the file, and a note stays 2.5 s: when the look took longer (a folder on a machine that is gone), the note was over before it was drawn, and Enter seemed to do nothing. Now `Window::say` gives such a message the moment at which it is sent. Tests: `what_could_not_be_opened_is_said_from_when_that_is_known`, `what_became_of_a_picture_is_said_from_when_that_is_known` (`window/tests.rs`), both red on the hosted run of the commit before the repair. How long a dead folder takes was not timed.
- **Every instant, before DK3 and now** (looked for after that fault; `now` of the update is the beginning of the frame, taken before the frame waits for its distance):

  | What | Before DK3 | Now | Found |
  |---|---|---|---|
  | the note "Not opened" | the clock, after the attempt | the frame's beginning, then repaired: the clock, after the attempt | the fault above |
  | the note of a written picture | the clock, after the writing | the same way wrong, repaired with it | the writing of the file came after the time was taken |
  | the note "Copied ..." | the clock, after the copying | the frame's beginning | left: the copying is an effect that looks at no disk; older by less than a frame |
  | the waiting, at a start | the clock, inside the start | the frame's beginning | left: earlier by the part of the frame drawn before the button; the first list's "shown after" counts from there |
  | the waiting, at a typed text or a chosen view or column | the frame's beginning | the same | equal |
  | "shown after", at the frame after the first drawing | the frame's beginning | the same | equal |
  | the frame asked for to take a note away | 2.55 s from the asking | the same | equal; it comes after the note's end either way |
  | the line "has not answered", once a second | the shell reads the clock | the same | equal |
  | the engine's waits: `PATIENCE`, the deadlines of the thread, when a list and a status came | the thread's clock | the same | under `engine/`, which DK3 did not touch and DK2 only moved |
  | the scroll | no instant: a wish that the table ends | the same, ended by `RowsInView` | equal |
  | the distance between frames, the script's waits | their own clocks in the shell | the same | equal |

### DK4: views that read the model and return messages

Three commits. The first is a move only (the table above; the six pictures of the script equal to the base's on the hosted machine). The second is this:

- **The form:** every function under `view/` that draws takes `&Model`, and what the person did goes into `out: &mut Vec<Message>`; none takes the shell, none changes anything. `view::draw(model, ui, out)` draws the whole window. `App::frame` (`app.rs`, 245 lines) is: `hear` (what became of pictures, the news, the attention, `FrameBegan`, a script's message, the keys, each to the update), `view::draw`, then the views' messages to the update and **one more frame asked for**, since the views drew before the update ran; then `FrameDrawn`, then the script's next step.
- **Decided:**
  - **The key for copying is a message, `CopyPressed`,** a row of `KEYS` as every other key; the flag `copies` that went from `keys::read` into the views is gone. Whether the search box has something selected (then the key is the box's) is the model's: `Screen.box_selects`, which the box says by `BoxSelects` when it changes. `update/results.rs`, `copy_pressed`.
  - **Enter in the field of a folder is asked through `keys::entered(ui)`,** the one key a view asks for, and it is in `keys.rs`: so rule 6 can be checked as "no key is read outside `keys.rs` and `script/`" (DK5).
  - **The list says `RowsInView` once,** for each list (by its serial) and each last row, and while a wish to scroll is open: `Results.in_view` holds what was said. Before, it was said in every frame, which was harmless while a view sent straight to the update; now a view's message asks for a frame, so a view that always speaks would keep the window drawing for ever.
  - **A script's commands are messages** (the plan): `Player::play(&Model, &Context)` reads the model and leaves at most one message, which `App::hear` takes in the next frame (`Player::asked`). The enum `Command` is gone. The pictures a script asks for are behind one type, `script::picture::Pictures`.
  - **The thread of the engine is started and ended in `engine.rs`** (`engine::start` gives a `Thread` with the two ends, the stopper and the handle; `engine::wait_for`), so that `app.rs` stays under 250 lines and a test can put its own ends in their place.
  - `TimingLog::at` gives a `Result`, and what was wrong with the file is said in the bottom bar as before. `platform/open.rs` looks at the path itself before it hands it over (`looked_at`); the shell only says what came of it.
  - `Phase::has_engine` (`model/engine.rs`) is what decides whether the arrows and Enter are the list's.
- **Not in the plan's list of files:** `script/hands.rs` (the plugin that keeps the system's pointer out of a steady script; it was in `window.rs`, is no view and no part of the shell); `platform.rs`; `app/tests.rs`; `engine.rs`, `engine/link.rs`, `engine/timing_log.rs`, `pace.rs` (`pace::presses`), `model/results.rs`, `model/screen.rs`, `model/engine.rs`, `message.rs`, `update.rs`, `update/results.rs`, `update/screen.rs`, `keys.rs`.
- **Differs from today in what it does:** what a click or a typed letter does is on the screen one frame later than before (a view sent straight to the update and the views after it drew the new model; now all views draw one model, and the frame after is asked for at once); Ctrl+C in the very frame in which a selection in the box begins or ends goes by the selection of the frame before.
- **Tests:**
  - `app/tests.rs` runs whole frames of `App` in a context that no system shows, with the keys, clicks and news a system and an engine would give; the test holds the thread's ends of the two channels, so nothing reaches an engine. `a_click_is_seen_in_the_frame_after_it` (the plan's), `a_frame_tells_the_update_the_news_the_keys_and_what_was_drawn` (the reader's: news, `FrameBegan`, `FrameDrawn`, `RowsInView`, the arrows, typing, the frame's beginning as the time of a search), `enter_in_the_field_of_a_folder_starts_an_engine_for_it`, and the two of the notes' time.
  - `view/tests.rs`: `the_list_says_what_it_drew_once_and_no_view_speaks_in_a_quiet_frame`, and the two that were in `window/tests.rs`.
  - `update/tests.rs`: `the_key_for_copying_is_the_search_boxs_while_something_is_selected_there`, `what_the_table_drew_is_kept_with_the_number_of_its_list` (28 messages now, each with a test).
  - **Sixteen faults planted one at a time, each seen by the test named for it:** in the shell, `FrameDrawn` not sent, `FrameBegan` not sent, the news dropped, the keys dropped, the frame's beginning not taken, the keys read as if there were always a list, no frame asked for after the views spoke, the views' messages dropped, a note given the frame's beginning; in the views, `TextChanged` not said, `RootChanged` not said, `RowsInView` never said, `RowsInView` always said, `BoxSelects` always said; in the update, Ctrl+C not left to the box, `in_view` not kept.
- **One test and its line:** `a_click_is_seen_in_the_frame_after_it` guards `for message in happened { self.send(message); }` in `App::frame`.
- **The third commit: the six recorded pictures.**
  - `each_designed_state_draws_its_recorded_picture` in `view/tests.rs`: six models made by hand from a tree of made-up names (`TREE`), each reached by what an engine tells and by messages (`states()`), drawn three times by `view::draw` into a plain buffer through `egui_cpu::Renderer` (`picture_of`) and compared pixel by pixel with `desktop/tests/pictures/`. New helpers `list_from` and `seen_from` in `engine/tests.rs` make a list and a status from a line as the engine writes it. The test also fails if the folder holds a picture that no state draws.
  - **Seven pictures for six states** (the coordinator's decision): five are the same pixels on Linux as on Windows and are compared on both. The list's is recorded twice, `2-list-backslash.png` and `2-list-slash.png`, each compared only where that separator is the system's (`LIST` in `view/tests.rs`). The reason is in a view: the bottom bar shows the whole path of the picked row, and `picked_line` in `view/status_bar.rs` joins the root and the row with `Path::join`, so the separator is the system's and no text of the test's model. The two differ in 266 pixels, all in that path. Not the plan's fallback of comparing on Linux only.
  - **To record:** `KOJAST_RECORD_PICTURES=DIR cargo test each_designed_state` writes what is drawn into `DIR` and compares nothing. The Windows pictures were recorded by the builder before, on Windows; `2-list-slash.png` in the gate's container (`ifs-bench:tools`, the build folder `target-dk-c1b-desktop` of the volume `ifs-build`, the worktree mounted read-only and a folder outside the repository for the pictures). The five others drawn there were byte for byte the recorded files. All seven were looked at: made-up names only.
  - **Seen red:** without `2-list-slash.png` in the folder, on Linux, for that reason alone; and with "Index." for "Index" in the bottom bar, in all six pictures of that system (233 to 1,267 pixels each, all in the bottom bar).
  - **The panel's picture shows the program's version** ("window 0.2.0-dev ..."), so `4-panel.png` must be recorded again at every change of version. Not changed here ("Left undone").
  - **The rough figure** [measured, rough]. A step of `desktop.yml` on the hosted Windows machine played the script of the six states five times as the window was at the pull request's base (`phase-4` with DK1a to DK3) and five times with DK4, both in debug builds, each play with `--timing-log` (`KOJAST_TIMING_LOG` of `tests/same_pictures.rs`), and gathered the lines `shown`: 105 lists on each side, run 53098702684. Nothing was timed on the owner's machine. DK5 took the step out.

    | From key to screen | Before DK4 | With DK4 |
    |---|---|---|
    | The tenth fastest of 105 | 7.1 ms | 4.4 ms |
    | The quarter | 9.1 ms | 6.3 ms |
    | The median | 17.5 ms | 14.7 ms |
    | The slowest | 87 ms | 78 ms |

    Not worse, so no cause had to be named. What it does not say: anything of a release build, of the owner's machine, or of one side against the other to within a few milliseconds; the side "before" was played first.
  - **One test and its line, for the pictures:** `each_designed_state_draws_its_recorded_picture` guards every line a view draws; the one tried was the label `"Index"` in `show` of `view/status_bar.rs`.
  - **The size of DK4:** code and documents +2,040 -1,609 (of that the first commit, a move, +769 -501), tests +764 -182, against 550 expected.

### DK5: the rules, checked

- **The lint.** `desktop/clippy.toml` sets 60 lines and `Cargo.toml` denies `clippy::too_many_lines`. It named four functions, each seen red by it before its split: `Player::step` (120 lines; now `step`, `waits`, `hands_of`, `asked_by`), `script::step` (65; the steps with numbers of a place are `pointed`), and two tests (`a_real_engine_answers_the_windows_questions`, whose searches are `the_searches_are_answered`; `steady_draws_a_fixed_word_for_what_changes`, whose model is `with_figures`). What a script does is unchanged; the tests of `script.rs` and of the player are as they were.
- **The tests beside.** Rule 1 is read as: a file of over 250 lines in all holds no tests. Eight files had them (the table of files above); 1,094 lines moved, unchanged but for their indent.
- **`tests/rules.rs`, seven tests.** Each shows its rule a made-up fault beside what it finds in the files.

  | Test | Rules |
  |---|---|
  | `the_kinds_of_code_are_kept_apart` | One table, `APART`, of what the files of a kind may not name: rules 4, 6, 7 and 9, B1, B5 to B7. A name is looked for with and without its path, so `&mut crate::model::Model` is `&mut Model`. Under `update/` the type `Model` may not be named at all (the old test `no_function_under_update_takes_the_whole_model` is this row now). The exceptions of section 5 are the `but` of a row |
  | `no_file_is_long_and_a_long_one_has_its_tests_beside_it` | Rule 1 |
  | `no_struct_has_over_twelve_fields` | Rule 3, from DK3 |
  | `every_message_is_named_in_a_test_of_the_update` | Rule 5: each variant of `Message` is named in `update/tests.rs` |
  | `what_the_model_holds_many_of_has_a_row_in_the_table_of_bounds` | Rule 8, as the coordinator asked: a field of the model that is a `Vec`, a map, a set or a queue has a row in the table of `model.rs`; every row names a field that exists, and a constant that exists if it names one |
  | `the_manifests_keep_the_window_and_the_product_apart` | Rule 2's lint is denied with its threshold; rule 10, a crate has its row in the README; B1, the one crate by path is `kojast`; B2, the root manifest and `crates/` do not name `desktop` |
  | `the_window_has_no_protocol_number_of_its_own` | From DK1a |

  Rule 11 is the picture test. B5's "the search line is the library's" and B8 are tests that were there: `a_question_is_the_line_of_version_1`, `every_place_of_every_word_is_marked_once` (`query/tests.rs`), `rows_as_sent_keep_their_order` (`listing/tests.rs`). The README's "How the code is arranged" has every rule with what fails, and the exceptions with their tasks.
- **Decided:**
  - An exception that is needed no more is red (the file no longer names what it is let off for), and so is a place in the table that is no file. So the list only shrinks, as the plan wants.
  - B6 looks for the definitions `fn words`, `fn hints` and `fn arranged` outside `query.rs`, `listing.rs` and `engine/fetch.rs`. Not for `parts` and `quoted`: `format.rs` has functions of those names that take a path apart, not a question. DK25 and DK26 take the exceptions out; then the row has no `but`.
  - Rule 7 is read as: nothing under `update` names a version or `PROTOCOL`. That the window applies no filter and fakes no form cannot be read from text.
  - The names the model and the update may not use are spelled both ways (`std::fs` and `fs::`, `std::process` and `Command`), since `use std::{fs}` hides the first.
- **Each rule shown its fault in the files** (on Linux in the gate's container: one fault planted in the worktree, the built test program run again, the file put back). Every row was red in the test named, and the first row green:

  | Planted | Red |
  |---|---|
  | nothing | none, 7 of 7 green |
  | a new file of 401 lines; 251 lines in `pace.rs`, which holds its tests | `no_file_is_long_and_a_long_one_has_its_tests_beside_it` |
  | a struct of 13 fields in `model/screen.rs` | `no_struct_has_over_twelve_fields` |
  | a view that takes `&mut Model` (`view/help.rs`); a second `impl egui_cpu::App` (`view.rs`); `use kojast_core::Index;` and a second reader of the engine's lines (`engine/fetch.rs`); `model: &mut crate::model::Model` under `update/`; the clock read in `update/results.rs`; a version read in `update/news.rs`; a key read in `view/pages.rs`; `Wish` and a channel in `view/top.rs`; `unsafe` in `process.rs`; the status line no longer written by hand in `engine/status.rs`, which makes its exception stale | `the_kinds_of_code_are_kept_apart` |
  | a message `MadeUp` with no test | `every_message_is_named_in_a_test_of_the_update` |
  | a field `history: Vec<String>` in `model/screen.rs`; a row of the table that names `screen.notes` | `what_the_model_holds_many_of_has_a_row_in_the_table_of_bounds` |
  | a crate `image` without a row; `kojast-core` taken by its path; the lint set to `allow` | `the_manifests_keep_the_window_and_the_product_apart` |
  | `const PROTOCOL: u32 = 1;` in `engine/link.rs` | `the_window_has_no_protocol_number_of_its_own` |
  | a function of over 60 lines (the four that were there) | the lint |

  **Two were green at first.** The struct was planted without the line that closes it: a fault of the planting. The `unsafe` was planted at the end of `process.rs`, after its module of tests, and the rules read a file only up to such a module: **a hole, repaired before the push** (`outside_tests` takes the module out and keeps what follows; the made-up fault is in the test of rule 1). **Not planted in the files:** B2, since the root manifest and `crates/` are not this task's; it sees `"desktop"` in a made-up line of members.
- **One test and its line:** `the_kinds_of_code_are_kept_apart` guards `|| names(&short, what)` in `Apart::found_in` (`tests/rules.rs`): without it the made-up view that takes `&mut model::Model` passes. In the code itself any row of the table above does.
- **`DK5-fix`: a test of `process.rs` that depended on timing.** `this_process_and_a_child_say_what_they_use` asked the system about a child at the moment it was started, and was red 3 times of 6 in the gate's container (0 bytes resident, 0 private); never on a hosted machine. Now the child says a line first (`sh -c "echo ready; read line"`, `cmd /c "echo ready& set /p line="`) and is asked then: 20 of 20 green in the container. Why a process just started reads as 0 there was not followed further than that.
- **Differs from the plan:** nothing in what it does. The step of DK1b left `desktop.yml` together with the step of the rough figure. `tests/same_pictures.rs` and the scripts stay, played by hand.
- **The size of DK5:** code and documents +211 -1,224, tests +1,589 -43 with 1,094 of them moved (so 495 new, 470 of them `tests/rules.rs`), the workflow +2 -62, against 250 expected. Past twice with the tests counted in, so it stopped at this green state.

## What the second reader found

Their comment on pull request 140 says it whole. **Sound, by the reader:** DK2 is a move (1,654 lines unchanged, the rest followed by hand); the pattern is real (`update` does no input or output, reads no clock, knows no egui); no new dependency; nothing in `crates/`; `desktop.yml` is safe and names no id; a served answer past 20 s gives an honest error.

- **Done in `DK-C1`:** the fault of the note (above); and a test for each of the seven faults in `update/` that no test saw, each seen red with its fault planted:

  | Fault | Test in `update/tests.rs` |
  |---|---|
  | any list ends the waiting | `a_list_of_an_earlier_text_does_not_end_the_waiting` |
  | "unanswered" stays after a list | `a_list_takes_away_the_line_of_a_question_without_an_answer` |
  | losses not counted | `a_loss_of_events_is_followed_from_status_to_status` |
  | more rows asked only at the last row | `more_rows_are_wished_forty_rows_before_the_last_one_loaded` |
  | a start keeps engine and status | `a_start_forgets_which_engine_answered_before_and_its_status` |
  | a start keeps the health | `a_start_forgets_what_was_worked_out_of_the_engine_before` |
  | a start keeps the refusal | `a_start_after_an_engine_that_refused_and_ended_has_no_refusal` |

- **For DK4** (the coordinator's decision), **done there:** **a test that runs a frame.** Before it `Window::ui` could lose the news, the keys, `FrameBegan` or `FrameDrawn`, or read the keys as if there were always a list, and a view could leave out `TextChanged` or `RowsInView`, and every local test stayed green. The hosted pictures would catch lost news, lost typing and a lost F1; not Enter, Ctrl+C, the arrows, a missing `RowsInView` or the timing messages, which the script does not use.
- **For DK5, done there:** the rule on the whole model looked for the text `&mut Model`, and `model: &mut crate::model::Model` passed: now no file under `update/` may name the type at all, by whatever path. **And the faults outside `update/` that stayed green:** a line without its end accepted from the window's own engine (`engine/link/talk.rs`) has its test, `a_line_without_its_end_is_no_answer`, seen red with that check taken out of `Talk::line` (a cut line was then given as an answer). **Four have none yet,** for no reason but the size of DK5: `busy` asked again though a newer search waits (`is_overtaken` in `engine/fetch.rs`); and in `engine/worker.rs` what is known of the last list lost after a refusal (`now.or(held.made.take())`), early wishes not taken first (the first arm of `gather`), `More` beside a search (`self.list.is_none()` in `Turn::take`). Each is a test of some thirty lines with `fake` of `engine/tests.rs`.
- **Two things a newcomer stumbled on, both gone with DK4:** whether the key for copying was pressed goes round the messages as a flag (`copies`, from `keys::read` into the views); and `window/middle.rs` reads Enter for the folder's field, while `keys.rs` says no key is read elsewhere (rule 6).
- **Two differences of DK3 that were not named before** (neither can hurt, says the reader): Ctrl+Shift+C with Enter or Ctrl+Enter in one frame both act (before, only the opening); a search is wished at each change and not once after the drawing, so two changes in one frame give two wishes (the thread keeps the newest), and `More` can follow a `Search` where it came before it.

## For chunk 3 (the typed client, DK27)

- After "more rows" went without an answer the thread keeps the higher limit, so F5 and each renewal ask the same long question again; only `too_large` puts the limit back. Older than this chunk (the reader's follow-up 4).
- The rows on the screen are named as the earlier text's after a refusal; name them so after a question without an answer too (the reader's follow-up 5).
- To measure for the 20 s: first byte to last of 100,000 rows by path and by size, on a loaded machine.

- **The deadline of a question to a served engine goes to the typed client.** Today the window waits 20 s (`PATIENCE` in `engine/link.rs`) and says "a question went without an answer" when that runs out. Since W26d2 the engine has no bound on the making of rows after the first byte, so 20 s is the window's own figure and no longer the sum of the engine's. Whatever the client does then: what the window shows when a served answer takes longer than it waits must be an honest error, never something that looks whole. The figure is not to be changed before that (the coordinator's decision).

## Left undone

- **Four tests of old faults in the engine's thread** (above, "For DK5"; X-DK-C1b-2 in `tracker/phase-4/notes/DK-C1b.md`).
- **The line "Versions" of the panel** shows the program's version, so `4-panel.png` is recorded again at every change of version, or the picture test is red. Proposed: make the line a steady figure (`measured` in `view/panel.rs`) and record the picture once more.
- The views still read the clock in four places (whether a note still stays, the line "has not answered for n s", the age of the list, how long the engine has been recovering): each is steady under `Steady`, so the recorded pictures do not need the time; a view that is told the time is not built.
- The README's table of keys is by hand. The row menu in `view/list.rs` writes the names of keys itself ("Ctrl+Enter"): DK15 builds the menu from one table.
- `tests/same_pictures.rs` and the two scripts are run by nobody now. They are kept for what only a real window shows; a later chunk that changes what the script can do should play them once on a hosted Windows machine.
