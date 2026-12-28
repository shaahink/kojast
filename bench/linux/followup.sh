#!/usr/bin/env bash
# Follow-up checks: (1) is anything's missed new file a stale result cache or a missed event?
# (2) FSearch query latency, typing into the GUI under Xvfb with pointer focus.
# Same container setup as tools.sh.
set -u
C=/corpus
B=/work/anything-hrsh/target/release
now() { date +%s%N; }

echo "=== anything: live updates, one fresh query per check (no repeated query, so no cached answer)"
$B/anything-service --console --walk $C --snapshot /work/any.snap >/work/any3.log 2>&1 & D=$!
for i in $(seq 1 600); do st=$($B/anything-cli --status 2>&1); [[ $st == *"indexing: false"* && $st == *"indexed: "[1-9]* ]] && break; sleep 0.25; done
echo "ready: $st"; sleep 5
echo "inotify watches held: $(cat /proc/$D/fdinfo/* 2>/dev/null | grep -c '^inotify wd')   fanotify marks: $(cat /proc/$D/fdinfo/* 2>/dev/null | grep -c '^fanotify')   threads: $(ls /proc/$D/task | wc -l)"
OLD=$(find $C -mindepth 3 -maxdepth 3 -type d | head -1)
a="zzoldA$RANDOM"; touch "$OLD/$a.txt"; sleep 3
echo "A. file created in a folder that existed at scan time, queried once after 3 s: $($B/anything-cli -n 5 $a 2>&1 | tail -1)"
mkdir -p $C/_live2; sleep 3
b="zznewB$RANDOM"; touch $C/_live2/$b.txt; sleep 3
echo "B. file created in a folder made after the scan, queried once after 3 s:      $($B/anything-cli -n 5 $b 2>&1 | tail -1)"
c="zzrenC$RANDOM"; mv "$OLD/$a.txt" "$OLD/$c.txt"; sleep 3
echo "C. rename, new name queried once after 3 s:                                 $($B/anything-cli -n 5 $c 2>&1 | tail -1)"
echo "C. rename, old name queried again (was queried before, so may be cached):   $($B/anything-cli -n 5 $a 2>&1 | tail -1)"
rm -f "$OLD/$c.txt"; rm -rf $C/_live2; sleep 3
echo "D. after delete, name queried again:                                        $($B/anything-cli -n 5 $c 2>&1 | tail -1)"
echo "status: $($B/anything-cli --status 2>&1)"
kill -KILL $D 2>/dev/null

echo "=== FSearch: typed queries under Xvfb"
F=/work/fsearch/build/src/fsearch
mkdir -p ~/.config/fsearch ~/.local/share/fsearch
printf '[Database]\nfolder_1_path=%s\nfolder_1_active=true\nfolder_1_monitor=false\n' $C > ~/.config/fsearch/fsearch.conf
$F -u >/dev/null 2>&1
export G_MESSAGES_DEBUG=all
xvfb-run -a -s "-screen 0 1280x800x24" bash -c '
  '$F' >/work/fsearch-gui.log 2>&1 & P=$!
  for i in $(seq 1 120); do xdotool search --onlyvisible --class fsearch >/dev/null 2>&1 && break; sleep 0.5; done
  sleep 8
  # No window manager: keyboard focus follows the pointer, so park it on the window and use Ctrl+F.
  xdotool mousemove 400 300; sleep 0.5; xdotool key ctrl+f; sleep 0.5
  for q in kernel32 e .dll report zzqqxxyyzz "report 2026"; do
    xdotool key ctrl+a; xdotool type --delay 20 "$q"; sleep 2.5
  done
  kill $P 2>/dev/null
'
grep -E 'index_store\] search' /work/fsearch-gui.log | sed -E 's/^.*search "/search "/' | grep -v '^search "":' | tail -40
echo "=== done"
