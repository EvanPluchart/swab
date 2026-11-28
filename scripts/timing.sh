#!/usr/bin/env bash
# Starts the release binary with SWAB_TIMING=1 and an immediate scan, prints its timing lines, quits it.
# Read only: the scan never writes. Usage: scripts/timing.sh [runs]
set -euo pipefail
cd "$(dirname "$0")/.."
for _ in $(seq "${1:-3}"); do
  log=$(mktemp -t swab-timing)
  SWAB_TIMING=1 SWAB_SCAN_AT_START=1 nice -n 10 target/release/swab 2>"$log" &
  pid=$!
  for _ in $(seq 120); do grep -q "scan done" "$log" && break; sleep 0.5; done
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  grep "swab timing" "$log" | tr '\n' ' '
  echo
  rm -f "$log"
done
