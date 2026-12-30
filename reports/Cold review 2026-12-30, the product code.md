# Cold review of phase three: the product code, 2026-12-30

*Added by the run: the review is printed as its reader wrote it, by a reader who had seen nothing of the phase. It read `task/w35` one push before the last: its finding 1 was repaired by then (decision K96). What became of each finding is in `tracker/phase-3/findings.md`, X34 to X38.*


**May `phase-3` be merged into `main`?** Yes. I found no new way to a wrong answer that says `complete` and `live`. The compact index and the pool are compiled in, but nothing in the engine calls them. There are three conditions:

- **Known wrong answer.** The owner accepts X29 (a change made through a short name set by hand on Windows is missed) knowingly. It breaks the central promise and is still open.
- **`task/w35` stays out** until its repair is in and the full Linux gate is green on the final commit. Its own evidence says the last full Linux gate ran on older code.
- **Finding 3 is settled** before the engine is switched to the blocks. It does not hold up this merge.

I read code only and ran nothing. `task/w43` was merged into `phase-3` while I was reading. Line numbers for `live.rs`, `engine.rs` and `feed/` are those of `origin/task/w35`; all others are `origin/phase-3`.

## Findings

**1. On Linux, a root that is refused once stays empty until the engine is restarted.**
- *Where:* `live.rs`, `listed`, the `Refused` branch; `live.rs`, `ask_for_root`; `feed/linux.rs:125`.
- *Sequence:* `chmod 000 ROOT`, then `chmod 755 ROOT`. The refusal removes every entry and ends the watch on the root. No event can arrive after that, and the Linux `check_root` never reports a change of access. The new one-second retry covers only a root that was "given up", not one that was refused.
- *Result:* no matches, `partial`, `degraded`, for ever, on a healthy disk. The answer is honest but useless.
- *Known in part:* the W35 evidence and a comment in `tests/watch.rs` mention it; `findings.md` does not. Decision K96 gives a reason for the retry that applies equally here.
- *Tests:* the end-to-end test of recovery is built for Windows only. The unit test `a_root_that_can_be_listed_again_is_no_longer_unwatched` passes by sending an event that Linux never delivers in this state.
- *How sure:* certain.
- *Repair:* let `root_is_given_up` and `ask_for_root` also cover a refused root, and build the Windows test on Linux too.

**2. One failed look at the root ends the engine.**
- *Where:* `engine.rs:205`, `check_root`, called before every question; `feed/linux.rs:125`; `feed/windows.rs:106`.
- *Sequence:* a client asks while `metadata(root)` on Linux, or the path of the root's handle on Windows, returns any error. Examples are a passing input/output error, or a folder above the root that briefly may not be entered.
- *Result:* the engine stops with an error, and clients then get "no engine is running". W35 decided that a passing error removes nothing (K95), but this path was left out.
- *How sure:* certain that any error ends it; how often it happens is unknown.
- *Repair:* end only when the root is gone or is another folder. For any other error, name the root as unwatched and try again after a second.

**3. The interface of the blocks is not enough for the live rules as W35 leaves them.** All certain, by comparing signatures.

| Use of the map | Counterpart in the blocks |
|---|---|
| `live.rs:420`, is anything known below this folder? It decides between `unwatched` and `failed` | None. `Blocks::below` is private |
| `live.rs:477`, `reconcile`, names whose details failed and are kept | Partial. `set_children` takes entries only, so a failed name must be added to `keep`. Its comment says `keep` is for names touched by events. A caller who believes that loses the entry and all below it |
| `live.rs:477`, names in `failed` that have no entry | None. `set_children` cannot report that they vanished; the caller must still compare them with the listing |
| `live.rs:381`, removing below a refused folder | `clear_below`, which does not say what went. `refused` must be cleaned separately, by path |
| `live.rs:523`, `insert`, which cannot fail | `put` can return `Misfit`. `live.rs` has no way to pass an error on |
| `engine.rs:276`, `search_trusting`, which cannot fail | `Wanted::new` can say `TooManyWords`; `search` can say `Asked` or `ShareLost`. `Refusal` in `protocol.rs` has no case for the first two, which K69 and K70 promise as error lines |

These do have a counterpart: `get`, `remove`, `len`, and a folder given up with its entries kept, which needs no change to the entries.

- *Repair:* add `has_below(folder)`. Rename `keep` or reword its comment, and add a test with a failed folder that has children. Return `Misfit` through `Live::apply` and `Live::listed`. Add the two refusals.

**4. A touch can still cause a very large reading (C3 is only partly closed).**
- *Where:* `live.rs:287`, `ask_for_what_was_refused_below`.
- *Sequence:* Linux with fewer watches than folders, then `touch ROOT`. Every unwatched folder below is read again with everything below it, and each new watch fails again. A program that sets the times of a high folder repeatedly keeps the engine reading. The recorded gain (about 1.4 s down to 10 ms) was measured with enough watches.
- *Also:* each listing of a folder "by itself" walks every entry below it on the owner thread (`live.rs`, `directly_in`). For the root that is the whole index, and questions wait meanwhile. The W35 evidence notes this; the blocks should reduce it.
- *How sure:* certain about the reading; the cost on a large tree was not measured.
- *Repair:* on a touch, ask again only for folders that were refused or given up. Leave those that lack a watch because the limit is reached to the planned timer.

**5. If the thread that reads the feed panics, the engine says `live` for ever.**
- *Where:* `watch.rs`, `read_feed` and the thread that runs it.
- *What:* W35 catches a panic in a lister and ends the engine. The feed thread has no such guard. The listers keep their own ends of the queue, so the owner never notices that the feed is gone. `unapplied` stays 0 and answers stay `complete`.
- *How sure:* certain about the consequence. I found no input that causes such a panic, so this is a missing safeguard and not a known fault.
- *Repair:* catch the panic and send it as `Message::Feed(Err(..))`, with a test like the one for listers.

**6. The permission for dead code covers whole modules and will hide leftovers.**
- *Where:* the top of `blocks.rs` and of `pool.rs`, `expect(dead_code)`.
- *What:* the expectation is met as long as one item in the module is unused. Once the engine uses most of it, functions that nobody calls will go unreported.
- *How sure:* certain.
- *Repair:* make removing both lines part of W26a, and mark single items if any remain.

**7. Smaller debts.** All certain.
- `lib.rs:1-5` still calls the crate a "walking skeleton" and says the compact index "is left out on purpose". It is now in the crate. Reword it.
- The test that pins X29 on `task/w35` is ignored and asserts the wrong answer. Unless something runs ignored tests, nobody will see when it changes. Name it in the task that repairs X29.
- The feed's tests reach a test helper through `crate::lister::denied`, which ties two unrelated modules together. Move the helper to a test module of the crate.

## Looked at and found sound

- **Live rules:** listings against later events, void listings, repeated tries, folders given up inside others, loss of events during a retry, and a touch while a listing is awaited. I left out the "error on one name" fix, as asked.
- **Engine loop after the split:** turn-taking, lost wake-ups, the count raised before a batch is sent, the room for finished listings, and the thread for delayed listings.
- **Answers:** `complete` is refused for every reason held, and one count serves both state and age. The 32 MiB bound gives an error and never a cut answer.
- **Client:** it checks the owner, the version and the root before it asks, refuses a line without its end, and recognises an error by its field.
- **Escaping:** paths in text, and all strings in JSON. The list of characters is openly not complete.
- **Service:** the pipe admits one user, refuses other machines and has a random name. The socket lies in a closed folder and the peer is checked. A stalled client holds one of eight places for about 15 seconds at most.
- **`unsafe`, both files:** the stated invariants match the code, including cancelled operations and memory that is deliberately never freed.
- **Blocks, with `task/w44`:** order, case, 16-bit limits, wide sizes, splitting, joining, packing, copying under a snapshot, and merging of shares.
- **Pool:** order of shares, panics, late helpers, release of the snapshot, and dropping it during a question.
- **Citations:** every long test name cited in backticks in `crates/kojast` exists, on `phase-3` and on the three branches.

## Not covered

- Nothing was built, run or measured. Every claim about timing or frequency is by reading.
- The "error on one name" fix and its coming repair.
- The two copies of the `tidy` rules were compared by eye only.
- `check/usual.rs` and `check/made_up.rs` on `task/w44`, `blocks/timing.rs`, and most of the long integration and fact tests were not read line by line. My view of the tests is therefore partial, above all for tests that cannot fail.
- macOS, network drives, and file systems mounted inside the root.
- The checks, measuring tools, CI and documents, which the second reviewer has.
