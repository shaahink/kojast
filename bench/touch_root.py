"""
What a touch on the root of a large tree costs a live engine: finding C3 of phase three, old against new.

  python bench/touch_root.py --root DIR --kojast OLD_OR_NEW_PROGRAM [--rounds 5]

Runs on Linux and Windows with the standard library alone. Run it once with each program. On Linux both
times of the root are set. Windows says nothing of that, so there a file `x~1` is made in the root and
deleted, which is what made the engine read everything again. A sync marker is made in the root after it.
All files it makes are removed at the end, also on failure.

For each round it prints: seconds from the touch until the marker has come through the feed and the state
is `live`; events applied; the most folders and batches that were seen waiting; and on Linux how many
folders were watched anew, from the numbers of the watches in /proc, which are never used twice. Each
folder read in depth is watched anew, so for the old program that is the number of folders listed. That the
new one lists only the root is asserted by `a_touch_on_the_root_lists_one_folder` in `lister.rs`.

On Linux the old program gives up the watch of the root, and the marker's event with it. So a marker that
has not come although the state is `live` is made again under a new name.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import time

LIMIT = 600


def last_watch(pid):
    """The highest number of a watch the process has, or None where that cannot be asked."""
    if not sys.platform.startswith("linux"):
        return None
    numbers = [0]
    for name in os.listdir(f"/proc/{pid}/fdinfo"):
        with open(f"/proc/{pid}/fdinfo/{name}") as info:
            numbers += [int(n, 16) for n in re.findall(r"^inotify wd:([0-9a-f]+)", info.read(), re.M)]
    return max(numbers)


def touch(root):
    if os.name == "nt":
        path = os.path.join(root, "x~1")
        open(path, "x").close()
        os.remove(path)
    else:
        os.utime(root)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", required=True)
    parser.add_argument("--kojast", required=True)
    parser.add_argument("--rounds", type=int, default=5)
    options = parser.parse_args()
    root = os.path.abspath(options.root)
    engine = subprocess.Popen([os.path.abspath(options.kojast), "watch", "--root", root], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True, encoding="utf-8")
    markers = []

    def status():
        engine.stdin.write("status\n")
        engine.stdin.flush()
        return json.loads(engine.stdout.readline())

    def marker():
        name = f".kojast-sync-{os.getpid()}-{len(markers)}"
        markers.append(name)
        open(os.path.join(root, name), "x").close()

    def until_live(start):
        """Waits for a marker of this round and `live`. Seconds, the last status, the most waiting."""
        first, most, made = len(markers), 0, time.monotonic()
        marker()
        while time.monotonic() - start < LIMIT:
            now = status()
            most = max(most, now["pending"])
            if now["state"] == "live":
                if now["marker"] in markers[first:]:
                    return time.monotonic() - start, now, most
                if time.monotonic() - made > 0.2:
                    marker()
                    made = time.monotonic()
            time.sleep(0.001)
        raise SystemExit(f"not live after {LIMIT} s: {now['state']}, {now['reasons']}")

    try:
        engine.stdout.readline()
        seconds, now, _ = until_live(time.monotonic())
        print(f"first scan {seconds:.2f} s, {now['entries']} entries")
        for n in range(1, options.rounds + 1):
            events, watch = now["events"], last_watch(engine.pid)
            start = time.monotonic()
            touch(root)
            seconds, now, most = until_live(start)
            anew = "" if watch is None else f", watched anew {last_watch(engine.pid) - watch}"
            print(f"round {n}: live after {seconds * 1000:.1f} ms, events {now['events'] - events}, "
                  f"most waiting {most}{anew}, lost {now['lost']}")
    finally:
        engine.stdin.close()
        engine.wait(timeout=60)
        for name in markers:
            os.remove(os.path.join(root, name))


if __name__ == "__main__":
    main()
