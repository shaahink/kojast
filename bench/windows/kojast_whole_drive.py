"""
One run of `kojast watch` on a whole drive, as an ordinary user: how long the first scan takes, what
it holds and what it was refused, its memory, the feed's counts, and one search without a match.

  python bench/windows/kojast_whole_drive.py --root C:\\ --report bench/results/raw/NAME.log

Runs on mains only. If the scan is not over after --minutes, the engine is stopped and the report has
what it said last; the exit code is then 1. Nothing is made or changed on the drive but the report.
The output holds counts and timings only; no path and no name.
"""
import argparse
import ctypes
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import everything_ipc as ev  # noqa: E402  It also makes ../common.py importable.
import common  # noqa: E402
from common import RUNS, Kojast, claims, require, say, say_feed, section, times_line  # noqa: E402
from kojast_vs_everything import memory_line  # noqa: E402

NOTHING = "zzqqxxyyzz"


def on_mains():
    state = (ctypes.c_ubyte * 12)()
    require(ctypes.windll.kernel32.GetSystemPowerStatus(state), "the power state cannot be read")
    return state[0] == 1  # ACLineStatus


def scan(options):
    say("Clock: from starting the program. The system's file cache is as it happens to be.")
    with Kojast(options.kojast, options.root, options.minutes * 60 + 120) as kojast:
        say(f"  first line (root watched)  {kojast.hello * 1000:.0f} ms")
        next_line = 0
        while True:
            status = kojast.status()
            now = time.perf_counter() - kojast.began
            is_over = status["state"] != "scanning" and status["pending"] == 0
            if now >= next_line or is_over:
                say(f"  {now:6.1f} s  {claims(status)}, {status['entries']} entries")
                next_line = now + 15
            if is_over:
                break
            if now > options.minutes * 60:
                say(f"  stopped: {status['refused_folders']['count']} folders refused, "
                    f"{status['failed_entries']['count']} entries failed")
                say_feed("until then", status)
                memory_line("kojast watch", [kojast.pid])
                require(False, f"the first scan was not over after {options.minutes} minutes")
            time.sleep(0.5)
        say(f"  first scan finished        {now:.1f} s, {status['entries']} entries, "
            f"{status['refused_folders']['count']} folders refused, {status['failed_entries']['count']} entries failed, "
            f"{status['unwatched_folders']['count']} unwatched")
        after_scan = say_feed("after the scan", status)
        memory = memory_line("kojast watch", [kojast.pid])
        say(f"  per entry held             {memory['private'] * 1048576 / status['entries']:.0f} bytes, private memory")

        say()
        say(f"A SEARCH WITH NO MATCH, whole answer in milliseconds, {RUNS} runs after one warm-up")
        answer, size = kojast.search(NOTHING)
        require(answer["total"] == 0, "the name that should not exist does")
        times_line(f"kojast, {NOTHING}", [kojast.ask("search " + NOTHING)[2] for _ in range(RUNS)])
        say(f"  the answer has {size / 1e3:.1f} kB, which names a few of the refused folders, and says {claims(answer)}")
        say_feed("after the searches", kojast.status(), after_scan)
        memory_line("kojast watch", [kojast.pid])
        kojast.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", required=True)
    parser.add_argument("--report", required=True)
    parser.add_argument("--minutes", type=float, default=15)
    parser.add_argument("--kojast", default=os.path.join("target", "release", "kojast.exe"))
    options = parser.parse_args()
    require(on_mains(), "this machine is on battery")
    require(os.path.isfile(options.kojast), f"{options.kojast} is not built")
    # Keeps the machine awake while this runs; it ends with the process.
    ctypes.windll.kernel32.SetThreadExecutionState(0x80000000 | 0x00000001)
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()

    say("Kojast on a whole drive")
    say()
    say("Counts and timings only. No name or path is in this file.")
    say(f"command         python bench/windows/kojast_whole_drive.py --root {options.root} --report "
        f"{options.report.replace(chr(92), '/')}")
    say(f"kojast          {options.kojast}, commit {commit}")
    say(f"started         {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    ev.say_state()
    section("THE FIRST SCAN", lambda: scan(options))
    say()
    say("MACHINE AFTERWARDS")
    ev.say_state()
    section("POWER AT THE END", lambda: (require(on_mains(), "the machine went on battery"), say("  mains")))
    say(f"ended           {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    sys.exit(common.finish(options.report))


if __name__ == "__main__":
    main()
