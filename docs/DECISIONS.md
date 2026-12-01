# Decisions

Choices made while building Swab, and why. Newest last.

## D-001 — Scope of v1, chosen by the supervising session

On 2026-11-28 the owner left the Claude session that created the project to work on its own until an
acceptable v1. These scope choices are that session's, not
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

## D-008 — v2 scope, chosen by the supervising session

The owner asked on 2026-11-28 for a better design, an optimised app, and smart interactions that make
Swab easy for anyone. The supervising session read it as: the answer first (a sentence and one
button), everyday words, apps by name and icon, an automatic scan with live progress, open apps' caches
locked, one Full Disk Access banner, a visible clean-up with Stop and a result screen, Swab's colours,
the keyboard; then measured speed-ups, exact sizes and a measured bundle. After the owner sent two
captures of Levo's panel, it added: a compact one-column window, two-level rows with a coloured icon per
category, a hero figure with its counterpart, a recommendation sentence naming the heaviest categories,
the age on every row, a footer with status and shortcuts. Nothing of Levo's is copied. These are the
session's choices, not the owner's.

## D-009 — Exact sizes: hard links and APFS clones

- A file with several hard links counts only when all its links are inside the item: removing the item
  frees it then, and only then. Counted per item while scanning.
- pnpm (and Bun) on macOS install packages as APFS clones, not hard links: every file of the owner's
  store had one link. A clone shares blocks with its copies, so its allocated size overstates what
  removing it frees. For rules marked `clones` (developer downloads), each file's private bytes come from
  `getattrlist(ATTR_CMNEXT_PRIVATESIZE)`.
- That call is the one `unsafe` block of the engine: the workspace lint is `deny`, not `forbid`, and the
  function `#[expect]`s it with its reason (as Kerno does for its Dock icon). The app has a second one,
  the PNG export of an app's icon (`NSBitmapImageRep`).

## D-010 — Scan and clean-up as the window sees them

- The scan starts with the window; categories are handed over one by one; inside a category the folders
  still to read are shared by 3 threads (`scan::THREADS`).
- The window reads the scan and the clean-up from shared state every 80 ms rather than through a new
  channel dependency.
- The clean-up reports each item and checks a stop switch before each removal: Stop leaves what was not
  reached. The result screen gives what was deleted for good, what went to the Trash (not free until the
  Trash is emptied, so not counted as freed), what stayed and why in plain words, and free space before
  and after as `statvfs` measures it, with a note when macOS has not caught up yet.
- The caches of open apps (bundle ids from `NSWorkspace.runningApplications`) are unticked, cannot be
  ticked and are never cleaned, even if ticked by hand; their row says to quit the app first. Swab quits
  nothing.

## D-011 — Look and keys

- One column, 460 × 760 by default, 400 × 640 at least (at 540 the list had room for one row); a virtual list (`gpui::list`), so a category of
  thousands of items stays smooth (tested with 5,000).
- Swab's colours: the primary button wears the icon's teal-to-blue gradient (the kit's button token), the
  "ready" figure and bar are the icon's teal, warnings use a darker amber than the kit's yellow on light.
  Category icons are Lucide icons (ISC) embedded in the binary, each on a tile of its own colour.
- "used … ago" is the newest modification inside the item: the closest thing to last use Swab can read.
  Every row shows it; when an item's second line says it is open or must be reinstalled by hand, its age
  moves under its size.
- Swab's own words: "X free" against "Y can go", "Scanned 2 min ago". Two of Levo's exact phrases had
  crept into the first v2 build ("ready", "Checked just now") and were replaced.
- Keys: ↑/↓, Space, →/Return (open), ← (close or go back to the category), ⌘R (scan again), ⌘⌫ (open
  the confirmation, then confirm inside it). Return and Escape still cancel the confirmation.
- Captures and demonstrations: `SWAB_HOME` scans another folder; `SWAB_DEMO_CLEAN=1` cleans what is
  ticked once scanned, and only when that folder is under the temporary folder; `SWAB_DEMO_SLOW_MS`
  slows the scan (or, with a demo clean-up, the clean-up) so a capture catches the progress;
  `SWAB_WINDOW_SIZE=WxH` opens the window at another size. A demonstration home is copied with `cp -R`,
  not `cp -c`: clones would make a clean-up free nothing.

## D-012 — Bundle profile

`release-lto` (thin LTO, full strip) makes the binary 15.9 MB instead of 20.3 MB with no change to the
first frame or the scan (`docs/BENCH.md`). The bundle script uses it; `release` stays for daily builds
and captures. The bundle's launch check now picks only a Swab process that did not exist before its
`open`, so a Swab the owner runs from `dist/` is never taken for it, nor stopped.

## D-013 — Left for later (point C)

The French interface and "always keep" were not built in v2: A and B came first, as asked.

## D-014 — Second round on v2

- **The confirmation veils the whole window**: Swab sets the theme's overlay (black at 32 % in light,
  55 % in dark; the kit's was 5 % and 20 %), and the dialog is centred. Nothing behind it can be used.
- **Progress names items as the list does** ("Removing Notes", not a path and a bundle id).
- **The result screen says what went per category** (icon, name, items, size; `Outcome::by_rule` in
  the engine), then one line each for what is still possible: the Trash to empty, the open apps whose
  files were left alone and what quitting them would free.
- **The access banner is one line** ("Can't see 1 place, the Trash included" · Let Swab see · ×); it
  opens on the steps and both buttons, and × puts it aside until the next launch (not stored).
- **Capture hooks are a Cargo feature, `capture`, off by default.** Without it the binary reads none of
  `SWAB_HOME`, `SWAB_APPEARANCE`, `SWAB_WINDOW_SIZE`, `SWAB_EXPAND`, `SWAB_PREVIEW_CONFIRMATION`,
  `SWAB_DEMO_CLEAN`, `SWAB_DEMO_SLOW_MS`, `SWAB_TIMING`, and the demonstration clean-up is not compiled.
  `scripts/capture.sh` and `scripts/timing.sh` build with it; `scripts/bundle-macos.sh` builds without
  it and refuses a binary whose strings name any of these variables.
- **Readable names**: a bundle id has at least three parts, so `app.log` stays "App.log" (it read
  "Log").

## D-015 — v3: a menu bar app, the owner's decision

The owner asked for Swab to live in the menu bar with gauges, like the app he pointed to. This is his
decision and it replaces D-001's "a window, no menu bar" (the supervising session's choice). The
reading of "like that app" (what the panel holds, how it behaves) is the supervising session's; nothing
of that app's drawing, words or colours is copied.

- Swab's item: its own monochrome glyph (`assets/icons/menubar.svg`, a template image, so it follows
  the bar's light or dark) and the free space beside it, read again once a minute.
- No Dock icon: `ActivationPolicy::Accessory`, and `LSUIElement` in the bundle.
- The panel is a GPUI pop-up window, transparent behind rounded corners, placed under the item and
  kept inside the visible screen (`menubar::panel_bounds`, tested); right after launch, before the
  menu bar has placed the item, it opens at the top right of the main screen.
- It closes on Escape, on losing focus and on a second click of the item, except while the
  confirmation is open or a clean-up runs. Closed, it has no window; the view and what it found are
  kept, and a panel opened more than 5 minutes after the last scan scans again.
- It opens at launch and when Swab is opened again from Finder while running (`on_reopen`). One
  instance: macOS's LaunchServices does not start a second copy of a running bundle, so Swab adds no
  lock of its own, which would also stop trial runs beside the owner's.
- "Quit Swab" sits in the footer, with ⌘Q.

## D-016 — Gauges and busy apps

- **Memory and CPU come from `sysinfo` 0.31.4**, already in the lock through GPUI (so no new crate), with
  `default-features = false, features = ["system"]`. It keeps that code free of `unsafe` in Swab; the
  alternative was `host_statistics64` and `proc_pidinfo` through `libc`.
- **GPU is the "Device Utilization %" the driver publishes in the IOKit registry**, read with
  `/usr/sbin/ioreg -r -c IOAccelerator` while the panel is open (one short process every 2 s). Where no
  driver publishes it, the gauge says "not reported". There is no public per-app GPU figure: none is
  shown.
- **Busy apps**: processes are summed per app bundle, the outermost `.app` in their executable's path,
  so helpers count for their app; processes outside any app are left out. Five by memory or by CPU
  (percent of one core, as Activity Monitor counts), read only: Swab quits nothing.
- Gauges are sampled every 2 s while the panel shows, never while it is closed. The ring is Swab's: an
  open three-quarter ring, teal then blue, amber and red as the load rises.
- The menu bar item needs a target for its button: `setTarget:` and `setAction:` are `unsafe` in objc2,
  as is the `init` of the target's class. They live in `menubar.rs` with their safety notes; the test
  `the_target_answers_its_action` checks the class answers the selector it is given.
- Capture builds have `SWAB_DEMO_GAUGES` (fixed gauges, Apple's apps, a plain Mac name), so committed
  pictures show neither the owner's Mac name nor his apps, and `SWAB_PANEL_CLOSED` /
  `SWAB_PANEL_PINNED` for the measurements. The bundle script now refuses any `SWAB_` name in the
  shipped binary.

## D-017 — Later, not now

Launch at login, quitting an app from the list, uninstalling apps, an automatic mode and an AI agent are
possible next steps; none is built.

## D-018 — Packaging and releases

- **Calendar versions**, as Kerno: `YYYY.M.N`, the first `2026.11.1`, in `[workspace.package]`. The
  supervising session's choice, after the owner's decision for Kerno.
- **The disk image** (`dist/Swab-<version>.dmg`, from `scripts/bundle-macos.sh`): Swab.app, a link to
  Applications, Swab's background (`packaging/macos/dmg-background.svg`, rendered at 1x and 2x into a
  Retina TIFF) with an arrow between the two icons, Swab's icon on the volume. Signed ad hoc and not
  notarised, as Kerno: there is no Developer ID certificate.
- **The Finder layout without Finder**: Kerno's `.DS_Store` was made by Finder driven by AppleScript on
  a runner. Swab's is written by `packaging/macos/make-dmg-layout.py` (Python's standard library only):
  a one-leaf "Bud1" store holding the window (bounds, no toolbar, sidebar or path bar), the icon view
  (128-point icons, the background found through a version-2 alias to the volume named "Swab") and the
  icons' places. The build copies it in; nothing drives Finder, on this Mac or on GitHub's runner.
  Opened in Finder, the image shows the background, the icons in place and the volume icon
  (`docs/screenshots/dmg-window.png`); this Finder still shows its toolbar and path bar.
- **Workflows**: `ci.yml` runs fmt, clippy (`-D warnings`) and the tests, without and with the `capture`
  feature, on the Apple Silicon runner, for pushes and pull requests to `main`. `release.yml`, on a tag
  `v<version>` equal to `Cargo.toml`'s (else it fails), builds the image with the bundle script, names
  it `Swab-<version>-macos-arm64.dmg`, writes `SHA256SUMS` and opens a draft release with both; run by
  hand, it leaves the image and its checksum as the run's artifact, with no release. Actions are pinned
  by SHA with their version in a comment, permissions are read-only but for the draft, the dependency
  cache is shared with CI's, and every job has a time limit. Neither has run yet: the repository is
  private.

## D-019 — Before the repository goes public

The v1 screenshots, which showed real folder names of the owner's Mac, are removed; the owner's own
words in these documents are rephrased in English; no absolute path with a user name, session id or
terminal address is left in the tracked files. The git history keeps the earlier versions; it is not
rewritten.

## D-020 — Code readable by a human, before the first release

The owner asked for a clean-up of the code before the release: no comments, readable code. His
"code-human-readable" skill, written for TypeScript, was transposed to Swab by the supervising session:

- Paragraphs: a blank line between the steps of a function.
- No comments: names say what the code does; the non-obvious why goes to `docs/technique/<subject>.md`.
  What stays: the `// SAFETY:` line above an `unsafe` block, and the reason of an `#[expect]`, a few
  words.
- Domain names: one letter only for a loop counter and the `(a, b)` of a sort.
- No complex condition on one line; data chains of more than two operations in named steps.
- Scope (the supervising session's choice): all of `crates/`, `scripts/` and `packaging/macos/`;
  configuration files (`Cargo.toml`, `.cargo/config.toml`, the workflows) keep their comments, which
  document settings; `site/` and the READMEs are someone else's.

Two calls of this session: GPUI element builders (`div().px_4().gap_2()…`) are layout, not data chains,
so they are not split step by step, but long ones are cut into named parts; and `scripts/density.py`
measures the result (comments, one-letter names, blank lines, blocks of more than 15 lines without one).
No behaviour changed: the tests are the same, and the disk image's layout file is byte for byte the same.

## D-021 — A deeper catalogue: rules that search

The owner's 500 GB disk was full after a clean-up with Swab: macOS showed 255 GB of "System Data". A
read-only look found 133 GB that Swab did not offer. He chose to first make the catalogue deeper (part A,
`docs/superpowers/specs/2026-12-01-swab-deeper-catalogue-design.md`), then an explorer of the largest
folders (part B, later).

- Seven rules: project build folders, caches inside apps, tool caches (`~/.cache`), Rust toolchains, iOS
  simulators, virtual machine disks, large forgotten files.
- A rule may search instead of listing fixed folders. A build folder counts only beside the file that makes
  it (`target` beside `Cargo.toml`…). The search never enters `~/Library`, the Trash, hidden folders,
  packages or links.
- Because a searching rule's root can be the home folder, each searched item is checked again right before
  it goes: still a folder of the same name, its project file still beside it, not a link.
- Locks: a build folder changed in the last 15 minutes waits ("being built"); app caches wait while an app
  of the same name, bundle name or bundle id runs; simulators and VM disks while their app runs.
- Simulators and toolchains go through their tool (`xcrun simctl delete`, `rustup toolchain uninstall`),
  after checking the id; the default toolchain is never offered.
- What costs a rebuild or a download, or loses data (VM disks), starts unticked; the confirmation says
  what a VM disk loses.

## D-022 — Updates from GitHub releases, as Kerno

The owner asked for Kerno's in-app update in Swab, before 2026.12.1 ships, so that it is the last
version installed by hand. Kerno's updater is ported, macOS only:

- When the panel opens and the last check is six hours old or more, one `HEAD` request to
  `github.com/EvanPluchart/swab/releases/latest`, the redirect not followed, user agent `Swab/<version>`,
  nothing else sent. No timer: Swab's cost while waiting does not change.
- Only a `Swab.app` laid out as built, not translocated by Gatekeeper, in a folder Swab may write, checks
  and installs. A development build, a capture or a test never asks the network.
- A newer release shows one row in the panel. Installing takes a click, never during a clean-up: the disk
  image and `SHA256SUMS` are downloaded into a private folder, the image's SHA-256 checked, the image
  mounted read-only, its `Swab.app` copied beside the running one and checked (executable, bundle id,
  version, `codesign --verify`), swapped in by rename, started with `open -n`; this Swab then quits. Any
  failure puts everything back and says so; the running version stays.
- The artifact name, `Swab-<version>-macos-arm64.dmg`, is the one `.github/workflows/release.yml` writes:
  the two change together.
