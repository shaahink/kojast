```
task:     DK-C1b
status:   done
gated:    fdf2a17   red: none pushed; each task names one test and the line it guards, below
gate:     hosted full gate, run 53100403313: windows GREEN, linux GREEN
lines:    product none; window +2251 -2833 with a move in DK4 (+769 -501) and 1,094 lines of tests moved out of eight files in DK5 (expected 550 and 250); tests +2353 -225 with those 1,094, of them `tests/rules.rs` +470; the workflow +26 -62; worked on hosted machines and through the lock, on Linux in the gate's container
closes:   none
differs:  the list's state has two recorded pictures, one for each separator of paths, and the other five are compared on both systems (not the plan's fallback, Linux only); the rough figure of DK4 is from hosted debug builds; DK5 stopped at green past twice its lines: four tests of old faults in the engine's thread are left (X-DK-C1b-2)
```
**What was done.** The second half of chunk 1 of `tracker/desktop/plan.md`: DK4 and DK5. The window is outside the product's gate; its checks are `desktop.yml`. Everything for whoever builds next is in `tracker/desktop/notes/chunk-1.md`.

- **DK4, three commits.** The files where the plan has them (a move). Every view is `fn(&Model, &mut Ui, &mut Vec<Message>)`, the shell is `app.rs` (245 lines), and tests run whole frames with no window (`app/tests.rs`); sixteen faults planted, each seen. Six designed states are drawn without a window and compared with `desktop/tests/pictures/` on both systems (`each_designed_state_draws_its_recorded_picture`); seen red with a label changed, in all six.
- **One test and its line, DK4:** `a_click_is_seen_in_the_frame_after_it` (`app/tests.rs`) guards `for message in happened { self.send(message); }` in `App::frame` (`app.rs`).
- **The rough figure of DK4** [measured, rough: hosted Windows, debug builds, the script of the six states five times each, 105 lists each; run 53098702684]: from key to screen the median was 17.5 ms before DK4 and 14.7 ms after it, the fastest tenth 7.1 ms and 4.4 ms. Not worse. Nothing was timed on the owner's machine.
- **DK5, one commit and one repair.** `desktop/clippy.toml` and the lint: a function has at most 60 lines, and the four that had more are split (`Player::step`, `script::step`, two tests). The tests of eight files of over 250 lines stand beside them, unchanged (1,094 lines moved). `tests/rules.rs` has the rules of sections 4 and 5 in seven tests, each with a made-up fault; `&mut crate::model::Model` under `update/` is refused by whatever path. The two steps of chunk 1 left `desktop.yml`, so no hosted machine opens a window any more. The README has "How the code is arranged", with each rule and what fails, and the named exceptions with their tasks.
- **One test and its line, DK5:** `the_kinds_of_code_are_kept_apart` (`tests/rules.rs`) guards `|| names(&short, what)` in `Apart::found_in`: without it a view that takes `&mut model::Model` passes. Against the files themselves 22 faults were planted one at a time and each was red (the table is in the chunk's notes); two were green at first, and one of those was a hole: code after a module of tests was read by no rule. Repaired before the push.
- **Checked.** `desktop.yml` and `ci.yml` green on the head with DK4 whole (`desktop` 53098702684, all three jobs, six commits; `ci` 53098702710). On the gated commit, which has DK5, its repair and the chunk's notes: `desktop` 53100397488 green in all three jobs (on Windows 140 tests, the 7 rule tests and the pictures; nine commits each by itself), `ci` 53100397366 green, and the full gate above. On Linux in the gate's container before each push: format, lints, all tests. Not checked: nothing was built or run on Windows on this machine, and no window was opened; B2 (the product does not know the window) was shown its fault on a made-up line only, since the files to plant it in are not this task's.

## Changelog

none

## Decisions

| K-DK-C1b-1 | 2027-01-01, by the coordinator; rule: honest | The state of the list has two recorded pictures, `2-list-backslash.png` and `2-list-slash.png`, each compared where that separator is the system's; the other five are compared on both systems | A view joins the picked row's path with the system's separator, and the window is used on Windows first | Comparing on Linux only; one made-up text for both | `desktop/src/view/tests.rs`, `LIST` |
| K-DK-C1b-2 | 2027-01-01, by the run; rule: simpler | Rule 1 is read as: a file of over 250 lines in all holds no tests | It is what the words say and what a test can count | Counting only the lines outside tests, by which no file had to change | `desktop/tests/rules.rs` |
| K-DK-C1b-3 | 2027-01-01, by the run; rule: honest | An exception of the rules test that is needed no more turns it red, and so does a place it names that is no file | The plan wants the list of exceptions to shrink only | A list kept by hand | `desktop/tests/rules.rs`, `APART` |
| K-DK-C1b-4 | 2027-01-01, by the run; rule: honest | Rule 8 is read as: a field of the model that is a `Vec`, a map, a set or a queue has a row in the table of bounds, and every row names a field and a constant that exist | "A bound in the code" had no form a test could read | Constants for tests only (K-DK-C1-5) | `desktop/tests/rules.rs` |
| K-DK-C1b-5 | 2027-01-01, by the run; rule: honest | The test of what a child process uses asks once the child has said a line | Asked at once it was red 3 times of 6 in the gate's container: a process just started can have no memory yet (X-DK-C1b-1) | Leaving a test that depends on timing | `desktop/src/process.rs` |

## Findings

| X-DK-C1b-1 | DK-C1b | `this_process_and_a_child_say_what_they_use` was red 3 times of 6 on Linux in the gate's container and never on a hosted machine: the child's memory read as 0 right after its start. Older than this chunk | repaired here (K-DK-C1b-5): 20 of 20 green there since |
| X-DK-C1b-2 | DK-C1b | Four faults that the reader of DK-C1 planted in the engine's thread still turn no test red: `busy` asked again though a newer search waits (`engine/fetch.rs`); what is known of the last list lost after a refusal, early wishes not taken first, `More` beside a search (`engine/worker.rs`). Left only for the size of DK5; the fifth, a line without its end, has its test (`a_line_without_its_end_is_no_answer`) | DK-C2, as its first commit, or a `DK5-fix` here if the coordinator says so |
| X-DK-C1b-3 | DK-C1b | `4-panel.png` shows the program's version, so a change of the version turns the picture test red until that picture is recorded again | DK-C2: the line "Versions" as a steady figure |
| X-DK-C1b-4 | DK-C1b | The rules test reads text: a forbidden name in a comment at the end of a line of code is a false alarm, and a name taken in under another by `use ... as` is missed | left: loud in the first case, and the lints and the reader see the second |

## Bugs for GitHub

none
