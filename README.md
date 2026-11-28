# Swab

Clean up your Mac's storage, easily and safely. Swab finds what takes up space, shows it to you, and
removes only what you choose.

Written in Rust with [GPUI](https://www.gpui.rs/). macOS only for now.

![Swab after a scan](docs/screenshots/v1-after-scan.png)

## What it does

1. Shows how full the startup disk is.
2. Scans, read only, a fixed list of places that fill up (below). Nothing changes while it looks.
3. Lists each category with its size; expand one to see its items, their size and when they last changed.
4. You tick what goes. Categories marked **Safe** rebuild themselves and start ticked; **Review** ones are
   your own files and start unticked.
5. **Clean Up…** says how many items go, how much space, and which are deleted for good, then waits for
   your confirmation. Afterwards it shows the space freed.

A folder macOS will not let Swab read is reported and skipped, with a button that opens the Full Disk
Access settings; Swab reads those folders once it has access and has been quit and reopened.

A few caches do not come back by themselves (Playwright's and Puppeteer's browsers, Cypress, Electron,
Poetry's virtual environments): they start unticked and their row says they must be reinstalled by hand.

| Light | An expanded category | The confirmation |
| --- | --- | --- |
| ![Light theme](docs/screenshots/v1-light.png) | ![An expanded category](docs/screenshots/v1-expanded-light.png) | ![The confirmation](docs/screenshots/v1-confirmation-light.png) |

In the confirmation, Cancel is the default: Return and Escape close it and remove nothing; only a click on
**Clean Up** cleans. A category's box shows a dash when only some of its items are ticked.

## What it cleans

| Category | Where | Level | What happens |
| --- | --- | --- | --- |
| Trash | `~/.Trash` | Review | deleted for good |
| App caches | `~/Library/Caches/*` | Safe | deleted for good |
| Logs and crash reports | `~/Library/Logs/*` | Safe | deleted for good |
| Xcode build data | DerivedData, iOS/watchOS/tvOS/visionOS DeviceSupport, CoreSimulator caches | Safe | deleted for good |
| Xcode archives | `~/Library/Developer/Xcode/Archives/*` | Review | moved to the Trash |
| Package manager caches | npm, Yarn, pnpm, Bun, pip, Homebrew, CocoaPods, Gradle, Cargo | Safe | emptied, the folder stays |
| Old installers and archives | `.dmg`, `.pkg`, `.zip` in `~/Downloads` untouched for 30 days | Review | moved to the Trash |

Swab never removes anything outside these folders, never the folders themselves, never follows a symbolic
link, and never touches an item you did not tick.

## Build

Needs the Rust toolchain pinned in `rust-toolchain.toml` (rustup installs it) and Xcode's command-line
tools.

```sh
cargo run --release -p swab        # run it
cargo test                         # engine and window tests, on temporary folders only
scripts/bundle-macos.sh            # dist/Swab.app, launched once to check it opens
scripts/capture.sh out.png         # scan this Mac (read only) and capture the window;
                                   # SWAB_APPEARANCE=light|dark, SWAB_EXPAND=<rule id>,
                                   # SWAB_PREVIEW_CONFIRMATION=1 (a run that cannot clean)
```

## Licence

MIT OR Apache-2.0, at your option.
