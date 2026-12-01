# The clean-up

`crates/swab-core/src/clean.rs`. Only ticked items go, each checked again right before.

- **The checks before each removal** (`check_inside`): a plain absolute path (no `.` or `..`),
  strictly inside one of its rule's roots as written and once its parent's links are resolved, the root
  itself not a symbolic link; then the item itself not a symbolic link. `remove_dir_all` does not follow
  links inside a folder.
- **An item in use is never removed**, even ticked by hand: `Scan::selected` leaves it out.
- **`Whole` items are emptied**: their children go one by one, and the root stays.
- **Stop** is a switch read before each removal: what was not reached stays. Progress is reported
  before each item, and once more at the end when not stopped.
- **Gone meanwhile** (`NotFound`) is neither a failure nor freed space.
- **The Trash** is `NSFileManager trashItemAtURL` on macOS. Tests never call it: `clean_with` takes a
  stand-in.
- **What went** is counted per rule (`Outcome::by_rule`) for the result screen; what went to the Trash
  is counted apart, since it is not free until the Trash is emptied.
- **A searched item is checked again** (`search::still_matches`): still a folder of the rule's name with
  its project file beside it, or still a large file, never under a skipped folder. A searching rule's root
  can be the home folder, so being inside it proves little.
- **Commands** go only for an item directly in its rule's root whose name is a device id (five hex groups)
  or a toolchain name (letters, digits, `.`, `_`, `-`) that is not kept. Tests pass a stand-in
  (`Effects::command`) and never run a tool.
