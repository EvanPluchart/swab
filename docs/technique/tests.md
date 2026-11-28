# Testing

- **Removals only in temporary folders.** The engine's tests build homes under the temporary folder;
  the Trash is a stand-in. App tests that clean use rules that delete (never the real Trash).
- **Open apps in tests** are given (`Startup::running`), so what runs on the Mac does not change results.
- **GPUI.** A dialog needs the kit's root: open the window with `gpui_kit::open_window`, not
  `cx.add_window` ("component window state is missing"). Scans and clean-ups poll on a timer: advance
  the clock (`settle`). Bounds read after the clock moved are stale until `window.refresh()`: refresh
  before clicking by `debug_bounds`.
- **Negative controls.** The tests on the category tick and on Return were checked by undoing the fix and
  watching them fail.
- **The list of caches that do not come back** is pinned at six names, each a direct child of the caches
  folder, so it stays short.
- **Clones in tests.** `fs::copy` clones on APFS, which is how the clone test makes a file whose blocks
  are shared; on a volume that does not clone, the test checks nothing and says so.
- **Made-up homes for pictures** are copied with `cp -R`, never `cp -c`: a cloned copy shares its blocks,
  and cleaning it frees nothing.
- **The 5,000-item category** must draw a frame in under 60 ms in a debug build on a busy machine: only a
  virtual list does; drawing every row would take far longer.
