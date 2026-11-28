# Swab

Clean up your Mac's storage, easily and safely. Swab finds what takes up space, shows it to you, and
removes only what you choose.

Written in Rust with [GPUI](https://www.gpui.rs/). macOS only for now.

| Light | Dark |
| --- | --- |
| ![Swab after a scan](docs/screenshots/v2-results-light.png) | ![Swab after a scan, dark](docs/screenshots/v2-results-dark.png) |

## What it does

1. Opens and looks right away, read only: the categories appear as they are found.
2. Says the answer first: how much is free, how much is ready to go, which categories weigh most, and
   one button to clean it up.
3. Lists each category with a plain name, how many items, when they were last used and their size;
   (i) explains what it is and what happens once it is removed. Opened, a category shows each app by
   its own name and icon; where it lives on disk is one click further, with **Show in Finder**.
4. Leaves alone the files of apps that are open, and says to quit the app first.
5. Asks before removing anything: how many items, how much, what is permanent. Return and Escape
   cancel; only a click on **Clean Up**, or ⌘⌫, cleans.
6. Shows the clean-up as it runs, with **Stop**, then the space freed, free space before and after as
   macOS measures it, what went to the Trash and what stayed, in plain words.

When macOS keeps folders from Swab (the Trash, for one), a single banner says how to give it Full Disk
Access and relaunches it.

Keys: ↑/↓ move, Space ticks, →/Return opens, ← closes, ⌘R scans again, ⌘⌫ cleans up.

| Scanning | An app category | Confirmation | Cleaning | Result |
| --- | --- | --- | --- | --- |
| ![](docs/screenshots/v2-scanning-light.png) | ![](docs/screenshots/v2-expanded-light.png) | ![](docs/screenshots/v2-confirmation-light.png) | ![](docs/screenshots/v2-cleaning-light.png) | ![](docs/screenshots/v2-result-light.png) |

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

Sizes are what removing frees: a file also hard-linked, or cloned (as pnpm installs packages), outside
the item does not count.

Swab never removes anything outside these folders, never the folders themselves, never follows a symbolic
link, and never touches an item you did not tick.

## Build

Needs the Rust toolchain pinned in `rust-toolchain.toml` (rustup installs it) and Xcode's command-line
tools.

```sh
cargo run --release -p swab        # run it
cargo test                         # engine and window tests, on temporary folders only
scripts/bundle-macos.sh            # dist/Swab.app (release-lto profile), launched once to check it opens
scripts/timing.sh                  # first frame and scan time of the release binary
scripts/capture.sh out.png         # scan this Mac (read only) and capture the window;
                                   # SWAB_APPEARANCE=light|dark, SWAB_EXPAND=<rule id>,
                                   # SWAB_PREVIEW_CONFIRMATION=1 (a run that cannot clean)
```

## Licence

MIT OR Apache-2.0, at your option.
