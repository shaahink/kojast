```
task:     DK-F2
status:   done
gated:    b956c22   red: e030403 (branch `task/dk-f2-red`, pull request 195), hosted run 53164824582, red in `a_line_is_said_while_the_menu_is_open` and `the_icon_goes_while_its_menu_is_open`
gate:     hosted full gate, run 53167787351: windows GREEN, linux GREEN
lines:    product none; window +7 -2 (expected 30), three of them name the module of tests; tests +146; worked about 0:45 from the first build place, half of it waiting for one
closes:   #190
differs:  none
```

**What was done.** `menu` in `desktop/src/platform/tray/windows_calls.rs` kept the lock of the icon's text line while the menu was open. The text is now copied in one statement, and the lock ends with it. Nothing else of the icon's thread changed: it still hands back its window before it asks the shell for anything (`5dfb2d9`).

**The two tests** are in `tray/windows_calls/tests.rs`. They send the hidden window the message of a right click, wait for a window of the class `#32768` of the icon's thread, and do nothing without `KOJAST_HOSTED`. Each has its own `Tray` and limits; they take turns, as a second menu could close the first. What they saw is written past the test runner, so the log of a green run shows that the menu was there. Job `window, windows` of `desktop.yml`:

| | red, `e030403`, run 53164824582 | green, `b956c22`, run 53167252284 |
|---|---|---|
| a line is said, the menu open before and after | not back after 2.0 s | back after 0.2 ms |
| the `Tray` is dropped with the menu open | not back after 5.0 s | back after 6.7 ms |

**`TrackPopupMenu` returns by itself when its window is destroyed under it,** as seen on hosted Windows Server 2025, once: the drop joins the icon's thread, and that thread ends only after the call has returned. So there is no `EndMenu`.

**Every test program ran in the green job:** the unit tests (219 passed), `quit` (holds no test on Windows), `rules` (7), `same_pictures` (1, and 2 that are ignored everywhere), `there_all_day` (1). On the red commit cargo stopped after the unit tests (217 passed, 2 failed), so the others did not run there.

**The other places with a lock on the icon's thread,** by reading; none has the same fault. `notify` holds it while it copies the text and lets go before `Shell_NotifyIconW`. `add`, `TaskbarCreated`, `SAYS` and `WM_DESTROY` take it only through `notify`, and hung only because `menu` had it. `Tray::says` lets go before it posts. `DESK` is a `RefCell` of the one thread: lent out while the menu is open, only read by every handler, emptied after the last message. `tell` holds no lock of the icon's; it sends on a channel without a bound and asks egui for a frame, whose own lock was not read.

**Not checked:** a drop by a thread that has a window itself, as Kojast's has; a restart of the shell while the menu is open; the menu by hand, on Windows 11. `Tray::drop` joins the icon's thread without a limit, which is older than this task: whatever else held that thread would still hold a quit.

## Changelog
- L-DK-F2-1, Fixed: On Windows the window no longer freezes while the menu of the icon beside the clock is open, and the icon's thread ends at once when Kojast quits (#190). The quit of the whole program with the menu open is still to be tried by hand (#178).

## Decisions
none

## Findings
| X-DK-F2-1 | DK-F2 | The test of a quit with the menu open drops the icon from a thread without a window; in Kojast that thread has the main window, and this was not tried | left: the round by hand, `kojast-desktop --quit` with the menu open |
| X-DK-F2-2 | DK-F2 | `chunk-2.md` says that no machine checks that the icon's menu opens; the hosted Windows one does since this task | the next fold |

## Bugs for GitHub
none
