"""
E1's reference: the questions like those of `query-spike measure`, asked of the running Everything 1.4.

  python spikes/query/everything.py pick --folders FILE --out FILE       # the folder both hold in full
  python spikes/query/everything.py measure [--judged FILE] --results FILE
  python spikes/query/everything.py gate --kojast FILE... --everything FILE   # the table, by Gate S

FILE of `pick` holds names of the disk and stays outside the repository; the results hold figures only.
"""
import argparse
import json
import os
import statistics
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "everything15"))
import ipc  # noqa: E402

RUNS = 20
# The label that `query-spike` uses, the text for Everything, the order.
PLAIN = [(words or "(everything)", words, ipc.BY_NAME) for words in
         ("cargo.toml", "readme", "test", ".rs", ".json", "co", "e", "package json", "zzqqxxyyzz", "")]
FILTERS = [("ext:rs", "ext:rs", ipc.BY_NAME), ("ext:mp3;flac", "ext:mp3;flac", ipc.BY_NAME),
           ("test ext:rs", "test ext:rs", ipc.BY_NAME), ("only folders", "folder:", ipc.BY_NAME),
           ("e, only folders", "folder: e", ipc.BY_NAME), ("over 100 MB", "size:>100mb", ipc.BY_NAME),
           ("e, over 100 MB", "e size:>100mb", ipc.BY_NAME), ("changed today", "dm:today", ipc.BY_NAME),
           ("e, changed today", "e dm:today", ipc.BY_NAME)]
ORDERS = [(f"{words or '(everything)'} by {label}", words, order) for words in ("readme", "e", "")
          for label, order in (("name", ipc.BY_NAME), ("size", ipc.BY_SIZE_DOWN), ("time", ipc.BY_TIME_DOWN))]
JUDGED = [row for row in PLAIN if row[1] in ("e", "readme", "zzqqxxyyzz", "")] + \
         [row for row in FILTERS if "e," not in row[0] and row[1] != "test ext:rs"] + \
         [(f"e by {label}", "e", order) for label, order in (("size", ipc.BY_SIZE_DOWN), ("time", ipc.BY_TIME_DOWN))]

ORDINARY = {"code": 10, "whole-drive": 20}  # ms; Gate S in tracker/phase-4/plan.md
ORDERED = 25  # where all matches are ordered


def pick(options):
    client = ipc.Client()
    with open(options.folders, encoding="utf-8") as file:
        folders = [line.rstrip("\n").split("\t", 1) for line in file]
    print(f"{len(folders)} folders with 100,000 entries or more")
    for count, path in folders:
        count, theirs = int(count), client.total(f'"{path.rstrip(chr(92))}{chr(92)}"')
        if abs(count - theirs) <= 0.01 * count:
            with open(options.out, "w", encoding="utf-8") as file:
                file.write(path)
            print(f"picked: Kojast {count}, Everything {theirs}, difference {count - theirs:+d}")
            return
    print("no folder of 100,000 entries or more agrees within 1%: the comparison is missing")


def measure(options):
    if os.path.lexists(options.results):
        sys.exit("the results are there already; nothing is overwritten")
    client = ipc.Client()
    held = client.total("")
    below = ""
    if options.judged and os.path.exists(options.judged):
        with open(options.judged, encoding="utf-8") as file:
            below = f'"{file.read().strip().rstrip(chr(92))}{chr(92)}" '
    groups = [("plain", PLAIN, ""), ("filter", FILTERS, ""), ("order", ORDERS, "")]
    groups += [("judged", JUDGED, below)] if below else []
    out = []
    for group, asked, scope in groups:
        searched = client.total(scope) if scope else held
        for label, text, order in asked:
            client.query(scope + text, 100, order)  # not counted
            times = [client.query(scope + text, 100, order)[0] for _ in range(RUNS)]
            median = statistics.median(times)
            out.append({"group": group, "question": label, "total": client.total(scope + text), "searched": searched,
                        "held": held, "median_ms": round(median, 3), "min_ms": round(min(times), 3),
                        "max_ms": round(max(times), 3), "ms_per_million_searched": round(median * 1e6 / searched, 3),
                        "samples_ms": [round(t, 3) for t in times]})
            print(f"{group:<8} {label:<24} {out[-1]['total']:>8} of {searched:>8} {median:8.2f} ms")
    result = {"experiment": "E1", "program": "Everything " + client.version(), "started": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
              "clock": "a question over window messages, from sending it until its first 100 rows are in this process",
              "entries": held, "questions": out}
    with open(options.results, "x", encoding="utf-8", newline="\n") as file:
        json.dump(result, file, indent=1)
        file.write("\n")


def verdict(limit, median, ours, theirs, added):
    """Gate S. `ours` and `theirs` are on the folder both hold in full; None where the like was not asked there."""
    if median > 3 * limit or added > 8:
        return "drop it as designed"
    if median <= limit or (theirs is not None and ours <= theirs):
        return "build it" if added <= 2 else "ask the owner"
    return "over its limit, not compared: no verdict" if theirs is None else "rethink"


def judge(tree, q, ours, theirs):
    """(limit, verdict) of one question on one tree."""
    ordered = q["group"].startswith("order") or q["question"] in ("e by size", "e by time")
    limit = ORDERED if ordered else ORDINARY[tree["tree"]]
    if q["group"] == "plain":
        return limit, "reference"
    # Below that folder only the first 100 rows were asked for, so an order of every match has nothing to stand beside.
    label = q["question"].removesuffix(" by name") if q["group"] in ("filter", "order", "judged") else None
    return limit, verdict(limit, q["median_ms"], ours.get(label), theirs.get(label), tree["bytes_added_per_entry"])


def gate(options):
    def load(path):
        with open(path, encoding="utf-8") as file:
            return json.load(file)

    trees, reference = [load(path) for path in options.kojast], load(options.everything)
    asked = {(q["group"], q["question"]): q for q in reference["questions"]}
    theirs = {q["question"]: q["median_ms"] for q in reference["questions"] if q["group"] == "judged"}
    ours = {q["question"]: q["median_ms"] for tree in trees for q in tree["questions"] if q["group"] == "judged"}
    rows = {}
    for tree in trees:
        for q in tree["questions"]:
            rows.setdefault((q["group"], q["question"]), {})[tree["tree"]] = (q, *judge(tree, q, ours, theirs))

    def shown(q):
        return f"{q['median_ms']:.2f} ({q['ms_per_million_searched']:.2f}); {q['total']:,} of {q['searched']:,}"

    print("| Question | Everything 1.4 | Kojast, `C:\\Code` | Kojast, whole drive | Gate S |\n|---|---|---|---|---|")
    for (group, label), found in rows.items():
        cells = [shown(found[tree][0]) if tree in found else "" for tree in ORDINARY]
        said = " / ".join(dict.fromkeys(found[tree][2] for tree in ORDINARY if tree in found))
        other = asked.get((group, label))
        print(f"| {group}: {label} | {shown(other) if other else 'not asked'} | {' | '.join(cells)} | {said} |")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("what", choices=["pick", "measure", "gate"])
    for name in ("--folders", "--out", "--judged", "--results", "--everything"):
        parser.add_argument(name)
    parser.add_argument("--kojast", nargs="+")
    options = parser.parse_args()
    {"pick": pick, "measure": measure, "gate": gate}[options.what](options)


if __name__ == "__main__":
    main()
