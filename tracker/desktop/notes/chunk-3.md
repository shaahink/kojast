# Chunk 3 (DK-C3): the engine, its typed client and the question's form

Written by the builder of the chunk, and kept current with each commit. Nothing here is green
unless a hosted run is named beside it.

## For the next chunk

**Where the work stands (2027-01-01):** the red tests of W39, DK-E6 and DK-E2a are on
`task/dk-c3-red` (commit `d7bed11`), pushed alone; their hosted run is named below when it has
ended. W39 is being written on `task/dk-c3` and is not pushed. DK-E6 and DK-E2a follow, one commit
each. DK27 and W39-2 wait for chunk 2.

**What is where (as W39 is being built; corrected when it is pushed):**

- `crates/kojast/src/client.rs`: what a program uses. `Client` (kept; holds no connection),
  `Question` (a builder), `Answered<T>` (the engine's first line, its own line of the answer, and
  `read()` for the typed form), `Unanswered` and `Why` (no engine, which root, refused with a
  `Code`, timed out, failed).
- `crates/kojast/src/client/reach.rs`: finding an engine and talking to it, on the thread that
  asks: the engine's file, the connection, the first line, one line read whole by a deadline.
- `crates/kojast/src/ask.rs`: only the form of 0.1.0 (`ask`, `Asked`, `NotAnswered`), a thin layer
  over `reach.rs`. The window uses it until DK27; W39-2 decides what becomes of it.
- `crates/kojast/src/serve/windows.rs`, `serve/linux.rs`: the client's end of the channel is a
  type with `read` and `write` that take a deadline, as the engine's end has had.
- The types of the answers (`Hello`, `Reply`, `Report`, `Code`) are in `protocol.rs`: one type for
  both sides, read by methods.

**What a newcomer would get wrong:**

- A client does not keep a connection. The engine answers one question for each connection.
- `Answered::line()` is the engine's own line; `kojast search --json` prints it unchanged. Typing
  costs nothing unless `read()` is called.
- An error line of the engine is never an `Answered`: it is `Why::Refused`, with the words and the
  code. A code that this program does not know reads as none.
- Until W39-2 no engine commit may add a field to `kojast::Query` or a case to an enum the window
  matches (`NotAnswered`, `Kind`). That is why the client has its own error type.

**Decided before any code, and why:**

| What | Why |
|---|---|
| No thread in the client at all; every wait ends by the system's own call | A thread that waits is what the old `ask` could leave behind. Windows: the client's end of the pipe is opened for overlapped use and read with the calls the engine already has (`serve/windows_calls.rs`). Linux: a socket that never waits, and `poll`. No new dependency |
| A deadline that passes is `Why::TimedOut`, whatever had come | A part of a line is never given out, so rows that look like a whole answer cannot come of it. The connection is closed; the engine sees its client go |
| `Answered<T>` keeps the line and reads it when asked | `kojast search --json`, and any program that passes the line on, pays nothing for types |
| A new error type, not new cases of `NotAnswered` | The window matches `NotAnswered`; B3 |
| `Question` wraps the request as it is written on the line | No second list of fields to keep the same |
| No call for the first line alone | Nothing on the command line would use it (B4); every answer carries it |

## W39

Not pushed yet.

## DK-E6

Not begun.

## DK-E2a

Not begun.
