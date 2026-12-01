# Swab — project notes for Claude

Swab cleans up a Mac's storage: a read-only scan of a fixed catalogue, ticks, one confirmation, the
clean-up. Rust with GPUI (`gpui-kit =0.9.1`, same base as Kerno, github.com/EvanPluchart/kerno). Code, comments,
commits, docs and UI text in English. Decisions in `docs/DECISIONS.md`; the v1 design in
`docs/superpowers/specs/`.

## Never

- Clean anything on this Mac during development. Scans (read only) are fine; removals are tested on
  temporary folders only, and the Trash with a stand-in (`clean_with`). The owner runs the first real
  clean-up.
- Weaken the engine's checks (`crates/swab-core/src/clean.rs`): only ticked items, strictly inside a rule's
  folders, never a symbolic link. Each has a test in `crates/swab-core/tests/engine.rs`.
- Push, change the repository's visibility or publish without the owner's word each time.
- Drive the owner's mouse or keyboard. Check the real app with `scripts/capture.sh` (its own window only)
  and stop what you launched.

## Layout

- `crates/swab-core`: `catalog` (rules per platform), `scan`, `search` (rules that search), `clean`,
  `disk`, `format`, `update` (versions and GitHub's answers, no I/O).
- `crates/swab`: `main.rs` (start-up, capture hooks), `panel.rs` (the menu bar panel: open, close,
  place), `menubar.rs` (the menu bar item; its `unsafe` is there), `view.rs` (the whole UI) and
  `view/tests.rs`, `gauges.rs` (memory, CPU, GPU, busy apps), `apps.rs` (app names and icons, open apps),
  `brand.rs` (colours, embedded icons), `update.rs` (updates from GitHub releases) and
  `view/updates.rs` (its row in the panel). Never let an update trial touch the owner's
  `/Applications/Swab.app`: try it on a copy in a scratch folder.
- Trial runs put an item in the owner's menu bar: keep them short, stop each by its pid, and never touch
  a Swab he started. `scripts/idle-cost.sh closed|open` measures what Swab costs while it waits.
- Capture hooks exist only with the `capture` feature (off in the bundle; `scripts/capture.sh` and
  `scripts/timing.sh` turn it on). Captures on made-up data: `SWAB_HOME=<scratch folder>` with
  `scripts/capture.sh`, the folder copied with `cp -R`, not `cp -c`; demonstration
  clean-ups (`SWAB_DEMO_CLEAN=1`) only run on a folder under the temporary folder. Measurements:
  `docs/BENCH.md`.
- `scripts/bundle-macos.sh` → `dist/Swab.app`; `scripts/capture.sh` → a PNG of the window after a scan.

## Checks

`nice -n 10` for builds and tests, `jobs = 3` (in `.cargo/config.toml`). Before a commit:
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (also with `--features capture`),
`cargo test` (also `-p swab --features capture`). Before rebuilding `dist/Swab.app`, check no Swab of the
owner's is open (`pgrep -fl Swab.app`); if one is, do not replace the bundle. Keep `target/` under 15 GB;
`df -h /` before heavy builds.

## Commits

Small and local, `type(scope): sentence` as in Kerno (`feat(core): …`, `fix(app): …`, `docs: …`).
