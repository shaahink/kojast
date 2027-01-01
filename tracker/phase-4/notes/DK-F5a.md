```
task:     DK-F5a
status:   done
gated:    1e096a7   red: f5a1235 (branch `task/dk-f5a-red`, pull request 229), hosted run 53203740439, red in the eight tests named below
gate:     hosted full gate, run 53208985595: windows GREEN, linux GREEN
lines:    product none; window +39 -23 (expected 60); tests +424 -79; worked about 1:15 from the first push, most of it waiting for hosted runs
closes:   #227
differs:  a pushed commit was rewritten once more than the brief allowed, by K-DK-F5a-2
```

**What was done.** Every start of an engine has a number. `begin` in `desktop/src/update/search.rs` counts it up, whether another folder was chosen, the engine was asked for again by hand, or one that ended is started again by itself. The wish `Start` carries it, the thread (`Worker::number`) sends each piece of news with it, and `update/news.rs` drops news of another start.

| News | Of another start | Why |
|---|---|---|
| `List` | dropped | The issue: rows of the old folder, which ended the waiting and opened there |
| `Status` | dropped | The panel and the icon would describe the old index, and the new engine's first rate and losses would be worked out from it |
| `Engine` | dropped | It gave the old folder's title and said that an engine answers while one is still looked for |
| `Refused`, `Unanswered` | dropped | Each ended the waiting for a question that the new engine had not answered |
| `NoMore` | dropped | It is about a list that is gone |
| `NoEngine` | dropped | It said that there is no engine while the new one is being started |
| `Ended` | dropped | After a late `Engine` it planned a start. Alone it was dropped before too, by the phase; that line stays for an engine that Quit ended |
| `Roots` | taken | The folders served are asked of the system, not of an engine, also before the first start |

**One test and the line it guards:** `a_list_of_the_folder_before_is_dropped`, the line `if of != engine.start` in `update/news.rs`. In the thread, `news_carries_the_number_of_the_start_it_is_of` guards `self.number = number` in `engine/worker.rs`. **Red, eight on both systems:** that test of the thread, and in `update::tests` `a_list_`, `a_status_` and `a_refusal_of_the_folder_before_is_dropped`, `that_the_folder_before_has_no_more_rows_is_dropped`, `a_question_unanswered_in_the_folder_before_is_dropped`, `that_the_folder_before_had_no_engine_is_dropped`, `an_engine_of_the_folder_before_and_its_end_are_dropped`. To compile, the red commit had the numbers; the thread told 0 and the update did not look.

**The second reader** held the repair (`e70ba72`, now `5127ae0`, moved without a change). Four harmful faults it planted turned no test red, so `1e096a7` adds a guard for each; the four faults were not planted again. They are `a_late_list_of_the_folder_before_is_not_drawn` (the shell), `of_several_starts_the_last_is_begun_with_its_own_number`, `what_an_engine_did_not_answer_and_its_end_carry_its_number` and `news_from_two_starts_back_is_dropped`. **Runs on `1e096a7`:** `desktop.yml` 53208299297 (`every commit` and both window jobs green), `ci.yml` 53208299252.

## Changelog
- L-DK-F5a-1, Fixed: After another folder is chosen in the window, an answer still on its way from the folder before is no longer shown as the new folder's, and no row opens in the old folder (#227).

## Decisions
| K-DK-F5a-1 | 2027-01-01, by the run; rule: honest | Each start of an engine has a number, and the window drops news of another start | The phase does not tell two starts apart | To empty the channel at a start: what the thread sends after that would still come | `desktop/src/update/news.rs` |
| K-DK-F5a-2 | 2027-01-01, by the run; rule: simpler | The pushed commit `ca537ff` was amended to `1e096a7` for a lint in a test file, with a lease, for the last time | Nobody had read it, and `every commit` would have stayed red for good | A new commit for the lint | pull request 232 |

## Findings
| X-DK-F5a-1 | DK-F5a | `no_more` of the old folder outlives one case more: a late list of it for a typed text used to clear it; now that is dropped, and the new folder's first list has the cause `Again`, which does not | DK-F5b (#226) |
| X-DK-F5a-2 | DK-F5a | Quit while an engine is still being found: its `Engine` news has the current number and sets `Running`, so its end plans a start (`quit` in `update/window.rs`; older than this task) | left: not this task's; for the next fold to place |
| X-DK-F5a-3 | DK-F5a | That a start overtakes a busy search (`is_overtaken` in `engine/fetch.rs`) is guarded by no test | left: not this task's; for the next fold to place |
## Bugs for GitHub
none
