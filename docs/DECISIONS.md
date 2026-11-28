# Decisions

Choices made while building Swab, and why. Newest last.

## D-001 — Scope of v1, chosen by the supervising session

On 2026-11-28 the owner delegated v1 ("je te laisse le faire bosser en autonomie jusqu'à avoir une v1
acceptable") to the Claude session that created the project. These scope choices are that session's, not
the owner's:

1. macOS only (Apple Silicon); the catalogue is per platform so Linux and Windows add a function.
2. A classic GPUI window, no menu-bar app.
3. No AI agent: fixed rules, each **safe** (regenerates, ticked by default) or **review** (personal files,
   unticked by default).
4. Categories: Trash; user caches; logs and crash reports; Xcode (DerivedData, DeviceSupport, simulator
   caches; Archives as review); package manager caches (npm, Yarn, pnpm, Bun, pip, Homebrew, CocoaPods,
   Gradle, Cargo); old `.dmg`/`.pkg`/`.zip` in Downloads as review. Abandoned project folders, duplicates
   and large files are out of v1.
5. What regenerates is deleted for good (otherwise the space does not come back); personal files go to the
   Trash. Nothing goes without a confirmation that gives the count, the size and what is permanent.
6. Licence MIT OR Apache-2.0, interface in English.

## D-002 — Same base as Kerno

`gpui-kit =0.9.1` (Kerno's D-001), Rust 1.99.1 in `rust-toolchain.toml` (Kerno's D-003), Kerno's build
profiles, `.cargo/config.toml` with `jobs = 3`. `Cargo.lock` started from Kerno's so the GPUI set resolves
to the same versions. `unsafe_code = "forbid"`: nothing in Swab needs it (`statvfs` through `rustix`, the
Trash through `objc2-foundation`'s safe `trashItemAtURL`).

## D-003 — Two crates

`swab-core` (catalogue, scan, ticks, clean-up, disk space; no GPUI) and `swab` (the window). The engine's
guarantees are tested on temporary folders without a window.

## D-004 — Calls made inside the v1 scope

- **The Trash is review, deleted for good.** Moving the Trash to the Trash frees nothing; it is not
  regenerated data, so it starts unticked.
- **"Old" downloads** are files not modified for 30 days.
- **Package manager caches are emptied, not removed**: each cache folder is one item and its contents go,
  so every removal stays strictly inside a rule's folder and tools find their folder where they left it.
- **Sizes are allocated blocks**, as Finder's "on disk". Hard links count once per link (a pnpm store can
  look bigger than it frees); noted in the code.
- **"App caches" leaves out** Homebrew, pip, CocoaPods and Yarn, shown under package manager caches, so
  nothing is counted twice.
- **Items with no size are not listed**; a category is shown when it found something or could not read a
  folder.
- **Freed space** is the scanned size of what was removed; a failed removal counts nothing and is reported.
- **A category shows at most 200 items** with "and N more"; a virtual list if that ever falls short.
- **The scan runs only on a click** (or `SWAB_SCAN_AT_START=1`, used by `scripts/capture.sh`), so opening
  the app never triggers a macOS folder-access prompt.
- **No CI and no disk image in v1**: the repository is private (Actions minutes) and nothing is published
  yet; `scripts/bundle-macos.sh` builds `dist/Swab.app` only.

## D-005 — Safety of the clean-up

Each ticked item is re-checked right before it goes: a plain absolute path, strictly inside one of its
rule's folders both as written and once its parent's links are resolved, the folder itself not a symbolic
link, the item not a symbolic link. `remove_dir_all` does not follow links inside a folder. During
development nothing is cleaned on the real Mac: removals are tested on temporary folders, and the Trash
with a stand-in.

## D-006 — Second round, after the supervising session's review

- **Caches that do not regenerate**: `ms-playwright`, `ms-playwright-go`, `Cypress`, `pypoetry`, `electron`
  and `puppeteer` under `~/Library/Caches` start unticked and say "Reinstalled by hand if removed"
  (`Rule::manual`). A partly ticked category shows "N of M ticked" under its size.
- **Full Disk Access**: each skipped-folder warning has an "Open Privacy Settings" button
  (`x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`) and says to quit and reopen
  Swab afterwards. A run from a terminal inherits the terminal's access instead.
- **Contrast**: the Safe / Review labels are tinted chips with the theme's text colour, not white on green
  or yellow; the warning colour is kept for the icon only.
- **Captures pin the theme and the expanded row** with `SWAB_APPEARANCE` and `SWAB_EXPAND`, read once at
  start; a pinned theme stops following the system for that run.
- **The icon** is Swab's own: a teal-to-blue tile, one white wipe and a sparkle (`assets/icon/swab.svg`).
  `scripts/bundle-macos.sh` renders it with AppKit (`scripts/render-icon.swift`) and `iconutil`; the
  `.icns` is a build product, not committed.
- **The window opens 760 × 800** so an expanded category fits under the list's first rows.

## D-007 — Third round: the mixed tick and the confirmation

- **A category's box has three states**, drawn by Swab (`tick_box` in `view.rs`) since the kit's checkbox
  has none: empty, a dash when some items are ticked, a tick. A click on the empty box ticks everything; a
  click on a dash or a tick unticks everything. Before, a partly ticked category showed an empty box while
  its items were about to be deleted.
- **Cancel is the confirmation's default.** The kit binds Return to the dialog's OK action, which cleaned:
  a test proved Return would have deleted the ticked items. The dialog now has its own footer: Cancel
  (primary, rightmost) and Clean Up (danger, outline); OK and Return close it like Cancel, and only a click
  on Clean Up cleans.
- **`SWAB_PREVIEW_CONFIRMATION=1`** opens the confirmation once scanned, for its capture, in a run whose
  `clean()` refuses to do anything ("Preview: nothing was cleaned."), whatever is clicked or typed.
