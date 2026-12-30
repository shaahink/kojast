"""
One or two builds of `kojast watch` on the corpus volume (1.15 million entries, ext4), inside the container and as an
ordinary user. Started by tools/measure.ps1, which says how the folders are mounted; what is measured is in
../session.py, shared with ../windows/kojast_vs_everything.py. The corpus is mounted read-only at /watched/corpus. The
bursts go to an empty volume beside it, /watched/burst, and /watched is the root that is watched.

With --low-limit only the engine's behaviour with a watch limit far too low is measured. The limit is set in a user
namespace of its own, which needs no root and no capability, but the container's system-call filter and its cover over
/proc/sys have to be off for that run. Nothing changes outside that namespace.

Counts and timings only: no name or path from the corpus is written.
"""
import argparse
import contextlib
import os
import platform
import signal
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import common  # noqa: E402
import session  # noqa: E402
from common import QUERIES, RUNS, Kojast, claims, record, require, say, say_feed, section, times_line  # noqa: E402

ROOT = "/watched"
INOTIFY = "/proc/sys/fs/inotify/"
NAMESPACE_LIMIT = "/proc/sys/user/max_inotify_watches"


def number(path):
    with open(path, encoding="ascii") as file:
        return int(file.read())


def fields_of(path):
    """The lines `name: number kB` of a file under /proc, in bytes."""
    with open(path, encoding="ascii") as file:
        rows = [line.replace(":", " ").split() for line in file]
    return {row[0]: int(row[1]) * 1024 for row in rows if row[-1:] == ["kB"]}


def memory_of(pid):
    """What the kernel holds for the watches is in none of these."""
    fields = fields_of(f"/proc/{pid}/status")
    return {"held": fields["RssAnon"], "resident": fields["VmRSS"], "peak": fields["VmHWM"]}


def watches_held(pid):
    held = 0
    for name in os.listdir(f"/proc/{pid}/fdinfo"):
        with open(f"/proc/{pid}/fdinfo/{name}", encoding="ascii") as file:
            held += sum(line.startswith("inotify wd:") for line in file)
    return held


def walk():
    """The tree as the system lists it: how many entries, how many folders with the root, and for each search how
    many names match by this script's own reading of the rule."""
    parts = {search: search.lower().split() for _, search in QUERIES}
    counts = dict.fromkeys(parts, 0)
    entries, folders = 0, 1

    def fail(error):
        raise error

    for _, below, files in os.walk(ROOT, onerror=fail):
        folders += len(below)
        for name in below + files:
            entries += 1
            name = name.lower()
            for search, words in parts.items():
                counts[search] += all(word in name for word in words)
    return entries, folders, counts


def too_few_watches(options):
    say(f"The limit of this user namespace is set to {options.low_limit}; it counts beside the system's own.")
    with open(NAMESPACE_LIMIT, "w", encoding="ascii") as file:
        file.write(str(options.low_limit))
    require(number(NAMESPACE_LIMIT) == options.low_limit, "the limit was not taken")
    entries, folders, _ = walk()
    say(f"  {folders} folders with the root")
    with Kojast(options.new, ROOT) as kojast:
        status, seconds = kojast.wait_until_scanned(every=2)
        say(f"  first scan {seconds:.1f} s, state {status['state']}, {status['entries']} entries")
        common.subjects["new"]["entries"] = status["entries"]
        held, unwatched = watches_held(kojast.pid), status["unwatched_folders"]["count"]
        say(f"  watches held {held}, folders unwatched {unwatched}, together {held + unwatched}")
        say_feed("after the scan", status)
        answer, size = kojast.search("zzqqxxyyzz")
        say(f"  a search with no match says {claims(answer)}")
        say(f"  that answer has {size / 1e3:.1f} kB; it counts every unwatched folder and names a few")
        times = [kojast.ask("search zzqqxxyyzz")[2] for _ in range(RUNS)]
        times_line("no match, whole answer", times)
        record("search_no_match", "new", "ms", times)
        record("folders_unwatched", "new", "count", unwatched)
        every = kojast.status(every_problem=True)["unwatched_folders"]
        require(len(every["first"]) == every["count"], "not every unwatched folder was named when asked for")
        reasons = sorted({problem["error"] for problem in every["first"]})
        say(f"  reasons given for the unwatched folders: {'; '.join(reasons)}")
        require(status["entries"] == entries, f"the index has {status['entries']} entries, the tree {entries}")
        require(held == options.low_limit and held + unwatched == folders, "watched and unwatched are not all folders")
        require(answer["status"] == "partial" and "degraded" in answer["reasons"], "the answer does not say `degraded`")
        kojast.close()


def state_of(pid):
    with open(f"/proc/{pid}/status", encoding="ascii") as file:
        return next(line.split()[1] for line in file if line.startswith("State:"))


@contextlib.contextmanager
def suspended(pid):
    """The engine does not run in here: SIGSTOP, and SIGCONT at the end, whatever happens."""
    os.kill(pid, signal.SIGSTOP)
    try:
        began = time.perf_counter()
        while state_of(pid) != "T":
            require(time.perf_counter() - began < 10, "the engine did not stop")
        yield
        require(state_of(pid) == "T", "the engine was not stopped all the time")
    finally:
        os.kill(pid, signal.SIGCONT)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    session.add_options(parser)
    parser.add_argument("--low-limit", type=int, help="only a scan with this many watches allowed")
    options = parser.parse_args()
    with common.refusing():
        require(options.root == ROOT, f"the root is {ROOT}")
        builds = session.builds(options)
        # The machine's memory was read outside; here it is that of the machine the container runs on.
        memory = fields_of("/proc/meminfo")
        common.begin("linux", options.results, "Kojast on Linux",
                     tools={"python": platform.python_version(), "kernel": platform.release()},
                     free_memory=memory["MemAvailable"], burst=options.burst, recovery=options.recovery,
                     bursts=options.bursts)
    common.run["machine"]["memory"] = memory["MemTotal"]
    for label in builds:
        common.subjects[label]["memory_kind"] = "rss_anon"
    say(f"system          kernel {platform.release()}, {os.cpu_count()} processors, user {os.getuid()}"
        f"{' of a namespace of its own, an ordinary user outside it' if options.low_limit else ''}")
    say(f"inotify         watches {number(INOTIFY + 'max_user_watches')}, waiting events "
        f"{number(INOTIFY + 'max_queued_events')}; of this user namespace, watches {number(NAMESPACE_LIMIT)}")

    def whole():
        os.makedirs(options.scratch, exist_ok=True)
        entries, folders, truth = walk()
        say(f"the tree        {entries} entries, {folders} folders with the root, walked by this script")
        session.Session(builds, ROOT, options.scratch, memory_of, suspended, options, truth=truth).run()

    common.measure((lambda: section("TOO FEW WATCHES", lambda: too_few_watches(options))) if options.low_limit else whole)


if __name__ == "__main__":
    main()
