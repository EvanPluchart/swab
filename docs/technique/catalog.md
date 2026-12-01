# The catalogue

`crates/swab-core/src/catalog.rs` holds one function per platform; macOS only so far. Paths are built from
the home folder, so tests point a whole catalogue at a temporary home.

## A rule

- `name`, `description`, `details`: everyday words, no jargon; `details` answers "What is this?": what
  it is and what happens once it is removed.
- `safety`: `Safe` regenerates by itself and starts ticked; `Review` is the user's own files and starts
  unticked.
- `action`: `Delete` removes for good, so the space comes back at once; `Trash` moves to the Trash;
  `Command` hands the item to its tool (`xcrun simctl delete`, `rustup toolchain uninstall`).
- `mode`: `Children` makes each entry of a root an item (each app's cache, each DerivedData project);
  `Whole` makes each root one item, which cleaning empties while keeping the folder; `Search` walks the
  roots for folders of a known name beside their project file, or for large old files (`search.rs`);
  `Paths` makes each existing root one item (a virtual machine disk file).
- `roots`: the only folders the rule may touch. Nothing outside them is removed, nor the roots
  themselves.
- `labels`: names shown for the roots, in their order (tools' names for developer downloads).
- `per_app`: each entry is an app's folder named by its bundle id, so the caches of open apps can be
  locked (`Scan::mark_in_use`).
- `clones`: its files may be APFS clones of files elsewhere (pnpm and Bun install packages that way);
  their size is then what they hold alone, at the cost of one more system call per file.
- `exclude`: entry names left out because another rule shows them.
- `manual`: entry names that do not come back by themselves; they start unticked whatever the safety.
- `filter`: only files with these extensions, unmodified for this long.
- `keep`: entry names never offered (the default Rust toolchain, read from `~/.rustup/settings.toml`).
- `slow`: entry names that cost a long download to get back (model stores); they start unticked.
- `locked_by`: bundle ids of the apps whose running locks the whole rule (Simulator, Docker…).
- `per_app_name`: the first folder under the root is an app's name; it is locked while an app of that
  name (shown name, bundle name or executable) runs.

## Why the rules are as they are

- **Trash** is `Review` and `Delete`: moving the Trash to the Trash frees nothing, and it is not
  regenerated data.
- **App temporary files** leaves out Homebrew, pip, CocoaPods and Yarn, shown under developer
  downloads, so nothing is counted twice. Playwright's and Puppeteer's browsers, Cypress, Electron
  downloads and Poetry's environments are `manual`: tools do not fetch them again on their own.
- **Old installers** are `.dmg`, `.pkg` and `.zip` files untouched for 30 days, moved to the Trash.
- **Developer downloads** are `Whole` and `clones`: the caches are emptied, the folders stay where the
  tools expect them, and pnpm's store is measured by what removing it would free.
- **Project build folders** search the home folder (depth 8) but never `~/Library`, the Trash, hidden
  folders, packages or links. A `build` folder of one's own is not a build folder: only one beside the file
  that makes it (`target` + `Cargo.toml`, `node_modules` + `package.json`…). They are `Review`: a rebuild
  costs time.
- **Large forgotten files** (over 500 MB, untouched for 90 days) never come from a package, a build folder,
  or Documents and Desktop when iCloud Drive keeps them: trashing a synced file deletes it everywhere,
  and a file kept only in iCloud frees nothing here. Installers are left to "Old installers".
- **Virtual machine disks** hold everything inside the machine (Docker images, containers, volumes): they
  start unticked and the confirmation says so. Removing the file while the app is quit is what the apps
  expect: Docker Desktop makes a new empty disk.
