"""
Times queries to the running Everything 1.4 from one long-lived process, over its IPC.
What is measured is the query round trip as a client feels it: the request, Everything's
search and sort, and copying the reply into this process. It is not engine time alone.

  python bench/windows/everything_ipc.py --report bench/results/raw/NAME.log

Needs Windows, 64-bit Python 3 (standard library only), pwsh, es.exe on PATH, Everything
running, and Everything64.dll (its SDK library), by default the copy that EverythingToolbar
installs. Nothing is downloaded and no setting of Everything is changed.

The output holds counts and timings only. Result names and paths are compared in memory and
never printed. Any failed call or failed check ends the run with an error and no report.
"""
import argparse
import ctypes
import json
import os
import statistics
import subprocess
import sys
import time
from ctypes import c_int32, c_int64, c_uint32, c_wchar_p

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from common import lines, require, say  # noqa: E402

DLL = r"C:\Program Files\EverythingToolbar\Everything64.dll"
RUNS = 10
ALL = 0xFFFFFFFF
NAME_ASCENDING, SIZE_DESCENDING = 1, 6  # proved by check_rows, which compares with es.exe
NAME_AND_PATH, SIZE = 3, 16  # request flags; 3 is also what the library starts with
ERRORS = {2: "Everything is not running, or its IPC window was not found"}

# The standard set of reports/Verification proposal 2026-12-28.md, section 3.2.
# The strings are those of elevated_bench.ps1 where it has one; it has no prefix, path term or "test".
QUERIES = [
    ("selective word", "kernel32"),
    ("single letter", "e"),
    ("common word", "test"),
    ("extension", "ext:dll"),
    ("prefix", "startwith:readme"),
    ("wildcard", "*.dll"),
    ("regular expression", r"regex:^test.*\.py$"),
    ("path term", r"windows\system32"),
    ("no match", "zzqqxxyyzz"),
]
# None: the sort is not set at all, so the library's own default applies.
ORDERS = [
    ("default", None, []),
    ("name", NAME_ASCENDING, ["-sort", "name-ascending"]),
    ("size desc", SIZE_DESCENDING, ["-sort", "size-descending"]),
]

class Everything:
    """The exports used. A missing one stops the program when its name is resolved."""

    # Signature also declared by the installed EverythingToolbar.dll (.NET), and read from it.
    DECLARED = {
        "SetSearchW": (None, c_wchar_p),
        "SetMax": (None, c_uint32),
        "SetSort": (None, c_uint32),
        "SetRequestFlags": (None, c_uint32),
        "QueryW": (c_int32, c_int32),
        "GetLastError": (c_uint32,),
        "GetNumResults": (c_uint32,),
        "GetTotResults": (c_uint32,),
        "GetResultFullPathNameW": (c_uint32, c_uint32, c_wchar_p, c_uint32),
        "GetResultSize": (c_int32, c_uint32, ctypes.POINTER(c_int64)),
        "IsFastSort": (c_int32, c_uint32),
        "GetMajorVersion": (c_uint32,),
        "GetMinorVersion": (c_uint32,),
        "GetRevision": (c_uint32,),
    }
    # Not declared there. They take nothing and give a 32-bit value or nothing.
    PLAIN = {
        "Reset": (None,),
        "GetBuildNumber": (c_uint32,),
        "IsDBLoaded": (c_int32,),
        "GetSort": (c_uint32,),
        "GetMax": (c_uint32,),
        "GetRequestFlags": (c_uint32,),
        "GetResultListSort": (c_uint32,),
        "GetResultListRequestFlags": (c_uint32,),
    }

    def __init__(self, path):
        library = ctypes.WinDLL(path)
        for name, (result, *arguments) in {**self.DECLARED, **self.PLAIN}.items():
            function = getattr(library, "Everything_" + name)
            function.restype, function.argtypes = result, arguments
            setattr(self, name, function)

    def check(self, what):
        code = self.GetLastError()
        require(code == 0, f"{what}: library error {code} {ERRORS.get(code, '')}")

    def query(self, search, maximum, sort, flags=None):
        """Sends one query and waits for the reply. Returns milliseconds."""
        self.Reset()  # frees the last reply, so that is never inside a timing
        self.SetSearchW(search)
        self.SetMax(maximum)
        if sort is not None:
            self.SetSort(sort)
        if flags is not None:
            self.SetRequestFlags(flags)
        begin = time.perf_counter_ns()
        ok = self.QueryW(1)
        elapsed = time.perf_counter_ns() - begin
        if not ok:
            self.check(f"query {search!r}")
            require(False, f"query {search!r} failed without an error code")
        total, got = self.GetTotResults(), self.GetNumResults()
        require(got == min(total, maximum), f"query {search!r}: {got} results in the reply, {total} in total")
        require(self.GetResultListSort() == (sort or NAME_ASCENDING), f"query {search!r}: reply in another order")
        require(self.GetResultListRequestFlags() == (flags or NAME_AND_PATH), f"query {search!r}: other fields in reply")
        if got:
            self.path(got - 1)  # the last row is really there
        return elapsed / 1e6

    def path(self, row):
        buffer = ctypes.create_unicode_buffer(32768)
        require(self.GetResultFullPathNameW(row, buffer, 32768) > 0, f"row {row} of the reply has no path")
        return buffer.value

    def total(self, search):
        self.query(search, 0, None)
        return self.GetTotResults()


def es_rows(arguments):
    done = subprocess.run(["es.exe", *arguments], stdout=subprocess.PIPE)
    require(done.returncode == 0, f"es.exe {arguments} gave exit code {done.returncode}")
    return done.stdout.splitlines()


def es_count(arguments, when_answered):
    """How many rows es.exe prints. Calls when_answered at its first output, when it has its whole answer:
    it then needs over a minute to print 775,000 rows, and the index changes meanwhile."""
    process = subprocess.Popen(["es.exe", *arguments], stdout=subprocess.PIPE)
    chunk = process.stdout.read1(1 << 20)
    answered = when_answered()
    count = 0
    while chunk:
        count += chunk.count(b"\n")
        chunk = process.stdout.read1(1 << 20)
    require(process.wait() == 0, f"es.exe {arguments} gave exit code {process.returncode}")
    return count, answered


def check_count(library, search, options):
    """The index is live, so the library is asked before and after es.exe; all three must agree."""
    for attempt in range(1, 21):
        before = library.total(search)
        printed, after = es_count([*options, search], lambda: library.total(search))
        if before == printed == after:
            return printed, attempt
    require(False, f"count of {search!r}: library {before} then {after}, es.exe {printed}, after {attempt} attempts")


def check_rows(library, search, sort, options):
    """The first 100 rows must be those of es.exe, in the same order; sizes must fall if sorted by size."""
    code_page = f"cp{ctypes.windll.kernel32.GetConsoleOutputCP() or ctypes.windll.kernel32.GetOEMCP()}"
    for _ in range(20):
        library.query(search, 100, sort)
        ours = [library.path(row).encode(code_page, "replace") for row in range(library.GetNumResults())]
        theirs = es_rows(["-n", "100", *options, search])
        if ours == theirs:
            break
    else:
        same = sum(a == b for a, b in zip(ours, theirs))
        require(False, f"rows of {search!r}: {same} of {len(ours)} are where es.exe has them")
    if sort == SIZE_DESCENDING:
        library.query(search, 100, sort, NAME_AND_PATH | SIZE)
        sizes, size = [], c_int64()
        for row in range(library.GetNumResults()):
            require(library.GetResultSize(row, ctypes.byref(size)), f"row {row} of {search!r} has no size")
            sizes.append(size.value)
        require(sizes == sorted(sizes, reverse=True), f"sizes of {search!r} do not fall")
    return len(ours)


# The same facts as plain_walk.ps1 records. Processor time is sampled over 10 s.
STATE = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$before = @{}; Get-Process | ForEach-Object { $before[$_.Id] = $_.CPU }
Start-Sleep -Seconds 10
$busy = Get-Process | Where-Object { $_.Id -ne $PID -and $before.ContainsKey($_.Id) } |
    Select-Object Name, @{ n = 'Used'; e = { $_.CPU - $before[$_.Id] } } | Sort-Object Used -Descending |
    Select-Object -First 5 | ForEach-Object { '{0} {1:F1} s' -f $_.Name, $_.Used }
$os = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$cpu = Get-CimInstance Win32_Processor
$system = Get-CimInstance Win32_OperatingSystem
Add-Type -AssemblyName System.Windows.Forms
$plan = (powercfg /getactivescheme) -join '' -replace '^.*\((.*)\).*$', '$1'
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')
$client = Get-Process Everything -ErrorAction SilentlyContinue | Sort-Object PrivateMemorySize64 -Descending | Select-Object -First 1
[ordered]@{
    windows    = "build $($os.CurrentBuild).$($os.UBR) ($($os.DisplayVersion))"
    cpu        = "$($cpu.Name.Trim()), $($cpu.NumberOfCores) cores, $($cpu.NumberOfLogicalProcessors) threads"
    ram        = '{0:F1} GiB, {1:F1} GiB free' -f ((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB), ($system.FreePhysicalMemory / 1MB)
    power      = "mains $([Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus), plan `"$plan`""
    elevated   = "$admin"
    'up since' = $system.LastBootUpTime.ToString('yyyy-MM-dd HH:mm')
    everything = $client ? ('{0:F1} MiB private memory' -f ($client.PrivateMemorySize64 / 1MB)) : 'not running'
    busiest    = "in a 10 s sample, processor time: $($busy -join ', ')"
} | ConvertTo-Json
"""


def say_state():
    done = subprocess.run(["pwsh", "-NoProfile", "-Command", STATE], capture_output=True, encoding="utf-8")
    require(done.returncode == 0, f"reading the machine state: {done.stderr}")
    for name, value in json.loads(done.stdout).items():
        say(f"{name:<15} {value}")


def say_configuration(library):
    """Only settings that say nothing about the owner. Of the exclusion list, only its length."""
    say(f"indexed entries {library.total('')} (total of an empty search)")
    path = os.path.join(os.environ["APPDATA"], "Everything", "Everything.ini")
    try:
        with open(path, encoding="utf-8-sig") as file:
            settings = dict(line.rstrip("\n").split("=", 1) for line in file if "=" in line)
    except OSError as error:
        say(f"settings        not readable: {error.strerror}")
        return
    for volume in sorted(set(settings.get("ntfs_volume_paths", "").replace('"', "").split(",")) - {""}):
        say(f"  under {volume}      {library.total('path:' + volume + chr(92))}")
    say("settings file   as last saved by Everything, which may be older than what it runs with:")
    for key in (
        "exclude_list_enabled", "exclude_hidden_files_and_folders", "exclude_system_files_and_folders",
        "index_size", "fast_size_sort", "index_folder_size", "fast_path_sort", "fast_ascii_search", "max_threads",
        "match_path_when_search_contains_path_separator", "match_whole_filename_when_using_wildcards",
    ):
        say(f"  {key}={settings.get(key, '(absent)')}")
    excluded = [item for item in settings.get("exclude_folders", "").split(",") if item]
    say(f"  exclude_folders: {len(excluded)} patterns (withheld)")


def measure(library, label, search, order, sort, maximum):
    warm_up = library.query(search, maximum, sort)
    times, totals = [], []
    for _ in range(RUNS):
        times.append(library.query(search, maximum, sort))
        totals.append(library.GetTotResults())
    median = statistics.median(times)
    shown = " ".join(f"{t:.2f}{'*' if t > 1.5 * median else ''}" for t in times)
    count = f"{min(totals)}" if min(totals) == max(totals) else f"{min(totals)} to {max(totals)}"
    size = "all" if maximum == ALL else f"first {maximum}"
    say(f"{label} | {search or '(empty)'} | {order} | {size} | total {count}")
    say(f"  runs {shown}  (warm-up, not counted: {warm_up:.2f})")
    say(f"  median {median:.2f}  min {min(times):.2f}  max {max(times):.2f}")
    return median, count


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--report", required=True, help="file to write the output to")
    parser.add_argument("--dll", default=DLL)
    options = parser.parse_args()
    require(sys.maxsize > 2**32, "this needs a 64-bit Python")
    require(not os.path.lexists(options.report), "the report is there already; nothing is overwritten")
    library = Everything(options.dll)

    # Asked first, because the versions are 0 when Everything does not answer.
    version = [library.GetMajorVersion(), library.GetMinorVersion(), library.GetRevision(), library.GetBuildNumber()]
    library.check("asking for the version")
    require(version[0] > 0, "Everything gave no version")
    require(library.IsDBLoaded(), "Everything has not loaded its index yet")

    say("Everything: query round trip over IPC from a long-lived client")
    say()
    say("Counts and timings only. No result name or path is in this file.")
    say(f"command         python bench/windows/everything_ipc.py --report {options.report.replace(chr(92), '/')}")
    say()
    say("MACHINE")
    say(f"started         {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    say_state()
    say(f"python          {sys.version.split()[0]}, {time.get_clock_info('perf_counter').implementation}, "
        f"resolution {time.get_clock_info('perf_counter').resolution * 1e9:.0f} ns")
    say()
    say("EVERYTHING")
    say(f"version         {'.'.join(map(str, version))} (the running program, as the library reports it)")
    say(f"library         {options.dll}, {os.path.getsize(options.dll)} bytes, no version of its own in the file")
    banner = subprocess.run(["es.exe", "-h"], capture_output=True, text=True).stdout.split("\n")[0]
    say(f"es.exe          {banner.strip()}")
    say(f"exports used    {' '.join([*Everything.DECLARED, *Everything.PLAIN])}")
    library.Reset()
    say(f"defaults        sort {library.GetSort()}, maximum {library.GetMax():#x}, fields {library.GetRequestFlags()}")
    require(library.GetSort() == NAME_ASCENDING, "the library's default order is not by name")
    for name, sort in ("name", NAME_ASCENDING), ("size descending", SIZE_DESCENDING):
        fast = library.IsFastSort(sort)
        library.check("asking for fast sort")
        say(f"fast sort       {name}: {'yes' if fast else 'NO'}")
    say_configuration(library)

    say()
    say(f"TIMINGS in milliseconds, {RUNS} runs after one warm-up. * marks a run over 1.5 times the median; it is kept.")
    say("Clock: from calling Everything_QueryW(wait) until it returns, when the whole reply, with names and paths, is")
    say("in this process. 'default' leaves the sort unset, which the library sends as by name, so 'default' and 'name'")
    say("are the same request measured twice.")
    table = []
    for label, search in QUERIES:
        for order, sort, _ in ORDERS:
            say()
            first, _ = measure(library, label, search, order, sort, 100)
            full, count = measure(library, label, search, order, sort, ALL)
            table.append((search, order, first, full, count))
    say()
    say("Not in the standard set: an empty search, which matches every entry.")
    measure(library, "everything", "", "default", None, 100)

    say()
    say("CROSS-CHECK against es.exe, after the timings")
    say("count: rows printed by es.exe, equal to the library's total before it ran and when it began to print (attempts,")
    say("since files come and go). rows: the first 100 paths, equal to es.exe's and in the same order.")
    for _, search in QUERIES:
        for order, sort, es_options in ORDERS:
            count, attempts = check_count(library, search, es_options)
            rows = check_rows(library, search, sort, es_options)
            say(f"  {search:<20} {order:<10} count {count} equal (attempt {attempts}), {rows} rows equal")

    say()
    say("SUMMARY, medians in milliseconds")
    say(f"{'query':<20} {'order':<10} {'first 100':>9} {'full':>9}  results")
    for search, order, first, full, count in table:
        say(f"{search:<20} {order:<10} {first:>9.1f} {full:>9.1f}  {count}")
    say()
    say("MACHINE AFTERWARDS")
    say_state()
    say(f"ended           {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    with open(options.report, "x", encoding="utf-8", newline="\n") as file:
        file.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
