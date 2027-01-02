# Versions

**Proposed, the owner approves by merging.**

## The numbers

| Number | Now | Where it stands | Who sees it |
|---|---|---|---|
| The version of the repository | 0.2.0-dev | `[workspace.package]` in `Cargo.toml` | `kojast --version`; an engine's first line, its file and its answer to `status`; the message when two sides do not fit |
| The protocol | 2 | `PROTOCOL` in `protocol.rs`, which the library gives out as `kojast::PROTOCOL`; no check of the product reads another program's source for it | the same |
| The saved file's format | 1 | `FORMAT` in `store.rs` | the message when a file does not fit |

- **One version for the repository.** `kojast`, `kojast-core` and `xtask` take it from the root manifest. `desktop/` is a workspace of its own and repeats it; the test `the_repository_has_one_version` is red when the two differ.
- **0.1.0 is what phase three delivered,** named after the fact: the merge commit `e3a3da4` of 2026-12-31. A program built from it has no `--version`, and its engine does not name its version. The phases before it are history before versions.
- **A phase branch carries the next version with `-dev`.** `kojast --version` prints `kojast 0.2.0-dev (protocol 2)`. A build for a check, in shadow mode or with a deliberate fault, names it in brackets after that.
- **A release is named by its tag, not by what a build prints.** The version does not say which commit a program was built from, so builds of different code print the same: all builds of a phase branch while it has `-dev`; those between the commit that takes `-dev` away and the tag, which print `0.2.0` already; those after the tag, of `main` or of the next phase's branch, until the next `-dev` or repair lands, which print `0.2.0` still; and those of a repair's branch, which never has `-dev`. Between such builds, start the engine again from the same build as the client.

## What raises which part of the version

While the first number is 0: the second rises with every phase merged into `main`, the third with every repair merged into `main` between phases, in the pull request of that repair. 1.0.0 is the owner's word, when there is an installer and a protocol he promises to keep.

The last pull request before a phase is merged removes `-dev` and turns the changelog's heading `## Unreleased: phase four`, which `tools/fold.ps1` looks for until then, into `## 0.2.0, DATE`. The opening of the next phase sets the next version with `-dev`. A repair sets its own version, without `-dev` and with the date in its heading. Each of these three changes `Cargo.toml` and `desktop/Cargo.toml`, both `Cargo.lock` files, `CHANGELOG.md` and this page. Each version's section in the changelog names the protocol's number and the format's.

## What raises the protocol's number

It rises by one when one side is from before the change, the other from after it, and either would refuse or misread a line of the other. It rises at most once between two releases.

**It is raised on the phase branch only, and so is `FORMAT`.** A repair between phases raises neither: else a repair and the phase could both take the number 2 for different changes, and Git would merge the two without a word. A repair that needs it waits for the phase.

| Change | Rises? |
|---|---|
| A new field, a new command or a new word for a value in a request | Yes. In JSON an engine refuses a field or a word it does not know, and it refuses an unknown command. In the short forms it misreads in silence: `status ANYTHING` is answered as `status`, and all after `search ` is text to look for |
| A field taken away, or changed in type or meaning | Yes |
| A new field in what an engine sends | No: a client passes over a field it does not know, in the first line and in an answer. The newer client must also do without it, because an older engine does not send it |
| The same, but the old fields are misread without it, such as a unit or a mark that an answer is cut | Yes |
| The same, but at the top of an answer and named `error` | Yes: a client takes the answer for an error |
| A new word in a field that is there, such as another `state`, `reasons` or `kind` | Yes: `kojast search` refuses the answer |
| Other words in an error | No: they are for people, and a program reads `code` (below). The library's client gives the `code` out as a type (`Code`, since W39). The desktop window reads the `code` too, and shows the words as they come |
| A new `code`, or a `code` for an error that had none | No: see below |
| A `code` taken away, renamed or given another meaning | Yes |

**What a client may rely on for `code`.** An answer is an error if it has the field `error`, whatever else it has. `code` may stand beside it: `too_large` means that the same request gets the same error, `busy` that it may be answered when it is asked again, `unsupported` (since protocol 2) that the text holds something that is not built and that the same text gets the same error from this engine (`docs/architecture.md`, section 7), `not_in_index` (since protocol 2) that the index does not have the folder that the text names, with `state` and `status` beside it as in an answer: it may be answered when it is asked again while the `status` is `partial`. These words keep their meaning as long as the number stays. No `code` says only that there is none for this error, or that the engine is older than the field: 0.1.0 and the first builds of 0.2.0-dev send none. A client takes a `code` that it does not know as if there were none.

## Protocol 2: what changed, and who must follow

The number rose from 1 to 2 on 2027-01-01 (DK-E2a), once for all the search forms of the design note `reports/Design note, what a question can say.md`: **the text of a search changed its meaning.** Under protocol 1 every term was looked for as its letters. Under 2 a sign outside quotes (one of `!`, `*`, `?`, `<`, `>` and the upright bar), a word with a colon, a full path and a part of a path are refused by name, with the `code` `unsupported`, until the form is built; in quotes they are letters still, but for a full path (`docs/matches.md`, "What a search matches"). The full path is built since 2027-01-02: it names a folder, and the number stays 2. So are endings and kinds, which add `endings`, `name_ends`, `kind` and `nothing_fits` to `read` (`docs/matches.md`). An answer has a new field, `read`: how the text was read. The lines of a request are as they were.

| Who | Must |
|---|---|
| An engine and a client of different numbers | Nothing can be done wrong: neither asks the other, and each names both versions and both numbers. Start the engine again from the same build as the client |
| `kojast search`, `kojast status` | Nothing: they are built with the engine |
| A program that uses the library (`Client`) | Be built again with the library, which carries the number. It then reads `Reply::read` if it wants it, and `Code::Unsupported` as an error's code |
| The desktop window | Be built with this library, from which it takes the number. It asks through the typed client since DK27. It passes over `read` and shows an error by its words until it shows how a text was read (DK25) |
| A program that writes the lines itself | Name 2 where it checks the number, and expect an error where it sent a sign, a colon or a path outside quotes |

**The later forms raise nothing as long as no release lies between them:** a form that is built turns its error into an answer and adds its part to `read`, and a new field or a new word of `sort` in a request is added under the same number 2, which no release has carried yet. After a release each of those raises the number again, by the table above. No client learns from a number what an engine can do: it reads the answer.

Tests in `protocol.rs`: `a_first_line_with_or_without_the_version_is_read_by_both_sides`, `a_status_that_names_the_version_is_read_by_an_older_client`, `a_new_field_in_an_answer_is_passed_over_and_a_new_word_is_not`; in `tests/serve.rs`: `the_first_line_says_protocol_2`, `a_sign_that_is_not_built_is_refused_and_named`, `an_answer_says_how_it_was_read`. The file in which an engine is found carries the same number, and a client reads it before the first line. `FORMAT` follows the same rule.

## Who shows what

- **An engine** names its version and the protocol's number in its file, in its first line and in the answer to `status`. It names no features there. `kojast --version` does, for every build for a check; on the error stream of `kojast watch` only a build with a deliberate fault says what it is.
- **A client that finds another protocol** asks nothing and names the version and the protocol's number of both sides. An engine that does not name its version, 0.1.0 or a first build of 0.2.0-dev, is named as such.
- **With the same protocol nothing is said,** also if the versions differ: the two understand each other. The answer to `status` tells it, and `kojast status` prints it: the engine's version and the protocol's number, as the engine says them.
- **The desktop window** shows its own version and, once connected, the engine's version and protocol, in its panel about the index. It takes the protocol's number from the library, refuses an engine of another number, and names both numbers and both versions.

## Making a release

The owner makes it, after he has merged into `main`; the run makes no tag. Tags `v*` change decision 12 ("no more tags are made") for releases only, **which is his to decide.** Run each line by itself, at the top of a checkout, and **stop at the first that fails.** The lines are for PowerShell 7 on Windows; elsewhere the one with `New-Item` is `mkdir -p target`. For 0.2.0, with `main` at the merge commit:

```
git switch main
git pull --ff-only
git tag -a v0.2.0 -m "Kojast 0.2.0"
git push origin v0.2.0
New-Item -ItemType Directory -Force target
cargo xtask release-notes 0.2.0 > target/notes.md
gh release create v0.2.0 --verify-tag --title "Kojast 0.2.0" --notes-file target/notes.md
```

For 0.1.0, in a checkout that has `cargo xtask release-notes`, the same without the first two lines, with 0.1.0 for 0.2.0, and with the commit named in the third:

```
git tag -a v0.1.0 -m "Kojast 0.1.0" e3a3da4
```
