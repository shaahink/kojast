"""
How long `kojast watch` takes to be right again after the system's feed of changes has lost events,
which it answers by listing the whole root anew.

  python bench/windows/kojast_recovery.py --root C:\\Code --report bench/results/raw/NAME.log

Needs target/release/kojast.exe built. The loss is forced: the engine's process is suspended with
NtSuspendProcess, which needs no elevation for a process of one's own, while files are made in a new
folder under eval/results/local/ (git-ignored, and it has to be under the root). That folder is removed
and the engine stopped at the end, also on failure. If nothing was lost, or the index does not become
right, the report says so and the exit code is 1. What is done and checked is `recovery` in ../common.py,
shared with bench/linux/kojast_engine.py.

The output holds counts and timings only; no path but the root and the script's own folder.
"""
import argparse
import contextlib
import ctypes
import os
import subprocess
import sys
import time
from ctypes import c_void_p

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import everything_ipc as ev  # noqa: E402  It also makes ../common.py importable.
import common  # noqa: E402
from common import BURST, Kojast, require, say, section  # noqa: E402
from kojast_vs_everything import LOCAL, kernel32, memory_line, process_facts  # noqa: E402

ntdll = ctypes.WinDLL("ntdll")
ntdll.NtSuspendProcess.argtypes = ntdll.NtResumeProcess.argtypes = (c_void_p,)


@contextlib.contextmanager
def held(pid):
    """The process does not run in here. It goes on at the end, whatever happens."""
    handle = kernel32.OpenProcess(0x0800, False, pid)  # PROCESS_SUSPEND_RESUME
    require(handle, "the engine cannot be opened to suspend it")
    try:
        require(ntdll.NtSuspendProcess(handle) == 0, "the engine could not be suspended")
        try:
            time.sleep(0.1)  # what its threads were in the middle of is over then
            worked = process_facts(pid)["cpu"]
            yield
            require(process_facts(pid)["cpu"] == worked, "the engine used the processor while it was suspended")
        finally:
            require(ntdll.NtResumeProcess(handle) == 0, "the engine could not be resumed")
    finally:
        kernel32.CloseHandle(handle)


def recover(options, root):
    common.say_recovery(LOCAL, options.burst)
    with Kojast(options.kojast, root) as kojast:
        status, seconds = kojast.wait_until_scanned(every=common.LOOK_EVERY)
        say(f"  first scan, to compare {seconds:.2f} s from starting the program, state {status['state']}, "
            f"{status['entries']} entries, {status['refused_folders']['count']} folders refused")

        def memory(label, entries):
            say(f"  {label:<22} entries {entries}")
            memory_line("kojast watch", [kojast.pid])

        common.recovery(kojast, os.path.join(LOCAL, "recovery-bench"), options.burst, held, memory)
        kojast.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", required=True)
    parser.add_argument("--report", required=True)
    parser.add_argument("--burst", type=int, default=BURST, help="files made while the engine is held")
    parser.add_argument("--kojast", default=os.path.join("target", "release", "kojast.exe"))
    options = parser.parse_args()
    root = os.path.abspath(options.root)
    require(os.path.isfile(options.kojast), f"{options.kojast} is not built")
    require(os.path.abspath(LOCAL).lower().startswith((root.rstrip("\\") + "\\").lower())
            or os.path.abspath(LOCAL).lower() == root.lower(),
            f"{LOCAL}, where this script makes its files, is not under the root")
    # Keeps the machine awake while this runs; it ends with the process.
    kernel32.SetThreadExecutionState(0x80000000 | 0x00000001)
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    dirty = subprocess.run(["git", "status", "--porcelain", "--", "crates"], capture_output=True, text=True).stdout

    say("Kojast after a loss of events")
    say()
    say("Counts and timings only. No name or path from below the root is in this file.")
    say(f"command         python bench/windows/kojast_recovery.py --root {root} --report "
        f"{options.report.replace(chr(92), '/')}{f' --burst {options.burst}' if options.burst != BURST else ''}")
    say(f"kojast          {options.kojast}, {os.path.getsize(options.kojast)} bytes, commit {commit}"
        f"{', crates/ changed since' if dirty.strip() else ', crates/ unchanged'}")
    say(f"started         {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    ev.say_state()
    section("RECOVERY AFTER LOST EVENTS", lambda: recover(options, root))
    say()
    say(f"ended           {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    sys.exit(common.finish(options.report))


if __name__ == "__main__":
    main()
