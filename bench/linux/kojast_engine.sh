#!/usr/bin/env bash
# Kojast's engine on the corpus volume (1.15 million entries, ext4), in the container, as an ordinary
# user. Run on the host, from anywhere (Git Bash on Windows):
#   bench/linux/kojast_engine.sh bench/results/raw/NAME.log
# What is measured is in kojast_engine.py; this builds a release in the build volume and runs it twice:
#   1. as the system is: scan, searches, a burst, memory, the feed's counts;
#   2. with a watch limit far too low. The limit is set in a user namespace of its own, which needs no
#      root and no capability, but the container's system-call filter and its cover over /proc/sys have
#      to be off for that second run. Nothing changes outside that namespace.
# The corpus is mounted read-only at /watched/corpus. The burst goes to an empty volume beside it,
# /watched/burst, and /watched is the root that is watched, so the burst is under the same index.
# With RECOVERY=1 only this instead: the feed is made to lose events, and the time until the index is right again.
# Exit code 1 if a section failed.
set -u -o pipefail
export MSYS_NO_PATHCONV=1
REPORT=${1:?usage: kojast_engine.sh REPORT}
REST=${REST:-120}    # seconds of rest between the warm-up and the measurement
LOW=${LOW:-10000}    # watches allowed in the second run
BURST=${BURST:-20000}            # files in a burst; another number is for trying out
CORPUS=${CORPUS:-ifs-corpus}     # the volume to measure on; another one is for trying out
HERE=$(cd "$(dirname "$0")/../.." && { pwd -W 2>/dev/null || pwd; })
COMMIT=$(git -C "$HERE" rev-parse --short HEAD)
[ -z "$(git -C "$HERE" status --porcelain -- crates)" ] || COMMIT="$COMMIT, crates/ changed since"

inside() { # inside "<docker options>" <command as the ordinary user>
  # shellcheck disable=SC2086
  docker run --rm $1 -v "$HERE:/src:ro" -v ifs-build:/build -v "$CORPUS:/watched/corpus:ro" -v /watched/burst \
    ifs-bench:tools bash -c "install -d -o 1000 -g 1000 /build/kojast-user /watched/burst && cd /src && \
      exec setpriv --reuid 1000 --regid 1000 --clear-groups env HOME=/build/kojast-user PYTHONDONTWRITEBYTECODE=1 \
      CARGO_HOME=/build/kojast-user/cargo RUSTUP_HOME=/build/kojast-user/rustup \
      CARGO_TARGET_DIR=/build/kojast-user/target $2"
}
MEASURE="python3 bench/linux/kojast_engine.py --kojast /build/kojast-user/target/release/kojast --commit '$COMMIT' --burst $BURST"

inside "" "cargo build --release --locked -p kojast" || exit 1
if [ -n "${RECOVERY:-}" ]; then
  inside "" "$MEASURE --rest $REST --recovery" | tee "$REPORT"
  exit "${PIPESTATUS[0]}"
fi
code=0
{
  inside "" "$MEASURE --rest $REST" || code=1
  echo
  inside "--security-opt seccomp=unconfined --security-opt systempaths=unconfined" \
    "unshare --user --map-root-user $MEASURE --low-limit $LOW" || code=1
  exit $code
} | tee "$REPORT"
exit "${PIPESTATUS[0]}"
