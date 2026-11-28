# Measurements

Release builds, warm file cache, `nice -n 10`, on the owner's Mac (Apple Silicon, 11 cores). The scan is
read only. Tools: `cargo run --release -p swab-core --example scan_time` (the engine alone, on `HOME`) and
`scripts/timing.sh` (the app: first frame and end of scan, `SWAB_TIMING=1`).

## Scan (engine)

| Data | v1 (`21a41c3`) | v2 | |
| --- | --- | --- | --- |
| Synthetic home, 218,600 files, cloned pnpm store (`HOME=… scan_time`, 5 runs) | 370–412 ms | 153–171 ms | v1 built in a worktree, same data |
| This Mac, before the owner's first clean-up (2026-11-28 14:51) | 4.1–4.3 s (6.5 s cold) | 1.7–1.9 s | v2 without the clone sizes at that point; the data then changed |

v2 shares the folders still to read between 3 threads, so one big item (a 7 GB store) no longer runs
on one thread; one `lstat` per entry, plus one `getattrlist` per file only where clones happen.

## Sizes that come back

| Item | v1 | v2 |
| --- | --- | --- |
| pnpm store on this Mac, before the clean-up | 7.38 GB counted | — (emptied by the clean-up before v2 could read it) |
| Synthetic pnpm store whose files are APFS clones in a project | 315 MB | 0 bytes (removing it frees nothing) |
| Two hard links to one file inside an item | counted twice | counted once (test) |
| A file also hard-linked outside the item | counted | not counted (test) |

pnpm on this Mac imports packages as APFS clones (every store file has one link), not hard links:
the clone check is what makes its size honest.

## App

| | v1 | v2 |
| --- | --- | --- |
| First frame after launch (`scripts/timing.sh`, 3 runs) | 150–250 ms | 116–235 ms |
| Scan done after launch, this Mac now | — (scan on click) | 285–391 ms |
| Binary in the bundle | 20.3 MB (`release`) | 15.9 MB (`release-lto`) |
| `dist/Swab.app` | 20 MB | 16 MB |

The `release-lto` profile (thin LTO, full strip) changed neither the first frame (116–173 ms warm) nor the
scan; it is used for the bundle only, since it takes 2 min 18 s to build from scratch.
