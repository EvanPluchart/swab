# Swab v2 — design

Asked by the owner on 2026-11-28: « ameliore le design de lapp et opti la. fais en sorte quon ai des
interractions intelligentes et facilitante a lutilisation de monsieur tout le monde ». The reading below
(points A, B, C) is the supervising session's, under the owner's delegation; see `docs/DECISIONS.md` D-008.

## Who it is for

Someone whose Mac says the disk is almost full, who does not know what a cache is and fears deleting
something important. Every line must make sense without those words, and the next step must always be
clear.

## The window, top to bottom

1. **Answer first.** A summary card: "You can free 14 GB safely. You'll then have 51 GB free." and one
   primary button, "Clean Up 14 GB…", which opens the confirmation. A disk bar in three parts: used,
   freeable (what is ticked), free. While scanning, the card says what Swab is looking at and the
   categories appear one by one.
2. **Full Disk Access banner**, once, when macOS hides folders: what Swab cannot see, three plain steps,
   "Open Settings" and "Relaunch Swab".
3. **The list**, for who wants to check: everyday category names, a one-line description, "What is
   this?" on demand (what it is, what happens after removal), a size and a bar proportional to the
   largest category. Expanded rows show the app's name and icon (resolved by macOS), the age and the size;
   the path and "Show in Finder" only on demand. A cache of an app that is open is unticked and says
   "Open now — quit it to clean this".
4. **Cleaning** replaces the list with progress (bar, item, freed so far) and a Stop button that stops
   between items. **The result** says the space freed, free before and after as measured, what went to the
   Trash (recoverable) and what failed, in plain words, with "Done".

Look: Swab's teal-to-blue identity (the icon's colours) for the primary action, the freeable part and
the selection; tinted cards; light and dark tuned; a minimum window size and a layout that reflows.

Keyboard: ↑/↓ move, Space ticks, →/← (and Return) expand and collapse, ⌘R scans again, ⌘⌫ opens the
confirmation and, inside it, confirms. Return and Escape still cancel the confirmation.

## Engine

- Categories are scanned in order and handed to the window one by one; inside a category, items are
  measured on 3 threads.
- One `lstat` per entry. A file with several hard links counts only when all its links are inside the
  item, so its size is what removing the item frees (the pnpm store links into projects).
- `Scan::mark_in_use(bundle ids)` unticks and locks the caches of running apps.
- `clean_with` reports each item, stops between items when asked, and counts what went to the Trash.

## Approaches considered

- Virtual list (`gpui::list`) for the rows, so a category of thousands of items stays smooth; a plain
  column was chosen in v1 with a 200-row cap.
- App names and icons from `NSWorkspace` (bundle id → app → display name and icon) through
  `objc2-app-kit`, already in the lock; a readable name from the folder's name otherwise. Spotlight
  (`mdfind`) per item was too slow.
- Progress through shared state polled by the window every 80 ms, rather than a new channel dependency.
