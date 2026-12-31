# Security review 2026-12-30

For W37. Read at commit `7c4512b` of `phase-3` by a reader who had seen none of the work. Nothing was built, run or changed. Line numbers are of that commit; files are below `crates/kojast/src` unless a path says otherwise.

## 1. Summary for the owner

1. There are 25 `unsafe` blocks and one `unsafe fn`. 21 blocks and the function are sound. Four are sound but their comment leaves out something they rely on. None is unsound, and none is left undecided.
2. No way was found for another user, or another machine, to ask the engine, to take its pipe's or socket's place, or to make it write to freed memory.
3. **One finding can be used by a stranger, with small effect:** a file name with direction-changing characters is printed as it is, so `kojast search` can show a program as if it were a PDF.
4. With `--json`, such characters and some terminal control codes in names also reach the terminal unescaped.
5. One question has no time limit: a program of yours can make a question that keeps the engine busy for many seconds, and all others wait.
6. A program of yours can also keep all eight places taken for ever. The design note accepts this.
7. "Send all" is worked out in full before the 32 MiB bound is applied, so the bound limits the answer and not the work.
8. The deadline code for the pipe relies on there being only one operation on it at a time, which the types do not enforce.
9. If the runtime folder's variable leads to a place that others can change, the checks on both systems are weaker than they look. The usual settings are not affected.
10. None of this must stop the phase; finding 1 breaks a promise in `docs/architecture.md:261` and should be fixed before the close.
11. Not reviewed: loading a saved index, the correctness of the live rules, the standard library, `rustix` and `serde_json`.
12. Not tried: a second real user, a remote client, a sandboxed program, or any timing. Times below are estimates.

## 2. Findings

| # | Severity | File:line | What | Sequence | Suggested fix |
|---|---|---|---|---|---|
| 1 | Exploitable (misleading display only) | `answer.rs:578-585`, used at `answer.rs:460` | The text output escapes control characters only. Direction-changing and invisible characters, and U+2028, are printed raw | Somebody gives you an archive with a file named `invoice`, U+202E, `fdp.exe`. You unpack it below the root. `kojast search invoice` prints the name; a terminal that applies text direction shows `invoiceexe.pdf` | Quote a path also when it has a character of direction, an invisible one or a line separator. The `{path:?}` form used there already escapes them. Add a test beside `answer.rs:771` |
| 2 | Hardening | `main.rs:342-343`, `exact_path.rs:25-28`, `watch.rs:534` | JSON escapes only characters below U+0020, the quote and the backslash. DEL, U+0080 to U+009F and direction-changing characters pass | On Linux a file name holds U+009B, the one-character start of a terminal command. `kojast search x --json` in a terminal that obeys it: the rest of the name acts as a command to the terminal. Which terminals obey was not tried | Escape these characters as `\uXXXX` when writing JSON. It stays the same JSON value |
| 3 | Hardening (same user) | `answer.rs:343-361`, `answer.rs:384-403`, `watch.rs:278-282` | A question has no time limit, and matching is not bounded as closely as section 4 of the design note says | Make 10,000 folders, each with a file named 254 times `a` and then `b`. Ask for the 254 words `ab`, `aab`, ... in one line of about 33 kB, within the bound. Every word is in every name, and each is found only at the end: about 2.7 million byte comparisons a name, 27 thousand million in all, so many seconds [estimate]. Meanwhile no event is applied and nobody is answered; other clients give up after 30 s | Limit the number of words, or drop a word that is part of a longer one, or use a substring search with a linear worst case. Give a question a deadline and answer with an error after it |
| 4 | Hardening (same user, accepted in the design note) | `serve.rs:247-265`, `serve.rs:282-297` | Deadlines free a place but do not share places out | Eight connections send nothing; each is cut off after 5 s and connects again at once. On Windows a ninth client only tries again and can lose every time, until it gives up after 30 s | None needed for mistakes. If wanted: keep one place for a client whose process has none, or shorten the deadline while all places are taken |
| 5 | Hardening (same user) | `answer.rs:305-319`, `answer.rs:66-71`, `watch.rs:558-564` | The bound on an answer is applied while it is turned into bytes, after the rows were gathered and the problem lists copied | `{"search":"","limit":0,"sort":"size","problems":0}` gathers and sorts a row for every entry and copies every problem's path and text, only to answer "larger than 32 MiB". Eight clients repeat it | Stop gathering once the rows cannot fit the bound. Count problems and copy no more than fit |
| 6 | Hardening | `serve/windows_calls.rs:253-321`; `feed/windows_calls.rs:80-83` | The operations have no event of their own, so the system signals their end through the pipe's handle. Microsoft discourages this. It is right only with one operation at a time. `run`, `read`, `write` and `connect` take any `&mut File`, and a `File` can be cloned | None in the code: no caller clones the server's end. A later change that does, or a second operation after the path at line 315, could wake the wrong wait, and a buffer could be freed while in use | A manual-reset event for each operation. A type of its own for the pipe, as `Changes` is for the folder. After line 315 the pipe is not used again |
| 7 | Hardening | `serve/linux.rs:59-73`, then `serve/linux.rs:91-98` and `serve.rs:193` | The folder above may be a link, and the comment says that who can change it is what counts. But only the link's target is checked, not who owns the link. The path is then used again by name | `XDG_RUNTIME_DIR` names a link in a folder that another user can write to. The check passes. That user turns the link to a folder of their own, where `kojast/<hash>.engine` is a link to a file of yours. `hold` opens it for writing, changes its mode, and `claim` empties it. This needs an unusual setting and a race. The usual `/run/user/<uid>` is safe | Open the folder once, check the open folder, and open what is in it relative to that, following no link. Or refuse a link above |
| 8 | Hardening | `serve/windows.rs:41-43`, `serve/windows.rs:144-150` | On Windows the folder is trusted without a look, and the pipe's name in the file is opened whatever it is. The owner is checked only after it is open | `LOCALAPPDATA` names a folder that others can write to. Another user holds a file there whose pipe is `\\their-machine\pipe\x`. Your `kojast search` opens it, and Windows signs in to that machine as you before the owner check refuses. With the usual folder only your own programs can write the file | Accept only `\\.\pipe\kojast-` and 32 hexadecimal digits. Check that the folder belongs to this user |
| 9 | Hardening | `serve.rs:93-104`, `watch.rs:168-177` | The refusal when elevated is in `Service::of_this_user` only. `Service` has public fields | A program that uses the library builds a `Service` itself and calls `watch_and_serve` while elevated: it serves. The `kojast` program does not do this (`main.rs:282`) | Ask for the objection in `claim`, or say it at `Service` |
| 10 | Comment only | `serve/windows.rs:136` | "If this fails, waiting for the next client fails too" is wrong | If disconnecting failed with the client still there, `ConnectNamedPipe` gives `ERROR_PIPE_CONNECTED`, which `serve/windows_calls.rs:334` takes for a new client. The old client is greeted again. It is the same client, so nobody gets another's answer | Correct the comment, or remember the failure and disconnect again in `accept` |
| 11 | Comment only | `serve/windows_calls.rs:339-340` | A length of 0 does not only mean that the client closed: Microsoft says a write of no bytes gives it too | A client writes no bytes. The engine takes it for gone (`serve.rs:285`) or for finished (`serve.rs:308`) and disconnects; that client loses its answer. Nobody else does. Not tried on this kind of pipe | Say so in the comment |
| 12 | Comment only | `serve.rs:63-64`, `watch.rs:419`, `watch.rs:548-550` | Error lines are not held to `Bounds::answer` | A line of 64 KiB of U+0001 comes back escaped twice, six bytes for each: about 384 KiB. Harmless with the default of 32 MiB, but more than a small bound allows | Shorten the command that is repeated in the error, or say so at `answer` |
| 13 | Comment only | `feed/windows_calls.rs:86-93`, `serve/windows_calls.rs:289-290` | The comments do not say that nothing between the start and the wait may panic. A panic there would free memory that the system still writes to | None: `Sender::send` at line 113 of the first file, and the arithmetic at lines 283-287 of the second, have no panic that can be reached. Running out of memory ends the process | Say it, or hold the memory in a guard that waits or leaks when dropped |

### Suspected, not shown

- **A program of the same user in a low-integrity sandbox may be able to open the pipe for reading only.** The descriptor has no integrity label, and the default label forbids only writing from below. Such a program could read the engine's first line, which names the root, and take a place for 5 s. It could not ask. A test with a low-integrity process would settle it; a label that forbids reading too would close it (`serve/windows_calls.rs:175`).
- **A failed wait followed by more use of the pipe** (`serve/windows_calls.rs:312-316`). The memory is kept, which is right, but the caller goes on with the same pipe. No way was found to make a wait on a valid handle fail. Disconnecting should end the old operation as well; the documentation does not promise it in those words.
- **A leak that a client can repeat.** The same path loses up to 64 KiB for every error that is not one of the four listed at lines 306-311. No client action was found that gives another error.
- **A loss of events that ends the engine.** Microsoft names two forms of loss for `ReadDirectoryChangesW`: no bytes, and the error `ERROR_NOTIFY_ENUM_DIR`. Only the first is taken for a loss (`feed/windows.rs:116-119`). The second would end the engine with an error, so no wrong answer. The fact test shows the first form on a local disk.

## 3. Every block

"Incomplete" means sound, but the comment is wrong or leaves something out.

### `feed/windows_calls.rs`

| Line | Call | The claim, in short | The contract | Verdict |
|---|---|---|---|---|
| 94 | `ReadDirectoryChangesW` | Open, overlapped handle with the right to list; aligned buffer of `room` bytes; zeroed state; both on the heap until the read has ended | The buffer is aligned to 32 bits and, with the state, stays in place and untouched until the end. A null count is allowed for an overlapped call | **Sound, comment incomplete.** `Vec<u32>` of `room` / 4 rounded up is large enough and aligned. The box does not move its contents. All ways out before the wait are ones where no read is pending. Not said: no panic may come in between (finding 13) |
| 120 | `GetOverlappedResult` | Same handle and state; it waits, so on success the system is done | Same handle and state as the start. With no event the handle's own signal is used, which is right only for a single operation | **Sound.** `Changes` is private around its handle and `read` takes `&mut self`. On an error the memory is leaked. The caller then stops (`watch.rs:589-592`), so no second read begins. If the process ends, the system ends the read before the memory goes |
| 152 | `GetFinalPathNameByHandleW` | Open handle; live buffer of `room` units | Gives the length without the final zero if it fits, else the size needed with it; 0 is an error | **Sound.** Only a length below the buffer's is used to cut it. A path that grows between two calls causes another round |

**Taking the records apart** (`feed/windows.rs:243-274`) is safe code on a copy of the bytes, so alignment does not matter. The length returned limits the copy (`feed/windows_calls.rs:130`). A head that is cut off, a name past the end, an odd or empty name, a next record inside this one or past the end: each is an error.

### `serve/windows_calls.rs`

| Line | Call | The claim, in short | The contract | Verdict |
|---|---|---|---|---|
| 60 | `LocalFree` | Only memory documented for it; once; null allowed | As claimed | **Sound.** Three places make a `FromSystem` (lines 76, 187, 240), each from a call whose result `LocalFree` frees. The type cannot be copied |
| 72 | `unsafe fn sid_text` | `sid` points to a valid SID during the call | What `ConvertSidToStringSidW` needs | **Sound.** The condition is enough. Both callers, lines 136 and 249, meet it |
| 75 | `ConvertSidToStringSidW` | Valid by the caller's promise; the result is a local | Gives a string to be freed with `LocalFree` | **Sound.** On failure the pointer is still null, and is freed as null |
| 84 | Reading the string | Ends with a zero; nothing beyond is read | The string ends with a zero | **Sound.** Reached only on success; freed after the last read |
| 98 | `OpenProcessToken` | The process's own handle is always valid | It is a constant that needs no closing; the token must be closed | **Sound.** It asks for the process's token, not a thread's |
| 102 | `OwnedHandle::from_raw_handle` | Open, and nobody else has it | One owner, closed once | **Sound.** Made only after success; closed on every way out; not inheritable |
| 109 | `GetTokenInformation` | Right to query; buffer of `room` bytes | Writes at most `room` bytes and says what is needed | **Sound.** It grows only if more is needed than there is |
| 134 | Reading `TOKEN_USER` | At the start of a buffer that is larger and aligned | A `TOKEN_USER` and then the SID it points to | **Sound.** 256 bytes at least, aligned to 8 |
| 136 | `sid_text` | The SID lies in the same buffer | As line 72 | **Sound.** The buffer is not moved or changed, and lives to the end of the function |
| 145 | Reading the kind of login | One 32-bit number at the start | `TOKEN_ELEVATION_TYPE`, a 32-bit number | **Sound.** It is read as `i32`, so no value is invalid |
| 154 | `BCryptGenRandom` | 16 live bytes; no algorithm named, as the flag asks | With this flag the algorithm must be null; below 0 is failure | **Sound** |
| 179 | `ConvertStringSecurityDescriptorToSecurityDescriptorW` | Ends with a zero; the size is not asked for | The size may be null; the result is freed with `LocalFree` | **Sound** |
| 204 | `CreateNamedPipeW` | Name ends with a zero; the attributes live during the call, which copies them | As claimed | **Sound.** The length field is right, and the handle is not inheritable |
| 220 | `File::from_raw_handle` | Open, and nobody else has it | One owner, closed once | **Sound.** `INVALID_HANDLE_VALUE` is turned away first. If a later instance fails, those before it are closed (`serve/windows.rs:96`) |
| 228 | `GetSecurityInfo` | Open handle; what is not asked for may be null | Needs the right to read the descriptor. The owner points into the descriptor, which is freed with `LocalFree` | **Sound.** Reading a pipe includes that right |
| 249 | `sid_text` | The owner points into the descriptor, freed only on return | As line 72 | **Sound.** Null is turned away first, and the text is copied before the descriptor is freed |
| 291 | `GetOverlappedResultEx` | Open handle; the state is of the one operation just started, on the heap | Same handle and state. With no event the handle's own signal is used. A wait of 0 gives another error than a late one | **Sound, comment incomplete.** The wait is never 0, because 1 is added. Not said: it relies on no other operation using the pipe, which `&mut File` does not prove (finding 6), and on no panic since the start (finding 13) |
| 297 | `CancelIoEx` | The result does not matter | Only asks for the end. The state must not be freed before the operation has ended | **Sound.** The next call waits for that |
| 300 | `GetOverlappedResult` | It waits until the operation has ended | As line 291, without a limit | **Sound, comment incomplete.** The same reliance on a single operation. The operation may still succeed or fail in another way; both are handled. A failure that is not a known end leaks the memory |
| 330 | `ConnectNamedPipe` | Open overlapped pipe; zeroed state that is kept | A state is required. Microsoft says it should hold an event | **Sound.** `ERROR_PIPE_CONNECTED` means that nothing is pending, so dropping the state is right |
| 349 | `ReadFile` | Overlapped pipe; `most` bytes on the heap, untouched until the end; the count is not asked for | As claimed. The count should be null for an overlapped read | **Sound.** `most` is the buffer's own length. Windows 7 did not allow a null count, but line 291 needs Windows 8 anyway |
| 368 | `WriteFile` | As in `read`; the system only reads from the buffer | The same | **Sound.** The bytes are copied first, so the caller's own are not lent |
| 378 | `DisconnectNamedPipe` | Open handle, no operation pending | Needs the server's end. No memory is involved | **Sound, comment incomplete.** After line 315 an operation could be pending. The call is allowed then too |

An operation that fails at once never becomes pending, so the early return at line 280 frees nothing that is in use. If the process ends while a thread waits, the system ends the operations first.

### The pipe's security

- **Access** (`serve/windows_calls.rs:175`): owner is this user; nothing inherited; one entry, reading and writing for this user's SID. It is the user and not the login session, so the user's other sessions on this machine can ask. That fits "one user only". `a_pipe_names_one_user_and_refuses_everybody_else` reads it back with other code.
- **Remote clients** are refused by `PIPE_REJECT_REMOTE_CLIENTS` (line 208). Not tested.
- **A pipe made earlier under that name:** the name has 128 random bits (`serve/windows.rs:94`), and the first instance must be the first (`FILE_FLAG_FIRST_PIPE_INSTANCE`, line 197).
- **More instances:** the entry lets this user add one, which another user cannot. All eight are made at the start and that is the most there can be.
- **Acting in the client's name:** the client opens with `SECURITY_IDENTIFICATION` (`serve/windows.rs:149`), and the standard library documents that it adds `SECURITY_SQOS_PRESENT`. The server may learn who asks, and no more.
- **The client's check:** it asks the handle it has open for its owner and compares (`ask.rs:365-370`), before it reads or sends. There is no gap between check and use. An ordinary user cannot give a pipe a false owner; an administrator can.

### The Linux socket

- **Folder** (`serve/linux.rs:47-74`): made with mode 0700. It must be a real folder, ours, closed to all others, and the one above it too. No runtime folder means an error (`serve/linux.rs:38-42`). For links above, see finding 7.
- **Socket:** mode 1600 after it is made (`serve/linux.rs:143-144`). In between, the folder keeps others out, by the test named there.
- **Both ends** compare `SO_PEERCRED` with their own effective user (`serve/linux.rs:169`, `ask.rs:365`).
- **A stale socket** is removed only by the holder of the lock (`serve/linux.rs:139`). The lock file is never removed, so two engines cannot hold two files of one name.
- **Elevated:** there is no refusal on Linux (`serve/linux.rs:78-80`). Under `sudo` with the user's own variables the folder is not root's, so it refuses for that reason.

## 4. A hostile client

| Question | Answer |
|---|---|
| Can another user connect? | Not by any way found: `serve/windows_calls.rs:175`, `serve/linux.rs:59-73`, and again `serve/linux.rs:169` |
| A line without an end? | Cut off 5 s after it came: `serve.rs:282`, `serve.rs:338`, `serve.rs:350` |
| A very large request? | At most 64 KiB and one part of 4 KiB are kept (`serve.rs:343-346`). The rest is read and dropped for at most 10 s (`serve.rs:303-314`) |
| A slow reader? | Cut off 10 s after the answer was ready, however it drips: `serve.rs:292-293`, `serve.rs:316-325`. It holds one thread and never the owner of the index |
| Many connections? | Eight are served. The others wait in the queue on Linux or are told "busy" on Windows. Eight that come back for ever can shut others out: finding 4 |
| Bytes that are not text? | An error line: `serve.rs:354-355` |
| Deeply nested JSON? | `serde_json` refuses it at its own limit of depth; an unknown field is an error (`watch.rs:59`, `watch.rs:74`) |
| A request for a huge reply? | An error once 32 MiB are passed (`watch.rs:504-511`, `watch.rs:539`). The work before that is not bounded: finding 5 |
| A request that costs much time? | Yes: finding 3 |
| Can it make another client's answer wrong? | No way found. Each question has its own channel for the answer (`watch.rs:120-124`). Disconnecting drops what was not read, and a question does not change the entries (`watch.rs:427-433`). It can make them late, and then they say `behind` |
| Can it stop the engine? | No request was found that ends it. It can delay it: findings 3 and 4. A program of the same user can end the process in any case |
| A line break in a file name? | Cannot break the protocol: JSON writes it as `\n` (`watch.rs:534`). In text the path is quoted (`answer.rs:578-585`) |
| Other characters in names? | Findings 1 and 2. Paths in error messages are written in the quoted form (`error.rs:55`, `ask.rs:36`) |

**Does each bound hold?**

| Bound | Holds? |
|---|---|
| `places`, 8 | Yes. One thread for each, and each has one question at a time: `serve.rs:247-265` |
| `line`, 64 KiB | Yes: `serve.rs:344` |
| `answer`, 32 MiB | Yes for the bytes of an answer. Not for the work, nor for error lines: findings 5 and 12 |
| `to_ask`, 5 s | Yes, for the first line and the question together: `serve.rs:282-284` |
| `to_read`, 10 s | Yes, for the answer and the closing together: `serve.rs:292-297` |
| Both together | A place can be held longer than 15 s: the wait for the owner between the two has no limit (`watch.rs:123`) |

**Consulted at Microsoft:** the pages on `ReadFile`, `ReadDirectoryChangesW`, `GetOverlappedResultEx`, `ConnectNamedPipe` and `CancelIoEx`. The other contracts are from knowledge.
