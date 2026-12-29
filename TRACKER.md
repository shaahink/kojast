# Kojast tracker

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
- **Keep raw output.** Measurements go to `bench/results/raw/` as the program printed them, with the command, run count and machine state.
- **Do not edit `docs/`** except to add measured results to `docs/knowledge.md`. Design changes are proposed under Notes here.
- **Stop and ask** when a fact test contradicts the design, a check is red three times for the same reason, or a task has taken twice the effort expected.

## Running on both systems

- **Windows:** natively, from the repository root.
- **Linux:** in Docker, image `ifs-bench:tools`. The repository is mounted read-only and the tests run as an ordinary user (uid 1000), because root can read every folder and the unreadable-folder tests then fail on purpose:
  `docker run --rm -v "C:/Code/kojast:/src:ro" -v ifs-build:/build -v /tmp/kojast ifs-bench:tools bash -c 'install -d -o 1000 -g 1000 /build/kojast-user /tmp/kojast && cd /src && exec setpriv --reuid 1000 --regid 1000 --clear-groups env HOME=/build/kojast-user CARGO_HOME=/build/kojast-user/cargo RUSTUP_HOME=/build/kojast-user/rustup CARGO_TARGET_DIR=/build/kojast-user/target TMPDIR=/tmp/kojast cargo test --locked -p kojast'`
  From Git Bash, prefix with `MSYS_NO_PATHCONV=1`. For the W3 compare, replace the last command with `cargo xtask compare /tmp/kojast/w3`, adding `--with-deliberate-fault` for the faulted one; for the W4 churn, with `cargo xtask churn --seed 1 --ops 200`. For lints, replace the last command with `cargo clippy --locked -p kojast --all-targets -- -D warnings`. Toolchain, crates and build output are kept in the `ifs-build` volume under `kojast-user`; the first run downloads them. `-v /tmp/kojast` gives the fixtures an ext4 volume (`docs/matches.md`, decision 10).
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
- **Status:** todo. Grows alongside W4.
- **Do:** one small test per platform behaviour W2 to W4 rely on. Start with: a recursive Windows watch reports names under a folder the user cannot list; a Linux rename arrives as a paired event; what each feed reports when its buffer overflows.
- **Done when:** every behaviour named in a code comment as relied upon has a fact test, and they pass on the real systems.
- **Evidence:**

### W6. Measurements to repeat
- **Status:** todo. Second part `blocked: owner` (needs a standard Windows account, which needs admin to create).
- **Do:** (a) walk the whole system drive without admin five times with the W2 walker; record time, entries, refused folders, with machine state. (b) Under a true standard account, test whether catch-up from the unprivileged change-journal call works and compare with a fresh walk.
- **Done when:** raw outputs are in `bench/results/raw/`, and `docs/knowledge.md` section 5d is corrected with run counts and spread.
- **Evidence:**

### W7. Continuous integration
- **Status:** `blocked: owner`. Needs a GitHub repository and a decision on public or private.
- **Do:** on each push: format, lints, tests and one churn seed on Linux and Windows; compile and walk only on macOS.
- **Done when:** a push to `week-1` shows all three green, and a deliberately broken commit shows red.
- **Evidence:**

### W9. Baseline: Everything's real query time
- **Status:** todo. The Everything SDK download is `blocked: owner` until approved; no admin needed.
- **Why:** we have never measured Everything's own search time. The only figure is a whole `es.exe` run, 80 to 100 ms, most of it process start. Without the real number, "as fast as Everything" cannot be checked and slowness would be found late.
- **Do:** from one long-lived process, send the standard queries to the installed Everything over its IPC in a loop; ten runs each; record time to first results and to full count. Same queries, sorted by name and by size.
- **Done when:** raw output is in `bench/results/raw/` and the figures are in `docs/knowledge.md` as the numbers to match.
- **Evidence:**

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

## Notes and handoff

Each session appends here: date, what was done, what is half-done, anything surprising, any proposed design change.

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
