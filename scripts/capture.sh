#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

out="${1:?usage: scripts/capture.sh <output.png> [seconds]}"
wait_seconds="${2:-20}"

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
