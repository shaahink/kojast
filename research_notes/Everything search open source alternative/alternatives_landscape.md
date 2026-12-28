# Landscape of alternatives to voidtools "Everything" (state as of 2026-12-28)

Method notes for the report writer:

- GitHub figures (stars, license, language, last push, release dates) were pulled from the GitHub REST API on 2026-12-28. "Pushed" is the date of the last push to any branch. The source link for those figures is the repository itself.
- License is what GitHub's licence detector reports from the repo's licence file, cross-checked against the README where I read it. `NOASSERTION` means GitHub could not classify the file.
- Performance numbers are the projects' own claims unless stated otherwise. I did not run any of these tools.
- Reddit could not be searched or fetched (blocked to the crawler). User-demand evidence comes from Hacker News, the voidtools forum, blogs and project READMEs.
- The Arch Wiki page was blocked (Anubis), so the Linux built-in tools are sourced from project pages and secondary articles.
- Tools are tagged **[NAME]** for filename search, **[CONTENT]** for full-text search, **[LAUNCHER]** for launchers that delegate file search, and **[NO-INDEX]** for crawl-on-demand finders.

## 1. Is there an actively maintained, open-source tool giving Everything-style instant filename search on Windows, macOS AND Linux from one codebase?

### Takeaway
No. As of December 2026 there is no mature, actively maintained, open-source tool that delivers Everything-class search (whole-disk index, instant as-you-type, real-time updates) on all three platforms from one codebase. The only three-platform codebases are either dormant (Orange), weeks old with single-digit-to-double-digit stars (PierrunoYT/Anything, HrshD1eux/anything), index-less crawlers (Drill), or launchers where file search is one feature (Wox).

### Cited Findings

Three-platform (or near) candidates, all open source:

| Project | Platforms | Licence | Lang / GUI | Indexing | Real-time | Admin/root | Stars | Last release / push | Assessment |
|---|---|---|---|---|---|---|---|---|---|
| naaive/orange **[NAME+CONTENT]** | Win, macOS, Linux | GPL-3.0 | Rust, Tauri + React | Not documented; credits Tantivy, rust-kv, notify-rs | Claims "Monitor file changes in real time" | Not stated | 1,796 | Release v0.6.5 2022-05-01; pushed 2023-10-15 | Dormant for 3+ years; 32 open issues |
| PierrunoYT/Anything **[NAME]** | Win 10/11, Linux x64, macOS 11+ | GPL-3.0-or-later | Rust, egui | Windows: NTFS MFT via elevated helper, folder scan fallback. Linux/macOS: folder scan from `/` only | Windows only ("a second or two"); none documented on Linux/macOS | One UAC prompt for the MFT helper | 46 | v0.1.0 2026-12-20, v0.2.0 2026-12-23; repo created 2026-10-13 | 10 weeks old; Linux/macOS are "basic"; unsigned installers; ~1.6 GB RAM for 13M entries (own figure) |
| HrshD1eux/anything **[NAME + scoped content]** | Win, macOS, Linux | GPL-3.0 | Rust | Windows: parallel raw `$MFT` parse + USN journal. macOS: FSEvents, Linux: inotify, both via the `notify` crate | Yes on all three per README | Not checked | 22 | v0.8.3 2026-12-26; repo created 2026-12-17 | 11 days old at time of writing; also a disk-usage analyser and duplicate finder |
| yatima1460/Drill **[NO-INDEX]** | macOS 13+ (SwiftUI), Windows (Win32), Linux (GTK 3) | GPL-2.0 | Rust (rewritten from D) | No index; bounded worker pool walks prioritised roots, relies on OS file cache | Not applicable; results stream while the walk runs | No | 284 | CI-tagged releases 2026-12-02; pushed 2026-12-15 | Alive, but by design not an Everything-style index; list is incomplete until the walk ends |
| TeodorZlatanov/allsee **[NAME]** | Win, macOS, Linux | MIT | Rust, Tauri + Svelte | Walks directories the user points it at; in-memory trigram + FST + bitmap index | Not documented | No | 32 | Created 2026-02-05, last push 2026-02-18 | Two-week burst, then no activity |
| Wox-launcher/Wox **[LAUNCHER]** | Win, macOS, Linux | GPL-3.0 | Go, native GPU-rendered UI | README claims "Search 2M+ files with native previews"; backend not documented in README | Not documented | Not stated | 27,877 | v2.5.4 2026-12-23 | Very active, but a Raycast/Alfred-style launcher, not a results-list file finder |
| AlanKK/everythingx **[NAME]** | macOS + Linux only | MIT | Go; GUI + `ev` CLI + `everythingxd` daemon | Daemon keeps index from kernel events, plus occasional full scan | Yes: FSEvents (macOS), fanotify (Linux) | Linux fanotify needs root and kernel 5.9+ | 40 | Pushed 2026-12-21; repo created 2024-12-03 | Closest two-platform Unix attempt; no Windows |
| Textic/TExplorer | Windows + Linux | MIT | Rust, GPUI | File explorer with `$MFT` search on Windows | Not checked | Not checked | 18 | Pushed 2026-12-28; created 2026-11-26 | File manager first; no macOS |
| skyllc-ai/UltraFastFileSearch (UFFS) **[NAME]** | Live search Windows only; offline MFT analysis on macOS/Linux | MPL-2.0 | Rust; CLI, daemon, TUI, MCP server | Direct MFT read, persisted compact index | Background daemon | Not checked | 61 | v0.6.47 2026-11-11; pushed 2026-12-28 | Not cross-platform for live search |
| cboxdoerfer/fsearch **[NAME]** | Linux, BSD, initial macOS compatibility; no Windows | GPL-2.0 | C, GTK3 | Directory walk | Yes since 0.3 (fanotify/inotify) | No | 4,609 | 0.3.3 2026-12-22 | Most mature Unix tool, but not on Windows |

Sources for the table:
- Orange: platforms, feature list, credits, 32 open issues — [naaive/orange](https://github.com/naaive/orange); last release orange-v0.6.5 on 2022-05-01 and last push 2023-10-15 — [naaive/orange releases](https://github.com/naaive/orange/releases)
- PierrunoYT/Anything: platform table, MFT helper, folder scan on Linux/macOS, benchmarks, unsigned installers, presence of `AGENTS.md` and `CLAUDE.md` — [PierrunoYT/Anything](https://github.com/PierrunoYT/Anything); release dates — [releases](https://github.com/PierrunoYT/Anything/releases)
- HrshD1eux/anything: MFT + USN on Windows, FSEvents/inotify via `notify`, GPLv3, 6.0M-object benchmark — [HrshD1eux/anything](https://github.com/HrshD1eux/anything)
- Drill: D to Rust move, per-platform GUI toolkits, no background index, GPL-2.0 — [yatima1460/Drill](https://github.com/yatima1460/Drill)
- allsee: platforms, walk-and-index design — [TeodorZlatanov/allsee](https://github.com/TeodorZlatanov/allsee)
- Wox: "open-source, cross-platform alternative to Raycast and Alfred for Windows, macOS, and Linux", "Search 2M+ files with native previews" — [Wox-launcher/Wox](https://github.com/Wox-launcher/Wox)
- everythingx: "fast file name search tool for macOS and Linux", "started as an attempt to get Everything by Voidtools on a Mac", FSEvents/fanotify, root requirement — [AlanKK/everythingx](https://github.com/AlanKK/everythingx)
- TExplorer — [Textic/TExplorer](https://github.com/Textic/TExplorer)
- UFFS: "live NTFS on Windows; offline MFT analysis on macOS and Linux", MPL-2.0 — [skyllc-ai/UltraFastFileSearch](https://github.com/skyllc-ai/UltraFastFileSearch)
- FSearch — [cboxdoerfer/fsearch](https://github.com/cboxdoerfer/fsearch), [releases](https://github.com/cboxdoerfer/fsearch/releases)

Other points:
- `cxxsucks/SearchEverywhere`, listed on AlternativeTo as a cross-platform GUI searcher "combining the merits of find, locate and Everything", no longer resolves on GitHub; a copy with 0 stars and a last push of 2023-05-03 exists — [maleRjc/SearchEverywhere](https://github.com/maleRjc/SearchEverywhere); original listing via [AlternativeTo open-source alternatives](https://alternativeto.net/software/everything/?license=opensource)
- DawnlightSearch is listed on AlternativeTo as running on Windows, Linux and macOS, but the repo describes itself only as "A Linux version of Everything Search Engine", has 54 stars, and its last release was v0.1.2.6a on 2019-06-29 — [chg-hou/DawnlightSearch](https://github.com/chg-hou/DawnlightSearch); [AlternativeTo listing](https://alternativeto.net/software/dawnlightsearch/)
- Spacedrive (39,983 stars, Rust, Apache-2.0 per GitHub, pushed 2026-12-28) is a "cross-platform file explorer, powered by a virtual distributed filesystem", not an instant filename finder — [spacedriveapp/spacedrive](https://github.com/spacedriveapp/spacedrive)
- The author of FSearch states the structural reason: no Linux kernel or common filesystem facility lists all files without a recursive walk (NTFS has the MFT), and there is no persistent record of what changed while the indexer was not running (NTFS has the USN journal) — [HN comment, wander_homer, 2023-12-20](https://news.ycombinator.com/item?id=38709168)

### Inferences
- The realistic architecture for a cross-platform tool is a shared query engine and index format with three platform back ends: MFT + USN on Windows, fanotify (root) or inotify on Linux, and `getattrlistbulk`/`fts` walk + FSEvents on macOS. HrshD1eux/anything and PierrunoYT/Anything both converge on this shape, which suggests the design is well understood; what is missing is a project with years of hardening behind it.
- Speed parity on first index is achievable only on NTFS. On ext4/btrfs/APFS every general tool pays a full tree walk (seconds to minutes), so "parity" on Unix has to mean query latency and update latency, not cold-start time. Kerything is the one exception found: it parses ext4 inode tables directly (see section 2).
- The cross-platform candidates split GUI choices four ways (Tauri, egui, per-OS native, Go custom renderer). None has become a default choice.
- A large share of the candidates were created between October and December 2026 and ship multiple releases per week. PierrunoYT/Anything contains AI-agent instruction files. This looks like a wave of quickly produced, likely AI-assisted clones; star counts and release cadence for these should not be read as evidence of maturity.

### Gaps
- I did not run any candidate, so real-world index time, memory and correctness on Linux/macOS for the two "Anything" projects are unverified.
- Wox 2's file-search back end (own index versus OS index) is not documented in its README and was not verified.
- Whether Orange has an active fork was not checked.

## 2. Linux: which tool is closest to Everything, and what does it lack?

### Takeaway
FSearch is the closest and by far the most established. Its long-standing gap, real-time updates, was closed in 2026: version 0.3 (12 July 2026) added fanotify/inotify monitoring after a three-year release hiatus, and 0.3.3 shipped on 22 December 2026. It still indexes by walking the tree, is GTK3-only, has no Windows build and no content search. A cluster of small 2026 projects (Kerything, Kestrel, File Minnow, everythingx) go further on specific points, notably Kerything's direct ext4/NTFS metadata parsing, but none has more than 100 stars.

### Cited Findings

**Filename-search tools [NAME]**

| Project | Licence | Lang / GUI | Indexing | Real-time | Root | Stars | Last release / push | Reported weaknesses |
|---|---|---|---|---|---|---|---|---|
| FSearch (cboxdoerfer) | GPL-2.0 | C, GTK3 (min 3.24) | Directory walk with `stat` on every entry; index held in RAM and a file | Yes from 0.3: per-folder "Monitor" checkbox using fanotify or inotify | No | 4,609 | 0.3.3 2026-12-22; pushed 2026-12-24 | See list below |
| ANGRYsearch (DoTheEvo) | GPL-2.0 | Python 3, PyQt5 (v1) | Crawl into SQLite FTS4/FTS5 | No: manual or cron rebuild; README example is every 6 hours | No ("not recommended to run as root") | 1,161 | v1.0.4 2024-07-07; v2.0.0beta1 and beta2 2026-12-25 | ~2 min per 1M files; default cap of 500 results; fast mode cannot match substrings |
| Kerything (Reikooters) | GPL-3.0-or-later | C++26, Qt 6, optional KDE Frameworks 6 | Reads NTFS MFT and scans ext4 inodes directly from block devices; generic scanner for other mounted filesystems; in-memory bigram/trigram index | Yes, fanotify on mounted filesystems | Yes: privileged `kerythingd` daemon; GUI users join the `kerything` group | 76 | v2.10.0 2026-12-17 | Requires systemd; btrfs limited to mounted subvolumes; `fuseblk` (ntfs-3g) live updates unsupported; queue overflow marks index stale (F5 rescan); .deb targets Ubuntu 24.04 only |
| Kestrel (Stolly345) | MIT OR Apache-2.0 (README); GitHub detects Apache-2.0 | Rust, GTK4/libadwaita | Root systemd service `kestrel-indexd` indexes every local filesystem | Yes, fanotify | Yes (root service) | 28 | v0.9.43 2026-12-10 | It is a file manager with search built in, not a standalone finder; created 2026-10-26 |
| File Minnow (Puddings22) | MIT | Rust, GTK | Own index of chosen locations | Yes, inotify | No | 19 | v0.10.0 2026-12-24 | Created 2026-10-08; tiny user base |
| srcmkr/anything | MIT OR Apache-2.0 | Rust | Claims "Index 5 million files in 3 seconds" | Not checked | Offers "Install for all users" | 6 | v0.1.4 2026-12-26 | Created 2026-10-11 |
| everythingx (AlanKK) | MIT | Go | Daemon + occasional full scan | Yes, fanotify | Yes (root, kernel 5.9+) | 40 | Pushed 2026-12-21 | Wildcards without 3 literal characters scan the whole index ("a second or two") |
| deepin-anything (linuxdeepin) | GPL-3.0-or-later (GPL-2.0-only up to 5.0.15) | C | Source tree contains a `kernelmod` component alongside `index` and `server` | Not documented in README | Kernel module implies root install | 86 | 7.1.4 2026-12-22 | Tied to the Deepin desktop; README is minimal |
| gosearch (ozeidan) | GPL-3.0 | Go, CLI | Real-time index | Yes | Not checked | 82 | Pushed 2019-07-26 | Abandoned |
| DawnlightSearch | GPL-3.0 | C++, Qt | Not checked | Not checked | Not checked | 54 | Release 2019-06-29; pushed 2024-02-15 | Effectively dead |
| mention0/EverythingForLinux | none stated | C | Not checked | Not checked | Not checked | 37 | Pushed 2018-10-31 | Dead |
| plocate | Not stated on homepage | C++, CLI | Trigram posting-list index over an `updatedb` database; io_uring I/O | No (periodic `updatedb`) | Database built by system job | n/a (not on GitHub) | 1.1.25, 2026-09-06 | No GUI; stale between runs |
| Catfish (Xfce) | Not verified | Python, GTK | Uses the locate/plocate database, with slower live search outside it | No | No | n/a | Not verified | Inherits locate staleness |

Sources:
- FSearch release history: 0.2.3 (August 2023), 0.3-beta1 (11 April 2026), 0.3-beta2 (6 June 2026), 0.3 (12 July 2026), 0.3.1 (17 July 2026), 0.3.2 (20 September 2026), 0.3.3 (22 December 2026) — [FSearch releases](https://github.com/cboxdoerfer/fsearch/releases); "first stable update in nearly three years" — [Linuxiac](https://linuxiac.com/fsearch-returns-after-a-three-year-hiatus-with-version-0-3/); [AlternativeTo news, July 2026](https://alternativeto.net/news/2026/7/fsearch-0-3-adds-filesystem-monitoring-per-folder-indexing-improved-scan-logic-and-more/)
- FSearch 0.3 details: monitoring is per folder; works "only on platforms and filesystems that support fanotify or inotify"; the author advises against monitoring the root directory; database was almost completely rewritten and is not backward compatible; offline folders (unplugged USB drives) are detected and re-added; contributor PR #411 "Add compatibility for MacOS" — [FSearch releases](https://github.com/cboxdoerfer/fsearch/releases)
- FSearch indexing is "simply done by walking the filesystem"; "it's simply using stat on every file/folder" — [HN, wander_homer (author), 2023-12-17](https://news.ycombinator.com/item?id=38677336) and [2023-12-18](https://news.ycombinator.com/item?id=38679807)
- FSearch README: "based on GTK3"; long-term goal of console, GTK3 and Qt5 front ends with only GTK3 available; sorting by Type is slow; 137 open issues; the author uses Everything on Windows — [cboxdoerfer/fsearch](https://github.com/cboxdoerfer/fsearch)
- FSearch most-commented open issues: AppImage (29 comments, 2017), drag and drop (24, 2016), search focus (22), "OSX compatibility" (14, opened 2016), minimise to tray (9), read changes on Samba mounts (5), full text search (5), "Please keep developing Fsearch !" (6, opened 2024-10-22) — [FSearch issues](https://github.com/cboxdoerfer/fsearch/issues)
- User complaints before 0.3: "far from it's Windows based original Everything"; could not remove a deleted file from the index; "crappy drag'n'drop, no daemonization to minimize to system tray"; "I miss Everything :(" — [HN dzek69](https://news.ycombinator.com/item?id=38676858), [HN apt-get](https://news.ycombinator.com/item?id=38677106)
- A macOS MacPorts port of FSearch exists — [HN croemer, linking MacPorts](https://news.ycombinator.com/item?id=38676780)
- ANGRYsearch v1 design and limits — [DoTheEvo/ANGRYsearch](https://github.com/DoTheEvo/ANGRYsearch). The 2.0 betas are "the complete rewrite, for Arch Linux", split into `angry` (terminal version and updater, no Qt) and `angrysearch` (desktop), and the notes mention "hourly updates" — [ANGRYsearch releases](https://github.com/DoTheEvo/ANGRYsearch/releases)
- Kerything — [Reikooters/kerything](https://github.com/Reikooters/kerything)
- Kestrel: "about 2.1 million files in 5 seconds, ~230 MB of memory", "keeps it live through fanotify" — [Stolly345/kestrel](https://github.com/Stolly345/kestrel)
- File Minnow: "Real-time index ... (Linux inotify)", "No root, no network and no telemetry" — [Puddings22/File-Minnow-Linux](https://github.com/Puddings22/File-Minnow-Linux)
- srcmkr/anything — [srcmkr/anything](https://github.com/srcmkr/anything)
- deepin-anything: "derived from everything under Windows ... lightning-fast filename search function for Linux users"; licence change at 5.0.15; `src/kernelmod` directory — [linuxdeepin/deepin-anything](https://github.com/linuxdeepin/deepin-anything)
- gosearch — [ozeidan/gosearch](https://github.com/ozeidan/gosearch); DawnlightSearch — [chg-hou/DawnlightSearch](https://github.com/chg-hou/DawnlightSearch); EverythingForLinux — [mention0/EverythingForLinux](https://github.com/mention0/EverythingForLinux)
- plocate: trigram inverted index, io_uring, 27M entries searched in milliseconds, 1.1.25 dated 2026-09-06 — [plocate.sesse.net](https://plocate.sesse.net/); locate's index "is usually rebuilt via a cron job" — [HN Groxx, 2026-02-08](https://news.ycombinator.com/item?id=46938766)
- Catfish uses the locate/plocate database and can search outside it more slowly — [mundobytes comparison](https://mundobytes.com/en/Snoop-vs-Catfish-vs-fsearch-and-other-search-engines-on-Linux)

**Content / desktop-search tools [CONTENT]** (not Everything equivalents)
- Recoll indexes document content, has a Qt GUI, "Runs on most Unix-based systems, MS-Windows, and Mac OS X", and its indexer can run as a batch job or "a real-time indexing permanent task" — [recoll.org features](https://www.recoll.org/pages/features.html)
- KDE Baloo is Plasma's indexing framework for filenames, document content and metadata; KFind uses Baloo when available and otherwise scans recursively. Users report Baloo problems on btrfs — [mundobytes comparison](https://mundobytes.com/en/Snoop-vs-Catfish-vs-fsearch-and-other-search-engines-on-Linux); [EndeavourOS forum](https://forum.endeavouros.com/t/indexed-search-with-btrfs-not-baloo/29787.md). The Baloo mirror was pushed 2026-12-28 — [KDE/baloo](https://github.com/KDE/baloo)
- GNOME LocalSearch (formerly Tracker Miners) is integrated into Nautilus; mirror pushed 2026-12-28 — [GNOME/localsearch mirror](https://github.com/GNOME/localsearch)

**No-index CLI finders [NO-INDEX]**
- fd: "A simple, fast and user-friendly alternative to 'find'", 45,650 stars, Apache-2.0 per GitHub — [sharkdp/fd](https://github.com/sharkdp/fd)
- fzf: command-line fuzzy finder, 85,101 stars, MIT — [junegunn/fzf](https://github.com/junegunn/fzf)
- bfs: breadth-first `find`, 1,291 stars, 0BSD — [tavianator/bfs](https://github.com/tavianator/bfs)

**Why Linux is harder**
- inotify and fanotify still require walking the filesystem first to know what exists; eBPF does not avoid this — [HN, wander_homer](https://news.ycombinator.com/item?id=38679854)
- A voidtools forum user reported inotify is harder to use than the Windows change-notification system and that events can be missed under load — [voidtools forum, "Everything for linux ?"](https://voidtools.com/forum/viewtopic.php?p=80306)
- Forum users report a new in-kernel NTFS driver in Linux 7.1 (unverified user reports); Kerything's README says it tested the `ntfs3` driver and "the newer `ntfs` driver in kernel 7.1" — [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=80306); [Reikooters/kerything](https://github.com/Reikooters/kerything)

### Inferences
- With 0.3, FSearch now covers the two things users most often said were missing (live updates, and by extension removing deleted files from the index). Its remaining differences from Everything are: cold index cost (full `stat` walk), monitoring that is opt-in per folder and discouraged for `/`, no service/daemon mode, GTK3 only, no Windows.
- inotify-based tools (File Minnow, FSearch's inotify path) avoid root but need one watch per directory, which is why they index chosen folders. Whole-disk real-time coverage on Linux in practice means fanotify with root (Kerything, Kestrel, everythingx).
- Kerything is technically the most Everything-like design on Linux (raw metadata parse + kernel change feed + privileged daemon + unprivileged GUI), but its filesystem coverage is narrow (ext4 and NTFS for the fast path) and it has 76 stars.
- ANGRYsearch 2.0 appears to remain periodic rather than real-time, judging by the "hourly updates" wording in its beta notes.

### Gaps
- Baloo and LocalSearch internals (inotify use, default scope, filename-only mode) were not verified against primary documentation.
- Catfish licence, current version and release date were not verified.
- No independent benchmark of FSearch 0.3 monitoring was found.
- The deepin-anything kernel module's mechanism is not described in its README; I only confirmed the directory exists.

## 3. macOS: which tools exist, which are open source, and how do they index without an MFT?

### Takeaway
macOS now has the densest field of open-source "Everything for Mac" tools, led by Cardinal (MIT, 1,843 stars) and Cling (GPL-3.0 repo, 961 stars, but with paid Pro features and a README notice that public commits are paused). All of them use the same recipe: one full crawl (`getattrlistbulk` or `fts`) followed by FSEvents for live updates. None of the open-source macOS tools runs on Windows or Linux.

### Cited Findings

**Open-source macOS filename search [NAME]**

| Project | Licence | Lang / GUI | Initial index | Live updates | Permissions | Stars | Last release / push | Notes and weaknesses |
|---|---|---|---|---|---|---|---|---|
| Cardinal (cardisoft) | MIT | Rust + Tauri (Node front end) | Own walker crate (`fswalk`) | FSEvents (the `cardinal-sdk` crate depends on `objc2-core-services` with the `FSEvents` feature) | Not stated on repo page | 1,843 | v0.1.23 2026-03-24; pushed 2026-12-10 | Everything-compatible syntax layer; macOS 12+; 49 open issues; no release for 9 months |
| Cling (FuzzyIdeas / The Low-Tech Guys) | GPL-3.0 (repo) | Swift, SwiftUI | `fts_read` for local volumes, `FileManager` for external; memory-mapped `.idx` per scope | FSEvents, plus a catch-up journal | Softpedia changelog (2026-12-20) says it works without Full Disk Access | 961 | v3.7.7 2026-12-28 | Free tier capped at 500 results and limited scopes; Pro is EUR 15 lifetime; repo README says commits are paused |
| noahdunnagan/fsearch **[NAME+CONTENT]** | MIT | Rust; CLI + daemon + MCP server + library | `getattrlistbulk` crawl; names in one mmap'd file; trigram content index | FSEvents (~15 ms; churn-heavy folders delayed) | Full Disk Access needed to index everything | 2,266 | v0.2.2 2026-11-12 | No GUI; Apple Silicon binary only; created 2026-10-08; name collides with the Linux FSearch |
| Lokii (huangy7) | MIT | Rust core + Swift/AppKit via UniFFI | `getattrlistbulk`; mmap'd, per-volume sharded index | FSEvents with offline delta replay | Not stated | 318 | v0.2.7 2026-12-28 | macOS 13+; created 2026-10-02; names only |
| Oil Find (oil-oil) | MIT for the public code; Pro module is closed | Swift, AppKit | Own in-memory columnar index | FSEvents, catches up after restart | FDA optional | 118 | v1.8.2 2026-10-29; pushed 2026-12-26 | Apple silicon + macOS 14 only; Pro licence verified online daily |
| MacEverything (joshua-wu) | MIT | C++ daemon + SwiftUI | Parallel scan with `getattrlistbulk` | FSEvents | Not checked | 118 | v1.5 2026-06-16 | macOS 13+; README is in Chinese; no push since June 2026 |
| everything-mac (alesloa) | MIT | Swift (SwiftUI + AppKit) | Whole-disk index | FSEvents | Onboarding asks for FDA, can continue without | 40 | v0.7.2 2026-12-23 | Not notarised (Gatekeeper blocks first open) |
| miaosou (tianfeng66) | MIT | Swift | Not checked | Not checked | Not checked | 90 | Pushed 2026-10-22 | Chinese-language project |
| everythingx (AlanKK) | MIT | Go | Daemon | FSEvents | Not checked | 40 | Pushed 2026-12-21 | Also runs on Linux |

Sources:
- Cardinal: MIT, Tauri, macOS 12+, 1.8k stars, 49 issues — [cardisoft/cardinal](https://github.com/cardisoft/cardinal); FSEvents dependency — [cardinal-sdk/Cargo.toml](https://raw.githubusercontent.com/cardisoft/cardinal/HEAD/cardinal-sdk/Cargo.toml); changelog (0.1.23 reduces power consumption and makes the event watcher honour ignored paths; 0.1.22 adds `~/Library/CloudStorage` to default ignores "to avoid initial indexing delays") — [CHANGELOG.md](https://raw.githubusercontent.com/cardisoft/cardinal/HEAD/CHANGELOG.md); most-commented requests are sort/filter on column headers (11 comments), mail search (8), an HTTP API for the daemon, and better external and network volume indexing — [Cardinal issues](https://github.com/cardisoft/cardinal/issues)
- Cardinal user report: "slower to start-up than Everything but just as useful once running"; OneDrive files appear twice — [HN porker, 2026-02-08](https://news.ycombinator.com/item?id=46938824)
- Cling: licence, indexing mechanism, "between 60 and 100 MB of memory with 1.6 million files indexed", about 160 bytes per file on disk, free-tier scope limits, full rescan needed after a macOS update, and the notice "Commits to this repo have been paused because of blatant stealing" with work continuing privately — [FuzzyIdeas/Cling](https://github.com/FuzzyIdeas/Cling); pricing and Pro features — [lowtechguys.com/cling](https://lowtechguys.com/cling/); Cling 2.0 rewrite — [AlternativeTo news, April 2026](https://alternativeto.net/news/2026/4/fuzzy-file-finder-cling-2-0-debuts-with-rewritten-search-engine-new-filters-and-cli-tools); no-FDA note — [Softpedia changelog](https://mac.softpedia.com/progChangelog/LT-Cling-Changelog-143523.html)
- Conflict to flag: Cling's README says public commits are paused, yet GitHub shows a push and a v3.7.7 release on 2026-12-28 — [Cling releases](https://github.com/FuzzyIdeas/Cling/releases). I did not determine whether the public source matches the shipped binaries.
- Cling describes itself as not designed for finding all files matching complex queries, pointing to ProFind and HoudahSpot for that — [FuzzyIdeas/Cling](https://github.com/FuzzyIdeas/Cling)
- noahdunnagan/fsearch — [repo](https://github.com/noahdunnagan/fsearch); Lokii — [huangy7/lokii](https://github.com/huangy7/lokii); Oil Find — [oil-oil/oil-find](https://github.com/oil-oil/oil-find); MacEverything — [joshua-wu/MacEverything](https://github.com/joshua-wu/MacEverything); everything-mac — [alesloa/everything-mac](https://github.com/alesloa/everything-mac); miaosou — [tianfeng66/miaosou](https://github.com/tianfeng66/miaosou); everythingx — [AlanKK/everythingx](https://github.com/AlanKK/everythingx)

**Proprietary macOS tools**

| Tool | Type | How it searches | Price | Source |
|---|---|---|---|---|
| Spotlight / `mdfind` | Built in [NAME+CONTENT] | OS metadata index | Free | Users call it increasingly unreliable; one reports nothing in iCloud Drive is findable by name — [HN mistercow](https://news.ycombinator.com/item?id=38677408) |
| HoudahSpot 7 | Spotlight front end | "using the Spotlight index"; builds no database of its own | $39 one-time | [houdah.com](https://www.houdah.com/houdahSpot/) |
| Alfred | [LAUNCHER] | "relies on the same macOS metadata index as Spotlight" | Not checked | [Alfred help](https://alfredapp.com/help/troubleshooting/indexing) |
| Find Any File 2.7 | [NO-INDEX] | Scans the filesystem directly; finds files Spotlight does not; root mode for local disks | $6 shareware | [apps.tempel.org](https://apps.tempel.org/FindAnyFile/index.php) |
| EasyFind | [NO-INDEX] | Direct filesystem scan | Not checked | [Eclectic Light, 2021](https://eclecticlight.co/2021/02/04/spotlight-on-search-better-and-different-3rd-party-apps/) |
| ProFind | [NAME], cached | Builds cached indexes of arbitrary volumes on a schedule | Not checked | [echeng.com, 2024-02-03](https://echeng.com/articles/profind/) |

- In a 2021 test, Spotlight-based searches were effectively instant while a Find Any File search of the same folder took 37 seconds — [Eclectic Light](https://eclecticlight.co/2021/02/04/spotlight-on-search-better-and-different-3rd-party-apps/)
- A reviewer who used ProFind for a month called it "as close to Everything in functionality and performance as anything I've ever used on the Mac" but "not nearly as fast as Everything"; he notes Find Any File has no cached indexes — [echeng.com](https://echeng.com/articles/profind/)
- Find Any File's author lists caching of filesystem contents as a planned feature — [apps.tempel.org](https://apps.tempel.org/FindAnyFile/index.php)
- Conflict: an HN commenter says "Alfred does use its own index, instead of Spotlight's" — [HN lelandfe](https://news.ycombinator.com/item?id=41384388); Alfred's own documentation says it uses the Spotlight metadata index — [Alfred help](https://alfredapp.com/help/troubleshooting/indexing). The vendor documentation should be preferred.
- A voidtools forum moderator told a user asking for a Mac version that macOS lacks a service comparable to the one Windows gives Everything — [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=52553)
- An HN user's assessment: NTFS provides a journal of all filesystem events essentially for free, and "Mac APIs like FSEvents are not enough to recreate this" — [HN xnyan, 2024-08-28](https://news.ycombinator.com/item?id=41384926)

### Inferences
- The macOS indexing problem is solved well enough in practice: seven independent open-source projects use crawl + FSEvents and report sub-100 MB memory and millisecond queries. FSEvents persists event history across restarts (several READMEs describe "catch-up" or "offline delta replay"), which gives macOS something closer to a USN journal than Linux has. The 2024 HN claim that FSEvents is insufficient predates most of these tools.
- The remaining macOS pain points are operational rather than algorithmic: Full Disk Access prompts, notarisation, cloud-storage placeholder files (Cardinal ignores `~/Library/CloudStorage` by default), external/network volumes, and power use.
- Cardinal is the most credible fully open macOS option but is macOS-only by construction (its SDK targets only Apple triples) and has not cut a release since March 2026.
- Cling and Oil Find are open-core: the repositories are licensed GPL-3.0 and MIT respectively, but full functionality requires a paid licence.

### Gaps
- ProFind and EasyFind pricing, current versions and exact mechanisms were not verified from vendor pages (the Houdah comparison page failed to resolve).
- Raycast's file-search back end was not verified.
- Whether any macOS tool uses `searchfs` was not established; Find Any File's page does not say.
- No Hacker News discussion thread for Cardinal or Lokii was found; the Cling submissions drew 1 to 2 points.

## 4. Windows: open-source or free competitors

### Takeaway
On Windows the established free competitors (WizFile, UltraSearch, SwiftSearch, Listary) are all proprietary or non-commercial-licensed, and the popular open-source launchers (Flow Launcher, PowerToys Run, EverythingToolbar) depend on Everything or the Windows Search index rather than replacing it. Genuinely open-source MFT + USN engines exist as of 2026 (Lertaro, goz, UFFS, OmniSearch, Glint), but all are young and Windows-only.

### Cited Findings

**Proprietary or restricted freeware [NAME]**
- WizFile: "reads the hard drive's Master File Table (MFT) directly from the disk", keeps files in an in-memory database, updates results in real time; "free for personal use", commercial use needs a pay-what-you-want supporter code or an enterprise licence — [antibody-software.com/wizfile](https://antibody-software.com/wizfile/)
- WizFile user report: about 200 MB of memory against about 20 MB for Everything on the same system, with similar search speed — [MalwareTips thread](https://malwaretips.com/threads/everything-vs-ultrasearch.132496/page-3)
- UltraSearch (JAM Software): searches the NTFS MFT directly per a Softpedia testimonial quoted on the vendor page; Free edition is for non-commercial home use; Professional from EUR 24 per user per year; Windows only — [jam-software.com/ultrasearch](https://www.jam-software.com/ultrasearch)
- In a forum poll of 39 voters, Everything was preferred over UltraSearch 79.5% to 20.5% — [MalwareTips](https://malwaretips.com/threads/everything-vs-ultrasearch.132496/latest)
- SwiftSearch: source is published, but SourceForge lists the licence as Creative Commons Attribution Non-Commercial 2.0, so it is not open source in the OSI sense; latest version found is 7.5.1 (2019) — [SourceForge project](https://sourceforge.net/projects/swiftsearch); [Softpedia changelog](https://www.softpedia.com/progChangelog/SwiftSearch-Changelog-227240.html)
- Listary: free, proprietary, Windows-only file search and launcher — [Capterra](https://www.capterra.com/p/210465/Listary/)
- FileLocator Pro / Agent Ransack: a user describes it as using "extremely fast metadata table searching instead of requiring an index" — [HN rkagerer](https://news.ycombinator.com/item?id=38685634)

**Content search [CONTENT]**
- AnyTXT Searcher: free, proprietary, local full-text search; AlternativeTo listings disagree on whether it is Windows-only — [AlternativeTo DocFetcher alternatives](https://alternativeto.net/software/docfetcher/)
- DocFetcher: open-source desktop content search listed for Windows, Mac and Linux — [AlternativeTo](https://alternativeto.net/software/everything/?license=opensource)
- dnGrep (2,277 stars, GPL-3.0, pushed 2026-12-28) and grepWin (2,114 stars, GPL-3.0, pushed 2026-12-23) are open-source Windows grep GUIs; an HN user notes dnGrep "can also use everything" — [dnGrep/dnGrep](https://github.com/dnGrep/dnGrep); [stefankueng/grepWin](https://github.com/stefankueng/grepWin); [HN](https://news.ycombinator.com/item?id=38681205)

**Launchers and front ends that delegate file search [LAUNCHER]**
- PowerToys (143,171 stars, MIT): PowerToys Run's Windows Search plugin searches "files and folders that are indexed by the Windows Search Index service", and warns when indexing does not cover all drives. Microsoft says PowerToys Run is being superseded by Command Palette — [Microsoft Learn](https://learn.microsoft.com/en-us/windows/powertoys/run); [microsoft/PowerToys](https://github.com/microsoft/PowerToys)
- EverythingPowerToys (3,401 stars, EPL-2.0) is a community plugin connecting PowerToys Run to Everything — [lin-ycv/EverythingPowerToys](https://github.com/lin-ycv/EverythingPowerToys)
- Flow Launcher (16,482 stars, MIT, C#, v2.1.4 2026-09-20): "Supports Everything and Windows Index" — [Flow-Launcher/Flow.Launcher](https://github.com/Flow-Launcher/Flow.Launcher)
- EverythingToolbar (15,321 stars, v3.6.0 2026-12-17): "Everything integration for the Windows taskbar" — [srwi/EverythingToolbar](https://github.com/srwi/EverythingToolbar)
- Everything.NET (200 stars, MIT): "Voidtools Everything frontend with dark mode" — [stax76/Everything.NET](https://github.com/stax76/Everything.NET)
- Fluent Search is described by a user as "a frontend to everything" — [HN porridgeraisin](https://news.ycombinator.com/item?id=38677776)

**Open-source NTFS MFT / USN engines [NAME]**

| Project | Licence | Lang / GUI | Indexing | Real-time | Admin | Stars | Last release | Notes |
|---|---|---|---|---|---|---|---|---|
| Lertaro | MIT | C#, .NET 10, WPF | MFT on NTFS; also FAT32, exFAT, network shares | USN journal (NTFS and ReFS) | Admin once to install an NT indexing service | 1,661 | v5.15.2 2026-12-22 | Search + launcher; ships an Everything IPC compatibility service; repo created 2026-08-06; several guides only in Chinese |
| SwiftList | MIT | C# | Same description text as Lertaro | Not checked | Not checked | 477 | v4.2.2 2026-08-05 | No activity since Lertaro appeared |
| Glint (shadijhade) | MIT | Rust, self-drawn UI (no WebView2) | Index + change journal | Yes | Installs without admin; instant search is an "Extra tools" option | 722 | v1.1.0 2026-12-28 | A file explorer with search, folder sizes and treemap; also in Microsoft Store |
| OmniSearch (Eul45) | MIT | Tauri v2 + Rust + C++ engine | `DeviceIoControl` USN/MFT enumeration | USN journal watcher | Manifest requires Administrator | 628 | v0.1.16 2026-07-25; pushed 2026-08-21 | Includes duplicate finder; quiet since August 2026 |
| goz (mustafaahci) | MIT | Rust; Win32 GUI modelled on Everything 1.5 | Reads volume file table directly | NTFS change journal | Elevated `gozd.exe` service, admin once | 66 | v0.9.0 2026-12-25 | Accepts `es.exe` switches; `--json`; claims 3x to 9x faster than Everything 1.5 (own benchmark); any local user can read the name index; unsigned installer |
| UFFS (skyllc-ai) | MPL-2.0 | Rust; CLI, daemon, TUI, MCP | Raw MFT read, persisted compact index | Background daemon | Not checked | 61 | v0.6.47 2026-11-11 | 68.5 s cold build for 25.9M records across 7 drives (own figure); README mentions commercial offerings built on top |
| FileKite | Apache-2.0 | C#, WinUI 3 | "instant NTFS search" | Not checked | Not checked | 71 | Pushed 2026-12-21 | Created 2026-11-24 |
| ChrisS85/FastFileSearch | none stated | C++ | USN journal | Not checked | Not checked | 157 | Pushed 2016-02-11 | Dead; no licence file |
| Outfled/NTFS-File-Search | GPL-3.0 | C++ library | MFT read | n/a | Yes | 25 | Pushed 2025-08-26 | Library, not an app |
| wangfu91/usn-parser-rs | MIT | Rust CLI | MFT search + USN monitoring (NTFS/ReFS) | Yes | Not checked | 13 | Pushed 2026-10-13 | Utility |
| Sir3eBpA/ffs | none stated | C# | Not checked | Not checked | Not checked | 31 | Pushed 2022-03-05 | Dead |
| farfella/ntfs-cpu-search | none stated | C++ | MFT parse | n/a | Not checked | 28 | Pushed 2019-10-14 | Code "from 2011" |
| 3RUC3L33/Search_Plus | MIT | Rust | Direct MFT | Not checked | Not checked | 2 | Created 2026-12-13 | New |

Sources: [Lertaro/Lertaro](https://github.com/Lertaro/Lertaro); [SwiftList/SwiftList](https://github.com/SwiftList/SwiftList); [shadijhade/glint](https://github.com/shadijhade/glint); [Eul45/omni-search](https://github.com/Eul45/omni-search); [mustafaahci/goz](https://github.com/mustafaahci/goz); [skyllc-ai/UltraFastFileSearch](https://github.com/skyllc-ai/UltraFastFileSearch); [Markio520/FileKite](https://github.com/Markio520/FileKite); [ChrisS85/FastFileSearch](https://github.com/ChrisS85/FastFileSearch); [Outfled/NTFS-File-Search](https://github.com/Outfled/NTFS-File-Search); [wangfu91/usn-parser-rs](https://github.com/wangfu91/usn-parser-rs); [Sir3eBpA/ffs](https://github.com/Sir3eBpA/ffs); [farfella/ntfs-cpu-search](https://github.com/farfella/ntfs-cpu-search); [3RUC3L33/Search_Plus](https://github.com/3RUC3L33/Search_Plus)

- An ex-Microsoft commenter says Everything was not adopted into Windows because indexing the raw MFT bypasses NTFS ACLs; others reply that locate-style tools solve this by storing permissions and filtering at query time — [HN DaiPlusPlus](https://news.ycombinator.com/item?id=41384244); [HN taviso](https://news.ycombinator.com/item?id=41384315)

### Inferences
- Reading the MFT requires elevation, so every serious Windows engine ends up as an elevated service plus an unprivileged client (Lertaro, goz, UFFS, and PierrunoYT/Anything's helper). goz explicitly accepts that any local user can then read all file names; per-user filtering is an open design point where an open-source project could differentiate.
- Lertaro is the only open-source Windows engine with four-digit stars, but it is under five months old. SwiftList has the same description string and went quiet the day before Lertaro was created, so it is probably the same project under an earlier name; this is not confirmed.
- Because the big launchers already speak Everything's IPC/SDK, an alternative engine that exposes an Everything-compatible IPC or `es.exe`-compatible CLI (Lertaro and goz both do one of these) can plug into the existing ecosystem without those projects changing.

### Gaps
- Listary's indexing mechanism and licence terms were not verified from the vendor.
- "orange" on Windows: its indexing method (walk vs USN) is undocumented in the README.
- No project matching the names "ntfs-search" (beyond a SourceForge project I did not open) or "FindEverything" was verified.
- Command Palette's file-search back end was not found in Microsoft's documentation.
- DocFetcher's licence is uncertain: a GitHub repo named docfetcher/DocFetcher is detected as Apache-2.0 with a single push in 2018, which may not be the canonical source.

## 5. Rust or Go projects explicitly aiming to be an "Everything clone" or "Everything for Linux/macOS"

### Takeaway
There are at least fifteen such projects, most created in 2026. The two with real traction are macOS-only (Cardinal, 1,843 stars; noahdunnagan/fsearch, 2,266 stars); the only older cross-platform one with traction (Orange, 1,796 stars) has been dormant since 2023. None of the explicitly cross-platform Rust or Go attempts has passed 50 stars.

### Cited Findings

| Project | Lang | Target | Stars | Created | Last activity | Why it has or has not caught on (evidence) |
|---|---|---|---|---|---|---|
| noahdunnagan/fsearch | Rust | macOS CLI/daemon/MCP | 2,266 | 2026-10-08 | v0.2.2 2026-11-12 | Headline "~1 ms over 8M files", ships an MCP server for coding agents; no GUI — [repo](https://github.com/noahdunnagan/fsearch) |
| cardisoft/cardinal | Rust + Tauri | macOS GUI | 1,843 | 2021-12-20 | Pushed 2026-12-10 | Everything-compatible syntax, Homebrew cask, press coverage; star count grew from about 597 in late 2025 — [repo](https://github.com/cardisoft/cardinal); [ecosyste.ms snapshot](https://awesome.ecosyste.ms/projects/github.com%2Fcardisoft%2Fcardinal); [Homebrew cask](https://formulae.brew.sh/cask/cardinal-search) |
| naaive/orange | Rust + Tauri | Win/macOS/Linux | 1,796 | 2021-12-31 | Pushed 2023-10-15 | Gained stars early, then development stopped; last release May 2022 — [repo](https://github.com/naaive/orange) |
| shadijhade/glint | Rust | Windows file explorer | 722 | 2025-11-22 | v1.1.0 2026-12-28 | Bundles search into an Explorer replacement; Microsoft Store distribution — [repo](https://github.com/shadijhade/glint) |
| Eul45/omni-search | Rust + C++ (GitHub labels it Kotlin because of an Android companion) | Windows | 628 | 2026-02-15 | Pushed 2026-08-21 | Requires Administrator for the whole app — [repo](https://github.com/Eul45/omni-search) |
| huangy7/lokii | Rust + Swift | macOS | 318 | 2026-10-02 | v0.2.7 2026-12-28 | "like Everything for Mac"; native AppKit UI — [repo](https://github.com/huangy7/lokii) |
| yatima1460/Drill | Rust (was D) | Win/macOS/Linux, no index | 284 | 2019-05-02 | Pushed 2026-12-15 | Crawl-only design; 2019 coverage framed it as "clever crawling instead of indexing" — [repo](https://github.com/yatima1460/Drill); [Linux Uprising, 2019](https://www.linuxuprising.com/2019/05/drill-new-desktop-file-search-utility.html) |
| LyonSyonII/hunt-rs | Rust | CLI "Simplified Find command" | 105 | 2022-01-09 | Pushed 2025-11-29 | A `find`/`locate` replacement, not an Everything clone — [repo](https://github.com/LyonSyonII/hunt-rs) |
| ozeidan/gosearch | Go | Linux CLI, real-time | 82 | 2019-05-11 | Pushed 2019-07-26 | Abandoned after two months — [repo](https://github.com/ozeidan/gosearch) |
| mustafaahci/goz | Rust | Windows NTFS | 66 | 2026-07-16 | v0.9.0 2026-12-25 | "open-source alternative to voidtools Everything"; Windows already has Everything — [repo](https://github.com/mustafaahci/goz) |
| skyllc-ai/UltraFastFileSearch | Rust | Windows NTFS | 61 | 2024-08-09 | v0.6.47 2026-11-11 | CLI/daemon/MCP focus; positioned for IT and investigations — [repo](https://github.com/skyllc-ai/UltraFastFileSearch) |
| PierrunoYT/Anything | Rust (egui) | Win/Linux/macOS | 46 | 2026-10-13 | v0.2.0 2026-12-23 | Linux/macOS are basic folder scans without live updates — [repo](https://github.com/PierrunoYT/Anything) |
| AlanKK/everythingx | Go | macOS + Linux | 40 | 2024-12-03 | Pushed 2026-12-21 | Linux needs root; announced on the voidtools forum 2026-11-03 — [repo](https://github.com/AlanKK/everythingx); [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=80306) |
| TeodorZlatanov/allsee | Rust + Tauri | Win/macOS/Linux | 32 | 2026-02-05 | Pushed 2026-02-18 | Announced on the voidtools forum 2026-02-18, then no further commits — [repo](https://github.com/TeodorZlatanov/allsee); [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=80306) |
| Stolly345/kestrel | Rust (GTK4) | Linux | 28 | 2026-10-26 | v0.9.43 2026-12-10 | Root fanotify service inside a file manager — [repo](https://github.com/Stolly345/kestrel) |
| HrshD1eux/anything | Rust | Win/macOS/Linux | 22 | 2026-12-17 | v0.8.3 2026-12-26 | Brand new — [repo](https://github.com/HrshD1eux/anything) |
| Puddings22/File-Minnow-Linux | Rust (GTK) | Linux | 19 | 2026-10-08 | v0.10.0 2026-12-24 | "a fast Everything alternative for Linux" — [repo](https://github.com/Puddings22/File-Minnow-Linux) |
| Textic/TExplorer | Rust (GPUI) | Windows + Linux | 18 | 2026-11-26 | Pushed 2026-12-28 | File manager — [repo](https://github.com/Textic/TExplorer) |
| srcmkr/anything | Rust | Linux | 6 | 2026-10-11 | v0.1.4 2026-12-26 | "in the spirit of Everything" — [repo](https://github.com/srcmkr/anything) |

Related non-Rust/Go clones: Kerything (C++/Qt 6, 76 stars) — [repo](https://github.com/Reikooters/kerything); MacEverything (C++/SwiftUI, 118) — [repo](https://github.com/joshua-wu/MacEverything); Oil Find (Swift, 118) — [repo](https://github.com/oil-oil/oil-find); everything-mac (Swift, 40) — [repo](https://github.com/alesloa/everything-mac); Lertaro (C#, 1,661) — [repo](https://github.com/Lertaro/Lertaro).

Rust crates that are only wrappers around a running Everything instance, not engines: `everything-ipc` and `everywhere` — [docs.rs everything-ipc](https://docs.rs/crate/everything-ipc/0.1.2); [docs.rs everywhere](https://docs.rs/crate/everywhere/latest)

Hacker News reception:
- The largest HN discussion of any alternative is the December 2023 FSearch thread (207 points, 95 comments) — [HN 38676563](https://news.ycombinator.com/item?id=38676563)
- Everything itself reached the front page in January 2019 (103 points), August 2024 (177 points, 101 comments) and February 2026 (148 points, 58 comments) — [HN 18842260](https://news.ycombinator.com/item?id=18842260); [HN 41337268](https://news.ycombinator.com/item?id=41337268); [HN 46938615](https://news.ycombinator.com/item?id=46938615)
- Cling's submissions got 2 points (July 2025) and 1 point ("Show HN: Cling 2.0", April 2026) — [HN 44717891](https://news.ycombinator.com/item?id=44717891); [HN 47607466](https://news.ycombinator.com/item?id=47607466)
- FSearch's own Show HN posts for 0.1 (2021) and 0.2 (2022) got 2 and 1 points — [HN 28661082](https://news.ycombinator.com/item?id=28661082); [HN 32470150](https://news.ycombinator.com/item?id=32470150)
- Other small Show HN posts in the space: "Floodlight", an open-source Spotlight alternative (1 point, August 2026); "Search Everywhere at Once. Instantly" (antifind, 3 points, November 2026); "easy-search", a TUI built "from the need to have an equivalent of voidtool's Everything on Linux" — [HN 49155188](https://news.ycombinator.com/item?id=49155188); [HN 50415469](https://news.ycombinator.com/item?id=50415469); [HN 48530500](https://news.ycombinator.com/item?id=48530500)

### Inferences
- Demand is visibly high when Everything is the headline (three front-page threads, each full of "is there one for Mac/Linux?"), but launch posts for the alternatives themselves rarely break out. Discovery happens through GitHub topics, Homebrew, AlternativeTo and word of mouth in those threads.
- Projects that caught on did one platform well with a native feel (Cardinal, Cling, FSearch). Projects that tried three platforms at once shipped a weak experience on two of them (PierrunoYT/Anything) or ran out of maintainer energy (Orange, allsee).
- The newest high-star entrant (noahdunnagan/fsearch) is pitched at coding agents (MCP server, JSON API) rather than at a human GUI. That is a second, newer demand driver distinct from the classic "Everything for Mac" request; several Windows repos likewise wrap `es.exe` as agent skills.
- Name collisions are now a real problem: two "fsearch", three "anything", "everythingx", "EverythingMac", "MacEverything". A new project needs a distinctive name.

### Gaps
- Star counts for repos created in the last three months could not be checked for organic versus inflated growth.
- I found no Hacker News threads for Cardinal, Lokii, Kerything, goz or Lertaro via Algolia search; they may exist under titles I did not query.
- r/rust, r/macapps and r/linux discussions could not be accessed.

## 6. What do users repeatedly say they want and cannot find?

### Takeaway
The recurring request, unchanged from 2018 to 2026, is "Everything for Mac" and "Everything for Linux": whole-disk filename search that is instant, always current, with Everything's GUI and filter syntax. Users consistently describe it as the one Windows tool they miss, and say existing options come close but lack either live updates, the syntax/GUI, or reliability.

### Cited Findings
- "This is the only tool I miss from Windows on macOS and linux both." — [HN, 2019-01-07](https://news.ycombinator.com/item?id=18843933)
- "Best thing about windows and biggest thing I miss. Have never been able to find equivalent for Mac ... stuff that comes close but really not quite the magic of Everything." — [HN bomewish, 2026-02-08](https://news.ycombinator.com/item?id=46938746)
- "Everything is fantastic, I wish I could find a Linux alternative with a similar GUI and filter/search bar syntax." — [HN Saris, 2026-02-09](https://news.ycombinator.com/item?id=46941101)
- "strangely, one of the reasons I stay on Windows is Everything" — [HN RachelF, 2023-12-17](https://news.ycombinator.com/item?id=38676910)
- "It's literally the only thing from windows I miss." — [HN xnyan, 2024-08-28](https://news.ycombinator.com/item?id=41384926)
- "at least it is available on Windows. Other OSes don't have an equivalent." — [HN listenallyall, 2024-08-29](https://news.ycombinator.com/item?id=41386163)
- "Is there a macOS app that works like this? Alfred has this functionality, but sometimes it fails to find files." — [HN copperx, 2024-08-28](https://news.ycombinator.com/item?id=41384141)
- "The thing I miss the most about using a Windows machine as my primary computer is the search tool." and "Everything does not exist on Macs, and replacements are nearly impossible to find." — [echeng.com, 2024-02-03](https://echeng.com/articles/profind/)
- The author of everything-mac: "I switched to Mac from Windows, and the one tool I missed right away was Everything by voidtools." — [alesloa/everything-mac](https://github.com/alesloa/everything-mac)
- The voidtools forum thread "Everything for linux ?" has run from June 2018 to November 2026 (36 posts). Requests include fast filename search with live updates, rename/bulk rename/move from results, and the search syntax. One user wrote in 2018 that without faster native search "I think I'll just switch back to Windows." No statement from the developer about a Linux or macOS port appears in the thread — [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=80306)
- A separate voidtools thread asks for an OS X version, with one post saying Everything "very badly needs to come to the Mac" — [voidtools forum, "I need OSX version"](https://mail.voidtools.com/forum/viewtopic.php?p=32033)
- A Linux switcher called the lack of Everything the main obstacle to leaving Windows and reported that Everything under Wine could not index ext4 drives — [voidtools forum](https://www.voidtools.com/forum/viewtopic.php?p=65832)
- A 2025 forum post gives a Wine tutorial for running Everything on Linux; a December 2025 follow-up says thumbnails do not work — [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=80306)
- One forum user argued that the user interface and search syntax matter more than raw response time — [voidtools forum, ChrisGreaves, 2024-08-15](https://voidtools.com/forum/viewtopic.php?p=80306)
- Staleness is the standard complaint about locate-based tools: "locate itself doesn't auto-update the index with fs changes. I miss Everything :(" — [HN apt-get](https://news.ycombinator.com/item?id=38677106)
- Spotlight distrust on macOS: "increasingly unreliable over the years, to the point of being essentially useless now"; "Spotlight progressively getting worse was one of the reasons I switched to Linux." — [HN mistercow](https://news.ycombinator.com/item?id=38677408); [HN Affric](https://news.ycombinator.com/item?id=38678736)
- Users also value the CLI: one built Python tooling to use the Everything command-line tool instead of `os.walk` for speed — [HN tom_, 2026-02-09](https://news.ycombinator.com/item?id=46940002)
- A dissenting view on willingness to pay: an HN commenter argued there is no money in an Everything equivalent for Linux; FSearch's author replied that he had easily made more than $100 in donations — [HN lelanthran](https://news.ycombinator.com/item?id=38688126); [HN wander_homer](https://news.ycombinator.com/item?id=38688443)
- AlternativeTo's top answers for "Everything on Mac" are DocFetcher, Recoll, Hister, Cling Fuzzy Finder and fzf; for Linux and for open source it is FSearch — [AlternativeTo Mac](https://alternativeto.net/software/everything/?platform=mac); [AlternativeTo Linux](https://alternativeto.net/software/everything/?platform=linux)

### Inferences
- AlternativeTo's Mac ranking puts content-search tools (DocFetcher, Recoll) first, which do not answer the request people are making. That mismatch is itself evidence that discovery is poor and that many users asking in 2024 to 2026 had not found Cardinal or Cling.
- The wish list, in order of how often it appears in the sources: (1) always-current index with no manual rescan; (2) whole-disk coverage including external and network volumes; (3) Everything's search syntax and sortable results list; (4) file operations from the result list (drag and drop, rename, delete); (5) tray/hotkey background operation; (6) a CLI and scriptable interface; (7) the same tool on every OS they use.
- Point (7) is asked for implicitly (people who work across OSes name both Mac and Linux in one sentence) but no source demanded "one codebase". The user-visible need is the same syntax, shortcuts and behaviour everywhere.
- On Linux, as of late 2026, FSearch 0.3 answers (1) for chosen folders, so the most-cited historical complaint is now partly out of date. The syntax/GUI-parity complaint remains.

### Gaps
- Reddit (r/software, r/linux, r/macapps, r/rust, r/opensource) was inaccessible, so the strongest community venue for these complaints is missing from the evidence.
- No quantitative demand data (search volume, download counts for Cardinal/Cling/FSearch) was collected.
- Slant was not checked.

## 7. Commercial cross-platform contenders

### Takeaway
I found no commercial product that offers Everything-style instant filename search across Windows, macOS and Linux. Commercial tools are single-platform (WizFile, UltraSearch, Listary on Windows; HoudahSpot, ProFind, Find Any File on macOS), and the cross-platform products that exist are content-search or cataloguing tools.

### Cited Findings
- Windows-only commercial or restricted freeware: WizFile (free for personal use, paid for commercial), UltraSearch (Free for non-commercial; Professional from EUR 24 per user per year) — [antibody-software.com](https://antibody-software.com/wizfile/); [jam-software.com](https://www.jam-software.com/ultrasearch)
- macOS-only commercial: HoudahSpot 7 at $39; Find Any File at $6; Cling Pro at EUR 15 lifetime; Oil Find Pro (closed module, 7-day trial) — [houdah.com](https://www.houdah.com/houdahSpot/); [apps.tempel.org](https://apps.tempel.org/FindAnyFile/index.php); [lowtechguys.com/cling](https://lowtechguys.com/cling/); [oil-oil/oil-find](https://github.com/oil-oil/oil-find)
- Cross-platform but content-focused: Recoll (Unix, Windows, macOS) and DocFetcher (Windows, Mac, Linux) — [recoll.org](https://www.recoll.org/pages/features.html); [AlternativeTo](https://alternativeto.net/software/everything/?license=opensource)
- Searchmonkey is listed as a cross-platform (Windows, Mac, Linux, BSD) full-text and regex search tool under an MIT licence — [AlternativeTo](https://alternativeto.net/software/searchmonkey/)
- AnyTXT Searcher is free and proprietary; listings conflict on whether it supports Mac and Linux — [AlternativeTo](https://alternativeto.net/software/docfetcher/)
- Cross-platform launchers with file search are open source rather than commercial: Wox (Windows, macOS, Linux) — [Wox-launcher/Wox](https://github.com/Wox-launcher/Wox)
- UFFS states that "Commercial products and enterprise offerings are built on top of the open platform", but its live search is Windows-only — [skyllc-ai/UltraFastFileSearch](https://github.com/skyllc-ai/UltraFastFileSearch)
- Cataloguing tools mentioned by users: "Rchive — Every drive I've owned since the 90s, searchable in one window" (Show HN, 58 points, November 2026); NeoFinder, described by a reviewer as media-specific; FoxTrot Search, described as powerful but possibly complicated to set up — [HN 50624684](https://news.ycombinator.com/item?id=50624684); [echeng.com](https://echeng.com/articles/profind/)
- Everything itself can serve other machines: a user describes running it in HTTP mode on one PC and sharing the link, and Find Any File 2.5 lists faster search of "Windows shares via Everything" — [HN BizarroLand](https://news.ycombinator.com/item?id=41394046); [apps.tempel.org](https://apps.tempel.org/FindAnyFile/index.php)

### Inferences
- The absence of a commercial cross-platform product, combined with a freeware incumbent on Windows and low price points on macOS (EUR 6 to 39 one-time), suggests the market is too small or too price-anchored for a vendor to fund three native back ends. That leaves the gap to open source.
- The gap in the market, stated plainly: a single open-source project with (a) Everything-class engine quality on each OS (MFT + USN on Windows, FSEvents on macOS, fanotify/inotify on Linux), (b) one query syntax and one UI behaviour across all three, (c) a daemon/client split with a CLI and IPC, and (d) sustained maintenance. Each of these exists somewhere today, but not together: (a) is solved per platform by Lertaro/goz, Cardinal/Cling/Lokii and FSearch/Kerything; (b) and (c) appear only in projects under three months old; (d) is where earlier cross-platform attempts (Orange, DawnlightSearch, allsee) failed.
- The fastest route to credibility for a new entrant would be compatibility: Everything's query syntax (Cardinal and goz already target it) and its IPC/`es.exe` interface (Lertaro and goz), so existing launcher plugins and user muscle memory carry over.

### Gaps
- I did not find or verify pricing, platforms or indexing design for Rchive, antifind, FoxTrot Search or NeoFinder beyond the cited one-line descriptions.
- Enterprise search products (X1 Search, Copernic, Lookeen appear in G2 comparison titles) were not examined; they are content-search products and their platform coverage was not checked.
- Whether voidtools has any stated plan for non-Windows ports was not found in the threads read; another researcher covers Everything itself.
