# Changelog

What changed for a user of Kojast. The form is that of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). There is no release yet, so the sections are the phases of the work; the details are in the tracker archives named beside each.

## Unreleased: phase three

### Fixed

- A file name with characters that change direction, are invisible or control a terminal can no longer be shown as another name. The text output quotes and escapes it; JSON has them as `\uXXXX`, with the same value.
- `kojast index` no longer counts a folder or file that was deleted while it ran as a problem, which made the index `partial`. If the root itself goes away meanwhile it is an error, and no index is saved.

## Phase two, 2026-12-29 (`tracker/week-2.md`)

### Added

- `kojast watch --serve`: other programs of the same user can ask the engine, over a pipe on Windows and a socket on Linux.
- `kojast search --root DIR` says which engine to ask. Exit code 3 says that none is running.
- Every answer has `total`, `truncated` and `limit`; `--limit N` changes the limit.
- `--view tidy` hides what tools make (`.git`, `node_modules`, build output, caches) and counts what it hid.
- `--problems N` says how many refused, failed or unwatched paths an answer names.
- `kojast watch` takes a request as a line of JSON.

### Changed

- **`kojast search QUERY` asks the running engine.** The saved index is read only with `--saved` or `--index-file`.
- **An answer has at most 100 rows** unless the request says otherwise.
- **A space in a query means "and".** Double quotes keep a text with its spaces.
- Answers of `watch` say `status`, `state`, `reasons` and `pending`, and are `complete` only if the index is live.
- In JSON, `refused`, `failed` and `unwatched` are now `refused_folders`, `failed_entries` and `unwatched_folders`: a count and the first ten paths.
- An option given twice is an error. `--record-feed` refuses a file inside the root.
- On `C:\Code` (about 640,000 entries): the first scan of `watch` takes 5.8 s, where it took 46; a search without a match 61 ms, where it took 259.

### Fixed

- On Windows, a folder that could be listed again could stay marked as refused, with what is in it missing.
- A first scan that never ended if the last folder it waited for was deleted.

### Known

- An engine that is asked without pause is right again only 6.6 to 7.2 s after a burst of 20,000 files.
- Asking the engine for all rows over its own input takes 326 MB at the peak, about twice what it holds at rest.

## Phase one, 2026-12-28 to 29 (`tracker/week-1.md`)

### Added

- `kojast index --root DIR` walks a folder and saves an index. Folders that refuse and entries that cannot be read are counted and named.
- `kojast search QUERY` searches the saved index by part of the name, in any case, with `--json` and `--sort size`.
- `kojast watch --root DIR` keeps an index in memory true while the disk changes, on Linux and Windows without admin rights, and answers lines on its input.
