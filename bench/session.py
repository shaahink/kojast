"""
One session of measuring one or two builds of Kojast on one tree, the same on Windows and Linux. The scripts
windows/kojast_vs_everything.py and linux/kojast_engine.py give it what differs: how to read the memory of a process,
how to hold one, and on Windows what to ask of Everything.

Two builds, `old` and `new`, take turns, and every second time in the other order (`in_turn`), so that whatever
changes on the machine meets both. Every figure of a round is taken in an even number of rounds, for the same reason.
Where they answer questions both engines are alive; where the disk changes, or a scan is timed, only one is. Each figure
goes to common.record under the name that bench/targets.toml uses.
"""
import contextlib
import json
import os
import random
import re
import shutil
import subprocess
import time

import common
from common import MANY, MANY_RUNS, QUERIES, RUNS, Kojast, record, require, say, say_feed, section, times_line

NOTHING = "zzqqxxyyzz"
ONE_SHOT = "cargo.toml"
ROUNDS = 6  # on a whole drive; bench-compare judges no ratio from fewer samples
SCANS_ASKED = 2
CHANGES = 10
NAMES = {"README": "readme_upper", "": "everything", NOTHING: "no_match"}


def name_of(search):
    """The search as part of a figure's name: `package json` is package_json."""
    return NAMES.get(search) or re.sub(r"\W+", "_", search).strip("_")


class Session:
    """`builds` is label -> program; `memory(pid)` gives bytes: `held` (private on Windows, anonymous on Linux),
    `resident` and `peak`; `suspended(pid)` is a context in which the process does not run. `scratch` is a folder
    under the root in which files are made. `others` is label -> function(search, by_size) that asks another program
    and gives milliseconds, `commands` label -> the arguments of its one command; `looks` is label -> look for
    `common.burst`. `truth`, if known, is search -> count."""

    def __init__(self, builds, root, scratch, memory, suspended, options, others=None, looks=None, truth=None,
                 commands=None):
        self.builds, self.root, self.scratch = builds, root, scratch
        self.memory, self.suspended, self.options = memory, suspended, options
        self.others, self.looks, self.truth = others or {}, looks or {}, truth or {}
        self.commands = commands or {}
        self.rounds = 2 * options.bursts if self.full else ROUNDS  # with bursts, then with all rows
        self.index_file = os.path.join(options.temporary, f"bench-{os.getpid()}.kojast-index")

    def run(self, compare=None):
        """`compare(engine)` is asked once, with the new build's engine, after all that is timed on it."""
        if self.options.rest >= 0:
            section("WARM-UP", self.warm_up)
        for number in range(self.rounds):
            for label in in_turn(self.builds, number):
                section(f"ROUND {number + 1}, {label}: a scan, and an engine alone",
                        lambda label=label, number=number: self.one_round(label, number))
        if self.full:
            for label, look in self.looks.items():
                for number in range(self.options.bursts):
                    section(f"A BURST OF CHANGES {number + 1}, {label}",
                            lambda label=label, look=look: [record(*figure) for figure in self.bursts(label, look)])
        section("QUESTIONS", lambda: self.questions(compare))
        for number in range(SCANS_ASKED):
            for label in in_turn(self.builds, number):
                section(f"A SEARCH DURING THE FIRST SCAN {number + 1}, {label}", lambda label=label: record(
                    "first_answer_during_scan", label, "ms", common.ask_during_scan(self.builds[label], self.root)))

    @property
    def full(self):
        """Without bursts nothing is changed on the disk, and no answer has all rows: for a whole drive."""
        return self.options.bursts > 0

    def warm_up(self):
        say("Two runs of `kojast index` on the same root bring the tree into the file cache, then a rest. The first")
        say("shows a colder cache, how cold is not known.")
        times = [self.command(self.builds["new"], "index", "--root", self.root, "--index-file", self.index_file) / 1000
                 for _ in range(2)]
        os.remove(self.index_file)
        say(f"  kojast index: {' '.join(f'{t:.1f}' for t in times)} s; then {self.options.rest} s of rest")
        time.sleep(self.options.rest)

    def command(self, *command, environment=None):
        """Milliseconds of a whole program run."""
        began = time.perf_counter()
        done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=environment)
        elapsed = (time.perf_counter() - began) * 1000
        require(done.returncode == 0, f"{os.path.basename(command[0])} {command[1]} gave exit code {done.returncode}")
        self.said = done.stdout
        return elapsed

    def one_round(self, label, number):
        """The engine is alone on the machine."""
        with Kojast(self.builds[label], self.root) as kojast:
            status, seconds = kojast.wait_until_scanned(every=0.1)
            entries = status["entries"]
            say(f"  first scan {seconds:.2f} s, state {status['state']}, {entries} entries, "
                f"{status['refused_folders']['count']} folders refused, {status['failed_entries']['count']} entries "
                f"failed, {status['unwatched_folders']['count']} unwatched")
            common.subjects[label]["entries"] = entries
            record("first_scan", label, "s", seconds)
            memory = self.say_memory("after the scan", kojast, entries)
            record("memory_after_scan", label, "bytes", memory["held"])
            record("memory_per_entry", label, "bytes_per_entry", memory["held"] / entries)
            record("resident_after_scan", label, "bytes", memory["resident"])
            before = say_feed("after the scan", status)

            if self.full and number < self.options.bursts:
                figures = self.bursts(label, common.look_in(kojast), kojast)
                after = say_feed("after the bursts", kojast.status(), before)
                memory = self.say_memory("after the bursts", kojast, after["entries"])
                record("events_lost", label, "count", after["lost"] - before["lost"])
                if after["lost"] > before["lost"]:
                    say("  SET ASIDE: the feed lost events, so the root was listed again and these are no figures of a burst")
                else:
                    for figure in [*figures, ("memory_after_burst", label, "bytes", memory["held"])]:
                        record(*figure)
                common.say_recovery(common.public(self.scratch), self.options.recovery)
                record("recovery", label, "s", common.recovery(
                    kojast, os.path.join(self.scratch, "recovery-bench"), self.options.recovery, self.suspended,
                    lambda moment, held: self.say_memory(moment, kojast, held)))
            elif self.full:
                kojast.ask(json.dumps({"search": "", "limit": 0, "view": "all"}))
                memory = self.say_memory("after all rows", kojast, kojast.status()["entries"])
                record("peak_resident_all_rows", label, "bytes", memory["peak"])
            kojast.close()

    def say_memory(self, moment, kojast, entries):
        memory = self.memory(kojast.pid)
        shown = ", ".join(f"{key} {value / 1048576:.1f} MiB" for key, value in memory.items())
        say(f"  memory {moment}: {shown}; {memory['held'] / entries:.0f} bytes held per entry, {entries} entries")
        return memory

    def bursts(self, label, look, kojast=None):
        """Once asked only after the last file, once asked without pause from the first on. Returns the figures."""
        figures = []
        for way, throughout in (("asked_after", False), ("asked_throughout", True)):
            say(f"  {self.options.burst} files made in a new folder, then removed; {way.replace('_', ' ')}")
            if kojast:
                kojast.wait_until_scanned(every=0.1)  # nothing pending: what is left of before is not timed here
            made, removed, asked = common.burst(label, os.path.join(self.scratch, "burst-bench"), self.options.burst,
                                                look, throughout)
            figures += [(f"burst_made_{way}", label, "s", made), (f"burst_removed_{way}", label, "s", removed)]
            if asked:
                times_line("a question during the changes", asked)
                figures.append(("question_during_burst", label, "ms", asked))
        return figures

    def questions(self, compare):
        say("All engines are alive and asked in turn. From writing the request until the reply's last byte: the default")
        say("request, which counts every match and sends the first 100 rows. Another program: its first 100 rows.")
        with contextlib.ExitStack() as engines:
            kojasts, commands = {}, {}
            for label, program in self.builds.items():
                # One root has one engine that serves, for each of these folders. So each build gets its own.
                folder = os.path.join(self.options.temporary, f"service-{label}-{os.getpid()}")
                os.mkdir(folder, 0o700)
                engines.callback(shutil.rmtree, folder)
                apart = {**os.environ, "LOCALAPPDATA": folder, "XDG_RUNTIME_DIR": folder}
                kojasts[label] = engines.enter_context(Kojast(program, self.root, serve=True, environment=apart))
                kojasts[label].wait_until_scanned()
                commands[label] = lambda *more, program=program, apart=apart: self.command(
                    program, "search", ONE_SHOT, "--root", self.root, *more, environment=apart)

            def asker(kojast):
                return lambda search, by_size: kojast.ask(
                    json.dumps({"search": search, "sort": "size"}) if by_size else "search " + search)[2]

            askers = {**self.others, **{label: asker(kojast) for label, kojast in kojasts.items()}}
            for _, search in QUERIES:
                self.same_count(search, kojasts)
                self.ask("search_" + name_of(search), askers, lambda ask, search=search: ask(search, False),
                         MANY_RUNS if search in MANY else RUNS)
            by_size = {label: ask for label, ask in askers.items() if label != "everything_root"}
            for kojast in kojasts.values():
                sizes = [row.get("size") or 0 for row in kojast.request("e", sort="size")[0]["results"]]
                require(sizes == sorted(sizes, reverse=True) and any(sizes), "the rows by size are not in that order")
            self.ask("search_e_by_size", by_size, lambda ask: ask("e", True), MANY_RUNS)
            self.ask("status", {label: lambda kojast=kojast: kojast.ask("status")[2] for label, kojast in kojasts.items()},
                     lambda ask: ask(), MANY_RUNS)
            say("  A whole program run, 100 rows printed at most:")
            others = {label: lambda command=command: self.command(*command) for label, command in self.commands.items()}
            self.ask("one_command", {**others, **commands}, lambda ask: ask(), RUNS)
            for label, command in commands.items():
                command("--json")
                total, now = json.loads(self.said)["total"], kojasts[label].search(ONE_SHOT)[0]["total"]
                if self.truth:
                    require(total == now, f"the command of the {label} build counts {total}, its engine {now}")
                elif total != now:
                    say(f"  COUNTS DIFFER: the command of the {label} build counts {total}, its engine {now}")
            for label, kojast in kojasts.items():
                memory = self.say_memory(f"after the questions, {label}", kojast, kojast.status()["entries"])
                record("memory_after_questions", label, "bytes", memory["held"])
            if self.full:
                section("A CHANGE ON THE DISK, until each has it", lambda: self.changes(kojasts))
            if compare:
                compare(kojasts["new"])
            for kojast in kojasts.values():
                kojast.close()

    def ask(self, name, askers, question, runs):
        """One question to warm up, then `runs` to each, in turn."""
        for ask in askers.values():
            question(ask)
        times = {label: [] for label in askers}
        for number in range(runs):
            for label in in_turn(askers, number):
                times[label].append(question(askers[label]))
        for label, samples in times.items():
            times_line(f"{name}, {label}", samples)
            record(name, label, "ms", samples)

    def same_count(self, search, kojasts):
        """All builds count the same, and what is known of the tree. A tree in use may change between two questions, so
        there a difference is said and both counts are in the record; where the truth is known it is a failure."""
        for _ in range(5):
            counts = {label: kojast.search(search)[0]["total"] for label, kojast in kojasts.items()}
            if len({*counts.values(), self.truth.get(search, counts["new"])}) == 1:
                break
            time.sleep(1)
        else:
            said = f"{search or '(empty)'}: {counts}, five times"
            require(not self.truth, f"counts differ for {said}, by hand {self.truth.get(search)}")
            say(f"  COUNTS DIFFER for {said}; the disk is in use, or the builds match differently")
        for label, count in counts.items():
            record("matches_" + name_of(search), label, "count", count)

    def changes(self, kojasts):
        say("A file with a new name is made, then removed, for one program at a time, after a wait of 0.3 to 1.9 s drawn at")
        say("random. The program is asked for the name without pause; the clock stops when a search returns the change.")
        looks = {**{label: common.look_in(kojast) for label, kojast in kojasts.items()}, **self.looks}
        folder = os.path.join(self.scratch, "live-bench")
        os.makedirs(folder)
        try:
            time.sleep(3)  # the new folder is a change itself; let all have it
            times = {}
            for number in range(CHANGES):
                for label in in_turn(looks, number):
                    name = f"kojast-live-bench-{label}-{os.getpid()}-{number}.tmp"
                    path = os.path.join(folder, name)
                    for what, wanted, change in (("made", 1, common.make_file), ("removed", 0, common.remove_file)):
                        time.sleep(random.uniform(0.3, 1.9))
                        began = time.perf_counter()
                        change(path)
                        while looks[label](name)[0] != wanted:
                            require(time.perf_counter() - began < 20, f"a change was not seen within 20 s, {label}")
                        times.setdefault((what, label), []).append((time.perf_counter() - began) * 1000)
            for (what, label), samples in times.items():
                times_line(f"file {what}, {label}", samples)
                record(f"file_{what}_seen", label, "ms", samples)
        finally:
            for name in os.listdir(folder):
                common.remove_file(os.path.join(folder, name))
            os.rmdir(folder)


def in_turn(labels, number):
    """The labels, and every second time with the two builds in the other order. Another program always comes first:
    what follows it finds the processor's caches full of its data, and that has to meet both builds equally often."""
    others = [label for label in labels if label not in ("old", "new")]
    builds = [label for label in labels if label in ("old", "new")]
    return others + (builds[::-1] if number % 2 else builds)


def add_options(parser):
    """What both scripts take. `--rest` below 0 leaves out the warm-up."""
    parser.add_argument("--root", required=True)
    parser.add_argument("--results", required=True, help="the folder with index.jsonl and raw/")
    parser.add_argument("--new", required=True, help="the build that is measured")
    parser.add_argument("--old", help="a second build, asked in turn with the first")
    parser.add_argument("--scratch", required=True, help="a folder under the root where files are made and removed")
    parser.add_argument("--temporary", required=True, help="an existing folder for a saved index")
    parser.add_argument("--rest", type=int, default=120, help="seconds of rest after the warm-up")
    parser.add_argument("--bursts", type=int, default=2, help="rounds with bursts and a loss of events, an even number; "
                        "0: a whole drive")
    parser.add_argument("--burst", type=int, default=common.BURST, help="files in a burst; another number is for trying out")
    parser.add_argument("--recovery", type=int, default=common.BURST, help="files made while the engine is held")


def builds(options):
    """label -> program; the old one first."""
    named = {"old": options.old, "new": options.new}
    for label, program in named.items():
        require(program is None or os.path.isfile(program), f"the {label} build is not there")
    return {label: program for label, program in named.items() if program}
