```
task:     DK-F3a
status:   done
gated:    38273b8   red: 269658d (branch `task/dk-f3a-red`, pull request 217), hosted run 53194970034, red in the eight tests named below on Linux, in the six that are not of a link on Windows
gate:     hosted full gate, run 53195989334: windows GREEN, linux GREEN
lines:    product none; window +91 -32 (expected 120), `desktop/README.md` +1 -1; tests +194 -6; about 0:30 from the first build place to the gate's end
closes:   #193
differs:  nobody looks whether the file has changed: every write reads it again and changes only the window's own fields, which also keeps a field it does not know
```

**What was done.** `settings::write` gets the settings as they are and as the file last had them, reads the file as it is now, and puts in only the fields in which the two differ. The update takes a change for written when the shell says so (`Message::Written`), not before. The checks on the gated commit: `desktop.yml` 53195992567 (both systems, every commit) and `ci.yml` 53195992775, green.

**"Done when", each with its test in `app/tests.rs`, all red before:**

- By hand while Kojast runs: `a_change_made_by_hand_while_kojast_runs_is_still_there_after_the_next_write`, `a_file_broken_by_hand_while_kojast_runs_is_left_as_it_is_and_said`.
- An unknown field: `a_field_the_window_does_not_know_is_still_there_after_a_write`.
- A link and the rights: `a_settings_file_that_is_a_link_stays_one_and_its_target_keeps_its_rights`, `a_link_that_leads_nowhere_stays_and_is_said` (both for Unix only).
- The line, and trying again: `the_line_that_the_settings_were_not_written_goes_after_a_write_that_succeeds`, `a_change_whose_write_failed_is_tried_again_by_a_later_frame`, `a_change_whose_write_failed_is_tried_again_at_the_end`.

**`write_whole` is shared,** so the record of engines and the file for the start at sign-in change too: a link stays one, its target is written and keeps its rights. A link that leads nowhere was replaced by a plain file and is now an error: a start at sign-in is then said not to be changed, and an engine that could not be noted is named in a line, as before. Neither has a test of its own.

**How it behaves now:** a field changed by hand and in the window has the window's value. What is written by hand takes effect at the next start. After a failed write a frame drawn a second later or more tries again; the window does not wake for it. The fields stand in the file in the order of their names, no more in that of the struct.

**Not done or not checked:** nothing was seen in a real window. The two tests of a link ran on Linux only; a link on Windows was not tried. By reading only: a change by hand in the moment between the reading and the rename is lost; the owner of a file is not kept if it is another user; the file is replaced though its rights forbid writing, as before. No recorded picture changed.

## Changelog
- L-DK-F3a-1, Fixed: What is written into the window's `settings.json` by hand while Kojast runs is kept, and so is a field it does not know; a settings file that is a link stays one; and settings that could not be written are tried again (#193).

## Decisions
| K-DK-F3a-1 | 2027-01-01, by the run; rule: simpler | A write reads the settings file again and changes only the fields that the window changed | It keeps a change by hand and an unknown field by one rule | Noticing by the file's time that it has changed: a second state to hold, and a time can stay the same | `settings::write` |
| K-DK-F3a-2 | 2027-01-01, by the run; rule: honest | A link that leads nowhere is not written over, and a line says so | What it leads to may be away for a while | Making the file it names | `write_whole` in `platform/folders.rs` |

## Findings
| X-DK-F3a-1 | DK-F3a | A field that the window does not know inside `place` or `order` is lost when the window changes that place or order, since each is written as one field (by reading) | left: nobody is told to write there |

## Bugs for GitHub
none
