# Versions

**Proposed, the owner approves by merging.**

## The numbers

| Number | Now | Where it stands | Who sees it |
|---|---|---|---|
| The version of the repository | 0.2.0-dev | `[workspace.package]` in `Cargo.toml` | `kojast --version`, the first line of an engine |
| The protocol | 1 | `PROTOCOL` in `protocol.rs` | the same two, and the message when two sides do not fit |
| The saved file's format | 1 | `FORMAT` in `store.rs` | the message when a file does not fit |

- **One version for the repository.** `kojast`, `kojast-core` and `xtask` take it from the root manifest. `desktop/` is a workspace of its own and repeats it; the test `the_repository_has_one_version` is red when the two differ.
- **0.1.0 is what phase three delivered,** named after the fact: the merge commit `e3a3da4` of 2026-12-31. A program built from it has no `--version`, and its engine does not name its version. The phases before it are history before versions.
- **A phase branch carries the next version with `-dev`.** `kojast --version` prints `kojast 0.2.0-dev (protocol 1)`, so such a build never claims to be a release. `-dev` does not say which commit it was built from: two builds of one phase print the same. Between them, start the engine again from the same build as the client.

## What raises which part of the version

While the first number is 0: the second rises with every phase merged into `main`, the third with every repair merged into `main` between phases, in the pull request of that repair. 1.0.0 is the owner's word, when there is an installer and a protocol he promises to keep.

The last pull request before a phase is merged removes `-dev` and gives the changelog's heading its date, `## 0.2.0, DATE`. The opening of the next phase sets the next `-dev`. Each of them changes both manifests, both `Cargo.lock` files and `CHANGELOG.md`. Each version's section in the changelog names the protocol's number and the format's.

## What raises the protocol's number

It rises by one when one side is from before the change, the other from after it, and either would refuse or misread a line of the other. It rises at most once between two releases.

| Change | Rises? |
|---|---|
| A new field, a new command or a new word for a value in a request | Yes: an engine refuses what it does not know |
| A field taken away, or changed in type or meaning | Yes |
| A new field in what an engine sends | No: a client passes over a field it does not know, in the first line and in an answer. The newer client must also do without it, because an older engine does not send it |
| The same, but the old fields are misread without it, such as a unit or a mark that an answer is cut | Yes |
| The same, but at the top of an answer and named `error` | Yes: a client takes the answer for an error |
| A new word in a field that is there, such as another `state`, `reasons` or `kind` | Yes: `kojast search` refuses the answer |

Tests in `protocol.rs`: `a_first_line_with_or_without_the_version_is_read_by_both_sides`, `a_new_field_in_an_answer_is_passed_over_and_a_new_word_is_not`. The file in which an engine is found carries the same number. `FORMAT` follows the same rule.

## Who shows what

- **Built:** `kojast --version`; the version beside the protocol's number in an engine's first line. The message of a mismatch names the protocol's number of both sides.
- **Not built:** the program's version of both sides in that message, and in the answer to `status`.
- **Not built, the desktop window:** it shows its own version and, once connected, the engine's version and protocol. It already refuses an engine of another protocol and names both numbers.

## Making a release

The owner makes it, after he has merged into `main`; the run makes no tag. Tags `v*` change decision 12 ("no more tags are made") for releases only, **which is his to decide.** For 0.2.0, with `main` at the merge commit:

```
git switch main; git pull --ff-only
git tag -a v0.2.0 -m "Kojast 0.2.0"; git push origin v0.2.0
cargo xtask release-notes 0.2.0 > target/notes.md; gh release create v0.2.0 --verify-tag --title "Kojast 0.2.0" --notes-file target/notes.md
```

For 0.1.0, from any checkout that has `cargo xtask release-notes`:

```
git tag -a v0.1.0 -m "Kojast 0.1.0" e3a3da4; git push origin v0.1.0
cargo xtask release-notes 0.1.0 > target/notes.md; gh release create v0.1.0 --verify-tag --title "Kojast 0.1.0" --notes-file target/notes.md
```
