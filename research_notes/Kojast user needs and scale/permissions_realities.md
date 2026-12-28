# Permission and privilege realities for a cross-platform filename indexer (as of 28 December 2026)

Conventions: "Tested" marks a first-hand experiment run for these notes on 28 Dec 2026 on Windows 11 Home build 10.0.26300, PowerShell 7, non-elevated token (one machine; not a documented contract). "Forum/community" marks non-authoritative sources. Several findings below rest on search-result summaries of pages that were not opened; those are flagged "(search summary)".

## 1. Windows: what needs administrator rights, and what a standard user can do

### Takeaway
Raw volume access and the classic journal/enumeration FSCTLs need elevation, but a standard user can read the USN journal through the undocumented unprivileged FSCTL (no file names, only file/parent IDs), and a recursive ReadDirectoryChangesW watch does report names inside folders the user cannot list. The second point is a disclosure hazard if a daemon persists or re-serves those names.

### Cited Findings
- Direct access to a disk or volume is restricted: "The caller must have administrative privileges." With `dwDesiredAccess` = 0 an application can query attributes without that access — [CreateFileW, Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew)
- Microsoft's page on change-journal volume handles only says to open `\\.\X:` with CreateFile; it states no privilege rule itself — [Obtaining a volume handle](https://learn.microsoft.com/en-us/windows/win32/fileio/obtaining-a-volume-handle-for-change-journal-operations)
- Tested, non-elevated:
  - `\\.\C:` with GENERIC_READ: fails, error 5 (access denied).
  - `\\.\C:` with access 0: opens, but FSCTL_QUERY_USN_JOURNAL, READ_USN_JOURNAL, READ_UNPRIVILEGED_USN_JOURNAL and ENUM_USN_DATA all fail with error 1 (the handle is useless for them).
  - Root directory `C:\` (or `\\.\C:\`) opened with FILE_TRAVERSE (0x20) or GENERIC_READ and FILE_FLAG_BACKUP_SEMANTICS: FSCTL_QUERY_USN_JOURNAL succeeds; FSCTL_READ_UNPRIVILEGED_USN_JOURNAL (0x903AB) succeeds; FSCTL_READ_USN_JOURNAL fails error 5; FSCTL_ENUM_USN_DATA fails error 5.
  - Of 204,600 unprivileged V2 records read, **0 carried a file name** (the test stopped at a call cap, so this is not the whole journal).
- Community projects report the same recipe and the same name withholding (0 of 107 named, even with an administrator token), and that no Microsoft page documents the FSCTL (search summary) — [PeekBuddy issue #31](https://github.com/nobuddyorg/PeekBuddy/issues/31), [PeekBuddy #47](https://github.com/nobuddyorg/PeekBuddy/issues/47), [libUSNJournal](https://github.com/FaultyPine/libUSNJournal), [TagShelf #2](https://github.com/bikram-agarwal/TagShelf/issues/2). The expected Microsoft Learn URL for the FSCTL returned 404.
- One project proposes resolving names lazily with OpenFileById from the file reference number (search summary; a design, not a measurement) — [PeekBuddy](https://github.com/nobuddyorg/PeekBuddy/issues/31)
- ReadDirectoryChangesW requires the watched directory to be opened with FILE_LIST_DIRECTORY; the page documents no per-subfolder access check. On buffer overflow the whole buffer is discarded (returns TRUE with 0 bytes) and the caller must re-enumerate; network watches fail with buffers over 64 KB; unsupported file systems/redirectors return ERROR_INVALID_FUNCTION — [ReadDirectoryChangesW, Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw)
- Tested: a subfolder was ACL-denied "list folder" (RD) for the current user (listing threw UnauthorizedAccess). A recursive FileSystemWatcher (which wraps ReadDirectoryChangesW) on the parent still delivered `nolist\secret-name.txt` when a file was created there.
- Tested: a 20 s recursive watch on `C:\Windows` by the non-elevated token received 180 events, 174 of them in folders (3 distinct) that the same token cannot list.
- "Bypass traverse checking" is granted to all users by default; it allows passing through folders but not listing them (search summary) — [Microsoft Learn](https://learn.microsoft.com/en-us/windows/security/threat-protection/security-policy-settings/bypass-traverse-checking)
- Tested: a non-elevated full walk of the system drive enumerated 2,294,076 files and 362,078 directories in 149 s and was denied on 105 directories: Windows 48, ProgramData 39, Program Files 5, $Recycle.Bin 5, Users 3, Program Files (x86) 2, System Volume Information 1, Config.Msi 1, Recovery 1. Each denial hides a whole subtree, so the number of files missed is unknown.

### Inferences
- A no-admin Windows indexer is viable: initial crawl by directory walk, then catch-up after restart from the unprivileged USN journal (IDs + reason codes, resolve parent IDs to paths it already knows, lazy lookup for new IDs), plus ReadDirectoryChangesW for live names. What admin adds is the fast initial enumeration and named journal records, plus other users' and protected trees.
- Because RDCW leaks names from unlistable folders, a per-user daemon should verify that the user can list the parent before storing or returning an entry learned from a watch event.
- A standard user's walk omits other users' profile contents, which for a single-user PC is a small loss.

### Gaps
- FSCTL_QUERY_FILE_LAYOUT: privilege requirement not researched/verified (not tested).
- Unprivileged USN behaviour on ReFS, removable drives, and older builds (Windows 10) not tested. Whether withholding names is absolute in all builds is not documented.
- Raymond Chen / Microsoft statement about RDCW not access-checking subfolders: none found; evidence is the experiment only.
- The test account may be an administrator with a filtered token; a true standard account was not tested.

## 2. Windows: other file systems, cloud placeholders, network and encrypted volumes

### Takeaway
The USN route covers NTFS (and reportedly ReFS) only; FAT32/exFAT and many network/virtual file systems need walking and watching or rescans. Enumeration of cloud placeholders appears safe, opening them may hydrate.

### Cited Findings
- Community reports: the unprivileged journal works for a standard user on NTFS and ReFS (builds 26100, 26200); exFAT/FAT32 return error 1; a volume with no journal returns 1179 (search summary) — [PeekBuddy #47](https://github.com/nobuddyorg/PeekBuddy/issues/47)
- A Rust USN crate notes FSCTL enumeration supports NTFS and that ReFS availability depends on the implementation (search summary) — [usn-journal-rs](https://crates.io/crates/usn-journal-rs)
- One project reports overlapped reads on a Dev Drive failing with ERROR_INVALID_USER_BUFFER (1784), requiring synchronous reads (search summary, anecdotal) — [PeekBuddy #47](https://github.com/nobuddyorg/PeekBuddy/issues/47)
- ReadDirectoryChangesW is documented as supported on SMB 3.0, CsvFS and ReFS — [Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw)
- FILE_ATTRIBUTE_RECALL_ON_OPEN only appears in directory enumeration results, and opening such an item can fetch from the remote store (search summary) — [File attribute constants](https://learn.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants). A project reports that listing placeholders left the dataless count unchanged — [goose PR 13191](https://github.com/aaif-goose/goose/pull/13191)
- Everything's "folder indexing" (non-USN) covers local, external, network drives, shares, cloud storage and virtual file systems — [voidtools Indexes](https://www.voidtools.com/support/everything/indexes/)

### Inferences
- BitLocker: an unlocked volume is presented through the normal file system stack, so it should not change indexing; a locked volume is unreadable. The bigger issue is that a persisted index can hold names from an encrypted volume on an unencrypted one. (Not sourced; verify.)
- Indexing should use enumeration metadata only and never open placeholder files.

### Gaps
- No authoritative Microsoft statement found that enumeration never hydrates OneDrive placeholders.
- BitLocker, Dev Drive performance-mode/filter behaviour: no primary source obtained.

## 3. Windows: enterprise controls, Administrator Protection, antivirus

### Takeaway
Since autumn 2026, Administrator Protection (opt-in on home PCs, on by default where Microsoft's new security baselines are applied) makes every elevation an explicit Windows Hello-gated prompt running under a separate hidden profile; this punishes "run elevated on each launch" designs and favours a one-time service install.

### Cited Findings
- Administrator Protection: "now available with KB5120998", "off by default"; editions Home, Pro, Enterprise, Education; not supported on Windows 365/AVD or Windows Server yet; page updated 2 Dec 2026 — [Microsoft Learn](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/administrator-protection/)
- With Windows security baselines (26H2, 25H2, 24H2) it becomes enabled by default with the October 2026 security update — same page.
- Mechanics: user gets a deprivileged token; elevation uses a hidden, system-generated, profile-separated account; no auto-elevation; settings do not carry between the normal and elevated profiles; elevated apps cannot reach network drives mapped in the unelevated session; not recommended for devices needing Hyper-V or managed with LAPS — same page.
- App Control for Business policies are device-wide; AppLocker can target users/groups and can apply to non-user (SYSTEM) processes on Windows 10/11; policies can block unsigned scripts and MSIs; Microsoft steers to App Control and only security-fixes AppLocker (search summary) — [App Control and AppLocker overview](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/app-control-for-business/appcontrol-and-applocker-overview)
- Intune Endpoint Privilege Management is Microsoft's route to remove local admins while allowing specific elevations; licensed add-on/Suite (search summary) — [EPM tutorial](https://learn.microsoft.com/intune/epm/tutorial-admin-to-standard-user)
- Everything builds have been flagged by AV products (Symantec, Microsoft, Trend Micro as PUA/spyware, Cisco, Malwarebytes), treated by voidtools as false positives; none of the threads found attributes this to raw volume reads (search summary) — [Symantec](https://www.voidtools.com/forum/viewtopic.php?p=41035), [Microsoft detection, 1.5.0.1358a](https://www.voidtools.com/forum/viewtopic.php?p=61546), [Trend Micro](https://voidtools.com/forum/viewtopic.php?p=32753)

### Inferences
- On managed devices with no local admin, the privileged helper will often be uninstallable without IT; unsigned per-user binaries may also be blocked by App Control/AppLocker. The unprivileged mode is therefore the baseline, not a fallback.
- A helper installed as a service once (signed MSI, deployable by Intune) avoids repeat prompts under Administrator Protection.

### Gaps
- No source found on how Defender ASR or EDR products react specifically to raw volume/MFT reads. EDRs may treat raw disk reads as suspicious (credential-theft technique); this is unverified here.
- No source on service installation behaviour specifically under Administrator Protection or Smart App Control's effect on unsigned open-source daemons.

## 4. How many Windows (and desktop) users can actually elevate

### Takeaway
There is no good published figure for home users. Structurally the first account on Windows and macOS is an administrator, so most personal-device owners can elevate; in managed fleets many cannot, but survey numbers are old, vendor-sponsored and inconsistent.

### Cited Findings
- Windows setup disables the built-in Administrator and creates another local account that is a member of Administrators — [Microsoft Learn, Local accounts](https://learn.microsoft.com/en-us/windows/security/identity-protection/access-control/local-accounts)
- The first account created in Mac setup gets administrator privileges (search summary) — [Apple Platform Support](https://support.apple.com/guide/platform-support/sup72e8c67c3/web)
- UK Cyber Security Breaches Survey 2025: 68% of businesses restrict IT admin and access rights to specific users (73% in 2024). Measures whether a restriction exists, not the share of users (search summary, via a secondary page) — [nhimg.org statistics guide](https://nhimg.org/privileged-access-statistics-guide)
- Older PAM survey (undated, EMA-style): ~88% of respondents give employees local admin on company PCs; about a quarter of large-business employees have elevated workstation privileges (search summary) — [Bravura research report](https://www.bravurasecurity.com/hubfs/A.%20Product%20Collateral/Hitachi%20ID%20Bravura%20Privilege/%5BResearch%20Report%5D%20Advancing%20PAM%20to%20Address%20Modern%20Business%20Requirements.pdf)
- PolicyPak survey of 500 organisations (about 5 years old): 57% assign local admin to many standard users (search summary) — [PolicyPak](https://www.policypak.com/resources/whitepapers/top-5-reasons-admins-give-away-local-admin-rights/)
- Oso x Cyera Least Privilege Report 2026 (2.4M workers): many organisations keep about 5% administrative users, some near 30%. This is application/data admin access, not necessarily local admin (search summary) — [Oso](https://www.osohq.com/research)
- BeyondTrust 2026 Microsoft Vulnerabilities Report: 1,273 Microsoft vulnerabilities in 2025 (1,360 in 2024), critical up from 78 to 157; about 40% elevation-of-privilege; used to argue for removing admin rights (search summary). Contains no prevalence figure that was found — [SecureWorld](https://www.secureworld.io/industry-news/microsoft-vulnerabilities-report-2026)

### Inferences
- Reasonable planning assumption (judgement, not data): personal devices mostly can grant admin/FDA if persuaded; a substantial and growing minority of corporate users cannot. Do not quote a percentage.

### Gaps
- No Microsoft, Apple or telemetry statistic on the share of home users running as admin, or able to grant Full Disk Access. No 2025-26 survey with a defensible enterprise local-admin prevalence. No data at all on how many users do grant FDA when asked.

## 5. voidtools Everything: modes and security record

### Takeaway
Everything offers three modes (SYSTEM service, per-launch elevated indexing process in 1.5, slow folder indexing without admin), documents openly that the service exposes all NTFS names to any local user, and its HTTP server is off by default but unauthenticated if enabled with empty credentials.

### Cited Findings
- Service: lets Everything index NTFS without running as admin; installed by default; about 1 MB RAM. "Any local user can use the Everything service to obtain a list of all NTFS filenames." Only the voidtools-signed Everything process can access the service; it gives names only, not file access — [voidtools Service](https://www.voidtools.com/support/everything/everything_service/)
- "Run indexing process as administrator" (1.5): separate elevated indexer, main UI unprivileged, no system changes, UAC prompt on each start — same page.
- Without either: add volumes/folders under Options > Folders; "much slower"; does not use the service — same page.
- CVE-2025-12683 (published 4 Nov 2025, CNA Gridware): the SYSTEM service's named pipe has a NULL DACL, giving all users full permission; local DoS, or privilege escalation only if chained; CVSS 4.0 5.8; affected "=<1.4.1.1029" — [CVE record](https://cveawg.mitre.org/api/cve/CVE-2025-12683). This is in tension with the docs' statement that only the signed Everything process can access the service.
- CVE-2020-24567 (disputed): before 1.4.1 nightly 2020-08-18, DLL planting (urlmon.dll) in the install directory, relevant only if low-privileged users can write there — [CVE record](https://cveawg.mitre.org/api/cve/CVE-2020-24567)
- CVE-2023-27704 (regex DoS) and CVE-2021-20784 (HTTP header injection, 1.0-1.2, non-Lite) (search summary) — [CVE list](https://vulners.com/search/vendors/voidtools/products/everything), [JVN68971465](https://jvn.jp/en/jp/JVN68971465/)
- HTTP server directory traversal (arbitrary file read) reported 9 May 2023; first fix incomplete; fixed in 1.4.1.1024 / 1.5.0.1347a on 26 May 2023 — [voidtools forum](https://www.voidtools.com/forum/viewtopic.php?t=13267)
- HTTP server: disabled by default; empty username and password disables authentication; no TLS (Basic auth); names/paths/sizes/dates remain visible even with downloads disabled; docs say not to expose it to the internet — [voidtools HTTP](https://www.voidtools.com/support/everything/http/)

### Inferences
- Lessons: restrict the IPC endpoint with an explicit DACL; ship no network listener by default; if serving names across users, state it or filter per caller.

### Gaps
- No report or advisory found for Everything HTTP/ETP servers being indexed by Shodan or Censys (searched twice). Treat that claim as unconfirmed. ETP server documentation not fetched.
- Affected/fixed status of CVE-2025-12683 after 1.4.1.1029 not verified.

## 6. macOS: TCC and Full Disk Access

### Takeaway
Without consent, Desktop, Documents, Downloads, iCloud Drive, third-party cloud storage, removable and network volumes and Time Machine backups are gated, and Full Disk Access (FDA) is the only practical route for a daemon. Apple tightened FDA in late 2026 (macOS 27.3), which directly affects this kind of tool.

### Cited Findings
- Protected locations (author says not comprehensive, no official list): ~/Documents, ~/Downloads, ~/Desktop, removable volumes, iCloud Drive, third-party cloud storage, network volumes, Time Machine backups. Daemons can be added to FDA as individual binaries but normally cannot be given individual Files & Folders grants — [Eclectic Light, 7 Apr 2026](https://eclecticlight.co/2026/04/07/privacy-protected-folders/)
- FDA does not override POSIX permissions or ACLs; for command-line tools the user adds the terminal app (search summary) — [Eclectic Light explainer](https://eclecticlight.co/2025/11/08/explainer-permissions-privacy-and-tcc/)
- Apple DTS states the list of protected locations is undocumented and changes over time (search summary of a quote) — [blakecrosley.com](https://blakecrosley.com/blog/macos-full-disk-access-ai-agents)
- Apple, 2 Oct 2026: will add controls so FDA can be granted only "with very explicit user action"; says FDA "largely sidesteps" privacy controls to let backup apps work — [Apple Developer News](https://developer.apple.com/news/?id=p6zjojqw)
- Apple, 16 Nov 2026 (macOS 27.3 beta 2): guidance steering users to grant only specific folders instead of FDA; "ask every time" option; increased warnings; existing grants remain; **entitlements to keep the previous experience are offered to FDA disk-backup apps and accessibility tools** (file search is not named); apps must handle access to only a limited set of folders — [Apple Developer News](https://developer.apple.com/news/?id=oqng0zjk)
- As shipped (16 Dec 2026): FDA moved to a separate global-controls block; adding an app shows a series of warnings (three OK clicks) pushing toward Files & Folders; per-folder grants offered; a new "System & App Protection Override" setting — [Eclectic Light](https://eclecticlight.co/2026/12/16/how-macos-golden-gate-27-3-has-changed-privacy-settings/)
- MDM: FDA (SystemPolicyAllFiles) can be pre-granted by a PPPC profile only from user-approved MDM; a locally installed profile is rejected; on unmanaged Macs the user must add the daemon in System Settings (forum, search summary) — [Apple forums 804548](https://developer.apple.com/forums/thread/804548), [NHI PPPC guide](https://nhimg.org/macos-tcc-pppc-guide)
- Standard users may be unable to unlock the FDA pane (Jamf community, 2023, search summary) — [Jamf](https://community.jamf.com/general-discussions-2/pppc-not-enabling-systemfilesallaccess-for-adminbyrequest-29578)

### Inferences
- Design macOS around per-folder grants working well (Desktop/Documents/Downloads + chosen volumes), with FDA optional. Onboarding that demands FDA is now higher-friction and politically exposed.
- A stable code signature matters, because TCC grants attach to the signed identity (general platform behaviour; not sourced here).

### Gaps
- No primary Apple source for which of Mail, Messages, Safari data and other apps' containers are FDA-only (well known historically, but not verified in this pass).
- Whether a non-backup open-source indexer can obtain the 27.3 entitlement: unknown; details "available soon" as of 16 Nov 2026.
- Apple PPPC deployment guide page not fetched.

## 7. macOS: FSEvents and Endpoint Security

### Takeaway
FSEvents works without root and filters by ordinary Unix permissions, but historically not by TCC: a 2019 disclosure showed it reporting names in TCC-protected folders. Endpoint Security is not realistic for a small open-source tool.

### Cited Findings
- "users do not receive any events unless the user can reach the modified directory through standard file system permissions"; only root applications are guaranteed all events (Apple archived guide) — [FSEvents security](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/FileSystemEventSecurity/FileSystemEventSecurity.html)
- Architecture: kernel passes raw events to user space through a special device (also used by Spotlight); a daemon filters them and keeps a persistent database of changes; the guide (old) describes directory-level granularity — [FSEvents overview](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/TechnologyOverview/TechnologyOverview.html)
- Jeff Johnson, 9 Oct 2019: an app with no special permission could observe creations, renames, deletions (names, not contents) in protected directories, live and retroactively; unfixed in 10.15 — [lapcatsoftware](https://lapcatsoftware.com/articles/disclosure.html)
- Endpoint Security: `es_new_client` requires the restricted entitlement `com.apple.developer.endpoint-security.client`, root, and user approval (FDA) (search summary) — [es_new_client](https://developer.apple.com/documentation/endpointsecurity/es_new_client(_:_:).md), [entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.endpoint-security.client.md), [Red Canary wiki](https://github.com/redcanaryco/mac-monitor/wiki/5.-Endpoint-Security-Overview)
- Entitlement approval is slow and discretionary: one developer reports 13 months; another pending since 30 Sep 2026 as of 1 Dec 2026; some get development but not distribution (forum, search summary) — [860837](https://developer.apple.com/forums/thread/860837), [791996](https://developer.apple.com/forums/thread/791996)

### Inferences
- Use public FSEvents from a per-user LaunchAgent; no root helper is needed for change tracking of the user's own files.

### Gaps
- Whether the 2019 TCC leak still reproduces on macOS 26/27 is unverified; test it.
- `kFSEventStreamCreateFlagFileEvents` (per-file events, available since 10.7 from background knowledge) could not be fetched from Apple docs (404); how permission filtering applies with that flag is unverified. `/dev/fsevents` root-only access not sourced.

## 8. macOS: signing, notarisation, App Store sandbox, dataless files

### Takeaway
Distribution outside the store needs Developer ID signing plus notarisation (99 USD/year; waivers only for nonprofits, education, government). The App Store sandbox is incompatible with whole-disk indexing. iCloud dataless folders can be materialised merely by enumerating or stat-ing paths unless the process opts out.

### Cited Findings
- Apple Developer Program: 99 USD per year; fee waivers for eligible nonprofits, accredited educational institutions, government — [What's included](https://developer.apple.com/programs/whats-included/)
- macOS 10.15+: apps distributed outside the App Store must be Developer ID-signed and notarised to run under default Gatekeeper settings (search summary) — [Notarizing macOS software](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution.md), [Platform Security](https://support.apple.com/guide/security-pdf/app-code-signing-process-sec3ad8e6e53/web)
- App Sandbox is required for the App Store; a sandboxed app has its own container and no unrestricted home-folder access; Authorization Services, terminating other apps, etc. are forbidden — [Protecting user data with App Sandbox](https://developer.apple.com/documentation/security/protecting-user-data-with-app-sandbox.md)
- TN3150: enumerating a directory or `fileExists` can materialise dataless items (trace shows `getattrlistbulk` causing materialisation); `stat`/`getattrlist` report `SF_DATALESS` but materialise dataless intermediate folders; opt out with `setiopolicy_np(IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES, ..., IOPOL_MATERIALIZE_DATALESS_FILES_OFF)` and handle EDEADLK — [TN3150](https://developer.apple.com/documentation/technotes/tn3150-getting-ready-for-data-less-files.md)

### Inferences
- The crawler should set the no-materialise I/O policy process-wide and treat EDEADLK folders as "not locally listable".

### Gaps
- Unsigned source builds / Homebrew distribution behaviour under Gatekeeper on macOS 27 not researched.

## 9. Linux: inotify, fanotify, kernels, non-root visibility

### Takeaway
Unprivileged indexing means inotify (or per-inode fanotify, which adds nothing essential): per-directory marks, a per-user limit that scales to at most 1,048,576 since kernel 5.11, and no remote-change events. Whole-filesystem watching needs CAP_SYS_ADMIN.

### Cited Findings
- Defaults: kernel 5.10 fixed `max_user_watches` = 8192; kernel 5.11 computes 1% of low memory / watch cost, clamped to [8192, 1048576], watch cost = sizeof(inotify_inode_mark) + 2 x sizeof(inode) (checked in source) — [v5.11 inotify_user.c](https://github.com/torvalds/linux/blob/v5.11/fs/notify/inotify/inotify_user.c), [v5.10](https://github.com/torvalds/linux/blob/v5.10/fs/notify/inotify/inotify_user.c)
- Current mainline also: `max_user_instances` 128, `max_queued_events` 16384 — [inotify_user.c](https://raw.githubusercontent.com/torvalds/linux/master/fs/notify/inotify/inotify_user.c)
- Cost estimate in the patch discussion: about 1,760 bytes per watch on one configuration; it pins the inode (search summary) — [LKML patch](https://lore.kernel.org/linux-fsdevel/20201029154535.2074-1-longman@redhat.com/)
- inotify is not recursive; misses remote changes on network file systems (poll instead); cannot monitor /proc, /sys, /dev/pts; queue overflow (IN_Q_OVERFLOW) loses events; new subdirectories must be scanned after watching — [inotify(7)](https://man7.org/linux/man-pages/man7/inotify.7.html)
- Unprivileged fanotify since 5.13 (and 5.10.220): must identify objects by file handle; inode marks only (no FAN_MARK_MOUNT/FILESYSTEM); no unlimited queue/marks; no pid of other processes — [fanotify_init(2)](https://man7.org/linux/man-pages/man2/fanotify_init.2.html)
- Versions: FAN_REPORT_FID 5.1; FAN_REPORT_DIR_FID and FAN_REPORT_NAME (together DFID_NAME) 5.9; FAN_REPORT_TARGET_FID 5.17 (backported 5.15.154, 5.10.220) — [fanotify_init(2)](https://man7.org/linux/man-pages/man2/fanotify_init.2.html). FAN_MARK_FILESYSTEM 4.20, needs CAP_SYS_ADMIN; FAN_RENAME 5.17 (backported likewise); marking requires read permission on the object — [fanotify_mark(2)](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html)
- File-handle groups get EXDEV on btrfs subvolumes whose fsid differs from the superblock's (since 6.8 specifically for mount/filesystem marks on a subvolume and mixed marks), ENODEV on zero-fsid filesystems such as FUSE, EOPNOTSUPP where handles cannot be encoded — [fanotify_mark(2)](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html)
- Kernels: Ubuntu 22.04 5.15, 24.04 6.8, 26.04 7.0 (GA) — [Ubuntu release cycle](https://ubuntu.com/about/release-cycle). Debian 12 6.1, Debian 13 6.12 — [Debian 13 release notes](https://www.debian.org/releases/trixie/release-notes/whats-new.en.html). RHEL 8 4.18, 9 5.14, 10 6.12 (latest 8.10, 9.9, 10.3) — [Red Hat release dates](https://access.redhat.com/articles/red-hat-enterprise-linux-release-dates). SteamOS 3.8.10 (17 Jun 2026) 6.16; 3.8.28 (24 Sep 2026) 6.18.50 (search summary) — [GamingOnLinux](https://www.gamingonlinux.com/2026/09/steamos-3-8-28-stable-released-with-big-improvements-for-steam-deck-steam-machine-and-more-hardware-support/), [TechPowerUp](https://www.techpowerup.com/350088/steamos-3-8-stable-release-wider-handheld-support-and-improvements-for-diy-steam-machines)

### Inferences
- With the task's 144,741-directory tree: the default limit reaches that only if 1% of RAM / watch cost >= 144,741; at roughly 1.2-1.8 KB per watch this needs about 17-25 GB RAM (arithmetic estimate; real struct sizes vary), so 8-16 GB machines may hit the default limit. Kernel memory for that many watches is on the order of 170-260 MB. Note RHEL 8's 4.18 predates 5.11 and may keep 8192 (Red Hat backports not checked).
- Unprivileged fanotify offers little over inotify for an indexer: still per-inode, same scaling; needs DFID_NAME (5.9+) and works on fewer filesystems.
- Every listed distro except RHEL 8 (4.18; backports unchecked) has a new enough kernel for a privileged FAN_MARK_FILESYSTEM + DFID_NAME helper; FAN_RENAME needs 5.17+ or backport (Ubuntu 22.04 5.15 carries it only if >= 5.15.154 base; RHEL 9 backports unchecked).
- A non-root walk misses other users' 0700 homes, /root, many /var subtrees (standard Unix permissions; not measured here).

### Gaps
- Distro-specific sysctl overrides for max_user_watches not surveyed. No measured non-root walk on Linux. SteamOS immutable-root implications for installing a helper not researched.

## 10. Linux: sandboxes, special file systems, plocate

### Takeaway
Flatpak and Snap are poor homes for an indexer's daemon; plocate is the reference model for privileged indexing with per-caller filtering.

### Cited Findings
- Flatpak `--filesystem=host` still excludes reserved paths (/app, /bin, /dev, /etc, /lib, /proc, /run except some subpaths, /sbin, /usr); host /etc and OS files appear under /run/host via host-os/host-etc; other apps' ~/.var/app is not included by home/host (search summary) — [Flatpak sandbox permissions](https://docs.flatpak.org/en/latest/sandbox-permissions.html)
- The document portal exposes files through FUSE — [xdg-desktop-portal](https://flatpak.github.io/xdg-desktop-portal/docs/documents-and-fuse.html); file monitoring does not report underlying changes for portal-opened files (forum) — [GNOME Discourse](https://discourse.gnome.org/t/gio-filemonitoring-alternatives-for-flatpak/29442)
- Snap `home` covers only non-hidden files (auto-connected on classic systems); hidden paths need `personal-files` (not auto-connected, store approval); /mnt and /media via `removable-media`; classic confinement is not granted merely for arbitrary file access (search summary) — [home interface](https://snapcraft.io/docs/home-interface), [personal-files](https://snapcraft.io/docs/reference/interfaces/personal-files-interface/)
- updatedb.conf: PRUNEFS skips filesystem types (and anything mounted beneath); PRUNE_BIND_MOUNTS skips bind mounts; btrfs subvolume mounts look like bind mounts to the kernel and may be skipped if the FS root is also mounted — [updatedb.conf(5)](https://man.archlinux.org/man/updatedb.conf.5.en)
- overlayfs: st_ino is unique only with st_dev and both can change over a non-directory's lifetime; changing underlying layers while mounted is undefined behaviour — [kernel docs](https://docs.kernel.org/filesystems/overlayfs.html)
- plocate: "a user will only see a file if find(1) would list it (all directories from the root have +rx)"; on 27 million files, 0.008 s vs mlocate 20.1 s; database 466 MB vs 1.1 GB — [plocate](https://plocate.sesse.net/)
- `updatedb --require-visibility` (default yes): database is group `plocate`, unreadable to others; locate is set-gid, checks parent-directory permissions as the calling user before reporting each entry. With `no`, users can find names they could not otherwise — [updatedb(8), Debian](https://dyn.manpages.debian.org/trixie/plocate/updatedb.8.en.html)
- openSUSE packaged plocate without setgid, run as nobody, with visibility checking disabled, so defaults differ by distro (search summary) — [openSUSE patch](https://src.opensuse.org/rpm/plocate/src/branch/devel/disable-visibility.patch)

### Inferences
- Indexer policy: prune pseudo filesystems by type; treat NFS/SMB/sshfs/FUSE as rescan-only (and opt-in); key entries by (mount/subvolume, path) rather than inode; skip btrfs snapshot trees and container overlay mounts by default but explicitly include real btrfs subvolumes such as /home.
- Inside Flatpak/Snap a full indexer effectively requires near-host permissions and still cannot install a privileged helper; ship native packages.

### Gaps
- No source on inotify behaviour under Flatpak `--filesystem=host` (expected to work as a normal bind mount; untested). No primary source fetched for NFS/sshfs specifics beyond inotify(7).

## 11. Cross-platform: hiding results the caller may not see, and its cost

### Takeaway
Established tools trim at query time (plocate, Windows enterprise search lineage) or keep per-user scope; a per-user daemon that indexes only what its own user can list avoids the problem. No published desktop measurement of query-time check cost was found.

### Cited Findings
- plocate filters at query time as the calling user (above) — [updatedb(8)](https://dyn.manpages.debian.org/trixie/plocate/updatedb.8.en.html)
- Microsoft's retired Indexing Service checked ACLs per result before returning it; SharePoint captures ACLs at index time, trims at query time and caches check results per unique security descriptor (search summary) — [Indexing Service security](https://learn.microsoft.com/en-us/previous-versions/windows/desktop/indexsrv/putting-security-features-to-work), [SharePoint security model](https://learn.microsoft.com/en-us/previous-versions/office/developer/sharepoint-2007/aa981314(v=office.12))
- Enterprise search research: access-check time rises dramatically when checks must go off-host (search summary) — [Bailey/Hawking](https://david-hawking.net/pubs/cikm127_bailey.pdf)
- Spotlight reportedly drops results the current user cannot access, but world-readable files of other accounts still appear (forum claims) — [Apple Support Communities](https://discussions.apple.com/thread/5757550); Search Privacy lets users exclude folders — [Spotlight settings](https://support.apple.com/guide/mac-help/mchl54d95e8a)
- Everything's service does not filter by caller — [voidtools](https://www.voidtools.com/support/everything/everything_service/)

### Inferences
- If a privileged helper exists, filter in the helper or daemon with the caller's identity, only for results about to be shown (tens to hundreds), caching per parent directory or security descriptor. Cost should then scale with displayed results, not index size; counts/sorting over the full set need precomputed per-directory visibility.
- Simplest safe design: the helper streams raw data only to a per-user daemon after filtering to what that user can list, or is restricted to the installing user/administrators.

### Gaps
- No Microsoft primary document found on current Windows Search ACL trimming, and no Apple document on Spotlight's permission filtering. No CVE search done for Windows Search, Spotlight, Tracker or Baloo. No benchmark of per-result access checks (worth measuring directly).
