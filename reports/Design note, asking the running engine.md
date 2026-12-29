# Design note: asking the running engine

For W16, gate G4. 2026-12-29. A proposal: nothing here is built. Marks: [measured], [documented] by the platform, [code] read in source, [estimate].

**In short.** You start the engine. `kojast search` finds it through a pipe (Windows) or socket (Linux) that belongs to you alone, asks one question, prints the answer and leaves. A client can waste its own connection for a few seconds, and nothing else.

## 1. Who starts the engine

`kojast watch --root DIR --serve`. `kojast search` never starts one: a search that quietly begins a 5 to 50 s scan and leaves a 160 to 725 MB program behind is a surprise. With `--serve` the engine runs until it is stopped (Ctrl+C or kill), not until its input ends, since a program in the background often has no input. Without `--serve`, `watch` stays as it is.

`kojast search QUERY [--root DIR]`:

| Situation | What happens | Exit code |
|---|---|---|
| No `--root`, one engine of yours runs | It is asked | 0 |
| No `--root`, several run | Their roots are listed: "say which with --root" | 2 |
| None runs | "no engine is running; start one with …, or use --saved" | 3, new |
| `--root` names a folder none serves | The same, with the roots that are served | 3 |
| The engine is still scanning | It is asked; the answer says `partial`, `scanning` | 0 |
| All connections taken, no answer in 30 s, other version, broken connection | It says which | 1 |

A script can act on 3 alone: "start one". The saved file is read only with `--saved`, or with `--index-file FILE`, which names one. So the plain `kojast search QUERY` of today changes its meaning; `xtask` and the bench scripts already pass `--index-file`.
*Rejected:* falling back to the saved file, because an old answer would look like a current one.

## 2. The channel

**The name** has a part for the user and a part for the root. The root is first resolved by the system (`folder_on_disk`), so another case on Windows, a relative path, a link or a closing slash give the same name. Then its raw bytes are hashed (FNV-1a, 64 bits, a few lines of our own, because the standard library does not promise the same hash in the next release). Two roots are two names and two engines. The engine's first line says its root, and the client compares it, so a hash collision cannot give a wrong answer.

| | Windows: named pipe | Linux: Unix socket |
|---|---|---|
| Name | `\\.\pipe\kojast-<user's SID>-<hash>` | `$XDG_RUNTIME_DIR/kojast/<hash>.sock`; if the variable is unset, `/run/user/<uid>` |
| Who can open it | An access list with one entry, this user, inheriting nothing; the owner is set to the user too, since for an elevated program it could be the administrators' group. The default list would let everyone read [documented] | Folder 0700, socket 0600. The folder must be a real folder, ours, and closed to others, else the engine refuses to start |
| From another machine | `PIPE_REJECT_REMOTE_CLIENTS` | Not possible |
| Check of the other side | The client reads the pipe's owner before it sends anything, and does not let the server act in its name (`SECURITY_IDENTIFICATION`). Any user can create a pipe under our name first | Both sides compare the other's user (`SO_PEERCRED`) with their own |
| Finding engines without `--root` | Listing `\\.\pipe\` | Listing the folder |

**No runtime folder on Linux** (some containers, `cron`): the engine refuses and names the variable to set. The XDG specification suggests a replacement folder with a warning; I advise against it, because `/tmp` is shared with other users, and an engine and a client could choose differently and miss each other.

**Tested without a second account.** On Windows, .NET reads the access list back from outside our code; and a pipe made by the same function for *another* user's SID must refuse us. Both were tried by hand on this machine and work [measured]. On Linux: the modes, refusal of an open or linked folder, and the comparison of users as a function.
**Not tested:** see section 10.

*Rejected:* a TCP port on this machine, which every local user can open; Unix sockets on Windows, which stable Rust's standard library does not offer.

## 3. Two engines

The name is claimed before the scan, so the second engine stops at once with exit code 1: `an engine already serves "DIR" for this user`.

- **Windows:** the first pipe is created with `FILE_FLAG_FIRST_PIPE_INSTANCE`; a second creation fails [documented]. The name goes when the process ends, however it ends. If the existing pipe is not ours, the message says that instead.
- **Linux:** the engine locks `<hash>.lock` (`flock`) for its whole life. The kernel frees the lock if it crashes. Whoever holds it knows that any socket file there is stale, and may remove and replace it: no moment is left for a race. The lock file is never deleted, because deleting it would open one. To a client, a stale socket is "connection refused", so "no engine".

*Rejected:* trying to connect and removing the file if nobody answers: two engines starting together could each remove the other's.

## 4. Clients that misbehave

**One connection carries one question.** The engine sends its first line, the client sends one line, gets one line, and closes. So an idle client holds nothing, and a program that searches while you type connects once per key.

| Thread | Does | Can be held up by a client |
|---|---|---|
| Owner of the index | Finds the answer and turns it into bytes in memory, then hands them over | No: it never reads from or writes to a client |
| 8 connection threads | Each serves one client at a time: read the line, pass it on, wait, write | Yes, until a deadline |
| Standard input's thread | The same work for the parent process, without deadlines and bounds | Yes, only itself |

| Client | Result |
|---|---|
| Sends nothing, or half a line | Cut off after 5 s for the whole line, however slowly it drips |
| Sends 100 MB | Told that the line is too long after 64 kB; the rest is read and dropped until the same deadline |
| Sends what is not UTF-8 | Gets an error line; the engine goes on, now also on standard input |
| Never reads its answer | Cut off after 10 s |
| Asks for too much | An answer over 32 MB (about 200,000 rows) becomes an error that says to lower the limit; it is never cut silently. Worst case: 8 answers, 256 MB |
| Is the ninth | Waits for a free thread; `kojast search` gives up after 30 s |

So eight silent clients can delay a ninth by about 5 s, eight that do not read by about 10 s. They cannot delay the index. All of them are your own programs, so this guards against mistakes, not attacks. The owner still spends time on each question, about 60 ms at 640,000 entries, more for a very large answer.

After writing, the engine waits, within the deadline, for the client to close: on Windows, disconnecting throws away what was not read yet [documented].

*Rejected:* a thread per client without deadlines (less `unsafe`, but stuck clients pile up for good); an async runtime; copying the index for each question.

## 5. A question behind a burst of events

**Recommended: answer at once from what the index holds, marked `behind`.** Today the question waits its turn, 3 s after 20,000 new files. Questions get a queue of their own, and the owner takes in turn one question and one message (a batch of events or a folder listing). The wait is then one batch, 0.1 to 0.2 s [estimate], plus the questions before it. Taking turns also means that clients that never stop asking slow the index but cannot stop it.

The price: right after a burst, a new file may be missing, and only `behind` says so. It is the same honesty as during the scan, and asking again is cheap.
*Rejected:* waiting, because a right answer after an unknown time looks like a hang. A request field `wait` can be added if agents turn out to need it.

## 6. Bounded lists

`refused`, `failed` and `unwatched` change in every answer, `status` included, to one form that always has the full count and at most 10 paths:

`"refused": {"count": 105, "first": [{"path": …, "error": …}, …]}`

- **Before:** lists in a search; in `status`, numbers for `refused` and `failed` and a list for `unwatched`. `unwatched` stays `null` for a saved index. No other field changes.
- **The full lists:** `"problems": N` in the request or `--problems N`, 0 for all, like `limit`. The 21.5 MB case fits under the 32 MB. The text output of `search` is bounded too and says how many more there are; that of `kojast index` stays whole.
- **Why an object and not a list beside a count:** a reader that counts the list would be quietly wrong. In the same commit: `xtask/src/index_dump.rs` reads the new form, fails if a list is shorter than its count, and it and `watcher.rs` ask with `problems` 0; `bench/common.py`, `kojast_engine.py`, `kojast_vs_everything.py` and `kojast_whole_drive.py` read `count`.

## 7. The protocol line

Requests stay as they are, plain or JSON, on both ways in. JSON gains `sort` and `problems`. The version is in the engine's first line: `{"watching": ROOT, "protocol": 1}`. The client reads it before it sends. If the number is not its own, it sends nothing, names both versions and says to restart the engine. The engine does not check the client; it already refuses unknown fields, so a newer client gets an error and never a wrong answer. The number goes up with any change to either line. There is no negotiation: both ends are the same program.

## 8. `unsafe`

One new file, `crates/kojast/src/serve/windows_calls.rs`, about 16 blocks [estimate], each with its `SAFETY` comment: this user's SID, the access list, creating, connecting and disconnecting a pipe, reading and writing with a deadline (start, wait, cancel), the owner of a pipe. The client opens the pipe with the standard library. Linux needs none; `rustix` gets two more features. No new dependency.
*A crate instead?* `interprocess` has the access list and the first-instance flag, but answers "named pipes do not support I/O timeouts" [code, 2.4.2], and section 4 rests on those. Recommendation: `windows-sys`, as now.

## 9. Left out on purpose

Starting by itself, a service, a stop command, several roots in one engine, asking for a folder below a served root, any login beyond the system's own, remote access, subscriptions.

## 10. Tests

Deadlines and bounds are parameters. Tests that need a stuck client set the deadline to an hour, so a fault hangs and fails instead of passing late; tests of the deadline itself set it very short and wait for the result.

| Test | What it forces | System |
|---|---|---|
| `another_process_gets_the_answer_that_standard_input_gives` | A quiet index, the same questions both ways, equal but for the age | both |
| `a_client_that_does_not_read_holds_up_nobody` | An answer larger than the system's buffers, of which one byte is read; then a new file is found by a second client | both |
| `a_silent_client_and_half_a_line_hold_up_nobody` | Both stay connected while a third is answered | both |
| `a_client_past_its_deadline_gives_up_its_place` | One place, held by a silent client; the next is answered | both |
| `a_line_too_long_or_not_text_is_an_error_and_the_engine_goes_on` | 64 kB and one byte; bad UTF-8; also on standard input | both |
| `an_answer_too_large_is_an_error_and_not_cut` | A low bound | both |
| `a_second_engine_for_the_same_root_is_refused` | The first runs; the second spells the root differently | both |
| `an_engine_that_was_killed_leaves_nothing_in_the_way` | Kill, then start again | both |
| `questions_and_events_take_turns` | Both queues filled before the first is taken; the answer says `behind` | both |
| `search_says_when_no_engine_serves_the_root` | Every row of the table in section 1 | both |
| `another_version_is_refused_before_anything_is_sent` | A stand-in engine that says 2 | both |
| `the_lists_of_problems_are_bounded_and_counted` | 11 problems; then `problems` 0 | both |
| `the_pipe_names_one_user_and_a_pipe_for_another_refuses_us` | Section 2 | Windows |
| `a_folder_that_others_can_enter_is_not_used` | Modes, a link in its place, no folder at all | Linux |

Fact tests, in the style of `windows_facts.rs`: a second first instance is refused; the name is free after a kill; an unread answer is lost on disconnecting; a cancelled read or write has ended; `\\.\pipe\` can be listed. On Linux: a lock goes with its process; a stale socket refuses.

**Relied on, not tested:**

- A real second user is refused, on both systems, and a pipe made by one is recognised as not ours.
- Remote clients are refused.
- An administrator or root can get at anything; no access list changes that.
- An elevated engine may be unreachable from an ordinary window: Windows ranks the two differently, whatever the access list says.
- `/run/user/<uid>` is removed at the last logout. An engine that outlives it can no longer be found, and a second one could start. The same if two shells set `XDG_RUNTIME_DIR` differently, or one folder is mounted in two places.

## To decide

1. Exit code 3, and plain `search` no longer reading the saved file (section 1).
2. No runtime folder on Linux: refuse, or fall back to `/tmp` (section 2).
3. Answer at once with `behind`, or wait (section 5).
4. The numbers: 8 clients, 5 s, 10 s, 32 MB, 10 paths. Each is one constant.
