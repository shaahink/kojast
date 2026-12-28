# Everything (voidtools) product profile, as of 28 December 2026

Conventions used in these notes:
- "VENDOR" = stated by voidtools (site, FAQ, docs, changelog, or the author "void" on the forum).
- "INDEPENDENT" = measured or reported by someone other than the author (forum users, HN commenters, reviewers). None of these are controlled benchmarks.
- "(snippet)" = the fact came from a search-result summary of the linked page and the page itself was not opened in full. Treat as lower confidence.
- All pages were fetched on 2026-12-28 unless a date is given.

## 1. Is Everything Windows-only? macOS/Linux versions, plans, author statements, Wine/Proton

### Takeaway
Everything is Windows-only, with no official macOS or Linux build and no stated plan for one; I found no statement by the author himself explaining why, only community explanations (dependence on the NTFS MFT and USN journal). Under Wine it starts, but the NTFS fast path does not work and it cannot see native Linux filesystems, so it loses the property that makes it fast.

### Cited Findings
- VENDOR: The FAQ lists supported OS as "Windows XP, Vista, Windows 7, Windows 8, Windows 10 and Windows 11". No other OS is mentioned. — [voidtools FAQ](https://www.voidtools.com/faq/)
- VENDOR: The downloads page offers only Windows builds: x86, x64, ARM and ARM64 (ARM/ARM64 as portable ZIP for 1.4; installers for all four architectures for 1.5 beta). — [voidtools downloads](https://www.voidtools.com/downloads/)
- Wikipedia lists the OS as Windows NT 4.0, 2000, XP, Vista, 7, 8, 10, 11 (wider than the FAQ's XP-and-later list). — [Wikipedia: Everything (software)](https://en.wikipedia.org/wiki/Everything_(software))
- The long-running forum thread "Everything for linux ?" (36 posts, 2018 to October 2026) contains no post by the developer "void". All answers are from community members. — [voidtools forum: Everything for linux ?](https://voidtools.com/forum/viewtopic.php?p=80306)
- Community explanation, user Metavoid (not the developer), 12 Jul 2018: a direct port is unlikely because "Everything uses NTFS meta info to get the insane speeds." — [voidtools forum: Everything for linux ?](https://voidtools.com/forum/viewtopic.php?p=80306)
- Community explanation, user TheDauthi, 2 Oct 2019: Linux inotify is harder to use than the Windows change notification system; no Linux version expected soon. — [voidtools forum: Everything for linux ?](https://voidtools.com/forum/viewtopic.php?p=80306)
- Demand is still live in 2026: user anoobuser (20 Oct 2026) hopes for a port because on Linux "there is nothing that comes close"; user ruanimal (7 May 2026) argues a new Linux kernel NTFS driver with MFT support makes Linux support less difficult; user tzlatanov (18 Feb 2026) announced a cross-platform alternative called "allsee". — [voidtools forum: Everything for linux ?](https://voidtools.com/forum/viewtopic.php?p=80306)
- Wine, INDEPENDENT, 17 Feb 2024, user smgolden: "I can bring Everything up through WINE in Linux, but Everything simply doesn't recognize the Linux etx4 drives." The same user later fell back to running Everything in a Windows 10 VirtualBox VM with Linux shares mounted, and found `locate` less suitable than Everything. — [voidtools forum thread](https://www.voidtools.com/forum/viewtopic.php?p=65832)
- Wine, INDEPENDENT, 8 Aug 2020, user nan: under Wine, Everything "show a empty table list with nothing could do"; a moderator asked whether a folder index would work and got no answer. — [voidtools forum: Linux wine](https://www.voidtools.com/forum/viewtopic.php?p=32139)
- Wine, 2009 (snippet): a user got "Failed to create USN Journal" errors under Wine; the developer replied that error 50 means unsupported, and a user guessed Wine's NTFS driver does not implement the USN journal. — [voidtools forum: Running everything in Linux with Wine](https://voidtools.com/forum/viewtopic.php?p=948)
- Wine on macOS (snippet, forum user report): Everything ran on macOS 15.6 (Intel) with Wine with no startup issues, but ran slowly. — [voidtools forum: Everything for linux ?](https://voidtools.com/forum/viewtopic.php?p=80306)
- Workaround used by a Linux/ZFS user (nosoop4u, Jun 2024): generate Everything file lists (EFU) on Linux servers and load them in Everything on Windows, avoiding network indexing. — [voidtools forum thread](https://www.voidtools.com/forum/viewtopic.php?p=65832)
- Users are building their own replacements and announcing them on the voidtools forum: maudrid (29 Mar 2026) announced a fully open-source Linux alternative on Codeberg using fanotify and SQLite FTS5. — [voidtools forum thread](https://www.voidtools.com/forum/viewtopic.php?p=65832)
- On Hacker News, a commenter (joelthelion) notes that Linux filesystems make a similar tool harder to build; another (Saris) wants a Linux equivalent with a similar GUI and none is named; macOS users point to Cardinal and the built-in `locate`. — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)

### Inferences
- The absence of any developer reply in an 8-year, 36-post "Linux?" thread is itself a signal: a cross-platform version is not on the roadmap. This is an inference from silence, not a stated position.
- Wine is not a viable route. The two things that make Everything fast (raw MFT read, USN journal) are NTFS kernel features that Wine does not provide, and Everything has no indexer for ext4/btrfs/APFS. The best case under Wine is slow folder indexing of paths Wine exposes.
- There is clear unmet demand on Linux and macOS, visible in the vendor's own forum through 2026. Several people have already started alternatives, so the space is active rather than empty.

### Gaps
- No direct quote from the author on why there is no macOS/Linux version, or whether one is planned. Search snippets suggested the developer once said he "would consider native ext3 support, but indexing will be slow and you will need to manually update the indexes", but I could not locate that post when I opened the linked thread, so it is unverified.
- No WineHQ AppDB entry or Proton report was found. No test of whether folder indexing of the Wine Z: drive works was found.

## 2. License, openness, developer, funding

### Takeaway
Everything is closed-source freeware from a single developer (David Carpenter, trading as voidtools PTY LTD), distributed under MIT-style licence text that applies to the binaries only. In May 2025 the author announced he would open source it in stages (ES, then 1.4, then 1.5); as of 28 December 2026 the CLI, SDK, server plugins, shell extension and installer are on GitHub under MIT, but no repository containing the main application's source exists.

### Cited Findings
- VENDOR: "Yes, 'Everything' is Freeware." The FAQ asks users to consider donating. — [voidtools FAQ](https://www.voidtools.com/faq/)
- VENDOR: The licence text is the MIT licence wording, "Copyright (C) 2018 David Carpenter", plus a BSD notice for PCRE (University of Cambridge, 1997-2012). — [voidtools License.txt](https://www.voidtools.com/License.txt)
- Wikipedia: binaries are under a "permissive licence identical to the MIT License", but the software "is not open-source". Developer: David Carpenter. Initial release: 22 December 2004. — [Wikipedia: Everything (software)](https://en.wikipedia.org/wiki/Everything_(software))
- VENDOR, void, 21 Mar 2020: "Everything has been a hobby for me since 2004." "I started working on Everything full time in 2019." "Donations help with hosting, code signing, development hardware and software costs." "I have unrelated part-time IT support work and contract programming work to pay for bills." "Everything is growing too large for me to manage on my own." "Open-sourcing might help. However, I will not make a decision on this until Everything 1.5 is complete." — [voidtools forum: How does voidtools support itself financially?](https://www.voidtools.com/forum/viewtopic.php?p=30437)
- Community claim (moderator NotNull, 27 May 2025, not confirmed by void in that thread): "Developing Everything is @void's full-time job. His payments come from donations." — [voidtools forum: certificate thread](https://voidtools.com/forum/viewtopic.php?p=75499)
- VENDOR, void, 16 May 2025: "I was recently informed by Microsoft that the voidtools code signing certificate may have been stolen or compromised." It "was used to sign a wormhole driver"; Microsoft put it on the vulnerable driver blocklist and users saw "A certificate was explicitly revoked by its issuer." void, 28 May 2025: "The malware was not created on my dev PC and was never available from voidtools.com. The certificate was most likely stolen." New EV certificate issued to "voidtools PTY LTD" by 22 May 2025. — [voidtools forum: certificate thread](https://voidtools.com/forum/viewtopic.php?p=75499)
- VENDOR, void, 17 May 2025: "I have made the decision to open source Everything." Asked why: "Trust." and "The internet has become a very hostile place." 23 May 2025: "I am going to start of small by opening sourcing ES, then Everything 1.4, then eventually, Everything 1.5." 28 May 2025: "Open sourcing will improve Everything through contributions and code checking." — [voidtools forum: certificate thread](https://voidtools.com/forum/viewtopic.php?p=75499)
- VENDOR, void, 1 Jun 2025: "The Everything Server license needs to be more restrictive." A user (phil2search) reported the Everything Server repo had been published under MIT, then relicensed so that enterprise hosting "requires a Site License", and noted the new licence may not meet the Open Source Definition. — [voidtools forum: certificate thread](https://voidtools.com/forum/viewtopic.php?p=75499)
- GitHub state on 2026-12-28: the voidtools account has 12 public repositories. Everything-related ones, all C and MIT: ES (CLI, 350 stars, updated 20 Dec 2026), everything_sdk3 ("C wrapper for Everything IPC over named pipes", 76 stars, updated 16 Oct 2026), http_server (76 stars, 18 Sep 2026), etp_server (43 stars, 25 Jun 2026), everything_shell_extension (11 stars, 24 Oct 2026), everything_msi_installer (WiX, 12 stars, 14 Aug 2026), ltfs2efu, dumpusn (USN journal dump tool). No repository holds the main Everything application source. — [github.com/voidtools repositories](https://github.com/voidtools?tab=repositories)
- The repository github.com/voidtools/everything_server returned HTTP 404 on 2026-12-28 and is not in the public repository list. — [github.com/voidtools/everything_server](https://github.com/voidtools/everything_server)
- The downloads page ships source ZIPs for ES 1.1.1.40, the 1.5 HTTP Server plugin 1.0.5.6 and the ETP/FTP Server plugin 1.0.2.5; the Everything Server plugin 1.0.4.5 is listed with installers and ZIPs but no source ZIP. — [voidtools downloads](https://www.voidtools.com/downloads/)
- Community, user dan, 17 May 2026: "+1 to open-source not just 1.4 but the main branch I would be keen to contribute new features". The "is there any intention to make this open source?" thread has run for nearly a decade (54 posts). — [voidtools forum: open source thread](https://voidtools.com/forum/viewtopic.php?p=82441)
- Code-signing is now used as an access control: only the Everything process code-signed by voidtools PTY LTD can connect to the Everything service. — [voidtools: Everything Service](https://www.voidtools.com/support/everything/everything_service/)

### Inferences
- Nineteen months after the May 2025 announcement, only the periphery is open (CLI, SDK, plugins, installer, shell extension). The indexer, database and search engine, which are the parts a competitor would care about, remain closed. An engineer cannot currently read how Everything stores or searches its index.
- The Everything Server episode (MIT, then a more restrictive site-licence model, then the repo no longer public) suggests the author intends to monetise the multi-user/enterprise piece, and that "open source" for the core may arrive with restrictions or not at all.
- Single-maintainer risk is confirmed by the author's own words ("growing too large for me to manage on my own") and by the certificate incident, which hit one person's signing key.
- If the main application is eventually released under MIT, that changes the calculus for a from-scratch alternative. This is a real dependency for the build-or-not decision and is worth re-checking before committing.
- The service's "only our signed binary may connect" rule means an open-source fork or third-party client could not reuse the official service; it would need its own privileged helper.

### Gaps
- I could not confirm whether Everything 1.4 source was ever published and withdrawn, or simply has not been published. The GitHub listing shows no such repo today; the May 2026 forum post is ambiguous. No statement by void later than June 2025 on the open-source timeline was found.
- No donation totals, sponsor list or revenue figures were found. Whether the Everything Server site licence is actually being sold, and at what price, is unknown.
- Implementation language of the main app is not stated by Wikipedia; every public voidtools repo is C, which suggests C, but that is an inference.

## 3. How it works internally

### Takeaway
Everything reads NTFS volume metadata directly (the MFT) through a privileged path, keeps the whole index uncompressed in RAM, persists it to a single `Everything.db` file, and stays current by reading the USN change journal, including changes made while it was not running. Everything outside NTFS/ReFS falls back to ordinary directory walking plus change notifications and scheduled rescans, which is much slower and less reliable.

### Cited Findings
- Wikipedia: on first run it builds an index of file and folder names on NTFS and ReFS volumes using NTFS Master File Table metadata, and keeps it updated using the NTFS change journal. — [Wikipedia: Everything (software)](https://en.wikipedia.org/wiki/Everything_(software))
- VENDOR: Everything keeps "NTFS indexes up to date with the NTFS USN Journal"; changes made while Everything is closed are picked up at restart, "even across system restarts". — [voidtools FAQ](https://www.voidtools.com/faq/)
- VENDOR: NTFS indexing "requires the Everything service or running 'Everything' as administrator", because administrative rights are needed for low-level read access to NTFS volumes. — [voidtools FAQ](https://www.voidtools.com/faq/)
- VENDOR, Everything Service: lets Everything index and monitor NTFS volumes while the UI runs as a standard user; installed by default; starts at install and at Windows startup; uses "about 1 MB of RAM" and no noticeable CPU; provides filename information only and cannot be used to access the files themselves. Alternatives: "Run indexing process as administrator" (a separate elevated process, UAC prompt at each start) or folder indexing without the service, which is "much slower". — [voidtools: Everything Service](https://www.voidtools.com/support/everything/everything_service/)
- The service runs as SYSTEM and talks to the GUI over a named pipe (from the CVE-2025-12683 description). — [NVD CVE-2025-12683 (snippet)](https://nvd.nist.gov/vuln/detail/CVE-2025-12683)
- VENDOR, database: file `Everything.db` with `Everything.backup.db` written on save; default location `%LOCALAPPDATA%\Everything\`, or next to `Everything.exe` if the "Store settings and data in %APPDATA%\Everything" option is off. The database is held in memory while running and saved to disk daily and on exit. — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/)
- VENDOR (snippet, void on forum): Everything stores the entire uncompressed database in memory for speed and dynamic changes. — [voidtools forum](https://www.voidtools.com/forum/viewtopic.php?p=75831)
- VENDOR, what is indexed: name and path always; size and date modified by default; date created, date accessed, attributes and folder size optional; in 1.5, arbitrary properties (length, dimensions, tags, etc.) and content can be added. Name and path are always "fast sorted"; size, dates, attributes and extension can optionally be fast-sorted. — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/)
- VENDOR, USN journal settings: the journal is maintained by Windows, not Everything; typical maximum size 32768 KB and allocation delta 8192 KB; "Monitor changes" on by default. — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/)
- VENDOR (snippet, void on forum): if the USN journal fills or wraps while Everything is not running, Everything has to reindex the volume. Fixes offered: raise the journal size or keep Everything running. — [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=77753)
- VENDOR, ReFS: same USN-journal model as NTFS (typical maximum 32768 KB; allocation delta ignored, always 0). A 1.5 beta changelog entry fixed "an issue with monitoring ReFS volumes". — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/)
- VENDOR, FAT/FAT32/exFAT: added through Options; change monitoring uses a 64 KB change buffer; "rescan on full buffer" off by default; scheduled full rescan daily at 3:00 AM by default. "FAT indexing" is listed as a new 1.5 feature. — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/); [Everything 1.5 thread](https://www.voidtools.com/forum/viewtopic.php?t=9787)
- VENDOR, network drives and folder indexes: change monitoring with a 64 KB buffer (64 KB is also the maximum for network drives); optional "fast rescan" that rescans only folders whose date modified changed (requires date-modified indexing and "may miss changes on unsupported file systems"); scheduled rescan daily at 3:00 AM by default. — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/)
- VENDOR, file lists (EFU): static lists of files that can be indexed and are reindexed when the list file changes; the live database can be exported as EFU. — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/)
- VENDOR, Everything Server (1.5): a remote index source, default port 14630, kept current via the "Everything Server Index Journal", with include-only lists and path remapping ("Mount as"). — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/)
- VENDOR, documented limitations of the NTFS path: deleted hard links are not detected (a Force Rebuild is needed to drop stale entries); NTFS junctions are not followed (use folder indexing instead); changing exclusion lists requires a reindex. — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/)
- Wikipedia: indexing folders on file systems other than NTFS or ReFS is slow, although searching the finished index is not. — [Wikipedia: Everything (software)](https://en.wikipedia.org/wiki/Everything_(software))
- Microsoft's documented API for this technique: `FSCTL_ENUM_USN_DATA` enumerates MFT records between USN bounds and returns variable-length `USN_RECORD_V2`/`V3` structures; USN operations require ReFS or NTFS 3.0+. (This is the public API such tools use; it is not confirmed which call Everything itself uses.) — [Microsoft Learn: FSCTL_ENUM_USN_DATA](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ni-winioctl-fsctl_enum_usn_data)
- HN commenter Akronymus, explaining the speed gap: Windows Search walks every folder while Everything reads the global file table. — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)
- 1.5 changelog: "enabled multiple thread support for SSDs by default" (1.5.0.1256a); "improved path matching performance" (1.5.0.1263a); "this version uses a newer database format and will rebuild your indexes" appears in several builds. — [Everything 1.5 thread](https://www.voidtools.com/forum/viewtopic.php?t=9787)

### Inferences
- The architecture is: privileged helper (SYSTEM service) for raw volume and journal access, an unprivileged GUI holding the full index in RAM, and a flat snapshot file for fast restart. There is no on-disk query structure; search is a scan over in-memory data.
- "Uncompressed, all in RAM" is the main design choice a competitor can attack on memory. It is also why 1.5's content indexing does not scale to large disks (see section 7).
- Correctness on NTFS depends on the USN journal not wrapping while Everything is off. With the default 32 MB journal on a busy volume, a full reindex after downtime is a realistic event.
- On every non-NTFS/ReFS source the design degrades to "walk, watch with a 64 KB notification buffer, and rescan nightly". A cross-platform tool would live entirely in this regime (plus fanotify/FSEvents), so Everything's non-NTFS behaviour, not its NTFS behaviour, is the fair comparison there.

### Gaps
- No vendor or independent description of the in-memory data structures (bytes per entry, how names and parent links are stored, how fast-sort arrays are laid out) or of the search algorithm (linear scan, SIMD, thread count) was found. The author did not explain these in the threads I opened, and the core is not open source.
- Not confirmed whether Everything parses raw `$MFT` records itself or uses `FSCTL_ENUM_USN_DATA`; the vendor's wording is "low level read access to NTFS volumes".
- The `Everything.db` file format is not publicly documented as far as I could find.
- The Everything Service page does not name the service account; "SYSTEM" comes from the CVE description.

## 4. Performance and memory numbers

### Takeaway
Vendor figures are roughly 5 seconds to index 250,000 files, about 1 minute per million files, about 100 MB RAM and 45 MB of disk per million files with default settings. Independent reports put real-world RAM at about 120 to 150 MB per million entries, with far higher figures once properties or content are indexed. No controlled third-party benchmark of Everything was found.

### Cited Findings
Vendor figures:
- VENDOR (current FAQ): a fresh Windows 11 install, about 250,000 files, takes about 5 seconds to index; 1,000,000 files take about 1 minute. — [voidtools FAQ](https://www.voidtools.com/faq/)
- VENDOR (current FAQ): about 250,000 files "will use about 35 MB of ram and less than 14 MB of disk space"; 1,000,000 files use about 100 MB of RAM and 45 MB of disk. — [voidtools FAQ](https://www.voidtools.com/faq/)
- VENDOR (older FAQ wording still served on a voidtools mirror, snippet): a fresh Windows 10 install, about 120,000 files, uses about 14 MB of RAM and less than 9 MB of disk; 1,000,000 files use about 75 MB of RAM and 45 MB of disk. This conflicts with the current FAQ's 100 MB figure; the current FAQ is the later text. — [ftp.voidtools.com FAQ](https://ftp.voidtools.com/faq)
- VENDOR: version 1.4 uses more memory than 1.3 because it stores file sizes, dates and extra sort data; this can be turned off ("Optimizing for smallest memory footprint"). — [voidtools FAQ](https://www.voidtools.com/faq/)
- VENDOR (snippet, forum): the developer's rule of thumb is about 100 MB of RAM per million items for name, path, size and date modified; an early FAQ and a 1.4-era tip cite about 50 MB per million files with minimal settings. — [voidtools forum](https://www.voidtools.com/forum/viewtopic.php?p=75831)
- VENDOR (snippet, forum reply): "700MB is expected for 8million files" (about 88 MB per million). — [voidtools forum](https://www.voidtools.com/forum/viewtopic.php?p=80604)
- VENDOR: the Everything Service itself uses about 1 MB of RAM. — [voidtools: Everything Service](https://www.voidtools.com/support/everything/everything_service/)
- VENDOR: to minimise memory, disable recent changes, the index journal, and the optional size, date, attribute and extension indexes, and remove all properties; the cost is slower result display and sorting. The docs give no per-option memory numbers. — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/)

Independent measurements and reports:
- INDEPENDENT, forum user Shira, 9 Sep 2025, on a C: volume with about 2 million records: "Everything: 241 MB ram" (about 120 MB per million) versus 1 GB for Shira's own trigram-based NTFS indexer. Shira's own tool, for scale: "around 2 seconds to read + parse MFT (~2GB across 9 clusters)", "1.3 seconds to alpha sort", "5.6 seconds to index for search", search "<30ms under 3 characters". These last four numbers are Shira's tool, not Everything. — [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=76952)
- INDEPENDENT (snippet, forum user): 2,300,601 files with no extra properties used 337 MB, about 146.5 MB per million. — [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=43872)
- INDEPENDENT (snippet, forum): disabling the size and date-modified indexes saved about 250 MB of RAM for one user. — [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=43872)
- INDEPENDENT (snippet, forum): one file-server user reported Everything at 20 GB of memory; another with about 100 million files found a single instance impractical because of slowdowns; one thread title reads "Using 1,3 GByte RAM for Everything 1.5, is this normal?". — [voidtools forum: large memory on file server](https://voidtools.com/forum/viewtopic.php?p=60535); [voidtools forum: 1.3 GB thread](https://www.voidtools.com/forum/viewtopic.php?p=75831)
- INDEPENDENT (snippet, review site on a mirror-style domain, undated; low confidence): RAM at roughly 100 to 150 MB with about 1.2 million files, initial NTFS index in "a few seconds". — [filelocator-net review](https://filelocator-net.pages.dev/reviews/everything/)
- INDEPENDENT, forum user wason92, 18 May 2022: exporting the full file list through es.exe took about 3.2 seconds for 2 million files. — [voidtools forum: fuzzy search thread](https://www.voidtools.com/forum/viewtopic.php?p=30619)
- INDEPENDENT, HN user Jolliness7501: searches "500k real files/folders + >300k fake files in milliseconds". — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)
- INDEPENDENT, HN user AndrewKemendo: "It is a HUGE memory hog so buyer beware." HN user HumanOstrich: it rewrites a "several-hundred-MB file" on updates. — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)
- INDEPENDENT, HN user didgetmaster asked how it handles "100 million+" files on a 30 TB drive; nobody answered. — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)
- Press repetition of vendor numbers (not independent): TweakTown repeats "roughly 250,000 files takes about five seconds"; a DEV Community post repeats "1,000,000 files takes about 1 minute". — [TweakTown guide (snippet)](https://www.tweaktown.com/guides/11545/i-use-this-decade-old-free-tool-that-finds-files-faster-than-windows-search-does/index.html); [DEV Community post (snippet)](https://dev.to/dejavo/it-s-all-about-everything-1lf5)

### Inferences
- Target numbers to beat, per million entries with name, path, size and mtime: about 100 MB RAM by the vendor's figure, 120 to 150 MB as users actually observe it; about 45 MB on disk; initial NTFS index of a few seconds per million on an SSD. The vendor's "1 minute per million" reads as conservative (likely HDD-era); Shira's 2 seconds to read and parse 2 million MFT records shows what the raw MFT path allows on modern hardware.
- 100 to 150 bytes per entry in RAM, for data whose raw content is perhaps 30 to 40 bytes of filename plus about 24 bytes of size, date and parent link, leaves visible room for a more compact representation (front-coded or arena-packed names, 32-bit parent indices, compressed sort arrays).
- The vendor's 45 MB of disk for 1 million files against 100 MB in RAM implies the in-memory form carries roughly 2x overhead over the serialised form, presumably the fast-sort arrays and pointers.
- Memory scales linearly and has no ceiling: at 100 million files the rule of thumb gives about 10 GB, and user reports of 20 GB and of impractical slowdowns at that scale are consistent with it. Large file servers are where Everything is weakest on memory.
- Search latency has no published figure from the vendor. User reports are "milliseconds" at under 1 million entries. A competitor claiming "faster" will need its own measured baseline against Everything on the same machine, because no citable number exists.
- The whole-file rewrite of `Everything.db` on save (daily and on exit) is a real I/O cost at scale that an incremental on-disk format would avoid.

### Gaps
- No controlled, dated, third-party benchmark of Everything's indexing time, RAM or query latency was found. All independent numbers are single-user anecdotes with unknown settings.
- No vendor or independent figure for search latency as a function of index size, for sort time on non-fast-sorted columns, or for CPU cost of USN updates.
- No measured numbers for non-NTFS folder indexing speed (files per second) or for content indexing memory per GB of text.
- The exact forum posts behind the "2,300,601 files / 337 MB", "250 MB saved" and "20 GB" figures were surfaced by search and not individually opened; the linked threads are the most likely sources but the post-level attribution is unverified.

## 5. Version status: 1.4 stable vs 1.5, what 1.5 added, release cadence

### Takeaway
The stable line is still 1.4 (1.4.1.1032, 23 January 2026), which now receives only security, installer and localisation fixes. Version 1.5 left alpha and became beta on 14 May 2026 after roughly six years in development; the newest build is 1.5.0.1427b, dated 22 December 2026, and no stable 1.5 date has been given.

### Cited Findings
- VENDOR: current stable download is "Everything 1.4.1.1032"; current preview is "Everything 1.5.0.1427b Beta". — [voidtools downloads](https://www.voidtools.com/downloads/)
- VENDOR, recent 1.4 changelog: 1.4.1.1032 (23 Jan 2026) "fixed a security issue with launching files ending with a dot (.)"; 1.4.1.1031 (22 Jan 2026) MSI/service fixes; 1.4.1.1030 (4 Nov 2025) "fixed a security issue with the Everything service", added a DACL to the service pipe and service connection verification; 1.4.1.1029 (13 Oct 2025) MSI certificate fix; 1.4.1.1028 (20 Jun 2025) crash fix; 1.4.1.1027 (23 May 2025) "improved security against dll hijacking"; 1.4.1.1026 and 1.4.1.1025 (1 Aug 2024) localisation only; 1.4.1.1024 (26 May 2023) "fixed a security issue with the HTTP server"; 1.4.1.1022 (10 Oct 2022); 1.4.1.1015 (17 Dec 2021); 1.4.1.1009 (3 Jun 2021); 1.3.4.686 (6 Aug 2014). — [voidtools Changes.txt](https://www.voidtools.com/Changes.txt)
- VENDOR: 1.5 changelog entry for build 1411b/1412b, 14 May 2026: "Everything 1.5 is now beta - Please see the upgrade guide." Latest build 1.5.0.1427b is dated 22 December 2026. The thread is titled "Everything 1.5 Beta" and opens "Everything 1.5 Beta is available for testing." It gives no timeline for a stable release. — [Everything 1.5 thread](https://www.voidtools.com/forum/viewtopic.php?t=9787)
- Beta builds seen: 1410b to 1412b (mid-May 2026), 1423b (27 Aug 2026, per Wikipedia), 1424b (around 15 Oct 2026), 1425b (26 Nov 2026: "fixed an issue causing database corruption when indexing attributes"), 1427b (22 Dec 2026). — [Wikipedia](https://en.wikipedia.org/wiki/Everything_(software)); [1.5b upgrade guide](https://www.voidtools.com/forum/viewtopic.php?p=81994); [voidtools forum changelog (snippet)](https://voidtools.com/forum/viewtopic.php?p=82996)
- VENDOR, 1.5 "What's New" list: property indexing, searching, displaying and sorting; dark mode; update in background; faster searching; natural sort; Index Journal; Everything Server; find duplicates; index virtual folders; undo system; mix files and folders; FAT indexing; tabs; findbar; sessions; folder sidebar. Improvements: UI, weighted searches, hard link tracking, omit results, filter rework, bookmarks rework, ignore punctuation, ignore white space, prefix and suffix search options, decomposition string matching, plugin support, import and export of settings. — [Everything 1.5 thread](https://www.voidtools.com/forum/viewtopic.php?t=9787)
- VENDOR: content indexing is in 1.5 ("Content can be included in your index to instantly search for text inside files"); in 1.4 the FAQ says content is not indexed, so `content:` searches are slow. The 1.5 changelog mentions iFilter handling ("fixed an issue with stuck iFilters") and "native support for eml content". — [voidtools forum (snippet)](https://www.voidtools.com/forum/viewtopic.php?p=35398); [voidtools FAQ](https://www.voidtools.com/faq/); [Everything 1.5 thread](https://www.voidtools.com/forum/viewtopic.php?t=9787)
- VENDOR: 1.5.0.1401a rewrote property indexing so that indexed properties are remembered across a reindex; "Old versions will be unable to read the new database." — [voidtools forum (snippet)](https://voidtools.com/forum/viewtopic.php?p=78908); [Everything 1.5 thread](https://www.voidtools.com/forum/viewtopic.php?t=9787)
- VENDOR, upgrade guide (void, 14 May 2026 onward): "Installing Everything 1.5b will overwrite your existing Everything 1.4 installation." "Everything 1.5b will use your Everything 1.4 settings and data." "The Everything Service for 1.4 and 1.5b are not compatible." 1.5b runs in the default unnamed instance (1.5a used a named "1.5a" instance and files suffixed `-1.5a`). "Uninstalling Everything will delete your settings and data." — [1.5b upgrade guide](https://www.voidtools.com/forum/viewtopic.php?p=81994)
- VENDOR: 1.5 is plugin-based for servers: separate HTTP Server plugin 1.0.5.6, ETP/FTP Server plugin 1.0.2.5 and Everything Server plugin 1.0.4.5; 1.5 beta ships installers for x64, x86, ARM64 and ARM. — [voidtools downloads](https://www.voidtools.com/downloads/)
- 1.5 was already the planned "next major release" in March 2020 (void: no open-source decision "until Everything 1.5 is complete"). — [voidtools forum](https://www.voidtools.com/forum/viewtopic.php?p=30437)
- User perception of the pre-release: HN user wild_pointer, "Despite the alpha label, I find it to be very stable." — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)

### Inferences
- Answer to "is 1.5 still alpha as of late 2026": no. It has been beta since 14 May 2026, but it is not stable, and 1.4 remains the official stable download.
- Cadence: the stable 1.4 line has had about 11 releases in a little over 4 years (Oct 2022 to Jan 2026), with a 14-month gap (May 2023 to Aug 2024) and essentially no features, only security and packaging. The 1.5 beta line moved from build 1410 to 1427 in about 7 months, roughly 2 to 3 builds a month. All feature work is on 1.5.
- Six-plus years from "next major release" to beta, by one developer, is the practical meaning of the single-maintainer risk. The move to beta in 2026 and the fact that the beta installer replaces 1.4 suggest a stable 1.5 is being prepared, but no date exists.
- A database-corruption fix in November 2026 (1425b) shows the beta still has data-integrity bugs in the newer property-indexing code.
- Anyone benchmarking against Everything should test 1.5 beta, not 1.4: it is where "faster searching", multithreading on SSDs, and content and property indexing live, and it is what most enthusiasts already run.

### Gaps
- No statement of a target date or criteria for 1.5 stable.
- The date of the first public 1.5 alpha was not confirmed in this session (the "Everything 1.5 Alpha nightly builds" thread exists but was not opened).
- Some changelog dates were reported out of sequence by the search summary (for example 1412b versus 1413b), so individual beta build dates are approximate except 1427b (22 Dec 2026) and 1.4.1.1032 (23 Jan 2026).
- "Faster searching" in 1.5 is unquantified by the vendor.

## 6. Feature inventory worth matching

### Takeaway
Everything's surface is far wider than "type a filename": a full query language with boolean operators, wildcards, PCRE regex, macros, modifiers and (in 1.5) well over 200 property functions; saved filters and bookmarks; duplicate finding; file-list import/export; HTTP, ETP/FTP and Everything Server network access; a C SDK over IPC; and a scriptable CLI with CSV/JSON/EFU export. Most third-party integrations (PowerToys Run, Flow Launcher, EverythingToolbar, Total Commander, Take Command) depend on the IPC/SDK, so API compatibility is a feature in itself.

### Cited Findings
Search syntax:
- VENDOR, operators: space = AND, `|` = OR, `!` = NOT, `"..."` for phrases with spaces, `< >` for grouping. Wildcards `*` and `?`. Results update as you type. — [voidtools: Searching](https://www.voidtools.com/support/everything/searching/)
- VENDOR, path handling: `\name` matches a folder in the full path; `c:`, `d:|e:`, `!f:` drive filters; a trailing backslash lists a folder's contents; `parent:path` for direct children only; `!child:mp3` for folders without a matching child. — [voidtools: Searching](https://www.voidtools.com/support/everything/searching/)
- VENDOR, macros: `audio:`, `doc:`, `exe:`, `image:`, `video:`, `zip:`; custom macros via bookmarks. — [voidtools: Searching](https://www.voidtools.com/support/everything/searching/)
- VENDOR, modifiers and options: `case:`, `regex:` (PCRE), `regex:content:`; options for match diacritics, whole words, match path, match prefix, match suffix, ignore punctuation, ignore white-space. — [voidtools: Searching](https://www.voidtools.com/support/everything/searching/)
- VENDOR, regex engine: PCRE is bundled (University of Cambridge licence in License.txt). — [voidtools License.txt](https://www.voidtools.com/License.txt)
- VENDOR, core functions: `size:`, `dm:`/`date-modified:`, `ext:` (for example `ext:cpp;h;cs`), `content:`, `file:`, `folder:`, `empty:`, `parent:`, `child:`, `length:` (1.5). Examples: `size:>1gb`, `size:10mb..50mb`, `dm:today`, `dm:>2022`, `dm:2025-07-01..2026-06-30`, `length:10mins..30mins`. — [voidtools: Searching](https://www.voidtools.com/support/everything/searching/)
- VENDOR, full function list (1.5 docs) runs to well over 200 names, in these groups: file-system (`attributes`, `size`, `size-on-disk`, `date-created/modified/accessed` plus per-component variants such as `date-modified-year` and `-day-of-week`, `date-recently-changed`, `date-run`, `run-count`, `file-id`, `hard-link-count`, `hard-link-filenames`, `owner`, `shortcut-target`, `volume-label`); tree relations (`parent`, `ancestor`, `child`, `child-count`, `descendant`, `descendant-count`, `sibling`, `root`, `parent-count`); names (`name`, `stem`, `ext`, `full-path`, `name-length`, `full-path-length`, `regular-expression-match0..9`); duplicates and sets (`dupe`, `dupe-count`, `dupe-min`, `dupe-max`, `distinct`, `unique`); hashes (`crc32`, `crc64`, `md5`, `sha1`, `sha256`); content (`content`, `content-type`, `character-encoding`, `line-count`, `word-count`, `page-count`); media and EXIF (`width`, `height`, `dimensions`, `aspect-ratio`, `bit-depth`, `length`, `frame-rate`, `video-bitrate`, `audio-bitrate`, `audio-channels`, `artist`, `album`-type tags, `genre`, `track`, `year`, `camera-model`, `iso-speed`, `f-stop`, `exposure-time`, `latitude`, `longitude`, `date-taken`); documents and executables (`title`, `authors`, `subject`, `tags`, `comment`, `company`, `product-version`, `digital-signature-name`); archives (`container-file-count`, `container-filenames`); existence checks (`exists`, `file-exists`, `folder-exists`); file lists (`filelist`, `filelist-filename`); and view-control functions that change the UI from the query (`sort`, `columns`, `add-columns`, `layout`, `thumbnails`, `preview`, `folders-first`, `on-top`, `max-threads`, `count`). — [voidtools: Search Functions](https://www.voidtools.com/support/everything/search_functions/)
- VENDOR, function value syntax: `<=`, `<`, `=`/`==`, `>`, `>=`, `!=`, ranges `start..end` or `start-end`, and `unknown` for not-yet-indexed. A bare value matches within its granularity (`size:1kb` = 1024..2047). Size units KB, MB, GB, TB (1 KB = 1024 bytes). — [voidtools: Search Functions](https://www.voidtools.com/support/everything/search_functions/)
- VENDOR, date syntax: locale-ordered slash dates, ISO 8601 extended and basic (with `*` wildcard), `YYMMDD`, bare years, relative (`7days`, `3months`), Excel serial dates, raw FILETIME; constants `today`, `yesterday`, month and weekday names, `mtd`, `ytd`, `qtd`. Durations accept unit form, clock form and ISO 8601. — [voidtools: Search Functions](https://www.voidtools.com/support/everything/search_functions/)
- VENDOR, attribute constants: A, C, D, E, H, I, L, N, M, O, P, R, S, T, U, V, X, or raw hex/decimal attribute values. — [voidtools: Search Functions](https://www.voidtools.com/support/everything/search_functions/)
- VENDOR, phonetic matching: 1.5.0.1339a (Mar 2023) added a `soundex:` modifier, improved in 1340a with highlighting; A to Z only; whole-name match. — [voidtools forum: fuzzy search thread](https://www.voidtools.com/forum/viewtopic.php?p=30619)

UI and workflow features:
- VENDOR, documented feature areas: Filters, Bookmarks, Search History, Run History, Recent Changes, Result Omissions, Find Duplicates, Index Journal, File Lists, Folder indexing, Properties, Multiple Instances, Keyboard Shortcuts, Customizing, INI configuration, Command Line Options, Plugins, Supported Languages/Translating. — [voidtools: support index](https://www.voidtools.com/support/everything/)
- VENDOR, new in 1.5: tabs, dark mode, folder sidebar, findbar, sessions, undo system, natural sort, mix files and folders, find duplicates, weighted searches, hard link tracking, virtual folder indexing, preview pane, settings import/export, plugin support. — [Everything 1.5 thread](https://www.voidtools.com/forum/viewtopic.php?t=9787)
- VENDOR, duplicates: via `dupe:`-family functions and the column header menu "Find <property> duplicates". — [voidtools: Searching](https://www.voidtools.com/support/everything/searching/); [voidtools: Search Functions](https://www.voidtools.com/support/everything/search_functions/)
- INDEPENDENT, HN user wild_pointer values "being able to see folder sizes instantly in explorer" (folder-size indexing). — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)
- VENDOR: a shell extension adds a "Search Everything" folder context-menu item; an MSI installer exists for managed deployment. — [github.com/voidtools repositories](https://github.com/voidtools?tab=repositories)
- VENDOR: localisation is shipped as a language pack (Everything.lng.zip, 713 KB); offline help as CHM and HTML. — [voidtools downloads](https://www.voidtools.com/downloads/)

Servers, IPC, SDK, CLI:
- VENDOR: the Lite build removes the ETP/FTP server, HTTP server and IPC; consequently ES, the SDK and screen readers/accessibility do not work with Lite. — [voidtools FAQ](https://www.voidtools.com/faq/)
- VENDOR: HTTP server ("Allow users to search and access your files from a webbrowser") and ETP server ("search and access your files from Everything or an FTP client") are built into 1.4 and are separate open-source (MIT) plugins for 1.5. — [github.com/voidtools repositories](https://github.com/voidtools?tab=repositories); [voidtools downloads](https://www.voidtools.com/downloads/)
- VENDOR: Everything Server (1.5 plugin 1.0.4.5): index source over the network, default port 14630, with its own index journal, per-user settings, include lists and path remapping. — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/); [voidtools downloads](https://www.voidtools.com/downloads/)
- VENDOR: SDK download (Everything-SDK.zip, 164 KB) for 1.4-style IPC; `everything_sdk3` is a "C wrapper for Everything IPC over named pipes" for 1.5. — [voidtools downloads](https://www.voidtools.com/downloads/); [github.com/voidtools repositories](https://github.com/voidtools?tab=repositories)
- VENDOR, ES (es.exe) 1.1.1.40, MIT, C: needs the Everything client running (error level 8 = no IPC); selects IPC version with `-ipc1`, `-ipc2`, `-ipc3`; supports regex, case, whole-word, path, diacritics, offset and limit, path scoping, DIR-style attribute filters, sorting by many fields, column selection, highlighting; export to CSV, EFU, JSON, M3U, M3U8, TSV, TXT; result count and total size queries; run-count management; force reindex or database save; journal queries (requires 1.5). — [github.com/voidtools/ES](https://github.com/voidtools/ES)
- INDEPENDENT, HN user tom_ uses the CLI in scripts in place of `os.walk`. — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)

Third-party integrations:
- EverythingPowerToys (lin-ycv) adds Everything results to PowerToys Run; it does not work with Everything Lite because Lite has no IPC. — [EverythingPowerToys release notes (snippet)](https://github.com/lin-ycv/EverythingPowerToys/releases/tag/v0.80.0)
- EverythingToolbar (srwi) puts Everything search in the Windows taskbar; it has its own thread on the voidtools forum. — [voidtools forum: EverythingToolbar](https://voidtools.com/forum/viewtopic.php?p=55138)
- Flow Launcher can use Everything as its file search backend; HN users pair Everything with Flow Launcher and Keypirinha. — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)
- Total Commander integrates via an Everything instance name (covered in the 1.5b upgrade guide). — [1.5b upgrade guide](https://www.voidtools.com/forum/viewtopic.php?p=81994)
- Take Command Console exposes an internal `everything` command. — [Wikipedia](https://en.wikipedia.org/wiki/Everything_(software))

### Inferences
- A credible alternative needs, at minimum: as-you-type substring search; AND/OR/NOT; wildcards; regex; path matching; `ext:`, `size:`, `dm:` with comparison and range syntax; type macros; instant sort by name, path, size and date; a CLI with JSON/CSV output; and some IPC or local API so launchers can integrate. That set covers what most users in the HN thread actually describe using.
- The 200-plus property functions, view-control functions, tabs, sessions and undo are long-tail power features from a 20-year-old product. Matching them is not needed for parity on the core job and would be a multi-year effort.
- The ecosystem lock-in is the IPC/SDK: launchers and file managers talk to Everything's IPC. On Windows, an alternative that spoke a compatible IPC could slot into existing integrations; on macOS/Linux there is no incumbent ecosystem to be compatible with.
- Query-language compatibility (same operators and the common function names) would make muscle memory transfer, which matters because Everything's syntax is what users cite as "like a command line tool".

### Gaps
- The dedicated Search Syntax and Search Modifiers pages were not opened, so the full modifier list (for example `wholeword:`, `path:`, `diacritics:`, `wfn:`) is not enumerated here from a primary source.
- HTTP and ETP server pages were not opened: default ports, authentication options and API query parameters are not captured (the HTTP server is known to exist and to serve files and search results; details unverified here).
- The docs index has no "URL protocol" or "IPC" page; IPC message-level details (WM_COPYDATA versus named pipes per version) come only from the SDK repo descriptions.
- GitHub star counts and current maintenance status of EverythingToolbar, EverythingPowerToys and the Flow Launcher plugin were not retrieved.
- Whether PowerToys' newer Command Palette has an official Everything extension was not checked.

## 7. What is missing or commonly complained about

### Takeaway
The recurring gaps are: Windows/NTFS only; closed core with a single maintainer; memory that grows linearly with an all-in-RAM index; no real fuzzy or ranked matching; content search that is slow in 1.4 and RAM-bound in 1.5; slow and less reliable indexing off NTFS (FAT, network shares, folders); a privileged service that exposes every filename to every local user; and a steady trickle of security fixes, including a SYSTEM-service named-pipe flaw (CVE-2025-12683) and a stolen code-signing certificate in 2025.

### Cited Findings
Security and privacy:
- Wikipedia: "Everything does not filter search results by client privileges before displaying them", so every user can see every filename on a volume; the service exposes search to non-admin accounts. — [Wikipedia](https://en.wikipedia.org/wiki/Everything_(software))
- VENDOR confirms: "Any local user can use the Everything service to obtain a list of all NTFS filenames." Mitigations stated: only the voidtools-signed Everything process can access the service, and it cannot be used to access file contents. — [voidtools: Everything Service](https://www.voidtools.com/support/everything/everything_service/)
- CVE-2025-12683 (published 4 Nov 2025): the Everything service runs as SYSTEM and talks to the lower-privileged GUI over a named pipe that had a NULL DACL, granting all users full permissions; CWE-269; impact described as denial of service of the service or privilege escalation "only if chained with other elements" for a local low-privilege user. Scores differ by source: 5.8 (Medium, CVSS 4.0, Positive Technologies/Wiz) versus 7.3 on OpenCVE/Feedly. Feedly names 1.4.1.1029 as affected. — [NVD CVE-2025-12683 (snippet)](https://nvd.nist.gov/vuln/detail/CVE-2025-12683); [Wiz (snippet)](https://www.wiz.io/vulnerability-database/cve/cve-2025-12683); [PT Security (snippet)](https://dbugs.ptsecurity.com/vulnerability/PT-2025-44963)
- VENDOR changelog for 1.4.1.1030, also dated 4 Nov 2025: "fixed a security issue with the Everything service", adding a DACL to the service pipe and verifying that only the voidtools code-signed Everything.exe can connect. — [voidtools Changes.txt](https://www.voidtools.com/Changes.txt)
- CVE-2023-27704: ReDoS in Everything below 1.4.1.1022. — [NVD CVE-2023-27704 (snippet)](https://nvd.nist.gov/vuln/detail/cve-2023-27704)
- CVE-2021-20784: HTTP header injection in the Everything HTTP server (Lite excluded, since it has no HTTP server); JVN#68971465, CVSS v3 6.1. — [JVN#68971465 (snippet)](https://jvn.jp/en/jp/JVN68971465)
- CVE-2020-24567: privilege escalation by DLL hijacking (a planted urlmon.dll in the install directory), fixed in 1.4.1.990 (18 Aug 2020). — [NVD CVE-2020-24567 (snippet)](https://nvd.nist.gov/vuln/detail/CVE-2020-24567)
- VENDOR changelog, other security fixes without CVE references: 1.4.1.1032 (Jan 2026) launching files ending with a dot; 1.4.1.1027 (May 2025) DLL hijacking hardening; 1.4.1.1024 (May 2023) HTTP server; 1.4.1.1015 (Dec 2021) installer DLL hijacking; 1.4.1.935 (Feb 2019) FTP server. — [voidtools Changes.txt](https://www.voidtools.com/Changes.txt)
- May 2025: Microsoft told the author his code-signing certificate was used to sign malware including a kernel driver; it was revoked and blocklisted, and users saw "A certificate was explicitly revoked by its issuer". The author concluded "The certificate was most likely stolen." — [voidtools forum: certificate thread](https://voidtools.com/forum/viewtopic.php?p=75499)

Admin and service requirement:
- VENDOR: NTFS indexing needs the service or running as administrator; the alternatives are a UAC prompt at every start or much slower folder indexing. — [voidtools FAQ](https://www.voidtools.com/faq/); [voidtools: Everything Service](https://www.voidtools.com/support/everything/everything_service/)

Closed source and single maintainer:
- The request to open the source has run on the forum for nearly a decade (54 posts); in May 2026 users were still asking for the main branch to be opened. — [voidtools forum: open source thread](https://voidtools.com/forum/viewtopic.php?p=82441)
- VENDOR, 2020: "Everything is growing too large for me to manage on my own." — [voidtools forum](https://www.voidtools.com/forum/viewtopic.php?p=30437)
- (snippet) Community arguments for opening it: trust, the ability to make small tweaks, long-term continuity; arguments against: harm to the product and security risk. — [voidtools forum: open source thread](https://voidtools.com/forum/viewtopic.php?p=52656)

Memory:
- INDEPENDENT, HN: "It is a HUGE memory hog so buyer beware." (AndrewKemendo). — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)
- Forum thread titles that recur: "options to get memory usage down a bit?", "Everything.exe using large amount of memory on file server", "Everything 1.5.0.1391a consuming a lot of memory", "Using 1,3 GByte RAM for Everything 1.5, is this normal?", "Filled up RAM breaks usage of Everything". — [thread 1](https://voidtools.com/forum/viewtopic.php?p=43872); [thread 2](https://voidtools.com/forum/viewtopic.php?p=60535); [thread 3](https://voidtools.com/forum/viewtopic.php?p=74571); [thread 4](https://www.voidtools.com/forum/viewtopic.php?p=75831); [thread 5](https://voidtools.com/forum/viewtopic.php?p=80029)
- INDEPENDENT, HN user HumanOstrich: it rewrites a "several-hundred-MB file" on updates, and re-indexing every run is "even worse". — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)

Content search:
- VENDOR (1.4): content is not indexed, so `content:` searches are slow. — [voidtools FAQ](https://www.voidtools.com/faq/)
- INDEPENDENT, HN user Lammy: 1.5's content indexing is limited because Everything "keeps the index entirely within RAM", so arbitrarily large disks cannot be content-indexed. — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)
- Wikipedia lists "does not index file contents" as a limitation (true of 1.4 stable). — [Wikipedia](https://en.wikipedia.org/wiki/Everything_(software))

Fuzzy matching and ranking:
- VENDOR, void, Apr 2020: fuzzy filename search was "not very useful" without ranking; Levenshtein, soundex and metaphone were tried; Levenshtein "doesn't work so well for millions of filenames" and gives "To many unwanted results"; a ranking system would be needed. — [voidtools forum: fuzzy search thread](https://www.voidtools.com/forum/viewtopic.php?p=30619)
- VENDOR, void: only `soundex:` exists (1.5, A to Z only, whole name); Jun 2024: metaphone cannot be used "due to license issues". — [voidtools forum: fuzzy search thread](https://www.voidtools.com/forum/viewtopic.php?p=30619)
- INDEPENDENT workaround: pipe es.exe output into fzf (user wason92, May 2022). — [voidtools forum: fuzzy search thread](https://www.voidtools.com/forum/viewtopic.php?p=30619)

Non-NTFS volumes, network shares, scale:
- Wikipedia and vendor docs: indexing of non-NTFS/ReFS folders is slow; network and folder indexes rely on a 64 KB change buffer plus a daily 3:00 AM rescan by default, and "fast rescan" "may miss changes on unsupported file systems". — [Wikipedia](https://en.wikipedia.org/wiki/Everything_(software)); [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/)
- VENDOR: mapped network drives may not appear when Everything is run elevated; the FAQ suggests running as a standard user with the service. — [voidtools FAQ](https://www.voidtools.com/faq/)
- VENDOR: deleted hard links are not detected; NTFS junctions are not followed; a wrapped USN journal forces a reindex. — [voidtools: Indexes](https://www.voidtools.com/support/everything/indexes/); [voidtools forum (snippet)](https://voidtools.com/forum/viewtopic.php?p=77753)
- INDEPENDENT (snippet): with about 100 million files a single instance became impractical because of slowdowns. — [voidtools forum](https://voidtools.com/forum/viewtopic.php?p=60535)

Cross-platform:
- Requests for Linux/macOS run from 2018 to October 2026 on the vendor forum with no developer reply. — [voidtools forum: Everything for linux ?](https://voidtools.com/forum/viewtopic.php?p=80306)

Stability of the pre-release line:
- 1.5.0.1425b (26 Nov 2026) "fixed an issue causing database corruption when indexing attributes"; several 1.5 builds changed the database format and forced an index rebuild; "Uninstalling Everything will delete your settings and data." — [voidtools forum changelog (snippet)](https://voidtools.com/forum/viewtopic.php?p=82996); [Everything 1.5 thread](https://www.voidtools.com/forum/viewtopic.php?t=9787); [1.5b upgrade guide](https://www.voidtools.com/forum/viewtopic.php?p=81994)

Sentiment baseline:
- The HN thread "Everything – Locate files and folders by name instantly" (148 points, 58 comments, roughly February 2026) is overwhelmingly positive on speed ("HOLY SHIT that is fast"), query power and the CLI; complaints there are limited to memory, database rewrites and RAM-bound content indexing. Closed source, the admin requirement and privacy were not raised in that thread. — [Hacker News thread 46938615](https://news.ycombinator.com/item?id=46938615)

### Inferences
- Everything is loved, and on its home ground (filename search on local NTFS) users do not complain about speed at all. "Faster than Everything" on NTFS is a weak pitch; the openings are elsewhere: cross-platform, open source, lower memory at scale, ranked/fuzzy matching, disk-backed content index, and good behaviour on non-NTFS and network storage.
- The privacy model is a design decision, not a bug: the service intentionally serves all filenames to any local user. An alternative that filters results by the caller's permissions (or is at least configurable) would be a genuine differentiator on shared machines and file servers.
- The security record (four CVEs since 2020, plus five or more un-numbered security fixes and a stolen signing certificate) is modest for a 20-year-old product that runs a SYSTEM service and optional network servers, but it shows where the risk sits: the privileged helper, DLL search paths, and the HTTP/FTP servers. An alternative with a smaller privileged surface and reviewable code can claim an advantage here.
- Fuzzy matching is a place where the author has explicitly said the approach does not work for him without ranking, and has not built ranking beyond "weighted searches". fzf-style scored matching over millions of names is a known-solvable problem and an obvious feature gap.
- UI age was named in the brief as a likely complaint, but I found no evidence for it in the sources opened; 1.5 added dark mode and tabs, which were the usual asks. Treat "dated UI" as unconfirmed.

### Gaps
- Reddit was not searched successfully in this session; no Reddit thread is cited. Reddit sentiment is therefore not represented.
- No evidence was collected for or against UI-age complaints, HiDPI issues, or accessibility problems (beyond the Lite build lacking screen-reader support).
- NVD pages did not render through the fetch tool, so CVE descriptions and scores come from search-result summaries of NVD, Wiz, PT Security, Feedly and JVN, not from the primary pages. The mapping of CVE-2025-12683 to the 1.4.1.1030 fix is inferred from matching dates and matching descriptions (NULL DACL on the service pipe; DACL added to the service pipe), not from a vendor advisory that names the CVE. Search summaries also disagreed on whether a fix exists; the vendor changelog indicates it does.
- The affected-version range for CVE-2021-20784 was reported inconsistently in the search summary and was not verified against JVN directly.
- No reports of real-world exploitation of any of these CVEs were found (one source says no known exploit for CVE-2025-12683).
- No data on how many users run Everything (download counts, install base) was found.
