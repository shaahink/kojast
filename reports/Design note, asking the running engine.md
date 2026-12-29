# Design note: asking the running engine

For W16, gate G4. 2026-12-29, revised the same day after an independent review, and once more after one of the code. A proposal: the owner has not approved it; it is built meanwhile. Marks: [measured], [documented] by the platform, [code] read in source, [estimate].

**In short.** You start the engine. `kojast search` finds it through a file in a folder of your own, asks one question over a pipe (Windows) or socket (Linux) that belongs to you, prints the answer and leaves. A client can waste its own connection for a few seconds, and nothing else.

## 1. Who starts the engine

`kojast watch --root DIR --serve`. `kojast search` never starts one: a search that quietly begins a long scan and leaves a 160 to 725 MB program behind is a surprise. With `--serve` the engine runs until it is stopped (Ctrl+C or kill), not until its input ends. It reads its standard input only if that is not a terminal: on Linux a program in the background that reads the terminal is stopped, and would hold its place while stopped. Without `--serve`, `watch` stays as it is.

`kojast search QUERY [--root DIR]`:

| Situation | What it does | Exit code |
|---|---|---|
| No `--root`, one engine of yours runs | Asks it | 0 |
| No `--root`, several run | Lists their roots: "say which with --root" | 2 |
| None runs, or none for this `--root` | Says so, lists the roots that are served, names `watch --serve` and `--saved` | 3, new |
| The folder given with `--root` does not exist | Says so, as `watch` does; starting an engine would not help | 1 |
| The file of some engine is of no use: not to be opened, not understood, of another version, or empty for 2 s | Without `--root` it is passed over and named on standard error, and the others are used. If it is the one for this `--root`, that is the answer | as without it; 1 |
| The engine is still scanning | Asks it; the answer says `partial`, `scanning` | 0 |
| The engine answers `{"error": …}` | Prints the error | 1 |
| The pipe or socket is there and may not be opened | Says so | 1 |
| Every place is taken, no answer in 30 s, another version, an answer cut off | Says which | 1 |

A script can act on 3 alone: "start one". The saved file is read only with `--saved`, or with `--index-file FILE`, which names one. So the plain `kojast search QUERY` changes its meaning.
*Rejected:* falling back to the saved file, because an old answer would look like a current one.

## 2. The channel

**A file per root, in a folder of the user's own.** The file is named by a hash of the root as the system resolves it (`folder_on_disk`), so another case on Windows, a relative path, a link or a closing slash lead to the same file. It holds the version of the protocol, the root as typed and as resolved, and, on Windows, the name of the pipe. The engine holds it for its whole life, and the system lets go of it when the process ends, however it ends. **Held means that an engine runs; not held means that the file is left over.** Clients find engines by reading this folder.

| | Windows: named pipe | Linux: Unix socket |
|---|---|---|
| Folder | `%LOCALAPPDATA%\kojast` | `$XDG_RUNTIME_DIR/kojast`; if unset, `/run/user/<uid>/kojast` |
| If there is none | The engine and the client refuse, and name the variable | The same |
| How the file is held | Open for writing, shared for reading only | `flock` |
| Channel | A pipe with 128 random bits in its name | `<hash>.sock` beside the file |
| Who can open it | An access list with one entry, this user, inheriting nothing. The default would let everyone read [documented] | Folder 0700, socket 0600. The folder must be a real one, ours and closed to others |
| From another machine | `PIPE_REJECT_REMOTE_CLIENTS` | Not possible |
| Check of the other side | The client compares the pipe's owner with itself before it sends anything, and does not let the server act in its name | Both sides compare the other's user (`SO_PEERCRED`) with their own |

**Why the pipe's name is random:** every user can create a pipe under any name that is free, so a name that can be worked out could be taken first, and our engine could not start. Listing the pipes to find engines has the same weakness. The owner check stays, because a left-over file can point at a name that somebody has taken since.

**On Linux** the lock file and the socket carry the sticky bit, else the system may clear them away after 6 hours [documented]. The XDG specification suggests a replacement folder if there is none; I advise against it, because `/tmp` is shared with others, and an engine and a client could choose differently.

**An elevated engine** would show the same user's ordinary programs names that only an administrator can list. So on Windows `--serve` refuses if the program was elevated from an ordinary login. Where there is no such split (user account control off), it serves.

*Rejected:* a TCP port, which every local user can open; Unix sockets on Windows, which stable Rust's standard library does not offer.

## 3. Two engines

The engine takes its file before it scans. If it is held, the second engine asks the holder for its `status`. An answer proves that it lives, and the second stops at once with exit code 1, `an engine already serves "DIR"`. If the holder's root had been moved away, the question makes it notice and end, and the second engine takes over. If there is no answer, the second tries for 5 s and then gives up. (It has to try more than once: a client that looks whether the file is held holds it itself for a moment.)

On Linux the socket file is replaced only by the holder of the lock, so there is no race, and the lock file is never deleted, because that would open one. If two roots ever had the same hash, the second could not be served; the message names both, and no answer can be wrong, since the client compares the root in the engine's first line.

## 4. Clients that misbehave

**One connection carries one question.** The engine sends its first line, the client sends one line, gets one line, and closes.

| Thread | Does | Can be held up by a client |
|---|---|---|
| Owner of the index | Finds the answer, turns it into bytes in memory, hands them over | No: it never touches a connection |
| 8 connection threads | Each serves one client at a time | Yes, until a deadline |
| Standard input's thread | The same for the parent process, without deadlines and bounds | Yes, only itself |

| Client | Result |
|---|---|
| Sends nothing, or half a line | Cut off after 5 s for the whole line, however slowly it drips |
| Sends 100 MB, or never stops sending | Told that the line is too long after 64 kB; the rest is read and dropped, and 10 s after the answer was ready it is cut off, even in the middle of sending |
| Sends what is not UTF-8 | Gets an error line; the engine goes on, now also on standard input |
| Does not read its answer, or drips | Cut off 10 s after the answer was ready |
| Asks for too much | An answer over 32 MB (about 200,000 rows) becomes an error that says to lower the limit; it is never cut silently. Worst case: 8 answers that wait, 256 MB, and up to 32 MB more while one is being made and moves to a larger place. No more than the bound is reserved for one |
| Is the ninth | On Linux it waits in the system's queue; on Windows it is told "busy" and tries again, so there it is not first come, first served |

Eight stuck clients can delay a ninth by 5 to 10 s. They cannot delay the index. All of them are your own programs, so this guards against mistakes, not attacks. The owner still spends time on each question, about 60 ms at 640,000 entries. A long query cannot make that much longer: repeated words count once, and a name has only so many different parts.

**What goes wrong is said.** If the engine's own input or output breaks, or no client can be taken (too many open files, for instance), the engine says so once on standard error and goes on.

**The client** reads the whole line before it prints, so `| less` cannot make it late, and an answer without its final line end is an error: on both systems an engine that dies halfway looks like an ordinary end. It gives up after 30 s in all. It parses the JSON and makes the text itself; with `--json` it passes the bytes on unchanged. There is one protocol, and it is JSON.

After writing, the engine waits, within the deadline, for the client to close: on Windows, disconnecting throws away what was not read yet [documented].

*Rejected:* a thread per client without deadlines (stuck clients pile up for good); an async runtime; copying the index for each question.

## 5. A question behind a burst of events

**Recommended and built: answer at once from what the index holds, and say so.** Before, the question waited its turn, 3 s after 20,000 new files. Now the owner takes a question, and then messages (batches of events, folder listings) until they have taken as long as that question did, or none is left. So a question that comes alone waits for one batch at most, 0.1 to 0.2 s [estimate]. **While questions wait, the index gets at least as much time as they do**: clients that never stop asking can halve its speed and no more. If changes come faster than half its speed can take, it still falls behind for as long as that lasts, and says so.

- **How:** questions have a queue of their own, and a bare wake-up goes through the one that exists. A second lock and condition variable would have meant changing every sender.
- **The price:** right after a burst a new file may be missing, and only `behind` says so (`scanning` during the first scan).
- **A gap that exists today and stays:** a change that the system has not delivered yet, or that was delivered this very instant and not counted yet, is not known to the answer, which can say `complete`. It is counted as soon as it has been read, before it is recorded.
- **`taken_at`** says how old an answer can be: now if the index is live; else the last moment at which it was live; and the start of the engine if it never was. Before, every answer that was `behind` claimed to be as old as the engine.

*Rejected:* waiting, because a right answer after an unknown time looks like a hang. A field `wait` can be added if agents need it.

## 6. Bounded lists

| Before | Now, in every answer, `status` too |
|---|---|
| `refused`: a list; in `status` a number | `refused_folders`: `{"count": 105, "first": [{"path": …, "error": …}, …]}` |
| `failed`: the same | `failed_entries`: the same form |
| `unwatched`: a list, `null` for a saved index | `unwatched_folders`: the same form, or `null` |

`first` has at most 10 paths. `"problems": N` in the request or `--problems N` changes that, 0 for all. The names are new so that a reader of the old shape stops at a missing key; one that counted the old list would have counted the object's two fields and been quietly wrong. The text output is bounded too and says how many more there are; that of `kojast index` stays whole.

## 7. The protocol line

- **First line of the engine**, on both ways in: `{"watching": ROOT, "resolved": ROOT AS THE SYSTEM SAYS IT, "protocol": 1}`. The client compares `resolved`, never `watching`, which is as the user typed it.
- **Requests:** the plain lines stay. `{"search": …}` gains `sort` and `problems`. `{"status": true, "problems": N}` is new, for a script that needs every path.
- **Versions:** the client reads the number before it sends. If it is not its own, it sends nothing, names both and says to restart the engine. The engine does not check; it refuses unknown fields, so a newer client gets an error and never a wrong answer. The number goes up with any change to either line. No negotiation: both ends are the same program.

## 8. `unsafe`

One new file, `crates/kojast/src/serve/windows_calls.rs`, about 20 blocks [estimate], each with its `SAFETY` comment: this user's SID and kind of login, random bytes, the access list, creating, connecting and disconnecting a pipe, reading and writing with a deadline (start, wait, cancel), the owner of a pipe. Linux needs none; `rustix` gets three more features. No new dependency.
*A crate instead?* `interprocess` has the access list and the first-instance flag, but answers "named pipes do not support I/O timeouts" [code, 2.4.2], and section 4 rests on those.

## 9. Left out on purpose

Starting by itself, a service, a stop command, several roots in one engine, asking for a folder below a served root, any login beyond the system's own, remote access, subscriptions, macOS (it compiles and says that it is not built).

## 10. Tests

Bounds and deadlines are parameters of the library, so what depends on them is tested there; what needs two processes is tested with the program. A test with a stuck client sets the engine's deadline to an hour and has an outer limit of its own, so a fault fails and does not hang.

| What is forced | Where |
|---|---|
| The same answer over the channel and on standard input; every row of the table in section 1; another spelling of the root, for the engine and for the client; an engine that was killed; two started together; a root moved away and made again; the end of input | Program |
| A client that does not read (its answer is larger than the system's buffers), a silent one, half a line, one that leaves; a deadline that frees a place; one client too many, and the client's own deadline; a line too long or not text; an answer too large | Library |
| A stand-in engine: of another user (nothing is sent to it), of another version (the same), one that closes halfway | Library |
| Questions and messages in turn; the age of an answer | The queue and the clock by themselves, below the process |

Fact tests: a pipe names one user, and one whose list names somebody else refuses us; a second first instance is refused; what was not read is lost on disconnecting; a cancelled read or write has ended; a held file refuses a second holder and can be read; a lock goes with its process; the other side's user.

**Relied on, not tested:**

- A real second user is refused, and a pipe or socket of one is recognised. Only the comparison is tested, with a user that we are not.
- Remote clients are refused. The user's own folder on Windows is closed to other users.
- An administrator or root can get at anything.
- An elevated `--serve` is refused.
- `/run/user/<uid>` is removed at the last logout. An engine that outlives it cannot be found, and a second one could start. The same if two shells set `XDG_RUNTIME_DIR` (or `LOCALAPPDATA`) differently, or one folder is mounted in two places.

## To decide

1. Exit code 3, and plain `search` no longer reading the saved file (section 1).
2. No runtime folder on Linux: refuse, or fall back to `/tmp` (section 2).
3. Answer at once and say `behind`, or wait (section 5).
4. `--serve` refuses when elevated (section 2).
5. The numbers: 8 clients, 5 s, 10 s, 30 s, 32 MB, 10 paths. Each is one constant.
