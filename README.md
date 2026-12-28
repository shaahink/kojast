# Kojast

Instant filename search for Windows, Linux and macOS: Everything, on every OS, with an index you can trust.

*Kojast* is Persian for "where is it?".

## Status

Design stage. There is no usable program yet. Version one is scoped to a command-line tool and library for Linux and Windows without admin rights; macOS and the other parts described in the design are deferred. Nothing below is proven until the code and its tests exist. The repository holds the research, the measurements of existing tools, a throwaway prototype of the index layout, and the design.

## What it aims to be

- **Trustworthy:** the index matches the disk, and says what it cannot see: a folder that refused access, a drive that is unplugged, a scan still running.
- **Useful without admin rights**, and faster with them.
- **The same everywhere:** one query syntax, one command line and one protocol on all three systems.
- **Built for people and for programs:** launchers, editors, scripts and AI agents get small, honest, scoped answers over a local protocol.
- **As fast and as light as Everything**, measured on the same file trees.

## Where to read

| Document | What it covers |
|---|---|
| [docs/architecture.md](docs/architecture.md) | System design, decisions, build order |
| [docs/engineering.md](docs/engineering.md) | Principles, code rules, documentation |
| [docs/verification.md](docs/verification.md) | Tests, evals and budgets |
| [docs/knowledge.md](docs/knowledge.md) | Everything measured and learned so far |
| [reports/](reports/) | The research reports behind the design |

## Licence

MIT. See [LICENSE](LICENSE).
