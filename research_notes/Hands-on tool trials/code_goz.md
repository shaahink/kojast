# goz: source-code notes

Read at commit `5704a34c` (v0.9.0, Rust 2024 edition). Source reading only: nothing was built or run. Numbers marked "docs" are the project's own. Paths are relative to the repo; `core/`, `winfs/`, `daemon/`, `cli/`, `gui/` mean `crates/goz-<name>/src/`.

## 1. Architecture

- **`goz-core`**: index, query, USN/layout parsers and protocol; no `unsafe`, no OS calls. **`goz-winfs`**: thin Win32 wrappers. **`goz-daemon`** (`gozd.exe`), **`goz-cli`** (`goz.exe`), **`goz-gui`** (`Cargo.toml:3-9`).
- An elevated daemon or LocalSystem service owns the index. Unelevated clients use the pipe `\\.\pipe\goz-v1`: length-prefixed frames (`core/proto/frame.rs:1-30`), JSON requests, binary result pages (`core/proto/binary.rs:1-45`).
- One OS thread per volume builds, then tails (`daemon/tail.rs:140-197`). A supervisor rescans the volume list every 30 s and revives stalled volumes (`daemon/supervisor.rs:63-87`). Tokio serves only the pipe; queries run on `spawn_blocking` (`daemon/server.rs:152-163, 434`), with rayon for name scans and big sorts (`core/query/engine.rs:1096-1128`).
- Each volume is an `RwLock<VolumeIndex>` (`daemon/volume_state.rs:44-48`).
- Allocator: mimalloc below 64 KB, `VirtualAlloc` above, so freed large blocks return to the OS. Its comment claims idle private bytes fell from 585 to 494 MB (`daemon/alloc.rs:1-29`).

## 2. Index data layout

Struct-of-arrays, one entry per hard-link name (`core/index/store.rs:1082-1116`):

| Column | Bytes |
|---|---|
| `frn` u64 | 8 |
| `parent` u32, `name_id` u32 | 8 |
| `flags` u8 | 1 |
| `size` u64, `mtime` i64 | 16 |
| `next_link` (other hard links of the file) | 4 |
| same-name links: `next_same`, `prev_same` | 8 |
| child links: `first_child`, `next_child`, `prev_child` | 12 |
| **Total** | **57** |

Optional ctime/atime/recent-change (8 each) and attributes (packed to 2) cost nothing when off, the default (`store.rs:1104-1107`, `core/index/columns.rs:155-172`).

Added to that:

- **FRN map**: dense `Vec<u32>` by MFT record number, 4 B per record including free ones; a corrupt huge number falls back to a hash map instead of a huge allocation (`store.rs:1736-1776`).
- **Per distinct name**: 16 (raw + folded refs) + 4 refcount + 4 chain head + 8 name order and rank + a folder bit + an id-only hash table at 5 B/bucket; about 38-44 B (my arithmetic from `store.rs:107-150`).
- **Name bytes**: a folded copy always, a raw copy only when it differs (`store.rs:39, 334-347`; comment: 56% fold to themselves).
- **Folder child table**: ids only, keys rehashed from the columns (`core/index/volume.rs:380-394`; comment: 43 MB to 5 MB).

**Total: about 87 B/entry** in the docs' memory simulation (443 MB used, 5.1M entries). Live, docs give 494 MB committed for 4.85M, about **102 B/entry**, against about 82 for Everything 1.5. goz uses more memory than Everything, and its docs say so.

Paths are never stored. They are rebuilt by walking `parent`, capped at 4,096 hops with cycle detection (`volume.rs:58, 961-1003`); result pages memoise folder paths (`daemon/server.rs:1464`).

Growth is presized from the MFT record count, then by 1/16 rather than doubling (`store.rs:203-233`). Compaction runs above 25% garbage (`store.rs:503-506`). Known hole: arenas are assumed to stay under 2 GiB and "nothing enforces the bound" (`store.rs:23-27`).

## 3. Initial NTFS scan

- One `FSCTL_QUERY_FILE_LAYOUT` pass with 1 MiB buffers returns names, sizes and timestamps together (`daemon/bootstrap.rs:165-283`, `core/layout/parse.rs:79-82`). This is **not** raw `$MFT` parsing. Replacing an earlier two-pass scan cut 17.8 s to 12.2 s for 4.2M files (comment, `bootstrap.rs:171-180`).
- If that ioctl stops, `FSCTL_ENUM_USN_DATA` supplies the rest without sizes or dates (`bootstrap.rs:236-262`). A buffer that fails to parse fails the whole build (`:217`).
- Size is the unnamed `$DATA` stream's EndOfFile; dates come from BasicInformation (`parse.rs:500-579`).
- **Hard links**: one entry per non-DOS name, sharing an FRN (`volume.rs:568-626, 802-819`). **ADS**: skipped, not indexed. **Attribute lists, extension and deleted records**: goz has no code for them; the ioctl returns resolved files. **Reparse points**: ordinary entries, not followed. **Out-of-order parents**: placeholders until the parent arrives (`volume.rs:1470`).
- Fixed NTFS volumes only (`bootstrap.rs:67-69`). Volumes build in parallel; within one, reading, parsing and inserting share a thread.

## 4. Change tracking

- Polls `FSCTL_READ_USN_JOURNAL` every 50 ms when idle, 512 KiB buffer (`daemon/tail.rs:49-65, 234-288`). The cursor is captured **before** the scan, so changes made during it are replayed (`tail.rs:1049-1062`). Operations are idempotent (`core/usn/ops.rs`).
- **Nothing is persisted**: no cursor, journal ID or index. Every start is a full scan (`tail.rs:206-219`).
- Journal wrapped, deleted, inactive or corrupt, or reads failing for over 30 s: full rebuild while the old index keeps serving, flagged "rescanning"; three consecutive rescans at most (`tail.rs:67-91, 335-439, 948-967`). There is no explicit journal-ID comparison; a recreated journal shows up as a read error (`:407-416`).
- Folder rename or move edits one entry, since paths are derived (`volume.rs:1340-1408`), plus folder-size totals up the ancestors. Reused MFT slots are caught by comparing the full FRN (`volume.rs:1006-1009`).
- USN records carry no size, so each changed file is opened by ID and queried, serially, deduplicated per batch, outside the lock (`tail.rs:313-321, 895-941`; `winfs/file_stat.rs:50-114`).
- Buffer growth, compaction and order merges are prepared under an upgradable read and swapped under a short write lock (`tail.rs:649-730`; docs: longest hold 29 to 1.6 ms).

## 5. Query engine

- **Syntax**: AND, OR, NOT, groups, wildcards, `regex:`, `case:`, `path:`, `ext:`, `size:`, dates, `parent:`, `child:` and more (`docs/USAGE.md:98-143`). Limits: 256 terms, 8 regexes, depth 64 (`core/query/parse.rs:224-244`). `content:` is run by the client under the user's own account.
- **Folding**: lowercase, compatibility decomposition, accents dropped, special letters such as `ß` to `ss`, with an ASCII fast path (`core/fold.rs:1-50`). Applied once at index time. Case-sensitive queries get no prefilter.
- **Matching**: one SIMD `memmem` over the contiguous folded text of *distinct* names, using the longest guaranteed literal (`.dll` from `*.dll`). Hits become a name bitset, expanded through same-name chains (`engine.rs:86-102, 968-1045`). Parallel from 32,768 names (`:1084-1094, 1233-1298`). Unfiltered counts sum refcounts without touching entries.
- **Without a needle**, name tests run over distinct names first (`:167-172`); otherwise a single-threaded pass over all entries (`:2038-2065`).
- **Folder scope** walks child links, switching to the scan when that is estimated cheaper (`:1772-1807, 1860-1877`).
- **Sorting**: only name order is precomputed. Pages up to 10,000 rows use per-thread top-k (`:1581-1605`); larger ones sort 16-byte candidates, in parallel from 100k (`:3124-3155`).
- **Cancellation**: flag and 10 s budget checked every 256 items (`core/query/budget.rs:71`, `server.rs:130`), triggered when the client closes the pipe (`server.rs:563-599`).
- **Results**: 16-byte `{idx, frn}` refs, streamed in roughly 450 KB pages; paths are built per page and the FRN rechecked (`engine.rs:58-62`, `server.rs:648-934`).
- **Weak spots**: volumes are searched one after another (`server.rs:687`), and there is no result cache, so each scroll block re-runs the query.

## 6. Persistence

None for the index; only settings, in `%SystemRoot%\Logs\goz\gozd.ini` (`daemon/config.rs:61-65`). Docs: 30-32 s to a complete index on every start (4.85M entries) against 3.0 s for Everything. Queries work meanwhile, flagged incomplete.

## 7. Privilege and security

- The daemon needs admin; it opens volumes with `GENERIC_READ` (`winfs/volume.rs:210-230`).
- Pipe access: SYSTEM and Administrators full, Authenticated Users read/write but unable to create instances (`winfs/pipe_sd.rs:20-67`); remote clients rejected (`server.rs:322`).
- **Results are not filtered by the caller's permissions**: any local user can see every name, size and date. `docs/SECURITY.md` admits this.
- Clients refuse a pipe not owned by SYSTEM or Administrators (`winfs/pipe_trust.rs:35-94`). Config changes need an elevated token (`server.rs:479-487`).

## 8. GUI

Plain Win32 with an owner-data list view, so rows are fetched on demand: blocks of 1,024, at most four cached (`gui/model.rs:1-25`). Old rows stay until the first new block arrives. Queries run on a worker; stale ones get 200 ms, then the connection is dropped (`gui/client.rs:50-54`). The daemon pushes change notices. Docs: 5-6 MB private memory, one 5 MB exe.

## 9. Tests and benchmarks

- By grep, about 1,600 `#[test]` functions (core 523, gui 907). Property tests compare the engine with naive evaluators; golden tests replay recorded Everything 1.5 answers (`crates/goz-core/tests/everything_golden.rs:1-15`). I found no fuzz targets.
- `crates/goz-daemon/examples/memsim.rs` breaks memory down by component from a real listing.
- Docs, against Everything 1.5.0.1424b (7800X3D, 4.85M entries):

| Measure | goz | Everything |
|---|---|---|
| Committed, idle | 494 MB | 400 MB |
| Committed, peak | 848-866 MB | 698 MB |
| Start | 30-32 s | 3.0 s |
| `kernel32` | 24 ms | 68 ms |
| `*.dll` | 56 ms | 376 ms |
| `windows`, by size | 62 ms | 495 ms |

- **Fairness**: open about its losses, but query times are whole `goz.exe`/`es.exe` process runs, so they include process start and result transfer. They do not show engine or typing latency. Run counts differ, it is one machine, and no script or raw data is published.
- goz's low *resident* figure follows an explicit working-set trim (`daemon/run.rs:47-83`). Compare private bytes.

## 10. Safety skim

- **Network, telemetry, auto-update: none found.** No HTTP or TLS crates in `Cargo.lock`; URLs open only from user Help actions (`gui/actions.rs:34-35`).
- **Main concern: it permanently changes the USN journal.** Even `gozd scan` creates or enlarges the journal on every fixed NTFS volume, to volume size/4096 clamped to 64 MiB-1 GiB (`daemon/bootstrap.rs:26-32, 140, 305-309, 381-411`; "never shrinks", `winfs/journal.rs:81-98`). Uninstall does not undo it. Undoing it means deleting and recreating the journal, which disrupts other journal users.
- **`gozd install`** (optional): auto-start LocalSystem service, copy in `C:\Program Files\goz` (`daemon/service.rs:57-70, 110-173, 291-314`), and a log in `%SystemRoot%\Logs\goz` with no rotation that I saw (`:611-645`). The MSI also edits PATH and is unsigned.
- **GUI**: Run key, Explorer verb and `goz:` protocol are written to HKCU only when enabled (`gui/integration.rs:1-126`). An installed GUI silently removes its own older per-user version (`gui/old_install.rs:41-99`). Optional double-Ctrl installs a system-wide keyboard hook, only while on (`gui/dblctrl.rs:1-10`). Search history is saved as CSV in the data folder (`gui/history_file.rs`).
- **`unsafe`**: none in core or cli. Ioctl buffers are parsed in safe, bounds-checked code (`core/layout/parse.rs:366-421, 599-620`; `core/usn/record.rs:253-293`). I found no writes to volumes other than the journal change.

## 11. Running it for a benchmark

Untested. First, elevated, record the journal: `fsutil usn queryjournal C:` (repeat per fixed NTFS volume).

```powershell
cargo build --release

# A. One-shot, elevated: index, print timings, query, exit
.\target\release\gozd.exe scan "kernel32"

# B. Daemon without installing, elevated; Ctrl+C stops it
$env:RUST_LOG="info,gozd::query=debug"
.\target\release\gozd.exe run --console

# Then in a normal terminal
.\target\release\goz.exe --status        # wait until every volume is "live"
$env:GOZ_TIMING=1                        # timing on stderr
.\target\release\goz.exe -n 100 kernel32
.\target\release\goz.exe -n 100 -sort size windows
.\target\release\goz.exe -get-result-count ext:dll
.\target\release\goz.exe -path C:\ -n 100 report
```

- `scan` reports per-volume entries, scan seconds and query ms (`daemon/main.rs:57-60, 135-237`). `--status` reports private bytes and per-component memory (`cli/status.rs`).
- **No C:-only option found**: every fixed NTFS volume is indexed. `-path C:\` limits results, not memory. Compare bytes per entry.
- **No non-admin indexing.** Clients need no admin.
- **Cleanup**: console mode writes no index or log file. `gozd.ini` appears only after `goz --config set`. If installed: `gozd uninstall`, then delete `%SystemRoot%\Logs\goz` and `%APPDATA%\goz-gui`. The journal change stays.

## Where docs or comments disagree with code

- Comments say a larger journal lets a restart "replay instead of rescan" (`bootstrap.rs:288-296`, `cli/status.rs:38-39`). Nothing is saved, so it never does.
- `SECURITY.md` and the README describe raw MFT reads; the code uses the layout ioctl.
- `store.rs:1732` says the FRN map starts sparse; `volume.rs:1857-1865` makes it dense at once.
- `gui/client.rs:50-54` says abandoned searches finish; the server cancels them.

## 12. Lessons

**Copy this**

- Intern names, search only distinct ones, and share the raw copy when it equals the folded one (2, 5).
- Hash tables that hold ids only (2).
- Parent links instead of paths: one-entry folder renames (4).
- One layout-ioctl pass; capture the cursor before scanning (3, 4).
- Prepare growth and compaction off-lock; grow by 1/16; return big blocks to the OS (1, 2, 4).
- Small result refs, top-k pages, paths built only for rows sent (5).
- OS-free core, property tests against a naive evaluator, per-component memory in `--status` (1, 9).

**Avoid this**

- No saved snapshot or cursor: about 30 s per start (6).
- 24 B of links on every entry, though only folders use `first_child`. Try grouped child arrays, narrower sizes and dates, and not holding both an 8-byte FRN and a map (2).
- Silent, permanent journal growth (10).
- Showing every local user every filename (7).
- Quoting trimmed working set as memory use (9).
- Re-running the query per scroll block; searching volumes in sequence; one-at-a-time file stats (4, 5).
- NTFS assumptions in the core (FRN keys, `\` separators): macOS and Linux need an abstract file ID and change source from the start (1, 2).
