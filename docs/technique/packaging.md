# Packaging, captures and measurements

- **Capture hooks** (`SWAB_HOME`, `SWAB_APPEARANCE`, `SWAB_WINDOW_SIZE`, `SWAB_EXPAND`,
  `SWAB_PREVIEW_CONFIRMATION`, `SWAB_DEMO_CLEAN`, `SWAB_DEMO_SLOW_MS`, `SWAB_DEMO_GAUGES`,
  `SWAB_PANEL_CLOSED`, `SWAB_PANEL_PINNED`, `SWAB_TIMING`) exist only with the `capture` feature.
  `SWAB_DEMO_CLEAN` cleans without asking, so it also refuses any home outside the temporary folder.
  With it, `SWAB_DEMO_SLOW_MS` slows the clean-up only, not the scan, so its capture catches the
  progress.
  The bundle is built without the feature and refuses a binary whose strings name any `SWAB_` variable.
- **The bundle profile** `release-lto` (thin LTO, full strip) is a quarter smaller than `release` at the
  same start-up; daily builds and captures keep `release`.
- **The launch check** picks only a Swab process that did not exist before its `open`: one someone runs
  from `dist/` has the same path and a lower pid, and must never be taken for it, nor stopped. It polls
  every 0.2 s, since the panel closes as soon as focus moves. Under `set -euo pipefail`, a `pgrep` that
  finds nothing ends a script silently: it is written `{ pgrep … || true; }`.
- **Window captures** (`scripts/window-id.swift`) take the largest on-screen window of the process:
  the panel floats above layer 0, and GPUI keeps a hidden 500 × 500 helper window; the menu bar item is tiny and loses on area. Given a pid, only
  that process's windows count: the owner's own Swab may be open beside it.
- **The disk image's layout** is written by `packaging/macos/make-dmg-layout.py` without Finder: a
  "Bud1" buddy-allocated `.DS_Store` with a fixed layout (32-byte header, the DSDB header at 0x40, one
  4 KiB leaf at 0x1000, the allocator's root at 0x2000, the free lists that layout leaves; a block's address is its offset ORed with log2 of its size). The
  leaf holds
  the window (`bwsp`), the icon view (`icvp`, with a version-2 Mac alias to the background on the volume
  named "Swab"; a fixed date, since Finder finds the picture by the volume's name and the path), `vSrn`
  and one `Iloc` per icon, sorted by name (case-insensitive) then code. The background's labels are drawn by Finder in
  black or white, so the picture stays near a relative luminance of 0.18. The window's bounds show the
  640 × 400 background, its height counting the 28-point title bar; the icon centres are where the
  background's arrow is drawn between.
- **The disk image** is made read-write, completed while mounted out of Finder's sight (`-nobrowse`),
  then compressed. hdiutil leaves out the source folder's `.DS_Store`, so the layout is copied onto the
  mounted volume, and the volume shows `.VolumeIcon.icns` once its root carries the custom-icon Finder
  flag. The finished image is then mounted read-only and checked as a user would see it: the layout,
  the background, the volume icon and its flag, the Applications link, and the app inside is the one
  built, signed and launched.
- **hdiutil** now and then fails on a busy machine: five tries per step.

## Scripts

- `scripts/bundle-macos.sh`: builds `dist/Swab.app`, signed ad hoc, launches it once (no scan: nothing
  is read or cleaned), waits for its window and quits it, then makes `dist/Swab-<version>.dmg`.
  `SWAB_SKIP_LAUNCH_CHECK=1` skips the launch (no display).
- `scripts/capture.sh <output.png> [seconds]`: builds with the `capture` feature, runs Swab, lets it
  scan (read only), captures its window to a PNG after 20 s or the seconds given, and quits it. Nothing is
  cleaned: the capture comes before any click. `SWAB_BIN` picks the binary (default
  `target/release/swab`, else the debug one).
- `scripts/timing.sh [runs]`: starts the release binary with `SWAB_TIMING=1` and an immediate scan, prints
  its timing lines and quits it, three runs by default. Read only. `SWAB_BIN` picks the binary and skips
  the build.
- `scripts/idle-cost.sh closed|open [seconds]`: Swab's average CPU and resident memory while it waits in
  the menu bar, panel closed or kept open, over 300 s by default. The first 10 s are left out: start-up
  (the first scan, panel open) is not what an idle day costs.
- `scripts/density.py [file or folder ...] [--detail]`: how hard the code is to proofread, per file:
  lines, share of blank lines, comments (but a `// SAFETY:` line, a shebang and an `#[expect]` reason),
  one-letter names (but `i`, `j`, `n` and a sort's `a, b`), blocks of more than 15 lines with no blank
  line. Default: `crates`, `scripts`, `packaging/macos`.
- `scripts/render-icon.swift <in.svg> <out.png> <pixels>`: renders an SVG to a square PNG with AppKit's
  own SVG support; the bundle script uses it for every icon size.
- `scripts/window-id.swift [owner-name] [pid]`: prints the CGWindowID of the process's main window
  (default owner `swab`), for `screencapture -l <id>`.
- `packaging/macos/make-dmg-layout.py`: writes `packaging/macos/dmg-window.dsstore`, the disk image's
  Finder layout (window, icon view, background, icon places). Run it again after changing any of these.
- `packaging/macos/render-background.swift`: renders `dmg-background.svg` into the 1x and 2x PNGs beside
  it, which the bundle script joins into the image's Retina TIFF. Run it after editing the SVG.
