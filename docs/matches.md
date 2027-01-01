# What "the index matches the disk" means

Status: approved by the owner on 2026-12-29; decision 11 and the memory map in decision 6 were added by the run on 2026-12-30 (K131). W3 and W4 implement this page; changing what counts as a difference means changing this page first. Marks: **[measured]** on the owner's Windows 11 machine (NTFS, no admin) or in the Docker image (ext4), output in `tracker/week-1.md` under W1. The fact tests F1 to F8 are in the last section.

## The claim

For a root that is live with no pending changes (defined below), seen as the user running Kojast:

1. The list of (path, kind) in the index equals the list on disk, except below folders that could not be listed.
2. The list of folders that could not be listed is the same on both sides.
3. Size and modified time are equal for every regular file, apart from the three exemptions below (decisions 5, 6 and 11).

**Zero differences** means zero of each: missing, extra or duplicate path, wrong kind, wrong size, wrong time, wrong unlisted folder. The compare prints all these counts and the number of exempt files. It runs once: a red result is never retried.

## Who is compared with whom

- **Driver:** the tree the test created. It knows every path, kind and size, which files it holds open, which names are hard links, and the times it set itself.
- **OS tool:** `find ROOT -mindepth 1 -printf` with NUL-ended records on Linux. On Windows `cmd /u /c dir /s /b /a` for paths, and a PowerShell script using .NET for kind, size, time and unlisted folders, because `dir` cannot give them all.
- **Index:** a dump of every entry, every unlisted folder and the status.

Driver against OS tool is checked first. If they disagree, the run fails as a test or platform surprise. Only a disagreement with the index is a product fault. Dump the index before running the OS tool: on NTFS, asking a file for its size can refresh a stale folder listing [measured].

## What must be equal

| Item | Rule | Checked against |
|---|---|---|
| Path | Relative to the root; the root itself is not an entry. Exact: bytes on Linux, 16-bit units on Windows. No case folding, no Unicode normalising. | Driver, `find`, `dir` |
| Kind | One of file, folder, link, other (pipe, socket, device). | Driver, `find` `%y`, .NET attributes and link type |
| Size, files only | Length in bytes, not space used on disk. | Driver, `find` `%s`, .NET `FileInfo` opened by path |
| Modified time, files only | Whole seconds since 1970 UTC, rounded down (Decision 1). | Driver where it set the time, `find` `%T@`, .NET `LastWriteTimeUtc` by path |

Without `/u`, `dir` turns names it cannot print into `?`; with it, even an unpaired 16-bit unit survives [measured].

**Decision 1: times are equal to the whole second, rounded down.** So that this cannot hide a missed edit, every content edit the driver makes must change the file's size or set its time to a different second. Alternative: compare at full precision, which is stricter but ties the index to storing 100 ns on NTFS and 1 ns on ext4.

**Decision 2: folder modified times are excluded.** Adding or deleting a child changes its parent's time and editing a child does not [measured], so an index would have to re-read the parent after most events. Alternative: include them, which would cost that extra read and a rule for its ordering.

**Decision 3: folder sizes, and size and time of links and of kind "other", are excluded.** They differ by system: a link's size is its target's length on ext4 and 0 on NTFS [measured]. Alternative: compare them per system, which adds rules for values nobody searches.

## Links and junctions

**Decision 4: a symbolic link or junction is one entry of kind link, and nothing below it is an entry.** This holds for broken links, loops, and links to folders outside the root. Alternative: follow them, which gives duplicate paths and needs loop detection.

`find` does not follow links by default. `dir /s` does follow them, and walks a loop until the path is too long [measured]. So the compare runs `dir /s /b /al` too and drops every `dir` line that lies below a listed link. A loop goes in its own small fixture.

## Hard links

**Decision 5: every hard-linked name is its own entry, and all must be present. After a write to the file, size and time must match only for the name last written through; the other names are exempt from both, even if the written name is later deleted.** Both systems report the write under that one name (inotify, `every_kind_of_edit_is_reported_under_the_name_used`; Windows, `a_write_through_one_hard_link_is_reported_under_that_name_only`; F2), and NTFS folder listings show the old size under the other names [measured]. The driver supplies the list of exempt names. Alternative: require all names to match, which needs file ids in the week-one index and a lookup from id to names.

## Files open for writing

**Decision 6: a file the driver holds open for writing must match on path and kind, but is exempt from size and time.** On NTFS the folder listing can lag the real size (`the_listing_of_an_open_file_is_old_until_the_file_is_asked`), and a plain write that nobody looks at can go unreported until the file is closed (`a_write_to_an_open_file_can_go_unreported_until_it_is_closed`). Setting the length or time, or anyone asking about the file, gets it reported while it is open, and then the closing can be silent. Alternative: require the current size, which Windows does not reliably offer without opening each file.

The exemption ends at close: after the next marker the file must match fully. The final compare of a churn run is made with every handle closed, so it has no open-file exemptions.

On Linux a shared memory map that can be written keeps its file open, also after the descriptor is closed: the time of change moves with the write, nothing is reported, and the closing comes when the last map is gone. Only then does this exemption end (`a_change_through_a_map_is_reported_when_the_map_is_gone` [measured], ext4).

**Decision 11: on Linux, a file on overlayfs that was changed through a shared memory map after the descriptor it was mapped from was closed is exempt from the time of change, until the next event about the file or the next listing of its folder by the index.** Path, kind and size must match. There the closing is reported with the descriptor, before the change, and nothing after it (`a_change_through_a_map_on_overlayfs_is_not_reported` [measured], kernel 6.6.87.2), so an index cannot know. The state stays `live`. The compare needs no rule for it: it refuses overlayfs (decision 10), and churn maps no file. Alternative: ask for the time of every file again and again, or look for maps in `/proc`, which shows an ordinary user only his own programs and a map only while it is there; both cost a pass over everything and still leave a gap.

## Folders that could not be listed

**Decision 7: such a folder is an entry like any other, is in the index's unlisted list, and has no entries below it in the index.** An entry below it counts as extra, even if a feed reported the name. Alternative: ignore whatever is below, which would hide names the user cannot list and leftovers from before access was lost. Could not be listed means refused by access. After any other error the folder is named with its reason, and entries below it may be stale.

A name that cannot be one name on this system, as `a:b` from a disk that Linux wrote is on Windows, is no entry, nor is anything below it. Met in a listing, it is named in `failed_entries`, so the answer is `partial`. An event about one, as `a:b` on Windows, has its folder listed again, and so it is named too. So is one with a backslash, `a\b`, unless there is a folder `a` beside it: then it cannot be told from `b` in that folder, and the answer can say `complete` until the folder that holds it is listed again (X-W45-2). The compare has no rule for such names: no fixture can hold one.

- Driver, OS tool and index must run as the same user. The Docker image runs as root, which can read everything, so tests with unreadable folders run all three under `setpriv` as an ordinary user.
- `find` names the folder on stderr and exits 1. `dir /s` skips it silently and exits 0 [measured], so on Windows the unlisted list comes from the .NET script's access errors.

## "Live with no pending changes"

All of these hold, in this order:

1. The driver has stopped and closed its handles, apart from any it lists as open.
2. The driver creates a new, empty marker file in the root, `.kojast-sync-N`, with N never reused.
3. The index has applied the marker's create event **from the feed**. Finding it in a folder listing does not count, since older events may still be queued.
4. After that, the index reports status `live` and zero pending work: no unapplied events, and no folder waiting to be listed or re-listed.

**Decision 8: "quiet" is proven by the marker plus zero pending work, never by waiting for silence.** If a feed overflows, the marker may be lost (F5); once the index is live again, the driver writes a new one. No quiet state within 30 seconds is a failure, and no compare is run. Alternative: wait until nothing has happened for a while, which is simpler but passes or fails by luck. This relies on each feed delivering events in order across folders, F1 (`events_arrive_in_order_across_folders` on Linux, `changes_between_two_reads_are_kept_in_order_across_folders` on Windows, `changes_by_several_threads_at_once_come_in_order_before_a_later_one` on both).

**Decision 9: markers are ordinary entries.** They stay on disk, and driver, OS tool and index must all list them. Alternative: hide them, which puts a test-only exception in the product.

## Where it runs

**Decision 10: Linux fixtures live on an anonymous Docker volume mounted under `/tmp`** (`docker run -v /tmp/kojast ...`), which is ext4. Plain `/tmp` in the image is overlayfs [measured]. Alternative: plain `/tmp`, which needs no option but does not test ext4.

**Out of scope for week one:** live drives that other programs are changing, network and mounted file systems inside the root, cloud placeholder files, folders that can be listed but not entered, alternate data streams, short (8.3) names, and created or accessed times.

## What a search matches

A query is split at spaces; an entry matches if its name, not its folder, contains every part, in any order, ignoring case. A part in double quotes keeps its spaces; a quote that is not closed runs to the end; a quote inside a word is an ordinary letter, and between quotes it is written twice.

## Fact tests for W5

- **F1** The marker's event arrives after every earlier change, across folders (inotify; `ReadDirectoryChangesW`).
- **F2** A write through one hard link is reported under that name only, and the NTFS listing of the other name stays old.
- **F3** After the last handle closes, the file's final size and time are readable by the time a later marker arrives.
- **F4** Adding or deleting a child changes the parent folder's time; editing a child does not.
- **F5** What each feed reports on overflow, and that a marker written after recovery arrives.
- **F6** `dir /s` enters links and junctions, and `dir /s /b /al` lists them all; `find` does not enter them.
- **F7** `dir /s` is silent about an unreadable folder; the .NET script and `find` report it.
- **F8** `cmd /u` output keeps every 16-bit unit of a name, and paths over 260 units are listed (seen with `LongPathsEnabled=1` only).
