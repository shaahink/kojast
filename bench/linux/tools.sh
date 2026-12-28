#!/usr/bin/env bash
# Build and try existing Linux tools on the corpus volume.
# Run in a --privileged ifs-bench:tools container with:
#   /corpus  corpus volume (read-write: the live-update tests create and remove /corpus/_livetest)
#   /src     folder holding the cloned repos (read-only)
#   /work    build volume
# Usage: tools.sh [anything] [fsearch] [everythingx]   (default: all)
set -u
C=/corpus
LIVE=$C/_livetest
want() { [ $# -eq 0 ] && return 0; return 1; }
SEL=" ${*:-anything fsearch everythingx} "
drop() { sync; echo 3 > /proc/sys/vm/drop_caches; }
now() { date +%s%N; }
ms() { echo $(( ($2 - $1) / 1000000 )); }
mem() { awk '/VmRSS|VmHWM|RssAnon/ {printf "%s %d MB  ", $1, $2/1024}' /proc/$1/status 2>/dev/null; echo; }
tv() { # tv <label> <cmd...>: wall time and peak RSS; stdout of the command goes to /tmp/out
  local label=$1; shift
  /usr/bin/time -f "$label: %e s wall, %M KB peak RSS, %U user, %S sys" "$@" 2>/tmp/err >/tmp/out; tail -1 /tmp/err
}
clone() { # clean copy of a mounted repo, without Windows build output
  [ -d /work/$1 ] || git -c safe.directory='*' clone -q --depth 1 file:///src/$1 /work/$1
}
live_test() { # live_test <label> <query command prefix...>: create, then delete a file and poll until the tool notices
  local label=$1; shift
  mkdir -p $LIVE; sleep 2
  local name="zzlive$RANDOM$RANDOM" s e found=0
  touch $LIVE/$name.txt; s=$(now)
  for i in $(seq 1 100); do
    if "$@" "$name" 2>/dev/null | grep -q "$name"; then e=$(now); found=1; break; fi; sleep 0.1
  done
  [ $found = 1 ] && echo "$label: new file visible after $(ms $s $e) ms" || echo "$label: new file NOT visible after 10 s"
  rm -f $LIVE/$name.txt; s=$(now); found=0
  for i in $(seq 1 100); do
    if ! "$@" "$name" 2>/dev/null | grep -q "$name"; then e=$(now); found=1; break; fi; sleep 0.1
  done
  [ $found = 1 ] && echo "$label: deletion visible after $(ms $s $e) ms" || echo "$label: deletion NOT visible after 10 s"
  # burst: 20,000 files in one folder, then count what the tool sees
  mkdir -p $LIVE/burst; s=$(now)
  ( cd $LIVE/burst && seq -f "zzburst%05g.tmp" 1 20000 | xargs touch )
  e=$(now); echo "$label: created 20000 files in $(ms $s $e) ms"
  for wait in 2 5 10 20; do
    sleep $wait; n=$("$@" zzburst 2>/dev/null | grep -c zzburst)
    echo "$label: burst files reported after +${wait}s: $n (output may be capped by the tool's result limit)"
  done
  rm -rf $LIVE
}

echo "kernel $(uname -r), cpus $(nproc), mem $(free -m | awk '/Mem:/{print $2}') MB, max_user_watches $(cat /proc/sys/fs/inotify/max_user_watches)"

# ------------------------------------------------------------------ anything (HrshD1eux), Rust
if [[ $SEL == *" anything "* ]]; then
  echo "=== anything v0.8.3 (HrshD1eux)"
  clone anything-hrsh && cd /work/anything-hrsh
  [ -x target/release/anything-cli ] || cargo build -q --release --locked -p anything-cli -p anything-service 2>&1 | tail -3
  B=/work/anything-hrsh/target/release
  if [ -x $B/anything-cli ]; then
    drop; tv "anything-cli --walk (cold, scan + 1 query)" $B/anything-cli --walk $C -n 5 "ext:dll kernel"; grep -E 'items|matches|ms' /tmp/out /tmp/err | tail -3
    tv "anything-cli --walk (warm, scan + 1 query)" $B/anything-cli --walk $C -n 5 "ext:dll kernel"; grep -E 'items|matches|ms' /tmp/out /tmp/err | tail -3
    echo "-- daemon"
    rm -f /work/any.snap; s=$(now)
    $B/anything-service --console --walk $C --snapshot /work/any.snap >/work/any.log 2>&1 &
    D=$!
    for i in $(seq 1 600); do st=$($B/anything-cli --status 2>&1); [[ $st == *"indexing: false"* && $st == *"indexed: "[1-9]* ]] && break; sleep 0.25; done
    e=$(now); echo "daemon ready after $(ms $s $e) ms: $st"; sleep 3
    echo "daemon memory: $(mem $D)"
    echo "inotify watches held: $(cat /proc/$D/fdinfo/* 2>/dev/null | grep -c '^inotify')"
    for q in kernel32 e "ext:dll" "*.dll" "report 2026" zzqqxxyyzz system config readme; do
      s=$(now); out=$($B/anything-cli -n 5 $q 2>&1 | tail -1); e=$(now); echo "  query '$q': wall $(ms $s $e) ms | $out"
    done
    s=$(now); out=$($B/anything-cli -n 5 --regex '^test.*\.py$' 2>&1 | tail -1); e=$(now); echo "  query regex: wall $(ms $s $e) ms | $out"
    s=$(now); out=$($B/anything-cli -n 5 --sort size --desc "ext:dll" 2>&1 | tail -1); e=$(now); echo "  query sort size desc ext:dll: wall $(ms $s $e) ms | $out"
    live_test "anything" $B/anything-cli -n 50
    echo "daemon memory after tests: $(mem $D)"
    kill -TERM $D 2>/dev/null; sleep 3; kill -KILL $D 2>/dev/null
    ls -l /work/any.snap 2>/dev/null | awk '{printf "snapshot: %.1f MB\n", $5/1048576}' || echo "no snapshot written"
    if [ -f /work/any.snap ]; then
      s=$(now); $B/anything-service --console --walk $C --snapshot /work/any.snap >/work/any2.log 2>&1 & D=$!
      for i in $(seq 1 600); do st=$($B/anything-cli --status 2>&1); [[ $st == *"indexing: false"* && $st == *"indexed: "[1-9]* ]] && break; sleep 0.25; done
      e=$(now); echo "restart with snapshot present: ready after $(ms $s $e) ms: $st"
      kill -KILL $D 2>/dev/null
    fi
    grep -iE 'warn|error|limit|overflow|ENOSPC' /work/any.log | sort | uniq -c | sort -rn | head -5
  else echo "anything build FAILED"; fi
fi

# ------------------------------------------------------------------ FSearch 0.3.x, C/GTK3
if [[ $SEL == *" fsearch "* ]]; then
  echo "=== FSearch $(git -c safe.directory='*' -C /src/fsearch describe --tags 2>/dev/null)"
  clone fsearch && cd /work/fsearch
  if [ ! -x build/src/fsearch ]; then meson setup build >/work/fsearch-meson.log 2>&1; grep -iE 'fanotify' /work/fsearch-meson.log | head -3; ninja -C build >/work/fsearch-ninja.log 2>&1 || tail -5 /work/fsearch-ninja.log; fi
  F=/work/fsearch/build/src/fsearch
  if [ -x $F ]; then
    mkdir -p ~/.config/fsearch ~/.local/share/fsearch
    printf '[Database]\nfolder_1_path=%s\nfolder_1_active=true\nfolder_1_monitor=false\n' $C > ~/.config/fsearch/fsearch.conf
    drop; tv "fsearch -u (cold)" $F -u; grep -iE 'finished|second|error' /tmp/out /tmp/err | tail -2
    tv "fsearch -u (warm)" $F -u; grep -iE 'finished|second|error' /tmp/out /tmp/err | tail -2
    ls -l ~/.local/share/fsearch/ | awk 'NR>1 {printf "database file %s: %.1f MB\n", $9, $5/1048576}'
    echo "-- GUI under Xvfb, typed queries (debug log gives ms per search)"
    export G_MESSAGES_DEBUG=all
    xvfb-run -a -s "-screen 0 1280x800x24" bash -c '
      '$F' >/work/fsearch-gui.log 2>&1 & P=$!
      for i in $(seq 1 120); do xdotool search --onlyvisible --class fsearch >/dev/null 2>&1 && break; sleep 0.5; done
      sleep 8
      echo "gui memory after database load: $(awk "/VmRSS|VmHWM/ {printf \"%s %d MB  \", \$1, \$2/1024}" /proc/$P/status)"
      W=$(xdotool search --onlyvisible --class fsearch | head -1)
      for q in kernel32 e .dll report zzqqxxyyzz; do
        xdotool windowfocus $W key ctrl+a type --delay 0 "$q"; sleep 2
      done
      echo "gui memory after queries: $(awk "/VmRSS|VmHWM/ {printf \"%s %d MB  \", \$1, \$2/1024}" /proc/$P/status)"
      kill $P 2>/dev/null
    ' 2>&1 | tail -4
    grep -iE 'search.*(ms|sec)|finished in|loaded.*in|entries' /work/fsearch-gui.log | sed -E 's#/[^ ]+##g' | tail -25
  else echo "fsearch build FAILED"; fi
fi

# ------------------------------------------------------------------ EverythingX, Go + SQLite FTS5
if [[ $SEL == *" everythingx "* ]]; then
  echo "=== EverythingX v1.3.0"
  clone everythingx && cd /work/everythingx
  export GOTOOLCHAIN=auto GOFLAGS=-buildvcs=false GOPATH=/work/go GOCACHE=/work/gocache
  [ -x ./everythingxd ] || { go build -tags fts5 -o everythingxd ./cmd/service 2>&1 | tail -3; go build -tags fts5 -o ev ./cmd/cli 2>&1 | tail -3; }
  if [ -x ./everythingxd ] && [ -x ./ev ]; then
    rm -f /work/evx.db*; drop; s=$(now)
    ./everythingxd --monitor_path $C --db_path /work/evx.db >/work/evx.log 2>&1 & D=$!
    last=-1; stable=0
    for i in $(seq 1 900); do
      sz=$(stat -c %s /work/evx.db 2>/dev/null || echo 0)
      if grep -qi 'scan complete' /work/evx.log && [ "$sz" = "$last" ]; then stable=$((stable+1)); else stable=0; fi
      [ $stable -ge 5 ] && break; last=$sz; sleep 1
      kill -0 $D 2>/dev/null || { echo "daemon exited early"; tail -5 /work/evx.log; break; }
    done
    e=$(now); echo "index complete and database quiet after $(ms $s $e) ms (includes 5 s settle)"
    grep -iE 'scan complete|elapsed|fanotify|error' /work/evx.log | sed -E 's#/corpus/[^ ]+##g' | tail -5
    echo "daemon memory: $(mem $D)"
    ls -l /work/evx.db* | awk '{printf "database %s: %.1f MB\n", $9, $5/1048576}'
    for q in kernel32 e .dll report zzqqxxyyzz; do
      s=$(now); n=$(./ev -d /work/evx.db "$q" 2>/dev/null | wc -l); e=$(now); echo "  ev '$q': $n lines, wall $(ms $s $e) ms"
    done
    live_test "everythingx" ./ev -d /work/evx.db
    echo "daemon memory after tests: $(mem $D)"
    kill -TERM $D 2>/dev/null; sleep 2; kill -KILL $D 2>/dev/null
  else echo "everythingx build FAILED"; fi
fi
echo "=== done"
