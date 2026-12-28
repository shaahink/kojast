# File-system scale numbers for a cross-platform filename index (researched December 2026)

Evidence tags used below:
- **[Measured]** = academic or engineering measurement
- **[Vendor]** = vendor or developer statement (a claim)
- **[User]** = forum or user report (anecdote)
- **[Snippet]** = taken from a search-result summary; the page itself was not opened, so re-check before quoting

## How many files and folders do real machines hold?

### Takeaway
The only large measured desktop data is old (Microsoft employees' Windows PCs, 2000-2009: median 52K files in 2004, mean 225K in 2009). No newer population study was found, so today's "typical" figure of hundreds of thousands to a few million rests on vendor baselines and anecdotes; the reported tail runs from about 27M to "hundreds of millions" of entries.

### Cited Findings

**Desktop population studies [Measured]**
- Agrawal, Bolosky, Douceur, Lorch, FAST 2007: annual snapshots of Windows PCs at Microsoft, 63,398 distinct file systems; per-year samples 11,654 (2000), 16,022 (2001), 15,011 (2002), 14,633 (2003), 13,505 (2004). — [FAST'07 paper](https://static.usenix.org/event/fast07/tech/full_papers/agrawal/agrawal_html/index.html)
- Files per file system, 2000 to 2004: mean 30K to 90K, median 18K to 52K. Directories per file system: mean 2,400 to 8,900, median 1K to 4K. — [same](https://static.usenix.org/event/fast07/tech/full_papers/agrawal/agrawal_html/index.html)
- Meyer & Bolosky, FAST 2011 (data from 2009): 857 desktop file systems on 597 computers over 4 weeks; developers, testers, managers, sales, support, writers, legal; 59% Windows 7, 20% Vista, 18% Server 2008, 3% Server 2003. Mean **225K files and 36K directories** per file system; mean capacity 194 GB. — [FAST'11 paper](https://www.usenix.org/legacy/event/fast11/tech/full_papers/Meyer.pdf)

**Vendor baselines [Vendor]**
- "A fresh install of Windows 11 (about 250,000 files)". — [voidtools FAQ](https://www.voidtools.com/faq/) (read December 2026)

**Large personal / NAS / server indexes [User]**
- About 100 million files in Everything; slowdowns first noticed around 30 million (user ath8, May 2024). — [voidtools t=15122](https://www.voidtools.com/forum/viewtopic.php?t=15122)
- About 6.7 million files and folders on a 16 GB Lenovo machine (June 2025). — [voidtools t=16639](https://www.voidtools.com/forum/viewtopic.php?t=16639)
- About 4.7 million objects (March 2024). — [voidtools t=8318](https://www.voidtools.com/forum/viewtopic.php?t=8318)
- [Snippet] NAS scan of about 1,778,000 items; a 20 TB network share described as holding "100's of millions of files"; a roughly 27-million-file index. — [voidtools t=7700](https://www.voidtools.com/forum/viewtopic.php?t=7700), [t=15122](https://www.voidtools.com/forum/viewtopic.php?t=15122), [t=9024](https://www.voidtools.com/forum/viewtopic.php?t=9024) (the search summary did not say reliably which thread holds which figure)

**HPC / shared storage [Measured]**
- [Snippet] Six LANL HPC file systems (SC 2023 poster): 600 million files, 36 million directories, 2.8 PB (about 100M files each on average). — [SC23 poster](https://sc23.supercomputing.org/proceedings/src_poster/poster_files/spostg101s3-file2.pdf)

**Large source trees**
- Windows OS repo: "approximately 3.5M files", about 300 GB as a Git repo, 440 branches built daily (May 2017) [Vendor]. — [Brian Harry, Microsoft](https://devblogs.microsoft.com/bharry/the-largest-git-repo-on-the-planet)
- Chromium: 393K tracked files ("about 400K"), about 33K directories. GitHub also tested synthetic repos of 1M and 2M files with 111K directories [Measured; post is from about 2022]. — [GitHub blog, FSMonitor](https://blog.github.com/engineering/infrastructure/improve-git-monorepo-performance-with-a-file-system-monitor/)
- Linux kernel working tree: about 88,800 files in about 5,900 directories, about 63,700 of them source files (version not stated) [Snippet; individual blog]. — [mezura blog](https://petros-papatheodorou.dev/writing/mezura/counting-the-linux-kernel/)
- Google Piper (January 2015): 2 billion lines, 9 million source files, 86 TB [Vendor, Snippet]. — [Engadget](https://www.engadget.com/2015/09/18/googles-codebase-is-ludicrously-huge-for-good-reason/). A "1 billion files" total (including copies, generated and non-source files) is attributed to Potvin & Levenberg, CACM 2016; I could not open the paper to confirm it (the CACM page returned 403). — [paper abstract page](https://research.google/pubs/why-google-stores-billions-of-lines-of-code-in-a-single-repository/)

**node_modules [User, Snippet, low quality]**
- Single-project anecdotes: about 4,000 files (180 MB) for a tiny Express server; about 19,000 files (200 MB) for a "typical microservice". — search results including [DEV](https://dev.to/leoat12/the-nodemodules-problem-29dc) and [freeCodeCamp](https://www.freecodecamp.org/forum/t/node-modules-is-huge-is-this-normal/137282) (which figure came from which page was not verified)

**Cloud drives [Vendor]**
- OneDrive: "we recommend syncing no more than a total of 300,000 items across your cloud storage". A public preview raises this to 1,000,000 items per sync instance (Windows 11, Server 2025 or macOS 27; at least 8 GB RAM, 16 GB recommended; SSD). — [Microsoft Support](https://support.microsoft.com/en-us/office/restrictions-and-limitations-in-onedrive-and-sharepoint-64883a5d-228e-48f5-b3d2-eb39e07630fa)

### Inferences
- Suggested scale tiers (a judgement from the above, not measured percentiles):
  - Typical home PC: 0.3-1M entries (floor is the 250K-file fresh Windows 11).
  - Developer workstation: 1-5M (the known laptop data point of 2.68M sits mid-range).
  - Power user / NAS / data hoarder: 5-30M.
  - Tail / file server: 100M or more.
- Growth in the measured data: median 18K to 52K over 2000-2004 is about 30% a year; mean 90K (2004) to 225K (2009) is about 20% a year. The second comparison uses two different studies and samples. Extrapolating either rate to 2026 would be unsound.
- A design target of 10M comfortable, 100M possible without falling over, covers every user report found here.

### Gaps
- No median, 90th or 99th percentile of files per machine newer than 2009 was found. The percentiles for 2009 exist only as a CDF figure (Figure 6 in Meyer & Bolosky) whose values did not extract as text.
- No measured data for macOS or Linux desktops.
- No Meta monorepo / Sapling / EdenFS file count was found.
- No Dropbox or Google Drive file-count statistics or limits were researched successfully.
- No r/DataHoarder thread with concrete counts was retrieved.
- No measured node_modules file-count distribution.

## Distributions: name length, path depth, fan-out, file size, extensions, directory fraction

### Takeaway
Directories are small (median 2 files, about a quarter contain none), median file size is 4 KB, a handful of extensions cover a large share of files, and depth has risen over time. None of the sources read gives a file-name length distribution.

### Cited Findings
All [Measured].
- Files per directory (2000-2004): 23-25% of directories contain no files; mean fell from 12.5 to 10.2; median stayed at 2. 65-67% of directories have no subdirectories; 46-49% have two or fewer entries; 90% have two or fewer subdirectories and 20 or fewer total entries. — [FAST'07](https://static.usenix.org/event/fast07/tech/full_papers/agrawal/agrawal_html/index.html)
- Files per directory in 2009: mean 6.25. — [FAST'11](https://www.usenix.org/legacy/event/fast11/tech/full_papers/Meyer.pdf)
- Directory depth: mean 6.1 to 6.9, median 5 to 6 (2000-2004). — [FAST'07](https://static.usenix.org/event/fast07/tech/full_papers/agrawal/agrawal_html/index.html). The 2009 study reports further deepening but gives the depth distribution only as a figure (x-axis to 20). — [FAST'11](https://www.usenix.org/legacy/event/fast11/tech/full_papers/Meyer.pdf)
- File size: mean 108 KB to 189 KB (2000-2004); 1-1.5% of files are zero bytes. — [FAST'07](https://static.usenix.org/event/fast07/tech/full_papers/agrawal/agrawal_html/index.html). In 2009 the mean was 318K and the **median 4K** (stable "since at least 1981"). — [FAST'11](https://www.usenix.org/legacy/event/fast11/tech/full_papers/Meyer.pdf)
- Extensions: eight extensions account for over 35% of files; the top five by count were stable 2000-2004. — [FAST'07](https://static.usenix.org/event/fast07/tech/full_papers/agrawal/agrawal_html/index.html). In 2009 the ten most popular extensions covered "less than 45%" of files (over 50% in 2000), and files with no extension had become the largest class by bytes. — [FAST'11](https://www.usenix.org/legacy/event/fast11/tech/full_papers/Meyer.pdf)
- Most files are rarely rewritten: the share of files not written since being copied averaged 66% (2000) and 76% (2004). — [FAST'07](https://static.usenix.org/event/fast07/tech/full_papers/agrawal/agrawal_html/index.html)
- 2009: most files were last modified between one month and a year earlier; about 20% within the last month. — [FAST'11](https://www.usenix.org/legacy/event/fast11/tech/full_papers/Meyer.pdf)

### Inferences
- Directory share of all entries: 2004 medians give 4K / (52K + 4K), about 7%; 2004 means give 8.9K / 98.9K, about 9%; 2009 means give 36K / 261K, about 14%. The known laptop figure of 12.6% fits. Plan for roughly 7-15% on desktops. Chromium (33K dirs / 393K files) is about 8%.
- The known laptop mean depth of 9 is above the 2004 mean of 6.9, consistent with the deepening trend (and developer trees).
- Because the median directory is tiny, per-directory overhead in an index matters; very large directories are a tail case.

### Gaps
- No sourced distribution of file-name length (mean, p99). The only figure available is the known local mean of 21 bytes.
- No p99 depth or p99 fan-out values.

## Index sizes, RAM, index time and failure modes at scale

### Takeaway
voidtools claims about 100 MB RAM and about 1 minute of indexing per 1M files; users report it holding up into the tens of millions and degrading (paging, freezes, long scans) at 30-100M or with content indexing or network shares. plocate shows a 27M-file name index in 466 MB on disk.

### Cited Findings

**voidtools Everything [Vendor]**
- Fresh Windows 11, about 250,000 files: about 5 seconds to index, about 35 MB RAM, under 14 MB disk. 1,000,000 files: about 1 minute, about 100 MB RAM, 45 MB disk. The FAQ states no maximum file count. NTFS indexes are kept current from the USN journal, so changes made while Everything is closed are not missed. — [voidtools FAQ](https://www.voidtools.com/faq/)
- Developer (void), August 2019: "Everything will use roughly 100 MB per 1 million files indexed." Size indexing and date-modified indexing cost 8-16 bytes per file each; fast path sort 4-8 bytes per file; the x86 build uses about half the RAM of x64. — [t=8318](https://www.voidtools.com/forum/viewtopic.php?t=8318)
- [Snippet] About 200 MB per 1M files during indexing; each search window about 8 bytes per file (240 MB at 30M files); Everything can index about 1M files per second, with network shares limited by the NAS. — [t=9024](https://www.voidtools.com/forum/viewtopic.php?t=9024), [t=7700](https://www.voidtools.com/forum/viewtopic.php?t=7700) (exact thread per figure not verified)
- Developer, June 2025: for a 6.7M-item setup with properties, expected about 1,717 MB (670 MB base, about 500 MB indexes, about 739 MB properties); fast size sort about 8 MB per 1M files; RAM should be at least 4x Everything's peak plus about 8 GB for the OS. — [t=16639](https://www.voidtools.com/forum/viewtopic.php?t=16639)

**Everything at scale [User unless noted]**
- About 100M files (2024): window freezes during mass modifications, searches unavailable for long periods, file monitor limits updates processed per second (version 1.4.1.1024). A helper (NotNull) replied that 1.5 is noticeably faster and updates mostly in the background. — [t=15122](https://www.voidtools.com/forum/viewtopic.php?t=15122)
- 6.7M items plus content indexing (2025): RAM grew to 10-11 GB, the system froze, programs crashed; the developer diagnosed paging. Without content indexing, 250-1,500 MB. — [t=16639](https://www.voidtools.com/forum/viewtopic.php?t=16639)
- 4.7M objects (2024): about 5 GB with content indexing, about 650 MB after disabling it. Another user saw 35 GB on 1.5.0.1366a (alpha); the developer noted a service memory leak in 1364a/1365a. — [t=8318](https://www.voidtools.com/forum/viewtopic.php?t=8318)
- [Snippet] 27M files used 2.4 GB for the database; an estimate of about 10 GB for 100M folders; an estimate of about 18 GB for 180M objects. — [t=15122](https://www.voidtools.com/forum/viewtopic.php?t=15122), [t=9024](https://www.voidtools.com/forum/viewtopic.php?t=9024) (thread attribution not verified)
- [Snippet] Failure modes: x86 build hits the 2 GB limit ("mem_alloc(): Fatal error: out of memory"); NAS snapshot directories multiply the tree (a Synology scan unfinished after about 4 hours); exclusions by path apply only after a full enumeration on folder indexes (50M-item case); a NAS scan running 12+ hours; a network share still "Scanning..." after 24 hours where other tools finished in hours. — [p=61617](https://voidtools.com/forum/viewtopic.php?p=61617), [t=6065](https://www.voidtools.com/forum/viewtopic.php?t=6065), [t=11377](https://www.voidtools.com/forum/viewtopic.php?t=11377), [t=16632](https://www.voidtools.com/forum/viewtopic.php?t=16632)
- [Snippet] Folder indexing (FindFirstFile) is much slower than NTFS MFT indexing; Everything Server is Windows-only and will not run on most NAS devices. — [t=15122](https://www.voidtools.com/forum/viewtopic.php?t=15122)

**Linux locate tools [Measured by the author]**
- About 27 million files: mlocate database 1.1 GB, plocate database 466 MB; one query took 20.118 s with mlocate and 0.008 s with plocate. plocate uses io_uring (Linux 5.1+) for asynchronous I/O and filters results by per-user visibility. No updatedb build time is given. — [plocate](https://plocate.sesse.net/)

**WizTree [Snippet]**
- One review: 231.8 GB drive with more than 1.2M files and folders scanned in 4.47 s. A competitor's page reports WizTree 4.28 at 86 s with 2,857 MiB peak memory on one system volume (entry count not captured). Neither source was opened; treat as weak. — [XDA](https://www.xda-developers.com/wiztree-scans-entire-drive-in-a-second-skips-the-windows-way/), [STRATA](https://bankkroll.github.io/STRATA/) (URL-to-figure mapping not verified)

**macOS [Vendor/author, Snippet]**
- An open-source tool named fsearch (noahdunnagan; not the Linux FSearch) claims about 1 ms name search over 8M files, with daemon memory reported variously between 21 MB and 135 MB. — [GitHub](https://github.com/noahdunnagan/fsearch)

**Synology [Vendor, Snippet]**
- Universal Search does not cover external USB/SD storage, remote folders or cloud folders; no total file-count cap was found. — [Synology KB](https://kb.synology.com/en-br/DSM/help/SynoFinder/universalsearch_overview?version=7)

### Inferences
- plocate's 466 MB / 27M is about 17 bytes per file on disk (compressed); Everything's claimed 45 MB / 1M is about 45 bytes on disk and about 100 bytes in RAM. The known 85-105 bytes per entry matches the vendor figure.
- At 100 bytes per entry: 10M = 1 GB, 30M = 3 GB, 100M = 10 GB. This is where an all-in-RAM design stops being acceptable on consumer hardware.
- The reported pain at scale is mostly about update processing, rescans, paging and optional metadata/content, not raw name matching.

### Gaps
- No sourced memory, speed or limit data for UltraSearch or Listary, and nothing for the Linux FSearch (cboxdoerfer).
- WizTree's memory per file is not documented in anything found.
- No controlled independent benchmark of Everything at 10M or 100M.

## Growth over time and churn

### Takeaway
Churn is very bursty and poorly measured: package installs and builds produce thousands of creates in seconds, and a default-size NTFS journal can hold anything from hours to months. No sourced per-hour or per-day event rates for desktops or build servers were found.

### Cited Findings
- Growth: see the file-count trend above. File-system fullness rose 14 percentage points a year on average per individual file system (2000-2004) [Measured]. — [FAST'07](https://static.usenix.org/event/fast07/tech/full_papers/agrawal/agrawal_html/index.html)
- One real test machine: a 32 MB USN journal held only about 2 hours 20 minutes of changes [User/developer, Snippet]. — [Duplicati PR 7719](https://github.com/duplicati/duplicati/pull/7719)
- Microsoft's sizing estimate: number of changes held = journal size / ((60 bytes + file name length) x 2); for 32 MB with 8.3 names about 200,000 files/directories. 32 MB is the default stated in that (old, NTFRS-era) article [Vendor, Snippet]. — [Microsoft Learn](https://learn.microsoft.com/en-us/troubleshoot/windows-server/networking/how-frs-uses-usn-change-journal-ntfs-file-system)
- Forensics-vendor illustration, not a measurement: busy developer workstations generating millions of file operations a day roll the journal in 24-48 hours; static servers retain 30+ days [Vendor, Snippet]. — [mjolnirsecurity](https://intel.mjolnirsecurity.com/artifact-usnjrnl)
- npm/yarn installs produce thousands of FileCreate records under node_modules within tens of seconds [Vendor blog, Snippet]. — [usnparser](https://www.usnparser.com/en/blog/reconstruct-user-activity-timeline-usn-journal)
- The USN journal is bounded; the oldest records are discarded when it is full. — [Meziantou](https://www.meziantou.net/reading-usn-journal-with-dotnet.htm)
- Linux inotify: watches are not recursive (one per directory, with a race for new directories); the event queue can overflow (IN_Q_OVERFLOW) and events are lost, requiring a rebuild; rename pairs are "inherently racy" and the IN_MOVED_TO may be absent. — [inotify(7)](https://man7.org/linux/man-pages/man7/inotify.7.html)

### Inferences
- A design must treat "journal wrapped / queue overflowed / events lost" as a normal path, with cheap incremental rescan and verification.
- It should coalesce bursts (install, checkout, build) and never assume a fixed event rate.
- The kernel watch count needed on Linux is roughly the number of directories, so millions of entries imply hundreds of thousands of watches.

### Gaps
- No measured creates/deletes/renames per hour for desktops, developer machines or build servers.
- No FSEvents volume data.
- No measured inotify event rates during builds, npm install or git checkout.
- The inotify `max_user_watches` default was not retrieved (inotify(7) defers to another man page).

## Hard limits and name semantics

### Takeaway
NTFS permits about 4.29 billion files, 255-character components and about 32,767-character paths; APFS on macOS is case-insensitive by default but normalization-preserving and insensitive. The index must not assume 260-character paths, one case rule or one Unicode form.

### Cited Findings
- NTFS maximum files per volume 2^32 - 1 (4,294,967,295), described as theoretical, not tested [Vendor, Snippet]. — [Microsoft, Windows Server 2003 file server limits](https://learn.microsoft.com/en-us/previous-versions/windows/it-pro/windows-server-2003/cc780559(v=ws.10))
- Windows MAX_PATH is 260; extended paths reach approximately 32,767 characters with components commonly up to 255. Long-path behaviour needs both the LongPathsEnabled registry value and an app manifest opt-in. The file system treats names as an opaque sequence of WCHARs (no normalization). — [Microsoft Learn: path limits](https://learn.microsoft.com/en-us/windows/win32/fileio/maximum-file-path-limitation)
- Comparison table: name length 255 Unicode characters for NTFS, exFAT and FAT32 (UDF 127 Unicode / 254 ASCII); path 32,760 (note the slight disagreement with 32,767 above). Case-sensitive: NTFS optional, exFAT no, FAT32 no, UDF yes; all preserve case. Only NTFS has a file change log; exFAT and FAT32 do not. — [Microsoft Learn: file system comparison](https://learn.microsoft.com/en-us/windows/win32/fileio/filesystem-functionality-comparison)
- APFS: macOS default is case-insensitive (case-sensitive variant exists); iOS is case-sensitive; names are stored as UTF-8 with normalization preserved; normalization-insensitive since High Sierra; invalid UTF-8 and code points unassigned in Unicode 9.0 are rejected; readdir returns hash order. (Retired Apple document.) — [Apple APFS FAQ](https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/APFS_Guide/FAQ/FAQ.html)
- APFS supports 2^63 files per volume; HFS+ 2^32 - 1 [Snippet, secondary]. — [Wikipedia: Apple File System](https://en.wikipedia.org/wiki/Apple_File_System)
- ext4: default mke2fs inode_ratio is 16384 (one inode per 16 KiB) [Snippet]. — [wiki](https://wiki.kewl.org/_export/xhtml/tools:inodes). Case-insensitive lookup is per directory (+F attribute on an empty directory; needs the casefold feature). — [kernel.org ext4 docs](https://docs.kernel.org/filesystems/ext4/)
- XFS: inode64 is the default, so inode numbers can exceed 32 bits [Snippet]. — [kernel.org XFS](https://docs.kernel.org/admin-guide/xfs.html)

### Inferences
- A 1 TB ext4 volume at the default ratio has about 65M inodes, so a Linux NAS can legitimately exceed 100M entries on a few TB.
- Store file IDs as 64-bit (XFS, APFS) and do not assume they fit 32 bits.
- "255" means different units per file system (UTF-16 units on NTFS, bytes on Linux). A UTF-8 buffer for one NTFS name may need up to about 765 bytes. This comes from general knowledge, not from a source fetched here.
- Linux names are arbitrary bytes and need not be valid UTF-8; plocate's handling of non-UTF-8 names is a reported weak spot. This also rests partly on general knowledge.

### Gaps
- Linux NAME_MAX 255 bytes and PATH_MAX 4096 were given in the brief but not verified here (the kernel header fetch returned HTTP 429). Source to cite: include/uapi/linux/limits.h.
- The ext4 and XFS absolute inode maxima, and macOS path-length limits, were not sourced.
- MFT record counts seen in practice: nothing beyond the user reports above.

## Multiple volumes, external drives, network shares and cloud placeholders

### Takeaway
External and network storage is common among consumers (45% use an external HDD, 19% a NAS, in a vendor survey), and these volumes lack the fast change-journal path. No data was found on how often cloud placeholders occur on real machines.

### Cited Findings
- Western Digital World Backup Day survey (Researchscape, February 2025, 6,118 respondents, 10 countries): 45% use an external HDD, 19% a NAS. Vendor-commissioned, about backup habits [Vendor, Snippet]. — [Western Digital](https://www.westerndigital.com/company/newsroom/press-releases/2025/2025-03-25-western-digital-world-backup-day). UK subsample of 562: 37% external HDD, 8% NAS. — [SecurityBrief UK](https://securitybrief.co.uk/story/western-digital-survey-reveals-global-data-backup-trends)
- Everything indexes mapped drives, NAS and shares as "folder indexes" added manually; on some setups network drives are invisible unless it runs as a standard user with the service. — [voidtools FAQ](https://www.voidtools.com/faq/)
- OneDrive Files On-Demand lets users access files without downloading all of them; the 300,000-item guidance applies even when not all items are synced. — [Microsoft Support](https://support.microsoft.com/en-us/office/restrictions-and-limitations-in-onedrive-and-sharepoint-64883a5d-228e-48f5-b3d2-eb39e07630fa)
- Developer, 2025: "Everything is not really designed for offline files" (said in the context of content indexing). — [t=16639](https://www.voidtools.com/forum/viewtopic.php?t=16639)

### Inferences
- Index per volume, with each volume able to be offline, removed and re-attached, and with its own change-detection method (USN on NTFS; periodic rescan for exFAT, FAT32 and SMB shares).
- Placeholders should be indexed from directory metadata only. Opening them or reading content may trigger a download, so content and property extraction must check placeholder attributes first. (General Windows behaviour, not verified from a fetched source.)
- Network and NAS volumes are the likely worst case for index time; support excluding snapshot directories and excluding paths before enumeration.

### Gaps
- No data on the share of machines with multiple volumes, mapped shares or cloud-only files.
- No iCloud file-count data or documentation on placeholder semantics was researched.
