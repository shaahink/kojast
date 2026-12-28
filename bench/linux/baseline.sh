#!/usr/bin/env bash
# Walk and locate baselines on the corpus volume. Run in a --privileged container
# (needed to drop the page cache) with the corpus mounted at /corpus.
set -u
C=/corpus
drop() { sync; echo 3 > /proc/sys/vm/drop_caches; }
t() { # t <label> <cmd...>  -> wall seconds and peak RSS
  local label=$1; shift
  /usr/bin/time -f "$label: %e s wall, %M KB peak RSS, %U user, %S sys" "$@" 2>&1 >/tmp/out | tail -1
}

echo "kernel $(uname -r), cpus $(nproc), fs $(stat -f -c %T $C), inotify max_user_watches $(cat /proc/sys/fs/inotify/max_user_watches)"

echo "== plain walk (names only)"
drop; t "find cold" find $C; wc -l < /tmp/out
t "find warm" find $C
drop; t "fd cold (8 threads)" fd -H -I . $C
t "fd warm (8 threads)" fd -H -I . $C
t "fd warm (1 thread)" fd -H -I -j1 . $C

echo "== walk + stat (size and mtime for every entry)"
drop; t "find+stat cold" find $C -printf '%s %T@\n'
t "find+stat warm" find $C -printf '%s %T@\n'

echo "== plocate"
drop; t "updatedb cold" updatedb -U $C -o /work/plocate.db --require-visibility no
t "updatedb warm (full rebuild)" updatedb -U $C -o /work/plocate.db --require-visibility no
ls -l /work/plocate.db | awk '{printf "db size: %.1f MB\n", $5/1048576}'
for q in kernel32 e .dll "report" zzqqxxyyzz; do
  s=$(date +%s%N); n=$(plocate -d /work/plocate.db -i -c -- "$q"); e=$(date +%s%N)
  echo "plocate -i -c '$q': $n matches, $(( (e - s) / 1000000 )) ms"
done
s=$(date +%s%N); n=$(plocate -d /work/plocate.db -c --regex '^.*/test.*\.py$'); e=$(date +%s%N)
echo "plocate regex: $n matches, $(( (e - s) / 1000000 )) ms"
