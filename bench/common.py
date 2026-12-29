"""
What the scripts that measure Kojast share: the report, the client of `kojast watch`, the burst of
files, the recovery after lost events, the questions during the first scan, and the checks of their
answers. Standard library only, for Windows and Linux. No function here says a path or a name from
the measured folder.
"""
import json
import os
import shutil
import statistics
import stat
import subprocess
import tempfile
import threading
import time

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
BURST = 20_000
QUIET = 2  # seconds to look on after a burst was found right
LOOK_EVERY = 0.2  # seconds between two questions for the status, during a recovery and the scan beside it

lines = []
failures = []


def say(text=""):
    lines.append(text)
    print(text, flush=True)


class Failed(SystemExit):
    """Ends the program with this message and exit code 1, unless a section catches it."""

    def __init__(self, message):
        super().__init__(f"FAILED: {message}")


def require(condition, message):
    if not condition:
        raise Failed(message)


def section(title, work):
    """Runs one section. If it fails, the report says so, and `finish` gives exit code 1."""
    say()
    say(title)
    try:
        return work()
    except (Failed, OSError, ValueError, KeyError, TypeError) as error:
        failures.append(title)
        # The text of any other error may hold a path.
        why = error if isinstance(error, Failed) else f"FAILED: {type(error).__name__} {getattr(error, 'errno', '')}"
        say(f"  {why}")
        say("  This section has no result beyond the lines above.")
        return None


def finish(path=None):
    """Says what failed, writes the report to `path`, and returns the exit code."""
    say()
    say(f"SECTIONS THAT FAILED: {len(failures)}{''.join(chr(10) + '  ' + title for title in failures)}")
    if path:
        with open(path, "w", encoding="utf-8", newline="\n") as file:
            file.write("\n".join(lines) + "\n")
    return 1 if failures else 0


def times_line(label, times):
    median = statistics.median(times)
    shown = " ".join(f"{t:.1f}{'*' if t > 1.5 * median else ''}" for t in times)
    say(f"  {label:<26} median {median:8.1f}  min {min(times):8.1f}  max {max(times):8.1f}   runs {shown}")
    return median


class Kojast:
    """`kojast watch`: a line in, a line out. As a context it is stopped at the end, whatever happens."""

    def __init__(self, program, root, limit_seconds=1800, serve=False):
        self.serve = serve
        self.root = root
        self.errors = tempfile.TemporaryFile()
        self.began = time.perf_counter()
        # A reader with a large buffer: read in small pieces, a large answer takes several times as long to
        # arrive as the engine takes to write it.
        self.process = subprocess.Popen([program, "watch", "--root", root, *(["--serve"] if serve else [])], stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=self.errors, bufsize=1 << 20)
        self.pid = self.process.pid
        # An answer that never comes would hold this program for ever.
        self.watchdog = threading.Timer(limit_seconds, self.process.kill)
        self.watchdog.daemon = True
        self.watchdog.start()
        try:
            hello, _, _ = self.ask(None)
            require(b'"watching"' in hello, f"kojast watch said {hello[:80]!r}")
        except BaseException:
            self.stop()
            raise
        self.hello = time.perf_counter() - self.began

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.stop()

    def ask(self, line):
        """Returns the reply, and milliseconds to its first byte and to its end."""
        begin = time.perf_counter_ns()
        if line is not None:
            try:
                self.process.stdin.write(line.encode("utf-8") + b"\n")
                self.process.stdin.flush()
            except OSError:
                self.ended()
        self.process.stdout.peek(1)  # waits for the first byte
        first = time.perf_counter_ns()
        reply = self.process.stdout.readline()
        end = time.perf_counter_ns()
        if not reply.endswith(b"\n"):
            self.ended()
        return reply, (first - begin) / 1e6, (end - begin) / 1e6

    def ended(self):
        code = self.process.wait(timeout=60)
        # What it wrote may name a folder below the root, so it goes to the screen and not into the report.
        self.errors.seek(0)
        print(self.errors.read().decode(errors="replace").strip(), flush=True)
        require(False, f"kojast watch ended with exit code {code}; what it said is not repeated here")

    def request(self, search, limit=None, view=None):
        """The answer to a search in whatever state the index is, checked for its shape, and its size in bytes."""
        fields = {"search": search}
        if limit is not None:
            fields["limit"] = limit
        if view is not None:
            fields["view"] = view
        reply = self.ask(json.dumps(fields))[0]
        answer = json.loads(reply)
        require("results" in answer, f"kojast watch answered a search with {str(answer.get('error'))[:200]}")
        rows, total, limit = len(answer["results"]), answer["total"], answer["limit"]
        require(rows == (min(total, limit) if limit else total) and answer["truncated"] == (rows < total),
                f"an answer with {rows} rows, limit {limit}, says total {total}, truncated {answer['truncated']}")
        return answer, len(reply)

    def search(self, search, limit=None, view=None):
        """As `request`, for an index whose first scan is over."""
        answer, size = self.request(search, limit, view)
        # A reason such as `denied` or `behind` may stand on a real disk; an unfinished scan would make every
        # count meaningless, and an answer without the field is not the shape this script reads.
        require("scanning" not in answer["reasons"], "an answer was given during the first scan")
        return answer, size

    def search_all(self, search):
        """The answer with every match."""
        answer, size = self.search(search, 0, "all")
        require(not answer["truncated"], "an answer to a request for all rows was cut")
        require(answer["hidden"] == 0, "an answer to a request for all rows left out what its view hides")
        return answer, size

    def tidy_counts(self, search):
        """How many matches the view `tidy` shows and how many it hides. All rows are sent, untimed."""
        answer, _ = self.search(search, 0, "tidy")
        require(answer["view"] == "tidy", f"asked for the view tidy, the answer is of {str(answer['view'])[:20]}")
        return answer["total"], answer["hidden"]

    def status(self, every_problem=False):
        """With at most a few paths in each list of problems, or with all of them. The counts are always whole."""
        return json.loads(self.ask('{"status":true,"problems":0}' if every_problem else "status")[0])

    def wait_until_scanned(self, seconds=1800, every=0.25):
        """The status once the scan is over and nothing waits, and the seconds since the start."""
        while True:
            status = self.status()
            now = time.perf_counter() - self.began
            if status["state"] != "scanning" and status["pending"] == 0:
                return status, now
            require(now < seconds, f"after {now:.0f} s the first scan was not over: {claims(status)}, "
                    f"{status['entries']} entries, {status['refused_folders']['count']} folders refused")
            time.sleep(every)

    def close(self):
        """The way it is meant to end: its input ends. One that serves other programs goes on, so it is stopped."""
        if self.serve:
            require(self.process.poll() is None, "kojast watch ended before it was stopped")
            return self.stop()
        self.process.stdin.close()
        code = self.process.wait(timeout=60)
        self.watchdog.cancel()
        require(code == 0, f"kojast watch ended with exit code {code}")

    def stop(self):
        self.watchdog.cancel()
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(timeout=60)


def claims(answer):
    """What an answer says of itself, without the folders it names."""
    return (f"status {answer['status']}, state {answer['state']}, reasons {'+'.join(answer['reasons']) or 'none'}, "
            f"pending {answer['pending']}, unwatched {answer['unwatched_folders']['count']}")


def say_feed(label, status, before=None):
    """The feed's counts so far, and since an earlier status."""
    since = ""
    if before:
        since = f"; since the line before {status['events'] - before['events']} and {status['lost'] - before['lost']}"
    say(f"  {label:<22} events applied {status['events']}, times the feed lost events {status['lost']}{since}")
    return status


def scan_faults(answers, entries):
    """What is wrong with answers given from the start of a scan until it was over. Each is (search, answer);
    `entries` is what the index held in the end. That count is the second witness: an answer to the empty
    search that says `complete` with far fewer matches is wrong whatever it says of its state."""
    during = [answer for _, answer in answers if answer["state"] == "scanning"]
    faults = []
    if len(during) < 2:
        faults.append(f"only {len(during)} answers were given during the scan")
    if any(answer["status"] != "partial" for answer in during):
        faults.append("an answer during the scan did not say `partial`")
    if any("scanning" not in answer["reasons"] for answer in during):
        faults.append("an answer during the scan did not give the reason `scanning`")
    if any(search == "" and answer["status"] == "complete" and answer["total"] < 0.99 * entries
           for search, answer in answers):
        faults.append("an answer said `complete` with less than 99 % of the entries")
    return faults


def ask_during_scan(program, root, every=1.0):
    """A `watch` of its own, asked from its first line until the scan is over."""
    say("A `watch` of its own is started and asked at once and then every second, for everything and for a name that")
    say("does not exist, until the scan is over. No answer may say `complete` before that. Seconds since the start, when")
    say("the answers were there; `total` is of the empty search, so it is what the index held.")
    answers = []
    with Kojast(program, root) as kojast:
        while True:
            held, _ = kojast.request("", 1)
            nothing, _ = kojast.request("zzqqxxyyzz", 1)
            answers += [("", held), ("zzqqxxyyzz", nothing)]
            say(f"  {time.perf_counter() - kojast.began:6.2f} s  everything: total {held['total']}, {claims(held)}")
            say(f"  {'':>8}  no match:   total {nothing['total']}, {claims(nothing)}")
            if nothing["state"] != "scanning":
                break
            time.sleep(every)
        status, _ = kojast.wait_until_scanned()
        kojast.close()
    faults = scan_faults(answers, status["entries"])
    during = sum(1 for _, answer in answers if answer["state"] == "scanning")
    say(f"  {during} answers during the scan; in the end {status['entries']} entries, {claims(status)}")
    require(not faults, "; ".join(faults))
    say("  Every answer during the scan said `partial` with the reason `scanning`.")


def make_file(path):
    with open(path, "xb") as file:
        file.write(b"x")


def remove_file(path):
    """Removes a file; returns how often Windows refused because another program had it open."""
    for attempt in range(200):
        try:
            os.remove(path)
            return attempt
        except PermissionError:
            time.sleep(0.01)
    raise Failed("a file of the burst could not be removed within 2 s")


def burst(label, folder, count, look):
    """Makes `count` files in the new folder `folder`, then removes them, and times until `look` has it right.

    `look(text)` gives (matches, the first match's file name or None, whether the index says it is up to date, what the
    answer says of itself or None). One more file, made last, is the marker: changes are reported in their order, so
    an index that has it has been told of everything before. Right means the exact count, the marker in it."""
    require(not os.path.lexists(folder), "the folder for the burst is there already")
    stem = f"kojast-burst-{label}-{os.getpid()}-"
    after_making, after_removing = stem + "end-made.tmp", stem + "end-removed.tmp"

    def make(name):
        make_file(os.path.join(folder, name))

    def wait(what, began, changed, wanted, only):
        looks = too_sure = 0
        first = None
        while True:
            total, name, settled, said = look(stem)
            now = time.perf_counter()
            looks += 1
            is_right = total == wanted and (only is None or name == only)
            too_sure += settled and not is_right
            first = first or f"{total} of {wanted}{', ' + said if said else ''}"
            if is_right and settled:
                break
            require(now - changed < 300, f"not right 300 s after the burst: {total} matches, not {wanted}; {said}")
        say(f"  {what:<8} {changed - began:6.2f} s to change the disk; right {now - changed:6.2f} s after the last change, "
            f"{now - began:6.2f} s after the first ({looks} searches)")
        say(f"  {'':<8} the first answer after the last change: {first}")
        if said:
            say(f"  {'':<8} answers that said nothing was missing while the count was wrong: {too_sure}")
        time.sleep(QUIET)
        total, _, _, _ = look(stem)
        require(total == wanted, f"right at first, but {QUIET} s later {total} matches, not {wanted}")
        return now - began, now - changed

    os.makedirs(folder)
    try:
        make(after_removing)  # so that the folder itself is known before the clock starts
        began = time.perf_counter()
        while look(stem)[0] != 1:
            require(time.perf_counter() - began < 60, "the folder for the burst was not seen within 60 s")
        remove_file(os.path.join(folder, after_removing))
        while look(stem)[0] != 0:
            require(time.perf_counter() - began < 60, "the first removed file was not seen within 60 s")

        names = [f"{stem}{number:05d}.tmp" for number in range(count)]
        began = time.perf_counter()
        for name in names:
            make(name)
        make(after_making)
        made = wait("made", began, time.perf_counter(), count + 1, None)

        began = time.perf_counter()
        refused = sum(remove_file(os.path.join(folder, name)) for name in [*names, after_making])
        make(after_removing)
        removed = wait("removed", began, time.perf_counter(), 1, after_removing)
        say(f"  {'':<8} attempts to remove a file that the system refused, and were repeated: {refused}")
    finally:
        shutil.rmtree(folder)
    began = time.perf_counter()
    while look(stem)[0] != 0:
        require(time.perf_counter() - began < 60, "the marker was not seen to go within 60 s")
    return made, removed


def look_in(kojast):
    """For `burst`: asks `kojast watch`."""

    def look(text):
        answer, _ = kojast.search(text, 1)
        path = answer["results"][0]["path"] if answer["results"] else None
        settled = "behind" not in answer["reasons"]
        return answer["total"], os.path.basename(path) if path else None, settled, claims(answer)

    return look


def recovery(kojast, folder, count, held, memory, limit_seconds=600):
    """Forces the feed to lose events and times until the index is right again and says so.

    `held(pid)` is a context in which the engine does not run; `memory(label, entries)` says what it holds. Below the
    new folder `folder`, `count` files are made while the engine is held, and after them a few known changes, so that
    their events come after the feed is full. Every name has the same beginning, so one search counts them all, and
    another gives the paths of the known ones. If the feed lost nothing there is no result."""
    require(not os.path.lexists(folder), "the folder for the burst is there already")
    stem = f"kojast-recovery-{os.getpid()}-"
    removed, old_name, new_name, subfolder = (
        os.path.join(folder, f"{stem}known-{what}") for what in ("removed.tmp", "old-name.tmp", "new-name.tmp", "folder"))
    made = os.path.join(subfolder, f"{stem}known-made.tmp")

    def wrong(burst_files, *known):
        """What the index has wrong below the folder, or None."""
        total, wanted = kojast.search(stem, 1, "all")[0]["total"], burst_files + len(known)
        if total != wanted:
            return f"{total} matches, not {wanted}"
        rows = kojast.search_all(stem + "known-")[0]["results"]
        listed = sorted(os.path.normcase(row["path"]) for row in rows)
        if listed != sorted(os.path.normcase(os.path.relpath(path, kojast.root)) for path in known):
            return f"the count is right, but the {len(known)} known names are not the ones on the disk"
        return None

    def is_settled(status):
        return status["state"] == "live" and status["pending"] == 0

    def wait_for(what, *state):
        began = time.perf_counter()
        while wrong(*state):
            require(time.perf_counter() - began < 60, f"{what} not seen within 60 s")
            time.sleep(0.05)

    os.makedirs(subfolder)
    try:
        make_file(removed)
        make_file(old_name)
        wait_for("the known files were", 0, removed, old_name, subfolder)
        before = say_feed("before", kojast.status())
        require(is_settled(before), f"the index was not live before the engine was held: {claims(before)}")
        memory("before", before["entries"])

        began = time.perf_counter()
        with held(kojast.pid):
            for number in range(count):
                make_file(os.path.join(folder, f"{stem}{number:06d}.tmp"))
            remove_file(removed)
            os.rename(old_name, new_name)
            make_file(made)
        resumed = time.perf_counter()
        say(f"  engine held            {resumed - began:.2f} s; meanwhile {count} files made, then 1 removed, 1 renamed, "
            "1 made in a subfolder")

        now_there = (count, new_name, subfolder, made)
        questions = unaware = too_sure = 0
        noticed = None
        while True:
            status = kojast.status()
            questions += 1
            has_lost = status["lost"] > before["lost"]
            if has_lost and noticed is None:
                noticed = time.perf_counter() - resumed
            fault = claims(status)
            if is_settled(status):
                unaware += not has_lost
                fault = wrong(*now_there)
                if fault is None:
                    right = time.perf_counter() - resumed
                    break
                too_sure += has_lost
            require(time.perf_counter() - resumed < limit_seconds,
                    f"not right {limit_seconds} s after the engine went on: {fault}; times the feed lost events "
                    f"{status['lost'] - before['lost']}")
            time.sleep(LOOK_EVERY)
        after = kojast.status()
        # The known changes came last. Were they delivered, so was all before them, and no loss is still to come.
        require(after["lost"] > before["lost"], "no loss of events was forced: the index is right, but the feed lost "
                "nothing, so this was no recovery and has no time. More files are needed")
        noticed = "between two questions" if noticed is None else f"{noticed:.2f} s"
        say(f"  right and says so      {right:.2f} s after the engine went on; the loss was first seen in a status: "
            f"{noticed} ({questions} status questions)")
        say(f"  said to be live with nothing pending while the index was wrong: {unaware} answers before the engine had "
            f"noticed the loss, {too_sure} after")
        say_feed("after", after, before)
        memory("after", after["entries"])
        time.sleep(QUIET)
        fault = wrong(*now_there)
        require(fault is None, f"right at first, but {QUIET} s later: {fault}")
        require(not too_sure, "the engine knew of the loss and said it was up to date while the index was wrong")
    finally:
        shutil.rmtree(folder)
    wait_for("the end of the burst's files was", 0)


def say_recovery(folder, count):
    """What `recovery` does, for the report."""
    say(f"The engine is held, so that nothing reads the feed, while {count} files are made in a new folder under")
    say(f"{folder}, and after them a few known changes. The feed runs over, and the engine")
    say("has to list the whole root again. The clock starts when it goes on. Its status is asked at once and then every")
    say(f"{LOOK_EVERY} s; when that says `live` with nothing pending, one search has to give the exact count below the folder")
    say(f"and one the exact paths of the known changes. Then the clock stops, and {QUIET} s later both must be the same. If the")
    say("feed lost nothing, this section fails. Answers that say `live` with nothing pending while the index is wrong are")
    say("counted. After the engine has noticed the loss, one is enough for this section to fail. Before that, it cannot")
    say("know of events that it has not yet read from the system: such an answer is wrong too, and is counted apart.")


def classify(paths):
    """How many paths there are, and what is on the disk under them now. Numbers only."""
    counts = {"paths": 0, "there": 0, "folders": 0, "linked": 0}
    for path in paths:
        counts["paths"] += 1
        try:
            seen = os.stat(path, follow_symlinks=False)
        except (FileNotFoundError, NotADirectoryError):
            continue
        counts["there"] += 1
        if stat.S_ISDIR(seen.st_mode):
            counts["folders"] += 1
        elif seen.st_nlink > 1:
            counts["linked"] += 1
    return counts
