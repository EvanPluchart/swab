# Updates

`crates/swab-core/src/update.rs` (no I/O: versions, the GitHub answer, the `curl` arguments, checksums)
and `crates/swab/src/update.rs` (the programs it runs), shown by `crates/swab/src/view/updates.rs`.
Ported from Kerno's updater (D-022), macOS only.

- **Who checks.** Only a `Swab.app` laid out as built (`Swab.app/Contents/MacOS/swab`), not under
  `/AppTranslocation/` (Gatekeeper's read-only copy of an app not yet moved), in a folder Swab can write
  (probed by making and removing a folder). A development build, a capture build (`capture` feature) and
  the tests have no updater: they never reach the network. No environment switch: the bundle refuses any
  `SWAB_…` string.
- **When.** When the panel opens and the last check is six hours old or more. No timer, so the cost while
  waiting does not change. The bundle's launch check opens the panel, so it makes one request.
- **The check.** `curl --head` of `/releases/latest`, the redirect not followed, HTTPS only, ten seconds at
  most, user agent `Swab/<version>`, `--disable` so no `~/.curlrc` adds anything. Only a `302` to one of
  Swab's own tags names a release; a pre-release, another host or repository, a query string is ignored.
  A failed check says nothing: the row only shows a newer release.
- **The download.** Into a new folder made `0700` in the user's temporary folder: `SHA256SUMS` first (64 KB
  at most), then `Swab-<version>-macos-arm64.dmg` (512 MB at most), Swab's own names for the files. The
  image's SHA-256 must be the one its line gives, or nothing is opened. The folder is removed afterwards,
  whatever happened.
- **The install.** `hdiutil attach -readonly -nobrowse -noautoopen` on a private mount point; `ditto` copies
  its `Swab.app` to `Swab.app.new-<pid>` beside the running one; the image is detached. The copy must have
  its program, the bundle id `dev.swab.Swab`, the version being installed, and pass
  `codesign --verify --strict` (ad hoc: intact, not who signed it). Then two renames swap it in, the
  old one going to `Swab.app.old-<pid>`, and `open -n` starts the new one; this Swab quits. A failure at
  any step puts the old app back and the row says why; this version keeps running. Never during a
  clean-up: the button is disabled and the call refuses.
- **Leftovers.** At start, folders named `Swab.app.old-<digits>` or `Swab.app.new-<digits>` beside the
  bundle are removed: real folders only, never through a link.
- **Names that go together.** `Version::artifact` and the name `.github/workflows/release.yml` gives the
  image; a test reads the workflow to keep them in step.
- **Programs** are called by their full path (`/usr/bin/curl`, `hdiutil`, `ditto`, `plutil`, `codesign`,
  `open`): an app started by macOS has no shell `PATH`. Tests pass a stand-in `Runner` and run none of them.
