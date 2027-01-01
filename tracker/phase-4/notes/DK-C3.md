```
task:     DK-C3
status:   blocked: W39 and the repairs of its reader's first look are pushed, with the orchestrator's ruling on the first of them; the reader's second look is owed; then DK-E6 and DK-E2a; DK27 and W39-2 wait for chunk 2
gated:    1da8876 (W39 and W39-fix)   red: d7bed11, hosted run 53095680016, red in the 18 new tests on both systems; the repair's test: 8719284, hosted run 53103601471, red in that test alone on both systems; the ruling's test: red by hand before the change, on Windows, and no red branch for it (the orchestrator)
gate:     none yet for the chunk; W39 and its repairs: hosted quick gate of the pull request, run 53108046651: windows GREEN, linux GREEN
lines:    product +1165 -450 (expected 600 for W39; the stop line, 1,300 for repairs that a reader asked for, is 135 away), of them 253 moved unchanged from ask.rs into client/reach.rs, so 912 new; tests +1090; worked 4:05 from this builder's first build place, waits for hosted runs in it, the builder before not recorded
closes:   none
differs:  W39 changes eight files its list does not name, each judged needed or harmless by the reader (chunk-3.md, "Differs from the plan") | two of the red tests, the two of a deadline with a stand-in, are changed in form so that no speed of the machine decides them (K-DK-C3-4) | the repair's red run was started by hand, since the red branch's pull request no longer merges (X-DK-C3-3) | what is left of the reader's finding 1 is said and not repaired, and on Windows its repair does not reach a root that a person types (K-DK-C3-5, X-DK-C3-5)
```

Chunk 3 of the desktop plan: W39, DK-E6, DK-E2a, in the draft pull request 150. W39 (`70becbc`) is done and was read at its check point: `broken`, by one finding. `67eb5eb` and `383fa0e` repair that and five smaller ones, each with a test seen red; `1da8876` narrows the repair of the one finding, by the orchestrator's ruling. What a program gets from the library, how a deadline ends and what it does not end, each test with the line it guards, and what ran where and how often: `tracker/desktop/notes/chunk-3.md`, "W39" and "W39-fix".

## Changelog

- L-DK-C3-1, Added: `kojast status [--root DIR] [--json] [--problems N]` asks the running engine how its index stands: the state, the entries, what may be missing and why, and which program answers.
- L-DK-C3-2, Added: a typed client in the library (`Client`, `Question`, `Answered`, `Unanswered`), which `kojast search` and `kojast status` use. A program that asks through it writes and reads no line itself.
- L-DK-C3-3, Changed: a question that gives up at its deadline leaves no thread behind, also through the older `ask`; it is told as "no answer from the engine", with what was waited for.

## Decisions

| K-DK-C3-1 | 2027-01-01, by the run; rule: honest | The client starts no thread: every wait ends at the question's one deadline by the system's own call | A thread that waits is what the old `ask` could leave behind. A pipe opened for overlapped use on Windows, a socket that never waits and `poll` on Linux; no new dependency | A thread for each question with a wait on a channel, as before | `client/reach.rs`, `serve/windows.rs`, `serve/linux.rs`; `nothing_of_the_client_starts_a_thread` |
| K-DK-C3-2 | 2027-01-01, by the run; rule: honest | A deadline that passes is `Why::TimedOut` whatever had come; a line without its end is never given out | Since W26d2 rows are sent as they are made, so a part of an answer can look like rows | To give out what had come, marked as cut | `Lines::next`; `a_deadline_that_passes_while_the_engine_still_writes_is_an_error_and_no_answer` |
| K-DK-C3-3 | 2027-01-01, by the run; rule: simpler | A new error type, `Unanswered` with `Why`, and not new cases of `NotAnswered`; `ask` stays as a thin layer until W39-2 | The window matches `NotAnswered` in full, and an engine commit may not turn it red (B3) | New cases of `NotAnswered` | `client/unanswered.rs`, `ask.rs` |
| K-DK-C3-4 | 2027-01-01, by the run; rule: honest | The two deadline tests with a stand-in begin the client's time only when the stand-in has done all it does, and so ask through `reach` and `Lines` and not through `Client` | With 300 ms for all of it, a machine that stood still that long failed them: no test depends on timing | A longer time for a `Client`; a time that grows | `serve/tests.rs`; shown red by a fault made by hand |
| K-DK-C3-5 | 2027-01-01, by the orchestrator's two rulings; rule: honest, then simpler | Only a root written as it is on the disk, which is how an engine's file names it, is found by its text, and the disk is asked nothing about it. Every other root is resolved on the disk, also one written as the engine's user wrote it; that resolving is not bounded by the deadline, and the documents say so | The reader saw 21 s on Windows for a root on a share that does not answer, with a deadline of 0 and of 1 s (1.2 s before W39, at the price of a thread left behind). An engine answers for the folder it resolved and says so when that goes (W30b, W30b-3); of a link in the words it was given it promises nothing, so with a link turned since its start those words would bring the old folder's rows under `complete` and `live` | A thread for the resolving, which could give up in time and would be left behind. To find also the root as it was written for the engine, as `383fa0e` did | `named` in `client/reach.rs`; `a_root_that_an_engine_names_is_found_without_asking_the_disk_about_it`, `a_root_as_it_was_written_for_an_engine_is_asked_of_the_disk`; `docs/architecture.md`, section 7 |
| K-DK-C3-6 | 2027-01-01, by the orchestrator's ruling; rule: honest | `Refused::code` stands, though no command prints it | The plan names it, the field has been in the engine's line since W26d1, and a program that asks again on `busy` needs it. DK-E2a, which adds a code, has `--json` pass an error's code on | To take it out of the library until a command prints it | `client/unanswered.rs` |

## Findings

| X-DK-C3-1 | DK-C3 | The hosted run `tests-20` repeats only the integration tests of `kojast`. Tests of threads and connections inside the crate (`src/serve/tests.rs`) get their 20 rounds on the owner's machine | T2-3, or left: a line of `ci.yml` |
| X-DK-C3-2 | DK-C3 | `Refused::code` is given out by the library and printed by no command: with `--json` an error prints its words only | DK-E2a (K-DK-C3-6) |
| X-DK-C3-3 | DK-C3 | A second red commit of a chunk cannot be run by the red branch's pull request: with the chunk's own commits in its tree it conflicts with the phase branch as soon as both changed a line of a document. The run was started by hand on the branch | T2-3, or left: `tools/red.ps1` could start it so |
| X-DK-C3-4 | DK-C3 | A root found by its text, as it is on the disk, is not asked about on the disk. That it is still the engine's folder rests on the engine noticing another folder at its root's path, which on Windows it does not yet (issue 115) | W30b-4 |
| X-DK-C3-5 | DK-C3 | On Windows the root on the disk is in the `\\?\` form, which nobody types. So there the text finds an engine only for a program that passes `Hello::resolved` on, and for `claim`; `kojast status --root` for a share that does not answer is resolved first, as before the repair (code; the reader's 21 s not measured again) | The orchestrator: to take `C:\x` for the same root in the `\\?\` form would compare words only; or left, and DK27 gives the window the root of the first line |

## Bugs for GitHub

none
