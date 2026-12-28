# Two Rust "Everything" clones named Anything: source reading

Read on 2026-12-28. Static reading only: nothing was built or run, so behaviour described as a bug is inferred from the code. Both projects are GPL-3.0; these notes describe ideas, not code.

- **A = HrshD1eux/anything** v0.8.3, commit `7a53c60`. Paths are relative to `crates/`.
- **B = PierrunoYT/Anything** v0.2.0, commit `e3b62eb`. Paths are relative to the repo root.
- Both clones are shallow (one commit), so commit history could not be assessed.

| | A (hrsh) | B (pierruno) |
|---|---|---|
| Windows scan | Raw `$MFT`, with `FSCTL_ENUM_USN_DATA` fallback | Raw `$MFT` through an elevated helper, with parallel walk fallback |
| Windows live updates | USN journal, resumed after restart | `ReadDirectoryChangesW`, no admin; rescan after downtime |
| macOS live updates | FSEvents via `notify`; no event IDs, rescan flag ignored | None |
| Linux live updates | inotify via `notify`; no fanotify | None |
| Persistence on macOS/Linux | Snapshot written but **never loaded** | Cache loaded and validated |
| Headless use | CLI and daemon | GUI only, plus one ignored benchmark test |
| Bytes per entry | 37 + name (60.27 claimed) | 56 + 2 x name (about 100) |
| Tests | 38 | 272 (one of them the ignored benchmark) |

---

# A. HrshD1eux/anything

## 1. Architecture

There are seven crates and three binaries: `anything` (egui GUI), `anything-service` (daemon) and `anything-cli`. The daemon owns the index. Clients open one connection per request, using bincode frames with a magic and protocol version (`anything-ipc/src/pipe.rs:81-147`). Transport is a named pipe on Windows and a Unix socket elsewhere. Eight workers serve a bounded queue (`anything-service/src/main.rs:57-58,452-483`).

There is **no back-end trait**. Platforms are split with `cfg` modules, and non-Windows builds get stub functions such as an empty volume list and `is_elevated() == false` (`anything-fs/src/lib.rs:22-66`).

Approximate sizes: Windows-only filesystem code is about 2,200 lines (`mft.rs` 566, `usn.rs` 526, `volume.rs` 897, part of `walk.rs`). The macOS/Linux-only filesystem code is about 170 lines (`walk.rs:186-368`), and nothing in it is specific to macOS. Core, query, IPC and UI are mostly shared.

## 2. Back ends: what is real

**Windows is real and fairly complete.**
- It gets `$MFT` extents with `FSCTL_GET_RETRIEVAL_POINTERS`, then reads the volume in 8 MiB chunks. A reader thread overlaps with Rayon parsing (`volume.rs:193-269,443-619`). Volumes are scanned in parallel and merged (`:309-350`).
- It handles USA fixups, extension records, hard links, DOS aliases, compressed/sparse/WOF sizes and cloud placeholders (`mft.rs:155-379`).
- `FSCTL_ENUM_USN_DATA` is only a fallback and yields size 0 (`volume.rs:806-896`).
- The journal position is captured *before* the scan, so changes made during it are replayed (`volume.rs:276`).
- Resume works: a snapshot is accepted if volume labels and journal IDs match (`anything-service/src/main.rs:794-832`). If the saved USN has been purged, error 1181 triggers a rescan (`usn.rs:199-213`).

Windows gaps:
- That rescan holds the index write lock throughout, so queries stall (`usn.rs:201-202`).
- A journal recreated while running is not handled. Only errors 1181 and 1179 trigger a rescan; anything else is retried every 500 ms forever (`usn.rs:199-217`).
- **Probable stale sizes.** USN reason bits accumulate until close. The create branch does nothing when the entry exists, and it precedes the data-change branch (`usn.rs:334-361`). A new file written slowly can keep its first, small size.
- **Probable stale hard links.** Removing one of several links is reported as a hard-link change, but that branch only ever inserts (`usn.rs:314-333`). The test feeds a synthetic delete record instead (`usn.rs:511`).
- A failed read ends that extent silently, giving a partial index that looks complete (`volume.rs:516-519`).
- Non-NTFS drives are walked and watched only when no snapshot was loaded (`main.rs:565-594`), so exFAT/ReFS entries appear to go stale after a restart.
- `--include` folders are saved in the snapshot and then walked again as a new volume (`main.rs:602-608`; `walk.rs:100` never de-duplicates). Duplicates should build up on each restart.

**Walker (all platforms).** It is single-threaded with one extra `stat` per entry (`walk.rs:113-171`). Symlinks are left out entirely (`:134`). It silently skips any directory named `.ssh`, `.docker`, `chromium`, `google-chrome`, `Keychains` and others, at any depth (`:138-155`). The README does not mention this; only `docs/llms-full.txt:15` does. Counts will therefore not match other tools.

**macOS and Linux are thin.**
- One recursive `notify` watch is used for both (`walk.rs:202-232`). The default root is `$HOME`, not `/` (`:187-195`).
- There are no stored FSEvents IDs. `notify`'s rescan events fall into the catch-all arm and are ignored (`:353`), so MustScanSubDirs is not honoured.
- If the watch fails (for example, the inotify limit), it logs a warning and live updates end (`:232-235`).
- The watcher starts *after* the walk, so changes made during it are lost (`main.rs:528-533,637-644`).
- A directory that arrives with contents is added without descending into it (`walk.rs:649-680`).
- After a directory rename, only that directory's own key is updated (`walk.rs:262-264`; same on Windows, `:576-579`). Later events below it can create duplicates, or attach to the root (`:634-647`).
- **After downtime there is always a full re-walk.** Loading requires a non-empty NTFS list, and the check function returns `false` off Windows (`main.rs:553,788-791`).

The Windows directory watcher has a similar flaw: a zero-byte completion, which means overflow, is just skipped (`walk.rs:478-480`).

## 3. Data layout

The index is a structure of arrays with `u32` IDs (`anything-core/src/index.rs:256-305`):

| Column | Bytes |
|---|---:|
| Name offset, name length | 4 + 2 |
| Parent, first child, next sibling | 12 |
| Size (low 32 bits), modified time (`u32` Unix seconds) | 8 |
| Flags, volume ID | 1 + 2 |
| Extension hash | 4 |
| **Column total** | **33** |
| Paged file-reference table (`u32` per slot, 4,096-slot pages) | about 4 |
| UTF-8 name, stored once | n |

This gives **37 + n bytes**. Files over 4 GiB, and files whose disk size differs, go to sparse maps.

The README's "60.27 B/entry measured on 50k items" comes from a **synthetic unit test** with 23-character names and dense references (`index.rs:1470-1499`): 37 + 23 = 60. It is not a measurement of a real drive.

Not counted by `estimated_bytes()` (`:1443-1462`):
- the cached name order (4 B/entry) and directory ranks (4 B/entry once sorting by path);
- each directory watcher's `HashMap<String, u32>` of **every relative path** (`walk.rs:500-526`). On macOS and Linux this probably costs more than the index itself.

Precision lost: mtime is whole seconds, and names that are not valid UTF-16/UTF-8 are stored lossily.

## 4. Query engine

- **Syntax:** space = AND, `|`, `!`, parentheses, quotes, wildcards, `ext: size: dm: path: regex: fuzzy: content: width: childcount: depth: attrib:` and more. AND terms are reordered by estimated cost (`anything-query/src/parser.rs:286-333`).
- **Matching:** a brute-force scan with a `memchr2` first-byte search and ASCII case folding, so lowercase names are not stored (`arena.rs:189-225`). Extensions compare a 32-bit hash with no collision check.
- **Sorting:** each worker keeps a bounded top 50,000 with a packed 7-byte name key, and hit counts stay exact (`exec.rs:768-803,1145-1364`). Only the empty query uses a precomputed order. That order is patched for up to 8,192 changes, then rebuilt (`:862-944`).
- **Narrowing:** typing more characters filters the previous ID list (`anything-service/src/main.rs:1131-1153,1212-1289`). It requires an unchanged index revision, so a busy disk defeats it.
- **Cancellation is flawed.** One global "active query" flag means a new query from *any* client cancels everyone else's, and the loser receives a normal response with zero hits (`main.rs:1204-1210,1291-1300`). The GUI sends requests one at a time from a blocking worker, so its own typing never cancels a running query. That worker also discards queued non-search requests when a newer one arrives (`anything-ui/src/main.rs:4131-4134`).
- **Delivery:** offset/limit windows, capped at 2,000 rows per query (`main.rs:933`). Nothing past the 50,000th hit can be reached.
- **`content:` can miss files.** The trigram index is built once and never updated, but is used to rule files out (`exec.rs:467-470`; `content_index.rs:153-181`).

## 5. Persistence

`index.bin` is a hand-written little-endian column dump with start and end magics. It is written to a temp file and renamed, without fsync (`snapshot.rs:148-239`). It is saved after the first scan and every 300 s if changed, while holding a read lock (`main.rs:656-665`). There is no Ctrl+C handler, so a console daemon loses up to five minutes of saved position, which the journal then replays.

Loading validates UTF-8 but **not** name offsets or parent IDs, and then slices with `from_utf8_unchecked` (`arena.rs:50-55`). There is no checksum.

## 6. Privilege and security

The Windows service runs as **LocalSystem** (`main.rs:173-184`, no account given). The pipe grants read/write to all Authenticated Users and does not set `PIPE_REJECT_REMOTE_CLIENTS` or `FILE_FLAG_FIRST_PIPE_INSTANCE` (`pipe.rs:268-301`). There is **no per-user filtering of results**. Consequently any authenticated local user, and possibly remote ones over SMB, can:
- list every path on every NTFS volume, including other users' profiles;
- use `content:` or duplicate hashing to test the contents of files they cannot open, because the reads happen as SYSTEM;
- make SYSTEM walk any path, UNC paths included, through `SetIncludes` or `SetContentRoots` (`main.rs:860-913`).

On Unix the daemon runs as the user, with a socket in `$XDG_RUNTIME_DIR` or `/tmp/anything-<uid>.sock`. It deletes any existing socket without checking for a live daemon (`pipe.rs:439-515`).

## 7. GUI

eframe/egui 0.31 with OpenGL. `egui_extras::TableBuilder` renders only visible rows (`anything-ui/src/main.rs:2796,3018`) over a sliding 300-row window fetched from the daemon (`:53,741-751`). It polls for index changes every 5 s (`:458-482`).

## 8. Quality and release

- CI runs check and tests on three OSes. There is no clippy, `cargo audit` or `--locked`.
- There are 38 tests: 12 for the query executor, but **none for `walk.rs`, `volume.rs` or the daemon's startup logic**, where most of the suspected bugs are.
- **Every push to main triggers a release.** Tagging happens before tests, and actions use floating tags while holding write permission and signing secrets (`.github/workflows/release.yml`).
- `SHA256SUMS.txt` is signed with OpenSSL if the secret exists. The public key ships in the same release, and the Windows certificate is self-issued.
- Signs of rushed, probably AI-assisted work:
  - `anything-ui/src/main.rs` is 4,970 lines.
  - The snapshot format is called `ANYIDX05` in CONTRIBUTING, `ANYIDX07 via rkyv` in `llms-full.txt`, and is `ANYIDX08` without rkyv in code. `rkyv` is only derived, and `thiserror` is unused.
  - Docs say 4 MB reads; the code uses 8 MiB.
  - The 19.74 s headline predates the parallel parser, as its own docs admit.
  - CONTRIBUTING forbids holding the lock across disk reads, but include walks and rescans do so.
  - ETP `SIZE` takes the same read lock twice, which can deadlock with a waiting writer (`etp_server.rs:240-254`).

## 9. Safety skim

Nothing malicious was found: **no telemetry, auto-update or outbound connections**. Things to know:

| Behaviour | Where |
|---|---|
| HTTP and ETP/FTP servers, off by default. ETP accepts any password; `--http`/`--etp` may bind non-loopback | `anything-service/src/main.rs:398-424`, `etp_server.rs:159-164` |
| Any pipe client can switch on the loopback servers | `main.rs:964-1036` |
| Auto-start LocalSystem service, only with `--install` (the installer's service task is ticked by default) | `main.rs:164-195`, `packaging/windows/anything.iss` |
| Explorer menu keys in HKCU, only when enabled in Options | `anything-ui/src/shell.rs:280-363` |
| UAC elevation of the service, only on a button click | `shell.rs:249-278`, `main.rs:2617,2636` |
| **`--du` TUI deletes permanently, not to the recycle bin**, after a `y` confirmation | `anything-cli/src/tui_du.rs:282-294` |
| Runs `explorer`, `cmd`, `open`, `xdg-open`, `osascript`, `gio` from GUI actions | `shell.rs:58-212,374-456` |

For a benchmark, `anything-cli --scan` elevated is the safest route: it only reads, opens no pipe, and writes no files. Avoid `--install`, `--http`, `--etp` and `--du`.

## 10. Running it headless

Build only what is needed (this avoids the GUI libraries on Linux):

```
cargo build --release --locked -p anything-cli -p anything-service
```

**Windows, elevated: raw MFT, one shot, prints scan ms, query ms and estimated memory**
```
anything-cli.exe --scan C -n 20 "ext:dll kernel"
```

**Windows, no admin: directory tree**
```
anything-cli.exe --walk D:\src -n 20 "ext:rs main"
```

**Daemon for repeated queries** (omit `--walk` and run elevated to index all NTFS drives)
```
anything-service.exe --console --walk D:\src --snapshot %TEMP%\any.bin
anything-cli.exe --status
anything-cli.exe -n 50 --sort size --desc "ext:rs"
```

**Linux, user or root**
```
./anything-cli --walk / -n 20 "ext:conf ssh"
./anything-service --console --walk / --snapshot /tmp/any.bin
./anything-cli --status
```

Benchmark cautions:
- CLI `--walk` and `--scan` re-index on every invocation.
- The daemon caches results and **returns the original elapsed time on a repeat** (`main.rs:1201-1203,1346`), so vary the queries.
- Reported time excludes building rows, IPC and printing.
- Measure process RSS yourself, given the omissions in section 3.
- `RUST_LOG=info` (the default) prints scan timings.
- Root on Linux only improves read access; the back end is the same. The walk crosses mounts and skips `/proc /sys /dev /run`.

Default data folder: `%LOCALAPPDATA%\Anything`, `~/.local/share/anything` or `~/Library/Application Support/Anything`. For the service, that is the SYSTEM profile's folder.

---

# B. PierrunoYT/Anything

**Architecture.** One crate and one GUI process, with no daemon, CLI or general IPC. On Windows the same executable restarts itself elevated as a small MFT helper (`src/main.rs:24-30`). There is no platform trait; `cfg` is used throughout. Windows-only live-update code is about 2,200 lines (`watch.rs`, `index/patch.rs`), and the MFT reader and helper add about 2,500.

**Back ends.** The README's platform table is honest: fast indexing and live updates are Windows only.
- **MFT** (`src/mft.rs`): checks sequence numbers, follows a fragmented `$MFT` run list, and falls back to the walk on any inconsistency. A parser panic is also caught (`src/indexer.rs:479-499`).
- **Live updates:** `ReadDirectoryChangesW` on each drive root with a 512 KiB buffer (`src/watch.rs:290`), armed *before* the cache loads (`indexer.rs:368-373`). Events are only hints: the path is compared with the disk. Overflow schedules a rescan with backoff.
- **No USN journal**, so downtime is covered only by a rescan. That happens at startup if the cache is older than 60 minutes by default (`src/app.rs:392`). A younger cache is used as is, so changes made while the app was closed can be missed until the next rescan.
- **Linux and macOS:** a parallel walk of `/` with bind-mount loop detection (`src/walk.rs:23-29,94-105,145`). There is no watching, so results age until F5 or a restart. On macOS `/System/Volumes` is skipped to avoid double indexing through firmlinks.

**Data layout.** A 40-byte `Entry` (`src/index.rs:43-56`; 36 on disk), four `u32` sort orders (16 bytes), and the name stored twice, original and case-folded. That is **56 + 2n, or about 100 bytes** at 22-character names. The README's 1.6 GB for 13 million files is about 123 bytes each. Live updates may keep up to four copies of a drive's index (`indexer.rs:63-66`).

**Query.** A linear scan of precomputed sort orders, so results arrive already sorted and complete. It uses threads above 50,000 entries (`src/search.rs:589,647`). Cancellation uses a generation counter per searcher (`:990-991,1066-1069`). NFC normalisation and sigma folding are handled (`index.rs:466-486`).

**Persistence.** One cache file per drive, fsynced and renamed, with stale writers rejected. Loading validates every range, parent chain and sort order (`index.rs:899-1003`).

**Security.** The best part of either project. The window stays unelevated. The helper only reads volumes, over a random-named, single-instance, local-only pipe, and both ends check the other's process ID (`src/mft_helper.rs:408-425,451-577`). The index belongs to one user, though that user still sees MFT names from folders they cannot open.

**GUI.** eframe/egui 0.38 with `TableBuilder` (`app.rs:1503,1542`). It includes a text editor, so it can write user files.

**Quality.** 272 tests; clippy with warnings denied, `cargo deny`, `cargo audit`, release-profile tests, and actions pinned to commits. Checksums are published unsigned. Agent guidelines (`AGENTS.md`, `CLAUDE.md`) and review tags such as `FC-18` in comments show heavy AI assistance, but the result is careful. It is dense: 17 source files, seven of them over 1,500 lines.

**Safety.** No network code, telemetry, updater, service or registry writes found. It writes to `%LOCALAPPDATA%\Anything`, `~/.cache/anything` or `~/Library/Caches/Anything`, registers a hotkey and tray icon, and opens files through the shell on request.

**Headless benchmark.** Only an ignored test, which times the walk, cache save/load and seven queries (`walk.rs:677-713`). It does not cover the MFT, and has no way to pass your own query:

```
$env:ANYTHING_BENCH_ROOT = "D:\"; cargo test --release bench_real_drive -- --ignored --nocapture
ANYTHING_BENCH_ROOT=/ cargo test --release bench_real_drive -- --ignored --nocapture
```

Neither needs admin or root. It writes and then deletes `anything-bench.idx` in the temp folder.

---

# Lessons

**Copy these ideas**
- Column layout with 32-bit sizes and times plus sparse overflow maps (A).
- Paged file-reference table instead of a hash map (A).
- Record the journal position, or arm the watcher, *before* scanning (A for USN, B for its watcher).
- Overlap one sequential reader with parallel MFT parsing (A).
- Bounded top-K with packed sort keys and exact hit counts (A).
- A minimal elevated helper that only reads volumes, with mutual process checks (B).
- Treat watcher events as hints and reconcile with the disk; treat overflow as a scheduled rescan (B).
- Fully validate the cache before trusting it (B).
- Per-client generation numbers for cancellation (B).

**Avoid these**
- A SYSTEM daemon that serves all users unfiltered and reads contents on their behalf (A).
- One global cancel flag, and reporting "cancelled" as "0 results" (A).
- Assuming `notify` alone is a macOS or Linux back end: persist FSEvents IDs, handle rescan flags, descend into new directories (A).
- A full path string map beside a compact index (A).
- Storing names twice and four permanent sort orders if memory matters (B).
- Quoting bytes per entry from a synthetic test (A).
- Hard-coded, undisclosed exclusions (A).
- Releasing on every push before tests have passed (A).

**Neither project has** fanotify, FSEvents resume, or permission-filtered results. Those are the open gaps for a new tool.

**Verdict.** Neither is a strong base for a cross-platform tool, though for different reasons. A has the right shape (daemon, CLI, GUI, USN resume) and a good core index, but its macOS and Linux support is a thin layer that cannot resume, its service has a serious cross-user exposure, and its least-tested code is where correctness matters most. Contributing would mean rewriting the watchers, IPC security and startup logic under a maintainer who ships every push. B is much better engineered and is credible to contribute to as a *Windows desktop app*, but its single-process design has no daemon, CLI, or macOS/Linux live updates, so adding them would change its foundations. Starting a new project, and studying A's data layout and B's reconciliation and privilege design, looks like the better choice. Because both are GPL-3.0, reusing their code would put a distributed tool under the GPL.
