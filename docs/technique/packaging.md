# Packaging, captures and measurements

- **Capture hooks** (`SWAB_HOME`, `SWAB_APPEARANCE`, `SWAB_WINDOW_SIZE`, `SWAB_EXPAND`,
  `SWAB_PREVIEW_CONFIRMATION`, `SWAB_DEMO_CLEAN`, `SWAB_DEMO_SLOW_MS`, `SWAB_DEMO_GAUGES`,
  `SWAB_PANEL_CLOSED`, `SWAB_PANEL_PINNED`, `SWAB_TIMING`) exist only with the `capture` feature.
  `SWAB_DEMO_CLEAN` cleans without asking, so it also refuses any home outside the temporary folder.
  The bundle is built without the feature and refuses a binary whose strings name any `SWAB_` variable.
- **The bundle profile** `release-lto` (thin LTO, full strip) is a quarter smaller than `release` at the
  same start-up; daily builds and captures keep `release`.
- **The launch check** picks only a Swab process that did not exist before its `open`: one someone runs
  from `dist/` has the same path and a lower pid, and must never be taken for it, nor stopped. It polls
  every 0.2 s, since the panel closes as soon as focus moves. Under `set -euo pipefail`, a `pgrep` that
  finds nothing ends a script silently: it is written `{ pgrep … || true; }`.
- **Window captures** (`scripts/window-id.swift`) take the largest on-screen window of the process:
  the panel floats above layer 0, and GPUI keeps a hidden 500 × 500 helper window.
- **The disk image's layout** is written by `packaging/macos/make-dmg-layout.py` without Finder: a
  "Bud1" buddy-allocated `.DS_Store` with a fixed layout (32-byte header, the DSDB header at 0x40, one
  4 KiB leaf at 0x1000, the allocator's root at 0x2000, the free lists that layout leaves). The leaf holds
  the window (`bwsp`), the icon view (`icvp`, with a version-2 Mac alias to the background on the volume
  named "Swab"; a fixed date, since Finder finds the picture by the volume's name and the path), `vSrn`
  and one `Iloc` per icon, sorted by name then code. The background's labels are drawn by Finder in
  black or white, so the picture stays near a relative luminance of 0.18.
- **hdiutil** now and then fails on a busy machine: five tries per step.
