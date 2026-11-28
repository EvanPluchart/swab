# Gauges and busy apps

`crates/swab/src/gauges.rs`. Sampled every 2 s while the panel shows, never while it is closed.

- **Memory and CPU** come from `sysinfo` (already in the lock through GPUI), which keeps that code free
  of `unsafe`. Processor figures compare two samples: the first one after a new sampler reads zero.
- **GPU** is the "Device Utilization %" the driver publishes in the IOKit registry, read with
  `/usr/sbin/ioreg -r -c IOAccelerator` (one short process per reading; IOKit calls would replace it if
  it showed in the measurements). With several GPUs, the busiest. Where no driver publishes it, the
  gauge says "not reported". There is no public per-app GPU figure.
- **Busy apps.** Processes are summed per app bundle: the outermost `.app` in the executable's path, so
  helpers count for their app. Processes outside any app are left out, and so is Swab itself. CPU is a
  percentage of one core, as Activity Monitor counts.
- **Captures** use `SWAB_DEMO_GAUGES`: fixed figures, Apple's own apps, a plain Mac name, so committed
  pictures show neither a real Mac's name nor its apps.
- Measured cost: panel closed 0.033 % CPU and 31 MB; panel open 0.95 % and 72 MB (`docs/BENCH.md`).
