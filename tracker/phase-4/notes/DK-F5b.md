```
task:     DK-F5b
status:   in progress: the red tests are written, no repair yet
gated:    none yet   red: 80eebec (branch `task/dk-f5b-red`, pull request 245), hosted run 53260008598, red in the seven tests named below and in no other
gate:     none yet
lines:    product none; window 0 so far (expected 150); tests +186 -2
closes:   #226 (when the repair is in)
differs:  nothing yet
```

**What is done.** Seven tests at the end of `desktop/src/view/tests.rs`, on the branch `task/dk-f5b-red`, which is never merged. News is given to the update by hand and the drawn texts are read. They name none of the five values, so the repair can take those away. If the news itself gets another form (below), the lines that make that news change with it, and nothing that is asserted.

| Of #226 | Test |
|---|---|
| 1, first search | `a_first_search_without_an_answer_is_still_said_after_a_status` |
| 1, next rows | `next_rows_without_an_answer_are_still_said_after_a_status` |
| 2, another folder | `that_there_are_no_more_rows_is_not_said_of_another_folder` |
| 2, `busy` and a renewal | `that_there_are_no_more_rows_is_not_said_of_another_text` |
| its first comment, 1 | `a_late_list_does_not_leave_the_line_of_the_folder_before` |
| 3 | `a_refusal_of_an_earlier_search_does_not_end_the_waiting_for_this_one` |
| 4 | `nothing_is_said_of_a_list_while_an_engine_starts` |

**What is next.** The orchestrator reads the hosted run of the red commit. Then the repair, on `task/dk-f5b`: `refused`, `unanswered`, `is_left`, `no_more` and `more_wished` become one value, how the last question ended, replaced whole with every question.

**To know before the repair.**

- `News::Unanswered` is told both of a search (`engine/fetch.rs`) and of a status (`engine/status.rs`), and carries neither which of the two nor the search. So the update cannot keep the two failures apart, nor see that a search without an answer was an earlier one (the second half of finding 3), until the news says so. That half has no red test: with today's news the two cases are the same message.
- `News::Refused` carries the text and not the view and the order: a late refusal of the same text in another view looks like one of this search.
- `what_the_processes_did_is_worked_out_between_two_statuses` (`update/tests.rs`) holds that a status takes away the line of a status that failed. That stays true.

## Changelog
none yet

## Decisions
none yet

## Findings
none yet

## Bugs for GitHub
none
