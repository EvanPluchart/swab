# Swab v3 — menu bar app with gauges

Asked by the owner on 2026-11-28: « fais la barre de menus avec jauges comme levo ». It replaces D-001's
"a window, no menu bar" (the supervising session's choice): see `docs/DECISIONS.md` D-015. The reading
below is the supervising session's; nothing of Levo's drawing, text or colours is copied.

## What Swab becomes

- **A menu bar item**: Swab's own monochrome glyph (a template image, so it follows the bar) and the
  free space ("42 GB") beside it, refreshed once a minute at most. A click opens or closes the panel.
  No Dock icon (`ActivationPolicy::Accessory`).
- **A panel** under the item: no title bar, rounded corners, kept on screen. From top to bottom: the
  Mac's name, three gauges (Memory, CPU, GPU), v2's clean-up interface as it is, then the five apps that
  use the most memory or CPU (a toggle), with their names and icons, read only. Escape or a click
  elsewhere closes it, except during a confirmation or a clean-up. The footer has "Quit Swab" (⌘Q).
- **Opening**: the panel opens at launch and when Swab is opened again from Finder while running
  (`on_reopen`); macOS's LaunchServices keeps one instance of the bundle, so Swab adds no lock of its
  own (a lock would also stop trial runs beside the owner's).

## Light by design

- Panel closed: no window, no gauge sampling, no scan; one timer a minute for the free space.
- Panel open: gauges every 2 s on a background thread; a scan on opening only when the last one is more
  than 5 minutes old.
- Closing the panel drops its window; the clean-up state lives on in the view, which the next panel
  shows again.

## Sources

- Memory and CPU: `sysinfo` (already in the lock through GPUI), which keeps that code safe; processes
  grouped by the `.app` bundle their executable lives in, so helpers count for their app.
- GPU: the utilisation the driver publishes in the IOKit registry (`ioreg -r -c IOAccelerator`,
  "Device Utilization %"), read only while the panel is open. Missing → the gauge says so.
- Per-app GPU use is not public: not shown.

## Unsafe

The menu bar item needs a target for its button's action: `setTarget:` and `setAction:` are `unsafe`
in objc2. They live in `menubar.rs`, documented, and a test checks that the target class answers the
selector given.

## Left for later

Launch at login, quitting an app from the list, uninstalling, an automatic mode, an AI agent.
