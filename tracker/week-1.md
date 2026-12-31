# Kojast tracker, week one (archive)

**Closed on 2026-12-29 and kept as the record of week one.** The current list is `TRACKER.md`. The sections "Owner's requirements to carry forward" and "For the owner" were carried on in `tracker/phase-3.md`; where the two differ, that file is right. Where another file says "`TRACKER.md` under W1" to "W9", it means this file.


The working list for the current phase. A session starts here, takes the first task that is `todo` and not blocked, and updates this file before it stops.

**Phase: week one, the walking skeleton.** Done by hand in interactive sessions, not by Conductor. Source: `reports/Cold review 2026-12-28.md`, "The first two weeks".

**Goal of the phase:** a small `kojast` that indexes a folder tree, searches it, follows live changes on Linux and Windows without admin, and is proven against an outside oracle. It replaces nothing in the design yet; it exists to find out whether the design fits real file systems.

## Read before starting

1. `CLAUDE.md`
2. `docs/architecture.md` section 0 only (scope and open faults)
3. The task's own "Read" line below. Do not read the rest of `docs/` or `reports/` unless a task says so.

## Rules for every task

- **Work on branch `week-1`.** One task, one commit. Never commit to `main`; the owner merges.
- **Test first, seen red.** The acceptance check is written and shown failing before the code that makes it pass. Paste both outputs under the task's Evidence.
- **No silent loss.** Every I/O error is counted and reported. No `.ok()`, `unwrap_or_default()` or `let _ =` on an I/O result.
- **No elevation.** If a task needs admin, stop and mark it `blocked: owner`.
- **Stay inside the fixture root.** Tests create and change files only under a temporary folder they made.
- **Do not grow code from `spikes/`.** Do not open the source of GPL tools (anything, Anything, FSearch, Kerything).
- **Dependencies allowed without asking:** `serde`, `serde_json`, `rustix`, `windows-sys`. Anything else is `blocked: owner`.
- **A platform behaviour the code relies on gets a small test that asserts it** on the real system ("fact test"). No fact test, no reliance.
- **Code cites a fact test by its name in backticks in a comment**, in lower case and of four or more words joined by `_`; nothing else is written so. `xtask/tests/citations.rs` fails if there is no such test.
- **Keep raw output.** Measurements go to `bench/results/raw/` as the program printed them, with the command, run count and machine state.
- **Do not edit `docs/`** except to add measured results to `docs/knowledge.md`. Design changes are proposed under Notes here.
- **Stop and ask** when a fact test contradicts the design, a check is red three times for the same reason, or a task has taken twice the effort expected.

## Running on both systems

- **Windows:** natively, from the repository root.
- **Linux:** in Docker, image `ifs-bench:tools`. The repository is mounted read-only and the tests run as an ordinary user (uid 1000), because root can read every folder and the unreadable-folder tests then fail on purpose:
  `docker run --rm -v "C:/Code/kojast:/src:ro" -v ifs-build:/build -v /tmp/kojast ifs-bench:tools bash -c 'install -d -o 1000 -g 1000 /build/kojast-user /tmp/kojast && cd /src && exec setpriv --reuid 1000 --regid 1000 --clear-groups env HOME=/build/kojast-user CARGO_HOME=/build/kojast-user/cargo RUSTUP_HOME=/build/kojast-user/rustup CARGO_TARGET_DIR=/build/kojast-user/target TMPDIR=/tmp/kojast cargo test --locked -p kojast'`
  From Git Bash, prefix with `MSYS_NO_PATHCONV=1`. For the W3 compare, replace the last command with `cargo xtask compare /tmp/kojast/w3`, adding `--with-deliberate-fault` for the faulted one; for the W4 churn, with `cargo xtask churn --seed 1 --ops 200`. For lints, replace the last command with `cargo clippy --locked -p kojast --all-targets -- -D warnings`. Toolchain, crates and build output are kept in the `ifs-build` volume under `kojast-user`; the first run downloads them. `-v /tmp/kojast` gives the fixtures an ext4 volume (`docs/matches.md`, decision 10).
- **CI:** `.github/workflows/ci.yml` runs on every push and pull request: format, lints, tests, compare and churn seed 1 directly on hosted Linux and Windows runners (no Docker), compile and walk only on macOS.
- **Trap:** file-change events do not arrive reliably for folders mounted from Windows. Linux fixture trees must live inside the container, under `/tmp`.
- **Toolchain:** `rust-toolchain.toml` pins 1.101.0 on both systems; rustup installs it on first use. The copy built into the image is the same version but is named `stable`, so rustup does not use it for the pin.

## Tasks

Status is one of `todo`, `doing`, `done`, `blocked: <who or what>`.

### W1. Define "matches the disk"
- **Status:** doing: page written, awaiting owner approval. Owner gate: the owner approves the page before W3.
- **Read:** cold review section 6, first paragraph; `docs/verification.md` section 2.4.
- **Do:** write `docs/matches.md`, one page. For a root that is live with no pending changes, state exactly what must be equal between the index and the disk: which fields; time resolution; whether folder times count; files open for writing; hard-link siblings; links and junctions; what "no pending changes" means and how a test knows it.
- **Done when:** the page exists and the owner has written "approved" with a date under Evidence.
- **Evidence:** page: `docs/matches.md`. Approval by the owner: pending.
  - Decisions to approve or change, one by one:
    1. Modified times are equal to the whole second, rounded down; the driver's edits must change size or second.
    2. Folder modified times are excluded.
    3. Folder sizes, and size and time of links and of pipes, sockets and devices, are excluded.
    4. A symbolic link or junction is one entry of kind link; nothing below it is an entry.
    5. Every hard-linked name must be present; after a write, size and time must match only for the name written through.
    6. A file held open for writing must match on path and kind only, until it is closed.
    7. A folder that could not be listed is an entry and is in the unlisted list; any index entry below it is a difference.
    8. "Quiet" is a marker file seen through the feed plus zero pending work, with a 30 second limit; never a wait for silence.
    9. Marker files are ordinary entries and are not hidden.
    10. Linux fixtures live on an anonymous ext4 Docker volume mounted under `/tmp`, not on plain `/tmp` (overlayfs).
  - Experiments, 2026-12-28, one run each, in temporary folders since deleted. Windows: `pwsh` 7, NTFS, not admin. Linux: `docker run --rm -i -v /tmp/vol ifs-bench:tools bash`, ext4. The commands below are the relevant lines of longer throwaway scripts and the output is trimmed to the lines that matter; `R` is the fixture root.

    ```text
    WINDOWS
    # dir follows junctions and skips a denied folder silently (R\denied holds hidden.txt; icacls R\denied /deny USER:(RD))
    > cmd /c dir /s /b /a R
    R\d  R\denied  R\filelink  R\junc  R\target  R\junc\inside.txt  R\target\inside.txt
    exit 0; stderr bytes: 0
    > cmd /c dir /s /b /a R\denied        -> File Not Found, exit 1
    > cmd /c dir /b /a R\empty            -> no output, exit 0
    > ([IO.DirectoryInfo]'R\denied').EnumerateFileSystemInfos()   -> UnauthorizedAccessException
    # with a junction R\loop pointing at R, dir /s /b /a printed about 1,600 lines for a fixture of about 20 entries (R\loop\loop\loop\...)
    > cmd /c dir /s /b /al R              -> R\dangling R\dirlink R\filelink R\junc R\loop R\loop\dangling ...
    # odd names: U+0633 ".txt", and an unpaired D800 followed by "lone"
    > cmd /c dir /b /a R\d                -> ?.txt  ?lone
    > cmd /u /c "dir /b /a R\d > out"     -> 0633 002E 0074 0078 0074 000D 000A D800 006C 006F 006E 0065 000D 000A
    # a 410-unit path was listed by dir; LongPathsEnabled=1
    # file open for writing, 5000 bytes per write, no flush: folder listing against [IO.FileInfo] by path
    after write 1: listing 0,    listing 0,    by path 5000
    then:          listing 5000 (refreshed by the by-path query)
    after write 2: listing 5000, by path 10000, then listing 10000
    # with Flush($true) the listing was right at once: size=5000
    # hard links a.txt and sub\b.txt, 10 bytes appended through a.txt
    a.txt listing 15, by path 15 | b.txt listing 5, by path 15 | after opening and closing b.txt: listing 15
    # folder time (sub): start 47.438, edit child 47.438, add child 49.672, delete child 50.788
    # symlink to a file: listing size=0
    # FileSystemWatcher (over ReadDirectoryChangesW), recursive:
    #   append x\a; move x\a to y\c; create y\open, write, keep open; create marker1; close y\open; create marker2
    Changed x | Changed x\a | Deleted x\a | Created y\c | Changed y | Created y\open | Created marker1 | Changed y\open | Created marker2

    LINUX
    $ findmnt -T /tmp -o FSTYPE           -> overlay
    $ findmnt -T /tmp/vol -o FSTYPE       -> ext4
    # exec 3>open.bin; head -c 5000 /dev/zero >&3 ; find -printf '%s %T+'
    still open: size=5000 21.2596421270 | closed: size=5000 21.2596421270
    # ln a d/b; append through a          -> a size=12, d/b size=12, same mtime
    # folder time (p/sub): start 22.380, edit child 22.380, add child 24.592, delete child 25.696
    $ find . -mindepth 1 -printf '%y %s %p\n'
    p 0 ./pipe | l 8 ./filelink | l 1 ./loop | f 2 ./t/inside | l 7 ./dangling | l 1 ./dirlink
    $ setpriv --reuid=65534 --regid=65534 --clear-groups find . -mindepth 1 -path './ref*' -print    (ref is mode 700, root's)
    ./ref | find: './ref': Permission denied | exit 1
    $ touch -d '1969-12-31 23:59:58.5Z' neg; find neg -printf '%T@'   -> -2.5000000000
    $ inotifywait -m -r r    (r/x/a and r/y/b are hard links; append x/a, mv x/a y/c, create and delete y/new, create marker)
    r/x/a MODIFY | r/x/a CLOSE_WRITE | r/x/a MOVED_FROM | r/y/c MOVED_TO | r/y/new CREATE | MODIFY | CLOSE_WRITE | DELETE | r/marker CREATE | CLOSE_WRITE
    ```

### W2. Walker, naive index, one-shot search
- **Status:** done
- **Read:** `docs/architecture.md` section 3 ("What a user is shown") and section 6 rules 1 to 3.
- **Do:** one crate, `crates/kojast`, a library and a binary. A parallel walk that counts every refused folder and every failed entry. A naive index: a sorted map from path to kind, size and modified time. `kojast index --root DIR` walks and saves the index to a file. `kojast search QUERY [--json]` loads that file and searches by case-insensitive substring of the name, so a search does not pay for a walk. `--sort size` lists largest first. The answer states its status: complete, or partial with the refused folders listed, and how old the index is.
- **Done when:** `cargo test -p kojast` passes on Windows and Linux, including: a fixture tree built by the test is returned exactly; a folder made unreadable is reported as refused and the answer says partial; a name that is not valid Unicode survives a round trip on Linux.
- **Evidence:** 2026-12-29. Commands: Windows `cargo test -p kojast`; Linux as in "Running on both systems". Both also pass `cargo clippy -p kojast --all-targets -- -D warnings`, and the package passes `cargo fmt -p kojast --check` (plain `cargo fmt --check` fails on `spikes/layout`, see Notes).
  - Ten more runs of the acceptance tests on each system: all green. Three deliberate faults, on Windows, each turned one test red: lossy names in the index file, refused folders not recorded, root not opened in its `\\?\` form.
  - Output below is trimmed to test names, assertions and totals. Red is against stubs that find nothing.

    ```text
    WINDOWS, RED
    running 8 tests
    test answer_states_its_status_and_age ... FAILED
    test sort_by_size_puts_the_largest_first ... FAILED
    test search_matches_part_of_the_name_in_any_case ... FAILED
    test what_cannot_be_used_is_an_error_not_an_empty_answer ... FAILED
    test name_that_is_not_unicode_survives_the_round_trip ... FAILED
    test unreadable_folder_is_refused_and_the_answer_is_partial ... FAILED
    test links_are_entries_and_are_never_followed ... FAILED
    test fixture_tree_is_returned_exactly ... FAILED
    thread 'answer_states_its_status_and_age' panicked at acceptance.rs:423
    assertion `left == right` failed
      left: (0, 0)
     right: (1000, 90)
    thread 'sort_by_size_puts_the_largest_first' panicked at acceptance.rs:415
    assertion `left == right` failed
      left: []
     right: ["d", "b", "c", "a", "Folder"]
    thread 'search_matches_part_of_the_name_in_any_case' panicked at acceptance.rs:398
    assertion `left == right` failed
      left: []
     right: ["Report.TXT", "x/my REPORT"]
    thread 'what_cannot_be_used_is_an_error_not_an_empty_answer' panicked at acceptance.rs:434
    assertion failed: walk(&missing).is_err()
    thread 'name_that_is_not_unicode_survives_the_round_trip' panicked at acceptance.rs:162
    assertion `left == right` failed: differences, first ten: [
        "\"bad\\u{d800}.txt\": expected (File, Some((4, 0))), found None",
        "\"bad�.txt\": expected (File, Some((6, 0))), found None",
      left: 2
     right: 0
    thread 'unreadable_folder_is_refused_and_the_answer_is_partial' panicked at acceptance.rs:285
    assertion `left == right` failed
      left: []
     right: ["secret"]
    thread 'links_are_entries_and_are_never_followed' panicked at acceptance.rs:162
    assertion `left == right` failed: differences, first ten: [
        "\"dangling\": expected (Link, None), found None",
        "\"loop\": expected (Link, None), found None",
        "\"out\": expected (Link, None), found None",
      left: 3
     right: 0
    thread 'fixture_tree_is_returned_exactly' panicked at acceptance.rs:162
    assertion `left == right` failed: differences, first ten: [
        "\".hidden\": expected (Folder, None), found None",
        "\".hidden/old\": expected (File, Some((1, -2))), found None",
        "\"a\": expected (Folder, None), found None",
        "\"a/b\": expected (Folder, None), found None",
        "\"a/b/c\": expected (Folder, None), found None",
        "\"a/b/c/deep.bin\": expected (File, Some((70000, 1700000000))), found None",
        "\"a/zero\": expected (File, Some((0, 1))), found None",
        "\"empty\": expected (Folder, None), found None",
        "\"many0\": expected (Folder, None), found None",
        "\"many0\\\\f0\": expected (File, Some((0, 10))), found None",
      left: 613
     right: 0
    test result: FAILED. 0 passed; 8 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.53s

    LINUX, RED
    running 9 tests
    test answer_states_its_status_and_age ... FAILED
    test search_matches_part_of_the_name_in_any_case ... FAILED
    test sort_by_size_puts_the_largest_first ... FAILED
    test what_cannot_be_used_is_an_error_not_an_empty_answer ... FAILED
    test entry_that_cannot_be_read_is_counted ... FAILED
    test name_that_is_not_unicode_survives_the_round_trip ... FAILED
    test unreadable_folder_is_refused_and_the_answer_is_partial ... FAILED
    test links_are_entries_and_are_never_followed ... FAILED
    test fixture_tree_is_returned_exactly ... FAILED
    thread 'answer_states_its_status_and_age' panicked at acceptance.rs:423
    assertion `left == right` failed
      left: (0, 0)
     right: (1000, 90)
    thread 'search_matches_part_of_the_name_in_any_case' panicked at acceptance.rs:398
    assertion `left == right` failed
      left: []
     right: ["Report.TXT", "x/my REPORT"]
    thread 'sort_by_size_puts_the_largest_first' panicked at acceptance.rs:415
    assertion `left == right` failed
      left: []
     right: ["d", "b", "c", "a", "Folder"]
    thread 'what_cannot_be_used_is_an_error_not_an_empty_answer' panicked at acceptance.rs:434
    assertion failed: walk(&missing).is_err()
    thread 'entry_that_cannot_be_read_is_counted' panicked at acceptance.rs:336
    assertion `left == right` failed
      left: []
     right: ["names-only/file"]
    thread 'name_that_is_not_unicode_survives_the_round_trip' panicked at acceptance.rs:162
    assertion `left == right` failed: differences, first ten: [
        "\"bad��.txt\": expected (File, Some((6, 0))), found None",
        "\"bad\\xFF\\xFE.txt\": expected (File, Some((4, 0))), found None",
      left: 2
     right: 0
    thread 'unreadable_folder_is_refused_and_the_answer_is_partial' panicked at acceptance.rs:285
    assertion `left == right` failed
      left: []
     right: ["secret"]
    thread 'links_are_entries_and_are_never_followed' panicked at acceptance.rs:162
    assertion `left == right` failed: differences, first ten: [
        "\"dangling\": expected (Link, None), found None",
        "\"loop\": expected (Link, None), found None",
        "\"out\": expected (Link, None), found None",
        "\"socket\": expected (Other, None), found None",
      left: 4
     right: 0
    thread 'fixture_tree_is_returned_exactly' panicked at acceptance.rs:162
    assertion `left == right` failed: differences, first ten: [
        "\".hidden\": expected (Folder, None), found None",
        "\".hidden/old\": expected (File, Some((1, -2))), found None",
        "\"a\": expected (Folder, None), found None",
        "\"a/b\": expected (Folder, None), found None",
        "\"a/b/c\": expected (Folder, None), found None",
        "\"a/b/c/deep.bin\": expected (File, Some((70000, 1700000000))), found None",
        "\"a/zero\": expected (File, Some((0, 1))), found None",
        "\"empty\": expected (Folder, None), found None",
        "\"many0\": expected (Folder, None), found None",
        "\"many0/f0\": expected (File, Some((0, 10))), found None",
      left: 613
     right: 0
    test result: FAILED. 0 passed; 9 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.21s

    WINDOWS, GREEN
    test answer::tests::a_name_with_a_line_break_stays_on_one_line ... ok
    test answer::tests::age_is_rounded_down_and_never_hides_a_wrong_clock ... ok
    test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
    test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
    test answer_states_its_status_and_age ... ok
    test search_matches_part_of_the_name_in_any_case ... ok
    test sort_by_size_puts_the_largest_first ... ok
    test what_cannot_be_used_is_an_error_not_an_empty_answer ... ok
    test name_that_is_not_unicode_survives_the_round_trip ... ok
    test links_are_entries_and_are_never_followed ... ok
    test unreadable_folder_is_refused_and_the_answer_is_partial ... ok
    test fixture_tree_is_returned_exactly ... ok
    test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.54s
    test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    LINUX, GREEN
    test answer::tests::a_name_with_a_line_break_stays_on_one_line ... ok
    test answer::tests::age_is_rounded_down_and_never_hides_a_wrong_clock ... ok
    test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
    test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
    test answer_states_its_status_and_age ... ok
    test search_matches_part_of_the_name_in_any_case ... ok
    test sort_by_size_puts_the_largest_first ... ok
    test entry_that_cannot_be_read_is_counted ... ok
    test links_are_entries_and_are_never_followed ... ok
    test what_cannot_be_used_is_an_error_not_an_empty_answer ... ok
    test unreadable_folder_is_refused_and_the_answer_is_partial ... ok
    test name_that_is_not_unicode_survives_the_round_trip ... ok
    test fixture_tree_is_returned_exactly ... ok
    test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s
    test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
    ```

### W3. Outside oracle and three-way compare
- **Status:** done, but built on the unapproved W1 draft: if the owner changes a decision, change its item in `xtask/src/decisions.rs` and run the compare again.
- **Read:** cold review section 6, the table row "Real file system".
- **Do:** `cargo xtask compare ROOT` compares three things: the tree the test driver knows it created; a listing by the system's own tool (`find` on Linux, `cmd /c dir /s /b /a` on Windows); a dump of the index. It never uses Kojast's own walker as the truth. A disagreement between driver and OS tool is reported as a test or platform surprise; only a disagreement with the index is a product fault.
- **Done when:** compare exits 0 on a clean fixture on both systems, and exits non-zero when built with a deliberate fault that drops every hundredth entry. Both outputs pasted.
- **Evidence:** 2026-12-29. Windows commands, from the repository root (`ROOT` is any empty or missing folder; what is made there is removed again):
  - `cargo test --locked -p kojast -p xtask`; `cargo clippy --locked -p kojast -p xtask --all-targets -- -D warnings`; `cargo fmt -p kojast -p xtask --check`: all pass on both systems.
  - Clean: `cargo xtask compare ROOT`. Faulted: `cargo xtask compare ROOT --with-deliberate-fault`. Linux: the same with ROOT `/tmp/kojast/w3`, as in "Running on both systems".
  - Exit codes: 0 match, 1 product fault, 2 driver and OS tool disagree, 3 could not compare. The clean compare was run six times on Windows, all green.
  - The driver-against-OS case is shown firing by unit tests, by a driver lie on a real tree, and by running the Linux tests as root: `extra: "denied/must not appear"`, `wrong unlisted folder: "denied" (not reported)`, surprise, index not judged.
  - Output is trimmed; from the red runs, one assertion per source line is kept. The one test green in the first red run checks a one-line rounding rule that was written with it.

    ```text
    WINDOWS, RED: comparison against a stub (commit 1836944)
    FAILED: compare::tests::a_missing_entry_is_a_product_fault
    FAILED: compare::tests::a_path_reported_twice_is_a_product_fault
    FAILED: compare::tests::a_time_the_driver_did_not_set_is_checked_against_the_os_tool_alone
    FAILED: compare::tests::a_wrong_kind_is_a_product_fault_and_reported_once
    FAILED: compare::tests::a_wrong_or_absent_size_is_a_product_fault
    FAILED: compare::tests::a_wrong_or_absent_time_is_a_product_fault
    FAILED: compare::tests::agreement_is_a_match_and_exempt_files_are_counted
    FAILED: compare::tests::an_extra_entry_is_a_product_fault
    FAILED: compare::tests::decision_2_folder_times_are_excluded
    FAILED: compare::tests::decision_3_sizes_and_times_of_folders_links_and_others_are_excluded
    FAILED: compare::tests::decision_4_an_entry_below_a_link_is_extra
    FAILED: compare::tests::decision_7_unlisted_folders_must_agree_and_hold_nothing
    FAILED: compare::tests::decision_9_marker_files_are_ordinary_entries
    FAILED: compare::tests::decisions_5_and_6_exempt_size_and_time_but_not_path_or_kind
    FAILED: compare::tests::driver_and_os_tool_disagreeing_is_a_surprise_not_a_product_fault
    FAILED: compare::tests::names_are_compared_exactly
    FAILED: compare::tests::the_text_shows_every_count_and_whose_fault_it_is
    thread 'compare::tests::a_wrong_or_absent_time_is_a_product_fault' panicked at xtask\src\compare.rs:220:9
      assertion `left == right` failed
      left: None
      right: Some([(WrongTime, "d\\b")])
    thread 'compare::tests::a_time_the_driver_did_not_set_is_checked_against_the_os_tool_alone' panicked at xtask\src\compare.rs:403:9
      assertion `left == right` failed
      left: None
      right: Some([(WrongTime, "a")])
    thread 'compare::tests::driver_and_os_tool_disagreeing_is_a_surprise_not_a_product_fault' panicked at xtask\src\compare.rs:367:9
      assertion `left == right` failed
      left: []
      right: [(Missing, "a")]
    thread 'compare::tests::the_text_shows_every_count_and_whose_fault_it_is' panicked at xtask\src\compare.rs:425:13
      no "missing 1" in:
    test result: FAILED. 1 passed; 17 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    LINUX, RED: the same commit
    test result: FAILED. 1 passed; 17 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    WINDOWS, RED: OS listing and dump reader against stubs (commit 64c5074)
    FAILED: fixture::tests::a_lie_by_the_driver_is_a_surprise
    FAILED: fixture::tests::an_empty_root_is_an_empty_listing_and_a_missing_one_is_an_error
    FAILED: fixture::tests::os_tools_agree_with_the_driver_on_a_link_loop
    FAILED: fixture::tests::os_tools_agree_with_the_driver_on_the_awkward_tree
    FAILED: index_dump::tests::a_dump_that_is_not_understood_is_an_error
    FAILED: index_dump::tests::every_part_of_the_dump_is_read
    thread 'index_dump::tests::a_dump_that_is_not_understood_is_an_error' panicked at xtask\src\index_dump.rs:95:13
      accepted:
    thread 'index_dump::tests::every_part_of_the_dump_is_read' panicked at xtask\src\index_dump.rs:74:9
      assertion `left == right` failed
      left: []
      right: [Row { path: "a", kind: File, size: Some(5), modified: Some(-3) }, Row { path: "a", kind: Folder, size: None, modified: Some(7) }, Row { path:
    thread 'fixture::tests::an_empty_root_is_an_empty_listing_and_a_missing_one_is_an_error' panicked at xtask\src\fixture.rs:463:13
      assertion failed: os_listing::list(&root.join("missing")).is_err()
    thread 'fixture::tests::a_lie_by_the_driver_is_a_surprise' panicked at xtask\src\fixture.rs:475:13
      assertion `left == right` failed
      left: 4
      right: 1
    thread 'fixture::tests::os_tools_agree_with_the_driver_on_a_link_loop' panicked at xtask\src\fixture.rs:452:13
      assertion `left == right` failed:
      driver against OS tool: missing 3, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      missing: "file" (File)
      missing: "folder" (Folder)
    thread 'fixture::tests::os_tools_agree_with_the_driver_on_the_awkward_tree' panicked at xtask\src\fixture.rs:441:13
      assertion `left == right` failed:
      driver against OS tool: missing 437, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 2
      missing: ".hidden" (File)
      missing: "before 1970" (File)
    test result: FAILED. 19 passed; 6 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.46s

    LINUX, RED: the same commit
    FAILED: fixture::tests::a_lie_by_the_driver_is_a_surprise
    FAILED: fixture::tests::an_empty_root_is_an_empty_listing_and_a_missing_one_is_an_error
    FAILED: fixture::tests::os_tools_agree_with_the_driver_on_a_link_loop
    FAILED: fixture::tests::os_tools_agree_with_the_driver_on_the_awkward_tree
    FAILED: index_dump::tests::a_dump_that_is_not_understood_is_an_error
    FAILED: index_dump::tests::every_part_of_the_dump_is_read
    thread 'index_dump::tests::a_dump_that_is_not_understood_is_an_error' panicked at xtask/src/index_dump.rs:95:13
      accepted:
    thread 'index_dump::tests::every_part_of_the_dump_is_read' panicked at xtask/src/index_dump.rs:74:9
      assertion `left == right` failed
      left: []
      right: [Row { path: "a", kind: File, size: Some(5), modified: Some(-3) }, Row { path: "a", kind: Folder, size: None, modified: Some(7) }, Row { path:
    thread 'fixture::tests::an_empty_root_is_an_empty_listing_and_a_missing_one_is_an_error' panicked at xtask/src/fixture.rs:463:13
      assertion failed: os_listing::list(&root.join("missing")).is_err()
    thread 'fixture::tests::a_lie_by_the_driver_is_a_surprise' panicked at xtask/src/fixture.rs:475:13
      assertion `left == right` failed
      left: 4
      right: 1
    thread 'fixture::tests::os_tools_agree_with_the_driver_on_a_link_loop' panicked at xtask/src/fixture.rs:452:13
      assertion `left == right` failed:
      driver against OS tool: missing 3, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      missing: "file" (File)
      missing: "folder" (Folder)
    thread 'fixture::tests::os_tools_agree_with_the_driver_on_the_awkward_tree' panicked at xtask/src/fixture.rs:441:13
      assertion `left == right` failed:
      driver against OS tool: missing 440, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 3
      missing: ".hidden" (File)
      missing: "CASE" (File)
    test result: FAILED. 19 passed; 6 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

    WINDOWS, GREEN: kojast (3 programs), xtask, doc tests
    test result: ok. 2 passed; 0 failed
    test result: ok. 0 passed; 0 failed
    test result: ok. 8 passed; 0 failed
    test result: ok. 26 passed; 0 failed
    test result: ok. 0 passed; 0 failed

    LINUX, GREEN: the same
    test result: ok. 2 passed; 0 failed
    test result: ok. 0 passed; 0 failed
    test result: ok. 9 passed; 0 failed
    test result: ok. 27 passed; 0 failed
    test result: ok. 0 passed; 0 failed

    WINDOWS, CLEAN: exit 0
    fixture awkward
      driver : 439 entries, 2 unlisted folders
      OS tool: 437 entries, 2 unlisted folders
      index  : 437 entries, 2 unlisted folders
      index says: partial, 0 failed entries
      driver against OS tool: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      index against disk: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      exempt files 2
      MATCH: the index matches the disk
    fixture link-loop
      driver : 3 entries, 0 unlisted folders
      OS tool: 3 entries, 0 unlisted folders
      index  : 3 entries, 0 unlisted folders
      index says: complete, 0 failed entries
      driver against OS tool: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      index against disk: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      exempt files 0
      MATCH: the index matches the disk
    all fixtures: MATCH, exit code 0

    WINDOWS, FAULTED: exit 1
    kojast: BUILT WITH A DELIBERATE FAULT: every hundredth entry is dropped
    fixture awkward
      driver : 439 entries, 2 unlisted folders
      OS tool: 437 entries, 2 unlisted folders
      index  : 433 entries, 2 unlisted folders
      index says: partial, 0 failed entries
      driver against OS tool: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      index against disk: missing 4, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
        missing: "bulk2\\file21.dat" (File)
        missing: "bulk4\\file38.dat" (File)
        missing: "bulk7\\file17.dat" (File)
        missing: "bulk9\\file33.dat" (File)
      exempt files 2
      PRODUCT FAULT: the index does not match the disk, on which the driver and the OS tool agree
    kojast: BUILT WITH A DELIBERATE FAULT: every hundredth entry is dropped
    fixture link-loop
      driver : 3 entries, 0 unlisted folders
      OS tool: 3 entries, 0 unlisted folders
      index  : 3 entries, 0 unlisted folders
      index says: complete, 0 failed entries
      driver against OS tool: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      index against disk: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      exempt files 0
      MATCH: the index matches the disk
    all fixtures: PRODUCT FAULT, exit code 1

    LINUX, CLEAN: exit 0
    fixture awkward
      driver : 442 entries, 3 unlisted folders
      OS tool: 440 entries, 3 unlisted folders
      index  : 440 entries, 3 unlisted folders
      index says: partial, 0 failed entries
      driver against OS tool: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      index against disk: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      exempt files 2
      MATCH: the index matches the disk
    fixture link-loop
      driver : 3 entries, 0 unlisted folders
      OS tool: 3 entries, 0 unlisted folders
      index  : 3 entries, 0 unlisted folders
      index says: complete, 0 failed entries
      driver against OS tool: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      index against disk: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      exempt files 0
      MATCH: the index matches the disk
    all fixtures: MATCH, exit code 0

    LINUX, FAULTED: exit 1
    kojast: BUILT WITH A DELIBERATE FAULT: every hundredth entry is dropped
    fixture awkward
      driver : 442 entries, 3 unlisted folders
      OS tool: 440 entries, 3 unlisted folders
      index  : 436 entries, 3 unlisted folders
      index says: partial, 0 failed entries
      driver against OS tool: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      index against disk: missing 4, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
        missing: "bulk2/file2.dat" (File)
        missing: "bulk4/file36.dat" (File)
        missing: "bulk7/file15.dat" (File)
        missing: "bulk9/file31.dat" (File)
      exempt files 2
      PRODUCT FAULT: the index does not match the disk, on which the driver and the OS tool agree
    kojast: BUILT WITH A DELIBERATE FAULT: every hundredth entry is dropped
    fixture link-loop
      driver : 3 entries, 0 unlisted folders
      OS tool: 3 entries, 0 unlisted folders
      index  : 3 entries, 0 unlisted folders
      index says: complete, 0 failed entries
      driver against OS tool: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      index against disk: missing 0, extra 0, duplicate 0, wrong kind 0, wrong size 0, wrong time 0, wrong unlisted folder 0
      exempt files 0
      MATCH: the index matches the disk
    all fixtures: PRODUCT FAULT, exit code 1
    ```

### W4. Live changes from real feeds
- **Status:** done, both halves, but built on the unapproved W1 draft, as W3: if the owner changes a decision, this has to be run again.
- **Read:** `docs/architecture.md` section 6 and the first open fault in section 0; cold review finding 2.
- **Do:** `kojast watch --root DIR` keeps the naive index current from inotify on Linux and `ReadDirectoryChangesW` on Windows. Start watching before scanning. Give each folder listing a point in the feed, so a listing loses to any later event for that folder. Add a sync marker so a test can know all earlier changes have arrived. `cargo xtask churn --seed N --ops 200` applies seeded creates, deletes, renames, moves and folder renames while watching, waits for the marker, then runs the three-way compare.
- **Done when:** churn ends with zero differences for ten different seeds on both systems, in under a minute each, and goes red with a deliberate fault that ignores one event in fifty. Record the raw bytes of one feed session per system under `tests/golden/`.
- **Evidence:** Windows half, 2026-12-29. Natively from the repository root, as an ordinary user without admin, on NTFS under `%TEMP%`, Windows 11 build 10.0.26300.10253. The commands are those of the Linux half.
  - Tests, lints, format pass: 92 tests on Windows, 80 on Linux. `cargo xtask compare ROOT` exits 0 on both, and 1 with its own fault (run again on Windows only). The Linux churn was run again on this code: seeds 1 to 10, exit 0, zero differences, 0.8 to 0.9 s each.

    ```text
    WINDOWS, GREEN: cargo xtask churn --seed N --ops 200, one run each on the final code.
    Differences 0 of every kind in all; 100 of the 200 changes made during the first scan; no events lost.
    seed  1  exit 0  7.5 s  1728 events, 209 of them after the scan
    seed  2  exit 0  7.6 s  2334 events, 229 of them after the scan
    seed  3  exit 0  7.6 s  2360 events, 538 of them after the scan
    seed  4  exit 0  7.4 s  1737 events, 226 of them after the scan
    seed  5  exit 0  7.3 s  2548 events, 963 of them after the scan
    seed  6  exit 0  8.0 s  2319 events, 202 of them after the scan
    seed  7  exit 0  7.7 s  2307 events, 516 of them after the scan
    seed  8  exit 0  7.4 s  2427 events, 818 of them after the scan
    seed  9  exit 0  7.3 s  3206 events, 811 of them after the scan
    seed 10  exit 0  7.7 s  1713 events, 208 of them after the scan
    Also green, once each: seeds 11 to 60. No compare was ever red.

    WINDOWS, FAULTED: --with-deliberate-fault, two rounds of the same seeds
    round 1: 7 of 10 red (green: 4, 5, 7)     round 2: 9 of 10 red (green: 8)
    e.g. seed 1 missing 1, extra 1; seed 3 missing 3; seed 9 wrong size 3, wrong time 3

    WINDOWS, RED: against a feed that follows only the markers (the commit that says so)
    churn seed 1: missing 157, extra 160, wrong size 11, wrong time 11
    the 9 live tests in xtask/src/churn.rs that ran on Windows then, e.g.
    a_renamed_folder_is_followed_to_its_new_path ... FAILED           missing 4, extra 3
    a_rename_to_another_case_leaves_one_name ... FAILED               missing 3, extra 3
    a_folder_that_loses_and_regains_access_is_followed ... FAILED     extra 2, wrong unlisted folder 1
    and in crates/kojast/tests/watch.rs
    a_root_that_goes_away_ends_it_with_an_error ... FAILED            left: "{\"status\":\"complete\", ...  right: ""
    after_an_overflow_the_index_is_read_again_and_right ... FAILED    never live with lost > 0 in 30 s
    a_root_that_can_be_listed_again_is_live_again ... FAILED          never live

    WINDOWS, BROKEN BY HAND, one thing at a time (not kept): what goes red
    watch does not wait for the first read   a_change_right_after_watch_has_returned_is_seen, a_feed_that_cannot_begin_says_why
    an empty batch is dropped                after_an_overflow_the_index_is_read_again_and_right
    any spelling of a name is accepted       a_rename_to_another_case_leaves_one_name
    short names are taken as they are        changes_made_through_short_names_are_found_under_the_long_ones
    lost access is not asked for             a_folder_that_loses_and_regains_access_is_followed
    a moved root is not asked for            a_root_that_goes_away_ends_it_with_an_error
    access to the root is not asked for      a_root_that_cannot_be_listed_any_more_is_not_live
    ```

  - Seeds 4, 14, 19, 23 and 27 ended with exit 3 when first run: Windows refused a change by the driver because something below the folder was open, which is what Kojast does when it looks. The driver now tries such a change again for up to 10 s, and churn prints how often (in 13 of seeds 11 to 60, 32 times in all). The compare is not retried.
  - Why faulted runs stayed green, from the lists of ignored events; a script looked for a later applied event on the same name or on a folder above it. Seed 4 ignored 35 events: 32 only said that a folder was modified, which changes nothing in the index (decision 2); two were deletions in folders whose own removal was applied later. Seed 5, 50 events: 32 modified folders; 3 creations followed by an applied edit of the same file; 14 deletions and 1 edit in folders whose own removal was applied later. Seed 7, 46 events: 27 modified folders; 18 with a later applied event for the same name or a folder above it. Round 2, seed 8, 48 events: 30 modified folders; 16 with such a later event. Left over are four departures during the first scan (`wide7` in seed 4, `bulk6/d18` in seed 7, `wide9/w109` and `wide8` in seed 8): events are applied later than they happen, so a listing or an earlier event read the disk after the name had gone. That last part is inferred, not traced.
  - Most ignored events on Windows are such modified folders, so a fault of one in fifty does less harm than on Linux.
  - Golden recording: `tests/golden/windows/`: `feed.bin` (55,922 bytes, 1,756 records), `script.txt`, `listing.txt`, `manifest.txt`. `a_recorded_session_is_read_to_its_last_byte` checks the hash and parses all of it. The reads are joined without a mark between them, and an overflow would leave no trace, being no bytes; `lost` was 0 in every churn run whose status was looked at.
  - Fact tests, all in `crates/kojast/tests/windows_facts.rs`, on the real system through `feed/windows_calls.rs` alone:
    - `capture_begins_with_the_first_read_and_not_with_opening`
    - `changes_between_two_reads_are_kept_in_order_across_folders`
    - `an_overflow_is_a_read_without_bytes_and_the_feed_recovers`
    - `what_is_kept_between_reads_has_the_size_of_the_first_read`
    - `a_change_that_does_not_fit_the_waiting_read_is_an_overflow`
    - `a_rename_in_a_folder_is_an_old_and_a_new_name`
    - `a_move_to_another_folder_is_removed_and_added`
    - `a_change_through_a_short_name_is_reported_under_the_short_name`
    - `names_have_the_case_that_is_on_the_disk`
    - `odd_names_are_reported_unchanged`
    - `names_below_a_folder_that_cannot_be_listed_are_reported`
    - `a_change_of_access_is_a_modified_folder_but_not_for_the_root`
    - `a_root_that_moves_is_not_reported_but_its_handle_knows_the_new_path`
    - `a_root_that_is_deleted_ends_the_read_with_an_error`
    - `a_write_through_one_hard_link_is_reported_under_that_name_only`
    - `a_closed_file_is_reported_after_its_last_write`
    - `a_new_junction_is_reported_as_added_and_then_modified`
    - `the_path_of_an_open_file_is_spelled_as_on_the_disk`
    - `a_folder_cannot_be_renamed_while_something_below_it_is_open`
    - Not relied on, but asked for: `a_read_that_waits_for_a_rename_gets_both_names`.
  - Relied on without a fact test: every short name has the form that `may_be_short` accepts (one set by hand need not); a file that cannot be opened even to ask for its name is found in its folder's listing; an overflow is never reported as an error, which would end the watch with that error; F1 is tested with one program making the changes; only NTFS was tried.
- **Evidence:** Linux half, 2026-12-29. Every run is in Docker as in "Running on both systems" (uid 1000, ext4 volume at `/tmp/kojast`); replace the last command there with:
  - Tests, lints, format: `cargo test --locked -p kojast -p xtask`; `cargo clippy --locked -p kojast -p xtask --all-targets -- -D warnings`; `cargo fmt -p kojast -p xtask --check`. All passed on Linux (78 tests then).
  - Churn: `cargo xtask churn --seed N --ops 200`, for N from 1 to 10. Exit codes as for compare; 1 also when the index is not quiet in 30 seconds, and then no compare is made. The tree is made in the temp folder and removed.
  - Faulted: the same with `--with-deliberate-fault` (cargo feature `deliberate-fault-ignores-every-fiftieth-event`). It lists every event on stderr, so that a green run can be explained.
  - `cargo xtask compare` still exits 0, and 1 with its own fault, on both systems.

    ```text
    LINUX, GREEN: ten seeds, one run each. Differences 0 of every kind in all.
    (first half of the changes: during the first scan; second half: on the live index)
    seed  1  exit 0  0.9 s  100 changes during scan   256 events, 183 of them after the scan
    seed  2  exit 0  0.8 s  100 changes during scan   581 events, 195 of them after the scan
    seed  3  exit 0  0.8 s  100 changes during scan   637 events, 506 of them after the scan
    seed  4  exit 0  0.8 s  100 changes during scan   285 events, 188 of them after the scan
    seed  5  exit 0  0.8 s  100 changes during scan   927 events, 805 of them after the scan
    seed  6  exit 0  0.8 s  100 changes during scan   281 events, 176 of them after the scan
    seed  7  exit 0  0.8 s  100 changes during scan   598 events, 493 of them after the scan
    seed  8  exit 0  0.7 s  100 changes during scan   995 events, 791 of them after the scan
    seed  9  exit 0  0.8 s  100 changes during scan  1791 events, 775 of them after the scan
    seed 10  exit 0  0.8 s  100 changes during scan   254 events, 167 of them after the scan
    Also green, once each: seeds 1 to 300 with 200 changes, seeds 1 to 30 with 3000.

    LINUX, FAULTED: the same seeds, one run each: 9 red, 1 green
    seed  1  exit 1  missing 3, extra 2
    seed  2  exit 1  missing 2, extra 1
    seed  3  exit 1  missing 3
    seed  4  exit 1  missing 2, extra 2
    seed  5  exit 1  wrong size 1, wrong time 1
    seed  6  exit 1  extra 1
    seed  7  exit 1  missing 2
    seed  8  exit 0  see below
    seed  9  exit 1  NEVER QUIET: event 1700, the marker's creation, was the ignored one
    seed 10  exit 1  missing 1
    An earlier round had 10 of 10 red; five more rounds had 46 of 50 red.

    LINUX, RED: against a watch that follows only the markers (commit "churn, driver operations and live tests, red")
    test churn::tests::a_folder_that_loses_and_regains_access_is_followed ... FAILED      extra 2, wrong unlisted folder 1
    test churn::tests::a_folder_that_left_the_root_is_no_longer_watched ... FAILED        extra 3
    test churn::tests::a_renamed_folder_is_followed_to_its_new_path ... FAILED            missing 4, extra 3
    test churn::tests::a_folder_replaced_by_a_link_to_another_does_not_stop_that_one ... FAILED   extra 1, wrong kind 1
    test churn::tests::files_made_in_a_new_folder_before_it_is_watched_are_found ... FAILED       missing 900
    test churn::tests::after_an_overflow_the_index_is_read_again_and_right ... FAILED     missing 3, extra 2
    churn seed 1: missing 58, extra 28, wrong size 6, wrong time 6
    RED: the ordering rule against a stand-in that applies whatever arrives (commit "ordering rule ..., tests red"): 11 of 11 tests in live.rs
    test live::tests::a_listing_loses_to_a_later_delete ... FAILED    left: ["a", "b"]  right: ["b"]
    ```

  - Why faulted seed 8 stayed green, for each of its 12 ignored events, from the list of events and the script: seven said that something inside a folder was deleted, and that folder's own deletion was applied after it (`bulk3/d10/f3`; `w0`, `w153`, `w220`, `w63`, `w202` and `w2` in `busy/d2/d2/d1/d4/d1`). `busy/d2/d2/d1/d3` was deleted together with `busy/d2/d2/d1`, whose deletion was applied three events later. `busy/d2/d2/d1/d4/d1/d0` appeared and was gone again 25 events later. `bulk3/d20` and `bulk3/d26` reported a change to a folder just before its deletion, which was applied. `busy/d2/d2/w154` was the second of two edits: the first was applied after both had happened, and what counts is what is on the disk then (rule 1).
  - Which event is the fiftieth depends on how the scan and the changes interleave, so another run of a seed ignores other events, and the green seed is not always the same one.
  - **What churn can see, tried by breaking the product by hand** (not kept in the code), 30 seeds each: listings that win over later events, 12 red; watching a folder only after listing it, 8 red; a folder that appears again not being read again, 1 red; accepting a listing that is void, 0 red (5 of 60 with an earlier script). The first was 0 of 60 until the script got wide folders, which take long enough to list for something to change meanwhile. The last two are caught by the unit tests in `crates/kojast/src/live.rs` every time, not reliably by churn.
  - Golden recording: `tests/golden/linux/`: `feed.bin` (10,320 bytes), `script.txt`, `listing.txt`, `manifest.txt` (date, kernel, image, exact command, sha256). `feed::system::tests::a_recorded_session_is_read_to_its_last_byte` checks the hash and parses all of it; with one byte changed it is red. The bytes hold watch numbers but not which folder each number stood for, so the paths cannot be worked out from them.
  - Fact tests, all in `crates/kojast/tests/inotify_facts.rs`, on the real kernel through `rustix` alone:
    - `events_arrive_in_order_across_folders` (F1, Linux half)
    - `an_overflow_is_one_event_after_the_last_one_kept_and_the_feed_recovers` (F5, Linux half)
    - `every_kind_of_edit_is_reported_under_the_name_used` (F2 and F3, Linux halves)
    - `a_watch_covers_one_folder_and_not_what_is_below_it`
    - `a_watch_follows_its_folder_and_a_second_watch_has_the_same_number`
    - `a_removed_watch_says_so_last_and_its_number_is_not_used_again`
    - `a_deleted_folder_loses_its_watch`
    - `a_moved_folder_says_so_itself`
    - `a_change_of_access_is_reported_by_the_parent_and_by_the_folder`
    - `a_folder_that_cannot_be_read_or_is_a_link_cannot_be_watched`
    - `a_read_gives_whole_events_or_none`
    - Not relied on, but asked for: `a_rename_is_a_pair_with_one_cookie`, `a_rename_onto_a_file_reports_no_delete`.
  - Relied on without a fact test: watch numbers are not used again even after two thousand million of them (only the next number is tested); a full watch limit is reported as an error by the call that adds the watch (testing it would mean changing a system setting); a folder listing taken while names change still gives every name that did not change; F1 is tested with one program making the changes, not several at once.

### W5. Fact tests
- **Status:** done, with a list of what is relied on and cannot be tested here (below). Two product faults found and fixed. Built on the unapproved W1 draft, as W3 and W4.
- **Do:** one small test per platform behaviour W2 to W4 rely on. Start with: a recursive Windows watch reports names under a folder the user cannot list; a Linux rename arrives as a paired event; what each feed reports when its buffer overflows.
- **Done when:** every behaviour named in a code comment as relied upon has a fact test, and they pass on the real systems.
- **Evidence:** 2026-12-29. Windows natively as an ordinary user on NTFS; Linux in Docker as in "Running on both systems" (uid 1000, ext4). The same commands on both:
  - `cargo test --locked -p kojast -p xtask`: 130 tests on Windows, 111 on Linux, all pass. `cargo clippy --locked -p kojast -p xtask --all-targets -- -D warnings` and `cargo fmt -p kojast -p xtask --check`: clean. `cargo xtask compare ROOT`: exit 0. `cargo xtask churn --seed N --ops 200`, N from 1 to 10: exit 0, no differences.
  - Fact tests alone: `cargo test --locked -p kojast --test disk_facts --test inotify_facts --test windows_facts` and `cargo test --locked -p xtask --test listing_facts`. 19 on inotify, 29 on `ReadDirectoryChangesW`, 19 on files and folders (9 on both systems, 5 more on Linux, 5 more on Windows), 20 on the listing tools (7 Linux, 13 Windows).
  - Repeated: the four files of fact tests and `tests/watch.rs`, 20 rounds on each system, the second ten with every core kept busy: no failure. An earlier series of 30 on Windows had 2, both in the new test on replacing a file, whose reading thread got too few turns under load; it now goes on until it had enough.
  - The three named above exist and assert the behaviour: `names_below_a_folder_that_cannot_be_listed_are_reported`; `a_rename_is_a_pair_with_one_cookie` (not relied on; that both names come is, and is in `events_arrive_in_order_across_folders`); `an_overflow_is_one_event_after_the_last_one_kept_and_the_feed_recovers` and `an_overflow_is_a_read_without_bytes_and_the_feed_recovers`.
  - **Inventory.** All pass on the system given. L is Linux, W is Windows; "new" was added by W5, "stricter" existed and was changed. Files are below `crates/kojast/src` or `xtask/src`.

    | Relied on | Where | Fact test | System |
    |---|---|---|---|
    | An inotify watch covers one folder only | `feed/linux.rs` | `a_watch_covers_one_folder_and_not_what_is_below_it` | L |
    | Every kind of edit is reported, under the name used, and size and time are right by then | `feed/linux.rs`, `decisions.rs` | `every_kind_of_edit_is_reported_under_the_name_used` (stricter) | L |
    | A link or a refused folder cannot be watched | `feed/linux.rs` | `a_folder_that_cannot_be_read_or_is_a_link_cannot_be_watched` | L |
    | A read gives whole records; the layout | `feed/linux.rs` | `a_read_gives_whole_events_or_none` | L |
    | A watch follows its folder; watched twice, same number | `feed/linux.rs` | `a_watch_follows_its_folder_and_a_second_watch_has_the_same_number` | L |
    | A removed watch's number is not used next | `feed/linux.rs` | `a_removed_watch_says_so_last_and_its_number_is_not_used_again` | L |
    | A deleted folder's watch ends; the parent reports the deletion | `feed/linux.rs` | `a_deleted_folder_loses_its_watch` (stricter) | L |
    | A moved root says so itself | `feed/linux.rs` | `a_moved_folder_says_so_itself` | L |
    | It says nothing when a folder above it moves | `feed/linux.rs` | `a_folder_whose_parent_was_moved_says_nothing` (new) | L |
    | Device and inode number tell which folder it is | `feed/linux.rs` | `a_folder_keeps_its_numbers_when_it_is_moved` (new) | L |
    | A change of access is reported by parent and folder | `feed/linux.rs` | `a_change_of_access_is_reported_by_the_parent_and_by_the_folder` | L |
    | An overflow is one event, and nothing before it is missing | `feed/linux.rs`, `watcher.rs` | `an_overflow_is_one_event_after_the_last_one_kept_and_the_feed_recovers` | L |
    | Both names of a rename are reported, in order | `feed/linux.rs` | `events_arrive_in_order_across_folders` | L |
    | Equal events are joined only while unread | `live.rs`, `churn.rs` | `equal_events_in_a_row_are_joined_until_they_are_read` (new) | L |
    | Looking causes no events | `live.rs` | `looking_at_files_and_folders_is_not_reported` (new) | L |
    | A name is found by its exact bytes only | `feed/linux.rs` | `a_name_is_found_by_its_exact_bytes_and_nothing_else` (new) | L |
    | Nothing is captured before the first read | `feed/windows.rs` | `capture_begins_with_the_first_read_and_not_with_opening` | W |
    | Changes between reads are kept, in order | `feed/windows.rs` | `changes_between_two_reads_are_kept_in_order_across_folders` | W |
    | An overflow is a read of no bytes | `feed/windows.rs`, `windows_calls.rs`, `watcher.rs` | `an_overflow_is_a_read_without_bytes_and_the_feed_recovers` | W |
    | The first read's size is what is kept | `feed/windows.rs` | `what_is_kept_between_reads_has_the_size_of_the_first_read` | W |
    | One change too long for the read is an overflow | `feed/windows.rs` | `a_change_that_does_not_fit_the_waiting_read_is_an_overflow` | W |
    | The layout of the records | `feed/windows.rs` | `a_read_gives_whole_records_and_the_last_ends_with_its_name` (new) | W |
    | A rename is an old and a new name; a move is removed and added | `feed/windows.rs` | `a_rename_in_a_folder_is_an_old_and_a_new_name`, `a_move_to_another_folder_is_removed_and_added` | W |
    | A change made through a short name is reported so | `feed/windows.rs`, `churn.rs` | `a_change_through_a_short_name_is_reported_under_the_short_name` | W |
    | Short names made by the system have the known form | `feed/windows.rs` | `a_short_name_made_by_the_system_has_a_tilde_and_a_number` (new) | W |
    | Another case still finds a name; the open file tells the real one | `feed/windows.rs` | `names_have_the_case_that_is_on_the_disk`, `the_path_of_an_open_file_is_spelled_as_on_the_disk` | W |
    | A file opened by one program alone can be asked about | `feed/windows.rs` | `a_file_that_is_open_for_one_program_alone_can_be_asked_about` (new) | W |
    | One that cannot be opened even to ask is named by its folder | `feed/windows.rs` | `a_file_that_cannot_be_opened_even_to_ask_is_named_by_its_folder` (new) | W |
    | Names below an unlisted folder are reported | `feed/windows.rs`, `churn.rs` | `names_below_a_folder_that_cannot_be_listed_are_reported` | W |
    | A change of access is "modified", and nothing for the root | `feed/windows.rs` | `a_change_of_access_is_a_modified_folder_but_not_for_the_root` (stricter) | W |
    | A moved root is not reported; its handle knows | `feed/windows.rs` | `a_root_that_moves_is_not_reported_but_its_handle_knows_the_new_path` | W |
    | A deleted root ends the read with an error | `feed/windows.rs` | `a_root_that_is_deleted_ends_the_read_with_an_error` (stricter) | W |
    | A new junction is added, then modified | `feed/windows.rs` | `a_new_junction_is_reported_as_added_and_then_modified` | W |
    | A write is reported under the hard link used; the other listing stays old | `walk.rs`, `decisions.rs` | `a_write_through_one_hard_link_is_reported_under_that_name_only` | W |
    | A closed file was reported after its last write | `decisions.rs` | `a_closed_file_is_reported_after_its_last_write` | W |
    | Size and time at the last event of a file are final | `live.rs` | `a_look_at_the_last_event_of_a_file_sees_its_final_size_and_time` (new) | W |
    | Looking causes at most one late event | `live.rs` | `looking_again_at_what_has_not_changed_is_not_reported` (new) | W |
    | No rename of a folder with something open below | `windows_calls.rs`, `fixture.rs`, `script.rs` | `a_folder_cannot_be_renamed_while_something_below_it_is_open` | W |
    | What an event says is already so on the disk | `live.rs` | `what_an_event_says_is_already_so_on_the_disk` (new) | L, W |
    | Several at once: each in order, all before a later marker | `live.rs`, `watcher.rs` | `changes_by_several_threads_at_once_come_in_order_before_a_later_one` (new) | L, W |
    | Odd names are reported unchanged | both feeds | `odd_names_are_reported_unchanged` (new on L) | L, W |
    | A listing has every name that did not change meanwhile | `live.rs` | `a_listing_during_changes_has_every_name_that_did_not_change` (new) | L, W |
    | A link is described itself | `walk.rs` | `a_link_to_a_folder_is_described_itself_and_not_followed` (new) | L, W |
    | A refused folder is an error, never empty | `walk.rs` | `a_folder_that_may_not_be_listed_says_permission_denied` (new) | L, W |
    | How "gone" is said | `watch.rs` | `a_path_that_leads_nowhere_is_not_found_or_not_a_folder` (new) | L, W |
    | A listing is right for closed files | `walk.rs` | `a_listing_has_the_final_size_and_time_of_a_closed_file` (new) | L, W |
    | Names need not be Unicode and are not normalised | `exact_path.rs` | `a_name_need_not_be_unicode_and_is_listed_unchanged` (new) | L, W |
    | Times before 1970 and parts of a second are kept | `index.rs` | `the_disk_keeps_times_before_1970_and_parts_of_a_second` (new) | L, W |
    | A rename replaces a file in one step | `store.rs` | `a_file_is_replaced_by_a_rename_in_one_step` (new) | L, W |
    | What changes a folder's time | `decisions.rs` | `a_folder_has_a_new_time_when_a_child_comes_or_goes_but_not_when_one_is_edited` (new) | L, W |
    | A socket or pipe is of no other kind | `walk.rs` | `a_socket_or_pipe_is_no_file_no_folder_and_no_link` (new) | L |
    | A file can be made for its owner alone | `store.rs` | `a_file_can_be_made_that_only_its_owner_can_read` (new) | L |
    | A rename between names of one file does nothing | `fixture.rs` | `a_rename_between_two_names_of_one_file_does_nothing` (new) | L |
    | "trail." is literal only after `\\?\` | `walk.rs`, `fixture.rs` | `a_dot_at_the_end_of_a_name_counts_only_in_the_long_form` (new) | W |
    | Hidden and system files are listed | `walk.rs` | `hidden_and_system_files_are_listed_like_any_other` (new) | W |
    | An open file's listing is old until it is asked | `walk.rs`, `main.rs` | `the_listing_of_an_open_file_is_old_until_the_file_is_asked` (new) | W |
    | A junction is deleted as a folder | `fixture.rs` | `a_junction_is_deleted_as_a_folder_and_its_target_stays` (new) | W |
    | A deleted name is free at once | `fixture.rs` | `a_deleted_name_is_free_at_once_though_the_file_is_still_open` (new) | W |
    | `find` does not enter links | `os_listing.rs`, `decisions.rs` | `find_lists_a_link_and_does_not_enter_it` (new) | L |
    | Its letters, names, times, refusals and escapes | `os_listing.rs` | `find_calls_a_pipe_p_and_a_socket_s`, `find_prints_every_byte_of_a_name_with_printf_p`, `find_prints_the_second_rounded_down_and_then_the_part_after_it`, `find_names_a_folder_it_cannot_list_and_only_then_exits_with_1`, `find_escapes_odd_names_in_its_messages` (new) | L |
    | How `stat` names ext4 | `os_listing.rs`, `decisions.rs` | `stat_calls_ext4_by_the_name_of_ext2_and_ext3` (new) | L |
    | `dir` enters links, `dir /al` lists them, a loop ends | `os_listing.rs`, `decisions.rs`, `fixture.rs` | `dir_enters_links_and_dir_al_lists_them_all`, `dir_walks_a_loop_until_the_path_is_too_long` (new) | W |
    | What `dir` hides, and its exit codes | `os_listing.rs` | `dir_is_silent_about_a_folder_it_cannot_list`, `dir_that_finds_nothing_exits_with_1_and_prints_nothing` (new) | W |
    | `/u`, the long form, long paths, hidden files | `os_listing.rs` | `dir_prints_every_unit_of_a_name_only_with_u`, `dir_sees_into_a_folder_named_with_a_dot_only_in_the_long_form`, `dir_and_dot_net_list_paths_longer_than_260_units`, `dir_and_dot_net_list_hidden_and_system_files` (new) | W |
    | .NET: refusals, links, sizes by path, dots, units | `list.ps1` | `dot_net_throws_for_a_folder_it_cannot_list`, `dot_net_tells_links_from_folders_and_gives_their_target`, `dot_net_gives_the_size_a_file_has_now_when_asked_by_path`, `dot_net_takes_a_dot_at_the_end_literally_only_in_the_long_form`, `dot_net_encoders_replace_a_unit_that_stands_alone` (new) | W |

    Not relied on, and said so in the tests: `a_rename_is_a_pair_with_one_cookie`, `a_rename_onto_a_file_reports_no_delete`, `a_read_that_waits_for_a_rename_gets_both_names`, `a_write_to_an_open_file_can_go_unreported_until_it_is_closed`.
  - **Relied on, not tested**, and what happens if it is false:
    1. A short name set by hand also has the form that `may_be_short` knows. Setting one needs a right that an ordinary user lacks. **If false the index is silently wrong**: a change made through such a name is looked up under a name that is not the real one, nothing is entered, and the old entry stays while the state says `live`. The only one here without a safe outcome; see Notes.
    2. A full watch limit is an error of the call that adds the watch. The limit is 1,048,576 for all programs of the user together, so filling it is not staying in a temp folder. Any error makes the state `degraded`; if there were none, changes in that folder would be missed.
    3. Watch numbers are not used again after two thousand million of them. If they were, an old event would cost a needless look, and an old "watch ended" a new listing of the wrong folder; nothing would be missed (by reading the code).
    4. A listing has every name that did not change: tested, but a test can only find a counterexample, here in 200 listings that met changes. If false, an entry is missing until something happens to it.
    5. Changes by several programs at once: tested with eight threads of one program.
    6. An overflow on Windows never comes as an error code. If it did, `watch` would end with that error.
    7. A rename that replaces the index file also survives a power cut. If not, loading refuses a damaged file.
    8. The memory of an overlapped read is the system's until it has ended (the `SAFETY` comments in `windows_calls.rs`); from the documentation.
    9. File systems other than NTFS and ext4; Windows with `LongPathsEnabled=0` (it is 1 here, and changing it is a system setting); folders on Linux that were set to ignore case.
    10. For the oracle: `/d` keeps `cmd` from running the user's AutoRun and `DIRCMD` is the only variable that changes `dir`; `find` prints b and c for devices, which only root can make. If false, the compare fails loudly.
  - **Claims in `docs/matches.md` now settled**, for the owner to apply:

    | Claim | Test | Result |
    |---|---|---|
    | Decision 8 and F1, order across folders `[to verify]` | `events_arrive_in_order_across_folders`, `changes_between_two_reads_are_kept_in_order_across_folders`, `changes_by_several_threads_at_once_come_in_order_before_a_later_one` | confirmed on both |
    | Decision 5 and F2, Windows reports a hard-link write under one name `[to verify]`, and the other listing stays old | `a_write_through_one_hard_link_is_reported_under_that_name_only`, `every_kind_of_edit_is_reported_under_the_name_used` | confirmed on both |
    | F3 | `a_closed_file_is_reported_after_its_last_write`, `a_look_at_the_last_event_of_a_file_sees_its_final_size_and_time`, `every_kind_of_edit_is_reported_under_the_name_used` | confirmed on both |
    | Decision 2 and F4 | `a_folder_has_a_new_time_when_a_child_comes_or_goes_but_not_when_one_is_edited` | confirmed on both |
    | F5 | the two overflow tests | confirmed. Linux: one event after the last one kept. Windows: a successful read of no bytes. A marker made after that arrives |
    | F6 | `dir_enters_links_and_dir_al_lists_them_all`, `dir_walks_a_loop_until_the_path_is_too_long`, `find_lists_a_link_and_does_not_enter_it` | confirmed |
    | F7 | `dir_is_silent_about_a_folder_it_cannot_list`, `dot_net_throws_for_a_folder_it_cannot_list`, `find_names_a_folder_it_cannot_list_and_only_then_exits_with_1` | confirmed |
    | F8 | `dir_prints_every_unit_of_a_name_only_with_u`, `dir_and_dot_net_list_paths_longer_than_260_units` | confirmed for a root in the `\\?\` form; still only with `LongPathsEnabled=1` |
    | Asking a file for its size refreshes a stale listing `[measured]`; the listing lags for an open file `[measured]` | `the_listing_of_an_open_file_is_old_until_the_file_is_asked` | confirmed |
    | Decision 3, size of a link `[measured]` | `a_link_to_a_folder_is_described_itself_and_not_followed` | confirmed: its target's length on ext4, 0 on NTFS (a junction) |
    | Decision 6, "the change event came only at close" `[measured]` | `a_write_to_an_open_file_can_go_unreported_until_it_is_closed`, `a_look_at_the_last_event_of_a_file_sees_its_final_size_and_time` | **too strong as worded**: true for a plain write that nobody looks at. Setting the length or time, or anyone asking about the file, gets it reported while it is open, and then the closing can be silent. The rule itself holds |

    Not asserted: that plain `/tmp` in the image is overlayfs. The compare refuses anything but ext4.
  - **Fact tests that were weak**, all corrected, none removed. The inotify tests asked for `DELETE_SELF` as well, which the product does not, so the test on deleted folders showed events the product never gets; they use the product's mask now, and it asserts all events and not only the last. The Windows test on access to the root passed whatever was reported as long as names were not empty; it asserts that nothing is reported, and that access was really refused. The one on a deleted root also passed if the deletion failed; it checks the deletion and the error code. The Windows tests waited without end if the system said nothing; they give up after 20 s. Two could leave a folder without access if they failed; a guard gives it back. The Linux test on edits read only the size, and only after closing.
  - **The rule keeps itself:** `cargo test --locked -p xtask --test citations`. The form of a citation is in the rules above.

    ```text
    RED: with the comment // `a_listing_is_always_sorted_by_name` put into walk.rs
    test citations_and_tests_are_told_from_other_text ... ok
    test every_test_that_a_comment_names_exists ... FAILED
    thread 'every_test_that_a_comment_names_exists' panicked at xtask\tests\citations.rs:108:5:
    C:\Code\kojast\xtask\..\crates\kojast\src\walk.rs:15: no test a_listing_is_always_sorted_by_name
    test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

    GREEN: without it
    test citations_and_tests_are_told_from_other_text ... ok
    test every_test_that_a_comment_names_exists ... ok
    test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
    ```
  - **Product faults, both on Linux, found by asking what a root reports about itself:**

    ```text
    1. A folder above the root is renamed: nothing is reported, and the index went on as live.
    RED   a_root_that_moves_with_the_folder_above_it_ends_it_with_an_error
          left: "{\"state\":\"live\",\"pending\":0, ... \"entries\":1, ...}"   right: ""
    2. The root is renamed and another folder takes its name before the program notices: it followed the
       other folder without a word. The test of W4 for this passed only if the program was fast enough:
       run alone 60 times on the unchanged product (c6199e2), it hung in 40.
    RED   a_root_that_was_replaced_before_it_was_noticed_ends_it_with_an_error
          Error: "it does not end"   (the program is stopped with SIGSTOP meanwhile, so every time)
    GREEN both, and all of tests/watch.rs 60 times in a row
    ```

### W6. Measurements to repeat
- **Status:** (a) done; (b) blocked: owner (needs a standard Windows account, which needs admin to create)
- **Do:** (a) walk the whole system drive without admin five times with the W2 walker; record time, entries, refused folders, with machine state. (b) Under a true standard account, test whether catch-up from the unprivileged change-journal call works and compare with a fresh walk.
- **Done when:** raw outputs are in `bench/results/raw/`, and `docs/knowledge.md` section 5d is corrected with run counts and spread.
- **Evidence:** (a), 2026-12-29, system drive, not elevated, on mains. Raw file with machine state: `bench/results/raw/w6a-plain-walk-windows-2026-12-29.log`. The full output, with paths, is only in `private/w6a/`.
  - Commands: `cargo build --locked --release -p kojast`, then `pwsh -File bench/windows/plain_walk.ps1 -Private private/w6a -Report bench/results/raw/w6a-plain-walk-windows-2026-12-29.log`. It runs `target\release\kojast.exe index --root C:\ --index-file FILE` five times and deletes each index file after its run.

    | Run | Wall time | of which until saving began | Entries | Refused folders | Failed entries | Status | Index file, bytes |
    |---|---|---|---|---|---|---|---|
    | 1 (first; cache state unknown) | 44.3 s | 41.7 s | 2,681,476 | 105 | 0 | partial | 471,956,767 |
    | 2 | 23.0 s | 19.1 s | 2,681,480 | 105 | 0 | partial | 471,957,314 |
    | 3 | 21.5 s | 19.7 s | 2,681,482 | 105 | 0 | partial | 471,957,519 |
    | 4 | 19.4 s | 17.7 s | 2,681,484 | 105 | 0 | partial | 471,957,721 |
    | 5 | 20.2 s | 18.4 s | 2,681,487 | 105 | 0 | partial | 471,958,120 |

  - Summary: wall time median 21.5 s, min 19.4, max 44.3, spread (max less min) 24.9 s; entries median 2,681,482, spread 11; refused 105 in every run.
  - "Until saving began" is taken from the creation time of the index file; the program does not print it.
  - Everything's count: skipped. The installed copy has an exclusion list and `es.exe` 1.1.0.9 has no count switch, so there is no simple like-for-like count.

### W7. Continuous integration
- **Status:** done: green on all three systems, red proven. Confirmed after merging: the push of `week-1` at `20b1ec7` was green on Linux, Windows and macOS on its first attempt, https://github.com/shaahink/kojast/actions/runs/52445841400. Two older Linux tests that depended on timing are corrected (below).
- **Do:** on each push: format, lints, tests and one churn seed on Linux and Windows; compile and walk only on macOS.
- **Done when:** a push to `week-1` shows all three green, and a deliberately broken commit shows red.
- **Evidence:** 2026-12-29, public repository https://github.com/shaahink/kojast.
  - Green: https://github.com/shaahink/kojast/actions/runs/52439734439, commit `fb5d7d6`. Windows 86 s, macOS 24 s after 10 min in the queue, Linux 33 s **on its second attempt**; the first was red on a test that depends on timing (below).
  - Red on purpose: https://github.com/shaahink/kojast/actions/runs/52441261183, branch `ci-red-proof`, one commit on top of `fb5d7d6` that makes search case-sensitive. Never to be merged. Linux (34 s) and Windows (71 s) are red in the test step, both on `search_matches_part_of_the_name_in_any_case`, `name_that_is_not_unicode_survives_the_round_trip` and `it_answers_a_line_with_a_line_and_ends_with_its_input`. macOS (28 s) is red in "Search it".
  - **FOR THE OWNER TO CONFIRM: fact test corrected after CI: Server 2025 adds a Modified record after a folder rename; approved overnight by the orchestrator; owner to confirm.** The test is `a_rename_in_a_folder_is_an_old_and_a_new_name`; Windows was red on it alone in https://github.com/shaahink/kojast/actions/runs/52436928363 (two attempts) and https://github.com/shaahink/kojast/actions/runs/52438645664.

    ```text
    SEEN ON THE RUNNER, 3 of 3
      left: [(OldName, "f"), (NewName, "g"), (OldName, "d"), (NewName, "moved"), (Modified, "moved")]
     right: [(OldName, "f"), (NewName, "g"), (OldName, "d"), (NewName, "moved")]
    BEFORE  seen == [Old f, New g, Old d, New moved]
    AFTER   seen == [Old f, New g, Old d, New moved], or the same with exactly one (Modified, "moved") at the end
    ```

  - The product does not depend on that record being absent: `feed/windows.rs` looks at each record by itself (its comment there now mentions the record). No test covered this, so `an_edit_after_a_folder_rename_changes_nothing` was added in `live.rs`. It was seen red with an edit made to read a known folder again: `left: (1, Some(Forget("moved")))  right: (0, None)`.
  - **Two Linux tests depended on timing. In both the test was wrong and the product right; both are corrected, on the orchestrator's decision.** Neither asserts less than before.
    1. `after_an_overflow_the_index_is_read_again_and_right`: red once on the runner, and in 2 of 38 rounds of all `xtask` unit tests in Docker, "nothing was lost", 16,392 events. It made 16,384 events, exactly the limit of the queue, so nothing overflowed if the program read a few before the stop took hold. Now it waits until every thread of the program has stopped, makes twice the limit read from the system, and asserts the loss before it looks at the index.
    2. `a_folder_that_left_the_root_is_no_longer_watched`: red in 3 of the same 38 rounds. A log of every event applied and every status answered, in a copy of the code, shows for each red round 9 events, all of them about the four markers and the move, and both watches given up at the move:

       ```text
       event 3 Name("a", Vanished) | forget "a" | forget "a/b"
       event 4 Name(".kojast-sync-2", Appeared)
       status {"state":"live","pending":0,"marker":".kojast-sync-2","events":4, ...}     <- the test took this count
       event 5 Name(".kojast-sync-2", Edited)                                           <- and this one came after it
       before 4 marker 3 after 9: left 5, right 6
       ```

       The system does not promise that the creation and the closing of a file arrive together. The test now renames each marker and waits for the new name, which only the last event brings, and compares the same counts as before. With a product that keeps the watches of the moved folder it is still red: `left: 167  right: 8`. Nothing in the product relies on the two arriving together (by reading the code: it looks at each event alone), so no fact test was added.
    - CI on the final code: https://github.com/shaahink/kojast/actions/runs/52443563634. Linux 30 s and Windows 79 s green at once; macOS was cancelled by GitHub after 15 min without a runner, before any step, and was green in 35 s when run again.
    - Proof on the final code: 100 rounds of all 39 `xtask` unit tests in Docker, none failed; churn seeds 1 to 10 in Docker, exit 0; the second test 33 times on Windows, none failed.
  - Compare and churn also run when the tests failed, and the job stays red. `cargo test` has `--no-fail-fast`, so one run shows every failure.
  - macOS compiles unchanged, with two warnings about parts of `Event` and `Change` that only a real feed makes.
  - No `allow`, no dependency and no time limit changed. Hosted runners against the local machines: `docs/knowledge.md` section 5i.

### W9. Baseline: Everything's real query time
- **Status:** done, 2026-12-29. Measured through the SDK library already installed with EverythingToolbar (`C:\Program Files\EverythingToolbar\Everything64.dll`); nothing was downloaded, so the SDK download no longer needs approval for this task.
- **Why:** we have never measured Everything's own search time. The only figure is a whole `es.exe` run, 80 to 100 ms, most of it process start. Without the real number, "as fast as Everything" cannot be checked and slowness would be found late.
- **Do:** from one long-lived process, send the standard queries to the installed Everything over its IPC in a loop; ten runs each; record time to first results and to full count. Same queries, sorted by name and by size.
- **Done when:** raw output is in `bench/results/raw/` and the figures are in `docs/knowledge.md` as the numbers to match.
- **Evidence:** 2026-12-29, Everything 1.4.1.1032, 1,169,850 entries indexed, not elevated, on mains. Medians of 10 runs after one warm-up. These are query round trips over IPC from a long-lived client, not engine times.
  - Command: `python bench/windows/everything_ipc.py --report bench/results/raw/w9-everything-ipc-windows-2026-12-29.log`. Raw file with every timing and the machine state: `bench/results/raw/w9-everything-ipc-windows-2026-12-29.log`.
  - An earlier run is kept as `bench/results/raw/w9-everything-ipc-windows-2026-12-29-earlier-run.log`. It was repeated because a light polling loop of ours was probably still running during it. Its header names the main file, where it was first written.

    | Query | Results | Order | First 100, median | Full reply, median |
    |---|---|---|---|---|
    | `kernel32` | 55 | default | 19.4 ms | 20.1 ms |
    | `kernel32` | 55 | name | 17.6 ms | 16.6 ms |
    | `kernel32` | 55 | size, descending | 22.9 ms | 23.0 ms |
    | `e` | 774,627 | default | 13.5 ms | 510.5 ms |
    | `e` | 774,627 | name | 13.9 ms | 511.7 ms |
    | `e` | 774,627 | size, descending | 21.3 ms | 747.5 ms |
    | `test` | 32,011 | default | 24.8 ms | 43.7 ms |
    | `test` | 32,011 | name | 20.8 ms | 41.7 ms |
    | `test` | 32,011 | size, descending | 27.4 ms | 52.4 ms |
    | `ext:dll` | 91,900 | default | 5.9 ms | 62.1 ms |
    | `ext:dll` | 91,900 | name | 5.9 ms | 58.8 ms |
    | `ext:dll` | 91,900 | size, descending | 11.5 ms | 83.5 ms |
    | `startwith:readme` | 2,508 | default | 7.1 ms | 7.3 ms |
    | `startwith:readme` | 2,508 | name | 6.0 ms | 7.2 ms |
    | `startwith:readme` | 2,508 | size, descending | 10.2 ms | 11.5 ms |
    | `*.dll` | 91,900 | default | 6.9 ms | 61.3 ms |
    | `*.dll` | 91,900 | name | 6.7 ms | 65.7 ms |
    | `*.dll` | 91,900 | size, descending | 12.1 ms | 83.0 ms |
    | `regex:^test.*\.py$` | 7,077 | default | 31.4 ms | 34.4 ms |
    | `regex:^test.*\.py$` | 7,077 | name | 35.1 ms | 35.9 ms |
    | `regex:^test.*\.py$` | 7,077 | size, descending | 41.5 ms | 54.8 ms |
    | `windows\system32` | 30,369 | default | 100.7 ms | 117.8 ms |
    | `windows\system32` | 30,369 | name | 101.8 ms | 117.1 ms |
    | `windows\system32` | 30,369 | size, descending | 123.8 ms | 144.7 ms |
    | `zzqqxxyyzz` | 0 | default | 15.8 ms | 15.8 ms |
    | `zzqqxxyyzz` | 0 | name | 15.8 ms | 16.2 ms |
    | `zzqqxxyyzz` | 0 | size, descending | 21.9 ms | 21.6 ms |

  - Cross-check: in all 27 cases (9 queries, 3 orders) the library's total equalled the number of rows `es.exe` printed, on the first attempt, and the first 100 paths were the same in the same order.
  - Fast sort: available for name and for size. "Default" is by name, so those two rows are the same request.
  - The script stops with an error and writes no report when it finds no Everything (tried with an instance name that does not run) or no library.

### W8. Daily use
- **Status:** todo, owner. Starts when W2 is done.
- **Do:** the owner uses `kojast search` on the code folder each day and notes every miss, wrong answer or annoyance under Notes.
- **Done when:** five days of notes exist.

## Owner's requirements to carry forward

Stated by the owner on 2026-12-28. Week one does not deliver these; later phases must.

- **No late surprise on speed.** Week one's naive index is a correctness skeleton and will be slow; do not judge the product by it. The moment the compact index replaces it, compare with Everything on the same tree and the same queries (W9 gives the baseline), for search time and for how it feels while typing. If Kojast is clearly slower and the cause is the design, stop and rethink before building further. Known and accepted: without admin, the first index on Windows is slower than Everything's, which uses a privileged service.
- **Reports are a strength to keep.** Largest files come free from the size order and stay in version one. Largest folders and folder totals are the first addition after the skeleton, measured before the index format is fixed.
- **Git and common conventions**, always as a query-time view that counts what it hides, never by leaving entries out of the index:
  - developers: `.gitignore` and the `.ignore` files used by `fd` and `ripgrep`; knowing where repositories are; "this project" as a scope.
  - everyone: hidden and system attributes on Windows, dot-files on Unix, cache folders marked with `CACHEDIR.TAG`, OS clutter such as `Thumbs.db` and `.DS_Store`, package caches and temp folders.
  - a default view of "my files" for ordinary users and "everything" one switch away.

## End of phase

Week one is complete when W1 to W5 are `done` and W6(a) is recorded. Then the owner decides whether to go on to week two (agent test, measured delta and merge, the first deliberate-breakage suite), using the stop rules in the cold review.

## For the owner after the overnight run of 2026-12-29

W1 to W7 and W9 were run in series overnight by an orchestrating session, one worker per task, each re-verified on Windows and in the Linux container before a squash merge into `week-1`. `main` is untouched. The task branches (`task/w1` to `task/w9`) keep the step-by-step history, including each test committed red before the code. Details are under each task; this is the list of what needs you.

**Decisions**

1. **Approve or change `docs/matches.md`** (W1): ten numbered decisions. W3, W4 and W5 were built on the draft; each decision is one item in `xtask/src/decisions.rs`. Decision 6's reason is worded too strongly (table under W5).
2. **Confirm the corrected fact test** (W7): Windows Server 2025 on GitHub's runner reports a renamed folder as modified as well; Windows 11 here does not. `a_rename_in_a_folder_is_an_old_and_a_new_name` now accepts exactly that one extra record. Approved overnight by the orchestrator after reading that the product looks at each record alone.
3. **Review the three `unsafe` blocks**, all in `crates/kojast/src/feed/windows_calls.rs`: `ReadDirectoryChangesW`, `GetOverlappedResult`, `GetFinalPathNameByHandleW`.
4. **Review `.github/workflows/ci.yml`** and the public repository, https://github.com/shaahink/kojast. The branch `ci-red-proof` holds a deliberately broken commit as the proof of red; delete it when seen.
5. **Merge `week-1` into `main`** when content with the above.
6. **Kojast can make other programs' folder renames fail for a moment on Windows**, because Windows does not rename a folder while something below it is open. The churn driver retries what Windows denies and prints the count, so churn does not show it. Decide whether this is acceptable for the skeleton or the first thing to design out.
7. **The target row added to `docs/knowledge.md` section 5** (W9), "no slower on any standard query" than Everything's round trip: keep or reword.
8. **Stale figures in documents only you edit:** `docs/architecture.md` and `docs/verification.md` still give 149 s for a plain walk of the drive (now a median of 21.5 s, no cold figure), and `docs/verification.md` 3.3 says Everything's time is not separable from client time (W9 gives an upper bound).

**Gotchas**

- **Churn alone is a weak detector of ordering faults.** With the ordering rule broken on purpose it went red in 12 of 30 runs, and almost never for two other deliberate breaks; the unit tests catch all three. The deliberate one-event-in-fifty fault turns 8 to 10 of 10 seeds red.
- **Everything here indexes 1.17 million entries, not the drive's 2.68 million** (exclusion list). Compare on the same tree.
- **A short (8.3) name set by hand could leave the index wrong while it says `live`.** The one untested reliance of that kind; a fallback is proposed under W5, not built.
- **The saved index of the whole drive is 472 MB**: the week-one format is plain JSON.
- **One saved index per user:** indexing a second root replaces the first unless `--index-file` is given. Worth knowing for W8.
- **macOS runners can be short:** one run was cancelled by GitHub after 15 minutes without a runner and passed when run again.
- **Plain `cargo fmt --check` fails**, on `spikes/layout` only; CI and the checks format the two real crates.

**Still open**

- W6(b): needs a true standard Windows account, which needs admin to create.
- W8: five days of your own use; `kojast search` is ready.
- Ten reliances with no fact test, listed under W5.

## Notes and handoff

Each session appends here: date, what was done, what is half-done, anything surprising, any proposed design change.

- 2026-12-29: W7 done on `task/w7`: CI green on Linux, Windows and macOS, and red on the broken commit in `ci-red-proof`. **For the owner to confirm: fact test corrected after CI: Server 2025 adds a Modified record after a folder rename; approved overnight by the orchestrator; owner to confirm.** Before and after are under W7.
  Two older Linux tests that failed now and then are corrected; both were faults of the tests, with the evidence under W7. Nothing half-done. To know when counting events: a sync marker proves that everything before it has arrived, not that its own closing has. No cache is proposed, since the longest job took 105 s.
- 2026-12-29: W9 done: Everything's query round trips over IPC, without any download. First 100 rows by name: `kernel32` 17.6 ms, `e` 13.9 ms, no match 15.8 ms; the slowest is a path term, 101.8 ms. For the owner, not edited: `docs/verification.md` 3.3 says of "Engine time, worst query, 1.1M" that the other tools' figure is "not separable from client time"; there is now an upper bound for Everything, the round trips above. The standard set in its 3.2 also asks for date order, which W9 did not measure.
- 2026-12-29: W6(a) done: five plain walks of the system drive, median 21.5 s, 105 refused folders each time. (b) waits for the owner. No sign of a walker fault.
  Surprises: run 1 took twice as long as the others (44.3 s against 19.4 to 23.0 s), probably because less was in the file cache; not proven, and a walk after a restart was not measured. All five are far below the earlier single run of 149 s with another walker; the reason was not looked into. The refused folders are as many as then, with the same count per top-level folder.
  For the owner, not edited: `docs/architecture.md` ("Windows", plain mode) and `docs/verification.md` (budget "First index, Windows plain, 2.7M") still give 149 s as the evidence. The 60 s budget was met in all five runs, but none is known to be cold and the naive index was saved, not the final format, so this does not settle the budget. The reports and the cold review also argue from 149 s.
- 2026-12-29: W5 done: fact tests for everything the code and `docs/matches.md` rely on, code that names them, and a check that the names exist. Nothing half-done. What cannot be tested here is listed under W5.
  Product changes, both for Linux and each with its test: `watch` now ends with an error when a folder above its root is moved, and when another folder has taken the root's place. Before, it said `live` in the first case and followed the wrong folder in the second. `check_root` compares device and inode number before each answer, and `watch.rs` asks it at every event about the root itself. Between two questions a move of a folder above the root still goes unnoticed, as a moved root does on Windows.
  No contradiction with a rule of `docs/matches.md` or the design. One reason in it is worded too strongly (decision 6, see the table under W5). Two comments of ours were wrong and are corrected: a deleted name can be used again at once on Windows even if the file is still open, and `dir` answers an empty folder with exit code 0, not 1 (so the W3 note below is wrong on that).
  Proposed, not done: a cheap fallback for short names set by hand, the one untested reliance that could make the index silently wrong. When an event gives a name that is not spelled so on the disk, or says that a name went which the index does not have, read its folder again (`Unsure` for the folder). This costs a listing for files that come and go quickly, so measure it first.
  Surprise: the first look at a new folder is itself reported on Windows, once, as a change to it. That may be why most records in the golden recording are modified folders; not looked into further.
- 2026-12-29: W4, Windows half done, so W4 is done: the `ReadDirectoryChangesW` feed, `crates/kojast/src/feed/windows.rs`, with all `unsafe` (three calls) in `feed/windows_calls.rs`. Nothing half-done.
  Changed in the shared core: `Feed::open` also gives the reader; the feed is asked about an empty batch too, which is how Windows says that changes were lost; before each answer it is asked whether the root is still there and can be listed (`check_root`; Linux has nothing to say); an event's name must be spelled exactly as on the disk (`is_spelled_so`; always so on Linux), because after a rename from `a` to `A` Windows still finds `a`; and a root that can be listed again is no longer called unwatched. The ordering rule did not change.
  Choices to know about: a name that looks like a short 8.3 name is replaced by the real one, and where that cannot be told, as after a deletion, the folder it was in is read again with all below it; that is slow if it is the root. A moved root is noticed at the next question and not before. The thread that reads the feed is not stopped when `watch` returns: `kojast watch` ends as a program then, but a program that uses the library keeps that thread and an open folder until the next change below the root. Kojast sometimes makes other programs' folder renames fail for a moment ("Access is denied"), because it has something below open; collecting the names of a folder before looking at each might make that rarer.
  Conflicts with `docs/matches.md`: none that change a rule. It puts short names out of scope, and yet a change made through one had to be handled, since otherwise files with long names go missing from the index. F2 and F3 hold on Windows. Surprise: an overflow is a success with zero bytes, which a loop over the buffer drops without a word. Proposed design change: say in the source contract that names from a feed may be other spellings of a name.
- 2026-12-29: W4, Linux half done: `kojast watch --root DIR` (commands on its input, JSON on its output, index in memory only), the inotify feed, `cargo xtask churn`. Windows half: see the entry above. The rule for the owner to review is the opening comment of `crates/kojast/src/live.rs`. No seed ever went red for a real reason, and no fault was found in W2 or in the compare of W3. One in W3's driver: a second append through another name of a hard-linked file computed the wrong expected size; fixed.
  Choices to know about: an event only makes Kojast look at the disk, so the two halves of a rename are not paired, and renaming or moving a folder lists everything below it again (correct but slow for a big folder). When events are lost the whole root is listed again; old entries stay until the listings correct them, and the state is `behind`, not `live`. A folder that cannot be watched (as when the system's watch limit is reached) makes the state `degraded`, and it never says `live`. If the root goes away, `watch` ends with an error. If the user loses the right to list the root and gets it back, the state stays `degraded` until a restart, since nothing reports it. A size or time changed through one hard link stays old under the other names (decision 5).
  Conflicts with `docs/matches.md`: none found. It does not say what state a root is in when it, or a folder in it, cannot be watched; `degraded` is my reading. Surprise: setting only the modified time of a file is reported by inotify as a write (`MODIFY`), not as an attribute change. For W5: the list of fact tests, and what is relied on without one, is under W4. Proposed design change: put the ordering rule into rule 3 of the source contract in `docs/architecture.md`, and drop `Move` from its events, which this feed did not need.
- 2026-12-29: W3 done on the unapproved W1 draft: `cargo xtask compare ROOT`. Nothing half-done. No product fault found in W2. Each decision has its own item in `xtask/src/decisions.rs`; decision 8 has none, since here the driver stops before the index is taken, and decision 9 is only a test. For W4: `fixture::Driver` makes changes and remembers them, `os_listing::list` lists, `compare::compare` takes the three as data; renames, deletes and closing a held-open file still have to be added to `Driver`. Windows needs PowerShell 7 (`pwsh`); without it the compare fails with exit 3.
  Conflicts with `docs/matches.md`, for the owner: (a) `dir /s /b /a ROOT` as written silently omits everything inside a folder whose name ends in a dot (`trail.\inside`); given the root as `\\?\C:\...` it lists it, so the compare does that. (b) `find -printf %T@` is not a plain decimal before 1970: 1.5 s before 1970 is printed `-2.5000000000`, meaning second -2 plus a half (`stat` and Python say -1.5). The W1 evidence shows this value without remarking on it. The first Linux compare went red on it as a surprise; the fault was in the reader of `find`'s output, now fixed and tested.
  For W5: the tests in `xtask/src/fixture.rs` already assert, on the real tools, F6 and F7 and the first half of F8; not covered is paths over 260 units. `find` names a refused folder exactly only under `LC_ALL=C`. `dir` gives exit 1 and "File Not Found" both for an empty folder and for one it may not list, so its result is always checked against .NET. Proposed design change: none beyond wording (a) and (b).
- 2026-12-29: W2 done: `crates/kojast` with `index` and `search`. Nothing half-done. `kojast search "" --json` is the full dump W3 needs. Choices to know about: one saved index per user, in the cache folder (`--index-file` overrides), so indexing a second root replaces the first; a path that is not Unicode is `{"bytes": [...]}` or `{"units": [...]}` in JSON, any other is a plain string; answers are not capped. An entry whose details could not be read (seen in a folder that can be listed but not entered, which `docs/matches.md` leaves out of scope) is in the `failed` list but not searchable. A file deleted during the walk counts as failed, and a folder deleted during it as refused, so a busy tree will often answer "partial". The walk does not guard against a folder being swapped for a link between being seen and being listed. Surprise: `cargo fmt --check` over the whole workspace was already red because `spikes/layout` was never formatted; left alone, to be formatted or taken out of the workspace. Proposed design change: none.
- 2026-12-28: the cold review cut `aggregate` from version one; the owner wants size reports kept. Largest files are in W2; folder totals follow the skeleton.
- 2026-12-28: W1 page written, `docs/matches.md`; ten decisions wait for the owner, and W3 stays blocked until then. For W3 and W5: `dir /s` alone cannot be the Windows oracle (it follows junctions, hides refused folders, gives no sizes or seconds), so the page adds `dir /al` and a .NET script. Plain `/tmp` in the Docker image is overlayfs, not ext4. For W4: on Windows a move between folders arrived as a delete plus a create, not a rename (seen through .NET's `FileSystemWatcher`), and a write to an open file was reported only at close.
- 2026-12-28: tracker created. No task started. Repository has one commit on `main`; branch `week-1` does not exist yet.
