# Apps: names, icons, the ones open now

`crates/swab/src/apps.rs`.

- **Open apps** are the bundle ids `NSWorkspace.runningApplications` gives, read when a scan starts.
- **Names and icons.** A cache folder named by a bundle id leads to the installed app
  (`URLForApplicationWithBundleIdentifier`); its name is the one Finder shows, its icon one
  representation near 64 pixels. GPUI could not draw the TIFF AppKit gives directly, so the icon goes
  through `NSBitmapImageRep` to PNG: that export takes a properties dictionary objc2 cannot type-check,
  hence its `unsafe` call.
- **Readable names** when no app is found: a bundle id has at least three parts (`com.vendor.App`
  gives "App"; `app.log` stays "App.log"); dashes and underscores become spaces; a few folders whose
  names say little get a plain one ("Playwright browsers", "Crash reports").
- **The Mac's name** is the one Sharing settings give (`scutil --get ComputerName`), read once.
