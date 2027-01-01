```
task:     DK-C3
status:   blocked: at the check point of W39, a second reader reads it; then DK-E6 and DK-E2a; DK27 and W39-2 wait for chunk 2
gated:    70becbc (W39)   red: d7bed11, hosted run 53095680016, red in the 18 new tests on both systems
gate:     none yet for the chunk; W39 alone: hosted quick gate of the pull request, run 53099769243: windows GREEN, linux GREEN; hosted full gate by hand on the same code, run 53099330236: windows GREEN, linux GREEN
lines:    product +1095 -445 (expected 600 for W39), of them 257 moved unchanged from ask.rs into client/reach.rs, so 838 new; tests +876; worked 1:20 from this builder's first build place, the builder before not recorded
closes:   none
differs:  W39 changes eight files its list does not name, each because the change could not stay out (chunk-3.md, "Differs from the plan") | two of the red tests, the two of a deadline with a stand-in, are changed in form so that no speed of the machine decides them (K-DK-C3-4)
```

Chunk 3 of the desktop plan: W39, DK-E6, DK-E2a, in the draft pull request 150. W39 is done and is the check point. What a program gets from the library as a list, how a deadline ends on each system, the tests by name, and what ran where and how often: `tracker/desktop/notes/chunk-3.md`, "W39".

- W39, `70becbc`: the pull request's hosted runs 53099769243 (quick gate) and 53099769182 (the window's check), green on both systems. By hand on `c1dac33`, which is the same code under `crates/` and `xtask/`: the full gate 53099330236 and the integration tests 20 times 53099333641, green on both systems.
- The tests inside the crate 20 times in a row: Windows locally and Linux in the container, 34 tests, 20 of 20 each.

## Changelog

- L-DK-C3-1, Added: `kojast status [--root DIR] [--json] [--problems N]` asks the running engine how its index stands: the state, the entries, what may be missing and why, and which program answers.
- L-DK-C3-2, Added: a typed client in the library (`Client`, `Question`, `Answered`, `Unanswered`), which `kojast search` and `kojast status` use. A program that asks through it writes and reads no line itself.
- L-DK-C3-3, Changed: a question that gives up at its deadline leaves no thread behind, also through the older `ask`; it is told as "no answer from the engine", with what was waited for.

## Decisions

| K-DK-C3-1 | 2027-01-01, by the run; rule: honest | The client starts no thread: every wait ends at the question's one deadline by the system's own call | A thread that waits is what the old `ask` could leave behind. A pipe opened for overlapped use on Windows, a socket that never waits and `poll` on Linux; no new dependency | A thread for each question with a wait on a channel, as before | `client/reach.rs`, `serve/windows.rs`, `serve/linux.rs`; `nothing_of_the_client_starts_a_thread` |
| K-DK-C3-2 | 2027-01-01, by the run; rule: honest | A deadline that passes is `Why::TimedOut` whatever had come; a line without its end is never given out | Since W26d2 rows are sent as they are made, so a part of an answer can look like rows | To give out what had come, marked as cut | `Lines::next`; `a_deadline_that_passes_while_the_engine_still_writes_is_an_error_and_no_answer` |
| K-DK-C3-3 | 2027-01-01, by the run; rule: simpler | A new error type, `Unanswered` with `Why`, and not new cases of `NotAnswered`; `ask` stays as a thin layer until W39-2 | The window matches `NotAnswered` in full, and an engine commit may not turn it red (B3) | New cases of `NotAnswered` | `client/unanswered.rs`, `ask.rs` |
| K-DK-C3-4 | 2027-01-01, by the run; rule: honest | The two deadline tests with a stand-in begin the client's time only when the stand-in has done all it does, and so ask through `reach` and `Lines` and not through `Client` | With 300 ms for all of it, a machine that stood still that long failed them: no test depends on timing | A longer time for a `Client`; a time that grows | `serve/tests.rs`; shown red by a fault made by hand |

## Findings

| X-DK-C3-1 | DK-C3 | The hosted run `tests-20` repeats only the integration tests of `kojast`. Tests of threads and connections inside the crate (`src/serve/tests.rs`) get their 20 rounds on the owner's machine | T2-3, or left: a line of `ci.yml` |
| X-DK-C3-2 | DK-C3 | `Refused::code` is given out by the library and printed by no command: `kojast search` and `kojast status` print an error's words only | the second reader of W39 (B4); else DK-E2a, which adds a code |

## Bugs for GitHub

none
