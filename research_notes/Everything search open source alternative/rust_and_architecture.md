# Implementation language and architecture for an open-source, cross-platform "Everything"-class filename search tool (as of 2026-12-28)

Notes on evidence quality, applying to the whole file:

- Crate versions, last-release dates and download counts were read live from the crates.io API on 2026-12-28 and are cited per crate.
- Almost every performance and memory number for the hobby "Everything clone" projects (goz, everyfind, everything-rs, UFFS, Lokii, SearchEverything, FileCraft) is **self-reported by the project author** in a README or benchmark document. None was independently reproduced. They use different memory metrics (committed, resident, private, "index memory"), so compare within a project, not across projects.
- Back-of-envelope calculations are under "Inferences" and are mine, built from cited inputs.

---

## 1. Language: is Rust the right choice versus C, C++, Zig and Go? What actually limits beating Everything?

### Takeaway
The evidence says the limit is data-structure design, not language: at least two 2026 Rust projects report beating Everything 1.5 on query latency with a plain brute-force `memmem` scan, while landing at roughly the same or higher committed memory because of what they chose to store per entry. Rust is a defensible choice for the core, but it does not help with the GUI, which is where a Rust project is most likely to lose on memory and startup unless it writes native UI per platform.

### Cited Findings

**Everything's own baseline (the target to beat)**
- voidtools FAQ: "1,000,000 files will use about 100 MB of ram and 45 MB of disk space"; a fresh Windows 11 install (about 250,000 files) uses about 35 MB RAM and under 14 MB disk; indexing 1,000,000 files "will take about 1 minute". That is about 100 bytes/file in RAM and 45 bytes/file on disk. — [voidtools FAQ](https://www.voidtools.com/faq/)
- The author (void), 2 March 2022: expects "around 100MB per 1million files"; Everything does not store full path strings, it stores a parent pointer per file; he tried compressing the parent pointer for 1.5 and dropped it because it gave no meaningful RAM reduction and cost roughly 16x CPU. A user in the same thread measured about 146.5 MB per million files with fast sorting on and no extra properties. — [voidtools forum thread](https://www.voidtools.com/forum/viewtopic.php?p=43869)
- Other forum posts surfaced by search (not individually opened, attribution to specific posts is approximate): the database is held uncompressed in memory for speed and dynamic updates; fast-sort and size/date indexes cost about 8 bytes per file each; each open search window costs about 8 bytes per file (240 MB for 30 million files); a compressed database with a differencing layer was discussed as possibly halving memory at a CPU cost. — [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=31241), [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=74571)
- NTFS indexing needs the Everything service or running as administrator; indexes are kept current from the USN journal. — [voidtools FAQ](https://www.voidtools.com/faq/)

**Rust projects that claim to match or beat Everything on speed**
- goz (Rust, MIT, 66 stars, 279 commits): head-to-head with Everything 1.5.0.1424b on a Ryzen 7 7800X3D, 4 NTFS volumes, about 4.85M entries, same index options. End-to-end times including process start: `kernel32` 24 ms vs 68 ms; `*.dll` 56 ms vs 376 ms; `windows -sort size` 62 ms vs 495 ms; `e -sort name` (about 3M matches) 1,520 ms vs 11,560 ms. Memory: committed idle 494 MB (goz) vs 400 MB (Everything); goz's low resident figures (7-150 MB) come from a working-set trim, not a smaller index. The author states goz commits more because it stores more per entry (child links and a folded name copy). — [goz BENCHMARKS.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md)
- goz startup is worse than Everything: 30-32 s until results are complete on every start because it keeps no on-disk index, versus 3.0 s for Everything loading its saved database. — [goz BENCHMARKS.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md)
- UFFS (Rust, MPL-2.0): claims 30 of 30 head-to-head cells faster than Everything at p50, median ratio 0.36x (about 2.8x faster), on a 7-drive, 26M-record system; daemon memory about 181 MB per million records (worse than Everything's 100 MB). It also publishes its own regressions. — [uffs.io](https://uffs.io/)
- everyfind (Rust): about 90-110 MB resident per million files; 13.5 ms median end-to-end over about 5.0M entries, of which 3.9 ms is the named-pipe round trip. — [everyfind README](https://github.com/kyo5uke/everyfind)
- everything-rs (Rust, egui): 484 MB for 1.9M objects (about 255 bytes/object) because it stores full paths built at index time plus a lowercased copy of every name; 18.9-35.6 ms queries. — [everything-rs README](https://github.com/Viper241/everything-rs)

**SIMD substring search by language**
- Rust's `memchr::memmem` and Rust `std::str::find` both measured about 15.4-15.5 GB/s forward on "long lines" in a benchmark maintained by the author of the competing StringZilla library (StringZilla 17.8 GB/s); reverse search is far slower for memchr (3.61 GB/s vs 14.2 GB/s). A different table from the same repository (surfaced by search, Intel Sapphire Rapids) lists memchr at about 5.9 GB/s and StringZilla at about 8.4 GB/s. — [memchr_vs_stringzilla](https://github.com/ashvardanian/memchr_vs_stringzilla)
- memchr's own documentation reports that on its benchmark suite `memmem` is about 5-6x faster (geometric mean) than the standard library's substring search, and explains that core's implementation is limited to SSE2 because platform-specific code generally cannot live in core. — [memchr on docs.rs](https://docs.rs/crate/memchr/latest)
- memchr 2.8.4 was released 2026-12-06 and has about 2.09 billion all-time downloads. — [crates.io memchr](https://crates.io/crates/memchr)
- StringZilla (C core, Rust bindings 5.3.2, 2026-10-25) is a usable alternative from C, C++ or Rust. — [crates.io stringzilla](https://crates.io/crates/stringzilla)

**Go and garbage collection**
- A 2024 study implemented the same replicated in-memory key-value store in C++, Java, Rust and Go: with ample memory C++ and Rust reached 1.6x and 1.4x the throughput of Java and Go on update-heavy workloads; under limited memory the Go implementation could not meet the target tail latency while Rust's throughput was unchanged. — [The Cost of Garbage Collection, arXiv 2405.11182](https://arxiv.org/html/2405.11182v1)
- Go's GC guide is the authoritative description of the GOGC heap-growth ratio and GOMEMLIMIT. Search summaries of it and of a benchmark write-up state that at the default GOGC=100 the heap is allowed to grow to roughly twice live data before a collection. — [A Guide to the Go Garbage Collector](https://go.dev/doc/gc-guide)
- A real Go attempt exists: EverythingX v1.3.0 (published 2026-12-04, MIT) for macOS and Linux, with a daemon, a GUI (packaging uses Fyne) and a CLI. It publishes no memory or latency numbers and says searches without three or more literal characters "can take a second or two on a large index". — [EverythingX on pkg.go.dev](https://pkg.go.dev/github.com/AlanKK/everythingx)

**Zig**
- Zig 0.16.0 was released in April 2026 (reported as 14 April, 244 contributors); its headline change is "I/O as an Interface", where I/O-capable functions take an `Io` argument. Zig is still pre-1.0 with no stated 1.0 date. — [Zig 0.16.0 release notes](https://ziglang.org/download/0.16.0/release-notes.html)
- Sources conflict on whether io_uring-backed async actually shipped in 0.16.0; a later detailed post argues only a thread-based I/O implementation shipped. — [youngju.dev on Zig 0.16](https://www.youngju.dev/blog/2026-07-16-zig-016-io-interface.en)
- Ghostty is the strongest Zig precedent for this architecture: a C-ABI core library (libghostty) with a Swift/AppKit/SwiftUI app on macOS and a GTK4 app on Linux. — [Ghostty docs](https://ghostty.org/docs/about)
- Its author reports rewriting the GUI layer five times and sharing about 90% of code across platforms. — [Mitchell Hashimoto, Ghostty GTK rewrite](https://mitchellh.com/writing/ghostty-gtk-rewrite)

**C and C++ precedents**
- plocate (C++ per the brief; the page itself does not name the language) is at version 1.1.25, page updated 6 September 2026, so it is actively maintained. — [plocate](https://plocate.sesse.net/)
- FSearch is written in C on GTK3 (GTK 3.24, GLib 2.60), GPL-2.0, 4.6k stars, 3,008 commits. — [FSearch on GitHub](https://github.com/cboxdoerfer/fsearch)

**FFI and platform access from Rust**
- Microsoft's `windows` and `windows-sys` crates are both at 0.101.0 (2026-11-30); `windows-sys` has about 2.28 billion downloads. — [crates.io windows-sys](https://crates.io/crates/windows-sys), [crates.io windows](https://crates.io/crates/windows)
- `objc2` (Objective-C/Cocoa bindings) is at 0.6.5 (2026-10-05) with about 215 million downloads. — [crates.io objc2](https://crates.io/crates/objc2)
- goz keeps its GUI as plain Win32 written in Rust and confines `unsafe` code to `src/win`. — [goz DESIGN.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/DESIGN.md)
- everything-rs builds with only `eframe`/`egui`, `memchr` and `windows-sys`, with no C toolchain requirement. — [everything-rs README](https://github.com/Viper241/everything-rs)
- Lokii bridges a Rust core to a Swift/AppKit UI with UniFFI. — [Lokii README](https://raw.githubusercontent.com/huangy7/lokii/main/README.md)

**Evidence against Rust (or at least against assuming Rust solves the hard part)**
- Zed's Windows port was delayed for a long time; coverage in August 2025 quoted the team that everything is "different on Windows". Zed reached 1.0 on all three platforms on 29 April 2026. — [The Register](https://www.theregister.com/2025/08/22/everything_is_different_on_windows/), [Zed is 1.0](https://zed.dev/blog/zed-1-0)
- A commercial Rust desktop app (Tritium) spent four weeks migrating from egui to Slint, got 45% of the way and abandoned it; it also hit a `winit` bug blocking native `NSApplication` delegation (breaking "open with" and URL handlers) that affects egui, Slint and iced alike, with the fix due in winit 0.31. — [Tritium: Rust GUI Observations (2026-02-12)](https://tritium.legal/blog/desktop)
- `winit` stable is still 0.30.13; 0.31 is at beta.5 as of 2026-12-08. — [crates.io winit](https://crates.io/crates/winit)
- Allocator overhead exists in Rust too: one report cited jemalloc stats of 3.1 GiB allocated vs 3.9 GiB resident (single-team anecdote, surfaced by search, low reliability). — [dev.to anecdote](https://dev.to/built-from-africa/the-day-our-runtime-became-the-garbage-collector-2e7b)

### Inferences
- **Language is not the binding constraint.** Everything's roughly 100 bytes/file is an uncompressed parent-pointer design with optional 8-byte-per-file sort indexes. Rust projects with the same shape land in the same band (everyfind 90-110 MB/M, goz about 102 bytes/entry committed at 4.85M entries with size and date sorts enabled). Projects that chose a wasteful layout are 2-2.5x worse (everything-rs 255 bytes/object, UFFS 181 MB/M). Nothing in these results is attributable to the compiler.
- **Speed is reachable in any of C, C++, Rust or Zig** because the hot loop is a SIMD byte scan. Rust has a practical edge only in that a maintained, runtime-dispatched SIMD `memmem` is one dependency away and `std::thread::scope`/rayon make a parallel scan over a shared read-only arena hard to get wrong. C and Zig would need StringZilla or hand-written intrinsics.
- **Go is the weakest fit for the memory goal**, but less bad than the generic "GC doubles memory" claim suggests if the index is a few large pointer-free byte slices (the collector does not scan those). The real costs are heap headroom proportional to live data, less control over layout and mmap'd structures, and cgo friction for Win32/Cocoa. No Go project found publishes numbers that challenge Everything.
- **Zig** gives C-level layout control and trivial C interop, but a pre-1.0 language with a breaking std I/O redesign in 2026 is a maintenance tax for a long-lived open-source project and narrows the contributor pool. Ghostty shows it can be done well by an expert, not that it is the low-risk choice.
- **Contributor appeal** points to Rust: the search for prior art turned up at least nine Rust "Everything-like" projects started in 2025-2026 against one in Go and none new in C, C++ or Zig. That is a signal about where hobbyist systems programmers currently are, not proof of quality (several have near-zero stars).
- **Where the language choice does not matter at all:** MFT/USN parsing speed (I/O bound), FSEvents/fanotify plumbing (thin syscall wrappers in every language), code signing and packaging, and the privileged-helper design.
- **Where Rust is a real disadvantage:** the GUI. C++ has Qt, C has Win32/GTK, Swift has AppKit. Rust's cross-platform toolkits are either pre-1.0, GPU-rendered with 90-150 MB footprints, or webview-based (see section 4). A Rust project that wants Everything-class idle memory ends up writing native UI per platform through FFI, at which point Rust is only the core language.

### Gaps
- No independent (third-party) benchmark of any Rust clone versus Everything was found; all comparisons are by the clone's author.
- I did not verify from a primary source that Everything is written in C with a hand-tuned Win32 UI; the brief asserts it and the FAQ does not name a language.
- No measured Go-versus-Rust comparison for a large static in-memory index specifically; the arXiv study is a key-value store.
- No numbers found for compile times, binary sizes of a Zig or C++ equivalent, or contributor statistics by language beyond the informal project count above.

---

## 2. Rust ecosystem readiness: which crates are production-grade, which are stale?

### Takeaway
The search, storage, concurrency and Win32/Cocoa binding layers are mature and actively released; the NTFS/USN and fanotify layers are thin, niche crates that every serious project replaces with its own FSCTL code. `notify` covers FSEvents, inotify and ReadDirectoryChangesW but has no USN-journal or fanotify backend, so it cannot be the whole-disk change source on Windows or Linux.

### Cited Findings

**Search and matching**
- `memchr` 2.8.4 (2026-12-06), about 2.09 billion downloads: production-grade. — [crates.io](https://crates.io/crates/memchr)
- `regex` 1.13.2 (2026-11-19), about 1.63 billion downloads: production-grade. — [crates.io](https://crates.io/crates/regex)
- `aho-corasick` 1.1.5 (2026-08-03), about 1.64 billion downloads: production-grade. — [crates.io](https://crates.io/crates/aho-corasick)
- `nucleo` 0.5.0 (last release 2024-04-02) and `nucleo-matcher` 0.3.1 (2024-02-20, about 13.5 million downloads): no release in over two and a half years. — [crates.io nucleo](https://crates.io/crates/nucleo), [crates.io nucleo-matcher](https://crates.io/crates/nucleo-matcher)
- nucleo's docs describe the matcher as finished, with the core implementation "considered complete" and breaking changes expected to be very rare; it is used in the Helix editor; its own benchmark shows about 6x faster than skim; the authors say using `nucleo-matcher` directly in a UI loop will be very slow and recommend the high-level crate. — [nucleo-matcher docs](https://docs.rs/crate/nucleo-matcher/latest)
- `frizbee` 0.13.0 (2026-08-13, about 3.2 million downloads) is a newer SIMD fuzzy matcher; its author's claimed lead over nucleo shrank from about 4x (v0.4.3) to about 1.8x (v0.9.0), self-reported. — [frizbee on GitHub](https://github.com/saghen/frizbee), [crates.io frizbee](https://crates.io/crates/frizbee)
- `fst` 0.4.7: last release 2021-06-06, about 40 million downloads. Stable but dormant. — [crates.io fst](https://crates.io/crates/fst)
- `tantivy` 0.27.0 (2026-10-17): active; relevant only if content search is added. — [crates.io tantivy](https://crates.io/crates/tantivy)

**NTFS, MFT and USN journal**
- `ntfs` 0.4.0: last release 2023-06-13, about 569k downloads. Stale. — [crates.io ntfs](https://crates.io/crates/ntfs)
- `mft` 0.12.0: released 2026-12-25, about 765k downloads (a parser for MFT records). — [crates.io mft](https://crates.io/crates/mft)
- `usn-journal-rs` 0.5.0 (2026-10-13), created 2025-05-09, only about 21k downloads: active but young and little used. Windows-only; reads the USN journal, enumerates the MFT and resolves file IDs to paths. — [crates.io usn-journal-rs](https://crates.io/crates/usn-journal-rs), [rust-digger](https://rust-digger.code-maven.com/crates/usn-journal-rs)
- `ntfs-reader` 0.6.0 (2026-10-01), about 35k downloads: in-memory `$MFT` scan plus journal reader; needs elevation; the author is not accepting pull requests. — [crates.io ntfs-reader](https://crates.io/crates/ntfs-reader), [lib.rs ntfs-reader](https://lib.rs/crates/ntfs-reader)
- `ntfs-core` (Security Ronin, 0.9.1 seen on docs.rs): forensic-grade NTFS reader over any `Read + Seek` source including `$UsnJrnl:$J`, no unsafe, no C bindings. Aimed at disk images and forensics rather than live indexing. — [ntfs-core on docs.rs](https://docs.rs/crate/ntfs-core/0.9.1)
- The projects that actually ship go around these crates: everyfind enumerates the MFT with `FSCTL_ENUM_USN_DATA` and polls the USN journal about once a second; everything-rs lists only `windows-sys` as its NTFS dependency. — [everyfind README](https://github.com/kyo5uke/everyfind), [everything-rs README](https://github.com/Viper241/everything-rs)
- `windows` / `windows-sys` 0.101.0 (2026-11-30): production-grade, Microsoft-maintained. — [crates.io windows-sys](https://crates.io/crates/windows-sys)
- `windows-service` 0.8.1 (2026-05-08), about 11.5 million downloads. — [crates.io windows-service](https://crates.io/crates/windows-service)

**File watching**
- `notify` 9.0.1 (2026-12-19), about 240 million downloads; MSRV 1.91; backends are inotify (Linux/Android), FSEvents or kqueue (macOS), ReadDirectoryChangesW (Windows), kqueue (BSDs) and polling. fanotify and the USN journal are not among them. Users include rust-analyzer, deno, watchexec, alacritty and zed. — [notify on GitHub](https://github.com/notify-rs/notify), [crates.io notify](https://crates.io/crates/notify)
- `fsevent-sys` 5.2.0 (2025-11-17), about 116 million downloads (pulled in by notify). — [crates.io fsevent-sys](https://crates.io/crates/fsevent-sys)
- `fsevent-stream` 0.2.3: last release 2022-01-09, about 105k downloads. Stale. — [crates.io fsevent-stream](https://crates.io/crates/fsevent-stream)
- `fanotify-rs` 0.3.1: last release 2024-02-09, about 35k downloads. Stale and little used. There is no crate named `fanotify` on crates.io (API returned no crate). — [crates.io fanotify-rs](https://crates.io/crates/fanotify-rs)

**Directory walking and parallelism**
- `ignore` 0.4.35 (2026-11-22), about 251 million downloads. — [crates.io ignore](https://crates.io/crates/ignore)
- `walkdir` 3.1.1 (2026-12-12), about 929 million downloads. — [crates.io walkdir](https://crates.io/crates/walkdir)
- `jwalk` 0.9.0 (2026-08-05), about 14.8 million downloads. — [crates.io jwalk](https://crates.io/crates/jwalk)
- `rayon` 1.12.0 (2026-04-14), about 787 million downloads. — [crates.io rayon](https://crates.io/crates/rayon)
- Lokii uses `getattrlistbulk` on macOS for batch scan acceleration rather than a generic walker. — [Lokii README](https://raw.githubusercontent.com/huangy7/lokii/main/README.md)

**Compact storage, zero-copy and mmap**
- `rkyv` 0.8.18 (2026-08-05), about 206 million downloads. — [crates.io rkyv](https://crates.io/crates/rkyv)
- `zerocopy` 0.8.66 stable (0.9.0-alpha.0 in progress; updated 2026-11-25), about 1.39 billion downloads. — [crates.io zerocopy](https://crates.io/crates/zerocopy)
- `bytemuck` 1.25.2 (2026-07-19), about 589 million downloads. — [crates.io bytemuck](https://crates.io/crates/bytemuck)
- `memmap2` 0.9.12 (2026-10-21), about 518 million downloads. — [crates.io memmap2](https://crates.io/crates/memmap2)

**Allocators**
- `mimalloc` 3.7.3 (2026-12-23), about 101 million downloads. — [crates.io mimalloc](https://crates.io/crates/mimalloc)
- `tikv-jemallocator` 0.8.0 (2026-12-06), about 135 million downloads. — [crates.io tikv-jemallocator](https://crates.io/crates/tikv-jemallocator)
- goz reports that an allocator change on 2026-11-30 cut the daemon's idle commit from 586 MB to 494 MB (about 16%). — [goz BENCHMARKS.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md)

**Desktop-integration crates usable without a framework**
- `tray-icon` 0.29.0 (2026-12-23), about 61 million downloads; `global-hotkey` 0.11.0 (2026-12-03), about 11 million downloads. — [crates.io tray-icon](https://crates.io/crates/tray-icon), [crates.io global-hotkey](https://crates.io/crates/global-hotkey)
- `accesskit` 0.25.2 (2026-10-25), about 50 million downloads. — [crates.io accesskit](https://crates.io/crates/accesskit)
- `interprocess` (named pipes and Unix sockets) 2.4.11 (2026-11-30), about 21 million downloads. — [crates.io interprocess](https://crates.io/crates/interprocess)

### Inferences
- Production-grade and safe to depend on: memchr, regex, aho-corasick, rayon, ignore, walkdir, windows/windows-sys, notify (for the platforms it covers), memmap2, zerocopy, bytemuck, rkyv, mimalloc, tikv-jemallocator, objc2, tray-icon, global-hotkey, interprocess, windows-service.
- Dormant but usable as-is: fst (2021), nucleo and nucleo-matcher (2024). Pin them and expect to fork if something breaks.
- Stale or too thin to build on: `ntfs` (2023), `fsevent-stream` (2022), `fanotify-rs` (2024).
- Budget for hand-written platform layers. For Windows that means direct `DeviceIoControl` calls (`FSCTL_ENUM_USN_DATA`, `FSCTL_READ_USN_JOURNAL`) or raw `$MFT` parsing through `windows-sys`, using `usn-journal-rs`, `ntfs-reader` and `mft` as reference code. For Linux it means a small hand-rolled fanotify wrapper over `libc`/`rustix`. This is the same work a C or Zig project would do, so it is not a Rust-specific cost.
- The download counts for the NTFS/USN crates (20k-35k) are three to four orders of magnitude below the core crates, which is a fair proxy for how much real-world testing they have had.

### Gaps
- I did not inspect the source or issue trackers of `usn-journal-rs`, `ntfs-reader` or `mft` for correctness on edge cases (journal wrap, hard links, ReFS, very large MFTs).
- I did not check whether `notify` 9 changed anything about FSEvents file-level events or history replay (the upgrade guide was not read).
- No data gathered on io_uring crates or on `getattrlistbulk` bindings for parallel walking on Linux and macOS.

---

## 3. Index design: how the tools store names and answer substring queries; bytes per file; is brute force fast enough?

### Takeaway
A parallel SIMD scan over one contiguous arena of case-folded names is fast enough for per-keystroke search at 1M-10M files and is what the fastest open implementations do; trigram indexes win only for selective queries of three or more characters and are awkward to update incrementally. Query latency in practice is dominated by sorting and materialising huge result sets, not by matching, so keeping entries pre-sorted and virtualising results matters more than the matching algorithm.

### Cited Findings

**Everything**
- Uncompressed in-memory database, one parent pointer per entry rather than full paths, about 100 bytes/file in RAM and 45 bytes/file on disk; parent-pointer compression was tested and rejected (no meaningful saving, about 16x CPU). — [voidtools forum](https://www.voidtools.com/forum/viewtopic.php?p=43869), [voidtools FAQ](https://www.voidtools.com/faq/)

**plocate (trigram posting lists)**
- An inverted index over trigrams narrows the candidate set instead of scanning every entry. On the author's system the index is 466 MB against mlocate's 1.1 GB for about 27 million files, and a query for `movit-fosdem-talk` took 0.008 s against 20.118 s for mlocate. Nearly all I/O is asynchronous through io_uring (Linux 5.1+), mainly to reduce seek latency on non-SSD disks. Results are filtered per user so a user only sees files that `find` would show them. — [plocate](https://plocate.sesse.net/)
- A magazine write-up notes plocate's advantage can shrink for strings shorter than three bytes, non-UTF-8 names, or regular expressions with many hits. — [Linux Magazine](https://www.linux-magazine.com/index.php/Issues/2022/254/Location-location-location)
- EverythingX (Go) shows the same cliff: searches without three or more literal characters can take "a second or two on a large index". — [EverythingX](https://pkg.go.dev/github.com/AlanKK/everythingx)

**Brute-force SIMD scan in practice (goz)**
- Each distinct name is stored once, already case-folded, in one NUL-separated arena in id order; the arena is 67 MB on a 2.1M-name benchmark (about 32 bytes per distinct name including the separator). Folding (lowercase, compatibility decomposition, accent removal, letter table such as ß to ss) happens once at intern time with an ASCII fast path. — [goz DESIGN.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/DESIGN.md)
- The main scan is one `memmem` over the folded arena with no trigram index; name-level tests run in parallel across cores; terms that need the full entry run afterwards only on names that passed. A hit's byte offset is mapped back to a name id with a forward-only galloping cursor. Reported daemon-internal times on a Ryzen 7 7800X3D: `kernel32` 0.33 ms, a path-plus-name query 1.4 ms, a wildcard path query 1.5 ms. — [goz DESIGN.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/DESIGN.md)
- Regex is bounded for safety: 512 KiB compiled-size limit, 128 KiB lazy-DFA cache per direction, at most 8 regex terms per query, budget checked every 16 KiB; diacritic-sensitive matching cannot use the prefilter and tests every name. — [goz DESIGN.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/DESIGN.md)
- Large result sets dominate cost: `e` (about 2.9M-3M matches) takes 1.5-2.5 s end to end in goz and 7.5-14.7 s in Everything, against 14-27 ms for selective queries. The first page of a 4.2M-entry `e` query takes 51 ms sorted by name, 118 ms by size and 399 ms by path. — [goz BENCHMARKS.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md)

**Other open designs**
- everything-rs: 32-byte fixed entry (name offset and length into an arena, flags, parent id, path offset and length, FRN, attributes); UTF-8 name arena plus a lowercased copy at identical offsets; full paths prebuilt; size and timestamps in separate atomic arrays filled lazily by a background prefetch; entries pre-sorted by lowercased name. Sorting 1.9M names was the single most expensive operation (1.9 s) until it was moved to build time. Single-term queries take a `memmem` fast path; the UI reads only about 40 visible rows. Total 484 MB for 1.9M objects, 462 MB snapshot, about 2.5 s cold start. — [everything-rs README](https://github.com/Viper241/everything-rs)
- everyfind: filename plus parent link per entry, paths reconstructed on demand, case-insensitive parallel substring scan, 90-110 MB resident per million files, snapshot restart in a couple of seconds. — [everyfind README](https://github.com/kyo5uke/everyfind)
- Lokii (macOS): segmented read-only memory-mapped index with a small incremental overlay for edits, per-volume shards; claims about 6 MB idle mmap RSS for the index at 4M entries and sub-millisecond to single-digit-millisecond queries (self-reported). — [Lokii README](https://raw.githubusercontent.com/huangy7/lokii/main/README.md)
- Cardinal (macOS, Rust): repository is organised into crates named `slab-mmap`, `namepool`, `search-cache`, `search-cancel`, `fswalk` and `query-segmentation`, which indicates an mmap-backed slab, an interned name pool and cancellable searches; the README gives no numbers. — [Cardinal on GitHub](https://github.com/cardisoft/cardinal)
- FSearch replaced GtkTreeView with a custom list view in 0.2.2, which its changelog says greatly improved memory use and search performance with millions of results. — [FSearch changelog](https://linux.softpedia.com/progChangelog/FSearch-Changelog-104032.html)

**FSTs**
- Andrew Gallant's 2015 post: FSTs support exact lookup, ordered ranges, regex and Levenshtein automata; a regex with a leading `.*` may visit every key; keys must be inserted in sorted order and the structure is immutable once built. Wikipedia titles: 15.8M keys, 384 MB raw, 157 MB as an FST (40.9%); Common Crawl URLs: 1.65 billion keys, 134 GB raw, 27 GB as an FST. — [burntsushi.net/transducers (2015, older material)](https://burntsushi.net/transducers/)

**memmem throughput**
- About 15.4 GB/s single-threaded forward for `memchr::memmem` on long lines in one table; about 5.9 GB/s in another table from the same (competitor-maintained) repository. — [memchr_vs_stringzilla](https://github.com/ashvardanian/memchr_vs_stringzilla)

### Inferences

**Back-of-envelope: is brute force fast enough?**
- Arena size: goz measures about 32 bytes per distinct folded name. Taking 25-32 bytes of name per entry, 1M files is about 25-32 MB of names and 10M files is about 250-320 MB.
- Single thread at the conservative 5.9 GB/s: 1M files in about 4-5 ms, 10M in about 42-54 ms. At 15.4 GB/s: about 2 ms and 16-21 ms.
- Eight threads, assuming memory bandwidth rather than CPU becomes the limit somewhere around 20-40 GB/s aggregate: 1M files in about 1 ms, 10M in about 8-16 ms.
- That fits inside one 16 ms frame at 1M and inside a comfortable 50 ms budget at 10M, consistent with the measured clones (goz 0.33-1.5 ms daemon-side at a few million names; everyfind about 10 ms excluding IPC at 5M; everything-rs 19-36 ms single-threaded at 1.9M with a GUI in the loop).
- goz's 0.33 ms over a 67 MB arena implies over 100 GB/s aggregate, which is only plausible with many cores and the arena resident in CPU cache. Treat it as a best case on a desktop CPU with a very large L3, not as a laptop figure. everyfind separately reports about a 4x slowdown on battery or a Balanced power plan.
- The scan must run over the whole arena in one call per thread chunk. Calling `memmem` per filename throws the throughput away on call overhead with 20-byte haystacks.

**Bytes per file for a minimal design**
- Fixed part: name offset (4) + parent index (4) + size (8, or 5 packed) + mtime (8, or 4 as u32 seconds) + flags (1-4) = 21-28 bytes.
- Names: about 25-32 bytes if only one copy is kept, double that if both original and folded copies are stored.
- So about 50-60 bytes/file with a single name copy, about 75-90 with a folded copy, plus 4 bytes/file per precomputed sort order stored as a u32 permutation (Everything charges 8). That brackets Everything's 100 bytes/file from below and shows it is near the natural floor for an uncompressed design, not bloated.
- Levers to get meaningfully under it, roughly in order of payoff:
  1. Do not keep a second folded name copy. Store the original and search case-insensitively with a both-cases first-byte/last-byte SIMD prefilter, or store only the folded form plus a compact case bitmap. This needs a custom matcher; `memchr::memmem` is case-sensitive.
  2. Intern names (goz stores each distinct name once). The saving depends on how repetitive the volume is (`index.js`, `__init__.py`, `.gitignore`, locale files).
  3. Parent index instead of paths. Everything, everyfind and goz all do this; everything-rs prebuilding full paths is the main reason for its 255 bytes/object.
  4. Narrow the metadata: u32 parent, u32 mtime in seconds, 40-bit size, or load size and date lazily in separate columns as everything-rs does.
  5. Make the snapshot mmap-able (zerocopy/rkyv/bytemuck over memmap2) so resident memory is whatever was touched recently and startup is a page-in rather than a parse. Lokii's 6 MB RSS claim and goz's 30 s versus Everything's 3 s startup are the two ends of this.
  6. Front coding and block compression of names (the mlocate/plocate approach) shrink disk and RAM further but break the "one contiguous arena, one memmem" scan. They suit a cold on-disk tier, not the hot index.
- "Low RSS" claims need care: goz's 7-150 MB resident is a working-set trim over 494 MB committed, and SearchEverything's 13 MB "private memory" at 3.8M files is not comparable to a committed-bytes figure. The honest metric is committed (or private bytes) plus mapped file size.

**Comparison of index structures (my synthesis; only the figures marked as cited above are measured)**

| Approach | Extra memory per file | Substring latency at 1M / 10M | Incremental update | Regex, wildcard, path | Sort by size/date |
|---|---|---|---|---|---|
| Parallel SIMD scan over name arena | none beyond the names | about 1-5 ms / 10-50 ms (estimate above) | append to arena and tombstone, cheap | all supported by falling back to per-entry tests; regex needs a budget | separate u32 permutation arrays, 4 bytes/file each |
| Trigram posting lists (plocate) | plocate's whole on-disk index is about 17 bytes/file (466 MB / 27M) including compressed names | milliseconds for selective queries of 3+ bytes; degrades to a scan for 1-2 character or unselective queries | hard: plocate is rebuilt in batch; a live index needs a mutable overlay | good for literals, regex only via extracted trigrams | orthogonal, needs the same side arrays |
| Suffix array / FM-index | textbook 4 bytes per name character for a u32 suffix array (about 100+ bytes/file); FM-index far smaller but slow to locate | sub-millisecond lookups regardless of size | effectively static, rebuild on change | substring only; no help for regex | orthogonal |
| FST (`fst` crate) | about 40% of raw key bytes on Wikipedia titles (cited) | fast for prefix, range and fuzzy; substring is a full traversal | immutable, sorted input required | regex and Levenshtein automata supported | not applicable |

- The filename-search workload is dominated by short, unselective queries typed one character at a time (the first one or two keystrokes match a large share of all files). That is exactly the case where trigram indexes give nothing, so brute force has to be good anyway. A trigram or bigram prefilter is an optimisation to add at 50M+ files, not a foundation.
- Because matching is cheap and result handling is not, the design rules that matter are: keep entries physically ordered by the default sort (name) so matches come out sorted; maintain permutation arrays for size and date incrementally; return a count plus a window of rows rather than a materialised list; make every query cancellable on the next keystroke (Cardinal has a `search-cancel` crate; goz and everything-rs check budgets every 16K entries or 16 KiB).

### Gaps
- plocate's internal format (posting-list encoding, compressed filename blocks, handling of patterns shorter than three bytes, batch rebuild by `updatedb`) could not be confirmed from a primary source this session; the README fetch failed and the project page does not describe it. The "hard to update incrementally" row is from my prior knowledge.
- No published benchmark of suffix arrays or FM-indexes applied to filename search was found; those rows are textbook arithmetic.
- FSearch's in-memory layout was not verified from source; its README gives no memory figures.
- I found no description by void of Everything's matching algorithm (whether it is a linear multithreaded scan); the forum search did not surface one.
- No measured `memmem` throughput on short-record arenas with realistic filename data, and no measurement on a low-power laptop CPU, was found. A quick in-house benchmark would settle it.
- Average filename length is taken from goz's single data point (32 bytes per distinct folded name); it will vary by OS and user.

---

## 4. GUI: options, memory, startup, virtual lists, IME, accessibility, tray and hotkeys

### Takeaway
No cross-platform Rust toolkit is shown to get near a native shell on idle memory: the one native Win32 GUI in the sample commits 6 MB, while measured GPU-rendered and webview toolkits sit at roughly 90-150 MB. If "match Everything on memory" includes the window, the evidence favours thin native UI per platform over a shared Rust core; if a single codebase matters more, Slint and egui are the realistic candidates, with Tauri the fastest route to a polished UI at the highest memory cost.

### Cited Findings

**Measured or reported footprint and startup**
- goz's desktop app (plain Win32 written in Rust; as-you-type results, tabs, sidebars, preview pane, thumbnails) commits 6 MB; the daemon holds the index separately. — [goz BENCHMARKS.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md), [goz DESIGN.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/DESIGN.md)
- A small chat-app benchmark (article updated 2026-11-23; hardware, run count and per-process versus process-tree accounting not stated): idle memory about 88 MB GPUI, 142 MB Tauri, 150 MB Electron; application size about 4.6 MB, 6.7 MB and 259 MB; CPU while scrolling 24%, 14% and 11% of a core (GPUI highest). — [Better Stack, GPUI](https://betterstack.com/community/guides/scaling-nodejs/gpui-rust-desktop-rendering/)
- A separate test from the same publisher measured Tauri at 109 MB idle (main process plus webview processes) and 311 ms startup against 273 ms for Electron, averaged over 10 launches. — [Better Stack, Tauri vs Electron](https://betterstack.com/community/guides/scaling-nodejs/tauri-vs-electron-vs-deno-vs-electrobun/)
- Older measurement (February 2023, Linux/X11 only, frame-counted from screen recordings, Tauri 1.0 / iced 0.7 / egui 0.20): time to final render about 380 ms Tauri, 230 ms iced, 280 ms egui, against 66-100 ms for xclock and about 450 ms for Sublime Text; binary size 5 MB Tauri, 17 MB iced, 18 MB egui; memory not measured. — [Lukas Kalbertodt, 2023](https://lukaskalbertodt.github.io/2023/02/03/tauri-iced-egui-performance-comparison.html)
- Lokii (Swift/AppKit over a Rust core) describes its full app as "typically tens to ~100 MB" and not growing linearly with file count. — [Lokii README](https://raw.githubusercontent.com/huangy7/lokii/main/README.md)
- A December 2026 comparison article of egui, iced and Slint contains no measurements at all and explicitly advises measuring with `cargo bloat` rather than trusting blog numbers. — [pistack.xyz](https://www.pistack.xyz/posts/2026-12-10-rust-gui-frameworks-egui-iced-slint-comparison/)

**Framework status as of December 2026**
- egui / eframe 0.38.1 (2026-12-15), about 39.5 million downloads, Apache-2.0. — [crates.io egui](https://crates.io/crates/egui)
- Slint 1.19.1 (2026-11-24), about 3.8 million downloads. — [crates.io slint](https://crates.io/crates/slint)
- iced 0.14.0, last release 2025-12-07 (over a year without a release), MIT. — [crates.io iced](https://crates.io/crates/iced)
- gpui 0.3.0 (2026-12-09). On 9 December 2026 Zed moved GPUI into its own repository under Apache 2.0 with a new crates.io release and docs at gpui.rs; Zed keeps merge rights and wants new core features discussed first; no stability promise is made. — [Zed blog: GPUI in its own repository](https://zed.dev/blog/gpui-own-repository), [crates.io gpui](https://crates.io/crates/gpui)
- Reporting on the move says GPUI runs natively on Windows, macOS and Linux and in browsers via WebAssembly, and is not yet 1.0 so breaking changes can occur between releases. — [Impress Watch (Japanese)](https://forest.watch.impress.co.jp/docs/news/2163853.html)
- Conflict: in February 2026 the Tritium post described GPUI as something Zed had "abandoned as open source", and a community fork (gpui-ce) exists so contributors can evolve it "without the constraints of supporting, or not breaking Zed"; forum commenters report upstream de-emphasising non-Zed users and the fork being hundreds of commits behind. The December 2026 announcement postdates and partly answers this, but governance is still Zed-controlled. — [Tritium](https://tritium.legal/blog/desktop), [gpui-ce](https://gpui-ce.github.io), [gpui-component discussion](https://github.com/longbridge/gpui-component/discussions/1856)
- Tauri 2.13.1 stable (3.0.0-alpha.7 in progress, updated 2026-12-13), about 60 million downloads. — [crates.io tauri](https://crates.io/crates/tauri)
- Dioxus 0.7.10 stable (0.8 alpha); Freya 0.5.4 stable (0.6 alpha, about 65k downloads); cxx-qt 0.10.0 (2026-08-24, about 400k downloads); Xilem 0.5.0 (about 17k downloads); Floem 0.3.0 (2026-12-28, about 50k downloads); makepad-widgets 1.0.0 (last release 2025-05-13). — [crates.io dioxus](https://crates.io/crates/dioxus), [crates.io freya](https://crates.io/crates/freya), [crates.io cxx-qt](https://crates.io/crates/cxx-qt), [crates.io xilem](https://crates.io/crates/xilem), [crates.io floem](https://crates.io/crates/floem), [crates.io makepad-widgets](https://crates.io/crates/makepad-widgets)

**Virtualised lists**
- Slint `ListView`: "elements are only instantiated if they are visible, which guarantees stable performance with a practically unlimited number of items." — [Slint ListView docs](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/listview/)
- GPUI `uniform_list`: a scrollable list of uniform-height elements optimised for large lists that renders only the visible subset; variable heights need the third-party gpui-component `VirtualList`. — [gpui uniform_list docs](https://docs.rs/gpui/latest/gpui/fn.uniform_list.html)
- egui: `ScrollArea::show_rows` shows only the visible rows; the separate `egui_table` crate says it is designed to be fast with millions of rows. everything-rs uses egui with a virtualised list that reads only about 40 visible rows. — [egui_table](https://docs.rs/crate/egui_table/latest), [everything-rs README](https://github.com/Viper241/everything-rs)
- Webviews have a hard scroll-height ceiling that virtual scrolling does not remove: about 16.7 million px in Chromium and 33.5 million px in Safari/WebKit by one developer's measurement, with other sources giving different per-engine figures; the workaround is to scale the scroll position rather than the element height. — [dev.to: virtual scrolling beyond the browser's limit](https://dev.to/kohii/how-to-implement-virtual-scrolling-beyond-the-browsers-limit-16ol), [WebKit bug 195158](https://bugs.webkit.org/show_bug.cgi?id=195158)
- FSearch had to replace GtkTreeView with its own list view to handle millions of results. — [FSearch changelog](https://linux.softpedia.com/progChangelog/FSearch-Changelog-104032.html)

**Accessibility, IME, keyboard, tray, hotkeys**
- egui: AccessKit support is enabled by default in eframe on native platforms. — [egui accessibility doc](https://raw.githubusercontent.com/emilk/egui/main/docs/accessibility.md)
- Slint: uses AccessKit, always enabled on desktop; system tray icons, drag and drop and tooltips arrived in 1.17 (24 June 2026); keyboard shortcuts in 1.16 (16 April 2026). On Linux the tray needs a StatusNotifierItem host; plain X11 trays are unsupported. — [Slint 1.17](https://slint.dev/blog/slint-1.17-released), [Slint 1.16](https://slint.dev/blog/slint-1.16-released)
- Slint's own October 2025 assessment listed weak points for desktop use: limited keyboard-shortcut support, experimental single-window drag and drop, basic popups often rendered inside the main window, no tooltips, modal windows pending `winit` work. Several were addressed in 1.16-1.17. Licensing for desktop apps is the Royalty-Free licence (attribution required) or GPLv3. — [Making Slint Desktop-Ready](https://slint.dev/blog/making-slint-desktop-ready)
- iced 0.14: a third-party adapter's README states iced has no built-in AccessKit support and no public per-widget IME injection API; accessibility exists only on a fork branch used by downstream projects. iced_core 0.14 does contain input-method types, and a write-up of the 0.14 release lists input method support among its additions, so IME is at least partly present. — [oxiui-iced README](https://docs.rs/crate/oxiui-iced/0.2.1/source/README.md), [iced_core input_method.rs](https://docs.rs/crate/iced_core/0.14.0/source/src/input_method.rs)
- GPUI: documentation of GPUI forks (open-gpui, rgpui) describes AccessKit-based accessibility for macOS, Windows and Linux, on by default. I could not confirm this for upstream gpui 0.3.0. — [open-gpui accessibility source](https://docs.rs/open-gpui/0.1.0/src/open_gpui/_accessibility.rs.html)
- AccessKit's README (possibly out of date) says its Unix adapter is not yet fully usable with Orca because of a keyboard-input handling issue. — [AccessKit](https://github.com/AccessKit/accesskit)
- Immediate-mode cost: Tritium notes that redrawing every frame uses constant CPU and drains laptop batteries, and that business logic tends to leak into UI code. — [Tritium](https://tritium.legal/blog/desktop)
- Tray and global hotkey are available independently of any toolkit through `tray-icon` 0.29.0 and `global-hotkey` 0.11.0. — [crates.io tray-icon](https://crates.io/crates/tray-icon), [crates.io global-hotkey](https://crates.io/crates/global-hotkey)

**What comparable apps use**
- goz: plain Win32. everything-rs: egui/eframe on OpenGL. Cardinal: Tauri (macOS 12+, global hotkey, Quick Look). Lokii: Swift/AppKit over Rust via UniFFI. EverythingX: Go with Fyne. FSearch: C with GTK3. everyfind and UFFS: TUI/CLI only. Ghostty: Swift/AppKit and GTK4 over a Zig core. Zed: GPUI. — [goz](https://github.com/mustafaahci/goz), [everything-rs](https://github.com/Viper241/everything-rs), [Cardinal](https://github.com/cardisoft/cardinal), [Lokii](https://raw.githubusercontent.com/huangy7/lokii/main/README.md), [EverythingX](https://pkg.go.dev/github.com/AlanKK/everythingx), [FSearch](https://github.com/cboxdoerfer/fsearch), [everyfind](https://github.com/kyo5uke/everyfind), [UFFS](https://uffs.io/), [Ghostty docs](https://ghostty.org/docs/about)

### Inferences
- A rough ranking for this app's three hard requirements (instant million-row virtual list, sub-second start, low idle RAM), from the evidence above:
  1. **Native per platform over a shared core** (Win32 list-view in virtual mode, NSTableView, GTK4 list view): best memory and startup by an order of magnitude (6 MB versus 88-150 MB), native IME and accessibility for free, and the model Ghostty and Lokii validate. Cost: three UIs to write and maintain; Ghostty's five GUI rewrites are the warning.
  2. **Slint**: retained-mode, virtualised `ListView` documented for unlimited items, AccessKit, tray and shortcuts since mid-2026, actively released. Risks: tray/shortcut/popup features are months old; the licence is GPLv3 or an attribution-requiring royalty-free licence, which is not a plain permissive licence and may complicate distro packaging; no published desktop memory figures found.
  3. **egui**: easiest to build, virtual rows work, AccessKit on by default, by far the most used. Risks: immediate-mode repaint cost unless repaint is strictly on-demand, non-native look and text input, GPU context memory.
  4. **GPUI**: best-in-class rendering and the only toolkit here proven in a large shipping cross-platform app, but pre-1.0, Zed-governed, about 88 MB idle in the one measurement, and highest scrolling CPU.
  5. **Tauri v2**: fastest path to a polished UI with tray and global-shortcut plugins, used by Cardinal, but about 110-140 MB idle with the webview and a scroll-height ceiling that needs a scaled-scroll workaround beyond roughly 800k rows at 20 px on Chromium-based WebView2 (16.7M px / 20 px).
  6. **iced**: no release in a year, no upstream accessibility. Not recommended for a new project now.
  7. **Electron, Flutter, Qt via cxx-qt, Dioxus, Freya**: Electron is ruled out by size (259 MB app) for a tool competing on footprint. No evidence was gathered that would favour the others for this workload.
- Every GPU-rendered toolkit pays tens of megabytes for a graphics context and font atlas before drawing a row. That fixed cost is of the same order as Everything's entire index for a typical 500k-file machine, so the GUI choice decides whether the project can claim memory parity.
- Splitting daemon and GUI (section 5) softens this: the GUI's footprint exists only while the window is open, and a tiny tray/hotkey stub can stay resident.
- Whichever toolkit is chosen, the list widget should pull rows by index from the core (count plus window), never hold the result set, and row height should be fixed so scroll position maps arithmetically to a row index.

### Gaps
- No like-for-like measurement of idle memory, binary size and cold-start time across native Win32, Slint, egui, iced, GPUI, Tauri, Qt and Flutter on current versions was found. The only multi-framework startup data is from February 2023 on Linux; the only multi-framework memory data covers GPUI, Tauri and Electron with undisclosed methodology. This should be measured with a prototype list of 10M rows on the target machines.
- No memory or startup numbers found for Slint, Flutter, Qt/cxx-qt, Dioxus or Freya desktop apps.
- IME quality (CJK composition, candidate-window positioning) was not found documented for egui, Slint or GPUI; only iced had any material and it was contradictory.
- Upstream GPUI accessibility and tray/global-hotkey support were not confirmed from Zed's own documentation.
- WinUI 3 and SwiftUI specifically were not researched; statements about native UI rest on the Win32 (goz) and AppKit (Lokii, Ghostty) examples.

---

## 5. Architecture: daemon plus thin UI, privileged helper, IPC, CLI/library, integrations

### Takeaway
Every credible implementation converges on the same shape: a small privileged, long-lived indexer service that owns the index and serves queries over a local pipe or socket, with unprivileged CLI and GUI clients built on one shared core crate. The open design questions are the security model of that pipe (it leaks filenames across users by default) and the on-disk snapshot.

### Cited Findings
- Everything itself requires its service or administrator rights for NTFS indexing. — [voidtools FAQ](https://www.voidtools.com/faq/)
- goz: `gozd.exe` is an elevated indexing service that owns the index and serves queries; `goz.exe` (CLI) and `goz-gui.exe` run as the user and talk to it over a named pipe (tokio named-pipe server in the daemon, blocking client in the CLI); the wire protocol lives in the shared `goz-core` crate; the handshake and every result page report per-volume state so clients know whether results are complete. Other programs can query over the same pipe. — [goz README](https://github.com/mustafaahci/goz), [goz DESIGN.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/DESIGN.md)
- goz states the privacy consequence plainly: the service reads the file table directly, bypassing per-file permissions, so any local user can search names, sizes and dates. — [goz README](https://github.com/mustafaahci/goz)
- everyfind: the daemon runs as a LocalSystem service and issues only read FSCTLs; the client is unelevated; the pipe is granted to interactive users by default and can be restricted to administrators; the pipe round trip costs 3.9 ms median; it also ships an optional Explorer search integration DLL registered per user. — [everyfind README](https://github.com/kyo5uke/everyfind)
- plocate takes the opposite stance on visibility: results are filtered so a user sees a file only if all parent directories are readable and searchable by that user. — [plocate](https://plocate.sesse.net/)
- UFFS exposes one Rust engine through a CLI, a TUI, a daemon/API and an MCP server for AI agents; lifecycle is cold (raw MFT read, build, write cache), warm (restart from serialised cache, 5.7 s for 26M records) and hot (resident daemon). — [uffs.io](https://uffs.io/)
- everything-rs splits its workspace into `ev-core` (index, query language, search, persistence), `ev-ntfs`, `ev-cli` and `ev-gui`; its snapshot is versioned and checksummed with atomic writes and saved USN positions for replay at startup. — [everything-rs README](https://github.com/Viper241/everything-rs)
- EverythingX (macOS and Linux): `everythingxd` daemon, GUI and `ev` CLI; the Linux daemon needs root for fanotify (kernel 5.9+); on macOS Full Disk Access must be granted manually to the daemon; it also runs an occasional full rescan to catch missed changes. — [EverythingX](https://pkg.go.dev/github.com/AlanKK/everythingx)
- Linux privilege boundary: since Linux 5.13 `fanotify_init()` can be called without CAP_SYS_ADMIN, but unprivileged groups may mark only inodes; `FAN_MARK_MOUNT` and `FAN_MARK_FILESYSTEM` are not permitted, and unlimited queue/marks are unavailable. — [fanotify_init(2)](https://man7.org/linux/man-pages/man2/fanotify_init.2.html)
- macOS: the system never prompts for Full Disk Access, users must enable it in System Settings; a privileged helper appears in the list but stays disabled until the user ticks it; developers report a launchd-launched root helper being denied raw device access until the main app had Full Disk Access, and reduced permissions after migrating from SMJobBless to SMAppService. SMAppService requires macOS 13 or later. — [Apple forums 704206](https://developer.apple.com/forums/thread/704206), [Apple forums 802650](https://developer.apple.com/forums/thread/802650), [Apple forums 762901](https://developer.apple.com/forums/thread/762901), [Apple forums 739940](https://developer.apple.com/forums/thread/739940)
- Lokii's index is per-volume shards (external and network volumes cached for offline search) with an FSEvents stream, checkpointed offline delta replay and inode-based directory rename tracking. — [Lokii README](https://raw.githubusercontent.com/huangy7/lokii/main/README.md)
- Integration surface of the incumbent: Everything 1.5's SDK (version 3) talks over a local named pipe, `\\.\PIPE\Everything IPC`; Everything 1.4's SDK (version 2) uses window messages; Everything must be running; ETP is the network protocol. — [voidtools SDK](https://voidtools.com/support/everything/SDK), [voidtools forum: Everything 1.5 SDK](https://www.voidtools.com/forum/viewtopic.php?p=75613)
- The PowerToys Run plugin for Everything (lin-ycv/EverythingPowerToys) bundles voidtools' official `Everything64.dll`/`EverythingARM64.dll` SDK and does not work with the Lite build because Lite has no IPC. Flow Launcher's repository describes built-in support for Everything and Windows Index. — [EverythingPowerToys](https://github.com/lin-ycv/EverythingPowerToys/releases/tag/v0.80.0), [Flow Launcher](https://www.github.com/Flow-Launcher/Flow.Launcher)
- A Rust port of the Everything IPC SDK exists (`everything-ipc` 0.1.3), though its pipe module implements only `get_folder_size()`. — [everything-ipc on docs.rs](https://docs.rs/everything-ipc/0.1.3/src/everything_ipc/lib.rs.html)
- Cardinal provides a global hotkey (Cmd+Shift+Space) and Quick Look preview on macOS. — [Cardinal](https://github.com/cardisoft/cardinal)

### Inferences
- Recommended shape, which is what the working examples already do:
  - `core` library crate: index, query language, matcher, snapshot format, wire protocol. No platform code.
  - Per-platform source crates: NTFS/USN (Windows), FSEvents plus bulk scan (macOS), fanotify plus walk (Linux), behind one "initial enumeration plus change stream" trait.
  - `daemon` binary: the only privileged component, read-only access to volumes, owns the index, serves the protocol on a named pipe (Windows) or Unix domain socket (macOS/Linux).
  - `cli` and `gui` binaries: unprivileged clients. The GUI can be per-platform native or one toolkit without touching the daemon.
- A single-process mode is still worth having: with no service installed, the same core can run in-process using a plain directory walk and `notify`, which gives a portable, unprivileged, slower fallback and keeps the library API honest.
- IPC cost is acceptable but visible: 3.9 ms per round trip (everyfind) is small against a 50 ms budget and large against a 0.3 ms scan. Returning a count plus a window of rows keeps payloads small; shared memory or an mmap'd snapshot the GUI opens read-only would remove the copy for large result pages.
- The cross-user filename leak is a design decision to make explicitly, not discover later. Options: restrict the pipe to the installing user or administrators (everyfind's ACL switch), or filter results per caller as plocate does (expensive on NTFS because the MFT route bypasses ACLs by construction).
- Linux needs a privileged piece for whole-filesystem watching: unprivileged fanotify cannot place filesystem or mount marks. A small root (or CAP_SYS_ADMIN-scoped) systemd service is the realistic route; the unprivileged fallback is inotify via `notify` with its per-directory watch limits.
- macOS does not need raw-volume access for a good index (Lokii and Cardinal use scanning plus FSEvents), but it does need Full Disk Access granted manually to whichever binary reads the disk, and the onboarding flow must walk the user to System Settings.
- Launcher integration: the cheapest high-leverage move on Windows is to expose an interface existing Everything plugins can already talk to (the 1.5 named-pipe protocol or an SDK-compatible DLL), since PowerToys Run and Flow Launcher integrations are built on voidtools' SDK. Whether that protocol is documented well enough to reimplement, and whether voidtools' licence terms permit a compatible DLL, was not checked. Otherwise, a stable JSON-over-pipe protocol plus the CLI covers Raycast, Alfred and KRunner, which generally shell out or use small script extensions.
- An MCP endpoint (as UFFS ships) is nearly free once the daemon protocol exists and is topical in 2026.

### Gaps
- Raycast, Alfred and KRunner integration mechanisms were not researched; no sources found in the searches run.
- I did not verify how Flow Launcher's Everything support is implemented or which SDK version it uses.
- The exact capability set needed for fanotify filesystem marks (CAP_SYS_ADMIN versus narrower) is implied by the man page's unprivileged restrictions but not stated as a single sentence there.
- No authoritative Apple statement was found on whether an SMAppService daemon can hold Full Disk Access independently of the main app; the forum threads show conflicting developer experiences.
- Windows-specific details of a least-privilege service (running as a restricted service account with only volume-read rights rather than LocalSystem) were not researched.

---

## 6. Lessons from prior attempts

### Takeaway
The recurring failure modes are scope creep, no on-disk snapshot, wasteful per-entry layout, and treating the result list and sorting as an afterthought; the recurring success pattern is a narrow tool (names, sizes, dates) with a privileged daemon, brute-force SIMD search and pre-sorted entries. 2026 has a crowd of young Rust clones, none of which is yet cross-platform with full live indexing on all three operating systems.

### Cited Findings
- Spacedrive: v1 "became unmaintainable by early 2025"; a custom CRDT sync implementation never finished; v2 was a ground-up rewrite whose first alpha shipped 26 December 2025 (macOS and Linux, Windows planned for alpha.2) and which never reached a stable release; the March 2026 v3 announcement says v2 built working P2P but could not ship a stable release, and v3's lesson is to "ship the search index now, add cross-device sync later". — [Spacedrive v2 history](https://v2.spacedrive.com/overview/history), [Spacedrive v3 launch](https://spacedrive.com/blog/spacedrive-v3-launch)
- goz (Rust, Windows only): faster than Everything 1.5 in its own tests but slower to become complete at startup (30-32 s versus 3.0 s) because it has no saved index; design principle "a cache that cannot prove it is coherent must rebuild itself", with every sync-loss path ending in an explicit state (in sync, rescanning, offline); hard links need a separate walk with `FindFirstFileNameW`/`FindNextFileNameW` because a USN record names only one link; identical machine code ran slower after unrelated nearby changes (suspected 64-byte fetch-window alignment), which motivated an algorithmic change rather than micro-tuning; the installer is unsigned and triggers SmartScreen. — [goz DESIGN.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/DESIGN.md), [goz BENCHMARKS.md](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md), [goz README](https://github.com/mustafaahci/goz)
- everyfind (Rust, Windows only, v0.1, 3 stars): MFT enumeration through `FSCTL_ENUM_USN_DATA` returns no timestamps, so there are no date filters; hard-linked files are indexed under one name; unpaired UTF-16 surrogates are replaced with U+FFFD; performance drops about 4x on battery or a Balanced power plan; one volume per daemon. — [everyfind README](https://github.com/kyo5uke/everyfind)
- everything-rs (Rust, egui, 0 stars, 3 commits): pre-sorting at build time removed a 1.9 s sort; ASCII-only case folding; unprivileged full walk of `C:\` takes 3.5-5 minutes and is I/O and antivirus bound; no service, hotkeys, IPC or content search. Its README headline ("~12 ms queries") does not match its own measured table (18.9-35.6 ms). — [everything-rs README](https://github.com/Viper241/everything-rs)
- UFFS (Rust): full live support on Windows only; macOS and Linux builds do offline MFT analysis only. It version-stamps benchmarks and publishes regressions (two workloads slower than its own earlier baseline). — [uffs.io](https://uffs.io/)
- Other Rust attempts surfaced with self-reported figures: SearchEverything (about 13 MB private memory with 3.8M files loaded, 15-30 ms searches, macOS experimental), FileCraft (about 1.6 GB at 13M entries), UltraSearch (MFT enumeration plus Tantivy content indexing in a multi-process design). — [SearchEverything](https://github.com/TheWindSing/SearchEverything), [FileCraft](https://github.com/freewright-dev/FileCraft), [UltraSearch](https://github.com/Dicklesworthstone/ultrasearch)
- Cardinal (Rust and Tauri, MIT, 1.8k stars, 871 commits, 49 open issues): the most adopted Rust project in this space, macOS 12+ only, with an Everything-compatible query syntax layer (path scoping, extension and size filters, Finder tags, content search, globstar). — [Cardinal](https://github.com/cardisoft/cardinal)
- Lokii (Rust core, Swift/AppKit UI, MIT): macOS only; positions itself against Spotlight's delayed indexing of hidden, nested, external and network folders. — [Lokii README](https://raw.githubusercontent.com/huangy7/lokii/main/README.md)
- EverythingX (Go): covers macOS and Linux but not Windows; drives mounted after the service starts are not indexed until restart or rescan; no musl support; a periodic full scan backs up the event stream. — [EverythingX](https://pkg.go.dev/github.com/AlanKK/everythingx)
- FSearch (C, GTK3, 4.6k stars): its Flathub listing says that because of Flatpak sandboxing it cannot find every file on the system; sorting by Type can be very slow. — [FSearch on Flathub](https://flathub.org/apps/io.github.cboxdoerfer.FSearch), [FSearch on GitHub](https://github.com/cboxdoerfer/fsearch)
- Zed: the Windows port took far longer than expected because of platform differences. — [The Register](https://www.theregister.com/2025/08/22/everything_is_different_on_windows/)
- Ghostty: five GUI rewrites before settling on native UI per platform. — [Mitchell Hashimoto](https://mitchellh.com/writing/ghostty-gtk-rewrite)

### Inferences
- **No existing project is a three-platform live indexer.** Windows-only: goz, everyfind, everything-rs, UFFS (live), FileCraft, UltraSearch. macOS-only: Cardinal, Lokii. macOS plus Linux: EverythingX. Linux: FSearch, plocate. The gap the engineer is aiming at is real, and the reason is visible: each OS needs a different privileged enumeration and change-tracking path, so "cross-platform" is three back ends sharing an index, not one code path.
- **Scope discipline is the main survival factor.** Spacedrive is the cautionary tale (sync, P2P, CRDTs before a shippable index). The projects that work do names, sizes and dates only. Content search, cloud drives and AI features appear in the least-proven projects.
- **Persist the index.** goz's 30 s start versus Everything's 3 s is the clearest single-feature gap; snapshot plus USN/FSEvents replay from a saved cursor is table stakes, with a full rebuild as the provably-safe fallback.
- **Sorting and result handling decide perceived speed.** Both goz and everything-rs found the expensive cases were huge result sets and sorts, not matching.
- **Correctness tail is long and Windows-specific:** hard links, journal wrap, volumes appearing and disappearing, unpaired surrogates, Unicode case folding beyond ASCII, timestamps missing from USN enumeration (needing raw `$MFT` reads or lazy metadata fill).
- **Benchmark honesty is a differentiator.** UFFS and goz publish methodology, caveats and regressions; everything-rs's headline contradicts its own table. For a project whose pitch is "faster than Everything", reproducible benchmarks on disclosed hardware are part of the product.
- Many of these repositories are weeks or months old with single-digit stars; their existence shows the idea is tractable for one developer in Rust (possibly with heavy AI assistance), not that any has reached Everything's reliability.

### Gaps
- Orange (Rust/Tauri cross-platform search), Yazi's search and Zed's file finder were named in the brief but not researched this session; no sources were retrieved for them.
- I found no post-mortem explaining why any specific Everything clone stalled; the "why some stalled" question is answered only by inference from scope and missing features.
- Star counts and commit counts are snapshots from the GitHub pages as fetched; release dates were mostly not shown on those pages.
- FSearch's current development status (0.3 line, GTK4 port, file monitoring) was not confirmed.

---

## 7. Distribution and trust for a tool that needs elevated privileges

### Takeaway
Signing is unavoidable friction rather than a large cost: on Windows nothing short of accumulated reputation removes SmartScreen warnings any more (EV lost its instant bypass in 2024), and the cheapest Microsoft route is closed to individual developers outside the USA and Canada. An unsigned binary that installs a SYSTEM service and reads raw volumes is the profile most likely to be blocked by SmartScreen and flagged by heuristic antivirus.

### Cited Findings

**Windows** (Microsoft Learn page updated 2026-11-10)
- Azure Artifact Signing (formerly Trusted Signing): about $9.99/month; organisations in the USA, Canada, EU and UK; **individual developers in the USA and Canada only**; no hardware token; does not provide instant SmartScreen trust, reputation builds across consistently signed releases. — [Microsoft Learn: code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- OV certificates: typically $150-300/year; since June 2023 keys must be on an HSM or hardware token; SmartScreen behaviour the same as Azure Artifact Signing. — [Microsoft Learn: code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- EV certificates: $400+/year; the instant SmartScreen bypass "was removed in 2024"; paying the premium solely to avoid SmartScreen is "no longer justified". — [Microsoft Learn: code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- Microsoft Store: MSIX packages are re-signed by Microsoft for free with no SmartScreen warnings and a free developer account; MSI/EXE installers submitted to the Store must be signed by the publisher with a certificate chaining to a Trusted Root Program CA. — [Microsoft Learn: code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- Unsigned: "Strong SmartScreen block; enterprises may block entirely". Self-signed blocks installation for public users. — [Microsoft Learn: code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- SignPath Foundation offers free OV-level code signing for qualifying open-source projects through a managed pipeline. — [Microsoft Learn: code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- A Microsoft Q&A answer confirms a non-incorporated sole trader outside the USA/Canada (the example was Irish) is treated as an individual and does not qualify. — [Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/5915697/can-an-irish-sole-trader-(non-incorporated)-qualif)
- Conflict: a CA's marketing pages still describe EV as giving immediate SmartScreen reputation, contradicting Microsoft's documentation. — [SSL.com](https://ssl.com/certificates/iv-ev-code-signing/buy/)
- Current practice among the clones: goz and everything-rs ship unsigned and warn users about SmartScreen; UFFS has no code signing yet and compensates with SHA256 checksums, per-crate CycloneDX SBOMs, SLSA build-provenance attestations and WinGet distribution. — [goz](https://github.com/mustafaahci/goz), [everything-rs](https://github.com/Viper241/everything-rs), [uffs.io](https://uffs.io/)

**Antivirus**
- Rust developers report Microsoft Defender machine-learning detections (names ending `!ml`) deleting their unsigned builds while almost no other engine on VirusTotal flags them; the remedy is submitting to Microsoft's false-positive portal. — [Rust users forum](https://users.rust-lang.org/t/trojan-win32-bearfoos-a-ml/137445), [textslashplain: Defender false positives](https://textslashplain.com/2026/01/27/microsoft-defender-false-positives/)
- Raw-disk reading and MFT parsing are a documented attacker technique for bypassing ACLs, file locks and audit logs, which is why security tooling treats them as suspicious. — [eSecurity Planet](https://www.esecurityplanet.com/news/edr-blind-spots-workday/)

**macOS**
- Distribution outside the Mac App Store with Developer ID requires Apple Developer Program (or Enterprise) membership, a Developer ID certificate and notarisation; notarisation needs the hardened runtime and a secure timestamp. An Apple engineer mentions that a programme fee waiver exists, without eligibility details. — [Apple: Developer ID](https://developer.apple.com/support/developer-id), [Apple forums 746992](https://developer.apple.com/forums/thread/746992)
- Full Disk Access is never prompted for; users must enable it by hand, including for helpers. — [Apple forums 704206](https://developer.apple.com/forums/thread/704206)

**Linux**
- Flatpak's `host` filesystem permission gives access to top-level paths under `/` except reserved ones. — [Flatpak sandbox permissions](https://flatpak-docs.readthedocs.io/en/latest/sandbox-permissions.html)
- FSearch's Flathub build states it cannot find every file on the system because of sandboxing and has limited features. — [FSearch on Flathub](https://flathub.org/apps/io.github.cboxdoerfer.FSearch)
- File monitoring does not fire on document-portal paths; fanotify support in FUSE would fix it but is not planned. — [GNOME Discourse](https://discourse.gnome.org/t/gio-file-monitor-never-fires-on-flatpak-document-portal-paths/34258)
- EverythingX ships an apt repository (keeping the five newest versions), has no dnf/zypper repository yet, requires systemd and glibc, and runs its daemon as root. — [EverythingX](https://pkg.go.dev/github.com/AlanKK/everythingx)

### Inferences
- For a UK-based individual maintainer, Azure Artifact Signing is unavailable unless the project signs as a registered organisation (UK organisations are eligible). The realistic options are: apply to SignPath Foundation (free for qualifying open source), buy an OV certificate ($150-300/year plus token or cloud HSM), or form a company and use Azure at about $120/year.
- The Microsoft Store's free MSIX signing is attractive for the GUI but an awkward fit for a component that installs a SYSTEM service and reads raw volumes; whether a packaged app can ship such a service through the Store was not verified. A split is plausible: signed installer for the service, Store or portable build for the unprivileged mode.
- Expect SmartScreen warnings for the first weeks of every new signing identity regardless of what is paid, so start signing early and never change identity.
- A privileged-daemon design helps trust on all three systems: the elevated, raw-disk code is one small read-only binary that can be audited, reproducibly built and attested (SBOM plus SLSA provenance as UFFS does), while the GUI needs no privileges.
- On Linux the root daemon cannot live inside a Flatpak. A workable split is native packages (deb, rpm, AUR) for the daemon and CLI, with the GUI optionally as a Flatpak or AppImage that talks to the daemon's socket; the Flatpak-only experience would be the unprivileged, limited mode, as FSearch's is.
- An unprivileged fallback mode (plain walk plus `notify`) is also a distribution asset: users and antivirus engines can try the tool without granting anything, and elevation becomes an explicit, explained opt-in.

### Gaps
- The current Apple Developer Program price (commonly $99/year) was not confirmed in any source retrieved this session; neither were fee-waiver eligibility rules for open-source projects.
- SignPath Foundation's eligibility criteria and waiting time were not checked.
- No documented case was found of an open-source MFT-reading search tool being flagged by a named antivirus product; the antivirus risk is inferred from general reports about unsigned Rust binaries and raw-disk heuristics.
- Whether Flatpak can be granted enough for fanotify filesystem marks via any portal or permission was not confirmed; AppImage and Snap specifics were not researched.
- Azure Artifact Signing dollar prices on Azure's own pricing page rendered as placeholders; the $9.99/month figure comes from Microsoft Learn.
