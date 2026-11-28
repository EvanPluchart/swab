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
- **Made-up homes for pictures** are copied with `cp -R`, never `cp -c`: a cloned copy shares its blocks,
  and cleaning it frees nothing.
