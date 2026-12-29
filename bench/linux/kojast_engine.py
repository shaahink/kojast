"""
Measures `kojast watch` inside the container; started by kojast_engine.sh, which says how the folders
are mounted. The searches, the burst and the checks are those of the Windows script (../common.py).
Counts and timings only: no name or path from the corpus is printed.
"""
import argparse
import contextlib
import os
import platform
import signal
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import common  # noqa: E402
from common import BURST, QUERIES, RUNS, Kojast, claims, require, say, say_feed, section, times_line  # noqa: E402

ROOT = "/watched"
INOTIFY = "/proc/sys/fs/inotify/"
NAMESPACE_LIMIT = "/proc/sys/user/max_inotify_watches"


def number(path):
    with open(path, encoding="ascii") as file:
        return int(file.read())


def memory_line(label, kojast, entries):
    with open(f"/proc/{kojast.pid}/status", encoding="ascii") as file:
        fields = dict(line.split(":", 1) for line in file)
    kb = {key: int(fields[key].split()[0]) for key in ("RssAnon", "VmRSS", "VmHWM")}
    say(f"  {label:<22} anonymous {kb['RssAnon'] / 1024:7.1f} MB  resident {kb['VmRSS'] / 1024:7.1f} MB  "
        f"peak resident {kb['VmHWM'] / 1024:7.1f} MB; {kb['RssAnon'] * 1024 / entries:.0f} bytes per entry, anonymous "
        f"({entries} entries)")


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


def say_scan(kojast, status, seconds):
    say(f"  first line (root watched)  {kojast.hello * 1000:.0f} ms")
    say(f"  first scan finished        {seconds:.1f} s, state {status['state']}, {status['entries']} entries, "
        f"{status['refused_folders']['count']} folders refused, {status['failed_entries']['count']} entries failed, "
        f"{status['unwatched_folders']['count']} unwatched")


def warm_up(options):
    say("Two runs of `kojast index` on the same root bring the tree into the file cache, then a rest. The first")
    say("shows a colder cache, how cold is not known. Seconds.")
    times = []
    for _ in range(2):
        begin = time.perf_counter()
        done = subprocess.run([options.kojast, "index", "--root", ROOT, "--index-file", "/tmp/warm-up.kojast-index"],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        times.append(time.perf_counter() - begin)
        require(done.returncode == 0, f"kojast index gave exit code {done.returncode}")
    os.remove("/tmp/warm-up.kojast-index")
    say(f"  kojast index: {' '.join(f'{t:.1f}' for t in times)}; then {options.rest} s of rest")
    time.sleep(options.rest)


def searches(kojast, truth):
    say(f"Milliseconds, {RUNS} runs after one warm-up. * marks a run over 1.5 times the median; it is kept. From writing")
    say("`search TEXT` to its pipe until the reply's last byte: the default request, every match counted, 100 rows sent.")
    say("`by hand`: how many names match in a walk of the tree by this script. The corpus is read-only: they must be equal.")
    wrong = []
    for _, search in QUERIES:
        total = kojast.search(search)[0]["total"]
        times_line(search or "(empty)", [kojast.ask("search " + search)[2] for _ in range(RUNS)])
        say(f"  {'':<26} matches {total}, by hand {truth[search]}")
        if total != truth[search]:
            wrong.append(search or "(empty)")
    require(not wrong, f"counts differ for {', '.join(wrong)}")


def whole(options):
    section("WARM-UP", lambda: warm_up(options))
    say()
    say("THE TREE, walked by this script")
    entries, folders, truth = walk()
    say(f"  {entries} entries, {folders} folders with the root")

    say()
    say("THE FIRST SCAN in `kojast watch`. Clock: from starting the program.")
    with Kojast(options.kojast, ROOT) as kojast:
        status, seconds = kojast.wait_until_scanned()
        say_scan(kojast, status, seconds)
        require(status["entries"] == entries, f"the index has {status['entries']} entries, the tree {entries}")
        say(f"  watches held {watches_held(kojast.pid)}, for {folders} folders; {claims(status)}")
        after_scan = say_feed("after the scan", status)
        memory_line("after the scan", kojast, status["entries"])

        section("SEARCHES", lambda: searches(kojast, truth))
        questioned = say_feed("after the questions", kojast.status(), after_scan)
        memory_line("after the questions", kojast, questioned["entries"])

        def the_burst():
            say(f"{options.burst} files are made one after another in a new folder in the writable volume beside the corpus,")
            say("then removed. The clock stops when one search answers with the exact count and does not say `behind`. A")
            say("marker file is made last in each half and has to be in that count.")
            common.burst("kojast", os.path.join(ROOT, "burst", "bench"), options.burst, common.look_in(kojast))

        section("A BURST OF CHANGES", the_burst)
        burst = say_feed("after the burst", kojast.status(), questioned)
        memory_line("after the burst", kojast, burst["entries"])
        kojast.close()
    section("A SEARCH DURING THE FIRST SCAN", lambda: common.ask_during_scan(options.kojast, ROOT))


def too_few_watches(options):
    say(f"The limit of this user namespace is set to {options.low_limit}; it counts beside the system's own.")
    with open(NAMESPACE_LIMIT, "w", encoding="ascii") as file:
        file.write(str(options.low_limit))
    require(number(NAMESPACE_LIMIT) == options.low_limit, "the limit was not taken")
    entries, folders, _ = walk()
    say(f"  {folders} folders with the root")
    with Kojast(options.kojast, ROOT) as kojast:
        status, seconds = kojast.wait_until_scanned(every=2)
        say_scan(kojast, status, seconds)
        held, unwatched = watches_held(kojast.pid), status["unwatched_folders"]["count"]
        say(f"  watches held {held}, folders unwatched {unwatched}, together {held + unwatched}")
        say_feed("after the scan", status)
        answer, size = kojast.search("zzqqxxyyzz")
        say(f"  a search with no match says {claims(answer)}")
        say(f"  that answer has {size / 1e3:.1f} kB; it counts every unwatched folder and names a few")
        times_line("no match, whole answer", [kojast.ask("search zzqqxxyyzz")[2] for _ in range(RUNS)])
        every = kojast.status(every_problem=True)["unwatched_folders"]
        require(len(every["first"]) == every["count"], "not every unwatched folder was named when asked for")
        reasons = sorted({problem["error"] for problem in every["first"]})
        say(f"  reasons given for the unwatched folders: {'; '.join(reasons)}")
        memory_line("after the scan", kojast, status["entries"])
        require(status["entries"] == entries, f"the index has {status['entries']} entries, the tree {entries}")
        require(held == options.low_limit and held + unwatched == folders, "watched and unwatched are not all folders")
        require(answer["status"] == "partial" and "degraded" in answer["reasons"], "the answer does not say `degraded`")
        kojast.close()


def state_of(pid):
    with open(f"/proc/{pid}/status", encoding="ascii") as file:
        return next(line.split()[1] for line in file if line.startswith("State:"))


@contextlib.contextmanager
def held(pid):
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


def recovery(options):
    common.say_recovery("the writable volume beside the corpus", options.burst)
    with Kojast(options.kojast, ROOT) as kojast:
        status, seconds = kojast.wait_until_scanned(every=common.LOOK_EVERY)
        say_scan(kojast, status, seconds)
        common.recovery(kojast, os.path.join(ROOT, "burst", "recovery-bench"), options.burst, held,
                        lambda label, entries: memory_line(label, kojast, entries))
        kojast.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--kojast", required=True)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--rest", type=int, default=0)
    parser.add_argument("--burst", type=int, default=BURST)
    parser.add_argument("--low-limit", type=int, help="only the scan with this many watches allowed")
    parser.add_argument("--recovery", action="store_true", help="only the recovery after lost events")
    options = parser.parse_args()
    say("Kojast's engine on Linux" + (", WITH TOO FEW WATCHES ALLOWED" if options.low_limit else ""))
    say("Counts and timings only. No name or path from the corpus is in this file.")
    say(f"started         {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    say(f"system          kernel {platform.release()}, {os.cpu_count()} processors, user {os.getuid()}"
        f"{' of a namespace of its own, an ordinary user outside it' if options.low_limit else ''}")
    say(f"kojast          release build, {os.path.getsize(options.kojast)} bytes, commit {options.commit}")
    say(f"inotify         watches {number(INOTIFY + 'max_user_watches')}, waiting events "
        f"{number(INOTIFY + 'max_queued_events')}; of this user namespace, watches {number(NAMESPACE_LIMIT)}")
    if options.low_limit:
        section("TOO FEW WATCHES", lambda: too_few_watches(options))
    elif options.recovery:
        section("WARM-UP", lambda: warm_up(options))
        section("RECOVERY AFTER LOST EVENTS", lambda: recovery(options))
    else:
        section("THE WHOLE RUN", lambda: whole(options))
    say(f"ended           {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    sys.exit(common.finish())


if __name__ == "__main__":
    main()
