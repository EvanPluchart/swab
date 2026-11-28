# Swab v1 — design

Scope set on 2026-11-28 by the supervising Claude session, under the owner's delegation ("je te laisse le
faire bosser en autonomie jusqu'à avoir une v1 acceptable"). The choices are recorded in
`docs/DECISIONS.md`.

## Intent

A native macOS window that shows how full the startup disk is, finds what can be removed, and removes only
what the user ticked, after one confirmation that says what is permanent. Nothing of Levo's text, icon or
art is reused.

## Goals

- Read-only scan of a fixed catalogue of rules (no AI agent in v1).
- Each rule has a safety level: **safe** (regenerates by itself, ticked by default) or **review** (personal
  files, unticked by default), and an action: **delete** (permanent, the space comes back) or **trash**.
- Categories, expandable to their items (size on disk, last modified), with checkboxes and a selected
  total. Clean up → confirmation (count, size, what is permanent) → result (space freed, failures).
- Follows the system's light or dark appearance. An unreadable folder is reported and skipped.

## Non-goals (v1)

Menu-bar app, AI review, Linux and Windows, abandoned `node_modules`/`target` folders, duplicates, large
files, auto mode, process gauges, the GitHub Pages site.

## Anti-goals

Deleting anything outside a rule's roots; following a symbolic link; deleting an item that was not ticked;
a scan that writes; an error dialog that blocks the scan because one folder is unreadable.

## Approaches considered

1. **Engine crate + app crate (chosen).** `swab-core` (catalogue, scan, selection, clean; no GPUI, tested
   on temporary folders) and `swab` (GPUI window). The catalogue is one module per platform, so Linux and
   Windows add a file.
2. One crate. Fewer files, but the safety guarantees could only be tested next to GPUI.
3. Shelling out to `du`/`rm`. No control over symbolic links or roots; refused.

## Design

- `swab-core::catalog` — `Rule { id, name, safety, action, roots, mode, exclude, filter }`. `mode` is
  `Children` (each entry of a root is an item) or `Whole` (each existing root is one item). Paths are built
  from the home directory, so tests point the catalogue at a temporary home.
- `swab-core::scan` — walks with `symlink_metadata`, never follows links, counts allocated blocks; a
  symbolic link at the top of a root is not listed. Unreadable folders go into the category's `skipped`.
- `swab-core::selection` — ticks per item, defaults from the safety level, totals.
- `swab-core::clean` — re-checks each ticked item right before acting: lexically and canonically inside one
  of its rule's roots, not a root itself, not a symbolic link; then `remove_dir_all`/`remove_file` (which
  do not follow links) or the macOS Trash (`NSFileManager trashItemAtURL`). Returns freed bytes and
  failures.
- `swab-core::disk` — free and total bytes of `/` (`statvfs`).
- `swab` — one window: disk bar, Scan button, category list, footer with selected total and Clean up;
  scan and clean run on a background thread.
