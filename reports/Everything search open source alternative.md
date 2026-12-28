# Build for three platforms, not speed

Everything is Windows-only, and as of December 2026 no mature open-source tool matches it on Windows, macOS and Linux from one codebase. Good single-platform alternatives exist: FSearch on Linux, Cardinal on macOS, and young projects such as Lertaro and goz on Windows. The cross-platform attempts are dormant, weeks old, or don't keep an index. Building one is feasible, and the gap is real, but "faster than Everything" is the weakest reason to do it: its users don't complain about speed, and at least one Rust clone already claims to beat it. The stronger case is one tool with the same syntax and behaviour on every OS, open code, live updates and sustained maintenance. Rust is a sound choice for the core, though data layout decides memory use and platform APIs decide freshness, whatever the language. The evidence supports a small privileged indexing daemon, a compact in-memory name arena searched by brute-force SIMD, a memory-mapped snapshot, and thin unprivileged clients. Two limits can't be engineered away: Linux keeps no record of changes made while the indexer was off, and macOS has no fast file table to read. Nearly all performance figures below come from vendors or project authors, and none was independently reproduced.

## Everything stays on Windows, and nobody has replaced it everywhere

voidtools supports [Windows XP through 11](https://www.voidtools.com/faq/) and ships [only Windows builds](https://www.voidtools.com/downloads/). A forum thread asking for a Linux version has run [since 2018 without a reply from the developer](https://voidtools.com/forum/viewtopic.php?p=80306). Wine is no way round it, since one user found that Everything [did not recognise ext4 drives](https://www.voidtools.com/forum/viewtopic.php?p=65832).

Everything is also not open source, although that may change. In May 2025 its author said he would [open it in stages](https://voidtools.com/forum/viewtopic.php?p=75499): the command-line tool, then version 1.4, then 1.5. Nineteen months later the CLI, SDK and server plugins are public under MIT, but [no repository contains the main application](https://github.com/voidtools?tab=repositories). **If that source appears under a permissive licence, the case for a Windows engine written from scratch weakens sharply.**

| Tool | Platforms | Licence | Status in December 2026 |
|---|---|---|---|
| [FSearch](https://github.com/cboxdoerfer/fsearch) | Linux, BSD | GPL-2.0 | 4,609 stars; live monitoring [added in July 2026](https://github.com/cboxdoerfer/fsearch/releases) |
| [Cardinal](https://github.com/cardisoft/cardinal) | macOS | MIT | 1,843 stars; Rust and Tauri; Everything-style syntax; no release since March |
| [Lertaro](https://github.com/Lertaro/Lertaro) | Windows | MIT | 1,661 stars; C#; under five months old |
| [goz](https://github.com/mustafaahci/goz) | Windows | MIT | 66 stars; Rust; modelled on Everything 1.5 |
| [EverythingX](https://github.com/AlanKK/everythingx) | macOS, Linux | MIT | 40 stars; Go; root daemon on Linux |
| [Orange](https://github.com/naaive/orange) | All three | GPL-3.0 | 1,796 stars; last release 2022, last push 2023 |
| [PierrunoYT/Anything](https://github.com/PierrunoYT/Anything) | All three | GPL-3.0+ | 46 stars; ten weeks old; no documented live updates on macOS or Linux |
| [HrshD1eux/anything](https://github.com/HrshD1eux/anything) | All three | GPL-3.0 | 22 stars; eleven days old; claims live updates on all three |
| [Drill](https://github.com/yatima1460/Drill) | All three | GPL-2.0 | 284 stars; walks the disk on each search, with no index |

The last entry to claim everything, HrshD1eux/anything, deserves a hands-on test before you write any code. It has the right shape on paper, but eleven days of history says nothing about reliability.

If you only need a tool today, keep Everything on Windows and use FSearch on Linux and Cardinal on macOS.

## The gap is consistency and upkeep, not milliseconds

Demand is steady and specific. Hacker News users call Everything [the only tool they miss on macOS and Linux](https://news.ycombinator.com/item?id=18843933), and want a Linux equivalent with [a similar GUI and filter syntax](https://news.ycombinator.com/item?id=46941101). The February 2026 discussion was [overwhelmingly positive about speed](https://news.ycombinator.com/item?id=46938615); its complaints concerned memory, database rewrites and RAM-bound content indexing. Reddit was inaccessible to the researchers, so this picture omits a major venue.

Speed is also already contested. goz reports `*.dll` in [56 ms against 376 ms for Everything 1.5](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md), and a sort by size in 62 ms against 495 ms. That hasn't made it popular.

**Memory is harder to beat than it looks.** voidtools quotes [about 100 MB of RAM per million files](https://www.voidtools.com/faq/), and one user measured [about 146 MB](https://www.voidtools.com/forum/viewtopic.php?p=43869). In goz's own test, the Rust tool committed [494 MB against Everything's 400 MB](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md) for roughly 4.85 million entries. UFFS, also in Rust, uses [about 181 MB per million records](https://uffs.io/).

The features worth adding are the ones Everything's design makes difficult:

| Opening | Evidence |
|---|---|
| Ranked fuzzy search | The author found fuzzy matching [not very useful without ranking](https://www.voidtools.com/forum/viewtopic.php?p=30619) and has shipped only a soundex modifier |
| Per-user privacy | [Any local user](https://www.voidtools.com/support/everything/everything_service/) can list every NTFS filename through its service |
| Storage outside NTFS and ReFS | Folder and network indexes rely on [a 64 KB change buffer and a nightly rescan](https://www.voidtools.com/support/everything/indexes/) |
| Continuity | The author wrote in 2020 that it was [growing too large to manage alone](https://www.voidtools.com/forum/viewtopic.php?p=30437) |

"The same features" needs trimming. Everything 1.5 documents [well over 200 search functions](https://www.voidtools.com/support/everything/search_functions/), and matching them all would swallow the project. A credible first version needs substring search as you type, AND/OR/NOT, wildcards, regex, path matching, `ext:`, `size:` and `dm:` filters, instant sorting, file actions from the results, and a CLI with JSON output. Keeping Everything's syntax for these lets existing habits carry over.

## Each operating system sets a different ceiling

An instant index needs two things from the OS: a quick way to list every file, and a reliable record of changes, including those made while the indexer was off. Only Windows supplies both.

| | Windows (NTFS) | macOS (APFS) | Linux |
|---|---|---|---|
| First index | Read the Master File Table (MFT) directly | Crawl directories | Crawl directories |
| Estimate for 1M files | 1–5 s | 2–10 s warm; 10–60 s cold | 0.2–2 s warm; several to tens of seconds cold |
| Live changes | USN change journal | FSEvents | fanotify, or inotify per directory |
| Catch-up after downtime | Yes, until the journal wraps | Yes, but advisory | None; rescan |
| Permission needed | Administrator or a service | Full Disk Access for full coverage | Root for whole-disk watching |

*The timings are estimates from author-reported and synthetic benchmarks, with low to medium confidence. No controlled whole-disk measurement was found.*

**Windows is the strongest platform.** One disk-usage tool reports reading about [4 million files from the MFT in 3.4 seconds, against 20 seconds for a directory walk](https://pbxscience.com/disktree-shopify-founders-open-source-disk-cleaner-scans-4-million-files-in-3-4-seconds/). Parse the raw MFT instead of using Microsoft's enumeration call, because the records that call returns [contain no file size or modified date](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ns-winioctl-usn_record_v2). Live updates have the same omission, so a changed file needs a follow-up lookup. The journal is [trimmed at a size limit](https://learn.microsoft.com/en-us/windows/win32/fileio/creating-modifying-and-deleting-a-change-journal), so a full rebuild must always be available as a fallback. FAT, exFAT and network drives get none of these benefits.

**macOS can match freshness but not the first index.** FSEvents lets an app [replay changes since a stored event ID](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/UsingtheFSEventsFramework/UsingtheFSEventsFramework.html), but Apple calls the list "advisory" and recommends periodic full sweeps. Projects such as [Lokii](https://raw.githubusercontent.com/huangy7/lokii/main/README.md) and [noahdunnagan/fsearch](https://github.com/noahdunnagan/fsearch/wiki) crawl once and then follow events. macOS [never prompts for Full Disk Access](https://developer.apple.com/forums/thread/704206), so onboarding must send users to System Settings.

**Linux walks directories quickly but forgets everything.** Watching a whole filesystem with fanotify [requires `CAP_SYS_ADMIN`](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html), and unprivileged processes [can mark only individual inodes](https://man7.org/linux/man-pages/man2/fanotify_init.2.html). Neither fanotify nor inotify saves events for later. FSearch therefore [rescans monitored folders at launch](https://github.com/cboxdoerfer/fsearch/wiki/Database-update). The practical answer is a root service that starts early in boot and compares a fast rescan with the saved index. [Kerything](https://github.com/Reikooters/kerything) shows that reading ext4 metadata directly is possible, but it needs root and separate code for each filesystem, so it shouldn't be in a first version.

"Cross-platform" therefore means one engine with three separate back ends. Promise equal query speed and near-equal freshness across them, and don't promise an equal first index.

## Rust suits the core, but layout wins the memory contest

**Choose Rust, for practical reasons.** Its SIMD substring search library, [`memchr`](https://crates.io/crates/memchr), is mature and actively released, as are Microsoft's [`windows-sys`](https://crates.io/crates/windows-sys) bindings. A privileged process that parses on-disk structures also benefits from memory safety. The most relevant prior art is in Rust too, and goz, Cardinal and Lokii are MIT-licensed, so their approaches can be studied and reused.

The alternatives are workable but weaker here. C and C++ can match Rust's speed without its safety. Zig remains pre-1.0 and [reworked its I/O model in 2026](https://ziglang.org/download/0.16.0/release-notes.html). Go gives less control over memory: in a study of an in-memory key-value store, it [missed its latency target when memory was tight](https://arxiv.org/html/2405.11182v1) while Rust's throughput held.

Rust won't spare you the platform work. The popular [`notify`](https://github.com/notify-rs/notify) crate supports neither the USN journal nor fanotify, and the specialist crates are thinly used. Expect to write those layers yourself. Rust's GUI options are its real weakness.

### Scan one compact block of names

Per-keystroke search doesn't need a clever index. goz stores each distinct name once in [a single folded arena and scans it with `memmem`](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/DESIGN.md), at about 32 bytes per name. At a conservative [5.9 GB/s](https://github.com/ashvardanian/memchr_vs_stringzilla), one thread would cover a million names in about 5 ms and ten million in about 54 ms; several threads would cut that further. Those are calculations, not measurements.

Trigram indexes, which look up three-character fragments, excel at selective queries. [plocate](https://plocate.sesse.net/) searches 27 million files in 8 ms with one. They don't help with the first two characters typed, when the most files match, and they are harder to update live. Brute force must be good anyway, so start there.

**Memory savings come from what you leave out.** A parent index, a single copy of each name, and narrow size and date fields come to an estimated 50–60 bytes per file, plus 4 bytes for each precomputed sort order. Keeping a second lowercase copy raises that to 75–90. For contrast, everything-rs stores full paths and a lowercase copy, and uses [484 MB for 1.9 million objects](https://github.com/Viper241/everything-rs). The single-copy design is the only one that clearly beats Everything's 100 bytes, and it needs a custom case-insensitive matcher.

Three further rules follow from earlier projects:

| Rule | Why |
|---|---|
| Save a memory-mapped snapshot and replay changes at startup | goz keeps none and takes [30–32 s to be complete, against 3 s for Everything](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md) |
| Keep entries pre-sorted and return a count plus the visible rows | Sorting 1.9M names cost everything-rs [1.9 s until it moved to build time](https://github.com/Viper241/everything-rs) |
| Report committed memory, not resident | goz shows as little as 7 MB resident [over 494 MB committed](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md) |

### Split the daemon from the window

The working projects converge on one structure: a shared core library, a platform back end, a privileged daemon that owns the index, and unprivileged CLI and GUI clients connected by a local pipe or socket. Keep the daemon small and query-only. Restrict who may connect from the start, because it holds every filename on the disk. goz [accepts that any local user can search it](https://github.com/mustafaahci/goz), while plocate [filters results by each user's permissions](https://plocate.sesse.net/). Also offer an unprivileged mode that walks chosen folders, so people can try the tool before granting it anything.

**The GUI can erase the memory advantage.** goz's native Win32 window commits [6 MB](https://raw.githubusercontent.com/mustafaahci/goz/main/docs/BENCHMARKS.md). A small comparison with undisclosed methodology put idle memory at [about 88 MB for GPUI and 142 MB for Tauri](https://betterstack.com/community/guides/scaling-nodejs/gpui-rust-desktop-rendering/), which is as much as Everything's whole index for a million files.

Native interfaces over the shared core are the best technical answer, but three of them are a heavy load for one maintainer. Ghostty, which takes this route, [rewrote its GUI layer five times](https://mitchellh.com/writing/ghostty-gtk-rewrite). My recommendation is to start with one toolkit and let the daemon boundary keep it replaceable. **Slint is the first to prototype**: its list view [creates only visible rows](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/listview/), and it gained [tray icons and drag and drop in June 2026](https://slint.dev/blog/slint-1.17-released). Its desktop licence is [GPLv3 or royalty-free with attribution](https://slint.dev/blog/making-slint-desktop-ready), and no memory figures for it were found. egui is the fallback. Avoid Tauri if low memory is a headline promise.

## Maintenance is the real risk, so prove it in stages

Cross-platform attempts have tended to stall instead of failing technically. Orange stopped in 2023, and [allsee](https://github.com/TeodorZlatanov/allsee) went quiet after two weeks. Spacedrive, a much broader file manager, called its first version [unmaintainable](https://v2.spacedrive.com/overview/history) and later concluded it should [ship the search index first](https://spacedrive.com/blog/spacedrive-v3-launch). Content search, cloud sync and AI features should wait.

Distribution also needs early attention. Microsoft says unsigned software meets [a strong SmartScreen block](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options), and that even expensive EV certificates lost their instant bypass in 2024. Its $9.99-a-month signing service accepts individual developers only in the USA and Canada, though UK organisations qualify. A UK individual would need SignPath Foundation's free signing for qualifying open-source projects, or a conventional certificate at roughly $150–300 a year.

A staged plan exposes the biggest unknowns first:

| Stage | Build | Continue only if |
|---|---|---|
| 0 | Test HrshD1eux/anything, goz, Lokii and FSearch on your own machines | None is good enough to join instead |
| 1 | Core library and CLI over a plain directory walk | Committed memory is clearly under Everything 1.5's on the same files |
| 2 | Windows MFT and journal daemon, with snapshot | It stays correct through journal wraps, hard links and restarts |
| 3 | macOS and Linux back ends | Live updates survive dropped events and downtime |
| 4 | One GUI, tested with 10 million rows | Idle memory still supports the claim you want to make |

Benchmark against 1.5, not 1.4. It has been [in beta since May 2026](https://www.voidtools.com/forum/viewtopic.php?t=9787) and carries the faster search work.

## Conclusion

The project is worth doing if you want the same finder on every machine and are willing to maintain it for years. It isn't worth doing to beat Everything on Windows alone, where the incumbent is free and well liked, and where joining goz would get you further than starting again. The many clones that appeared in late 2026 show that a prototype is now cheap. What remains scarce is a tool people can trust to be complete and current after a crash, a full journal or a month switched off.

That changes what to compete on. Correct recovery, published benchmarks and a clear privacy model would set a new project apart more than another few milliseconds. The most useful next step is a small one: run stage 0, then measure the 50–60 byte layout on your own disk. If it doesn't hold up, the "less memory" claim goes, and the case rests on cross-platform consistency alone.
