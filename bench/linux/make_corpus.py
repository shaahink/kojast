"""Recreate a Windows file tree on Linux from an Everything EFU export.

Usage: python3 make_corpus.py <index.efu> <dest-root>

Every folder and file is created with its real name, sparse size and
modified time, so Linux tools index the same names as Everything does
on Windows. No file content is copied. "C:\\a\\b" becomes <dest>/C/a/b.
"""
import csv
import os
import sys
import time

DIR_ATTR = 0x10
EPOCH_DIFF = 116444736000000000  # FILETIME ticks between 1601 and 1970


def to_ns(filetime):
    return max(0, (int(filetime) - EPOCH_DIFF) * 100) if filetime else None


def main(efu, dest):
    csv.field_size_limit(1 << 30)
    made = set()
    dir_times = []
    files = dirs = skipped = 0
    t0 = time.time()

    def ensure(d):
        if d not in made:
            os.makedirs(d, exist_ok=True)
            made.add(d)

    with open(efu, encoding="utf-8-sig", newline="") as f:
        reader = csv.reader(f)
        next(reader)
        for row in reader:
            full, size, mtime, _ctime, attr = (row + [""] * 5)[:5]
            parts = full.replace(":", "", 1).split("\\")
            if any(len(p.encode("utf-8", "surrogateescape")) > 255 or p in ("", ".", "..") for p in parts):
                skipped += 1
                continue
            path = os.path.join(dest, *parts)
            ns = to_ns(mtime)
            try:
                if int(attr or 0) & DIR_ATTR:
                    ensure(path)
                    dirs += 1
                    if ns is not None:
                        dir_times.append((path, ns))
                else:
                    ensure(os.path.dirname(path))
                    fd = os.open(path, os.O_CREAT | os.O_WRONLY, 0o644)
                    try:
                        if size and int(size):
                            os.ftruncate(fd, int(size))
                        if ns is not None:
                            os.utime(fd, ns=(ns, ns))
                    finally:
                        os.close(fd)
                    files += 1
            except OSError:
                skipped += 1
            if (files + dirs) % 200000 == 0:
                print(f"  {files + dirs:,} entries, {time.time() - t0:.0f}s", flush=True)

    # Folder times last, deepest first, because creating children changes them.
    for path, ns in sorted(dir_times, key=lambda x: -x[0].count("/")):
        try:
            os.utime(path, ns=(ns, ns))
        except OSError:
            pass
    print(f"created files={files:,} folders={dirs:,} skipped={skipped:,} in {time.time() - t0:.0f}s")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
