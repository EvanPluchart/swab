#!/usr/bin/env bash
# What Swab costs while it waits in the menu bar: average CPU and resident memory over a period, with
# the panel closed or open (and kept open). Read only: the panel's scan never writes.
#   scripts/idle-cost.sh closed|open [seconds]
set -euo pipefail
cd "$(dirname "$0")/.."
mode="${1:?usage: scripts/idle-cost.sh closed|open [seconds]}"
seconds="${2:-300}"
nice -n 10 cargo build --release -p swab --features capture
case "$mode" in
  closed) export SWAB_PANEL_CLOSED=1 ;;
  open) export SWAB_PANEL_PINNED=1 ;;
  *) echo "closed or open" >&2; exit 2 ;;
esac
target/release/swab >/dev/null 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true' EXIT
cpu_seconds() { ps -o time= -p "$pid" | awk -F'[:.]' '{ print $1 * 60 + $2 + $3 / 100 }'; }
sleep 10 # start-up (the first scan, panel open) is not what an idle day costs
start=$(cpu_seconds)
rss_sum=0 rss_max=0 samples=0
for _ in $(seq $((seconds / 30))); do
  sleep 30
  rss=$(ps -o rss= -p "$pid" | tr -d ' ')
  rss_sum=$((rss_sum + rss)); samples=$((samples + 1))
  [ "$rss" -gt "$rss_max" ] && rss_max=$rss
done
end=$(cpu_seconds)
awk -v mode="$mode" -v s="$start" -v e="$end" -v t="$seconds" -v sum="$rss_sum" -v n="$samples" -v max="$rss_max" 'BEGIN {
  printf "panel %s: %.2f s of CPU in %d s = %.3f %% CPU on average; memory %.0f MB on average, %.0f MB at most\n",
    mode, e - s, t, (e - s) / t * 100, sum / n / 1024, max / 1024
}'
