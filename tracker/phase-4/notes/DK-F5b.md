```
task:     DK-F5b
status:   done
gated:    8d7da42   red: 80eebec and efaa303 (branch `task/dk-f5b-red`, pull request 245), hosted runs 53260008598 and 53260790945, red in the first seven and in all eight of the tests named below, and in no other
gate:     hosted full gate, run 53261983170: windows GREEN, linux GREEN
lines:    product none; window +166 -104 (expected 150), README +4 -2; tests +433 -71
closes:   #226, #202
differs:  one `cargo fmt` ran outside `tools/slot.ps1`; it built nothing
```

**What was done.** How the last question for rows ended is one value, `results.last` (`Last` in `desktop/src/model/results.rs`): `Answered`, `MoreWished`, `NoMore(why)`, `Refused(tried, refusal)` or `Unanswered(tried, why)`. It is replaced whole when a question ends, and by a start; while a question is on its way the end of the one before holds, so that no line comes and goes with every key. Only the wish for the next rows takes its place at once.

| Before | Now |
|---|---|
| `refused` | `Last::Refused` |
| `unanswered`, of a search | `Last::Unanswered` |
| `unanswered`, of a status | `engine.no_status`, which a status clears, and only that (or another engine, or none) |
| `is_left` | gone: read from `Last::Unanswered` and the list (`tried()`) |
| `no_more` | `Last::NoMore` |
| `more_wished` | `Last::MoreWished`, and after it the cause in `tried` (`has_wished_more()`) |

`News::Refused` and `News::Unanswered` carry what was asked and why (`Tried`), and a failed status is news of its own, `NoStatus`. A refusal or a missing answer of another search than the one in the box is dropped.

**The tests that were red first,** on both systems:

| Of | Test |
|---|---|
| #226, 1, first search | `a_first_search_without_an_answer_is_still_said_after_a_status` |
| #226, 1, next rows | `next_rows_without_an_answer_are_still_said_after_a_status` |
| #226, 2, another folder | `that_there_are_no_more_rows_is_not_said_of_another_folder` |
| #226, 2, `busy` and a renewal | `that_there_are_no_more_rows_is_not_said_of_another_text` |
| #226, its first comment, 1 | `a_late_list_does_not_leave_the_line_of_the_folder_before` |
| #226, 3 | `a_refusal_of_an_earlier_search_does_not_end_the_waiting_for_this_one` |
| #226, 4 | `nothing_is_said_of_a_list_while_an_engine_starts` |
| #202 | `a_list_of_another_search_is_read_from_its_top_whatever_asked_for_it` (`update/tests.rs`) |

**Seen green only** (written with the repair; the news they use did not exist before). Without the repair none was seen red. The builder planted three faults at once in `update/news.rs`, and the four tests of the views were red with them; for the reader to plant again, one by one:

| Test | The line it guards |
|---|---|
| `an_earlier_search_without_an_answer_does_not_end_the_waiting_for_this_one` (#226, 3, the second half) | `if !sought.is_for(&tried.asked)` in `take` |
| `a_refusal_in_the_view_before_does_not_end_the_waiting` | the same |
| `a_status_without_an_answer_is_not_taken_for_a_search_without_one` | that `status` leaves `shown.last` alone |
| `that_there_are_no_more_rows_is_still_said_of_the_same_list_renewed` | `if !matches!(shown.last, Last::NoMore(_))` in `list` |
| `a_question_without_an_answer_is_told_for_what_it_was` (the thread, `engine/tests.rs`) | `tried` in `engine/fetch.rs`, `NoStatus` in `engine/status.rs`; no fault was planted; 20 times green in a row on Windows, and green in each hosted run on both systems |

**Older tests.** Those that made the news or read the five values now name the new forms; each asks for the same. One had its made-up data changed: `a_renewed_list_keeps_the_picked_row_by_its_path` gave the renewed list another order than the one on the screen, which is another search since #202; now only its rows are turned round.

**Of #201** the first three boxes are done: earlier rows are named, they promise no more by scrolling, and a status does not take the line away. **There stay** the last four: that the rows are not renewed is said only in a hover; F5 after a search stopped for time; the help and the README on signs; a first search refused as `busy`.

**Runs on `8d7da42`** (pull request 246): `desktop.yml` 53261365783 (`every commit` and both window jobs green; `quit.rs` ran on Linux, and has no test on Windows), `ci.yml` 53261365788.

## Changelog
- L-DK-F5b-1, Fixed: The window goes on saying that a search got no answer until one comes, and no longer says "No more rows" of another search or folder (#226).
- L-DK-F5b-2, Fixed: A list of another search is shown from its top, also when it comes late, by F5 or by itself (#202).

## Decisions
| K-DK-F5b-1 | 2027-01-02, by the run; rule: simpler | How the last question ended holds until the next one ends, not until it is asked | The lines under the box would come and go with every key | To empty it with each question | `desktop/src/model/results.rs` |
| K-DK-F5b-2 | 2027-01-02, by the run; rule: honest | "No more rows" stays when the same list is made again | The index changes often, and the question would be refused each time | To clear it with every list | `desktop/src/update/news.rs` |
| K-DK-F5b-3 | 2027-01-02, by the run; rule: honest | A late refusal of an earlier search is not shown | The newer one is still waited for, and is the one in the box | To show it and go on waiting | `desktop/src/update/news.rs` |

## Findings
none yet

## Bugs for GitHub
none
