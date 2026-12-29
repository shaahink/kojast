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

The output holds counts and timings only. Names and paths are compared in memory and never
printed; of the exclusion list only its length is.
"""
import argparse
import ctypes
import os
import random
import statistics
import subprocess
import sys
import tempfile
import time
from ctypes import c_size_t, c_uint32, c_uint64, c_void_p

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import everything_ipc as ev  # noqa: E402
from everything_ipc import require, say  # noqa: E402

RUNS = 10
QUERIES = [
    ("selective name", "cargo.toml"),
    ("common word", "readme"),
    ("same, other case", "README"),
    ("common word", "test"),
    ("word", "index"),
    ("ending, rare", ".rs"),
    ("ending, common", ".json"),
    ("two letters", "co"),
    ("single letter", "e"),
    ("two words", "package json"),
    ("no match", "zzqqxxyyzz"),
    ("everything", ""),
]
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


class Kojast:
    """`kojast watch`: a line in, a line out."""

    def __init__(self, program, root):
        self.errors = tempfile.TemporaryFile()
        self.began = time.perf_counter()
        # A reader with a large buffer: read in small pieces, a large answer takes several times as long to
        # arrive as the engine takes to write it.
        self.process = subprocess.Popen([program, "watch", "--root", root], stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=self.errors, bufsize=1 << 20)
        self.pid = self.process.pid
        hello, _, _ = self.ask(None)
        require(b'"watching"' in hello, f"kojast watch said {hello[:80]!r}")
        self.hello = time.perf_counter() - self.began

    def ask(self, line):
        """Returns the reply, and milliseconds to its first byte and to its end."""
        begin = time.perf_counter_ns()
        if line is not None:
            self.process.stdin.write(line.encode("utf-8") + b"\n")
            self.process.stdin.flush()
        self.process.stdout.peek(1)  # waits for the first byte
        first = time.perf_counter_ns()
        reply = self.process.stdout.readline()
        end = time.perf_counter_ns()
        if not reply.endswith(b"\n"):
            self.errors.seek(0)
            require(False, f"kojast watch ended: {self.errors.read().decode(errors='replace').strip()}")
        return reply, (first - begin) / 1e6, (end - begin) / 1e6

    def search(self, line):
        """The answer to a request that searches, checked, and its size in bytes."""
        reply = self.ask(line)[0]
        answer = ev.json.loads(reply)
        require("results" in answer, f"kojast watch answered a search with {str(answer.get('error'))[:200]}")
        # A reason such as `denied` or `behind` may stand on a real disk; an unfinished scan would make every
        # count meaningless, and an answer without the field is not the shape this script reads.
        require("scanning" not in answer["reasons"], "an answer was given during the first scan")
        rows, total, limit = len(answer["results"]), answer["total"], answer["limit"]
        require(rows == (min(total, limit) if limit else total) and answer["truncated"] == (rows < total),
                f"an answer with {rows} rows, limit {limit}, says total {total}, truncated {answer['truncated']}")
        return answer, len(reply)

    def search_all(self, search):
        """The answer with every match."""
        answer, size = self.search(ev.json.dumps({"search": search, "limit": 0, "view": "all"}))
        require(not answer["truncated"], "an answer to a request for all rows was cut")
        require(answer["hidden"] == 0, "an answer to a request for all rows left out what its view hides")
        return answer, size

    def tidy_counts(self, search):
        """How many matches the view `tidy` shows and how many it hides. All rows are sent, untimed."""
        answer, _ = self.search(ev.json.dumps({"search": search, "limit": 0, "view": "tidy"}))
        require(answer["view"] == "tidy", f"asked for the view tidy, the answer is of {str(answer['view'])[:20]}")
        return answer["total"], answer["hidden"]

    def status(self):
        return ev.json.loads(self.ask("status")[0])

    def close(self):
        self.process.stdin.close()
        self.process.wait(timeout=60)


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


def times_line(label, times):
    median = statistics.median(times)
    shown = " ".join(f"{t:.1f}{'*' if t > 1.5 * median else ''}" for t in times)
    say(f"  {label:<26} median {median:8.1f}  min {min(times):8.1f}  max {max(times):8.1f}   runs {shown}")
    return median


def say_tidy_table(counts):
    say("KOJAST'S VIEW `tidy` beside the exclusion list")
    say("The view hides what tools make, by rules of its own; the list is what this machine's owner chose. So the")
    say("first count and the other two need not be equal. `hidden` is what the view hid; with the first count it makes")
    say("all of Kojast's matches, unless the disk changed between the two questions.")
    say(f"  {'search':<14} {'kojast, tidy':>12} {'after exclusions':>17} {'everything':>11} {'hidden':>9}")
    for search, _, kept, total_root, tidy, hidden in counts:
        say(f"  {search or '(empty)':<14} {tidy:>12} {kept:>17} {total_root:>11} {hidden:>9}")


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
    options = parser.parse_args()
    root = os.path.abspath(options.root)
    require(os.path.isfile(options.kojast), f"{options.kojast} is not built")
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
        f"{options.report.replace(chr(92), '/')}")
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
    say("`kojast watch` lists the root, then follows its changes. Clock: from starting the program. The system's")
    say("file cache is as it happens to be; nothing was done to empty it.")
    kojast = Kojast(options.kojast, root)
    while True:
        status = kojast.status()
        if status["state"] != "scanning" and status["pending"] == 0:
            break
        time.sleep(0.25)
    ready = time.perf_counter() - kojast.began
    say(f"  first line (root watched)  {kojast.hello * 1000:.0f} ms")
    say(f"  first scan finished        {ready:.1f} s, state {status['state']}, {status['entries']} entries, "
        f"{status['refused']} folders refused, {status['failed']} entries failed, {len(status['unwatched'])} unwatched")
    entries = status["entries"]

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
    default_limit = kojast.search("search")[0]["limit"]
    sends = f"the first {default_limit} in path order" if default_limit else "all of them, in path order"
    say("Kojast: from writing `search TEXT` to its pipe until the reply's first byte, and until its last. This is the")
    say(f"default request: it counts every match and sends {sends}. Everything: from calling")
    say("Everything_QueryW(wait) until it returns, by name, for the first 100 rows and for all rows; once over all it")
    say("holds, once limited to the root with a path term. Kojast's count is from a request for all rows, not timed.")
    table, counts = [], []
    for label, search in QUERIES:
        say()
        say(f"{label} | {search or '(empty)'}")
        answer, size = kojast.search_all(search)  # counted and compared
        rows, kojast_count = answer["results"], answer["total"]
        kept = sum(1 for row in rows if not excluded(row))
        odd = sum(1 for row in rows if not isinstance(row["path"], str))
        if search == "":
            ours = {full_path(root, row["path"]) for row in rows if isinstance(row["path"], str) and not excluded(row)}
        del rows, answer
        answer, default_size = kojast.search("search " + search)  # warm-up of what is timed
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
        if search == "":
            theirs = {library.path(row).lower() for row in range(library.GetNumResults())}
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
    say("The empty search path by path, case ignored; the two answers are a few seconds apart:")
    for label, paths in (("only in Kojast", sorted(ours - theirs)), ("only in Everything", sorted(theirs - ours))):
        there = [path for path in paths if os.path.lexists(path)]
        folders = sum(1 for path in there if os.path.isdir(path))
        linked = sum(1 for path in there if os.stat(path, follow_symlinks=False).st_nlink > 1)
        say(f"  {label:<20} {len(paths):>6}, of which on the disk now {len(there)}, of those folders {folders}, "
            f"files with more than one name (hard links) {linked}")
        if options.differences:
            with open(options.differences, "a", encoding="utf-8") as file:
                file.write(f"{label}\n" + "".join(f"  {path}\n" for path in paths))
    say()
    say("MEMORY after the questions")
    after = {"kojast": memory_line("kojast watch", [kojast.pid]), "everything": memory_line("Everything", pids)}

    say()
    say("A CHANGE ON THE DISK, until each has it")
    say("A file with a new name is made under the root, then removed, fifteen times for each program, one program at")
    say("a time, each change after a wait of 0.3 to 1.9 s drawn at random, so that no change keeps step with a")
    say("program that looks at fixed intervals. Everything is asked for the name without pause: its clock stops when")
    say("a search returns the change. Kojast is asked for its status without pause; when that shows an event applied,")
    say("a search for the name follows. If the search agrees, two clocks stop: `index` at the status question, and")
    say("`search` when the search has returned, which is the same finishing line as Everything's and includes the")
    say("time of one search. Milliseconds from just before the change.")
    folder = os.path.join("eval", "results", "local", "live-bench")
    made = []
    probe = folder
    while probe and not os.path.isdir(probe):
        made.append(probe)
        probe = os.path.dirname(probe)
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
    for path in made:  # only the folders this run made, the deepest first
        os.rmdir(path)

    say()
    say("ONE COMMAND AT A TIME")
    say("Wall time of a whole program run, milliseconds, 5 runs each (`kojast index`: 2 runs, in seconds). `kojast index` walks the root and saves a file;")
    say("`kojast search` loads that file and searches it; `es.exe` asks the running Everything.")
    index_file = os.path.join("target", "bench-code.kojast-index")
    runs = []
    for _ in range(2):
        elapsed, done = wall([options.kojast, "index", "--root", root, "--index-file", index_file])
        require(done.returncode == 0, f"kojast index failed: {done.stderr.decode(errors='replace')[:300]}")
        runs.append(elapsed)
    say(f"  kojast index: {' '.join(f'{t / 1000:.1f} s' for t in runs)}; the saved file is "
        f"{os.path.getsize(index_file) / 1e6:.0f} MB")
    for search in ONE_SHOT:
        runs = []
        for _ in range(5):
            elapsed, done = wall([options.kojast, "search", search, "--index-file", index_file])
            require(done.returncode == 0, f"kojast search failed: {done.stderr.decode(errors='replace')[:300]}")
            runs.append(elapsed)
        times_line(f"kojast search {search}", runs)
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
    say()
    say("MACHINE AFTERWARDS")
    ev.say_state()
    say(f"ended           {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    with open(options.report, "w", encoding="utf-8", newline="\n") as file:
        file.write("\n".join(ev.lines) + "\n")


if __name__ == "__main__":
    main()
