# Lertaro: source reading (v5.15.2, commit 0538029, 23 Dec 2026)

Method: static reading of a shallow clone (one commit). Nothing was built, run or fetched. Paths are relative to the repo root. "Inference" and "estimate" mark anything the code does not state. The repo holds no changelog, issue text or download data (release notes are generated from commit subjects, `.github/workflows/release.yml`), so the reasons for adoption are inferred from what was built and from issue numbers cited in code comments.

## Bottom line

- **It is a launcher and Explorer/file-dialog companion on top of a file index, not an Everything clone.** The app project has about 67k lines of C#, plugins 41k, core 55k (which also includes hooks, IPC and LocalSend), and tests 109k.
- **The engine is good despite being C#, because the index is not managed objects.** It is an immutable, columnar, memory-mapped file. Computed cost: **66 B per row + about 20 B per unique name + the UTF-8 name bytes, or roughly 90-100 B per entry**.
- **Its weak points are write amplification, build-time memory and lock scope.** A Rust core can beat all three.

## 1. Product as implemented

| Area | What exists | Evidence |
|---|---|---|
| Matching | Port of fzf scoring. Fuzzy by default; `'exact`, `'word'`, `^`, `$`, `!`, `\|`; AND binds tighter than OR; `d:` drive prefix; path mode on `\` or `/`. Terms missing from a name fall back to ancestor folders | `Core/SearchIndex/Fzf/`, `Site/user-guide/search-syntax.md`, `Core/IndexV2/Search/NameSearch.cs:106-119` |
| Tokens | Suffix tokens: `:@doc`, `:.pdf`, `:S-` / `:M-` sorts, `:F`, `:?wild*`, `::path` | `Plugins/CoreExtensions/Providers/QueryTokens/` |
| Aliases | Pinyin (full and initials, matched at query time), Spanish accents | `Plugins/PinyinAlias`, `Plugins/SpanishAlias` |
| Windows | Quick (double-tap Ctrl), Full (table, sidebar filters), Inline (docks into Open/Save dialogs and file managers), Quick Panel | `Site/user-guide/getting-started.md`, `App/Views/` |
| Preview | Media, PE, folder, Windows shell preview handlers, QuickLook bridge | `Plugins/CoreExtensions/Preview/` |
| Content search | Opt-in folders; SQLite FTS5 trigram; txt/md/pdf/docx/xlsx/pptx | `Plugins/ContentSearch/Storage/DatabaseSchemaHelper.cs:48-50` |
| Disk usage | Treemap served from the index using precomputed recursive sizes | `Core/IndexV2/Space/`, `Core/IndexV2/Persistence/SnapshotFormat.cs:26` |
| Integrations | Explorer, common dialogs, Total Commander, Directory Opus, XYplorer, Files, OneCommander, WPS and others; Flow Launcher plugin bridge; `lff` CLI; `lertaro://`; Everything IPC emulation (off by default) | `Plugins/`, `Core/Services/Everything/EverythingIpcServer.cs:5`, `Core/Settings/UserSettings.cs:120` |
| Look | 5 core themes, 40 curated (20 light/dark pairs), 3 anime; 7 languages in app and installer | `Plugins/*/Resources/Themes`, `Installer/Languages` |

**Not found:** a duplicate-file finder (`DuplicateContentResolver.cs` only de-duplicates the content index), regex queries, or `size:` / `dm:` range syntax. Size and date exist as sidebar filters (`Plugins/CoreExtensions/Providers/Filters/`). Everything is stronger in all of these.

**Lacking in Everything** (compared with `everything_product_profile.md`, not retested): fzf-style ranked fuzzy matching, pinyin, dialog/file-manager docking with Quick Jump, launcher functions, treemap, an open C# plugin SDK, and being open source.

**What users asked for, from issue numbers in comments:** a custom default file manager (#180, `App/Services/FileExecutor.cs:191`), keeping typed text (#197), a clock in the empty box (#101), slow NAS walks (#305), pinyin false positives (#89, #143, #440), accidental hotkey triggers during Ctrl+V or remote input (#555, #567), hybrid-GPU wakeups (#82), and portable permission failures (#316, #327, #342). Most cited issues concern **UX and integration, not search speed**.

### Why it probably spread (inference, strongest first)

1. **It searches where the user already is.** The inline card in Open/Save dialogs and file managers is a visible daily benefit.
2. **It replaces two tools.** Everything plus Listary or Flow Launcher becomes one free MIT app, and the Flow bridge imports an existing plugin ecosystem.
3. **It serves an underserved audience well.** Pinyin works with no setup; there are three Chinese locales, a WPS plugin, a Baidu default and download mirrors.
4. **It works on first launch.** One UAC prompt installs the service; there is a hotkey, an attractive UI, and Scoop, winget and ARM64 builds.
5. **It ships quickly.** Version 5.15.2 within five months; CI throttles releases to one per 36 hours (`release.yml`).

## 2. Architecture

- .NET 10, WPF plus WinForms (`App/App.csproj`). Framework-dependent; no AOT, trimming or ReadyToRun setting was found in the project files or publish lines (`make.bat:162,172`). The runtime download is the installer's job (`Installer/installer.iss:25-32,270-298`). Packages are about 8 MB (`Core/Services/Update/UpdatePackage.cs:90-96`).
- **Three processes.** `Lertaro.App` (user level, `App/app.manifest:8`) also indexes network drives. `Lertaro.Service --service` (LocalSystem) indexes local drives. `Lertaro.Service --hook` runs the keyboard and mouse hooks, unelevated by default (`UserSettings.cs:67`).
- **IPC:** custom binary frames over named pipe `LertaroPipe` (`Core/Services/UsnServicePipeServer.cs:61-69`). The CLI talks to a second, per-user pipe **hosted by the App**, not the service (`Cli/Search/AppSearchPipeClient.cs:27`).
- **Installer:** Inno Setup. **Updater:** see section 6.

## 3. Engine

- **NTFS:** parses the raw `$MFT` from the volume handle in 8 MB sequential reads. `FSCTL_ENUM_USN_DATA` is not used, so every hard link gets its own row (`Core/Indexer/Mft/MftIndexScanner.cs:7-14,86-110`). Parsing is single-threaded per drive; drives run in parallel (`Core/Indexer/Usn/Journal/IndexBuilder.cs:32`).
- **Size and dates come from the same pass.** Dates are from `$STANDARD_INFORMATION`; size is from the unnamed `$DATA`, which overrides the often stale `$FILE_NAME` size (`Core/Indexer/Mft/MftParser.cs:148-152,204-232`).
- **Likely bug:** when `$DATA` sits only in an extension record (heavily fragmented files), that record has no names and is skipped before its size is used (`MftIndexScanner.cs:145-146`), leaving the stale size. Metadata is patched across extension records; size is not. Fixup also overwrites sector tails without checking the update sequence number (`MftParser.cs:9-22`), so torn records go undetected.
- **USN:** the saved journal ID and position are replayed at start. A mismatched ID, an expired position, or more than 250,000 records forces a rebuild (`JournalReaderHelper.cs:36-48`, `UsnCatchUpPolicy.cs:7`). It compares against `FirstUsn`, because `LowestValidUsn` is 0 on a live journal and hid wraps.
- **Wrap during a rebuild:** a rebuild can take 90+ seconds while a 32 MB journal wraps, which once caused an endless rebuild loop. It now resumes at the journal tail and **accepts a silent gap** until the next rebuild (`Core/DriveMonitoring/UsnJournalStart.cs`, `DriveMonitorFactory.cs:74-85`).
- **Live updates:** the monitor polls, sleeping 0.2-1 s when idle (`UsnMonitor.cs:220-230`). USN records carry no size or dates, so each changed file is opened and re-read outside the lock (`UsnIndexerExtensions.cs:116-127,165-169`).
- **Other volumes:** ReFS uses a parallel walk by file ID plus USN. FAT32/exFAT uses a directory walk plus change notifications. Network and WSL paths use resumable, scheduled scans in the App. It creates a USN journal if none is active (`JournalReader.cs:57-71`).

## 4. Index layout and memory

One `.idx` file per volume; its sections are the runtime layout, so loading is a memory map plus a validation pass over name offsets (`Core/IndexV2/Persistence/Snapshot.cs:37-104`). Section sizes are in `Core/IndexV2/Persistence/SnapshotFormat.cs:160-182`.

| Per row | Bytes |
|---|---|
| Name ID 4, flags 2, parent row 4 | 10 |
| File ID (128-bit) | 16 |
| Size 8, recursive size 8 | 16 |
| Created, modified, accessed (32-bit Unix seconds) | 12 |
| Child list: start 4, entry 4 | 8 |
| Name-to-rows entry | 4 |
| **Total** | **66** |

Each **unique** name adds an 8 B character mask, 4 B name offset, 4 B row start, 4 B alias start and 1 bit for ASCII: about **20 B plus UTF-8 bytes**.

- **Estimate:** with 66% unique names averaging 22 bytes, 66 + 0.66 x (20 + 22) = **about 94 B per entry, or 94 MB per million** in the file. Aliases add to this for Chinese names. The unique ratio and name length are my assumptions.
- **Resident memory is lower and misleading.** Mapped pages load on demand, and after 3 s idle the service forces GC and empties its working set (`Core/SearchEngine.cs:30,77-93`, `Core/Win32Api.cs:267-279`). Task Manager will look very good just before a slower, page-faulting query.
- **Changes** go into a managed overlay (dictionaries and one object per added file) above the immutable base (`Core/IndexV2/Delta/DeltaOverlay.cs:13-42`).
- **Build peak is far higher (estimate: 250-300 B per entry).** It holds a list of about 64 B records, pooled .NET strings, a metadata dictionary covering every base record, then all output columns at once (`MftIndexScanner.cs:71-81`, `SnapshotWriter.cs:32-63`).
- **Compaction rewrites everything.** Once 4,096 changes are pending and the service is idle, it rebuilds all records and strings and rewrites the whole snapshot under the write lock (`UsnIndexerDurabilityExtensions.cs:14`, `LiveIndex.cs:13-19`, `Compaction.cs:31-65`). At 2 million files that is roughly 190 MB written for 4,096 changes.

## 5. Query engine

1. Work runs over **unique names**, then fans out to rows.
2. A 64-bit character-presence mask rejects most names, four per step with AVX2 (`Core/IndexV2/Search/SearchMatcher.cs:186-204`).
3. Survivors get an fzf match on raw bytes when ASCII, otherwise decoded and normalised (`:242-264`). Substring search uses .NET's vectorised `IndexOf`.
4. Chunks of 8,192 names run through `Parallel.For` (`:26,175-230`); the service runs at BelowNormal priority (`Service/UsnService.cs:54-55`).
5. A bounded top-N keeps 40x the limit by raw score, then re-ranks precisely (`NameSearch.cs:45-50,144-200`). This can still drop a better hit (their open item #535).

- **Cancellation:** checked per chunk, plus a watchdog that notices a disconnected client mid-scan (`Core/Services/Search/SearchStreamPump.cs:37-44`).
- **Caching:** result pages per query, invalidated by any index revision (`QueryPageCache.cs`).
- **Sorting:** relevance only in the engine. Size and date sorts are applied to collected results in the App; there are no presorted columns.
- **UI:** streamed rows, recycling virtualisation (`App/Views/Controls/Results/ResultsControl.xaml:33-50`). The largest measured win was in the UI: filtering before sorting took 20 updates of 100,000 rows from 3,311 to 353 ms (`dev-docs/search-performance.md`).
- **Their engine figures:** `report` over 60,000 synthetic files took about 10 ms bounded and 95-102 ms unbounded. There is no million-file figure.
- **Known flaw:** the read lock covers the whole search, including writes to the client, so a slow client blocks index updates (`IndexV2Searcher.cs:37-45`, #534).

## 6. Privilege and security

- The service runs as LocalSystem. The pipe allows any local user and denies network logons; only SYSTEM and administrators can create instances (`Core/Services/Pipe/PipeSecurityFactory.cs:26-65`).
- Results hide **other users' profile folders**, but names elsewhere with restrictive permissions are still listed. The authors document this (`Core/Services/Search/CallerVisibility.cs:11-16`).
- Rebuild, settings, log and update commands require this installation's `Lertaro.App.exe` under an administrator account (`UsnServicePipeRequestProcessor.cs:38-43`). That check is by process path.
- Plugins are loaded **inside the SYSTEM service** (`Core/Services/Plugin/Loading/ServicePluginLoader.cs`), which is why the application folder is locked down.
- **`.sig` files:** ECDSA P-256 over SHA-256 of the portable ZIP, made in `make.bat:212-255` from a CI secret. The public key is embedded in `UpdatePackage.cs:27-31`. Both the App and the service verify, and the service extracts from the verified in-memory bytes (`UpdateApplyRequestHandler.cs:66-88`).
- **Installers have no `.sig`, and no Authenticode signing step was found**, so SmartScreen warnings are likely. `verify-release.ps1 -PackagePath <zip>` checks a ZIP manually.

## 7. Safety skim

**No telemetry, analytics or crash upload found. Nothing looked malicious.** This was a skim, not an audit. A portable run is still not self-contained:

| Behaviour | Evidence |
|---|---|
| **Locks its own folder's permissions, and deletes links and files with extra hard links found inside it** (user-data zones exempt). Extract to a new, dedicated folder | `Core/Services/Installation/InstallDirectoryLock.cs:180-191`, `Service/ServiceInstaller.cs:36-50` |
| Installs and starts auto-start service `LertaroService` as LocalSystem on first launch, via UAC | `AppStartupServiceBootstrapper.cs:108-119`, `ServiceInstaller.cs:64-84` |
| Adds itself to HKCU `Run`; **on by default** | `App/App.xaml.cs:122`, `App/Services/StartupManager.cs:25-36`, `UserSettings.cs:58` |
| Registers `lertaro://` in HKCU | `App/Services/UrlProtocol/UrlProtocolManager.cs:24-29` |
| Checks the GitHub releases API about 3 s after start; **on by default**. Silent install is off by default | `UpdateCheckService.cs:33-41`, `UserSettings.cs:68-69` |
| Global keyboard and mouse hooks. No logging of typed characters was seen in the hook code | `Core/Hook/InlineSearch/KeyboardHookService.cs:105`, `MouseHookService.cs:77` |
| Temp writes: `%TEMP%\Lertaro`, `%TEMP%\LertaroUpdate-*` | `PermissionRepairReport.cs:29`, `UpdatePackage.cs:25,38` |
| May create a USN journal on a volume without one | `JournalReader.cs:57-71` |

**Network use on request only:** web-search suggestions and Microsoft Edge translation send the typed text. The Flow bridge can download plugins, Python and Node (`Plugins/FlowLauncherBridge/Engine/JsonRpc/`). LocalSend listens on port 53317 only if enabled; it is off by default (`UserSettingsModels.cs:55-57`).

**Cleanup:** run `portable-cleanup.bat` before deleting the folder.

## 8. Running it for a benchmark

**There is no standalone CLI indexer.** `lff` needs the App, and local-drive results need the service. Without administrator approval once, local drives are not indexed; afterwards normal users can query.

1. Install the .NET 10 Desktop Runtime. Extract the ZIP to a new empty folder. Launch `Lertaro.App.exe` and approve UAC. By default **all** local drives are indexed (`MachineSettings.cs:119-129`), so limit it to C: in Settings, Indexing.
2. **Data location:** `<folder>\Data\Machine` (`indexes\*.idx`, `logs\service.log`, `machine-settings.json`) and `<folder>\Data\Users\<hash>`. If `Data` is absent but `%ProgramData%\Lertaro` exists, that is used instead (`DataDirectoryResolver.cs:71-83`).
3. **Index time and count:** `service.log` contains `All indices built! Files: N, Folders: N. Time: S s` (`UsnIndexerBuildExtensions.cs:98`), covering scan and snapshot write across all drives. The log is truncated at each service start. Force a rebuild from Settings.
4. **Queries:** `lff --search "report" --limit 50 --json`. Exit code 0 means results, 1 none or failed, 3 App unreachable (`NonInteractiveSearchCommand.cs`).
5. **Engine-only time:** set `"ServiceLogLevel": "debug"` in `machine-settings.json` as administrator, restart the service, and read `[Perf] [search] ... total=` lines (`Core/SearchPerf.cs:10-12`, `IndexV2Searcher.cs:69`). Resolution is whole milliseconds. Cached repeats return before this line, so vary the queries.

**Caveats**

- `lff` time is not engine time. It includes process start and two pipe hops, and it **streams every match before applying `--limit`** (`NonInteractiveSearchResults.cs:13-26`). Broad queries will look very slow.
- The working set is emptied after 3 s idle. Record private bytes, the `.idx` size, and working set during a query burst; test queries both immediately and after a pause.
- `Lertaro.Service.exe` with no arguments runs the indexer in a console when elevated (`Service/Program.cs:160-174`). Release builds still lock the folder, and `lff` still needs the App, which would try to install the service.

## 9. Lessons

### Copy this

- **Go where the user is.** Dialog and file-manager integration is the differentiator. Plan equivalents per OS early, since these are the least portable part.
- **Fuzzy, ranked, forgiving input by default**, with an exact-match switch and operators. Add regex and size/date ranges, which Lertaro lacks.
- **Treat non-English matching as core**: pinyin initials, accent folding, width folding.
- **Reuse the index for visible extras**: folder sizes and a treemap cost 8 B per row and no new scan.
- **Bridge existing ecosystems**: Everything IPC emulation and Flow plugins lower switching costs.
- **Columnar mapped snapshot, unique-name table, 64-bit mask prefilter, top-N before materialising rows.** All transfer directly to Rust.
- **Read the raw MFT** for hard links, sizes and dates in one pass, and check journal positions against `FirstUsn`.
- **Filter results by caller identity** in any privileged service, and sign updates with verification on the privileged side.

### Avoid this

- **Full rewrites on compaction.** Use an append-only log plus segment merges, and never hold the search lock during disk writes.
- **Client I/O under the index lock.** Take a cheap snapshot reference (for example an atomically swapped `Arc`) and release it.
- **Managed-style build peaks.** Parse MFT chunks in parallel straight into column and byte arenas; no per-file string or record object.
- **Wide rows.** On NTFS a 64-bit file ID suffices; the 128-bit column costs 8 B per row for nothing. Child starts are needed only for directories, and cold columns can be compressed or optional. **40-55 B per entry including names looks reachable (estimate).**
- **Emptying the working set to look small.** Report honest private and mapped figures instead.
- **Accepting a silent USN gap.** Buffer the journal while scanning, then replay.
- **Tying the CLI to the GUI.** Ship a headless engine with `index`, `query --limit` pushed down, and `stats --json`. That also makes public benchmarks easy, which Lertaro does not offer.
- **Portable mode that installs a service, autostart entry and folder locks.** Offer a true one-session elevated mode and ask before enabling autostart. Permission repair is a recurring theme in their issue references.
- **A separate runtime install and unsigned installers.** A single signed static binary is an immediate advantage.
- **Third-party plugins in the SYSTEM process.** Keep the privileged part tiny and run extensions as the user.
