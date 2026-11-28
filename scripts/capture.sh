#!/usr/bin/env bash
# Runs Swab, lets it scan this Mac (read only: the scan never writes), captures its window to a PNG and
# quits it. Nothing is cleaned: the capture is taken before any click.
#
#   scripts/capture.sh <output.png> [seconds-to-wait-after-the-window]
#
# SWAB_BIN selects the binary (default: target/release/swab, else debug).
set -euo pipefail
cd "$(dirname "$0")/.."

out="${1:?usage: scripts/capture.sh <output.png> [seconds]}"
wait_seconds="${2:-20}"
# The capture hooks (SWAB_HOME, SWAB_APPEARANCE, …) exist only with the `capture` feature.
nice -n 10 cargo build --release -p swab --features capture
bin="${SWAB_BIN:-}"
if [ -z "$bin" ]; then
  if [ -x target/release/swab ]; then bin=target/release/swab; else bin=target/debug/swab; fi
fi
helper="${TMPDIR:-/tmp}/swab-window-id"
if [ ! -x "$helper" ] || [ scripts/window-id.swift -nt "$helper" ]; then
  swiftc -O -o "$helper" scripts/window-id.swift
fi

log=$(mktemp -t swab-capture)
nice -n 10 "$bin" >"$log" 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; rm -f "$log"' EXIT

window_id=
for _ in $(seq 1 50); do
  # By process id: another Swab may be open beside this one.
  if window_id="$("$helper" swab "$pid" 2>/dev/null)"; then break; fi
  if ! kill -0 "$pid" 2>/dev/null; then
    echo "Swab exited before showing a window:" >&2
    cat "$log" >&2
    exit 1
  fi
  sleep 0.2
done
[ -n "$window_id" ] || { echo "no Swab window after 10 s" >&2; exit 1; }
sleep "$wait_seconds"
mkdir -p "$(dirname "$out")"
screencapture -x -o -l "$window_id" "$out"
echo "captured window $window_id of pid $pid to $out"
