# Chunk 1 of the window's plan: notes for whoever builds next

Kept current with each commit. Read `tracker/desktop/plan.md` first; this file says what the plan does not.

## For the next agent: where it stands

**The chunk is split in two** (the coordinator's decision, after DK1a came to four times its expected lines):

- **`DK-C1`** = DK1a, DK1b, DK2, DK3. Branch `task/dk-c1`, draft pull request 140. Its landing notes: `tracker/phase-4/notes/DK-C1.md`.
- **`DK-C1b`** = DK4, DK5. Branch `task/dk-c1b`, made from the head of `task/dk-c1` (`git worktree add .claude/worktrees/dk-c1b -b task/dk-c1b task/dk-c1`), commit titles `DK-C1b: DK4, ...`, its own draft pull request once `DK-C1` has landed and the branch is rebased over `phase-4`, its own landing notes `tracker/phase-4/notes/DK-C1b.md`. This file goes on for both.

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
| **Still owed for `DK-C1`** | **It cannot land yet:** a flaky step of the gate (`churn`) is repaired first, by another worker (T3-2). When that has landed on `phase-4`: rebase `task/dk-c1` over it, the hosted full gate on the last code commit (`gh workflow run ci.yml --ref task/dk-c1 -f run=full-gate`), its run into the block of `tracker/phase-4/notes/DK-C1.md`, the dry landing (`pwsh tools\land.ps1 -Task DK-C1 -DryRun` from the main checkout). After the gated commit only that notes file may change |
| DK4, DK5 | not begun |

**What a newcomer would get wrong:**

1. **The size rule, as the coordinator restated it:** the stop is at twice the expected lines of *code and documents*, without tests and without the workflow. Tests and the workflow are reported beside it and do not stop the work.
2. **The plan's lists of files leave things out.** Expect, in every task: the workflow (`.github/workflows/desktop.yml`), `desktop/README.md`, `desktop/tests/rules.rs`, the scripts under `desktop/scripts/`, and test helpers in `engine/tests.rs`. DK1a's list did not name `worker.rs`, `window.rs`, `window/bars.rs`, `middle.rs`, `panel.rs`, `says.rs` and `query.rs`, all of which a refusal by its code had to reach.
3. **A repair of a pushed commit is a new commit** (`DK-C1: DK1b-fix, ...`), never a rewrite. A commit whose hosted run is red on purpose is titled `DK-C1, red: ...`, and the job `every commit` of `desktop.yml` knows such a title: it builds and lints the commit and lets it off its tests, names it in a warning with the tests that fail (or "its tests pass here"), and counts it apart in its last line. The head of a pull request is never let off, whatever its title. No file names a commit of the branch by its id: a rebase and the landing change the ids. **No later commit may have a title that begins `DK-C1: DK1b`:** the pictures' other side is found by that title (below), and such a commit would hide whatever DK2 and DK3 changed. A repair is named after the newest task it touches.
4. **Each push of the branch cancels the `desktop.yml` run before it** (its concurrency group). Let a run end before the next push if its result is wanted.
5. **Builds on the owner's machine go through `tools/slot.ps1`** and wait in a queue; nothing under `desktop/src` may be edited while a check of it waits or runs, since `tests/rules.rs` reads the files when it runs. No window is opened on the owner's screen: the pictures are played on the hosted Windows machine only.
6. **The window's lints deny `unwrap`, `expect`, `panic` in tests too:** tests return `Result` and use `assert!`.

## How the hosted pictures are played

- `desktop/tests/same_pictures.rs` has two tests that a usual run leaves out (`--ignored`): `the_six_states_are_played` makes a tree of made-up names with fixed times in a temporary folder, starts the built window twice with `--script` (`scripts/no-folder.script`, then `scripts/six-states.script` with an engine of its own) and writes six PNG files into the folder named by `KOJAST_PICTURES`; `the_pictures_of_the_two_folders_are_the_same` compares that folder with `KOJAST_PICTURES_BEFORE` pixel by pixel and says where the first difference is.
- **The hosted Windows machine opens a window** and plays all six in about seven seconds. The Linux job does not play them (no display was tried).
- The step of `desktop.yml` ("The six pictures, as they were and now", Windows only) makes a worktree of the other side under the runner's temporary folder, plays the six states there into the folder "before" with the build folder of the checkout (`CARGO_TARGET_DIR`), plays them at the pull request's own commit into "now", and compares.
- **The other side is found, not named** (the coordinator's decision: the plan's "DK2's commit writes the id of DK1b's commit into the step" does not survive a rebase or the landing, which squashes). It is the pull request's base, if the base has `desktop/scripts/six-states.script`; while it has not, it is the newest commit of the pull request whose title begins `DK-C1: DK1b`, which is the repair `DK1b-fix`. So a later repair of DK1b that changes a picture on purpose becomes the other side by its title. **For `DK-C1b`** the base has the script once `DK-C1` has landed, and nothing need change. DK5 takes the step out.
- **Seen red for a picture that differs:** the commit `DK-C1, red: ...` writes "Index." for "Index" in the bottom bar on purpose, and its hosted run (53080867431) is red in this step: the other side was found by its title, and each of the six pictures differs in 233 to 1,267 pixels, all in the bottom bar. The commit after it puts the label back.
- **What made two plays of one commit differ** (found on the hosted machine, not by reading): the row under the system's pointer is drawn lighter, and each new window opens at another place under the pointer. From the step `steady` on, the window is told nothing of the system's pointer (`Pressed::input_hook` in `window.rs`). A note in the bottom bar stays for 2.5 s by the clock, so `steady` leaves notes out too. If a later task adds anything that is timed by the clock, moves by itself, or depends on where the window is, `steady` must cover it.
- The text cursor does not blink (set in `window/look.rs`); the help window fades in, so the scripts wait 400 ms before a picture.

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
| the tests of `window.rs` | `window/tests.rs` |
| `table::Act`, `table::Scroll` | `message::Act`, `model::Scroll` |

`window.rs` is the shell: it holds the model, the ends of the channels, the script's things, and a frame. DK4 makes it `app.rs` and gives the views the form `fn(&Model, &mut Ui, &mut Vec<Message>)`; until then a view takes `&mut Window`, reads `window.model...` and calls `window.send(Message::...)`.

## How to add

**A message.** (1) A variant of `Message` in `message.rs`, named for what happened. (2) An arm in `update.rs` that hands it to a function under `update/`, which takes the parts of the model it changes by name and returns `Vec<Effect>`. (3) A test in `update/tests.rs`: a model made by hand (`model()`, `with_rows(n)`), the message, then what the model holds and which effects came back. (4) Whoever saw it happen sends it: a view, `keys.rs`, or the shell. (5) `tests/rules.rs` is red if the function takes `&mut Model`.

**An effect.** (1) A variant of `Effect` in `message.rs`: something done outside, with what it needs. (2) An arm in `Window::carry_out` (`window.rs`) that does it. (3) If it can fail, the failure comes back as a message (as `hand_over` sends `Message::Said`). (4) The update's test compares the returned effects, so `Effect` stays `PartialEq`. (5) No effect reads the model.

**A key.** (1) A row of `KEYS` in `keys.rs`: the chord, whether it needs a list, what it does (a message, steps, or the copying), and its two texts for the help page. (2) If its entry is new on the page, its keys as written go into `LINES`, on the line they share. (3) Rows are looked for in the table's order, a key with something held down before the same key alone. (4) `every_key_has_its_line_in_the_help_and_no_key_is_bound_twice` is red otherwise. (5) The README's table of keys is by hand, still.

**A picture** (until DK4 records them in the repository). (1) A `shot NAME.png` in `desktop/scripts/six-states.script`, after `answer` and `wait 400`. (2) Its name in `PICTURES` of `tests/same_pictures.rs`. (3) Only made-up names in it: the tree is `FILES` in that file. (4) The hosted Windows job plays it. (5) Two plays must give the same pixels, so see "what made two plays differ" above.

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

- **For DK4** (the coordinator's decision): **a test that runs a frame.** Today `Window::ui` can lose the news, the keys, `FrameBegan` or `FrameDrawn`, or read the keys as if there were always a list, and a view can leave out `TextChanged` or `RowsInView`, and every local test stays green. The hosted pictures would catch lost news, lost typing and a lost F1; not Enter, Ctrl+C, the arrows, a missing `RowsInView` or the timing messages, which the script does not use.
- **For DK5:** the rule on the whole model looks for the text `&mut Model`, and `model: &mut crate::model::Model` passes: look for the type's name after `&mut`, whatever its path. And the faults outside `update/` that stay green: `busy` asked again though a newer search waits (`engine/fetch.rs`); a line without its end accepted from the window's own engine (`engine/link/talk.rs`); in the worker, what is known of the last list lost after a refusal, early wishes not taken first, `More` beside a search.
- **For DK4 or DK5, two things a newcomer stumbles on:** whether the key for copying was pressed goes round the messages as a flag (`copies`, from `keys::read` into the views); and `window/middle.rs` reads Enter for the folder's field, while `keys.rs` says no key is read elsewhere (rule 6).
- **Two differences of DK3 that were not named before** (neither can hurt, says the reader): Ctrl+Shift+C with Enter or Ctrl+Enter in one frame both act (before, only the opening); a search is wished at each change and not once after the drawing, so two changes in one frame give two wishes (the thread keeps the newest), and `More` can follow a `Search` where it came before it.

## For chunk 3 (the typed client, DK27)

- After "more rows" went without an answer the thread keeps the higher limit, so F5 and each renewal ask the same long question again; only `too_large` puts the limit back. Older than this chunk (the reader's follow-up 4).
- The rows on the screen are named as the earlier text's after a refusal; name them so after a question without an answer too (the reader's follow-up 5).
- To measure for the 20 s: first byte to last of 100,000 rows by path and by size, on a loaded machine.

- **The deadline of a question to a served engine goes to the typed client.** Today the window waits 20 s (`PATIENCE` in `engine/link.rs`) and says "a question went without an answer" when that runs out. Since W26d2 the engine has no bound on the making of rows after the first byte, so 20 s is the window's own figure and no longer the sum of the engine's. Whatever the client does then: what the window shows when a served answer takes longer than it waits must be an honest error, never something that looks whole. The figure is not to be changed before that (the coordinator's decision).

## Left undone, and for DK4 and DK5

- Functions over 60 lines remain in the views (`panel::index` 134, `table::show` 113, `middle::list`, `bars::bottom`, `player::play` 128, and others) and files over 400 lines (`window.rs`, `window/bars.rs`, `window/panel.rs`): DK4 takes the views apart, DK5 checks.
- The views still read the clock in three places (`NOTE_STAYS`, the line "has not answered for n s", the age of the list): DK4's pictures without a window need them steady or told the time.
- The README's table of modules is DK4's; its table of keys is by hand.
- The row menu in `window/table.rs` writes the names of keys itself ("Ctrl+Enter"): DK15 builds the menu from one table.
