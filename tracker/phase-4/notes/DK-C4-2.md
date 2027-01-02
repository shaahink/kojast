```
task:     DK-C4-2
status:   doing
gated:    pending   red: 3d4b17c (branch `task/dk-c4-red`, pull request 247), hosted run 53262828460, in the six tests of `forms/endings.rs` among those of the other forms
gate:     pending
lines:    pending
closes:   none
differs:  pending
```

**What is built (DK-E3).** The parser in `question.rs` (`take_form`), the tables in `kinds.rs`, the naive way in `index/map.rs` (`ends_so`), the fast way in `blocks/block.rs` (`keep_kind`, `keep_endings`).

## Changelog

- L-DK-C4-2-1, Added: `ext:rs`, `ext:mp3;flac`, `*.rs`, `file:`, `folder:` and the kinds `audio:`, `zip:`, `doc:`, `exe:`, `image:`, `video:` in a search.

## Decisions

| K-DK-C4-2-1 | 2027-01-02, by the coordinator; rule: honest | `ext:rs` finds files alone, `*.rs` files and folders | So the design note has it; a folder can be named so | One meaning for both | `docs/matches.md` |
| K-DK-C4-2-2 | 2027-01-02, by the coordinator; rule: honest | A kind (`audio:` and kin) lists its endings in `read.endings` | The reader sees what the word stood for | A name of the kind in `read` | `kinds.rs` |
| K-DK-C4-2-3 | 2027-01-02, by the coordinator; rule: honest | What the design gives no meaning to is refused by name, with what to write: `folder:src`, `ext:mp*`, `ext:` | A guess would be an answer to another question | To take `folder:src` for `folder: src` | `What::Instead` |
| K-DK-C4-2-4 | 2027-01-02, by the coordinator; rule: simpler | Tests that held a text as refused which is built now got one that still is: `tests/serve.rs` (`size:1kb`), `tests/acceptance.rs`, `tests/watch.rs`, `tests/client.rs` | They test refusals and not this form |  | the tests |
| K-DK-C4-2-5 | 2027-01-02, by the coordinator; rule: simpler | The tables of endings are in `docs/matches.md` and in `kinds.rs`, and a test holds one to the other | A reader needs them, and two lists drift |  | `the_document_lists_each_table` |
| K-DK-C4-2-6 | 2027-01-02, by the run; rule: simpler | `read.name_ends` is `.rs` for `*.rs`, a part of its own | `endings` stays what it is for `ext:`, files alone, and a client that does not know the new part cannot take it for that | `endings` with a mark that folders count | `HowRead` |
| K-DK-C4-2-7 | 2027-01-02, by the run; rule: honest | A second term of endings is refused, also the same again: `ext:mp3 ext:flac`, `audio: *.mp3`; so is a second `file:` or `folder:` | All terms have to hold, so it would find nothing or say nothing new; as with a second folder | To join them (then a space means "or"); an empty answer | `is_first_of_endings` |
| K-DK-C4-2-8 | 2027-01-02, by the run; rule: honest | `folder: ext:rs` is allowed and finds nothing | Each part has its meaning, and the empty answer is true | To refuse it | `Wanted::kinds` |
| K-DK-C4-2-9 | 2027-01-02, by the run; rule: honest | An empty ending in a list (`ext:mp3;`) is refused like `ext:` | It can be a list not typed to its end | To pass over it | `take_form` |
| K-DK-C4-2-10 | 2027-01-02, by the run; rule: simpler | No new method of the client's builder; `HowRead` has `endings`, `name_ends` and `kind`, and no public field | The form is in the text, as the folder is (DK-C4-1) | A builder method that writes text | `question.rs` |

## Findings

## Bugs for GitHub

none
