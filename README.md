<p align="center">
  <img src="assets/icon/swab.svg" alt="" width="112">
</p>

<h1 align="center">Swab</h1>

<p align="center">
  Free up space on your Mac, safely.<br>
  It shows what can go and removes only what you tick. Written in Rust. Open source.
</p>

<p align="center">
  <b>English</b> · <a href="README.fr.md">Français</a> · <a href="README.es.md">Español</a> · <a href="README.ko.md">한국어</a>
</p>

<p align="center">
  <a href="https://evanpluchart.github.io/swab/">Website and live demo</a> ·
  <a href="https://github.com/EvanPluchart/swab/releases/latest">Download</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/v3-panel-dark.png">
  <img src="docs/screenshots/v3-panel-light.png" alt="Swab's panel: memory, CPU and GPU gauges, free space and what can go, the categories to tick, and the busiest apps" width="440">
</picture>

Swab lives in the menu bar, with your free space next to its icon. A click opens its panel: memory,
CPU and GPU gauges, how much is free and how much can go, one sentence saying where it comes from, and
the list to tick. Nothing is removed until you confirm, and the files of apps that are open are left
alone.

It stays light: with the panel closed, 0.03 % CPU and 31 MB of memory (37 MB at most); with it open, 0.95 % CPU and 72 MB. Averages over 5 minutes on a MacBook Pro with Apple silicon, release build.

## Contents

- [Install](#install)
- [What it does](#what-it-does)
- [What it cleans](#what-it-cleans)
- [Safety](#safety)
- [Build from source](#build-from-source)
- [Licence](#licence)

## Install

Download `Swab-<version>-macos-arm64.dmg` (the first release is 2026.11.1) from the [latest release](https://github.com/EvanPluchart/swab/releases/latest).
It needs macOS 11 or later on a Mac with Apple silicon.

1. Open the `.dmg` and drag Swab to Applications.
2. The first time, macOS says it cannot check the app, because the build is not notarized by Apple.
   Open System Settings ▸ Privacy & Security and click **Open Anyway**. From a terminal:
   `xattr -dr com.apple.quarantine /Applications/Swab.app`.
3. Swab has no Dock icon: it is in the menu bar, next to the free space, and its panel opens at once.
4. To see inside the Trash, macOS asks for Full Disk Access. Swab says so in one line, with the steps and
   a button that relaunches it.

## What it does

1. Scans when the panel opens (unless the last scan is less than 5 minutes old), read only: the
   categories appear as they are found.
2. Says the answer first: how much is free, how much can go, which categories weigh most, and one
   button to clean it up.
3. Lists each category with a plain name, how many items, when they were last used and their size; (i)
   explains what it is and what happens once it is removed. Opened, a category shows each app by its
   own name and icon, and **Show in Finder** shows where it lives.
4. Leaves alone the files of apps that are open, and says to quit the app first.
5. Asks before removing anything: how many items, how much, what is permanent. Return and Escape cancel;
   only a click on **Clean Up**, or ⌘⌫, cleans.
6. Shows the clean-up as it runs, with **Stop**, then the space freed, free space before and after as
   macOS measures it, what went to the Trash and what stayed, in plain words.
7. Shows memory, CPU and GPU use, and the five apps using the most memory or CPU, read only. When the graphics driver does not report its use, the GPU gauge says so.

Keys: ↑/↓ move, Space ticks, →/Return opens, ← closes, ⌘R scans again, ⌘⌫ cleans up, Escape closes the panel, ⌘Q quits.

| Scanning | An app category | Confirmation | Cleaning | Result |
| --- | --- | --- | --- | --- |
| ![](docs/screenshots/v2-scanning-light.png) | ![](docs/screenshots/v2-expanded-light.png) | ![](docs/screenshots/v2-confirmation-light.png) | ![](docs/screenshots/v2-cleaning-light.png) | ![](docs/screenshots/v2-result-light.png) |

The interface is in English.

## What it cleans

| Category | Where | Level | What happens |
| --- | --- | --- | --- |
| Trash | `~/.Trash` | Check first | deleted for good |
| App temporary files | `~/Library/Caches/*` | Safe | deleted for good |
| Activity and crash reports | `~/Library/Logs/*` | Safe | deleted for good |
| Xcode build files | DerivedData, iOS/watchOS/tvOS/visionOS DeviceSupport, CoreSimulator caches | Safe | deleted for good |
| Saved Xcode builds | `~/Library/Developer/Xcode/Archives/*` | Check first | moved to the Trash |
| Developer downloads | npm, Yarn, pnpm, Bun, pip, Homebrew, CocoaPods, Gradle, Cargo | Safe | emptied, the folder stays |
| Old installers | `.dmg`, `.pkg`, `.zip` in `~/Downloads` untouched for 30 days | Check first | moved to the Trash |

"Safe" items regenerate and start ticked; "Check first" items are yours and start unticked.

Swab never removes anything outside these folders, never the folders themselves, never follows a symbolic
link, and never touches an item you did not tick. It does not uninstall apps, quit them, or clean on its
own.

## Safety

- **Only what you tick, after a confirmation.** The engine refuses any path outside a rule's folders and
  any symbolic link; each of these checks has a test.
- **Open apps are left alone.** Their caches are unticked, cannot be ticked, and are skipped even if
  ticked some other way.
- **Your files go to the Trash.** What regenerates is deleted for good; installers and Xcode archives go
  to the Trash, where you can put them back.
- **Sizes are what removing frees.** A file also hard-linked, or cloned (as pnpm installs packages),
  outside the item does not count. The result screen compares Swab's figure with the free space macOS
  reports.
- **Nothing about your Mac leaves it.** No account, no telemetry. The only network request is the update
  check: when the panel opens, at most every six hours, Swab asks GitHub for its latest release, naming
  only its own version.

## Build from source

You need the Rust toolchain pinned in `rust-toolchain.toml` (rustup installs it) and Xcode's command-line
tools.

```sh
cargo run --release -p swab        # run it
cargo test                         # engine and window tests, on temporary folders only
scripts/bundle-macos.sh            # dist/Swab.app (release-lto profile), launched once to check it opens
scripts/timing.sh                  # first frame and scan time of the release binary
scripts/capture.sh out.png         # scan this Mac (read only) and capture the window
```

Decisions are in [docs/DECISIONS.md](docs/DECISIONS.md), measurements in [docs/BENCH.md](docs/BENCH.md).
The website is in [`site/`](site/), plain HTML, CSS and JavaScript.

## Licence

MIT OR Apache-2.0, at your option: [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
Category icons are from [Lucide](https://lucide.dev) (ISC).
