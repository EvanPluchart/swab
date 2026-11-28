# The catalogue

`crates/swab-core/src/catalog.rs` holds one function per platform; macOS only so far. Paths are built from
the home folder, so tests point a whole catalogue at a temporary home.

## A rule

- `name`, `description`, `details`: everyday words, no jargon; `details` answers "What is this?": what
  it is and what happens once it is removed.
- `safety`: `Safe` regenerates by itself and starts ticked; `Review` is the user's own files and starts
  unticked.
- `action`: `Delete` removes for good, so the space comes back at once; `Trash` moves to the Trash.
- `mode`: `Children` makes each entry of a root an item (each app's cache, each DerivedData project);
  `Whole` makes each root one item, which cleaning empties while keeping the folder.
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

## Why the rules are as they are

- **Trash** is `Review` and `Delete`: moving the Trash to the Trash frees nothing, and it is not
  regenerated data.
- **App temporary files** leaves out Homebrew, pip, CocoaPods and Yarn, shown under developer
  downloads, so nothing is counted twice. Playwright's and Puppeteer's browsers, Cypress, Electron
  downloads and Poetry's environments are `manual`: tools do not fetch them again on their own.
- **Old installers** are `.dmg`, `.pkg` and `.zip` files untouched for 30 days, moved to the Trash.
- **Developer downloads** are `Whole` and `clones`: the caches are emptied, the folders stay where the
  tools expect them, and pnpm's store is measured by what removing it would free.
