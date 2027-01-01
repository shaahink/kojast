```
task:     DK-F1
status:   done
gated:    6f58bef   red: 6e2bb76, hosted run 53169516340, red on both systems in the eleven tests marked "red" below
gate:     hosted full gate, run 53170594293: windows GREEN, linux GREEN
lines:    product none; window +114 -137 (expected 90), `desktop/README.md` +17 -11; tests +335 -79; worked in the container through the lock and on hosted machines
closes:   #186, #187
differs:  `hints`, `plain_letters` and `says_how_read` are removed here and not in DK25, since nothing true was left for them to say; every refusal but `busy` is taken for one that does not pass
```
**What was done.** The window and a search the engine refuses. The window's checks on the gated commit are `desktop.yml` 53170596633: both systems and every commit green. The red tests are pull request 198.

- **The update and the engine's thread:** more rows are asked for only of a list that answers the search box (`rows_in_view`), and the thread checks it again for whoever wishes (`Wanted::has`, `engine/worker.rs`). After a refusal the thread renews nothing (`Wanted::is_refused`), but after `busy` it asks for the search in the box when the index changes, as before.
- **The words:** the line above the rows says "and scrolling brings no more", and names the earlier text, or only the view or the order (`says::whose`); the hover is `says::rows_below`.
- **The list of issue 186, in its order:** (1) `rows_that_stay_after_a_refusal_are_scrolled_without_a_question` red, `more_rows_are_not_asked_of_a_text_that_was_refused` red. (2) `rows_that_stay_after_a_refusal_promise_no_more_of_them` red, `rows_whose_next_ones_were_refused_promise_no_more_of_them` red. (3) `a_scroll_does_not_bring_the_list_of_another_search` red. (4) `rows_of_an_earlier_order_are_not_called_those_of_an_earlier_text` red, `rows_of_an_earlier_view_are_not_called_those_of_an_earlier_text` red. (5) `rows_of_the_same_search_are_not_called_those_of_another` red. (6) `an_answer_after_a_refusal_is_scrolled_as_before` and `more_rows_of_an_answer_after_a_refusal_are_its_own`, green before too: it held already. (7) the README, and `rows_that_stay_after_an_unsupported_search_are_not_renewed` red (in the red commit its name ends `after_a_refusal_are_not_renewed`).
- **Issue 187:** `the_help_says_that_signs_are_refused_and_are_letters_in_quotes` red, `a_refused_sign_is_never_said_to_be_taken_as_a_letter` red.
- **Added with the repair, never red:** `a_search_refused_as_busy_is_asked_again_at_the_next_renewal`, `rows_are_named_by_what_of_their_search_is_earlier`.
- **One picture changed,** `5-help.png`, for the new sentence of the help: recorded in the container and looked at. The other five drawn there are byte for byte the recorded ones.
- **`desktop/README.md`, other issues:** the row about the engine's memory answers 184 point 1 and 194 point 3; the paragraph "Its own engine" answers 194 point 2. Left: 184 points 2 and 3, 194 points 1, 4 and 5.
- **For DK25:** `hints`, its table and `plain_letters` are gone; `words`, `parts`, `quoted` and `lower` stay. **For DK27:** `Found` and `List` have no `says_how_read` and `FoundFields` no `read`; `Made` has the field `asked`.
- **Not done or not checked:** no real window was opened and no real engine asked: refusals in the tests are made up. The hover was called as a function, not seen. While an answer is only on its way and nothing is refused, the line still says "more as you scroll" though a scroll then asks nothing; left so that it does not change at each key. **A slip:** one `docker ps` and one `docker volume ls` that only looked ran without the lock.

## Changelog

- L-DK-F1-1, Fixed: in the desktop window, scrolling the rows that stay after a refused search no longer asks for the refused text, and the line above them says what is earlier: the text, the view or the order.
- L-DK-F1-2, Fixed: the window's help says that signs such as `*` are refused outside quotes and are plain letters in them.

## Decisions

| K-DK-F1-1 | 2027-01-01, by the run; rule: honest, then simpler | The rows that stay after a refused search are a still picture: not scrolled for more, not renewed | The engine is asked for what is in the box, and those rows are of another search | Asking for more rows of the earlier search | `desktop/README.md`, "The rows that stay are a still picture" |
| K-DK-F1-2 | 2027-01-01, by the run; rule: honest | After `busy` alone the window asks the search in the box again by itself, when the index changes | `busy` passes and an answer is owed; of no other refusal is it said that asking again can help | Asking after no refusal, or after each | `engine/fetch.rs`, `is_refused` |

## Findings

| X-DK-F1-1 | DK-F1 | By reading: a list of another search than the one shown that comes by F5 or a renewal, as after `busy`, is not read from its top, and "No more rows" of the list before it can stay above it: `list` in `update/news.rs` resets both for `Cause::Key` only | an issue, by the coordinator |
| X-DK-F1-2 | DK-F1 | By reading: when the question for more rows goes without an answer, the line goes on saying "more as you scroll", but more rows are wished for once for a list, so a scroll brings none until the list is made again | an issue, by the coordinator |

## Bugs for GitHub

none
