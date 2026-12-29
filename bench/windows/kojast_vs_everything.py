"""
Kojast's week-one engine against the running Everything 1.4, in one session on one machine:
query round trips from a long-lived client, counts compared, one-shot commands, how soon a
change on the disk is seen, and memory.

  python bench/windows/kojast_vs_everything.py --root C:\\Code --report bench/results/raw/NAME.log

Needs what everything_ipc.py needs, and target/release/kojast.exe built. No setting of Everything
is changed. It makes and removes small files under eval/results/local/ (git-ignored) and writes
one index file under target/.

The two do not hold the same entries: Everything leaves out the folders on its exclusion list,
Kojast leaves out nothing. So Everything is timed twice, over all it holds and limited to the
root, and the counts are compared after the same exclusions are applied to Kojast's answer.

Kojast is timed on the default request, `search TEXT`: every match is counted and the first rows
are sent, 100 unless the engine's DEFAULT_LIMIT was changed; the limit is read from the answer and
printed. Both of its timings, first byte and whole answer, are of that request, so the row of
Everything to hold beside them is "first 100". (Up to W11 Kojast always sent every match, so older
files' "whole answer" is another figure.) For counts and paths it is asked once per search for all
rows, untimed.

After the questions come one change at a time, a burst of 20,000 files made and removed, and the
one-shot commands. With --bursts N Kojast's burst is run N times in a row, with its memory after each;
without it the report is as it always was. Last, a second `watch` is asked during its first scan. A section that fails says
so in the report, and the exit code is then 1. The client, the burst and the checks are in
../common.py, shared with bench/linux/kojast_engine.py and kojast_whole_drive.py.

The output holds counts and timings only. Names and paths are compared in memory and never
printed; of the exclusion list only its length is.
"""
import argparse
import ctypes
import json
import os
import random
import shutil
import subprocess
import sys
import time
from ctypes import c_size_t, c_uint32, c_uint64, c_void_p

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import everything_ipc as ev  # noqa: E402  It also makes ../common.py importable.
import common  # noqa: E402
from common import BURST, QUERIES, RUNS, Kojast, Failed, classify, require, say, say_feed, section, times_line  # noqa: E402

LOCAL = os.path.join("eval", "results", "local")
ONE_SHOT = ["cargo.toml", "readme"]
kernel32 = ctypes.WinDLL("kernel32")
kernel32.OpenProcess.restype = c_void_p
kernel32.OpenProcess.argtypes = (c_uint32, ctypes.c_int, c_uint32)
kernel32.CloseHandle.argtypes = (c_void_p,)


class Counters(ctypes.Structure):
    _fields_ = [("size", c_uint32), ("faults", c_uint32), ("peak_working_set", c_size_t), ("working_set", c_size_t),
                ("a", c_size_t), ("b", c_size_t), ("c", c_size_t), ("d", c_size_t), ("pagefile", c_size_t),
                ("peak_pagefile", c_size_t), ("private", c_size_t)]


def process_facts(pid):
    """Private memory, working set and its peak in MB, and processor seconds, of one process."""
    handle = kernel32.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
    if not handle:
        return None  # Another account's process, as Everything's service is.
    counters = Counters()
    times = [c_uint64() for _ in range(4)]  # created, ended, in the kernel, in the program; 100 ns each
    ok = kernel32.K32GetProcessMemoryInfo(c_void_p(handle), ctypes.byref(counters), ctypes.sizeof(counters))
    ok = ok and kernel32.GetProcessTimes(c_void_p(handle), *(ctypes.byref(moment) for moment in times))
    kernel32.CloseHandle(handle)
    require(ok, f"process {pid} gave no figures")
    mb = 1024 * 1024
    return {"private": counters.private / mb, "working": counters.working_set / mb,
            "peak": counters.peak_working_set / mb, "cpu": (times[2].value + times[3].value) / 1e7}


def everything_pids():
    listed = subprocess.run(["tasklist", "/FI", "IMAGENAME eq Everything.exe", "/FO", "CSV", "/NH"],
                            capture_output=True, text=True).stdout
    return [int(line.split('","')[1]) for line in listed.splitlines() if line.startswith('"Everything.exe"')]


def memory_line(label, pids):
    facts = [fact for fact in map(process_facts, pids) if fact]
    require(facts, f"no process of {label} can be read")
    total = {key: sum(fact[key] for fact in facts) for key in facts[0]}
    say(f"  {label:<34} private {total['private']:7.1f} MB  working set {total['working']:7.1f} MB  "
        f"peak working set {total['peak']:7.1f} MB  processor {total['cpu']:7.1f} s  ({len(facts)} of {len(pids)} "
        f"processes readable)")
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


def everything_times(library, search, maximum):
    library.query(search, maximum, None)  # warm-up, not counted
    return [library.query(search, maximum, None) for _ in range(RUNS)], library.GetTotResults()


def wall(command, **options):
    begin = time.perf_counter()
    done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, **options)
    return (time.perf_counter() - begin) * 1000, done


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", required=True)
    parser.add_argument("--report", required=True)
    parser.add_argument("--kojast", default=os.path.join("target", "release", "kojast.exe"))
    parser.add_argument("--dll", default=ev.DLL)
    parser.add_argument("--differences", help="also write the paths that only one of the two has to this file; "
                        "they are private, so keep it out of the repository")
    parser.add_argument("--burst", type=int, default=BURST, help="files in the burst; another number is for trying out")
    parser.add_argument("--bursts", type=int, default=1, help="how many times in a row Kojast's burst is run")
    options = parser.parse_args()
    if options.bursts < 1:
        parser.error("--bursts must be at least 1")
    try:
        measure(options)
    except (Failed, OSError, subprocess.TimeoutExpired) as error:
        common.failures.append("the run itself, which stopped here; what is missing below was not measured")
        say()
        say(str(error) if isinstance(error, Failed) else f"FAILED: {type(error).__name__}")
    sys.exit(common.finish(options.report))


def measure(options):
    root = os.path.abspath(options.root)
    require(os.path.isfile(options.kojast), f"{options.kojast} is not built")
    require(os.path.abspath(LOCAL).lower().startswith(root.lower().rstrip("\\") + "\\"),
            f"{LOCAL}, where this script makes its files, is not under the root")
    # Keeps the machine awake while this runs, as a video player does; it ends with the process.
    kernel32.SetThreadExecutionState(0x80000000 | 0x00000001 | 0x00000002)

    library = ev.Everything(options.dll)
    version = [library.GetMajorVersion(), library.GetMinorVersion(), library.GetRevision(), library.GetBuildNumber()]
    library.check("asking for the version")
    require(library.IsDBLoaded(), "Everything has not loaded its index yet")
    patterns = exclusion_patterns()
    excluded = excluded_by(patterns, root)

    say("Kojast (week-one engine) and Everything: the same questions in one session")
    say()
    say("Counts and timings only. No result name or path is in this file.")
    say(f"command         python bench/windows/kojast_vs_everything.py --root {root} --report "
        f"{options.report.replace(chr(92), '/')}{f' --bursts {options.bursts}' if options.bursts > 1 else ''}")
    say()
    say("MACHINE")
    say(f"started         {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    ev.say_state()
    say(f"python          {sys.version.split()[0]}, {time.get_clock_info('perf_counter').implementation}")
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    dirty = subprocess.run(["git", "status", "--porcelain", "--", "crates"], capture_output=True, text=True).stdout
    say(f"kojast          {options.kojast}, {os.path.getsize(options.kojast)} bytes, commit {commit}"
        f"{', crates/ changed since' if dirty.strip() else ', crates/ unchanged'}")
    say(f"everything      {'.'.join(map(str, version))}, {len(patterns)} exclusion patterns (withheld)")
    pids = everything_pids()

    say()
    say("STARTING KOJAST")
    say("`kojast watch --serve` lists the root, then follows its changes. Clock: from starting the program. The system's")
    say("file cache is as it happens to be; nothing was done to empty it.")
    kojast = Kojast(options.kojast, root, serve=True)
    try:
        questions(options, root, library, excluded, pids, kojast)
    finally:
        kojast.stop()

    section("A SEARCH DURING THE FIRST SCAN", lambda: common.ask_during_scan(options.kojast, root))
    say()
    say("MACHINE AFTERWARDS")
    ev.say_state()
    say(f"ended           {time.strftime('%Y-%m-%d %H:%M:%S %z')}")


def questions(options, root, library, excluded, pids, kojast):
    """Everything that is asked of the one `kojast watch` and of the running Everything."""
    status, ready = kojast.wait_until_scanned()
    say(f"  first line (root watched)  {kojast.hello * 1000:.0f} ms")
    say(f"  first scan finished        {ready:.1f} s, state {status['state']}, {status['entries']} entries, "
        f"{status['refused_folders']['count']} folders refused, {status['failed_entries']['count']} entries failed, "
        f"{status['unwatched_folders']['count']} unwatched")
    entries = status["entries"]

    say()
    say("THE FEED'S COUNTS")
    after_scan = say_feed("after the scan", status)

    say()
    say("WHAT EACH HOLDS")
    all_everything = library.total("")
    under_root = library.total(scoped(root, ""))
    say(f"  Kojast, under the root             {entries}")
    say(f"  Everything, all it has indexed     {all_everything}")
    say(f"  Everything, under the root         {under_root}")

    say()
    say("MEMORY before the questions")
    before = {"kojast": memory_line("kojast watch", [kojast.pid]), "everything": memory_line("Everything", pids)}

    say()
    say(f"TIMINGS in milliseconds, {RUNS} runs after one warm-up. * marks a run over 1.5 times the median; it is kept.")
    default_limit = kojast.search("")[0]["limit"]
    sends = f"the first {default_limit} in path order" if default_limit else "all of them, in path order"
    say("Kojast: from writing `search TEXT` to its pipe until the reply's first byte, and until its last. This is the")
    say(f"default request: it counts every match and sends {sends}. Everything: from calling")
    say("Everything_QueryW(wait) until it returns, by name, for the first 100 rows and for all rows; once over all it")
    say("holds, once limited to the root with a path term. Kojast's count is from a request for all rows, not timed.")
    table, counts, apart = [], [], []
    for label, search in QUERIES:
        say()
        say(f"{label} | {search or '(empty)'}")
        answer, size = kojast.search_all(search)  # counted and compared
        rows, kojast_count = answer["results"], answer["total"]
        kept = sum(1 for row in rows if not excluded(row))
        odd = sum(1 for row in rows if not isinstance(row["path"], str))
        odd_kept = sum(1 for row in rows if not isinstance(row["path"], str) and not excluded(row))
        ours = {full_path(root, row["path"]) for row in rows if isinstance(row["path"], str) and not excluded(row)}
        del rows, answer
        answer, default_size = kojast.search(search)  # warm-up of what is timed
        require(answer["limit"] == default_limit, "the default limit changed")
        default_rows = len(answer["results"])
        del answer
        firsts, fulls = [], []
        for _ in range(RUNS):
            reply, first, full = kojast.ask("search " + search)
            require(len(reply) > 0, "empty reply")
            firsts.append(first)
            fulls.append(full)
            del reply
        k_first = times_line("kojast, first byte", firsts)
        k_full = times_line("kojast, whole answer", fulls)
        e_first, total_all = everything_times(library, search, 100)
        e_first = times_line("everything all, first 100", e_first)
        e_full, _ = everything_times(library, search, ev.ALL)
        e_full = times_line("everything all, whole", e_full)
        s_first, total_root = everything_times(library, scoped(root, search), 100)
        s_first = times_line("everything root, first 100", s_first)
        s_full, _ = everything_times(library, scoped(root, search), ev.ALL)
        s_full = times_line("everything root, whole", s_full)
        theirs = {library.path(row).lower() for row in range(library.GetNumResults())}
        only_ours, only_theirs = sorted(ours - theirs), sorted(theirs - ours)
        apart.append((search, kept - odd_kept - len(ours), classify(only_ours), classify(only_theirs)))
        if options.differences:
            with open(options.differences, "a", encoding="utf-8") as file:
                for label, paths in (("only in Kojast", only_ours), ("only in Everything", only_theirs)):
                    file.write(f"{search or '(empty)'}: {label}\n" + "".join(f"  {path}\n" for path in paths))
        del ours, theirs
        say(f"  matches: kojast {kojast_count} (timed: {default_rows} rows, {default_size / 1e3:.1f} kB; all rows: "
            f"{size / 1e6:.2f} MB; {odd} names not Unicode), everything all {total_all}, everything root {total_root}")
        table.append((search, k_first, k_full, e_first, e_full, s_first, s_full, kojast_count, total_all))
        counts.append((search, kojast_count, kept, total_root, *kojast.tidy_counts(search)))

    say()
    say("COUNTS COMPARED under the root")
    say("Kojast's matches, the same after leaving out what Everything's exclusion list leaves out, and Everything's")
    say("matches limited to the root. The last two should be equal if both see the same disk and match alike.")
    say(f"  {'search':<14} {'kojast':>9} {'after exclusions':>17} {'everything':>11}  difference")
    for search, kojast_count, kept, total_root, _, _ in counts:
        say(f"  {search or '(empty)':<14} {kojast_count:>9} {kept:>17} {total_root:>11}  {kept - total_root:+d}")
    say()
    say_tidy_table(counts)

    say()
    say_apart(apart)
    say()
    say("MEMORY after the questions")
    after = {"kojast": memory_line("kojast watch", [kojast.pid]), "everything": memory_line("Everything", pids)}

    questioned = kojast.status()
    say()
    say("THE FEED'S COUNTS")
    say_feed("after the scan", after_scan)
    say_feed("after the questions", questioned, after_scan)

    say()
    say("A CHANGE ON THE DISK, until each has it")
    say("A file with a new name is made under the root, then removed, fifteen times for each program, one program at")
    say("a time, each change after a wait of 0.3 to 1.9 s drawn at random, so that no change keeps step with a")
    say("program that looks at fixed intervals. Everything is asked for the name without pause: its clock stops when")
    say("a search returns the change. Kojast is asked for its status without pause; when that shows an event applied,")
    say("a search for the name follows. If the search agrees, two clocks stop: `index` at the status question, and")
    say("`search` when the search has returned, which is the same finishing line as Everything's and includes the")
    say("time of one search. Milliseconds from just before the change.")
    folder = os.path.join(LOCAL, "live-bench")
    os.makedirs(folder, exist_ok=True)
    time.sleep(3)  # the new folders themselves are changes; let both have them

    def kojast_has(name, wanted, events, begin):
        searched = begin
        while time.perf_counter() - begin < 20:
            status = kojast.status()
            asked = time.perf_counter()
            # Other files change too, so an applied event only says when to search. A file made gives more than
            # one event; should the count stand still, a search every second still ends the wait.
            if status["events"] > events or asked - searched > 1:
                events, searched = status["events"], asked
                if kojast.ask("search " + name)[0].count(b'"kind":') == wanted:
                    return (asked - begin) * 1000, (time.perf_counter() - begin) * 1000
        require(False, "kojast did not have a change within 20 s")

    def everything_has(name, wanted, _, begin):
        while time.perf_counter() - begin < 20:
            library.query(name, 1, None)
            if library.GetTotResults() == wanted:
                return None, (time.perf_counter() - begin) * 1000
        require(False, "Everything did not have a change within 20 s")

    try:
        for label, has in (("kojast", kojast_has), ("everything", everything_has)):
            seen = {"made": ([], []), "removed": ([], [])}
            for round_number in range(15):
                name = f"kojast-live-bench-{label}-{os.getpid()}-{round_number}.tmp"
                path = os.path.join(folder, name)
                for what, wanted in (("made", 1), ("removed", 0)):
                    time.sleep(random.uniform(0.3, 1.9))
                    events = kojast.status()["events"]
                    begin = time.perf_counter()
                    if wanted:
                        with open(path, "wb") as file:
                            file.write(b"x")
                    else:
                        os.remove(path)
                    in_index, in_search = has(name, wanted, events, begin)
                    seen[what][0].append(in_index)
                    seen[what][1].append(in_search)
            for what, (in_index, in_search) in seen.items():
                if label == "kojast":
                    times_line(f"{what}, kojast, index", in_index)
                times_line(f"{what}, {label}, search", in_search)
    finally:
        shutil.rmtree(folder)

    after_bursts = []  # (label, memory, entries)

    def kojast_burst():
        say(f"{options.burst} files are made one after another in a new folder under {LOCAL}, then removed. The")
        say("clock stops when one search answers with the exact count and does not say `behind`. A marker file is made")
        say("last in each half and has to be in that count: changes are reported in order, so nothing before it is still")
        say(f"to come. {common.QUIET} s later the count is asked again and must be the same. The precision is that of one search.")
        if options.bursts > 1:
            say(f"All of this {options.bursts} times in a row, with the same names, to see whether memory grows each time.")
        before = say_feed("before the burst", kojast.status())
        for number in range(1, options.bursts + 1):
            label = "after the burst" if number == 1 else f"after burst {number}"
            common.burst("kojast", os.path.join(LOCAL, "burst-bench"), options.burst, common.look_in(kojast))
            before = say_feed(label, kojast.status(), before)
            after_bursts.append((label, memory_line("kojast watch", [kojast.pid]), before["entries"]))
            if options.bursts > 1:
                say(f"  {label:<22} entries {before['entries']}, private memory {after_bursts[-1][1]['private']:.1f} MB")

    def everything_burst():
        say("The same, with the finishing line of the section on one change: a search that returns the exact count, the")
        say("marker in it. Everything does not say whether it is up to date. `kojast watch` runs beside it and is not asked.")

        def look(text):
            library.query(text, 1, None)
            total = library.GetTotResults()
            return total, os.path.basename(library.path(0)) if total else None, True, None

        common.burst("everything", os.path.join(LOCAL, "burst-bench"), options.burst, look)

    section("A BURST OF CHANGES: Kojast", kojast_burst)
    section("A BURST OF CHANGES: Everything", everything_burst)

    say()
    say("ONE COMMAND AT A TIME")
    say("Wall time of a whole program run, milliseconds, 5 runs each (`kojast index`: 2 runs, in seconds). `kojast index` walks the root and saves a file;")
    say("`kojast search` asks the running engine, the one all the questions above went to, and `es.exe` the running")
    say("Everything. With --index-file, `kojast search` asks no engine: it loads the saved file and searches that.")
    index_file = os.path.join("target", "bench-code.kojast-index")
    runs = []
    for _ in range(2):
        elapsed, done = wall([options.kojast, "index", "--root", root, "--index-file", index_file])
        require(done.returncode == 0, f"kojast index gave exit code {done.returncode}")
        runs.append(elapsed)
    say(f"  kojast index: {' '.join(f'{t / 1000:.1f} s' for t in runs)}; the saved file is "
        f"{os.path.getsize(index_file) / 1e6:.0f} MB")
    for search in ONE_SHOT:
        for label, source in (("engine", ["--root", root]), ("saved file", ["--index-file", index_file])):
            command = [options.kojast, "search", search, *source]
            runs = []
            for _ in range(5):
                elapsed, done = wall(command)
                require(done.returncode == 0, f"kojast search, {label}, gave exit code {done.returncode}")
                runs.append(elapsed)
            times_line(f"kojast, {label}, {search}", runs)
        # Untimed: the command and the engine's own pipe have to agree. A file can come or go between two questions,
        # so the pipe is asked before and after.
        before_it = kojast.search(search)[0]["total"]
        answer = json.loads(wall([options.kojast, "search", search, "--root", root, "--json"])[1].stdout)
        require("scanning" not in answer["reasons"], "the command had an answer from the first scan")
        require(answer["total"] in (before_it, kojast.search(search)[0]["total"]),
                "the command and the engine's own pipe differ in the count")
        for label, text in (("es.exe", [search]), ("es.exe, root", [scoped(root, search)])):
            runs = []
            for _ in range(5):
                elapsed, done = wall(["es.exe", *text])
                require(done.returncode == 0, "es.exe failed")
                runs.append(elapsed)
            times_line(f"{label} {search}", runs)
    os.remove(index_file)

    say()
    say("MEMORY at the end")
    end = {"kojast": memory_line("kojast watch", [kojast.pid]), "everything": memory_line("Everything", pids)}
    kojast.close()

    say()
    say("SUMMARY, medians in milliseconds")
    say(f"Kojast holds {entries} entries; Everything {all_everything}, of which {under_root} under the root.")
    say("Kojast's two timings are of the default request, which counts every match and sends "
        f"{sends}; beside it stands Everything's first 100.")
    say(f"{'search':<14} {'kojast':>9} {'kojast':>9} | {'ev. all':>9} {'ev. all':>9} | {'ev. root':>9} {'ev. root':>9} | "
        f"{'kojast':>8} {'ev. all':>8}")
    say(f"{'':<14} {'1st byte':>9} {'whole':>9} | {'first 100':>9} {'whole':>9} | {'first 100':>9} {'whole':>9} | "
        f"{'matches':>8} {'matches':>8}")
    for search, k_first, k_full, e_first, e_full, s_first, s_full, kojast_count, total_all in table:
        say(f"{search or '(empty)':<14} {k_first:>9.1f} {k_full:>9.1f} | {e_first:>9.1f} {e_full:>9.1f} | "
            f"{s_first:>9.1f} {s_full:>9.1f} | {kojast_count:>8} {total_all:>8}")
    say()
    say("Memory, private MB: kojast watch "
        f"{before['kojast']['private']:.0f} after the scan, {after['kojast']['private']:.0f} after the questions, "
        f"{end['kojast']['private']:.0f} at the end, peak working set {end['kojast']['peak']:.0f}; "
        f"Everything {before['everything']['private']:.0f}, {after['everything']['private']:.0f}, "
        f"{end['everything']['private']:.0f}.")
    say(f"Per entry held: kojast {before['kojast']['private'] * 1048576 / entries:.0f} bytes, "
        f"Everything {before['everything']['private'] * 1048576 / all_everything:.0f} bytes.")
    moments = [("after the scan", before["kojast"], entries),
               ("after the questions", after["kojast"], questioned["entries"]), *after_bursts]
    say("Kojast per entry held, private bytes: " + ", ".join(
        f"{memory['private'] * 1048576 / held:.0f} {label} ({held} entries)" for label, memory, held in moments) + ".")


if __name__ == "__main__":
    main()
