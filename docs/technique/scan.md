# The scan

`crates/swab-core/src/scan.rs`. Read only: it never writes and never follows a symbolic link.

- **Categories one by one, folders on three threads.** Rules are scanned in order and each finished
  category is handed over (`Event::Category`), so the window fills as the scan goes. Inside a category
  the folders still to read are shared between `THREADS` (3) threads: sharing items instead left one
  big item (a 7 GB pnpm store) on one thread. An idle thread sleeps 1 ms while others may still hand out
  folders. Three threads keep the machine usable meanwhile.
- **One `lstat` per entry.** The listing gives the names, `symlink_metadata` the rest; nothing is read
  twice.
- **Sizes are what removing frees.** Allocated blocks, not lengths. A file with several hard links counts
  only when all its links are inside the item (counted per item while scanning): removing the item frees
  it then, and only then. Each thread tallies such files by (item, device, inode) as (links, links seen,
  bytes); the tallies are summed once the threads are done.
- **APFS clones.** pnpm on macOS installs packages as clones, not hard links: every file of a store has
  one link, and its blocks are shared with the copies in projects. For rules marked `clones`, each
  file's private bytes come from `getattrlist(ATTR_CMNEXT_PRIVATESIZE)`. That call is the engine's one
  `unsafe` block (`private_bytes`): the buffer is sized and owned there, its size handed to the kernel.
  A cloned 315 MB store counts 0. When the file system does not say, the allocated blocks count.
- **Unreadable folders** (no Full Disk Access) go to the category's `skipped` list; the rest is still
  listed. A missing root is the usual case (no Xcode) and is passed over silently; a root that is a link
  is never entered.
- Items with no size are not listed; items are sorted largest first.
- **A category's tick** (`Category::ticked`) counts only items that can be ticked: `Some(true)` all
  ticked, `Some(false)` none, `None` some.
- **Searching rules** (`search.rs`) walk their roots on the same three threads, sharing the folders still
  to read. A folder's own name is checked before its siblings are looked at for a project file: the other
  way round costs entries × entries in a big folder. A found build folder is not entered again.
- **Being built.** A build folder whose newest change is under 15 minutes old is locked (`being_built`):
  a `cargo` or `npm` run is probably writing to it.
