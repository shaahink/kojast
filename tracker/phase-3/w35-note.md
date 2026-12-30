# W35, design note: the live rules, points 1 and 2

Written before any code, and revised after an independent reading of it, also before any code.

## The rules, as the comment of `live.rs` would have them

Added to rule 4:

> A refusal also loses to a later `Touched` or `Unsure` of a folder above it, because access to that one decides too; not to an `Edited` one, or every edit would walk all that is open below. **An error that is neither "gone" nor a refusal is no listing:** it says nothing about any name. What is known stays, and the folder is asked for again, at a new point, three times at the most. Then it is given up: closed with all below, as after a refusal, but with its entries kept, and named.

New:

> 6. **A folder that is still the same is listed again by itself.** Its watch and all below it stay. A listed child that is known as a folder is not read again: had it become another one, its name would have an event of its own (rules 1 and 2). What could not be read or watched below it is asked for again, because the reason may have been this folder. A folder that is not open is read again by rule 5 instead: there is nothing to keep.

It is a rule of its own because rule 5 says the opposite for a name that may be *another* folder. The proofs hold: the folder was watched before this listing too (rule 3), and the listing has a new point and an empty list of touched names (rule 4). A reading in depth stays deep: rule 5 has closed the children, and a listed child that is not open is read again.

## Point 1: the same folder

New event kind `Change::Touched`. The feed decides it just before the event is applied.

- **Linux** (`ATTRIB` on a folder, also on the root): the path is watched again. The same number means the same inode. This replaces the plan's stored device and inode, and costs no memory. Another number, an error, or no watch before: `Unsure`, as today. `MOVE_SELF` stays `Unsure`.
- **Windows** (a short name that cannot be resolved): the record is about a name *in* the folder and says nothing about the folder. If that folder is replaced, that has its own record. So no file id is asked for or kept; this differs from the plan. `Touched` only if it is the *last* part of the path that is not found, or that was deleted and now belongs to something else. A part on the way (`A~1\b\c`), and any other error, stays `Unsure`: the change was below a folder that may still be there and open, under a short name it no longer has.

**The listing** goes through `reconcile` as now. New child: added, and read if it is a folder. Gone: removed with all below. Changed kind: emptied. Known open folder: only its entry is updated.

**Races.** Names touched after the question win (rule 4). If the folder is replaced after the check, its parent's event comes later and rule 5 voids the listing. If a listing is awaited already, a flag of its own (not `Open.touched`, which every event about the folder sets) asks for one more after it, so a loop of touches has one listing on its way, not one per event.

**Where the deep reading was needed.** I found two cases:
1. Linux: `chmod 000 d; chmod 755 d` while `d/e/f` is being listed. `f` is refused because of `d`, and only `d` has events. Hence the last sentence of rule 6. In `Live`: the topmost `refused` and `unwatched` folders below are read again, the folder of each `failed` name is listed again, and an awaited listing below is marked, so that a refusal does not stand.
2. Windows: `ALONGF~1\x` changed, and `ALONGF~1` exists but cannot be opened to ask. Listing the parent would miss `x`. Hence `Unsure` for every error but "not found", and for every part but the last.

A folder renamed through its short name: the parent's listing no longer has it, and the new name is `Appeared`, which is read in depth.

## Point 2: errors that pass

| Error | Listing | Effect |
|---|---|---|
| `NotFound`, `NotADirectory` | `Gone` | as now |
| `PermissionDenied` | `Refused` | as now |
| any other | `Failed(why)`, new | nothing removed |

- **Asking again:** the count is in `Open`. A touch or a new reading of the folder does not set it back; only a listing that succeeds does, or giving up. `Live` says how long to wait (50, 250, 1000 ms) and reads no clock. One thread in `lister.rs` keeps what is not due yet and passes it on in time, so neither a lister nor the owner waits. This was smaller than a wait with a limit in the owner's loop, and leaves `inbox.rs` alone. The folder is watched before the wait, so rule 3 holds. Meanwhile it is pending: `behind`, `partial`.
- **Given up:** with something known below it, the folder is `unwatched` with "could not be listed, asked 4 times: WHY", and the state is `degraded`: what is below may be stale and is not followed. With nothing known below it is `failed` with the same words, and the index can be `live`. The root is always `unwatched`, since no parent reports about it. `close` and `remove` clear `unwatched` at and below a path, so nothing names a folder that is gone.
- **Asked anew by:** an event about the folder, a touch above it, a loss, and once by the next listing of any folder that succeeds. Given up a second time without an event of its own, it stays so.
- **Details of one entry** (`Look`): a passing error on a *known folder* keeps what is below and names it in `failed`. If the folder is not open, or may be another one, it is read again. A refusal removes, as now.
- **Oracle:** `compare` uses the saved walk, which does not change. `churn` makes only refusals, so its expectations stay; an error that does not pass would end it as "never quiet". `docs/matches.md`, decision 7, gains: "Could not be listed means refused by access. After any other error the folder is named with its reason, and entries below it may be stale."

## Tests

Red today means: with the new variants present and treated as `Unsure` and `Refused` are now.

| Test | Red today because | System |
|---|---|---|
| `live`: `a_touched_folder_is_listed_again_by_itself` | `d/e` is forgotten | both |
| `live`: `a_new_listing_sends_on_only_what_changed` | the unchanged child is read again | both |
| `live`: `a_touch_while_a_listing_is_awaited_asks_once_more` | each touch asks at once | both |
| `live`: `what_was_refused_below_a_touched_folder_is_asked_again` | not red: `Unsure` does it; red by its fault | both |
| `live`: `a_touch_leaves_a_deep_reading_deep` | not red; shown by hand | both |
| `feed/linux`: `a_touched_folder_is_still_the_same` (`touch`, `chmod`, root) | `Unsure` | Linux |
| `feed/linux`: `a_folder_replaced_before_its_event_is_another` | not red; shown by hand | Linux |
| `feed/windows`: `a_short_name_that_is_gone_touches_its_folder` (`x~1`, `x~1\f`) | `Unsure` | Windows |
| `watch`: `a_touch_on_the_root_lists_one_folder` | lists all; it asserts which folders, not how often | both |
| `lister`: `only_a_refusal_by_access_is_a_refusal` | all are `Refused` | both |
| `lister`: `a_folder_with_too_long_a_path_is_not_refused` | `Refused` | Linux |
| `live`: `an_error_that_passes_keeps_what_is_below` | the tree is removed | both |
| `live`: `an_error_that_stays_is_asked_four_times_and_named` | asked once, `denied` | both |
| `live`: `an_event_asks_anew_for_a_folder_given_up` | nothing below is left | both |
| `live`: `a_folder_given_up_that_goes_is_no_longer_named` (it, or its parent) | shown on the first form of the fix | both |
| `live`: `a_listing_that_succeeds_asks_once_more_for_what_was_given_up` | never asked again | both |
| `live`: `touches_do_not_keep_a_failing_folder_from_being_named` | `denied` | both |
| `live`: `a_folder_given_up_with_nothing_below_leaves_the_index_live` | `denied` | both |
| `live`: `a_touched_folder_that_is_not_open_is_read_in_depth` | not red; shown by hand | both |
| `live`: `an_edit_asks_for_no_listing` | not red; shown by hand | both |
| `live`: `a_passing_error_on_a_known_folder_keeps_what_is_below` | the tree is removed | both |
| `lister`: `a_folder_that_waits_does_not_hold_the_others` | no such queue | both |
| `feed/windows`: a part on the way stays `Unsure` | not red; shown by hand | Windows |

**Faults,** each with its test in the gate: `touched-folder-is-not-listed` (first test), `refusal-below-stands` (fourth), `passing-error-is-a-refusal` (`an_error_that_passes_keeps_what_is_below`), and on Linux `every-folder-is-the-same` (`a_folder_replaced_before_its_event_is_another`). `churn` touches no folder today, so 100 seeds would not meet rule 6: it gets two operations: one touches a folder (on Windows, makes and deletes `x~1` in it), one takes access to a folder away and gives it back. Old seed numbers lose their meaning.

## For W23

A new listing is `set_children` and needs no more; `Live` itself knows which listed folders are not open. After a passing error no method is called. Marks, counts and points stay in `Live`.

## Not done, and what could go wrong

- Not done: asking on a timer without end.
- On Windows a `touch` of a folder is `Edited` and has never read anything again. So the figure for a touch on the root is one for Linux; the Windows one is `x~1` made and deleted in the root.
- The one new round after a success can come too early: during a scan another folder succeeds at once. Then only an event, a touch above or a loss asks again. The folder stays named.
- A root given up on Linux has no watch any more, as a refused one today. It stays named until the engine is started again.
- A folder that fails for good keeps the index `behind` for up to 2.6 s after a scan.
- An ancestor of the root renamed away and back between two questions is not seen, and a folder replaced meanwhile had no event. A deep reading repaired that by accident.
- The same for a file system mounted over a child (out of scope by `docs/matches.md`).
- A short name set by hand can break the argument for Windows (point 5).
- Size: 400 to 500 lines.
