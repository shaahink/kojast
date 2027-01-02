# Kojast

Instant filename search for Windows, Linux and macOS: Everything, on every OS, with an index you can trust.

*Kojast* is Persian for "where is it?".

## Status

Early stage. There is no release and no program for daily use yet. What exists is a command-line tool and library, `crates/kojast`: it indexes a folder tree, follows live changes on Linux and Windows without admin rights, answers other programs of the same user, and is checked against the system's own listing tools. It is built to be correct first; since the end of 2026 it answers from a compact index. Version one is scoped to a command-line tool and library for Linux and Windows without admin rights; macOS and the other parts of the first design are deferred. The repository also holds the research, the measurements of existing tools and throwaway prototypes. The current tasks are in [TRACKER.md](TRACKER.md).

## What it aims to be

- **Trustworthy:** the index matches the disk, and says what it cannot see: a folder that refused access, a drive that is unplugged, a scan still running.
- **Useful without admin rights**, and faster with them.
- **The same everywhere:** one query syntax, one command line and one protocol on all three systems.
- **Built for people and for programs:** launchers, editors, scripts and AI agents get small, honest, scoped answers over a local protocol.
- **As fast and as light as Everything**, measured on the same file trees.

## Try it

With Rust from [rustup](https://rustup.rs), which fetches the pinned compiler by itself:

```
cargo build --release -p kojast
```

The program is `target/release/kojast`, with `.exe` on Windows. Start an engine on a folder and leave it running; Ctrl+C stops it:

```
kojast watch --root DIR --serve
```

Then, from another terminal:

```
kojast search report                      names that contain "report", in any case
kojast search "tax 2026"                  names that contain both words
kojast search report --limit 20           at most 20 rows; without it 100, and 0 is all
kojast search report --sort size          the largest first
kojast search report --view tidy          without .git, node_modules, build output, caches
kojast search report --json               for programs
kojast status                             how the engine's index stands, and which program it is
```

With more than one engine running, `--root DIR` says which to ask. If none runs, the exit code is 3.

Without an engine, save an index once and search it as it was then:

```
kojast index --root DIR
kojast search report --saved
```

Every answer says whether it is complete, and if not, why. `kojast` with no arguments prints all options.

## The desktop window

A native window that searches as you type, over the same engine, is in `desktop/`: results while typing, a list that draws only the rows in view, the state of the index and its problems, memory and timings on the screen. It is built on its own (`desktop/README.md` has the commands, the keys and what each indicator means):

```
cargo build --release -p kojast
cd desktop
cargo build --release
cd ..
target/release/kojast-desktop /srv/projects    Linux
target\release\kojast-desktop.exe C:\Code      Windows
```

It can do what the engine can, and says where the engine cannot: the list under "What it cannot do yet" holds for it too.

## What it cannot do yet

- Match a part of a path, a regular expression or a wildcard other than `*.ending`: a search looks at names only, for parts of them, their endings and their kind, below the whole root or one folder of it.
- Search below several folders, or several roots at once.
- Start quickly: an engine scans the whole folder at each start, and an index saved by `kojast index` is not kept up to date.
- Keep the entries of a drive that is unplugged: the engine ends when its root goes away.
- See every change: the few that the systems do not report, such as a write through a shared memory map on Linux while the map is open, are listed in `CHANGELOG.md` under "Known".
- Run on macOS beyond `index` and `search --saved`.
- Install: there is no package. The command line, the library and the desktop window are built from source.

## Where to read

| Document | What it covers |
|---|---|
| [docs/architecture.md](docs/architecture.md) | What is built, and what is not |
| [desktop/README.md](desktop/README.md) | The desktop window: how to build and start it, its keys, what each indicator means, what it lacks from the engine |
| [docs/decisions.md](docs/decisions.md) | What is decided, by whom and why |
| [docs/matches.md](docs/matches.md) | What "the index matches the disk" means |
| [docs/verification.md](docs/verification.md) | The checks, and how to run them |
| [docs/engineering.md](docs/engineering.md) | Principles, code rules, glossary |
| [bench/RESULTS.md](bench/RESULTS.md) | Everything measured so far |
| [docs/platform-facts.md](docs/platform-facts.md) | What Linux, Windows and their tools really do, each fact with its test |
| [docs/lessons.md](docs/lessons.md) | What was learned, each lesson with its source |
| [reports/](reports/README.md) | The research, the reviews and the earlier design |
| [tracker/found-not-built.md](tracker/found-not-built.md) | What is found and measured, and not yet built |
| [CHANGELOG.md](CHANGELOG.md) | What changed for a user |
| [docs/versions.md](docs/versions.md) | What the version and the protocol's number mean, and how a release is made; `kojast --version` prints both |
| [SECURITY.md](SECURITY.md) | Who can connect to an engine, and how to report a problem |

## Licence

MIT. See [LICENSE](LICENSE).
