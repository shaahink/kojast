```
task:     DK-F3a
status:   done
gated:    b690512   red: 50459f5 (branch `task/dk-f3a-red`, pull request 217), hosted run 53201551276, red in the five tests marked (2) below on both systems; before it 269658d, run 53194970034, red in the eight marked (1) on Linux and in the six that are not of a link on Windows
gate:     hosted full gate, run 53202122006: windows GREEN, linux GREEN
lines:    product none; window +146 -35 with `README.md` and `Cargo.toml` (expected 120, stop 240)
closes:   #193
differs:  nobody looks whether the file has changed: every write reads it again and changes only the window's own fields, which also keeps a field it does not know
```
**What was done.** `settings::write` reads the file as it is now and puts in the fields in which the window's settings differ from what the file last had; `put` does the same inside `order` and `place`. The update takes a change for written when the shell says so (`Message::Written`). On the gated commit `desktop.yml` 53202127212 (both systems, every commit) and `ci.yml` 53202127260 are green.

**Numbers:** what the window does not know is kept as its text (`RawValue`, the feature `raw_value` of `serde_json`; no new crate), so it comes back to the last digit, and `1e999` in such a field no longer makes the file "not understood" at the start.

**"Done when", with the tests** (`app/tests.rs`, and `settings/tests.rs` where the name says "it"):
- By hand: `a_change_made_by_hand_while_kojast_runs_is_still_there_after_the_next_write`, `a_file_broken_by_hand_while_kojast_runs_is_left_as_it_is_and_said` (1).
- Unknown: `a_field_the_window_does_not_know_is_still_there_after_a_write` (1); `a_field_it_does_not_know_inside_the_order_stays_when_the_order_changes`, the same `inside_the_place`, `a_number_that_fits_no_float_is_written_back_as_it_was`, `a_number_beyond_every_float_in_a_field_it_does_not_know_is_passed_over` (2).
- A link: `a_settings_file_that_is_a_link_stays_one_and_its_target_keeps_its_rights`, `a_link_that_leads_nowhere_stays_and_is_said` (1, Unix only).
- The line: `the_line_that_the_settings_were_not_written_goes_after_a_write_that_succeeds`, `a_change_whose_write_failed_is_tried_again_by_a_later_frame`, the same `at_the_end` (1); `the_line_goes_when_the_change_that_was_not_written_is_taken_back` (2).

**Guards, green before, each seen red for its planted fault** (519dc3a on the red branch, run 53202224697: these eight red on Linux and nothing else; on Windows the six that are not for Unix): rights given after the text, `a_new_file_has_the_rights_of_the_old_one_before_it_has_a_text` (Unix; came with the repair); a new file left behind, `a_write_that_fails_leaves_no_new_file_behind`; a link's target written in place, `a_file_is_replaced_and_not_written_in_place`; an unreadable file taken as absent, `a_file_that_cannot_be_read_is_not_taken_for_one_that_is_not_there`; a deleted file given the changed fields only, `a_file_that_was_deleted_while_kojast_runs_is_made_again_whole`; an unknown value not noticed at a write, `a_known_field_with_a_value_it_does_not_know_is_not_written_over`; the encoding mark refused at a write, `a_file_that_begins_with_the_mark_of_its_encoding_gets_what_is_chosen` (no real fault: one function takes it off for both); the line of a file broken at the start taken away, `the_line_about_a_file_that_was_broken_at_the_start_stays`.

**`write_whole` is shared:** `engines.json` and the sign-in file keep a link and its target's rights too. A link that leads nowhere was replaced and is now an error, which both say.

**Not done or not checked:** nothing was seen in a real window. A link on Windows was not tried. The second repair's tests ran on hosted machines only: the local run was stopped for want of memory. By reading: the owner of a file is not kept if it is another user. No recorded picture changed.
## Changelog
- L-DK-F3a-1, Fixed: What is written into the window's `settings.json` by hand while Kojast runs is kept, and so is a field it does not know; a settings file that is a link stays one; and settings that could not be written are tried again (#193).
## Decisions
| K-DK-F3a-1 | 2027-01-01, by the run; rule: simpler | A write reads the settings file again and changes only the fields that the window changed | It keeps a change by hand and an unknown field by one rule | Noticing by the file's time that it has changed: a second state to hold | `settings::write` |
| K-DK-F3a-2 | 2027-01-01, by the run; rule: honest | A link that leads nowhere is not written over, and a line says so | What it leads to may be away for a while | Making the file it names | `write_whole` in `platform/folders.rs` |
## Findings
| X-DK-F3a-1 | DK-F3a | Left in the file: of two unknown fields with one name the last stays, and fields are sorted by name; a change saved between the read and the rename is lost; where one field was changed in both places the window wins, which only the README says | left: an issue at the landing |
| X-DK-F3a-2 | DK-F3a | Left at the end: a crash leaves the new file beside the target; the one try at the end fails without a word; SIGTERM writes nothing | left: the same issue |
| X-DK-F3a-3 | DK-F3a | Left around it: no test for `engines.json` and the sign-in file as links; a link to a stalled network place would hold the window; no test for the fsync | left: the same issue |
## Bugs for GitHub
none
