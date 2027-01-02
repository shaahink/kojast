```
task:     DK-F4-2
status:   doing: a second reader comes before the full gate
gated:    not yet   red: a7c4213 (branch `task/dk-f4-2-red`, pull request 257), hosted run 53298955556 (`desktop`), the same six red on Linux and on Windows
gate:     not yet
lines:    product none; window +62 -156 outside tests, by `git diff --numstat origin/phase-4...HEAD -- desktop/src` without the files of tests; the line to stop at is 150
closes:   #214; of #228 points 1 and 2
differs:  nothing yet. Left of the row: DK-F4-3 (#221, and #228, point 4)
```

**What was done.**

| Of | Before | Now |
|---|---|---|
| #214 | The window counted the time of the first scan, of its own engine only, and showed the middle of two moments | The panel shows `scan_ms` of the engine's status, whoever started the engine. The window's count is gone (`ScanClock` in `health.rs`) |
| #228, 2 | `Stopper::settle` held its lock while an engine ended, and the window's `stop()` waited for that lock | It takes the engine out, lets the lock go and then waits |
| #228, 1 | The words " of the protocol and " anywhere in an error made an engine one of another version | They count only in an error of the kind `Why::Failed`, and only outside quotation marks (`is_of_another` in `look.rs`) |

**Where the engine gives no figure** the panel has none: "not over" while the state is `scanning`, else "the engine does not say it" (an engine from before it had the figure; an index loaded from a file would say the same, and no engine serves one today).

**Point 1 of #228 without the library.** `kojast` has no kind of its own for another protocol: it is `Why::Failed` with a text. By reading `client/reach.rs` and `error.rs`, every path in the errors that reach this place is written as `{:?}` does, between quotation marks and with those in it marked. So what stands between them is passed over. It is still known by words: if the library changes them, `an_engine_of_another_protocol_is_known_by_the_words_of_the_library` is red. A kind of its own would end that: a variant of `Why` with the engine's protocol and version (group "client answers").

**What the shorter lock made necessary:**

- `begin()` is called by the engine's thread before it lets go of the engine before, and no more by `connect`. A stop does not wait for that engine's end now, so it can come before `connect`, whose `begin()` would have wiped it out.
- `no_engine_is_seen_unnoted_while_nobody_holds_the_record` stopped the window by the lock that `settle` held. It would have stayed green and seen nothing. A look at a made-up engine holds the lock there now.

**The red tests,** green with the repair on both systems:

| Of | Test | Red with |
|---|---|---|
| #214 | `the_time_of_the_first_scan_is_the_engines_own_figure` | "8.00 s ± 1.00 s" for "4.32 s" |
| #214 | `no_time_of_the_first_scan_is_shown_that_the_engine_does_not_give` | "8.00 s ± 1.00 s" for "not over" |
| #214 | `the_hover_says_that_the_time_of_the_first_scan_is_from_the_engine` | the hover "Measured by this window, of its own engine only" |
| #228, 2 | `the_window_does_not_wait_for_the_end_of_an_engine` | "the window waits until the engine has ended" |
| #228, 1 | `an_engine_is_started_for_a_folder_that_is_named_like_an_error` | "The engine is of another version: no engine is running for ..." |
| #228, 1 | `an_engine_that_is_not_understood_is_not_called_one_of_another_version` | "An engine of another version serves ..." |

**Marks in a name.** A name can hold what `{:?}` marks: a quotation mark (on Linux), a backslash, also as its last sign. The rule of `is_of_another` was right about them; the tests came after it, on Linux only, each run against the old rule and against the new one without its handling of the marks:

| Test | The old rule | Marks not handled |
|---|---|---|
| `a_folder_with_marks_in_its_name_makes_no_engine_one_of_another_version` | red | red |
| `an_engine_is_started_for_a_folder_with_marks_in_its_name` | red | green |
| `marks_in_a_name_hide_no_engine_of_another_protocol` | green | red |

The 8 seconds of the first two red tests are made up by the tests' own helper, which gave every status a count of the window's, for an engine of somebody else too.

**Written with the repair.** Each fault was planted alone, on Windows, and seen:

| Fault | Seen by |
|---|---|
| `begin()` comes after the engine before is let go of | `a_look_is_called_off_also_before_the_engine_before_has_ended` |
| `begin()` does not take the call-off back | `a_stop_is_for_the_start_before_and_quit_for_every_one` |
| `begin()` does not look at Quit | the same |
| The record is held only after the process is started | `no_engine_is_seen_unnoted_while_nobody_holds_the_record`, and no other test |
| Marked quotation marks in a name are not passed over | `no_name_of_a_folder_makes_an_engine_one_of_another_version` |
| What stands between quotation marks is looked at | the same, and `an_engine_that_is_not_understood_is_not_called_one_of_another_version` |
| No engine is ever of another protocol | `an_engine_of_another_protocol_is_known_by_the_words_of_the_library`, and one more |

**Repeats.** The tests of `engine::link` ran 20 times in a row, green on Windows (52 tests) and in the Linux container (57).

**Not verified:** nothing was seen in a real window. The other faults of DK-F4's tables were not planted again; their tests are green.

## Changelog
- L-DK-F4-2-1, Changed: "First scan took" in the index panel is the engine's own figure, for every engine (#214).
- L-DK-F4-2-2, Fixed: The window no longer stands still while an engine ends (#228).
- L-DK-F4-2-3, Fixed: A folder whose name has the words " of the protocol and " can be searched (#228).

## Decisions
| K-DK-F4-2-1 | 2027-01-02, by the run; rule: honest | Without `scan_ms` the panel says "not over" or that the engine does not say it, and never a count of the window's own | Under that name it would be taken for the engine's | To keep the window's count for older engines | `desktop/src/view/panel/index.rs` |
| K-DK-F4-2-2 | 2027-01-02, by the run; rule: honest | The engine's thread says that a look begins before it lets go of the engine before | A stop during that wait would be lost | `begin()` in `connect`, as before | `desktop/src/engine/worker.rs` |
| K-DK-F4-2-3 | 2027-01-02, by the run; rule: simpler | An engine of another protocol is known by the library's words outside quotation marks | It needs no change of the library | To wait for a kind of its own | `desktop/src/engine/link/look.rs` |

## Findings
| X-DK-F4-2-1 | DK-F4-2 | On Linux `Process::end` starts the system's `kill` and waits for it, and `Stopper::end` does so under its lock, on the window's thread too. It is the wait for `kill` and not for the engine; by reading, not timed (`end` in `desktop/src/platform/process/unix.rs`, called from `Held::end` in `desktop/src/engine/link/stopper.rs`) | left: an issue of its own, which the run files |

## Bugs for GitHub
none
