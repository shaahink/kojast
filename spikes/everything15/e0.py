"""
E0: what Everything 1.5, portable, without its service and without administrator rights, can do; beside the
installed 1.4 with its service, and Kojast. Windows only, standard library only.

  python spikes/everything15/e0.py trial --tree code|whole-drive
  python spikes/everything15/e0.py run --tree code|whole-drive --kojast PROGRAM
  python spikes/everything15/e0.py afterwards      # is anything of 1.5 left running, does 1.4 answer

The portable program is in FOLDER, outside the repository, with its own settings and database. It is started under an
instance name of its own and ended through the handle it was started with. While it runs, a guard looks every 0.2 s for
a prompt for rights, a process that it started and a window that it opened; any of them ends the run.

The results hold figures and the fixed questions only.
"""
import argparse
import ctypes
import glob
import json
import os
import statistics
import subprocess
import sys
import threading
import time
from ctypes import wintypes as w

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path[:0] = [HERE, os.path.join(REPO, "bench"), os.path.join(REPO, "bench", "windows")]
import ipc  # noqa: E402
from common import QUERIES, Kojast, require, say  # noqa: E402
from kojast_vs_everything import everything_pids, process_facts, scoped  # noqa: E402

FOLDER = r"C:\Code\kojast-phase4\everything15"
SCRATCH = r"C:\Code\kojast-phase4\e0-scratch"
PROGRAM = os.path.join(FOLDER, "Everything.exe")
ROOTS = {"code": "C:\\Code", "whole-drive": "C:\\"}
# The same for the settings of 1.5. A drive is named without its separator: with it, 1.5 made two roots of the one
# name and held every entry twice.
INDEXED = {"code": "C:\\\\Code", "whole-drive": "C:"}
RUNS = 20
FRESH = {"code": 3, "whole-drive": 2}
RESTARTS = 3
SEEN_WITHIN = 30  # seconds
REST = 30

# Of its own in every way that voidtools' upgrade guide and its page on the settings name; rights and services are
# refused in the settings too, so that it does not even offer them.
SETTINGS = """[Everything]
app_data=0
instance_name={instance}
service_name=kojast-e0-never-there
service_pipe_name=kojast-e0-never-there
allow_everything_service=0
allow_admin_options=0
run_as_admin=0
index_as_admin=0
check_for_updates_on_startup=0
run_in_background=1
show_tray_icon=0
auto_include_fixed_volumes=0
auto_include_removable_volumes=0
auto_include_remote_volumes=0
auto_include_fixed_refs_volumes=0
auto_include_removable_refs_volumes=0
auto_include_fixed_fat_volumes=0
auto_include_removable_fat_volumes=0
index_size=1
index_date_modified=1
index_folder_size=0
exclude_list_enabled=0
db_save_on_rebuild=1
folders="{root}"
folder_monitor_changes=1
follow_reparse_points=0
"""


class ProcessEntry(ctypes.Structure):
    _fields_ = [("size", w.DWORD), ("a", w.DWORD), ("pid", w.DWORD), ("b", ctypes.c_size_t), ("c", w.DWORD),
                ("threads", w.DWORD), ("parent", w.DWORD), ("d", w.LONG), ("e", w.DWORD), ("name", w.WCHAR * 260)]


ipc.kernel32.CreateToolhelp32Snapshot.restype = w.HANDLE
ipc.kernel32.CreateToolhelp32Snapshot.argtypes = (w.DWORD, w.DWORD)
ipc.kernel32.Process32FirstW.argtypes = ipc.kernel32.Process32NextW.argtypes = (w.HANDLE, ctypes.POINTER(ProcessEntry))
ipc.kernel32.CloseHandle.argtypes = (w.HANDLE,)
WINDOWS = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
ipc.user32.EnumWindows.argtypes = (WINDOWS, w.LPARAM)
ipc.user32.IsWindowVisible.argtypes = (w.HWND,)


def processes():
    snapshot = ipc.kernel32.CreateToolhelp32Snapshot(2, 0)
    entry = ProcessEntry(size=ctypes.sizeof(ProcessEntry))
    found, more = [], ipc.kernel32.Process32FirstW(snapshot, ctypes.byref(entry))
    while more:
        found.append((entry.pid, entry.parent, entry.name.lower()))
        more = ipc.kernel32.Process32NextW(snapshot, ctypes.byref(entry))
    ipc.kernel32.CloseHandle(snapshot)
    return found


def windows_of(pid):
    """Visible ones. It is started without a window, so any is a question to the user."""
    count = 0

    def look(window, _):
        nonlocal count
        owner = w.DWORD()
        ipc.user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        count += owner.value == pid and bool(ipc.user32.IsWindowVisible(window))
        return True

    ipc.user32.EnumWindows(WINDOWS(look), 0)
    return count


def services():
    """Every service with the word in its name: name, state, how it starts, its program. Compared, never printed."""
    asked = ("Get-CimInstance Win32_Service | Where-Object { $_.Name -match 'Everything|Kojast' } | "
             "Sort-Object Name | ForEach-Object { \"$($_.Name)|$($_.State)|$($_.StartMode)|$($_.PathName)|$($_.ProcessId)\" }")
    return subprocess.run(["pwsh", "-NoProfile", "-Command", asked], capture_output=True, text=True, check=True).stdout


def signed_by_voidtools():
    asked = f"$s = Get-AuthenticodeSignature -LiteralPath '{PROGRAM}'; \"$($s.Status)|$($s.SignerCertificate.Subject)\""
    said = subprocess.run(["pwsh", "-NoProfile", "-Command", asked], capture_output=True, text=True, check=True).stdout
    status, _, signer = said.strip().partition("|")
    require(status == "Valid" and "voidtools" in signer.lower(), f"the signature is {status} by {signer[:60]}")


kernel = ipc.kernel32
kernel.CreateFileW.restype = w.HANDLE
kernel.CreateFileW.argtypes = (w.LPCWSTR, w.DWORD, w.DWORD, w.LPVOID, w.DWORD, w.DWORD, w.HANDLE)
kernel.GetFileInformationByHandleEx.argtypes = (w.HANDLE, ctypes.c_int, w.LPVOID, w.DWORD)


def changed(path):
    """When the entry itself last changed, which a new name or place does and leaves the time it was made alone.
    Seconds since 1970, or None."""
    handle = kernel.CreateFileW(path, 0x80, 7, None, 3, 0x02200000, None)  # its attributes only; a link itself
    if handle in (None, w.HANDLE(-1).value):
        return None
    times = (ctypes.c_int64 * 5)()  # made, read, written, changed, attributes
    ok = kernel.GetFileInformationByHandleEx(handle, 0, times, ctypes.sizeof(times))
    kernel.CloseHandle(handle)
    return times[3] / 1e7 - 11644473600 if ok else None


class Portable:
    """The portable 1.5, guarded. As a context it is ended through its own handle, whatever happens."""

    def __init__(self, tree, keep_database=False):
        self.instance = f"kojast-e0-{tree}"
        self.database = [path for path in glob.glob(os.path.join(FOLDER, "Everything*.db*")) if self.instance in path]
        if not keep_database:
            for path in self.database:
                os.remove(path)
        if not keep_database:
            with open(os.path.join(FOLDER, f"Everything-{self.instance}.ini"), "w", encoding="utf-8") as file:
                file.write(SETTINGS.format(instance=self.instance, root=INDEXED[tree]))
        self.client = ipc.Client(self.instance)
        require(not self.client.is_there(), "this instance runs already")
        self.stopped = None
        before = {pid for pid, _, name in processes() if name == "consent.exe"}
        self.began = time.perf_counter()
        self.process = subprocess.Popen([PROGRAM, "-instance", self.instance, "-startup"], cwd=FOLDER)
        self.pid = self.process.pid
        self.over = threading.Event()
        self.guard = threading.Thread(target=self._watch, args=(before,), daemon=True)
        self.guard.start()

    def _watch(self, before):
        while not self.over.wait(0.2):
            running = processes()
            if any(name == "consent.exe" and pid not in before for pid, _, name in running):
                self.stopped = "a prompt for administrator rights appeared"
            elif any(parent == self.pid for _, parent, _ in running):
                self.stopped = "it started another process"
            elif windows_of(self.pid):
                self.stopped = "it opened a window"
            if self.stopped:
                self.process.kill()
                return

    def check(self):
        require(not self.stopped, f"STOPPED: {self.stopped}")
        require(self.process.poll() is None, f"it ended by itself with {self.process.returncode}")

    def until_searchable(self, limit):
        """Seconds until it said that it has its index and held anything, and until no more came for 5 s. Before
        that it is asked only for its state: a question would wait inside it until the listing is over."""
        while True:
            self.check()
            now = time.perf_counter() - self.began
            require(now < limit, f"not searchable after {limit} s")
            try:
                if self.client.fact(ipc.IS_LOADED) and self.client.total(""):
                    first = time.perf_counter() - self.began
                    break
            except ipc.NoAnswer:
                pass
            time.sleep(0.01)
        last, since = self.client.total(""), first
        while time.perf_counter() - self.began - since < 5:
            self.check()
            require(time.perf_counter() - self.began < limit, f"not settled after {limit} s")
            total = self.client.total("")
            if abs(total - last) > 50:
                last, since = total, time.perf_counter() - self.began
            time.sleep(0.05)
        return first, since, total

    def holds_each_once(self):
        """One root, and no path twice among the matches of one question. Otherwise no figure of it means anything."""
        paths = ipc.rows(self.client.query("readme", ipc.ALL)[2])
        roots = self.client.total("root:")
        require(roots == 1 and len(set(paths)) == len(paths),
                f"it holds entries twice: {roots} roots, {len(paths)} rows of {len(set(paths))} paths")

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.over.set()
        self.guard.join()
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(timeout=60)


def spread(times):
    return {"median": round(statistics.median(times), 3), "min": round(min(times), 3), "max": round(max(times), 3),
            "samples": [round(t, 3) for t in times]}


def questions(old, new, kojast, root):
    """All in turn, and every second time the other way round, so that whatever changes meets each of them."""
    asked = []
    for _, search in QUERIES:
        ways = {"1.4": lambda: old.query(search)[0], "1.4 below the root": lambda: old.query(scoped(root, search))[0],
                "1.5": lambda: new.client.query(search)[0], "kojast": lambda: kojast.ask(line)[2]}
        line = json.dumps({"search": search, "limit": 100, "view": "all"})
        times = {label: [] for label in ways}
        for ask in ways.values():
            ask()  # not counted
        for turn in range(RUNS):
            for label in list(ways)[:: -1 if turn % 2 else 1]:
                times[label].append(ways[label]())
        new.check()
        found = {"1.4": old.total(search), "1.4 below the root": old.total(scoped(root, search)),
                 "1.5": new.client.total(search), "kojast": kojast.search(search, 1, "all")[0]["total"]}
        asked.append({"search": search, "found": found, "ms": {label: spread(t) for label, t in times.items()}})
        say(f"  {search or '(empty)':<14} " + "  ".join(f"{k} {statistics.median(t):.2f} ms, {found[k]}" for k, t in times.items()))
    return asked


def changes(old, new, kojast):
    """Makes, grows, renames and removes files below the root, and times until each program's answer is right."""
    os.makedirs(SCRATCH, exist_ok=True)

    def everything(client):
        def look(stem):
            _, _, reply = client.query(stem, 10)
            sized = client.total(f"{stem} size:4321")
            return {(path.lower(), None) for path in ipc.rows(reply)}, sized
        return look

    def ours(stem):
        rows = kojast.search(stem, 10, "all")[0]["results"]
        full = {(os.path.join(kojast.root, row["path"]).lower(), None) for row in rows}
        return full, sum(row.get("size") == 4321 for row in rows)

    looks = {"1.4": everything(old), "1.5": everything(new.client), "kojast": ours}
    took = {}

    def step(name, change, stem, paths, sized):
        wanted = {(path.lower(), None) for path in paths}, sized
        change()
        began, waiting = time.perf_counter(), dict(looks)
        while waiting and time.perf_counter() - began < SEEN_WITHIN:
            for label, look in list(waiting.items()):
                if look(stem) == wanted:
                    took.setdefault(name, {}).setdefault(label, []).append(round(time.perf_counter() - began, 3))
                    del waiting[label]
            time.sleep(0.005)
        for label in waiting:
            took.setdefault(name, {}).setdefault(label, []).append(None)
        new.check()

    def write(path, size):
        with open(path, "wb") as file:
            file.write(b"x" * size)

    for turn in range(5):
        stem = f"kojaste0q{os.getpid()}q{turn}q"
        first, second = (os.path.join(SCRATCH, stem + end) for end in ("a.tmp", "b.tmp"))
        folder, moved = (os.path.join(SCRATCH, f"e0-{end}-{os.getpid()}-{turn}") for end in ("folder", "moved"))
        step("make a file", lambda: write(first, 1), stem, [first], 0)
        step("make it larger", lambda: write(first, 4321), stem, [first], 1)
        step("rename it", lambda: os.rename(first, second), stem, [second], 1)
        step("remove it", lambda: os.remove(second), stem, [], 0)
        inside = os.path.join(folder, stem + "c.tmp")

        def make_folder():
            os.mkdir(folder)
            write(inside, 1)

        step("make a folder with a file", make_folder, stem, [inside], 0)
        after = os.path.join(moved, stem + "c.tmp")
        step("rename the folder", lambda: os.rename(folder, moved), stem, [after], 0)
        os.remove(after)
        os.rmdir(moved)
        time.sleep(1.5)
    say("  " + json.dumps(took))
    return took


def restarts(tree, expected):
    """Starts it again from its own file. While it did not run, a file was made below the root."""
    results = []
    for turn in range(RESTARTS):
        stem = f"kojaste0off{os.getpid()}off{turn}"
        path = os.path.join(SCRATCH, stem + ".tmp")
        with open(path, "wb") as file:
            file.write(b"x")
        try:
            with Portable(tree, keep_database=True) as new:
                size = sum(os.path.getsize(p) for p in new.database if p.endswith(".db"))
                first, ready, total = new.until_searchable(300)
                seen = None
                while time.perf_counter() - new.began < ready + 60:
                    new.check()
                    if new.client.total(stem) == 1:
                        seen = round(time.perf_counter() - new.began, 3)
                        break
                    time.sleep(0.05)
                results.append({"searchable_s": round(first, 3), "settled_s": round(ready, 3), "entries": total,
                                "file_bytes": size, "made_while_off_seen_s": seen})
        finally:
            os.remove(path)
    say("  " + json.dumps(results))
    return results


def private_memory(pid):
    facts = process_facts(pid)
    return {"private_bytes": facts["private"], "working_bytes": facts["working"], "peak_working_bytes": facts["peak"]}


def run(options):
    global RUNS, FRESH, RESTARTS, REST
    if options.rehearse:
        RUNS, FRESH, RESTARTS, REST = 2, {"code": 1, "whole-drive": 1}, 1, 1
    tree, root = options.tree, ROOTS[options.tree]
    results = os.path.join(FOLDER if options.rehearse else os.path.join(HERE, "results"), f"e0-{tree}.json")
    require(not os.path.lexists(results), "the results are there already; nothing is overwritten")
    require(not ctypes.windll.shell32.IsUserAnAdmin(), "this runs with administrator rights, so it would prove nothing")
    signed_by_voidtools()
    old, installed, before = ipc.Client(), everything_pids(), services()
    require(old.fact(ipc.IS_LOADED) == 1, "1.4 does not answer")
    out = {"experiment": "E0", "tree": tree, "started": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "elevated": False,
           "1.4": {"version": old.version(), "entries": old.total(""), "entries_below_root": old.total(scoped(root, ""))}}
    say(f"E0, {tree}")
    fresh, scans = [], []
    for turn in range(FRESH[tree]):
        with Portable(tree) as new:
            first, ready, total = new.until_searchable(900)
            new.holds_each_once()
            fresh.append({"searchable_s": round(first, 3), "settled_s": round(ready, 3), "entries": total})
            say(f"  1.5 from nothing: {fresh[-1]}")
            if turn + 1 < FRESH[tree]:
                continue
            out["1.5"] = {"version": new.client.version(), "is_admin": new.client.fact(ipc.IS_ADMIN), "from_nothing": fresh}
            require(new.client.pid() == new.pid, "another process answers for it")
            with Kojast(options.kojast, root) as kojast:
                status, seconds = kojast.wait_until_scanned(every=0.02)
                scans.append(round(seconds, 3))
                time.sleep(REST)
                out["1.5"]["at_rest"] = private_memory(new.pid)
                out["kojast"] = {"entries": status["entries"], "refused_folders": status["refused_folders"]["count"],
                                 "from_nothing_s": scans, "at_rest": private_memory(kojast.pid)}
                read = [private_memory(pid) for pid in installed if process_facts(pid)]
                out["1.4"]["at_rest"] = {key: sum(one[key] for one in read) for key in read[0]}
                out["1.4"]["processes"], out["1.4"]["processes_read"] = len(installed), len(read)
                out["questions"] = questions(old, new, kojast, root)
                out["changes_seen_s"] = changes(old, new, kojast)
                out["1.5"]["after_questions"] = private_memory(new.pid)
                out["kojast"]["after_questions"] = private_memory(kojast.pid)
                kojast.close()
            limit = time.monotonic() + 120
            wanted = os.path.join(FOLDER, f"Everything-{new.instance}.db")
            while not os.path.exists(wanted) and time.monotonic() < limit:
                time.sleep(1)
            saved = os.path.exists(wanted)
            time.sleep(3)
    out["1.5"]["saved_its_index"] = saved
    if saved:
        out["1.5"]["from_its_file"] = restarts(tree, total)
    require(everything_pids() == installed, "the processes of Everything are not those from before")
    require(services() == before, "a service of Everything is not as before")
    require(old.fact(ipc.IS_LOADED) == 1, "1.4 does not answer any more")
    out["afterwards"] = "nothing of 1.5 runs; 1.4 has the same processes and services, and answers"
    os.makedirs(os.path.dirname(results), exist_ok=True)
    with open(results, "x", encoding="utf-8", newline="\n") as file:
        json.dump(out, file, indent=1)
        file.write("\n")
    say("  " + out["afterwards"])


def trial(options):
    """Starts it once on a tree, to see that it comes up, asks for nothing and lists folders. Nothing is measured."""
    require(not ctypes.windll.shell32.IsUserAnAdmin(), "this runs with administrator rights, so it would prove nothing")
    signed_by_voidtools()
    old, installed, before = ipc.Client(), everything_pids(), services()
    say(f"1.4: {old.version()}, loaded {old.fact(ipc.IS_LOADED)}, {len(installed)} processes, "
        f"{len(before.splitlines())} services")
    with Portable(options.tree) as new:
        first, ready, total = new.until_searchable(600)
        say(f"1.5: {new.client.version()}, process {new.pid}, admin {new.client.fact(ipc.IS_ADMIN)}, {total} entries, "
            f"first answer {first:.2f} s, settled {ready:.2f} s (not a measurement)")
        for _, search in QUERIES:
            say(f"  {search or '(empty)':<14} 1.4 {old.total(search):>8}  below the root "
                f"{old.total(scoped(ROOTS[options.tree], search)):>8}  1.5 {new.client.total(search):>8}")
        time.sleep(5)
        new.check()
        new.holds_each_once()
        say(f"files it made: {len(os.listdir(FOLDER)) - 4}")
    require(everything_pids() == installed and services() == before, "something of Everything is not as before")
    afterwards()


def difference(options):
    """What only one of 1.5 and Kojast has, path by path for some questions, and whether a link leads to it.
    Counts only; nothing is measured."""
    signed_by_voidtools()
    root = ROOTS[options.tree]
    started = time.time()
    with Portable(options.tree, keep_database=False) as new, Kojast(options.kojast, root) as kojast:
        new.until_searchable(900)
        listed = time.time()
        new.holds_each_once()
        kojast.wait_until_scanned()
        links, missing = {}, {}

        def made(path):
            """When the file was made, against the time in which 1.5 made its list."""
            try:
                at = os.stat(path, follow_symlinks=False).st_birthtime
            except OSError:
                return "gone"
            return "before it" if at < started else "during it" if at < listed else "after it"

        def is_link(folder):
            if folder not in links:
                links[folder] = os.path.isjunction(folder) or os.path.islink(folder)
            return links[folder]

        def leads_through_link(path):
            above = os.path.dirname(path)
            while len(above) > len(root):
                if is_link(above):
                    return True
                above = os.path.dirname(above)
            return False

        for search in ("readme", "cargo.toml", "package json", ".rs", "index"):
            theirs = set(ipc.rows(new.client.query(search, ipc.ALL)[2]))
            ours = {os.path.join(root, row["path"]) for row in kojast.search_all(search)[0]["results"]}
            more, less = theirs - ours, ours - theirs
            say(f"  {search:<14} 1.5 {len(theirs)}, Kojast {len(ours)}; only in 1.5 {len(more)}, of which below a link "
                f"{sum(map(leads_through_link, more))}, on the disk now {sum(map(os.path.lexists, more))}; only in "
                f"Kojast {len(less)}, on the disk now {sum(map(os.path.lexists, less))}")
            missing[search] = less
        say(f"  1.5 listed for {listed - started:.0f} s (not a measurement). What only Kojast has, by when it was made; "
            "and what of it 1.5 has 30 s later:")
        time.sleep(30)
        for search, less in missing.items():
            theirs = set(ipc.rows(new.client.query(search, ipc.ALL)[2]))
            times = [made(path) for path in less]
            say(f"  {search:<14} " + ", ".join(f"{when} {times.count(when)}" for when in ("before it", "during it", "after it", "gone"))
                + f"; now in 1.5 {len(less & theirs)}")
            tops = set()
            for path in less - theirs:
                while True:  # up to the topmost that 1.5 does not have
                    above = os.path.dirname(path)
                    if len(above) <= len(root) or above in ipc.rows(new.client.query(f'folder: "{above}"', 10_000)[2]):
                        break
                    path = above
                tops.add(path)
            moments = [changed(path) for path in tops]
            when = ["gone" if at is None else "before it" if at < started else "during it" if at < listed else "after it"
                    for at in moments]
            say(f"  {'':<14} they are in {len(tops)} entries that 1.5 lacks, of which folders "
                f"{sum(map(os.path.isdir, tops))}; last changed or moved: "
                + ", ".join(f"{one} {when.count(one)}" for one in ("before it", "during it", "after it", "gone")))
        new.check()
    afterwards()


def afterwards():
    old = ipc.Client()
    left = [tree for tree in ROOTS if ipc.Client(f"kojast-e0-{tree}").is_there()]
    say(f"1.4: version {old.version()}, loaded {old.fact(ipc.IS_LOADED)}, {old.total('')} entries, "
        f"{len(everything_pids())} processes of the name; instances of 1.5 left: {len(left)}")
    require(not left, "1.5 still runs")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("what", choices=["trial", "difference", "run", "afterwards"])
    parser.add_argument("--tree", choices=ROOTS)
    parser.add_argument("--kojast")
    parser.add_argument("--rehearse", action="store_true", help="each thing once, the results outside the repository")
    options = parser.parse_args()
    {"trial": trial, "difference": difference, "run": run, "afterwards": lambda _: afterwards()}[options.what](options)


if __name__ == "__main__":
    main()
