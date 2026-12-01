# The panel's view

`crates/swab/src/view.rs`.

- **Rows.** The list is a virtual `gpui::list`, so a category of thousands of items stays smooth. Its rows
  are the access banner, the categories and their items, an empty-state line and the busy apps; the
  header (name, gauges, figures, sentence, button) and the footer stay fixed. `rows_changed` rebuilds
  the rows and keeps the scroll position; call it whenever their number or height changes. The keyboard
  cursor only stops on categories and items.
- **Polling.** The window reads a running scan or clean-up from shared state every 80 ms instead of
  adding a channel dependency.
- **⌘⌫ everywhere.** It is bound with no context so it also works inside the confirmation, which is not
  inside the view. Its handler is global and must `cx.defer` before `window.update`: the window is busy
  dispatching the key, and an update then fails silently.
- **The confirmation.** The kit binds Return to the dialog's OK action, and OK used to clean. The dialog
  now has its own footer: Cancel (primary, rightmost) and Clean Up (danger, outline); OK and Return only
  close. A preview run (`preview_confirmation`) opens it once scanned and cannot clean, whatever is
  clicked or typed.
- **The category tick has three states**, drawn by Swab since the kit's checkbox has no mixed one: an
  empty box ticks everything, a dash or a tick unticks everything.
- **The access banner** is one line that opens on the steps; put aside, it stays aside until the next
  launch (not stored).
  "Relaunch Swab" opens a new copy a second later (`sleep 1; open -n`) and quits: macOS applies a new
  Full Disk Access only to a process started after it.
- **Wording.** "X free" against "Y can go", "Scanned 2 min ago": Swab's own words. Free space is what an
  ordinary user can still write (`f_bavail`), as `df` says it; sizes are in decimal units, as Finder
  shows them. The sentence shows a decimal when whole units would show the same size twice
  (`format::bytes_precise`). "used … ago" is the newest modification inside an item, the closest thing
  to last use Swab can read. What is scanned and removed is named as the list names it, never by its
  path.
- **The look.** The primary button wears the icon's teal-to-blue gradient (the kit's `button_primary`
  token takes a gradient). The kit's yellow is too light on white, so warning text uses a darker amber.
  The kit's dialog veil is nearly transparent; Swab sets 32 % (light) and 55 % (dark). The theme is set
  again after each light or dark change, since the kit reloads its own then.
- **The gauges** sit in three equal columns: a long detail is cut, never widens its column. Each ring is
  drawn as two arcs, since one arc over more than half a turn loses its shape.
- **A line that waits says why**: an open app, a build of the last 15 minutes, a long download to get it
  back, or no way back but reinstalling (`item_status`).
- **The result screen** keeps its title on top and Done at the bottom; what went and what to do next
  scroll between them, since a clean-up of many categories is taller than the panel.
