```
task:     DK-C3b-1
status:   done
gated:    55561ca   red: 5e483e8, hosted run 53185173818, red on both systems in beside_an_engine_that_does_not_answer_none_is_started, after_more_rows_without_an_answer_the_list_is_asked_for_as_it_was and rows_after_a_search_without_an_answer_are_named_as_the_earlier_texts; 65916f0, hosted run 53185974677, red on both in the_window_writes_no_line_of_the_protocol and a_question_is_made_by_the_builder (and in no_struct_has_over_twelve_fields, which DK-C3b-2 turns green)
gate:     hosted full gate, run 53187502624: windows GREEN, linux GREEN; before it the window's check, run 53186875448, green in `window, linux`, `window, windows` and `every commit`
lines:    product none; window +313 -381 with its README (expected about 150 for the whole of DK27, which was cut in two after the stop: the builder stopped at 508 and the run accepted it); tests +484 -257
closes:   none
differs:  DK27 is cut in two: here the client goes under the link, in DK-C3b-2 `engine/answers.rs` goes | three changes of behaviour, ruled by the run: (1) every engine of the window serves, and one that is not to stay is ended by its process, so a window ended from outside leaves it running; (2) beside an engine that somebody else started and that does not answer none is started, and the page cannot give the number of its process, which the client does not know; (3) where an engine cannot serve the window has none, and the page says why | the window's own engine is now under the channel's bounds, 32 MB for an answer and eight places | the smaller points of issue 201 and issue 202 are a task of their own
```

**What was done.** Every engine is asked through `kojast::Client`, one the window started too: `engine/link/served.rs` is the one way, `talk.rs` is gone, and nothing holds the input or output of the engine's process. Checks: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` in `desktop/`, and `desktop.yml`.

- **How each question is bounded:** a search and a status 20 s (`PATIENCE`), the first look for an engine and the folders that are served 3 s (`TO_FIND`), a started engine 20 s until it first answers, asked every 20 ms. Nothing of this is on the thread that draws. That a question ends at its deadline: `a_question_ends_at_its_deadline_and_the_next_is_answered`; that it leaves no thread: the library's `nothing_of_the_client_starts_a_thread`.
- **Rulings and tests.** (1) `every_engine_of_the_windows_own_is_started_to_serve`, `an_engine_that_is_not_to_stay_is_ended_with_the_window`, and in `tests/there_all_day.rs` an engine of `--connect own` is in the record and `--quit` ends it. (2) `beside_an_engine_that_does_not_answer_none_is_started`; one from Kojast's own record is ended and replaced, as before. (3) `without_a_folder_to_serve_in_no_engine_is_started_and_the_page_says_why`, `an_engine_with_the_rights_of_an_administrator_is_told_to_be_started_without`. No folder: on Linux none at `XDG_RUNTIME_DIR`, or at `/run/user/UID` if that is not set or is no whole path; on Windows `LOCALAPPDATA` is not set or is no whole path. A refusal: on Windows with an administrator's rights that the other programs lack, on Linux if others can enter the folder. The bound of an answer: `an_answer_over_the_engines_bound_is_told_as_too_large`, `an_answer_that_is_too_large_leaves_the_rows_and_advises_a_longer_text`.
- **Tests that start a real engine:** only `tests/there_all_day.rs`, on hosted machines; its guard ends the engine by the number of its process, whatever the test saw. The other tests run the library's engine on a thread, or a program of the system that waits, ended by a guard.
- **Changed texts:** the hovers of "Whose", "Root" and "First scan took", the pages of (2) and (3), and a dead engine is told by the client's reason in place of "its output ended". No recorded picture changed.
- **Not done or not checked:** the round trip before and after (the plan's rough figure) is not measured: owed to the quiet round, issue 176. No window was opened on the builder's machine. The page for an administrator's engine was seen in a test with the engine's words, not with such rights; a folder that others can enter was not tried. `docs/architecture.md` (section 11) still says that the window's own engine is asked over its input: put right in DK-C3b-2. A slip: two `docker ps`, which only look, ran outside the lock.

## Changelog

- L-DK-C3b-1-1, Changed: the engine that the desktop window starts with `--connect own`, or for a script without `--settings`, serves like any other, so `kojast search` can ask it. The window ends it when it closes.
- L-DK-C3b-1-2, Known: a window that is ended from outside leaves such an engine running. A later window or `--quit` ends it; after a script without `--settings` it has to be ended by hand.
- L-DK-C3b-1-3, Known: the desktop window has no engine where an engine cannot serve: without a folder of the user's own for it, or on Windows with an administrator's rights. The page says why.

## Decisions

| K-DK-C3b-1-1 | 2027-01-01, by the run; rule: simpler | The window ends an engine that is not to stay by its process, and the engine gets no option to serve and end with its input | One way to ask, and no new thing in the engine in a pure move | An option of the engine that keeps the old guarantee | `link/own.rs`, `link/stopper.rs` |
| K-DK-C3b-1-2 | 2027-01-01, by the run; rule: honest | Beside an engine of somebody else that does not answer the window starts none | A second one cannot serve the folder, and over its input it held the whole index again | Starting one all the same | `what_to_do` in `link.rs` |

## Findings

| X-DK-C3b-1-1 | DK-C3b-1 | The client cannot name the process of an engine that does not answer: the engine's file does not hold it | issue 213 |
| X-DK-C3b-1-2 | DK-C3b-1 | 100,000 rows pass 32 MB when a path takes about 270 bytes on average as written in the answer, where a backslash counts twice [computed from the form of a row, not measured] | issue 212, beside DK26 |
| X-DK-C3b-1-3 | DK-C3b-1 | "First scan took" begins with the engine's first answer; the engine says its own figure, `scan_ms` | issue 214 |
| X-DK-C3b-1-4 | DK-C3b-1 | An engine of another protocol, and one refused for its rights, are known only by words of the library; a test holds each | issue 213; it was X-DK-C2-2 |
| X-DK-C3b-1-5 | DK-C3b-1 | An engine that is not to stay outlives a window that is ended from outside; an option of the engine, "serve, and end with the input", would end it | issue 211 |

## Bugs for GitHub

none
