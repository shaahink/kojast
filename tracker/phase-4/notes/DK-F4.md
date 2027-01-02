```
task:     DK-F4
status:   doing: the repair of the second reader's finding waits for its second look, then the full gate
gated:    not yet   red: b12b4a0 (branch `task/dk-f4-red`, pull request 250), hosted run 53269596813, red in nine on Linux and seven on Windows; second round 7e6db69, hosted run 53278290974, red in five on both; third round dc672c1, hosted run 53287393646, red in one on both
gate:     not yet
lines:    product none; window +413 -160 outside tests, by `git diff --numstat origin/phase-4...HEAD -- desktop/src` without the files of tests (`tests.rs`); the line to stop at was raised by the run from 300 to 410 and then to 415. The +402 -153 of the second round left out the 7 lines each way that `started.rs` changed in its own tests. Of the added, 54 moved from `link.rs` to `look.rs`, 48 of them unchanged, since `link.rs` would have had over 400; README +16 -7; the stand-in engine 53
closes:   #218
differs:  point 3 of #228 came in, since it is the same lines as #218, and point 1 of #191, without which two starts at once could not both be right: both points are repaired here, and the two issues stay open for the rest. What is left of the row is DK-F4-2 (#214, and #228, points 1 and 2) and DK-F4-3 (#221, and #228, point 4)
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

**What follows from noting an engine at once:** another window can find it in the record while nobody serves the folder yet. At `c2bb6a0` such a window waited 3 seconds and then ended it, though its own window gives it 20: with an engine that needed 9 seconds the first window had none (the second reader's finding 1). Now there is one number for both, `TO_SERVE` in `link.rs`:

- The second window waits as long as the one that started the engine, counted from when it first sees the entry, and the page says that it waits for another window's engine (`News::Waits(true)`). Once that one has ended, or this window starts one of its own, the thread says so too (`News::Waits(false)`), and the page speaks of no other window. The wait is on the engine's thread, so the window draws on. Another folder or Quit ends it at once (`is_called_off` in `stopper.rs`).
- If the engine serves, it is used. If its process ends, the window starts one of its own.
- When the time is up it does as the window that started it: it ends the engine, starts none and says the same sentence. With `--connect running` it ends nothing. What it ends is only a process that the record names for this folder by number and beginning.
- One that holds the folder's place and cannot be asked is ended too when its time is up, and another is started.

Known costs, all in the README:

- An engine of Kojast's own that hangs and holds its place is ended after 26 seconds at the most, and not after 3: the time begins after the first question, which takes up to 3 seconds, and is looked at only between questions. The second reader saw 24.2 seconds on both systems.
- Where the window that started an engine gives up first, a second one that waited starts its own and can wait 20 seconds more; the first then looks once more, and can wait as long again for the second's.
- An entry that appears during the wait has its own time.
- Closing the window, not Quit, during the wait takes up to 3 seconds: the window waits so long for its thread, and does not call the wait off before.

**No window waits without end for entries that appear** (by reading). An entry appears only when a window starts an engine, and a window does so only where it sees no living entry of the folder. So each new entry costs a window that waited, or that came at the same moment, its place in the queue: it gives up after its time, and a first start that failed is not tried again by itself. One after an engine that ended is, five times in ten minutes, and five starts with their waits are over within that time. The wait is as long as there are windows that start, 20 seconds for each, and only hands or scripts that start ever new windows could go on with it.

The record can name two engines of one folder for a moment; only one of them can serve.

**The lock** is on `engines.json.lock` beside the record (`hold` in `started.rs`).

- It is never held across a wait for an engine. It is held for two things: one change of the record, and the start of an engine's process with its note. The second ends when the system has started the process, and no engine is asked while it lasts.
- Why from before the start: an engine can answer before its window has noted it. Who finds it then, and not in the record, waits for the lock and reads the record once more. Without this I saw the test of two starts at once fail 3 times in 20 on Linux, and never on Windows; the second reader could not repeat it (0 in 35). What holds the rule now is `no_engine_is_seen_unnoted_while_nobody_holds_the_record`, which stops the window between the start and the note.
- One left by a process that died stops nobody: it is a lock of the system's on an open file, not the file's being there, and the system takes it back with the process. `a_lock_whose_holder_was_ended_stops_nobody` ends a holder and then writes. While a holder lives a writer gives up after 5 seconds, and the panel says that the engine could not be noted.

**Found on the way, by a new test:** right after an engine was ended its place seems for a moment to be held by one that does not answer. I saw it on Windows first, but the test fails on Linux too without the repair. "Start the engine again" on an engine of an earlier window then ended with a page that blamed an engine "Kojast did not start". Now a look without an answer is made again for up to 3 seconds. The cost: where an engine that somebody else started cannot be asked, the page says so after 3 seconds and not at once.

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
| A look without an answer is not made again | `started_again_by_hand_an_engine_that_was_there_is_replaced` (on Windows, and by the second reader on Linux) |
| `--connect own` uses an engine that somebody else started | `a_start_with_its_own_engine_has_none_beside_one_that_is_not_kojasts`, and two more |
| The entry of a start that failed stays, or a note takes away another of the folder | `a_start_that_failed_takes_only_its_own_entry_away` |
| The number is not compared | `an_engine_that_is_not_the_noted_process_is_not_called_kojasts_own`, and one more |
| The loser of two starts without a record uses the winner's engine | `of_two_windows_without_a_record_the_second_has_no_engine` |

**The second round.** Red first, on both systems (`7e6db69`), all in `link/tests.rs`: `a_slow_engine_is_left_to_its_window_and_used_by_a_second` and `a_very_slow_engine_leaves_neither_window_without_one`, each also `_with_connect_own`, and `a_window_that_started_an_engine_and_lost_it_is_not_said_to_have_started_none`. Written with the repair, each fault planted alone on Windows and seen:

| Fault | Seen by |
|---|---|
| The second window waits 3 seconds, as before | the four of the slow engine |
| The engine is not ended when its time is up | `an_engine_that_never_serves_has_the_same_time_from_every_window` |
| `living` gives only the first entry of a folder | `an_engine_is_known_as_kojasts_own_by_any_entry_of_its_folder`, and one more |
| `connect` does not end what it replaces | `an_engine_that_hangs_is_ended_and_another_started_in_its_place` |
| The lock is let go before the process is started | `no_engine_is_seen_unnoted_while_nobody_holds_the_record` |
| Another folder or Quit does not end the wait | `a_wait_for_anothers_engine_ends_when_the_window_wants_it_no_more` |
| What is ended is of any folder (`living` does not look at the folder's name) | `when_the_time_is_up_only_a_process_that_the_record_names_is_ended`, and one more |

**"Told by the number alone", planted twice,** since the second reader could not repeat what this file said. Both change `is_of` in `started.rs` to compare only the number (`now.is_some_and(|now| now.id == self.process)`):

- That alone: seen by `a_record_whose_process_started_at_another_time_is_not_ours`, `what_was_started_is_found_again_by_its_folder` and `the_engines_that_are_left_are_ended_and_no_other_process`; not by `when_the_time_is_up_only_a_process_that_the_record_names_is_ended`, since the end compares the beginning a second time. So it is as the reader says.
- That, and `all_living` hands on the process that has the number now in place of the recorded one, so that the second comparison has nothing to compare: seen by those three and by `when_the_time_is_up_only_a_process_that_the_record_names_is_ended`. This is what I had planted in the second round, and had not said.

**The third round.** The second reader's second look: the page went on naming another window's engine while the window waited for its own. Red first on both systems (`dc672c1`): `the_page_speaks_of_no_other_window_once_this_one_has_started_its_own_engine`. Each fault planted alone, on Windows, and seen; none of the tests needs luck with the time, each has a second or more between right and wrong:

| Fault | Seen by |
|---|---|
| A start of its own after another's that hung is not told | `an_engine_that_hangs_is_ended_and_another_started_in_its_place` |
| The end of another's engine during the wait is not told | `that_another_windows_engine_has_ended_is_told_during_the_wait` |
| `begin()` does not take the call-off back | `a_stop_is_for_the_start_before_and_quit_for_every_one` |
| `begin()` does not look at Quit | the same |
| The starter's own time halved | `the_window_that_started_an_engine_and_a_second_wait_for_it_as_long` |
| The second window's time tripled | the same |
| An engine that holds its place and is noted gets 3 seconds | `an_engine_that_cannot_be_asked_has_its_time_only_if_it_is_noted` |
| One that nobody noted gets 20 seconds | the same |
| A later entry gets no time of its own | `an_engine_that_is_noted_during_the_wait_has_its_own_time` |

Seen green only by me, and each red for a fault of its own by the second reader: `a_wait_for_an_engine_on_its_way_is_told_before_its_end` (`engine/tests.rs`), `that_another_windows_engine_is_waited_for_is_kept_until_the_next_start` (`update/tests.rs`), `the_page_says_that_another_windows_engine_is_waited_for` (`view/tests.rs`), and `that_the_engine_was_not_started_by_this_window_is_said_where_one_was_wanted` (`desktop/src/view/tests.rs`).

**The tests start** `desktop/examples/stand_in.rs`, the library's engine as a process of its own that serves in the test's folder. `cargo test` builds it; with the name of a test, or with `--bin`, cargo does not: `cargo build --examples` first. The tests of `engine::link` ran 20 times in a row at the end of the second and of the third round, green on Windows and in the Linux container.

**A slip.** In the second round I ran a script `red2.py` from the temp folder that the agents share, which was another's: my own had not been written. It stopped at its first check and changed nothing in this worktree. I also wrote a `red2.ps1` there and moved it away; if another agent had a file of that name, it is gone. My scripts have a folder of their own since.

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
| K-DK-F4-6 | 2027-01-02, by the run; rule: honest | No window ends a noted engine of Kojast's own that runs and does not serve yet before the time its own window gives it; one number for both, 20 seconds; then it does and says what that window does | An engine that its own window waits for was ended by another, and a window was left without one | 3 seconds, as at `c2bb6a0` | `desktop/src/engine/link.rs` |
| K-DK-F4-7 | 2027-01-02, by the run; rule: honest | The page says what is waited for, another folder or Quit ends the wait, and the line to stop at is raised to 410 lines for it, and to 415 for the third round | A wait that nothing can end would hold the engine's thread for up to 20 seconds | The rule alone, in some 60 lines | `desktop/src/engine/link/look.rs` |

## Findings
| X-DK-F4-1 | DK-F4 | An engine that was just ended seems for a moment to hold its place and not to answer, on Windows and on Linux; "Start the engine again" on one of an earlier window could fail by it. Older than this task | repaired in this task |
| X-DK-F4-2 | DK-F4 | An engine that took over 3 seconds from its start to serving was ended by a second window that started meanwhile, and the first could be left with none | repaired in this task (K-DK-F4-6) |
| X-DK-F4-3 | DK-F4 | A window ended between the start of its engine's process and the entry in the record leaves one that no record names: a moment, where it was until the first answer | left: said in the README |
| X-DK-F4-4 | DK-F4, second reader | One entry of the record that is not understood makes every engine in it unknown, and the next start writes the record with its own engine alone. Older than this task (#191, point 2); new is that a start that fails writes the record too | left: DK-F3b |
| X-DK-F4-5 | DK-F4, second reader | While another holds the record's lock for 10 seconds, an ordinary start goes on without its note, and nothing tries again when the lock is free: that engine stays unknown, though the panel says so | left: the run files it |

## Bugs for GitHub
none
