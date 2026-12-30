"""
One or two builds of Kojast on a folder or a whole drive, and beside them the running Everything 1.4, in one session:
scans, bursts of changes, a loss of events, one command at a time, searches in turn, and memory. Started by
tools/measure.ps1, which checks the machine and says what the builds are; what is measured of Kojast is in
../session.py, shared with ../linux/kojast_engine.py.

With --everything it needs what everything_ipc.py needs. No setting of Everything is changed. The two do not hold the
same entries: Everything leaves out the folders on its exclusion list, Kojast leaves out nothing. So Everything is timed
twice, over all it holds and limited to the root, and the counts are compared after the same exclusions are applied to
Kojast's answer.

The log and the record hold counts and timings only. Names and paths are compared in memory and never written; of the
exclusion list only its length is.
"""
import argparse
import contextlib
import ctypes
import glob
import os
import platform
import subprocess
import sys
import time
from ctypes import c_size_t, c_uint32, c_uint64, c_void_p

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import everything_ipc as ev  # noqa: E402  It also makes ../common.py importable.
import common  # noqa: E402
import session  # noqa: E402
from common import QUERIES, classify, record, require, say, section  # noqa: E402

kernel32 = ctypes.WinDLL("kernel32")
kernel32.OpenProcess.restype = c_void_p
kernel32.OpenProcess.argtypes = (c_uint32, ctypes.c_int, c_uint32)
kernel32.CloseHandle.argtypes = (c_void_p,)
ntdll = ctypes.WinDLL("ntdll")
ntdll.NtSuspendProcess.argtypes = ntdll.NtResumeProcess.argtypes = (c_void_p,)


class Counters(ctypes.Structure):
    _fields_ = [("size", c_uint32), ("faults", c_uint32), ("peak_working_set", c_size_t), ("working_set", c_size_t),
                ("a", c_size_t), ("b", c_size_t), ("c", c_size_t), ("d", c_size_t), ("pagefile", c_size_t),
                ("peak_pagefile", c_size_t), ("private", c_size_t)]


def process_facts(pid):
    """Private memory, working set and its peak in bytes, and processor seconds, of one process."""
    handle = kernel32.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
    if not handle:
        return None  # Another account's process, as Everything's service is.
    counters = Counters()
    times = [c_uint64() for _ in range(4)]  # created, ended, in the kernel, in the program; 100 ns each
    ok = kernel32.K32GetProcessMemoryInfo(c_void_p(handle), ctypes.byref(counters), ctypes.sizeof(counters))
    ok = ok and kernel32.GetProcessTimes(c_void_p(handle), *(ctypes.byref(moment) for moment in times))
    kernel32.CloseHandle(handle)
    require(ok, f"process {pid} gave no figures")
    return {"private": counters.private, "working": counters.working_set, "peak": counters.peak_working_set,
            "cpu": (times[2].value + times[3].value) / 1e7}


def memory_of(pid):
    facts = process_facts(pid)
    require(facts, "the engine's memory cannot be read")
    return {"held": facts["private"], "resident": facts["working"], "peak": facts["peak"]}


@contextlib.contextmanager
def suspended(pid):
    """The process does not run in here. It goes on at the end, whatever happens. Needs no elevation for one's own."""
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


def everything_pids():
    listed = subprocess.run(["tasklist", "/FI", "IMAGENAME eq Everything.exe", "/FO", "CSV", "/NH"],
                            capture_output=True, text=True).stdout
    return [int(line.split('","')[1]) for line in listed.splitlines() if line.startswith('"Everything.exe"')]


def memory_line(label, pids):
    facts = [fact for fact in map(process_facts, pids) if fact]
    require(facts, f"no process of {label} can be read")
    total = {key: sum(fact[key] for fact in facts) for key in facts[0]}
    private, working, peak = (total[key] / 1048576 for key in ("private", "working", "peak"))
    say(f"  {label:<34} private {private:7.1f} MiB  working set {working:7.1f} MiB  peak working set {peak:7.1f} MiB  "
        f"processor {total['cpu']:7.1f} s  ({len(facts)} of {len(pids)} processes readable)")
    return total


def excluded_by(patterns, root):
    """A test for a row of Kojast's answer: would Everything's exclusion list leave it out?
    A pattern is a folder, with * for any text; what is in such a folder is left out with it."""
    inside, below = [], []
    for pattern in patterns:
        pattern = pattern.lower().rstrip("\\")
        if pattern.startswith("*"):
            require("*" not in pattern[1:] and "?" not in pattern, "an exclusion pattern this script cannot apply")
            inside.append(pattern[1:] + "\\")
        else:
            require("*" not in pattern and "?" not in pattern, "an exclusion pattern this script cannot apply")
            below.append(pattern + "\\")
    prefix = root.lower().rstrip("\\") + "\\"

    def excluded(row):
        path = row["path"]
        if not isinstance(path, str):
            return False  # A name that is not Unicode; none is expected, and it is counted.
        folder = prefix + path.lower()
        if row["kind"] == "file" or row["kind"] == "other":
            folder = folder[: folder.rfind("\\")]
        folder += "\\"
        return any(part in folder for part in inside) or any(folder.startswith(part) for part in below)

    return excluded


def exclusion_patterns():
    path = os.path.join(os.environ["APPDATA"], "Everything", "Everything.ini")
    with open(path, encoding="utf-8-sig") as file:
        settings = dict(line.rstrip("\n").split("=", 1) for line in file if "=" in line)
    require(settings.get("exclude_list_enabled") == "1", "Everything's exclusion list is off; the script expects it on")
    for key in ("exclude_files", "include_only_files"):
        require(not settings.get(key), f"Everything's {key} is set, which this script does not apply")
    listed = settings.get("exclude_folders", "")
    return [item.strip('"').replace("\\\\", "\\") for item in listed.split('","') if item.strip('"')]


def full_path(root, path):
    return (root if path == "" else root.rstrip("\\") + "\\" + path).lower()


def scoped(root, search):
    return f'"{root.rstrip(chr(92))}{chr(92)}" {search}'.strip()


def say_tidy_table(counts):
    say("KOJAST'S VIEW `tidy` beside the exclusion list")
    say("The view hides what tools make, by rules of its own; the list is what this machine's owner chose. So the")
    say("first count and the other two need not be equal. `hidden` is what the view hid; with the first count it makes")
    say("all of Kojast's matches, unless the disk changed between the two questions.")
    say(f"  {'search':<14} {'kojast, tidy':>12} {'after exclusions':>17} {'everything':>11} {'hidden':>9}")
    for search, _, kept, total_root, tidy, hidden in counts:
        say(f"  {search or '(empty)':<14} {tidy:>12} {kept:>17} {total_root:>11} {hidden:>9}")


def say_apart(apart):
    """What only one of the two has, path by path."""
    _, _, *empty = apart[-1]
    say("The empty search path by path, case ignored; the two answers are a few seconds apart:")
    for label, counts in zip(("only in Kojast", "only in Everything"), empty):
        say(f"  {label:<20} {counts['paths']:>6}, of which on the disk now {counts['there']}, of those folders "
            f"{counts['folders']}, files with more than one name (hard links) {counts['linked']}")
    say()
    say("EVERY SEARCH PATH BY PATH, as the empty one above. Equal counts can hide one path missing on each side; this")
    say("cannot. `disk`: on the disk when looked at, a few seconds later; `folders` and `links` (files with more than one")
    say("name) are among those. `joined`: paths of Kojast that differ from another one only in case.")
    say(f"  {'':<14} {'only in Kojast':^31} | {'only in Everything':^31} |")
    heads = f"{'paths':>7} {'disk':>7} {'folders':>7} {'links':>7}"
    say(f"  {'search':<14} {heads} | {heads} | joined")
    for search, joined, *sides in apart:
        shown = " | ".join(" ".join(f"{side[key]:>7}" for key in ("paths", "there", "folders", "linked"))
                           for side in sides)
        say(f"  {search or '(empty)':<14} {shown} | {joined:>6}")


FAIRNESS = [
    "Kojast is asked over the standard input of the script's own child, Everything over its library's connection",
    "the time to connect is in neither figure; what the library sets up for each question is in Everything's",
    "the 100 rows are sorted by path in Kojast and by name in Everything",
    "Everything is always asked first, before the builds",
    "Everything leaves out what is on its exclusion list and Kojast nothing, so the two hold different entries; "
    "`everything` is over all it holds, `everything_root` limited to the root",
]


def es_program():
    """Chocolatey puts a program in the path that only starts the real one, which takes longer than the search."""
    real = glob.glob(os.path.join(os.environ.get("ChocolateyInstall", "?"), "lib", "*", "tools", "es.exe"))
    return real[0] if real else "es.exe"


class Reference:
    """The running Everything."""

    def __init__(self, dll, root, scratch):
        self.root = root
        self.library = library = ev.Everything(dll)
        version = [library.GetMajorVersion(), library.GetMinorVersion(), library.GetRevision(), library.GetBuildNumber()]
        library.check("asking for the version")
        require(library.IsDBLoaded(), "Everything has not loaded its index yet")
        self.version = ".".join(map(str, version))
        self.patterns = exclusion_patterns()
        inside = os.path.relpath(os.path.join(scratch, "file"), root)
        require(not excluded_by(self.patterns, root)({"path": inside, "kind": "file"}),
                "Everything's exclusion list hides the scratch folder, so it would never see a burst there")

    def describe(self):
        library = self.library
        held, under_root = library.total(""), library.total(scoped(self.root, ""))
        pids = everything_pids()
        read = [pid for pid in pids if process_facts(pid)]
        common.subjects["everything"] = {"version": self.version, "entries": held, "entries_root": under_root,
                                         "memory_kind": "private_bytes", "processes": len(pids),
                                         "processes_read": len(read)}
        say(f"  {self.version}, {held} entries, {under_root} of them under the root, {len(self.patterns)} exclusion "
            "patterns (withheld)")
        # It has run for days: neither a figure after a scan nor a peak of this session.
        memory = memory_line("Everything", pids)
        record("memory_now", "everything", "bytes", memory["private"])
        record("memory_now_per_entry", "everything", "bytes_per_entry", memory["private"] / held)
        record("peak_resident_lifetime", "everything", "bytes", memory["peak"])

    def ask(self, search, by_size):
        """The first 100 rows, over all it holds."""
        return self.library.query(search, 100, ev.SIZE_DESCENDING if by_size else None)

    def ask_root(self, search, _):
        return self.library.query(scoped(self.root, search), 100, None)

    def look(self, text):
        """For `common.burst`. Everything does not say whether it is up to date."""
        self.library.query(text, 1, None)
        total = self.library.GetTotResults()
        return total, os.path.basename(self.library.path(0)) if total else None, True, None

    def count(self, kojast):
        """How much each matches over all it holds. No path is read, and nothing is left out for the exclusion list."""
        say(f"  {'search':<14} {'kojast':>9} {'everything':>11}  difference")
        for _, search in QUERIES:
            name = session.name_of(search)
            ours, theirs = kojast.search(search)[0]["total"], self.library.total(search)
            say(f"  {search or '(empty)':<14} {ours:>9} {theirs:>11}  {ours - theirs:+d}")
            record("matches_" + name, "everything", "count", theirs)
            record("matches_difference_all_" + name, "new", "count", ours - theirs)

    def compare(self, kojast):
        """Every search path by path against the new build."""
        excluded = excluded_by(self.patterns, self.root)
        counts, apart = [], []
        for _, search in QUERIES:
            answer, _ = kojast.search_all(search)
            rows = [row for row in answer["results"] if not excluded(row)]
            ours = {full_path(self.root, row["path"]) for row in rows if isinstance(row["path"], str)}
            odd = sum(1 for row in rows if not isinstance(row["path"], str))
            self.library.query(scoped(self.root, search), ev.ALL, None)
            theirs = {self.library.path(row).lower() for row in range(self.library.GetNumResults())}
            apart.append((search, len(rows) - odd - len(ours), classify(ours - theirs), classify(theirs - ours)))
            difference = len(rows) - len(theirs)
            record("matches_difference_" + session.name_of(search), "new", "count", difference)
            if ours != theirs:
                # Everything matches é with e unless told not to; Kojast does not.
                words = search.lower().split()
                accents = sum(not all(word in os.path.basename(path) for word in words) for path in theirs - ours)
                say(f"  {search or '(empty)'}: {difference:+d} in Kojast; only in Kojast {len(ours - theirs)}, only in "
                    f"Everything {len(theirs - ours)}, of which {accents} do not have the letters asked for as typed")
            counts.append((search, answer["total"], len(rows), len(theirs), *kojast.tidy_counts(search)))
            record("matches_" + session.name_of(search), "everything_root", "count", len(theirs))
            del answer, rows, ours, theirs
        say("Kojast's matches, the same after leaving out what Everything's exclusion list leaves out, and Everything's")
        say("matches limited to the root. The last two should be equal if both see the same disk and match alike.")
        say(f"  {'search':<14} {'kojast':>9} {'after exclusions':>17} {'everything':>11}  difference")
        for search, count, kept, total_root, _, _ in counts:
            say(f"  {search or '(empty)':<14} {count:>9} {kept:>17} {total_root:>11}  {kept - total_root:+d}")
        say()
        say_tidy_table(counts)
        say()
        say_apart(apart)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    session.add_options(parser)
    parser.add_argument("--everything", action="store_true", help="ask the running Everything too")
    parser.add_argument("--dll", default=ev.DLL)
    options = parser.parse_args()
    root, scratch = os.path.abspath(options.root), os.path.abspath(options.scratch)
    with common.refusing():
        work = prepare(options, root, scratch)
    common.measure(work)


def prepare(options, root, scratch):
    """Checks what can be checked before anything is measured, and returns the work."""
    require(scratch.lower().startswith(root.lower().rstrip("\\") + "\\"), "the scratch folder is not under the root")
    builds = session.builds(options)
    reference = Reference(options.dll, root, scratch) if options.everything else None
    tools = {"python": sys.version.split()[0], "windows": platform.version(), **({"everything": reference.version} if reference else {})}
    common.begin("windows", options.results, "Kojast" + " and Everything" * bool(reference), tree=common.public(root),
                 tools=tools, burst=options.burst, recovery=options.recovery,
                 bursts=options.bursts)
    for label in builds:
        common.subjects[label]["memory_kind"] = "private_bytes"
    if reference:
        es = es_program()
        common.run["fairness"] = FAIRNESS + (
            ["one_command: the es.exe of the path, which may be a launcher that adds its own time"] if es == "es.exe" else [])
    # Keeps the machine awake while this runs, as a video player does; it ends with the process.
    kernel32.SetThreadExecutionState(0x80000000 | 0x00000001 | 0x00000002)

    def work():
        ev.say_state()
        os.makedirs(scratch, exist_ok=True)
        others = {"everything": reference.ask, "everything_root": reference.ask_root} if reference else None
        looks = {"everything": reference.look} if reference else None
        commands = {"everything": [es, "-n", "100", session.ONE_SHOT]} if reference else None
        whole = session.Session(builds, root, scratch, memory_of, suspended, options, others, looks,
                                commands=commands)
        if reference:
            section("EVERYTHING", reference.describe)

        def compare(kojast):
            section("MATCHES, each over all it holds", lambda: reference.count(kojast))
            if whole.full:  # On a whole drive every row of every search would be some gigabytes.
                section("COUNTS AND PATHS COMPARED", lambda: reference.compare(kojast))

        whole.run(compare if reference else None)
        say()
        say("MACHINE AFTERWARDS")
        ev.say_state()

    return work


if __name__ == "__main__":
    main()
