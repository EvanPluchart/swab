# The menu bar item and the panel

`crates/swab/src/menubar.rs`, `crates/swab/src/panel.rs`, `crates/swab/src/main.rs`.

- **No menu bar item in GPUI.** Swab's is an `NSStatusItem` through objc2. Its button needs a target and
  an action: `setTarget:`, `setAction:` and the target class's `init` are `unsafe` in objc2, and live in
  `menubar.rs` only. The target is kept as long as the item, and the item for the whole run: dropping
  it takes it off the bar; a test checks the class answers the selector it is given. Clicks
  reach GPUI through a `futures-channel` stream.
- **The glyph** is a template image of 18 points (`assets/icons/menubar.svg`), so it follows the bar's
  light or dark. The free space beside it is read once a minute, panel open or not.
- **The panel** is a `WindowKind::PopUp` window, transparent behind its rounded corners. It is placed
  under the item and kept inside the visible screen (`panel_bounds`). Right after launch the item has
  no place yet (its frame reads at y = 0): its place is used only once it sits in the menu bar, and the
  panel opens 300 ms after launch, at the top right of the main screen if the item still cannot say.
- **Closing.** Escape, losing focus, or a second click on the item, except while the confirmation is
  open or a clean-up runs. The click that makes the panel lose focus also reaches the item: a click
  within 350 ms of closing is that same click, not a new opening. Closed, the panel has no window; the
  view and what it found are kept. Opened more than 5 minutes after the last scan, it scans again.
- **No Dock icon**: `ActivationPolicy::Accessory`, and `LSUIElement` in the bundle. Quit is in the
  footer, with ⌘Q.
- **One instance.** macOS's LaunchServices does not start a second copy of a running bundle; opening it
  again from Finder reopens the panel (`on_reopen`). Swab adds no lock, which would also stop trial runs
  beside a copy someone already runs.
- The status item's window belongs to the system: `screencapture -l` cannot take it alone.
