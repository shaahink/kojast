# What the systems do

One line per fact about Linux, Windows and their tools, with the test that shows it. **A new fact comes with a fact test**, and the code cites that test by name. What has no test is marked "not tested" with the reason.

- **Measured** on 2026-12-29, by tests that ask the real system: Windows 11 build 10.0.26300.10253, NTFS, an ordinary user; Linux in the Docker image `ifs-bench:tools`, ext4, kernel 6.6.87.2 (WSL2), an ordinary user. A line that needs another system says so.
- **Files:** `disk_facts.rs`, `inotify_facts.rs`, `windows_facts.rs`, `serve_facts.rs` and `map_facts.rs` are in `crates/kojast/tests/`, `listing_facts.rs` is in `xtask/tests/`. How to run them: `docs/verification.md`, section 2.
- A test that looks for a counterexample shows only that none was found.

## Linux and inotify

All tests in `inotify_facts.rs`, those about memory maps in `map_facts.rs`, those about mounted file systems in `mount_facts.rs`. Of the last, those that need root are ignored and run in the hosted run `mounts` alone.

- Events of all folders come in the order of the changes: 8,000 events over 20 folders, made by one program. `events_arrive_in_order_across_folders`
- Changes by eight threads at once come in the order of each thread, none is missing, and all come before a later one. `changes_by_several_threads_at_once_come_in_order_before_a_later_one`
- An event arrives when the change is already on the disk. `what_an_event_says_is_already_so_on_the_disk`
- An overflow is one event with watch number -1 after the last event kept; what follows is lost until the queue is read, and then the feed goes on. The queue held 16,384 (`/proc/sys/fs/inotify/max_queued_events`). `an_overflow_is_one_event_after_the_last_one_kept_and_the_feed_recovers`
- A watch covers one folder and not what is below it. `a_watch_covers_one_folder_and_not_what_is_below_it`
- A watch belongs to the folder and not to its path: it follows a rename, and watching the folder again under its new path gives the same number. `a_watch_follows_its_folder_and_a_second_watch_has_the_same_number`
- Watching a folder that is watched already keeps the events that wait. `a_second_watch_of_a_folder_keeps_the_events_that_wait`
- A watch that is removed says so last, the next one gets a higher number, and changes in between are not reported. So removing a watch and adding it again loses events for a program that no longer knows the old number. `a_removed_watch_says_so_last_and_its_number_is_not_used_again`
- A deleted folder loses its watch; that it was deleted, its parent says. `a_deleted_folder_loses_its_watch`
- A watched folder that is moved says so itself. `a_moved_folder_says_so_itself`
- A folder says nothing when a folder above it is moved, and its watch goes on. So a program has to ask whether the path still leads to it. `a_folder_whose_parent_was_moved_says_nothing`
- A rename is a pair of events with one cookie. `a_rename_is_a_pair_with_one_cookie`
- A rename onto an existing file reports no delete for the file that was replaced. `a_rename_onto_a_file_reports_no_delete`
- A change of access to a folder is reported twice: by its parent with the name, and by its own watch without one. `a_change_of_access_is_reported_by_the_parent_and_by_the_folder`
- A folder that may not be read cannot be watched, and neither can a link when it is not followed. `a_folder_that_cannot_be_read_or_is_a_link_cannot_be_watched`
- Setting only the modified time is `MODIFY`, together with the access time it is `ATTRIB`, and a new length is a `MODIFY` at once, while the file is still open. Each comes under the name that was used, also with hard links. `every_kind_of_edit_is_reported_under_the_name_used`
- A write through a shared memory map is not reported, though the time of change on the disk moves with it. The map keeps the file open after its descriptor is closed: `CLOSE_WRITE` comes when the map is gone, and the time is final then (ext4). `a_change_through_a_map_is_reported_when_the_map_is_gone`
- On overlayfs `CLOSE_WRITE` comes when the descriptor is closed, and nothing is said of a write through the map after that, nor when the map goes. `a_change_through_a_map_on_overlayfs_is_not_reported`
- More about maps, not tested, each seen once by a script on 2026-12-30: `msync` is not reported and moves no time; a second write to a page that is not yet on the disk moves no time either; the end of a program that did not unmap counts as unmapping; with two programs or two halves of a map, the last one counts; tmpfs reports as ext4 does (`tracker/phase-3/x61.md`).
- A program that is started has, for a moment, a copy of every descriptor of the one that starts it, so a file closed at that moment reports its `CLOSE_WRITE` late. Not tested: it is a matter of chance, 6 of 300 runs with two such tests side by side and none of 300 one after the other.
- Equal events in a row are joined only while they are unread: two writes are one `MODIFY`, a write after a read is a new one. `equal_events_in_a_row_are_joined_until_they_are_read`
- A device reports each write to a watch of it as a file does: that of `/dev/null` hears every program that writes there. `each_write_to_a_device_is_reported_to_a_watch_of_it`
- A read gives whole events or none; a buffer that is too small is an error. `a_read_gives_whole_events_or_none`
- Looking at files and folders is not reported. `looking_at_files_and_folders_is_not_reported`
- Names that are not Unicode, have a line break or are 255 bytes long are reported unchanged. `odd_names_are_reported_unchanged`
- The creation and the closing of one file can come in two reads, so whoever sees a marker file created may not have its `CLOSE_WRITE` yet. Not tested: seen in a log of `kojast watch`, 3 of 38 rounds, and it cannot be forced.
- A folder over the limit of watches is refused with "No space left on device" (error 28), as root too. `a_folder_over_the_limit_of_watches_is_refused_with_no_space`, in the hosted run `mounts` only
- A program that starts gets a folder in `/proc`, and neither that nor its end is reported to a watch of `/proc`. `a_program_that_starts_brings_no_event_about_its_folder_in_proc`
- inotify(7) says that `/dev/pts` cannot be watched either. It can: a new terminal is reported. `a_new_terminal_is_reported_in_dev_pts`
- `statfs` tells the kind of the file system a folder lies on, by a number that is the same for all in it. `a_folder_says_on_what_kind_of_file_system_it_lies`
- What is mounted or unmounted brings no event to a watch of the folder it is mounted on, nor to one of the folder above. `/proc/self/mountinfo`, held open, is marked "with priority" for `poll` once after each such change. A watch on a mounted file system ends with that (`IN_UNMOUNT`, `IN_IGNORED`). `a_mount_brings_no_event_and_the_table_of_mounts_wakes_who_waits`, in the hosted run `mounts` only. A rename of a folder above a mount, or of the mount point itself in another mount namespace, changes the table without that mark: for a folder read in `fs/namespace.c` and `fs/namei.c` of the system, not tested

## Windows and `ReadDirectoryChangesW`

All tests in `windows_facts.rs`. One handle on the root, everything below included, reads of 64 KB.

- Opening the folder captures nothing; the first read does. A folder made between the two is never reported. `capture_begins_with_the_first_read_and_not_with_opening`
- From the first read on, changes between two reads are kept, in order across folders. `changes_between_two_reads_are_kept_in_order_across_folders`
- A plain read cannot say when it has been issued; an overlapped one can. Not tested: it follows from how the call is made.
- Changes by several threads at once come in the order of each thread and before a later one. `changes_by_several_threads_at_once_come_in_order_before_a_later_one`
- An event arrives when the change is already on the disk. `what_an_event_says_is_already_so_on_the_disk`
- An overflow is a successful read of zero bytes, with no error code, and the feed goes on after it. Code that only loops over the bytes drops it silently. `an_overflow_is_a_read_without_bytes_and_the_feed_recovers`
- What is kept between reads has the size of the first read's buffer; a larger later one does not help. `what_is_kept_between_reads_has_the_size_of_the_first_read`
- A change whose name does not fit the waiting read is an overflow too. `a_change_that_does_not_fit_the_waiting_read_is_an_overflow`
- A read gives whole records, and the last ends with its name. `a_read_gives_whole_records_and_the_last_ends_with_its_name`
- A name comes as the program that made the change spelled it, if that was the short 8.3 form, for every folder on the way too, and in capitals whatever case it used: `ALONGF~1\ALONGF~1.TEX`. `a_change_through_a_short_name_is_reported_under_the_short_name`
- A file that is made under the short name of one that went (deleted, or renamed away) some seconds before gets the long name of that one. What is done by the handle that made it is reported with every folder above it in capitals, `A LONG FOLDER\IN\ALONGN~1`; what other handles do is reported as always, and so are the new name and the loss of the short name by that handle (`a_file_made_anew_that_its_own_handle_deletes_is_reported_in_capitals_alone`). Not so for a folder that is made anew, a file whose own name is short, or a file that is renamed to the short name. `a_file_made_anew_under_its_short_name_is_reported_with_its_folders_in_capitals`
- A folder can be set to heed case without admin rights (`fsutil file setCaseSensitiveInfo`), so that `d` and `D` in it are two. The record of a file made anew under its short name then does not say which of them it is in, and Kojast can lose the file or take it for one in the other (issue 158). `a_folder_that_heeds_case_is_reported_in_capitals_too`
- Another case is put right by the system. After a rename from `Folder` to `folder` the old name still finds it. `names_have_the_case_that_is_on_the_disk`
- `GetFinalPathNameByHandleW` gives the exact name, also of a link itself and of the one hard link that was opened. `the_path_of_an_open_file_is_spelled_as_on_the_disk`
- A short name made by the system has at most eight units with `~` and a number at the end, and an extension of at most three (310 names). `a_short_name_made_by_the_system_has_a_tilde_and_a_number`
- A short name can be set by hand without admin rights (`fsutil file setshortname`, medium integrity, a file of one's own), and need not have a `~`. Setting it is reported as a rename from the old short name to the new one, in capitals however it was given, and as a new name alone if there was no old one; stripping it as a removal. Changes made through it come under it. `a_short_name_set_by_hand_can_be_any_and_is_reported_when_it_is_set`
- A file that takes the place of a deleted one gets its short name too, also one set by hand, and nothing says so. After a short name was taken away, a file that was opened through it is reported under its long name. `a_short_name_passes_to_the_next_file_and_leaves_an_open_one`
- From the moment a short name is taken away until whoever does it closes the file, a listing of the folder has an old size and time of that file, 0 for one that was made empty and then written; the file itself, when it is asked, has the right ones. Nothing is reported when the listing is right again. Another program that has the file open makes no difference [measured]. `a_folder_is_wrong_about_a_file_while_its_short_name_is_taken_away`
- A file has one id under all its names, also after a rename, and one that is made in its place has another [measured]. `a_file_has_one_id_under_all_its_names_and_the_next_file_another`
- A name deleted while its file is open is "not found" at once when asked for (deleted by Rust's standard library). `a_deleted_name_that_is_still_open_is_not_found`
- Names that end in a dot or a space, have 255 units or hold half a surrogate pair are reported unchanged. `odd_names_are_reported_unchanged`
- A rename within a folder is an old and a new name, one pair for a whole tree. `a_rename_in_a_folder_is_an_old_and_a_new_name`
- A read that waits for a rename gets both names at once. `a_read_that_waits_for_a_rename_gets_both_names`
- After the pair of a renamed folder, Windows Server 2025 (build 10.0.26100, hosted runner) also reports the new name as "modified": 3 of 3 runs, https://github.com/shaahink/kojast/actions/runs/52436928363 and https://github.com/shaahink/kojast/actions/runs/52438645664. Windows 11 did not in 190 of 190 runs. The test accepts both; the cause is not known. `a_rename_in_a_folder_is_an_old_and_a_new_name`
- A move to another folder is a removal and an addition, one each for a whole tree. `a_move_to_another_folder_is_removed_and_added`
- Nothing is said when the root itself is moved; the feed goes on, and an open handle knows the new path. `a_root_that_moves_is_not_reported_but_its_handle_knows_the_new_path`
- A deleted root ends the read with "Access is denied". `a_root_that_is_deleted_ends_the_read_with_an_error`
- A change of access to a folder is only "modified", like any other change to it; for the root nothing is said. `a_change_of_access_is_a_modified_folder_but_not_for_the_root`
- Names below a folder that the user cannot list are reported. `names_below_a_folder_that_cannot_be_listed_are_reported`
- A new junction is "added" and then "modified"; in between it is an empty folder. `a_new_junction_is_reported_as_added_and_then_modified`
- A write through one hard link is reported under that name only, and the listing of the other name stays old. `a_write_through_one_hard_link_is_reported_under_that_name_only`
- A file that is closed is reported after its last write. `a_closed_file_is_reported_after_its_last_write`
- Closing a file is not always reported, but then nothing changed since the last event about it: in 18 orders of writing, setting time or length, asking and closing, the size and time seen by path at the last event were final. `a_look_at_the_last_event_of_a_file_sees_its_final_size_and_time`
- A plain write to an open file can stay unreported until the file is closed. `a_write_to_an_open_file_can_go_unreported_until_it_is_closed`
- A listing that is old about an open file is always followed by an event about it (258 orders of up to three steps). So a scan need not open every file. `a_listing_that_is_old_about_a_file_is_followed_by_an_event`
- The same for a file written through a mapping into memory. Not tested: never tried.
- A listing taken after the last event of a name has its final size (300 files made while the feed was read). `a_listing_after_the_last_event_of_a_name_is_final`
- A first look at something new can be reported once, as a change to it; more looks are not. `looking_again_at_what_has_not_changed_is_not_reported`
- A folder cannot be renamed while anything below it is open, even if opened with no access rights and all sharing. `a_folder_cannot_be_renamed_while_something_below_it_is_open`
- So an indexer that opens files makes other programs' renames fail now and then: 32 refusals in 13 of 50 churn runs of 200 changes, each gone when tried again. Not tested: it is a matter of chance; after W14 opened fewer files there were none in 60 runs (`tracker/week-2.md`).
- A file that another program opened for itself alone can still be asked for its name and size. `a_file_that_is_open_for_one_program_alone_can_be_asked_about`
- A file that denies everything cannot be asked, but its folder's listing names it. `a_file_that_cannot_be_opened_even_to_ask_is_named_by_its_folder`
- Most of what arrives says only that something was modified: 1,503 of 1,756 records in the recorded session `tests/golden/windows/feed.bin`, 1,229 of them two levels below the root. Not tested: a count from one session. The first look at new folders may be the cause [inference].
- When listing a folder is denied with `icacls`, each child directly in it is reported as modified too. Not tested by itself: the test of a change of access empties the root to avoid it.
- The unprivileged call for the change journal works without admin but gives file and parent ids and no names. Not tested: an undocumented call the product does not use; measured once on 2026-12-28, 204,600 records.

## Files and folders in general

All tests in `disk_facts.rs`, on both systems unless the line names one.

- A link to a folder is described itself and not followed, also where it leads to nothing or back up. Its size is 0 on Windows and the length of its target on Linux. `a_link_to_a_folder_is_described_itself_and_not_followed`
- Linux: a socket or a named pipe is no file, no folder and no link. `a_socket_or_pipe_is_no_file_no_folder_and_no_link`
- A path that leads nowhere is "not found"; a path below what is now a file is "not a directory" on Linux and "not found" on Windows. `a_path_that_leads_nowhere_is_not_found_or_not_a_folder`
- A folder that may not be listed says "permission denied" and never looks empty; it can still be looked at itself. `a_folder_that_may_not_be_listed_says_permission_denied`
- Names that did not change are in every listing taken while two threads create, rename and delete others in the same folder of 3,000: no counterexample in 200 listings a run. `a_listing_during_changes_has_every_name_that_did_not_change`
- A folder gets a new time when a child comes or goes, but not when one is edited. `a_folder_has_a_new_time_when_a_child_comes_or_goes_but_not_when_one_is_edited`
- A listing has the final size and time of a file that is closed. `a_listing_has_the_final_size_and_time_of_a_closed_file`
- Windows: the size of an open file in its folder's listing is old until somebody asks for the file by its path. `the_listing_of_an_open_file_is_old_until_the_file_is_asked`
- Linux: a rename over an existing file is seen as one step by a program that reads it all the time. `a_file_is_replaced_by_a_rename_in_one_step`
- Windows: it is not one step. The reader never meets half a file, but now and then the name leads nowhere or is refused while the rename is under way, in calls that took up to 341 ms under load, and the rename itself can be refused (`tracker/phase-3/x10.md`) [measured]. `a_file_replaced_by_a_rename_is_found_whole_or_for_a_moment_not_at_all`
- Windows: a file that is open without the right to delete being shared cannot be replaced; the old file and the new one both stay. `a_file_that_could_not_be_replaced_is_still_there_and_so_is_the_new_one`
- That this also holds when the machine stops in between. Not tested: it would need a machine that is cut off.
- The disk keeps times before 1970 and parts of a second. `the_disk_keeps_times_before_1970_and_parts_of_a_second`
- A name need not be Unicode, and is listed unchanged; names that only look the same stay different. `a_name_need_not_be_unicode_and_is_listed_unchanged`
- Linux: a folder keeps its device and inode numbers when it is moved, and another one in its place has others. `a_folder_keeps_its_numbers_when_it_is_moved`
- Linux: a name is found by its exact bytes and nothing else. `a_name_is_found_by_its_exact_bytes_and_nothing_else`
- Linux: a file can be made that only its owner can read, and a rename keeps that. `a_file_can_be_made_that_only_its_owner_can_read`
- Linux: a rename between two names of one file does nothing. `a_rename_between_two_names_of_one_file_does_nothing`
- Windows: a dot at the end of a name counts only in the `\\?\` form; without it `trail.` means `trail`. So a walk opens its root in that form. `a_dot_at_the_end_of_a_name_counts_only_in_the_long_form`; the walk itself: `fixture_tree_is_returned_exactly` in `acceptance.rs`
- Windows: hidden and system files are listed like any other. `hidden_and_system_files_are_listed_like_any_other`
- Windows: a junction is deleted as a folder, and its target stays. `a_junction_is_deleted_as_a_folder_and_its_target_stays`
- Windows 11, NTFS: a deleted name can be used again at once, even while the file or folder is still open (deleted by Rust's standard library). `a_deleted_name_is_free_at_once_though_the_file_is_still_open`

## Pipes, sockets and held files

All tests in `serve_facts.rs`, as an ordinary user. **No second account was used,** so what another user meets is imitated.

- Windows: a pipe can be made for one user alone, and one whose access list names somebody else refuses its own maker (error 5). `a_pipe_names_one_user_and_refuses_everybody_else`
- Windows: a pipe cannot be given an owner we are not (error 1307), so a foreign server can only be imitated by comparing with another user. `a_pipe_names_one_user_and_refuses_everybody_else`
- Windows: a client can ask who owns the pipe it opened. `the_owner_of_a_pipe_can_be_asked_by_its_client`
- Windows: a program that was not elevated is told so. `a_program_that_was_not_elevated_is_told_so`
- Windows: a pipe can be the first of its name only once; when all its places are taken it is "busy" (231), and when it is gone "not found". `a_pipe_can_be_the_first_of_its_name_only_once`
- Windows: after a disconnect a pipe is "busy" until the server waits again, so a client has to try again. `what_a_client_has_not_read_is_lost_when_it_is_disconnected`
- Windows: what a client has not read when the server disconnects is lost, so the server waits until the client closes. `what_a_client_has_not_read_is_lost_when_it_is_disconnected`
- Windows: a read or write that was cancelled has ended, and the pipe goes on. `a_cancelled_read_or_write_has_ended_and_the_pipe_goes_on`
- Windows: a client that came and went before the server waited gives the server error 232 at its next wait; after a disconnect the pipe works on. `a_client_that_came_and_went_does_not_spoil_the_pipe`
- Windows: a server that dies in the middle of an answer looks like an ordinary end; only a missing end of line shows it. `a_server_that_dies_looks_like_the_end_of_its_answer`
- Linux: the same. Not tested: the test is built for Windows only.
- Windows: the client's end of a pipe can be opened for overlapped use too. Then a read with nothing to read and a write that the server does not take stop at their time, the pipe goes on, and a server that is gone is still an ordinary end. `the_clients_end_of_a_pipe_stops_waiting_at_its_time_too`
- Linux: a server that takes no client has a queue of as many as it asked for and one more. A client beyond that waits in `connect` without end, unless its socket never waits: then it is told at once (`EAGAIN`), and can come again when one was taken from the queue. `a_socket_that_never_waits_is_told_at_once_that_the_queue_is_full`
- Windows: a file held for writing and shared for reading can be read by others and not be held twice. Who tests whether it is held, holds it for a moment, so an engine tries more than once. `a_file_held_for_writing_can_be_read_and_not_held_again`
- Linux: `flock` is refused to a second holder and goes with its process. `a_lock_is_refused_to_a_second_holder_and_goes_with_its_process`
- Linux: a socket whose server is gone refuses, but its name stays and has to be removed. `a_socket_whose_server_is_gone_refuses_and_its_name_stays`
- Linux: a socket without its server still takes clients while a child process has a copy of it. `a_socket_without_its_server_takes_clients_while_a_child_has_a_copy`
- Linux: both ends of a socket can be asked for their user. `both_ends_of_a_socket_can_be_asked_for_their_user`
- Linux: a socket cannot be reached through a folder that may not be entered, nor without the right to write to it. `a_socket_cannot_be_reached_through_a_folder_that_may_not_be_entered`
- Linux: a client that closes with something unread gives the other end "connection reset" and not an ordinary end. Not tested by itself: seen in another test.

## Listing tools

What the checks compare Kojast with. All tests in `listing_facts.rs`; `cmd` and PowerShell 7.6.4, GNU find 4.9.0.

- `find` lists a link and does not enter it; the size of a link is the length of its target. `find_lists_a_link_and_does_not_enter_it`
- `find` calls a pipe `p` and a socket `s`. `find_calls_a_pipe_p_and_a_socket_s`
- `find` names a folder it cannot list, lists the rest, and only then exits with 1. `find_names_a_folder_it_cannot_list_and_only_then_exits_with_1`
- `find` quotes such a name without loss under `LC_ALL=C`: `'/r/\330\263 it\'s\n\377'`. `find_escapes_odd_names_in_its_messages`
- Under a UTF-8 locale its quote marks change and an apostrophe is not escaped. Not tested: one run by hand; the checks set `LC_ALL=C`.
- `find -printf %P` prints every byte of a name. `find_prints_every_byte_of_a_name_with_printf_p`
- `find -printf %T@` is not a plain decimal before 1970: it prints the second rounded down and then the part after it, `-2.5` for a second and a half before. `find_prints_the_second_rounded_down_and_then_the_part_after_it`
- `stat -c %.9Y` prints `-1.500000000` for that time. Not tested: one run by hand; the checks do not use it.
- `stat` calls ext4 by the name `ext2/ext3`. `stat_calls_ext4_by_the_name_of_ext2_and_ext3`
- `dir /s` enters links, and `dir /al` lists them all. `dir_enters_links_and_dir_al_lists_them_all`
- `dir /s` walks a loop of links until the path is too long, without a complaint. `dir_walks_a_loop_until_the_path_is_too_long`
- `dir` is silent about a folder below the root that it cannot list. `dir_is_silent_about_a_folder_it_cannot_list`
- .NET throws for a folder it cannot list. `dot_net_throws_for_a_folder_it_cannot_list`
- `dir` that finds nothing exits with 1 and complains on stderr only, the same for a tree without links (`/al`), a refused folder and a missing one; an empty folder with `/a` is exit 0. `dir_that_finds_nothing_exits_with_1_and_prints_nothing`
- `dir` prints every unit of a name only under `cmd /u`. `dir_prints_every_unit_of_a_name_only_with_u`
- `dir` and .NET list paths over 260 units when the root is in the `\\?\` form. Measured with `LongPathsEnabled=1` only. `dir_and_dot_net_list_paths_longer_than_260_units`
- `dir /s` silently skips what is inside a folder named with a dot at the end, unless the root is in the `\\?\` form. `dir_sees_into_a_folder_named_with_a_dot_only_in_the_long_form`
- .NET takes a dot at the end literally only in that form too. `dot_net_takes_a_dot_at_the_end_literally_only_in_the_long_form`
- `dir /a` and .NET list hidden and system files. `dir_and_dot_net_list_hidden_and_system_files`
- .NET tells links from folders and gives their target, also of one that leads nowhere. `dot_net_tells_links_from_folders_and_gives_their_target`
- .NET gives the size a file has now when it is asked by path, where the listing can be old. `dot_net_gives_the_size_a_file_has_now_when_asked_by_path`
- .NET's text encoders replace a 16-bit unit that stands alone. `dot_net_encoders_replace_a_unit_that_stands_alone`

## Hosted runners

GitHub's machines, on 2026-12-29 in run https://github.com/shaahink/kojast/actions/runs/52436928363: two attempts on Windows, one on Linux and macOS. Not tested: they are GitHub's to change, and are read from the log of a run.

| | Linux | Windows | macOS |
|---|---|---|---|
| Image | `ubuntu-26.04`, 20261214.36.1, kernel 7.0.0-1024-azure | `windows-2025` (with VS 2026), 20261213.340.1, build 10.0.26100 | `macos-26` (arm64), 26.7.3 |
| User | `runner`, uid 1001, not root | `runneradmin`, elevated (High Mandatory Level); the backup and restore rights are held but disabled | `runner`, uid 501, in group admin |
| Temp folder | `/tmp` and `RUNNER_TEMP`, both ext4 | `TEMP` on C:, spelled with a short name (`RUNNER~1`); `RUNNER_TEMP` on D:; both NTFS | `RUNNER_TEMP`; the data volume is APFS |
| Whole job | 37 s | 78 s and 66 s | 28 s, after 10 min in the queue |
| Test step | 12 s | 36 s | none |

- Elevation does not get in the way of the tests with a folder that may not be listed: they deny it to Everyone, which refuses an elevated administrator too while the backup right is disabled. Shown by `a_folder_that_may_not_be_listed_says_permission_denied` (`disk_facts.rs`) passing there.
- Windows Server 2025 reports one more event for a renamed folder than Windows 11: see above.
- A macOS runner is not always to be had: about 10 minutes of waiting in two of five runs, seconds in two; in the fifth, 52443563634, GitHub gave up after 15 minutes ("The job was not acquired by Runner of type hosted") and the run was red without having started. Run again, it was green.
- The Windows runner has `LongPathsEnabled=1`, as the development machine has.
