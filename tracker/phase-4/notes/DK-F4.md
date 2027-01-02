```
task:     DK-F4
status:   doing: the repair waits for the second reader, then the full gate
gated:    not yet   red: b12b4a0 (branch `task/dk-f4-red`, pull request 250), hosted run 53269596813, red in nine on Linux and seven on Windows
gate:     not yet
lines:    product none; window +292 -132 outside tests (expected 140 without the lock), of which some 70 moved unchanged from `link.rs` to `look.rs`, since `link.rs` would have had over 400; README +15 -6; tests +612 -5, and 53 for the stand-in engine
closes:   #218; point 1 of #191; point 3 of #228
differs:  #228, point 3, came in, since it is the same lines as #218; and point 1 of #191, without which two starts at once could not both be right. What is left of the row is DK-F4-2 (#214, and #228, points 1 and 2) and DK-F4-3 (#221, and #228, point 4)
```

**What was done.** Whose an engine is, is told by the number of its process, which it names in its status: it is Kojast's own if `engines.json` has a living process with that number (`look_for` in `desktop/src/engine/link/look.rs`). Before, any engine that answered was Kojast's own if some living process was noted for the folder.

| Of | Before | Now |
|---|---|---|
| #218, 1 | `--connect own` started an engine without a look, which could not serve beside one that was left | It looks first and uses one of Kojast's own; the window says so in a line and in the panel |
| #218, 2 | An answer without a process number was taken for the child's | Only an answer with the child's own number is (`answers` in `own.rs`) |
| #218, 3 | Of two windows the second had no engine | With a record both use one engine; without a record the second has none and its page says why |
| #218, 4 | An engine was noted after its first answer | At once after its start, and again with its version. A start that failed takes its own entry away |
| #228, 3 | The noted process was not compared with the one that answers, so Quit would have ended another | Compared |
| #191, 1 | Two writers at once lost an entry | One after the other, under a lock |

**What follows from noting an engine at once:** another window can find it in the record while nobody serves the folder yet, and would have ended it as one that serves nobody. So that is waited for, for 3 seconds at the most, before it is ended as before. The record can name two engines of one folder for a moment; only one of them can serve.

**The lock** is on `engines.json.lock` beside the record (`hold` in `started.rs`).

- It is never held across a wait for an engine. It is held for two things: one change of the record, and the start of an engine's process with its note. The second ends when the system has started the process, and no engine is asked while it lasts.
- Why from before the start: an engine can answer before its window has noted it. Who finds it then, and not in the record, waits for the lock and reads the record once more. Without this the test of two starts at once failed 3 times in 20 on Linux, and never on Windows.
- One left by a process that died stops nobody: it is a lock of the system's on an open file, not the file's being there, and the system takes it back with the process. `a_lock_whose_holder_was_ended_stops_nobody` ends a holder and then writes. While a holder lives a writer gives up after 5 seconds, and the panel says that the engine could not be noted.

**Found on the way, by a new test on Windows:** right after an engine was ended its place seems for a moment to be held by one that does not answer. "Start the engine again" on an engine of an earlier window then ended with a page that blamed an engine "Kojast did not start". Now a look without an answer is made again for up to 3 seconds. The cost: where an engine that somebody else started cannot be asked, the page says so after 3 seconds and not at once.

**The red tests,** all in `desktop/src/engine/link/tests.rs`, green now. Their bodies are as they were, but for two helpers (`noted`, and the start of somebody else's engine, which two more tests use).

| Of | Test | On |
|---|---|---|
| #218, 1 | `a_start_with_its_own_engine_has_one_beside_one_that_such_a_start_left` | both |
| #218, 1 | `a_start_with_its_own_engine_has_one_beside_one_that_an_ordinary_start_left` | both |
| #218, 2 | `an_answer_without_a_process_number_is_not_taken_for_the_childs` | Linux |
| #218, 2 | `an_engine_without_a_process_number_keeps_its_entry_in_the_record` | Linux |
| #218, 3 | `a_second_window_beside_one_with_its_own_engine_has_one_and_leaves_the_firsts` | both |
| #218, 3 | `two_windows_with_their_own_engine_that_start_at_once_both_have_one` | both |
| #218, 4 | `an_engine_that_stays_is_noted_before_its_first_answer` | both |
| #218, 4 | `an_engine_that_ends_with_its_window_is_noted_before_its_first_answer` | both |
| #228, 3 | `an_engine_that_is_not_the_noted_process_is_not_called_kojasts_own` | both |

**Written with the repair.** Each fault was planted alone, on Windows, and seen:

| Fault | Seen by |
|---|---|
| The lock is not waited for | `two_that_note_an_engine_at_once_are_both_in_the_record`, `a_lock_whose_holder_was_ended_stops_nobody` |
| The record is not read once more under the lock | `an_engine_that_answers_before_it_is_noted_is_known_as_kojasts_own` |
| An engine on its way in another window is not waited for | `an_engine_on_its_way_in_another_window_is_waited_for` |
| A look without an answer is not made again | `started_again_by_hand_an_engine_that_was_there_is_replaced` (Windows) |
| `--connect own` uses an engine that somebody else started | `a_start_with_its_own_engine_has_none_beside_one_that_is_not_kojasts`, and two more |
| The entry of a start that failed stays, or a note takes away another of the folder | `a_start_that_failed_takes_only_its_own_entry_away` |
| The number is not compared | `an_engine_that_is_not_the_noted_process_is_not_called_kojasts_own`, and one more |
| The loser of two starts without a record uses the winner's engine | `of_two_windows_without_a_record_the_second_has_no_engine` |

Seen green only: `that_the_engine_was_not_started_by_this_window_is_said_where_one_was_wanted` (`desktop/src/view/tests.rs`).

**The tests start** `desktop/examples/stand_in.rs`, the library's engine as a process of its own that serves in the test's folder. `cargo test` builds it; with the name of a test, or with `--bin`, cargo does not: `cargo build --examples` first. The tests of `engine::link` ran 20 times in a row, green: on Windows 20 times, in the Linux container 40 times.

**Not verified:** nothing was seen in a real window. That a difference between the version of the engine in use and that of the program `--engine` names is not said: the window does not know the second without starting it; the panel has the first.

## Changelog
- L-DK-F4-1, Fixed: A window started with `--connect own` has an engine also where Kojast had already started one for the folder: it uses that one and says so (#218).
- L-DK-F4-2, Fixed: Quit in the window ends only the engine that the window asks; a process that was noted for the same folder is no longer taken for it (#228).
- L-DK-F4-3, Fixed: An engine whose window was ended while it started, or that started at the same moment as another, is known later as Kojast's own (#218, #191).

## Decisions
| K-DK-F4-1 | 2027-01-02, by the run; rule: honest | `--connect own` beside an engine of Kojast's own that serves the folder uses it and does not end it, and the window says that it did not start it | Nothing is ended, so no window ends an engine that another still uses, and no process is ended on a guess | To end it and start a new one: two windows would end each other's in turn | `desktop/src/engine/link.rs` |
| K-DK-F4-2 | 2027-01-02, by the run; rule: honest | An engine that no living entry of the record names by its process number is never used as "own" and never ended | Nobody can say that it is Kojast's | To take the one noted process of the folder for it | `desktop/src/engine/link.rs` |
| K-DK-F4-3 | 2027-01-02, by the run; rule: honest | The record is changed under a lock of the system's (#191, point 1, taken from DK-F3b) | Two starts at once lose an entry without it, and now both write at their start | To leave it to DK-F3b: the test of two starts would not be reliable | `desktop/src/engine/link/started.rs` |
| K-DK-F4-4 | 2027-01-02, by the run; rule: simpler | Of two windows without a record that start at once the second has no engine, and the page says so | Without a record nobody can know whose an engine is | To use the first's as somebody else's | `desktop/README.md` |
| K-DK-F4-5 | 2027-01-02, by the run; rule: honest | Whose an engine is comes from the process number in its status; an engine is noted right after its start, and a start that failed takes away only its own entry | A window can be ended from outside at any moment | To note it after its first answer | `desktop/src/engine/link/look.rs` |

## Findings
| X-DK-F4-1 | DK-F4 | On Windows an engine that was just ended seems for a moment to hold its place and not to answer; "Start the engine again" on one of an earlier window could fail by it. Older than this task | repaired in this task |
| X-DK-F4-2 | DK-F4 | An engine that takes over 3 seconds from its start to serving is ended by a second window that starts meanwhile; the first then uses the second's | left: rare, and no window is without an engine for it |
| X-DK-F4-3 | DK-F4 | A window ended between the start of its engine's process and the entry in the record leaves one that no record names: a moment, where it was until the first answer | left: said in the README |

## Bugs for GitHub
none
