# DK-C4-red: the red tests of chunk 4

Begun 2027-01-02 from `3de8f06`. The tests are on the branch `task/dk-c4-red`, in
`crates/kojast/tests/forms/` (one file for each form, taken in by `tests/serve.rs`), the refusal
of named days on Linux at the end of `tests/serve.rs`, and the held first scan in `tests/watch.rs`.
Each form's builder brings its own file to its own branch: those of DK-E2b came with DK-C4-1.

Red commit `3d4b17c`, draft pull request 247, hosted runs 53262828460 (ci) and 53262828449 (desktop).
Windows, locally, `cargo xtask check --quick`: all steps passed but "tests", red in 22 new tests and
in no other. Linux, in the container (only `--test serve --test watch`): 23 new tests red, no other.
Seen green with temporary tests, taken out before the commit: the harness itself (words, the
order by size, a refusal, a saved index made by hand), and an engine over a refused folder on Linux.

A second red commit, on top of DK-C4-1, for two findings of its check-point reader: both tests in
`tests/forms/below.rs` whose names begin with `a_saved_index_`, and in `xtask/src/watcher.rs`
`a_folder_that_a_whole_index_refuses_is_not_taken_for_found`. DK-C4-1 makes them green.

A third red commit, on top of DK-C4-2, for what its reader found: four new tests in
`tests/forms/endings.rs` and the table of `doc:` in the one of `audio:` and its kin, the program in
`tests/question.md` (methods of a question), five in `xtask/src/churn.rs`, and a part each of
one in `xtask/src/shadow.rs` and `xtask/src/watcher.rs`. Two more are green before and after:
`a_letter_that_a_terminal_acts_on_is_escaped_in_an_ending` and
`what_is_below_an_unlisted_folder_is_not_counted`. DK-C4-2 makes the others green.

## For the builders of the later forms

What the design note leaves open and the red tests ran into. Points 1 to 5 were about DK-E2b and
are ruled (`DK-C4-1.md`).

- 6 (DK-E4). Oldest or smallest first has no option: `--descending` can only say descending, and time
  and size go so already. Only `sort:dm-ascending` in the text gives it.
- 7 (DK-E4). `read.sort` when only the option names the order: the note says both "the order that was
  applied" and "left out if the text did not name it". The tests take either.
- 8 (DK-E4). The tests want ties in path order in both directions, as the order by size has them.
- 9 (DK-E3). The note has no form of `read` that tells `*.rs` from `ext:rs`; the test wants them to differ.
- 10 (DK-E3). The tests want a kind (`audio:`) to list its endings in `read.endings`.
- 11 (DK-E5). `size:>1kb` may be read as 1024 or 1025 and up; a range includes both ends.
- 12. No test, and the note is silent: a time in the future, folders under `dm:`, the values of
  `tiny` to `gigantic`, `folder:src` without a space.
- 13. `a_sign_that_is_not_built_is_refused_and_named` in `tests/serve.rs` holds `ext:rs` and goes red
  with DK-E3, though `tracker/desktop/notes/chunk-3.md` says that file stays; `main.rs` prints by the
  option's order, which is wrong for `sort:size` in the text. `dm:today` by a made-up rule (a clock
  set back, a midnight that is skipped) could not be red before its interface is there, and `dm:today`
  on Windows has no test: DK-E5's builder adds both.

## Changelog
none

## Decisions
none

## Findings
none

## Bugs for GitHub
none
