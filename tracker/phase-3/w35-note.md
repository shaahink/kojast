# W35, design note: the live rules, points 1 and 2

Written before any code, from reading only; nothing here has been run.

## The rules, as the comment of `live.rs` would have them

Added to rule 4:

> A refusal also loses to a later event about a folder above it, because access to that one decides too. **An error that is neither "gone" nor a refusal is no listing:** it says nothing about any name. What is known stays, and the folder is asked for again, at a new point, three times at the most. After that it counts as not watched, until an event asks for it anew.

New:

> 6. **A folder that is still the same is listed again by itself.** Its watch and all below it stay. A listed child that is known as a folder is not read again: had it become another one, its name would have an event of its own (rules 1 and 2). What could not be read or watched below it is asked for again, because the reason may have been this folder.

It is a rule of its own because rule 5 says the opposite for a name that may be *another* folder. The proofs hold: the folder was watched before this listing too (rule 3), and the listing has a new point and an empty list of touched names (rule 4). A reading in depth stays deep: rule 5 has closed the children, and a listed child that is not open is read again.

## Point 1: the same folder

New event kind `Change::Touched`. The feed decides it just before the event is applied.

- **Linux** (`ATTRIB` on a folder, also on the root): the path is watched again. The same number means the same inode. This replaces the plan's stored device and inode, and costs no memory. Another number, an error, or no watch before: `Unsure`, as today. `MOVE_SELF` stays `Unsure`.
- **Windows** (a short name that cannot be resolved): the record is about a name *in* the folder and says nothing about the folder. If that folder is replaced, that has its own record. So no file id is asked for or kept; this differs from the plan. `Touched` only if the name is not found, or if a deleted name now belongs to something else. Any other error stays `Unsure`.

**The listing** goes through `reconcile` as now. New child: added, and read if it is a folder. Gone: removed with all below. Changed kind: emptied. Known open folder: only its entry is updated.

**Races.** Names touched after the question win (rule 4). If the folder is replaced after the check, its parent's event comes later and rule 5 voids the listing. If a listing is awaited already, a flag asks for one more after it, so a loop of touches has one listing on its way, not one per event.

**Where the deep reading was needed.** I found two cases:
1. Linux: `chmod 000 d; chmod 755 d` while `d/e/f` is being listed. `f` is refused because of `d`, and only `d` has events. Hence the last sentence of rule 6. In `Live`: the topmost `refused` and `unwatched` folders below are read again, the folder of each `failed` name is listed again, and an awaited listing below is marked, so that a refusal does not stand.
2. Windows: `ALONGF~1\x` changed, and `ALONGF~1` exists but cannot be opened to ask. Listing the parent would miss `x`. Hence `Unsure` for every error but "not found".

A folder renamed through its short name: the parent's listing no longer has it, and the new name is `Appeared`, which is read in depth.

## Point 2: errors that pass

| Error | Listing | Effect |
|---|---|---|
| `NotFound`, `NotADirectory` | `Gone` | as now |
| `PermissionDenied` | `Refused` | as now |
| any other | `Failed(why)`, new | nothing removed |

- **Asking again:** the count is in `Open`; `read_again` and a new touch set it to 0. The lister pauses 10, 40 and 160 ms before the three further attempts; the owner never waits. Meanwhile the folder is pending, so the answer is `behind` and `partial`.
- **After the last:** the folder goes into `unwatched` with "could not be listed, asked 4 times: WHY". State `degraded`, status `partial`, no new field. Not `denied`, which would be untrue. Not `failed`, because after a reading in depth the children are no longer watched, so `live` would be untrue.
- **Asked anew by:** any event about the folder, a touch above it, or a loss.
- **Oracle:** `compare` uses the saved walk, which does not change. `churn` makes only refusals, so its expectations stay; an error that does not pass would end it as "never quiet". `docs/matches.md`, decision 7, gains: "Could not be listed means refused by access. After any other error the index keeps what it knew, and is not live."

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
| `watch`: `a_touch_on_the_root_lists_one_folder` | lists all | both |
| `lister`: `only_a_refusal_by_access_is_a_refusal` | all are `Refused` | both |
| `lister`: `a_folder_with_too_long_a_path_is_not_refused` | `Refused` | Linux |
| `live`: `an_error_that_passes_keeps_what_is_below` | the tree is removed | both |
| `live`: `an_error_that_stays_is_asked_four_times_and_named` | asked once, `denied` | both |
| `live`: `an_event_asks_anew_for_a_folder_given_up` | nothing below is left | both |

**Faults,** each with its test in the gate: `touched-folder-is-not-listed` (first test), `refusal-below-stands` (fourth), `passing-error-is-a-refusal` (`an_error_that_passes_keeps_what_is_below`). `churn` touches no folder today, so 100 seeds would not meet rule 6: it gets an operation that touches one (on Windows, makes and deletes `x~1` in it).

## For W23

A new listing is `set_children` and needs no more; `Live` itself knows which listed folders are not open. After a passing error no method is called. Marks, counts and points stay in `Live`.

## Not done, and what could go wrong

- Not done: asking on a timer; `Look::Unreadable`, which still removes what is below a folder whose *details* cannot be read, whatever the error (said as `failed`, so not silent). It goes to the findings.
- On Windows a `touch` of a folder is `Edited` and has never read anything again. So the figure for a touch on the root is one for Linux; the Windows one is `x~1` made and deleted in the root.
- A folder that can never be listed for another reason (a path too long, a cloud folder without its provider) makes the whole index `degraded` where it was `live` with `denied`. Both are `partial`.
- Many failing folders hold the listers up to 210 ms each, and the index is `behind` meanwhile.
- A short name set by hand can break the argument for Windows (point 5).
- Size: about 300 lines with the operation for `churn`; 250 were expected.
