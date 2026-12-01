# Measurements

Release builds, warm file cache, `nice -n 10`, on the owner's Mac (Apple Silicon, 11 cores). The scan is
read only. Tools: `cargo run --release -p swab-core --example scan_time` (the engine alone, on `HOME`) and
`scripts/timing.sh` (the app: first frame and end of scan, `SWAB_TIMING=1`).

## Scan (engine)

| Data | v1 (`21a41c3`) | v2 | |
| --- | --- | --- | --- |
| Synthetic home, 218,600 files, cloned pnpm store (`HOME=… scan_time`, 5 runs) | 370–412 ms | 312–360 ms | v1 built in a worktree, same data; v2 reads each store file's private bytes |
| This Mac, before the owner's first clean-up (2026-11-28 14:51) | 4.1–4.3 s (6.5 s cold) | 1.7–1.9 s, not comparable | the pnpm store was being emptied around these v2 runs (its folder changed at 14:52:11): not established as the same data |

An earlier v2 figure, 153–171 ms, was measured while the developer-downloads rule did not ask for the
private bytes (a slip, fixed before the first release): the clone check costs about half the gain.

v2 shares the folders still to read between 3 threads, so one big item (a 7 GB store) no longer runs
on one thread; one `lstat` per entry, plus one `getattrlist` per file only where clones happen.

## Deeper catalogue (part A, 2026-12-01)

`scan_time` on this Mac, release build, warm cache. Other apps kept the machine busy (load average shown).

| | Before part A | Part A, search on one thread | Part A, search on three threads |
| --- | --- | --- | --- |
| Whole scan | 0.37–0.46 s (1.0 s cold) | 21–35 s (load 10–16) | 16.8–17.9 s (load 19–27), 11.2–11.7 s (load 11–12) |
| Found | 1.9 GB in 3 categories | 133 GB in 10 categories | same |

At load 11, 6.5–6.9 s go to the project build folders (walk of the home folder, then the size of
43 GB of `target/` and `node_modules`), 4.7 s to the simulators (13 GB), 2 s to the app-data caches,
2.5 s to `~/.cache`. A first version took over ten minutes: for each entry of a folder it looked for the
project file among all the entries before checking the entry's own name. The target was under 15 s;
categories show in the panel as each one is done.

## Sizes that come back

| Item | v1 | v2 |
| --- | --- | --- |
| pnpm store on this Mac, before the clean-up | 7.38 GB counted | — (emptied by the clean-up before v2 could read it) |
| v1's default selection on this Mac, then the owner's clean-up | 14 GB announced | free space rose 34 → 42 GiB (about 8.6 GB): consistent with a 7.38 GB store made of clones freeing little |
| Synthetic pnpm store whose files are APFS clones in a project | 315 MB | 0 bytes (removing it frees nothing) |
| Two hard links to one file inside an item | counted twice | counted once (test) |
| A file also hard-linked outside the item | counted | not counted (test) |

pnpm on this Mac imports packages as APFS clones (every store file has one link), not hard links:
the clone check is what makes its size honest.

A demonstration clean-up of 552 MB on a made-up home of real (not cloned) files: macOS then showed
552 MB more free space (`docs/screenshots/v2-result-light.png`). On a home copied with `cp -c`
(clones) the same clean-up had shown 12 KB more: removing clones frees nothing, as v2 now counts.

## App

| | v1 | v2 |
| --- | --- | --- |
| First frame after launch (`scripts/timing.sh`, 3 runs) | 150–250 ms | 116–235 ms |
| Scan done after launch, this Mac now | — (scan on click) | 285–391 ms |
| Binary in the bundle | 20.3 MB (`release`) | 15.9 MB (`release-lto`) |
| `dist/Swab.app` | 20 MB | 16 MB |

The `release-lto` profile (thin LTO, full strip) changed neither the first frame (116–173 ms warm) nor the
scan; it is used for the bundle only, since it takes 2 min 18 s to build from scratch.

## Waiting in the menu bar (v3)

`scripts/idle-cost.sh closed|open 300`: the release build with the `capture` hooks, started on this Mac,
left 10 s to settle, then 300 s measured: CPU time from `ps -o time=` at both ends, resident memory
from `ps -o rss=` every 30 s.

| Panel | CPU on average | Memory on average | Memory at most |
| --- | --- | --- | --- |
| Closed (`SWAB_PANEL_CLOSED=1`) | 0.033 % (0.10 s in 300 s) | 31 MB | 37 MB |
| Open and kept open (`SWAB_PANEL_PINNED=1`) | 0.95 % (2.85 s in 300 s) | 72 MB | 96 MB |

Closed, Swab has no window and only reads the free space once a minute. Open, the gauges and the busy
apps are read every 2 s (one `ioreg` process each time for the GPU).
