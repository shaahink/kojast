"""Name and tree statistics from an Everything EFU export.

Usage: python -I corpus_stats.py <index.efu>

Prints aggregate figures only (no file names), to size an index layout:
name-arena bytes, dedup potential, parent fan-out, field widths.
"""
import csv
import statistics
import sys
from collections import Counter

DIR_ATTR = 0x10


def pct(sorted_vals, p):
    return sorted_vals[min(len(sorted_vals) - 1, int(len(sorted_vals) * p))]


def main(path):
    csv.field_size_limit(1 << 30)
    files = dirs = 0
    name_u8 = []           # utf-8 byte length of each entry name
    name_u16_total = 0
    path_u8_total = 0
    non_ascii = 0
    too_long = 0
    names = Counter()      # exact name -> occurrences
    folded = set()
    exts = Counter()
    depths = Counter()
    children = Counter()   # parent path -> child count
    size_over_u32 = 0
    size_zero = 0
    sizes = []
    mtimes = set()

    with open(path, encoding="utf-8-sig", newline="") as f:
        reader = csv.reader(f)
        next(reader)
        for row in reader:
            full, size, mtime, _ctime, attr = (row + [""] * 5)[:5]
            is_dir = bool(int(attr or 0) & DIR_ATTR)
            cut = full.rfind("\\")
            parent, name = (full[:cut], full[cut + 1:]) if cut >= 0 else ("", full)
            if is_dir:
                dirs += 1
            else:
                files += 1
                dot = name.rfind(".")
                exts[name[dot + 1:].lower() if dot > 0 else ""] += 1
                s = int(size or 0)
                sizes.append(s)
                if s == 0:
                    size_zero += 1
                if s > 0xFFFFFFFF:
                    size_over_u32 += 1
            b = name.encode("utf-8", "surrogatepass")
            name_u8.append(len(b))
            name_u16_total += len(name.encode("utf-16-le", "surrogatepass"))
            path_u8_total += len(full.encode("utf-8", "surrogatepass"))
            if len(b) != len(name):
                non_ascii += 1
            if len(b) > 255:
                too_long += 1
            names[name] += 1
            folded.add(name.lower())
            depths[full.count("\\")] += 1
            children[parent] += 1
            if mtime:
                mtimes.add(int(mtime))

    n = files + dirs
    name_u8.sort()
    total_name = sum(name_u8)
    distinct_bytes = sum(len(k.encode("utf-8", "surrogatepass")) for k in names)
    fan = sorted(children.values())
    sizes.sort()
    top_ext = exts.most_common(10)

    def mb(x):
        return f"{x / 1048576:.1f} MB"

    print(f"entries            {n:,}  (files {files:,}, folders {dirs:,})")
    print(f"name bytes utf-8   total {mb(total_name)}  mean {total_name / n:.1f}  "
          f"median {pct(name_u8, .5)}  p95 {pct(name_u8, .95)}  p99 {pct(name_u8, .99)}  max {name_u8[-1]}")
    print(f"name bytes utf-16  total {mb(name_u16_total)}  mean {name_u16_total / n:.1f}")
    print(f"full-path bytes    total {mb(path_u8_total)}  mean {path_u8_total / n:.1f}")
    print(f"non-ascii names    {non_ascii:,} ({100 * non_ascii / n:.2f}%)   names >255 utf-8 bytes: {too_long}")
    print(f"distinct names     {len(names):,} ({100 * len(names) / n:.1f}% of entries)  "
          f"bytes {mb(distinct_bytes)} ({100 * distinct_bytes / total_name:.1f}% of all name bytes)")
    print(f"distinct folded    {len(folded):,}")
    top = names.most_common(5)
    print("most repeated name counts: " + ", ".join(str(c) for _, c in top))
    print(f"depth              mean {sum(d * c for d, c in depths.items()) / n:.1f}  max {max(depths)}")
    print(f"children per dir   dirs-with-children {len(fan):,}  mean {statistics.mean(fan):.1f}  "
          f"median {pct(fan, .5)}  p99 {pct(fan, .99)}  max {fan[-1]}")
    print(f"extensions         distinct {len(exts):,}  top10 cover {100 * sum(c for _, c in top_ext) / files:.1f}% of files: "
          + ", ".join(f"{e or '(none)'}={c}" for e, c in top_ext))
    print(f"file sizes         zero {size_zero:,}  >4GiB {size_over_u32:,}  median {pct(sizes, .5):,}  p99 {pct(sizes, .99):,}")
    print(f"distinct mtimes    {len(mtimes):,}")
    print()
    print("layout arithmetic (bytes per entry):")
    fixed = 4 + 4 + 5 + 4  # name offset, parent index, size (40-bit), mtime (seconds, u32)
    print(f"  names once, no dedup : {total_name / n:.1f} name + 1 terminator/len + {fixed} fixed = {total_name / n + 1 + fixed:.1f}")
    print(f"  names deduplicated   : {distinct_bytes / n:.1f} name + {len(names) / n:.2f} len + {fixed} fixed = "
          f"{distinct_bytes / n + len(names) / n + fixed:.1f}")
    print(f"  full paths stored    : {path_u8_total / n:.1f} path + 13 fixed = {path_u8_total / n + 13:.1f}")
    print(f"  + each pre-sorted order adds 4.0")


if __name__ == "__main__":
    main(sys.argv[1])
