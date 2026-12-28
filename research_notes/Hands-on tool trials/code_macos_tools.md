# Code read: Cardinal and Lokii (macOS filename search, Rust, MIT)

**Method.** Static read only. Nothing was built or run, so there are no measurements here. Labels: **[computed]** = my arithmetic from struct definitions, **[README]** = author claim not confirmed in code, **[unverified]** = suspicion that needs a Mac.

**Versions.** Cardinal v0.1.23 (HEAD b3ab9da), Lokii v0.2.7 (HEAD 1f480bc).

**Path shorthand.** Cardinal paths are relative to its repo root; `tauri/` = `cardinal/src-tauri/src/`, `ui/` = `cardinal/src/`. Lokii paths are relative to `lokii-core/src/` unless they start with `Lokii/`, `scripts/` or `.github/`. A bare `:line` or repeated file name refers to the path cited just before; Cardinal's bare `cache.rs` and `query.rs` are in `search-cache/src/`.

## Headline comparison

| | Cardinal | Lokii |
|---|---|---|
| Default scope | Watch root (whole disk) minus ignores | Home folder only, with heavy excludes |
| Crawl API | `std::fs::read_dir` + rayon | `getattrlistbulk` via libc, readdir fallback |
| Metadata | Lazy after the first walk | Eager, same syscall as the name |
| FSEvents resume | Last event ID; no UUID, no sanity check | Event ID + scope fingerprint + ID sanity check; journal UUID for external volumes only |
| Dropped events | Rescan flagged but **not run** | Replay, subtree rescan or full reconcile |
| Index | ~44 B/entry + ~120 B/unique name [computed] | ~55-65 B/entry on disk, mmapped [computed] |
| Cancellation | Atomic version token | None in core; stale results dropped in Swift |
| UI | Tauri webview, virtual list | Native AppKit through UniFFI |

Take the macOS back end from Lokii and the query syntax from Cardinal.

---

# Cardinal

### 1. Architecture
- Main crates: `cardinal-sdk` (FSEvents), `fswalk`, `namepool`, `search-cache` (index and queries), `cardinal-syntax`, `slab-mmap`, plus the `lsf` and `was` CLIs. The Tauri app is outside the workspace. Needs nightly Rust (`namepool/src/lib.rs:1`).
- One process. The UI talks to the core by Tauri commands (`tauri/lib.rs:124-143`) and events.
- **One logic thread owns the whole index** and runs a crossbeam `select!` loop (`tauri/background.rs:304-420`). Searches, metadata fetches, FSEvents, rescans and cache writes all queue behind each other.
- Other threads: Tauri main, icon batcher, FSEvents GCD queue plus holder thread (`cardinal-sdk/src/event_stream.rs:100-111,189-195`), rayon.

### 2. Initial crawl
- Recursive `read_dir` with `par_bridge()` per directory (`fswalk/src/lib.rs:247-325`). Files get only `file_type()` on the first walk, because `need_metadata` is false (`tauri/background.rs:430`).
- Size and dates are fetched later, for visible rows (`search-cache/src/cache.rs:884-917`) or when a size/date filter runs (`search-cache/src/query.rs:1038`).
- It builds a full `Node` tree, then converts it to the slab (`cache.rs:236-262`), so both exist at peak.
- **Errors are swallowed:** a failed `read_dir` becomes an empty folder (`fswalk/src/lib.rs:305`). A permission denial is neither recorded nor shown.
- Firmlinks: handled by always ignoring `/System/Volumes/Data` (`tauri/lib.rs:41`, `tauri/commands.rs:196-201`).
- Default ignores include `/Volumes`, `~/Library/CloudStorage`, caches and `/private/var` (`ui/hooks/useIgnorePaths.ts:6-26`). External volumes are therefore off by default, and no per-volume logic exists.
- Placeholders: no `SF_DATALESS` check. Only the thumbnailer avoids cloud paths, by substring match (`tauri/background.rs:278-287`). The changelog (0.1.1) records a bug where thumbnails triggered iCloud downloads.
- Symlinks are not followed (`fswalk/src/lib.rs:269`). Bundles are ordinary folders. Non-UTF-8 names become lossy (`:275-279`).
- Full Disk Access is all-or-nothing: the UI checks through `tauri-plugin-macos-permissions` (`ui/hooks/useFullDiskAccessPermission.ts:24`) and the backend waits for `start_logic` (`tauri/lib.rs:342-364`).

### 3. FSEvents
- `objc2-core-services` bindings; flags `NoDefer | FileEvents | WatchRoot` (`cardinal-sdk/src/event_stream.rs:91-93`); latency 0.1 s (`tauri/lib.rs:42`).
- The event ID is captured **before** the walk (`cache.rs:264`), persisted, and used to restart the stream (`tauri/lib.rs:292-299`). This ordering is right: events during the walk are replayed.
- No volume UUID is stored, and nothing checks that the saved ID is not ahead of the system's current ID.
- `HistoryDone` and `EventIdsWrapped` are both no-ops (`cardinal-sdk/src/event_flag.rs:72-73`). `MustScanSubDirs`, `UserDropped` and `KernelDropped` are never inspected; the event path is just rescanned.
- **Main defect:** a root-level event or `RootChanged` returns `HandleFSEError::Rescan`, but the caller only logs it and updates a counter (`tauri/background.rs:241-250`). The event ID is still advanced (`cache.rs:943-949`), so a restart does not recover the lost changes. The user must rescan by hand. `doc/inner/background-event-loop.md` confirms it.
- No rename pairing. Each path is stat-ed; if missing the subtree is removed, if present it is **removed and fully rewalked** (`cache.rs:678-714`).
- Good idea: `scan_paths` reduces a batch to a minimal set of ancestors (`cache.rs:1000-1052`). A code comment records 173,034 of 415,449 events skipped.
- [unverified] `EventStream::spawn(self)` copies the raw pointer, then `self` drops and calls `FSEventStreamRelease` (`event_stream.rs:30-36,100-111`). Do not copy this ownership pattern.

### 4. Index layout
- `SlabNode`: name pointer 8 + length 4 + parent 4 + children `ThinVec` pointer 8 + packed state/type/size 8 + ctime 4 + mtime 4 = **40 B** (`search-cache/src/slab_node.rs:11-18,99-104,164-170`) [computed; no `size_of` assertion exists]. Add 4 B for the entry's slot in its parent's list and ~16 B per non-empty folder.
- The slab lives in an mmapped temp file, so the OS can page it out (`slab-mmap/src/lib.rs:14-101`).
- Names are interned in a global `Mutex<BTreeSet<Box<str>>>` that never frees (`namepool/src/lib.rs:8-59`). A second `BTreeMap<&str, ThinVec<SlabIndex>>` maps name to nodes (`search-cache/src/name_index.rs:66`).
- [computed estimate] ~120 B per unique name across both trees, so **~105 B/entry if half the names are unique**.

### 5. Query engine
- `cardinal-syntax` is a zero-dependency parser with Everything-like grammar: space = AND, `|`/OR, `!`/NOT, `<>` and `()` groups, OR binding tighter than AND, quotes, wildcards, `regex:`, `ext:`, `file:`/`folder:`, `parent:`, `infolder:`, `nosubfolders:`, type macros (`audio:`, `doc:`...), `size:`, `dm:`/`dc:`, `content:`, `tag:`.
- Parsed but not evaluated: `da:`/`dr:`, `attrib:`, the `dupe` family, media tags.
- Slashes add anchoring: `/x` prefix, `x/` suffix, `/x/` exact.
- Matching is a single-threaded linear scan over unique names under the pool mutex (`namepool/src/lib.rs:61-138`). Case-insensitive search compiles to a regex per term (`query-segmentation`, `search-cache/src/segment.rs:83-102`).
- AND evaluates every term as a full set, then intersects (`query.rs:44-78,154-159`), so one common term makes the whole query slow.
- NFC/NFD: runs a second query in the other normal form (`cache.rs:512-541`).
- Cancellation: a global atomic version, polled every 65,536 items (`search-cancel/src/lib.rs:4-61`).
- UI boundary: `search` returns **every matching index as JSON** (`tauri/commands.rs:285-332`); an empty query returns the whole index (`cache.rs:320`). A virtual list then fetches rows lazily and drops stale versions (`ui/hooks/useDataLoader.ts:89-150`).
- Sorting posts the full index list back to Rust and lstats everything (`tauri/commands.rs:370-391`, `tauri/sort.rs:31-53`); disabled above 20,000 results by default.
- Typing debounce is 300 ms (`ui/constants/index.ts`), which is not "instant".

### 6. Persistence
- postcard + zstd level 6, temp file then rename, no fsync (`search-cache/src/persistent.rs:15-73`). Fully decoded at start.
- Any change of version, root, ignore or include paths discards the cache and forces a full walk (`cache.rs:135-197`).
- Written on quit, shortly after losing focus, or 5 minutes after the last search (`tauri/background.rs:189-208,566-618`), on the logic thread.

### 7. Signing
Ad-hoc identity `-`, minimum macOS 12, no notarization in CI, no privileged helper. `Entitlements.plist` enables the app sandbox, but `tauri.conf.json` does not reference it.

### 8. Tests and benchmarks
Good unit suites (parser, tags, size filters, incremental events). Criterion benches run on macOS CI (`rust-ci.yml:92`), but **no results are stored**. The only numbers are the event-skip comment and a changelog claim of "30% lower memory usage" (0.1.13).

### 9. Known weaknesses
Unrecovered dropped events; silent permission gaps; stop-the-world logic thread; reused slab slots can make a stale row point at another file (acknowledged in `ui/hooks/useDataLoader.ts:37-38`); cancelling a manual rescan leaves the watcher as a no-op (`tauri/background.rs:499-501`).

---

# Lokii

### 1. Architecture
- `lokii-core` (Rust static library) linked into a Swift/AppKit menu-bar app through UniFFI. One process.
- The `lokii` CLI queries the running app over a Unix socket, `~/.config/lokii/query.sock`, mode 0600, refusing symlinked paths (`query_server.rs:162-227`).
- Threads: a watcher service (`watcher/mod.rs:352`), scan workers with one index writer, a dedicated rayon search pool, four volume workers (`volume_manager/mod.rs:86`), and one stream thread per external volume.

### 2. Initial crawl
- Declares `getattrlistbulk` itself (`scanner/macos_bulk.rs:43-51`). One call returns names, type, creation time, mtime, flags and data length (`:160-169`) into a 64 KiB buffer (`scanner/primary.rs:220`).
- Falls back to readdir + stat if the first batch gives ENOTSUP/EOPNOTSUPP/EINVAL (`macos_bulk.rs:199-205`). Handles EINTR, per-entry errors and bounds checks, and opens non-root folders with `O_NOFOLLOW` (`:138-142`).
- 2-8 workers share a LIFO folder queue and send per-folder batches through a bounded channel (64) to one writer (`scanner/primary.rs:186-191,368-403`). No intermediate tree, so no double peak.
- **Placeholders, two layers:** each scan thread calls `setiopolicy_np` to disable materialisation (`scanner/mod.rs:128-143`), and folders with `SF_DATALESS` are indexed but not entered (`scanner/primary.rs:286-290`).
- **Scope is narrow by default:** only `~`, no hidden files, and excludes such as `~/Library`, `node_modules`, `.git`, `build`, `bin`, `tmp`, `vendor` (`config.rs:319-386`). Read its speed claims with that in mind.
- Bundles: iWork documents, photo libraries and similar are indexed as one item and not entered (`filter/mod.rs:138-162,537-545`). `.app` gets the same treatment only for the automatically added application roots.
- Firmlinks: mostly avoided by scope; `/System/Volumes/*` is skipped as a volume (`volumes.rs:607-608`), protected paths are also expanded to their `/System/Volumes/Data` alias (`platform/permissions.rs:293-335`), and roots are deduplicated (`scanner/mod.rs:271-305`).
- Other volumes get their own index shards. Disconnect errors are classified (`scanner/mod.rs:330-376`) so an unplugged disk is not read as "all files deleted".
- Permission: probes by opening `TCC.db`; PermissionDenied means no Full Disk Access (`permissions.rs:351-356`). Without it, about 30 protected paths are skipped to avoid prompts (`:230-272`) and the rest still works. Newly granted folders are scanned incrementally.
- Per-folder status uses the **private** `TCCAccessPreflight` through dlopen (`:358-420`), which may break in any macOS release.

### 3. FSEvents
- `fsevent-sys` plus its own externs. Flags `FileEvents | NoDefer | UseCFTypes | UseExtendedData`, latency 0.05 s (`platform/fsevents.rs:358-379`). Extended data gives the **inode** with each event.
- `WatchRoot` is added only when the estimated descriptor cost is 64 or less, because it opens one per path component and GUI apps start with a soft limit of 256 (`:67-71,226-244`). It retries without it on failure.
- External volumes use device-relative streams (`:388-457`). Network volumes use a slower, since-now stream (`:459-510`).
- Dropping a stream drains its queue before release (`:286-297`).
- **Resume, primary index:** checkpoint = `{event_id, fingerprint}`, where the fingerprint covers config and permission state (`primary/cache.rs:23-30`). It replays only if `event_id <= current`, otherwise it does a full reconcile (`watcher/service.rs:261-268,349-354`). The journal UUID is **not** checked here, so a journal reset that left a plausible ID would go unnoticed.
- **Resume, external volumes:** needs a matching `FSEventsCopyUUIDForDevice` and a valid ID (`volume_manager/stream.rs:54-72`). On mismatch, APFS/HFS+ volumes ask the user to confirm a rescan; ExFAT-type volumes silently continue from now, so offline changes are missed until a rescan (`:83-94`). It polls for the UUID after mount, since `fseventsd` may lag the mount (`:97-132`).

| Signal | Response (`watcher/service.rs:134-177`) |
|---|---|
| `EventIdsWrapped` | Full reconcile |
| `MustScanSubDirs`, user drop only | Freeze checkpoint, replay from last applied ID, up to 3 times |
| `MustScanSubDirs`, otherwise | Rescan subtree; full if it covers a root |
| Root gone / root replaced | Delete subtree / rescan it and reopen the stream |
| Over 200,000 paths in replay | Full reconcile (`watcher/batch.rs:170-171`) |

- The applied ID advances only when the batch is flushed and not frozen (`service.rs:632-634`). This is the invariant Cardinal lacks.
- **Rename pairing by inode:** exactly one old and one new path for a folder inode allows an in-place rename; anything ambiguous falls back to a rescan (`watcher/batch.rs:210-265`).
- Everything else follows disk state, not event semantics (`:173-201`). One gap: this path uses `std::fs::metadata`, which follows symlinks, and treats **any** error as deletion. The crawl does not follow symlinks, so a dangling link could be indexed and later dropped [unverified].
- Three debounce tiers (`platform/event_session.rs:14-61`): 15 ms for small edits; 500 ms quiet/2 s maximum for bursts; 5 s/60 s for noisy folders.

### 4. Index layout
- Building in heap: 40 B `CompactRecord` (`compact_index/record.rs:5-16`), a unique-name pool, and a folder tree of 24 B nodes (`dir_tree.rs:19-29`).
- On disk (v7), columnar: **20-24 B/record** = 8 B packed hot word (12 B if wide) + size, mtime, created at 4 B each, with overflow tables (`v7_format/writer.rs:92-96,150-164`).
- Per unique name: ~45-50 B of offsets, static metadata and signature planes, plus the name bytes (`writer.rs:165-199`).
- [computed estimate] **~55-65 B/entry at 50% unique names**, mostly clean, evictable file-backed pages. [README] claims ~6 MB idle RSS at 4M entries.
- Duplication: folder names are stored as names and as path segments.

### 5. Query engine
- Each unique name has a **128-bit signature** (letters, digits, symbols, bigram buckets; `string_pool.rs:3-16`), stored as bit planes and tested rarest-first (`compact_index/record.rs:381-441`). Names are pre-ranked, so a top-K query can stop early.
- Zones of 1,024 records keep min/max size and mtime for skipping (`record.rs:132-148`).
- The pool is sized to performance cores, 2-12 threads. It probes the first 4,096 names on the calling thread and goes parallel above 16,384 (`search/pool.rs:6-69`).
- Modes: substring, wildcard, regex (length and size capped), fuzzy, full path, pinyin. Filters: `ext:`, `type:`, `size:`, `mtime:`, `in:`, `|`, `!`, quotes. Not Everything-compatible.
- No cancellation in the core. Swift debounces by 16 ms, stamps a generation and discards stale responses (`Lokii/Lokii/Core/SearchSession.swift:56,614-653`). Superseded searches still run to completion.
- Results are full structs, capped: default from config (500 fallback in Swift), at most 10,000 or the configured value for overrides, plus one probe row for `has_more` (`ffi/mod.rs:590-659`).

### 6. Persistence
- `~/.config/lokii/index.cache`: uncompressed, aligned sections, zero-copy mmap, so search works immediately while replay runs behind it. Bounds are validated; the checksum covers **only header and table of contents**, not data (`v7_format/reader.rs:40-101`).
- Live changes go to an in-memory delta plus a tombstone bitmap over the read-only map, folded back when large (`compact_index/mmap_v7.rs:6-9,57-72`).
- Saving: temp file, `sync_data`, recheck, atomic rename, remap (`primary/store_persist.rs:1-74`).
- Config changes are diffed into no-op, prune, incremental or full rebuild (`watcher/service.rs:271-333`).

### 7. Signing
- Not sandboxed; no privileged helper; Sparkle updates.
- Developer ID, hardened runtime and `notarytool` run only if CI secrets are set (`scripts/build.sh:304-398`); otherwise it is ad hoc. I cannot tell from code which applies to published builds.
- Useful trick: ad-hoc builds pin a designated requirement to the bundle ID, so that updates do not lose Full Disk Access (`scripts/build.sh:329-337`). The trade-off is that any ad-hoc binary with that ID satisfies it.

### 8. Tests and benchmarks
Very large suite, including mmap-versus-heap equivalence, upgrade fixtures and cold-start smoke tests. A nightly job benchmarks search on 50,000 synthetic entries (`.github/workflows/regression-nightly.yml`), but the output goes to the CI summary; **no results are in the repo**. "Sub-millisecond to single-digit ms" is [README] only.

### 9. Known weaknesses
No UUID check on the primary index; private TCC API; data sections not checksummed; no core cancellation; high complexity. `shortcut:` comments mark limits the author chose and has not tuned: the 200,000-path replay cut-off, and four volume workers that hung disks can occupy.

---

# 10. Lessons

### Copy this
1. **`getattrlistbulk` with a readdir fallback.** Names and metadata in one call removes the need for Cardinal's lazy stats and makes size/date sort cheap.
2. **Both placeholder guards:** the I/O policy and the `SF_DATALESS` check.
3. **Capture the event ID before the crawl; advance it only after changes are applied.**
4. **Lokii's gap table** (section 3), as the specification for dropped events.
5. **Inode-paired folder renames**, falling back to a rescan when ambiguous.
6. **Read-only mmap base + delta + tombstones.** Instant start and evictable memory. Also platform-neutral.
7. **Signature prefilter over unique names**, with ranked early stop.
8. **Cardinal's version-token cancellation**, polled in chunks, combined with Lokii's 16 ms debounce.
9. **Work without Full Disk Access**, and show what is missing.
10. **Tiered debounce**, so `node_modules` churn does not delay a single rename.

### Avoid this
1. Logging a rescan request and moving the checkpoint past it (Cardinal).
2. Turning read errors into empty folders. Store a "denied/incomplete" state per folder.
3. One thread for search, updates and saving.
4. Sending every result ID over JSON to a webview. Keep the result set in Rust and request windows by offset.
5. Throwing the index away whenever an ignore rule changes.
6. Using reusable slot numbers as result IDs without a generation counter.
7. Private TCC calls as a hard dependency.
8. Trusting an event ID without the journal UUID. **Neither tool does this fully for the boot volume;** store the UUID per volume from day one.

### Reusable MIT modules

| Module | What it does | Self-contained? |
|---|---|---|
| Cardinal `cardinal-syntax/` (2,084 lines) | Everything-like query parser to AST | **Yes**, zero dependencies. Best direct reuse |
| Cardinal `search-cancel/` (174) | Version-token cancellation | Yes, zero dependencies |
| Cardinal `query-segmentation/` (277) | Slash-anchored path segments | Yes, zero dependencies |
| Cardinal `slab-mmap/` (349 + helpers) | File-backed slab | Mostly: memmap2, tempfile, serde |
| Lokii `scanner/macos_bulk.rs` (403) | `getattrlistbulk` reader | Nearly: libc and one small error type. **Best macOS reuse** |
| Lokii `platform/fsevents.rs` (949) + `cf_guard.rs` (40) | Streams, extended data, UUID, safe teardown | Nearly: fsevent-sys, libc, one path helper |
| Lokii `platform/event_session.rs` (641) | Tiered debounce batcher | Depends on the watcher's `Change` type |
| Lokii `watcher/batch.rs` (265) | Rename pairing, replay batches | Partly: copy the algorithm |
| Lokii `v7_format/` (~2,400) | Columnar mmap index | Coupled to index types: use as a design reference |

Lokii's modules sit inside one crate, so copy the files and keep the MIT notice. Cardinal's helper crates are usable as crates, but most lack a `license` field of their own; the root `LICENSE` is MIT.

### Check on a real Mac before relying on this
- Crawl time for `getattrlistbulk` against `read_dir` on the same volume; neither repo records it.
- Which volume UUID and event-ID behaviour applies to the boot volume's system/data pair.
- Which events a folder rename produces, and whether both halves always arrive in one batch.
- Real resident memory for both index designs.
