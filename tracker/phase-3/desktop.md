# The desktop window

Branch `task/desktop`. Nothing under `crates/` or `xtask/` is changed, and the product's lock file is as it was.

**The renderer was changed, and why.** The toolkit stays egui. It is no longer drawn through OpenGL by `eframe` but on the processor by `egui_cpu` 0.1.0 (MIT or Apache-2.0), in a window of winit. Measured: with OpenGL the window held 64 MB of its own before it showed a row, most of it the graphics driver and its shader compiler inside the process (X81); the owner judges a window by its memory over a long run. The risk taken: `egui_cpu` is a young crate at its first version, a fork of `egui_software_backend`. Going back is one file, `desktop/src/main.rs`, and the trait's two functions in `window.rs` (K151).

**Built.** `desktop/`, a workspace of its own with the product's lints (K150), 9 crates named and each given its reason in `Cargo.toml`, no GPL. A search box over a live engine; a table that lays out only the rows in view; words as "and", phrases, the engine's two orders, `All` and `Tidy` with the hidden count, the first 200 rows and more as one scrolls (K153); orders the engine lacks only over every match, else a line that says why not (K154); open, show in folder, copy path, name or folder. It finds an engine that serves the folder or starts its own, which ends with it (K152). The state of the index, its reasons as sentences, the three lists of problems, entries, events lost and recovered, the length of the first scan, memory and processor of both processes, and the timing of each search in its parts, each with its source on hover (K156). Designed and pictured: no folder, a wrong option, a folder that does not exist, the first scan, behind after losses, live and partial, an engine that ended, a root that went away, no engine serving, a text the engine takes as plain letters, no match. `spikes/ui` is removed (K159).

**How it was checked.** 84 tests in `desktop/` (`cargo test`), `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean. Behaviour came test-first; each pair is a red commit, which was run and failed, and the commit that passes: `4a9eaf2`/`ca9e072` what the window decides, `1345556`/`ee76277` the thread that asks, against a made-up engine and the real library, `b17c168`/`dd200e6` the sentences, `2e8e690`/`7fe49fe` the pace of frames, `cd582ec`/`06f8689` attention, `3eb9467`/`cb8ba65` the folder shown, `bc08b21`/`dfb53af` a list of the first scan (X82), `5739503`/`ce43b90` reasons, `1c6be6e`/`8055d72` an order not given, `cd95c3b`/`12a91a3` the widths (X86), `742004e` and the next commit the options, and four pairs for the script player. Run for real on Windows, release builds of this branch, by scripts the window plays itself (K158): `C:\Code` (708,000 entries) and `C:\` (2.81 million) from a cold start, an 11-minute soak on `C:\`, and each designed state on made-up trees. The pictures show the owner's file names and are outside the repository.

**Figures**, Windows, one evening, other work on the machine. "Before" is the try-out window, built from `spikes/ui` before it was removed.

| | Before, `C:\Code` | Now, `C:\Code` | Now, `C:\` |
|---|---|---|---|
| Window at its start: its own, in real memory | 64 MB, 119 MB | 10.3 MB, 28 MB | 10.3 MB, 28 MB |
| After the first answer | 67 MB, 124 MB | 11.2 MB, 29 MB | 12.5 MB, 32 MB |
| With the index loaded, 110 s, nothing pressed | 107 MB, 168 MB, still rising | 11.3 MB, 29 MB | |
| After the soak: 9,307 searches, 680 loads of more rows, 11 min | not driven | | 15.7 MB, 33.5 MB; 15.2 to 16.1 MB from minute 3 on |
| Processor, nothing pressed, index still | | 0.16% of one | |
| Processor, nothing pressed, engine applying events | 6.3% of one | 1.1% of one | |
| Key to screen, first 200 rows: median, 95th of 100, slowest | not measured (X85) | 11.8, 19.9, 20.7 ms (36) | 8.9, 21.6, 36.5 ms (31); soak 11.7, 41.6, 982 ms (9,078) |
| Engine's round trip for those: median, slowest | | 2.5, 7.8 ms | 4.0, 25.7 ms; soak 4.2, 575 ms |
| Engine: first scan; its own memory; bytes an entry | | 4.95 s; 59 MB; 84 | 18.9 to 71 s (X84); 244 MB; 90 |

The soak typed four searches and an empty box in turn, with page keys, the wheel, Ctrl+End, three orders and both views, without pause; memory and processor time were read from outside, by the process's id. The slowest figures of the soak fall in the minutes when the engine had lost events and listed the drive again (X84); the window showed "Catching up" with the count of losses throughout.

**Not done, or not verified.**

- Linux: `cargo check --locked` of `desktop/` passes in the image `ifs-bench:tools`, as the gate's user and with nothing installed (58.6 s). It was not linked, its tests were not run there, and no window was opened: the image has no display. The parts for Linux (memory from `/proc`, `xdg-open`) are code that was read, not run.
- Nothing was clicked or typed by a person: the session was locked. Opening a file, showing it in its folder and the clipboard are code and a picture of the menu, not seen to work. A real hand on the keyboard may find what a script cannot.
- "An answer too large" (the engine's 32 MiB) could not be reached on these trees through the window, which asks for at most 100,000 rows; the state is covered by a test with a made-up engine.
- No figure beside Everything's window, and none of the try-out window's time from key to rows (X85). The light colours follow the system and were not pictured.
- Not built: a way to change keys or the size of text, columns that can be hidden, a list of folders used before, more than one root, keeping the name's share of the width between runs. A served engine's memory and the length of its first scan are not known to the window (`desktop/README.md`, what the window lacks from the engine).
- The window learns that its engine has ended when it next asks: at once on a key, else within 2 s in front, 10 s behind other windows, 30 s when nothing of it is seen. Until then the last state stays on the screen (X87).
- The quick gate on Windows was red once on this branch: the rule on paths below a home folder named the Linux example of the two READMEs. Corrected, and run again: the result is in the report.
- The findings of this task: X80 to X87.
