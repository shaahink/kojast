# Security

Kojast is at an early stage and has no release. Only the newest commit on `main` is looked after.

## What is open to other programs

Nothing, unless an engine is started with `kojast watch --serve`. It then answers questions about the names, sizes and times of what is in its folder. It never sends the contents of files and never changes files. There is no network port.

| | Windows | Linux |
|---|---|---|
| Channel | A named pipe with a random name | A Unix socket in `$XDG_RUNTIME_DIR/kojast`, or `/run/user/<uid>/kojast` |
| Who can connect | The user who started the engine. The pipe's access list names nobody else, and clients from other machines are refused | The same user. The folder has mode 0700 and the socket 0600, and the engine checks who is at the other end |
| Check by the client | It asks who owns the pipe before it sends anything | It asks who is at the other end before it sends anything |

- **Every program of that user can ask**, and an administrator or root can get at anything.
- **On Windows an engine started as administrator beside ordinary programs refuses to serve,** because it would show them names they cannot list.
- **A client is bounded** in time, in the length of its question and in the size of its answer.
- **Not tested, for want of a second account:** that another real user is refused, and that clients from other machines are. The comparison of users is tested.
- **The saved index** holds every name below its folder. On Linux only its user can read it; on Windows it is in the user's own folder, whose protection is relied on and not tested.

The reasons are in `reports/Design note, asking the running engine.md`.

## `unsafe`

All `unsafe` code is in two files, both for Windows calls: `crates/kojast/src/feed/windows_calls.rs` and `crates/kojast/src/serve/windows_calls.rs`. An independent review of the `unsafe` blocks was done on 2026-12-30 (task W37): none was found unsound. What it found beside them is in `reports/Security review 2026-12-30.md`; the findings about the service for other programs are the tasks W42a to W42c in `TRACKER.md`, not done yet.

## Reporting a problem

Use GitHub's private vulnerability reporting: the repository's page "Security", then "Report a vulnerability". If that button is not there, open an issue that says only that you have something to report, without the details.
