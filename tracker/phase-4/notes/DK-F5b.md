```
task:     DK-F5b
status:   done
gated:    fd64f26   red: 80eebec, efaa303 and 9a0c765 (branch `task/dk-f5b-red`, pull request 245), hosted runs 53260008598, 53260790945 and 53264516046, red in seven, in those and one more, and in the four of the second round
gate:     hosted full gate, run 53265793885: windows GREEN, linux GREEN
lines:    product none; window +211 -108 (expected 150), README +4 -2; tests +665 -71
closes:   #226, #202
differs:  one `cargo fmt` ran outside `tools/slot.ps1`; it built nothing. The second reader found 8d7da42 broken in one point (X-DK-F5b-1), so the task was gated a second time
```

**What was done.** How the last question for rows ended is one value, `results.last` (`Last` in `desktop/src/model/results.rs`): `Answered`, `Refused(tried, refusal)` or `Unanswered(tried, why)`. It is replaced whole when a question ends, and by a start; while a question is on its way the end of the one before holds, so that no line comes and goes with every key.

**What becomes of the next rows is not in it.** It is `next` of the list itself (`Next` in `desktop/src/engine.rs`): `AsScrolled`, `Wished`, `NotHad`, or `NotSent(why)`. At 8d7da42 it was in `Last`, and a failed renewal then wiped out that the engine sends no more rows. The two have different lives: how a question ended is over with the next question, while what the engine sends of a list is true of that list, whatever is asked after it. Kept in the list it goes with the list, and a new list begins anew; only `NotSent` is handed on, to the same list made again by itself or by F5. It is still set by hand in one place when a question fails, `brought_nothing` in `update/news.rs`, in two cases: next rows that failed are `NotHad`, and after any other failure a wish that is out goes back to `AsScrolled`, since the thread may have passed it over. The second has a cost: the window cannot tell such a wish from one that still waits in the thread, so a second can be made (X-DK-F5b-4).

**Changed on purpose:** after the next rows failed, a failed F5 does not allow another try by scrolling; that waits for a new list.

| Before | Now |
|---|---|
| `refused` | `Last::Refused` |
| `unanswered`, of a search | `Last::Unanswered` |
| `unanswered`, of a status | `engine.no_status`, which a status clears, and only that (or another engine, or none) |
| `is_left` | gone: read from `Last::Unanswered` and the list (`tried()`) |
| `no_more` | `Next::NotSent`, in the list |
| `more_wished` | `Next::Wished`, in the list, and `Next::NotHad` once that question has failed |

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

| Reader, 1, at 8d7da42 | `that_there_are_no_more_rows_is_still_said_when_the_same_list_cannot_be_renewed` |
| Reader, 3, at 8d7da42 | `that_f5_brought_nothing_is_said_until_a_list_comes` |
| Reader, 4, at 8d7da42 | `a_text_on_its_way_is_not_said_to_have_no_answer` |
| Reader, 5, at 8d7da42 | `the_page_of_an_empty_search_without_an_answer_says_so` |

**Seen green only** (written with the repair; the news they use did not exist before). Without the repair none was seen red. The builder planted three faults at once in `update/news.rs`, and the four tests of the views were red with them; for the reader to plant again, one by one:

| Test | The line it guards |
|---|---|
| `an_earlier_search_without_an_answer_does_not_end_the_waiting_for_this_one` (#226, 3, the second half) | `if !sought.is_for(&tried.asked)` in `take` |
| `a_refusal_in_the_view_before_does_not_end_the_waiting` | the same |
| `a_status_without_an_answer_is_not_taken_for_a_search_without_one` | that `status` leaves `shown.last` alone |
| `that_there_are_no_more_rows_is_still_said_of_the_same_list_renewed` | that `list` hands `NotSent` on |
| `a_question_without_an_answer_is_told_for_what_it_was` (the thread, `engine/tests.rs`) | `tried` in `engine/fetch.rs`, `NoStatus` in `engine/status.rs`; no fault was planted; 20 times green in a row on Windows, and green in each hosted run on both systems |

**Guards of the second round,** green at 8d7da42 and after. Each fault was planted alone in the new code and seen:

| Fault | Seen by |
|---|---|
| A list that no key asked for leaves the value | `more_rows_are_asked_for_again_of_each_list_of_a_search` |
| A failed status ends the waiting | `a_status_without_an_answer_does_not_end_the_waiting` |
| The drop of late news, or `is_for`, ignores the order | `a_refusal_in_the_order_before_does_not_end_the_waiting` |
| The same search is judged by the text only | `a_list_in_another_view_or_order_is_read_from_its_top` |
| A start leaves the line of a failed status | `a_failed_status_is_not_said_of_another_folder` |
| A late `NoStatus` is taken | `a_status_that_failed_in_the_folder_before_is_dropped` |
| The line above the rows never says that the engine sends no more | `with_no_more_rows`, which four tests begin with, and the reader's first |
| A wish that the thread passed over stays for good | `more_rows_are_promised_only_where_scrolling_asks_for_them` |

Left without a guard, of the reader's twelve: 9 to 12, which harm no user.

**Older tests.** Those that made the news or read the five values now name the new forms; each asks for the same. One had its made-up data changed: `a_renewed_list_keeps_the_picked_row_by_its_path` gave the renewed list another order than the one on the screen, which is another search since #202; now only its rows are turned round.

**Left of #226, 3:** a late failure is told from a newer search by what was asked, not by which asking it was. So an earlier question for the same text, view and order still ends the waiting for the newer one (X-DK-F5b-2).

**Of #201** the first three boxes are done: earlier rows are named, they promise no more by scrolling, and a status does not take the line away. **There stay** the last four: that the rows are not renewed is said only in a hover; F5 after a search stopped for time; the help and the README on signs; a first search refused as `busy`.

**Runs on `fd64f26`** (pull request 246): `desktop.yml` 53265381398 (`every commit` and both window jobs green), `ci.yml` 53265381376. The full gate of `8d7da42` was 53261983170, green too. **Runs on `8d7da42`:** `desktop.yml` 53261365783 (`every commit` and both window jobs green; `quit.rs` ran on Linux, and has no test on Windows), `ci.yml` 53261365788.

## Changelog
- L-DK-F5b-1, Fixed: The window goes on saying that a search got no answer until one comes, and no longer says "No more rows" of another search or folder (#226).
- L-DK-F5b-2, Fixed: A list of another search is shown from its top, also when it comes late, by F5 or by itself (#202).

## Decisions
| K-DK-F5b-1 | 2027-01-02, by the run; rule: simpler | How the last question ended holds until the next one ends, not until it is asked | The lines under the box would come and go with every key | To empty it with each question | `desktop/src/model/results.rs` |
| K-DK-F5b-2 | 2027-01-02, by the run; rule: honest | "No more rows" is kept with its list, and stays when the same list is made again or could not be | The index changes often, and the question would be refused each time | In the one value, as at 8d7da42: a failed renewal wiped it out | `desktop/src/engine.rs` |
| K-DK-F5b-3 | 2027-01-02, by the run; rule: honest | A late refusal of an earlier search is not shown | The newer one is still waited for, and is the one in the box | To show it and go on waiting | `desktop/src/update/news.rs` |

## Findings
| X-DK-F5b-1 | DK-F5b, its second reader | At 8d7da42 a failed renewal or F5 of a list wiped out that the engine sends no more rows of it, and a scroll asked the refused question again | repaired in this task |
| X-DK-F5b-2 | DK-F5b, its second reader | An earlier asking of the same text, view and order that fails still ends the waiting for the newer one (`is_for`); the rest of #226, 3 | left: the following task |
| X-DK-F5b-3 | DK-F5b, its second reader | "No more rows" stays over a renewed list that is whole; older than this task | left: the following task |
| X-DK-F5b-4 | DK-F5b, its second reader, second look | A failed F5, or a late failure that is dropped, while a wish for more rows is out allows a second wish, and the list grows two steps (`brought_nothing`). The same comes without a failure when a renewal is answered meanwhile, which is older. The cause: a wish for more rows does not say of which list | left: the following task; filed by the orchestrator |
| X-DK-F5b-5 | DK-F5b, its second reader, second look | No test guards `next: Next::default()` in `engine/fetch.rs`: told as `Wished`, no more rows would ever be asked for | left: the following task; filed by the orchestrator |
| X-DK-F5b-6 | DK-F5b, its second reader, second look | No test guards that a list of the same search that a key asked for is a new list, read from its top (`list` in `update/news.rs`) | left: the following task; filed by the orchestrator |
| X-DK-F5b-7 | DK-F5b, its second reader, second look | No test holds the behaviour changed on purpose (above) | left: the following task; filed by the orchestrator |
| X-DK-F5b-8 | DK-F5b, its second reader, second look | The README, on when the line of a search without an answer goes, leaves out the end of the engine | left: the following task; filed by the orchestrator |

## Bugs for GitHub
none
