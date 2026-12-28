# Linux filename-search tools: what the source shows

Read on 2026-12-28 for the Linux back end of a Rust "Everything"-style tool.

| Tool | Version / commit | Language, licence |
|---|---|---|
| FSearch | 0.3.3, 5f96b39 | C/GTK3, GPL-2.0 |
| Kerything | 2.10.0, d2d9bb7 | C++/Qt 6, GPL-3.0 |
| EverythingX | 1.3.0, ee4903a | Go, MIT |

**Method.** Source reading only. Nothing was built or run, so there are no measured timings here, and section 9 is untested. Citations are relative to each repo. **[calc]** is my arithmetic, **[inf]** is inference, and **[kernel]** is general Linux knowledge not found in these repos. FSearch and Kerything are GPL: reuse the ideas, not the code.

## Summary

| | FSearch | Kerything | EverythingX |
|---|---|---|---|
| Shape | One GUI process, no root | Root scanner daemon + GUI that owns the index | Root daemon writing SQLite + GUI/CLI readers |
| Bytes per entry (20-char name) [calc] | ~104 RAM | ~135-150 RAM | ~400-450 disk |
| First scan | readdir + stat, one thread | Raw ext4 through libext2fs, parallel | Go `WalkDir`, one thread, no stat |
| Live changes | fanotify mark per directory, then inotify | fanotify mark per filesystem | fanotify mark per filesystem |
| Queue overflow | Not handled | Marked stale, user presses F5 | Automatic full rescan |
| After downtime | Full rescan of monitored folders | Full rescan by default | **Nothing at startup** |

None of the three has a cheap catch-up: the clearest gap for a new tool.

## 1. Architecture

**FSearch.** One GTK process. A database worker thread takes queued work objects and replies with GObject signals (`src/fsearch_database.c:1313-1316`). Each index store adds a monitor thread, a worker thread and a pool of one thread per core (`src/fsearch_database_index_store.c:664-673`).

**Kerything.** `kerythingd` (root) scans and watches but keeps no index. The Qt GUI holds the index, search and saved files.
- IPC is a framed protocol over `/run/kerythingd/kerythingd.sock` (`shared/Protocol.h:21-52`), with results sent in ~4 MB chunks (`kerythingd/ClientConnection.cpp:335-376`).
- systemd socket activation starts it (`kerythingd/Server.cpp:203-290`). It exits 30 s after the last client leaves (`Server.cpp:27, 431-462`), so **nothing is tracked while the GUI is closed**.

**EverythingX.** `everythingxd` (root) runs an event reader, a database writer, a moved-folder walker and a two-hourly timer (`cmd/service/main_linux.go:682-794`). There is no query IPC: the GUI and the `ev` CLI open the SQLite file read-only (`internal/ffdb/ffdb.go:72-86`).

## 2. Index layout

**FSearch.** Each entry is its own `calloc` (`src/fsearch_database_entry.c:865-866`): 8 B parent pointer, 4 B attribute flags, 2 B flags, 2 B name length, inline name, then 8 B size and 8 B mtime (`entry.c:23-39`).
- File = 33+n bytes, folder = 41+n. For n=20 glibc rounds a file to 64 B [calc].
- Five pre-sorted orders (name, path, size, mtime, extension; `index_store.c:867-889`) cost 8 B per entry each, so 40 B. Total ~104 B [calc].
- Arrays are chunked at about 2,048 pointers, so an insert moves one chunk. Names are stored once; paths come from walking parents (`entry.c:46-63`).
- Folder sizes are recursive totals, so one file change re-sorts every ancestor (`src/fsearch_database_index.c:492-506`).

**Kerything.** A packed 43 B record: inode u64, parent inode u64, parent record u32, size u64, mtime u64, name offset u32, name length u16, flags u8 (`shared/FileRecord.h:7-18`). Btrfs adds 16 B (`:35-38`). The GUI adds (`kerything/IndexController.h:481-519`):
- a string pool (n bytes), plus a lowercase copy only for names containing uppercase ASCII, with a u32 offset per record;
- inode-to-record references (8 B) and a compressed child index (~8 B);
- extension buckets, a tombstone bitset, and trigram and bigram postings as varint deltas.

Fixed part ~87 B for n=20, and postings add roughly 50-65 B [calc, estimate]. The parent is stored twice. Records are physically sorted by lowercase name (`IndexController.h:1895-1948`), so record number doubles as name rank.

**EverythingX.** Table `files(filename, fullpath UNIQUE, event_id, object_type, search_name)` (`ffdb.go:90`), a covering index that repeats name, search name and path, and an FTS5 trigram index (`internal/ffdb/searchname.go:55-70`).
- The full path is stored three times and the name four times, before the trigram index.
- For an 80-char path: table ~130 B, unique index ~90 B, covering index ~130 B, trigram ~50 B or more, plus page slack [calc].
- Size and mtime are **not indexed**. The GUI stats each result (`cmd/everythingx/ui.go:177`).

## 3. Initial scan

**FSearch** (`src/fsearch_database_scan.c:141-225`). Recursive `opendir`/`readdir` with `fstatat` on every entry, on one thread.
- Other mounts are crossed unless `one_file_system` is set (default false, `src/fsearch_config.c:180`).
- **Good:** the watch is added before the folder is read (`scan.c:97, 213-216`), so no change falls between the two.

**Kerything, ext4** (`kerythingd/scanners/Ext4ScannerEngine.cpp`). It opens the block device read-only through **libext2fs** (`:1391`), not its own parser.
1. Read the inode tables in order with an inode scan and a 4,096-block buffer, keeping size, mtime and type for used inodes (`:486-592`).
2. Iterate the blocks of each directory inode to get names and parents (`:1653-1902`), then join them to pass 1.

- Pass 1 uses up to 8 workers, only on large non-rotational disks (1M+ inode slots, `:67-72`). Pass 2 uses up to 16.
- **Privilege:** root, to read the block device.
- **Live-mount consistency:** it calls `syncfs()` first and ignores the result (`kerythingd/ScannerHelper.cpp:113-184, 307-308`). There is no freeze, snapshot, journal replay or repair pass. Names without a matching inode are skipped. An inode-scan error aborts the scan; a directory error only skips that directory (`:528-533, 1723-1730`).
- **Events during the scan are lost.** On a first scan the watch is requested only after scanning, sorting and gram building finish (`kerything/AppController.cpp:460-484`). On a refresh the old index is cleared first (`kerything/IndexController.cpp:3409-3441`), and live batches arriving meanwhile are dropped as "missing device" (`:3908-3918`). That counter is not part of the health check, so the index is not marked stale (`AppController.cpp:733-736`).

**Kerything, other filesystems** (`ScannerHelper.cpp:263-408`). NTFS uses a raw MFT scan. Btrfs uses `BTRFS_IOC_TREE_SEARCH_V2` on a mounted filesystem (`BtrfsScannerEngine.cpp:722-769`). Everything else, including ext2/3, XFS and F2FS, uses single-threaded `getdents64` with a 256 KB buffer plus `fstatat`, staying on one device and skipping nested mounts (`GenericMountedScannerEngine.cpp:201-245, 372-502`).

**EverythingX** (`cmd/service/common.go:500-569`). `filepath.WalkDir`, which takes the type from the directory entry and avoids a stat. `/home` goes first (`:341-357`). It crosses mounts. Without its config file, not even `/proc` is excluded (`:118`).

## 4. Live tracking

**FSearch.**
- fanotify with `FAN_REPORT_DFID_NAME` and **one inode mark per directory** (`src/fsearch_folder_monitor_fanotify.c:275, 322-377`), not a filesystem mark. This form works without `CAP_SYS_ADMIN` from kernel 5.13 [kernel].
- The event's fsid and file handle are looked up in a hash table filled at watch time, so the privileged `open_by_handle_at` is never needed. This suits unprivileged use.
- inotify is the per-folder fallback (`scan.c:36-55`). Reaching the watch limit only logs a debug line and flags the folder (`src/fsearch_folder_monitor_inotify.c:190-195`).
- **Overflow is ignored** in both. The fanotify reader asserts that every event has a name record (`fanotify.c:147-156`). An overflow event carries none, so it may abort the program [inf].
- Events are drained once a second (`index_store.c:674-677`).
- A directory rename is delete + create + **rescan of the whole subtree** (`index.c:685-693, 793-808`).

**Kerything.**
- One `FAN_MARK_FILESYSTEM` per device, reporting both object and parent handles (`kerythingd/FanotifyWatcher.cpp:197-249`). No `FAN_RENAME`, no `FAN_UNLIMITED_QUEUE`, no inotify fallback, and `fuseblk` is refused (`LiveUpdateManager.cpp:781`).
- Handles are resolved with `open_by_handle_at` and `fstat` (`FanotifyHandleResolver.cpp:71-192`). Events carry **inode numbers, not paths**, so renaming a directory changes one record.
- Batches flush after 500 ms or 4,096 events (`FanotifyWatcher.cpp:19-20`), coalesced per inode (`LiveUpdateManager.cpp:562-635`).
- Overflow clears pending events and reports "needs rescan" (`FanotifyWatcher.cpp:368-383`). The user must press F5.
- Btrfs subvolumes reject the mark, so it privately mounts the top-level subvolume (`LiveUpdateManager.cpp:815-873`).

**EverythingX.**
- One filesystem mark per real filesystem (`main_linux.go:307-363`), with only create, delete, move and directory flags (`:711`).
- Parent handle, `open_by_handle_at`, then `readlink /proc/self/fd` gives the path (`:237-268`).
- Mounts are read only at startup or after a read error, so **later mounts are not watched**. `tmpfs`, `overlay` and `squashfs` are skipped (`:296-302`).
- Overflow starts a background full rescan, and an overflow during that rescan queues exactly one more (`:645-680`). This is the best overflow handling of the three.
- A moved directory is re-walked (`:607-643`).
- Writes are batched for up to 10 s (`common.go:222-255`), so new files appear late.

## 5. Catch-up after downtime

**FSearch.** Loads the old database, which is searchable at once, then fully rescans every *monitored* include, and any other whose schedule is due (`src/fsearch_database_rescan_manager.c:277-328`). The new index is built beside the old one and swapped in (`index_store.c:956-1000`).

**Kerything.** `refreshOnStartup` defaults to true (`kerything/Preferences.h:33`), so a full rescan runs even when a saved index exists (`AppController.cpp:2547-2559`). The refresh clears the loaded index first, so that device has no results meanwhile. With it off, changes made meanwhile are not looked for.

**EverythingX.** A full scan runs only when the database file is new (`main_linux.go:699-702`). On restart, changes made while the daemon was down are not looked for.
- `/home` is repaired at the first two-hour tick (`:783-790`). Everything else waits for an overflow or a manual `SIGUSR1` (`:477-480`).
- Shutdown closes the database without flushing the writer's queue (`:445-455`), losing up to 10 s of events.
- The first scan finishes *before* the watch is set (`:699-712`), leaving a gap as long as the scan.
- If the first scan is interrupted, the file already exists, so with the default scope the next start neither rescans nor warns (`common.go:453-465`) [inf].

## 6. Query engine

**FSearch.** AND/OR/NOT, wildcards, PCRE2 regex, and functions such as `size:`, `dm:`, `ext:`, `parent:`, `depth:` and `childcount:` (`src/fsearch_query_parser.c:93-122`).
- It is a **linear scan with no text index**. Threads claim 2,048-entry chunks through an atomic counter, and per-chunk results are joined in order, so output is already sorted (`index_store.c:232-262, 1212-1261`).
- Re-sorting marks the matches and walks another pre-sorted array. The UI fetches rows by index as they become visible.

**Kerything.** Candidates come from trigrams, bigrams (2-byte terms) or extension buckets, intersected smallest first, then checked against the full query (`IndexController.cpp:8329-8532`).
- One-character queries fall back to a one-thread linear scan (`:8513-8521`). Regex uses RE2; case folding is ASCII only.
- Results are sorted at query time (`:9033-9090`).
- Live additions go to small delta indexes, rebuilt at 100k entries and 10% of the main index (`:6525-6571`).

**EverythingX.** Terms of 3+ characters use FTS5 trigrams. **Shorter terms match prefixes only** (`ffdb.go:363-389`), so results change meaning at the third character. It has globs but no boolean operators, regex or size/date filters. Names are NFKC-normalised (`searchname.go:17`).

## 7. Persistence

**FSearch.** `fsearch.db` v6: names delta-encoded against the previous name, u32 parents, about 24 B plus the name suffix per entry, plus u32 sort orders and a checksum (`src/fsearch_database_file.c:28-31, 646-757`). It is saved on quit. It writes a temp file, **unlinks the old file, then renames** with no fsync (`:1093-1103`), so a crash can leave no database.

**Kerything.** One `.kix` per device: raw vector dumps with no checksum, written atomically (`kerything/IndexPersistenceManager.cpp:17-18, 159-230`). Text indexes are **rebuilt on every load**.

**EverythingX.** SQLite in WAL mode with `synchronous=NORMAL` (`ffdb.go:101-120`). No load step, but the most disk and write work.

## 8. Privilege and security

**FSearch.** Runs as the user and sees only what the user can read.

**Kerything.** The socket is `root:kerything` 0660 (`Server.cpp:153-201`). Any group member receives metadata for the **whole filesystem**, including other users' homes. I found no caller check or per-user filtering, and live batches go to every client (`Server.cpp:531-545`).

**EverythingX.** The directory is created 0755 (`common.go:184`) and nothing restricts the database file, so with a usual umask **every local user can read every indexed path** [inf]. The unit runs as root with no hardening (`cmd/service/everythingxd.service`).

## 9. Headless benchmark in Docker (Ubuntu 24.04, untested)

Use a real ext4 or XFS volume mounted at `/data`, not the overlay root.

**EverythingX: easiest, fully headless.** Needs `gcc git` and Go 1.27.4 from the official tarball (`go.mod`).

```
docker run -it --cap-add SYS_ADMIN --cap-add DAC_READ_SEARCH -v /path/on/ext4:/data IMAGE
go build -tags fts5 -o everythingxd ./cmd/service
go build -tags fts5 -o ev ./cmd/cli
./everythingxd --monitor_path /data --db_path /work/benchmark.db   # stays running
time ./ev -d /work/benchmark.db term
```

- Do not use `--monitor_path /` on an overlay root: it exits if no filesystem can be watched (`main_linux.go:430-435`).
- The log prints "Scan complete ... Elapsed time", but that covers the walk, not the last writes. Poll the row count until it stops rising.
- `ev` has no limit and prints every match. For query-only times, run `tools/benchmark-db -no-db` in the folder holding `benchmark.db`; it prints min, median and max, with fixed search terms.

**FSearch: indexing is headless, queries are not.** Packages (`debian/control`): `build-essential meson ninja-build pkgconf appstream itstool libtool libglib2.0-dev libgtk-3-dev libicu-dev libpcre2-dev libxml2-utils`.

```
docker run -it --security-opt seccomp=unconfined -v /path/on/ext4:/data IMAGE
meson setup build && ninja -C build
# ~/.config/fsearch/fsearch.conf
[Database]
folder_1_path=/data
folder_1_active=true
folder_1_monitor=false
# then
mkdir -p ~/.local/share/fsearch
fsearch -u
```

- `-u` runs before any GUI starts and prints "database update finished successfully in N seconds" (`src/fsearch.c:739-795`). It prints this even on failure; check the exit code.
- Configure inside `docker run`, not `docker build`: Meson *executes* a fanotify probe and drops fanotify if it fails (`meson.build:37-55`).
- Queries: either a small C harness on `libfsearch_core`, copying the flow of `src/tests/test_database.c` (blocking rescan, queue search, wait for the signal), or the GUI under Xvfb with `G_MESSAGES_DEBUG=all`, which logs milliseconds per search (`index_store.c:1322`).

**Kerything: hardest.** No CLI, tests or benchmark. Start from `packaging/podman/ubuntu-deb/Containerfile`, which has the full package list, GCC 14 and CMake 4.2.0 through pip.

```
docker run -it --privileged IMAGE
cmake -B build -G Ninja -DKERYTHING_WITH_KF6=OFF -DKERYTHING_ENABLE_LOGGING=ON && cmake --build build
groupadd kerything
truncate -s 20G /img && mkfs.ext4 /img && L=$(losetup -f --show /img) && mount $L /data
mkdir -p /dev/disk/by-uuid && ln -s $L /dev/disk/by-uuid/$(blkid -s UUID -o value $L)
kerythingd &    # then the GUI under xvfb-run
```

- Fill `/data` before scanning. The symlink is needed because devices are listed only from `/dev/disk/by-*` (`kerythingd/BlockDeviceHelper.cpp:374-378`).
- The first run opens a modal device picker (`AppController.cpp:2476-2494`), so script it with `xdotool` or pre-seed the settings.
- With logging on, scan phases are timed, and searches of 10 ms or more print a breakdown (`IndexController.cpp:8544-8559`).
- To time only the scan, a small socket client sending `ScanDevice` avoids the GUI.

## 10. Lessons for the Rust design

### Copy this

1. **Watch first, then read** (FSearch, per folder). For a whole-disk scan, set the filesystem mark first, buffer events, and replay them afterwards.
2. **Identify entries by filesystem and inode, with a parent link** (Kerything). Directory renames become one update.
3. **Bulk ext4 scan:** `syncfs`, inode tables in disk order, then directory blocks. Use it only in the privileged helper, with a `getdents64` fallback.
4. **Pre-sorted orders plus an ordered parallel scan** (FSearch).
5. **Main index + small delta + tombstones** (Kerything), merged at a threshold.
6. **Overflow leads to an automatic, coalesced rescan** (EverythingX).
7. **Serve the old index while building the new one, then swap** (FSearch).
8. **Scan `/home` first and NFKC-normalise names** (EverythingX).

### Avoid this

1. An allocation and 8 B pointers per entry. Use parallel arrays with u32 ids.
2. Storing full paths (EverythingX).
3. Ignoring overflow, or hiding the inotify limit (FSearch).
4. A tracker that stops when the GUI closes (Kerything).
5. Clearing the index before a refresh, or dropping events during it (Kerything).
6. Unlink before rename (FSearch), and exiting without flushing (EverythingX).
7. Sending the whole index to any client (Kerything, EverythingX).
8. Matching rules that change with term length (EverythingX).

### Suggested layout (my proposal)

Parallel arrays indexed by u32: name offset 4 B, parent 4 B, inode 8 B, size 5-8 B, mtime 4 B, flags 1 B, plus the name, plus u32 orders for name, size and mtime (12 B). That is **about 60 B for a 20-char name**. Start with a parallel linear scan, as FSearch does, and add trigrams only if measurements on real data require them: in Kerything they are over a third of memory.

### (a) Downtime catch-up

ext4 and XFS offer no persistent change log like the NTFS USN journal [kernel], so the aim is a cheap comparison.

1. Run a small always-on daemon. Save the index periodically and on shutdown, with the boot ID, filesystem UUID, last-event time and a clean-shutdown flag.
2. At startup, load the index, serve it marked "verifying", and **set the fanotify mark before checking anything**.
3. Reconcile with the cheapest method available:
   - **Btrfs:** ask the tree for items newer than the saved generation.
   - **ext4 with root:** re-read only the inode tables and compare ctime. Then re-read only the changed directories.
   - **Anything else:** stat every known directory and re-read those whose mtime or ctime changed. This finds creates, deletes and renames, but **not** size or mtime changes to existing files. Refresh those lazily for visible rows.
4. Replay the buffered events, then clear "verifying".
5. Use the same routine for overflow, new mounts and resume after a crash.

Also watch `/proc/self/mountinfo`, so that later mounts are marked.

### (b) Unprivileged users

Offer two modes with the same index format.

- **No root (default):** index what the user can read, using per-directory fanotify marks and an in-memory handle table as FSearch does, then inotify. Each watched directory costs kernel memory and counts towards a per-user limit [kernel]. When the limit is hit, say so, keep watches on recently active folders, and cover the rest with the directory-mtime sweep.
- **Optional system helper:** a small daemon with only `CAP_SYS_ADMIN` and `CAP_DAC_READ_SEARCH`, plus block-device read access if raw scanning is on. It should own the index and answer queries, not ship the data out. Identify the caller with `SO_PEERCRED`, and return an entry only if that user can search every parent directory and read the containing one. Cache the decision per user and directory, and invalidate it on attribute events. Keep the index file 0600.

Neither root daemon reviewed here does this filtering.
