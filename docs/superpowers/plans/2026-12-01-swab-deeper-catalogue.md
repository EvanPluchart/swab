# Deeper catalogue (part A) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Seven new categories that find the space the owner's Mac hides (build folders, caches inside
apps, tool caches, Rust toolchains, iOS simulators, virtual machine disks, large forgotten files), with
Swab's checks before every removal.

**Architecture:** The engine learns two ways of finding items (`Mode::Search`, a pruned walk for named
folders or large files; `Mode::Paths`, known file or package paths) and one way of removing them
(`Action::Command`, through the tool that owns them). Locks grow from bundle ids to running apps' names
and to "built in the last 15 minutes". The panel shows the new rows with the existing look.

**Tech Stack:** Rust 2024, `swab-core` (no GPUI), GPUI through `gpui-kit`, objc2 for running apps.

**Spec:** `docs/superpowers/specs/2026-12-01-swab-deeper-catalogue-design.md`

## Global Constraints

- Code rules of D-020: no comments (but `// SAFETY:` and `#[expect]` reasons), domain names, paragraphs;
  the why in `docs/technique/`.
- Nothing is removed on the owner's Mac during development; removals in tests happen in temporary
  folders; the Trash and outside commands are stand-ins in tests.
- No link is ever followed; an item still matches its rule right before it goes.
- New rules: Review rules start unticked; "Caches inside apps" and tool caches (but model stores) start
  ticked.
- Thresholds: build folder locked if changed in the last 15 minutes; large files over 500 MB, unmodified
  for 90 days; search depth 8 (projects), 3 (app caches).
- Scan of this Mac under 15 s (`docs/BENCH.md`).
- `nice -n 10`, 3 jobs; fmt, clippy `-D warnings` and tests with and without `--features capture`.

## Review Focus

1. A `build`, `dist` or `target` folder of the user's own, with no project file beside it, is never
   offered — test in Task 2.
2. A folder that becomes a link between scan and clean, or a project file removed meanwhile, is refused
   at clean time — test in Task 3.
3. iCloud-synced Desktop/Documents are never searched for large files — test in Task 7.
4. A command removal is refused for an id the scan did not find in its folder (`../`, a path, garbage) —
   test in Task 5.
5. A running app (Docker, Simulator, an Electron app by name) locks its items — tests in Tasks 4, 5, 6.

---

### Task 1: Engine types for the new rules

**Files:** Modify `crates/swab-core/src/catalog.rs`, `scan.rs`, `clean.rs`, `lib.rs`,
`crates/swab-core/tests/engine.rs`; callers in `crates/swab/src/{view.rs,view/tests.rs,apps.rs}`.

**Interfaces (Produces):**
- `catalog::Mode::{Children, Whole, Search(Search), Paths}`.
- `catalog::Search { targets: &'static [Target], depth: usize, skip: Vec<PathBuf>, large_files: Option<LargeFiles> }`;
  `Target { folder: &'static str, beside: &'static [&'static str] }` (`beside` empty: any place;
  an entry starting with `*.` matches an extension, e.g. `*.xcodeproj`);
  `LargeFiles { at_least: u64, older_than: Duration, leave_out: &'static [&'static str] }`.
- `catalog::Action::{Delete, Trash, Command(Tool)}`; `Tool::{Simulator, RustToolchain}`.
- `Rule` gains `keep: Vec<String>` (names left out, computed when the catalogue is built),
  `slow: &'static [&'static str]` (entries that start unticked, "slow to download again"),
  `locked_by: &'static [&'static str]` (bundle ids whose running locks every item),
  `per_app_name: bool` (the item's first folder under the root names its app).
- `scan::Item` gains `being_built: bool`, `slow: bool`; `label` becomes `Option<String>`.
- `scan::Running { bundle_ids: HashSet<String>, names: HashSet<String> }`; `Scan::mark_in_use(&mut self, running: &Running)`.
- `clean::Effects<'a> { trash: &'a dyn Fn(&Path) -> io::Result<()>, command: &'a dyn Fn(&str, &[&str]) -> io::Result<()> }`;
  `clean_with(scan, effects: &Effects, stop, on_progress)`; `clean::system_effects()`.

- [ ] Step 1: change the types, adapt every existing rule (`keep: vec![]`, `slow: &[]`, `locked_by: &[]`,
  `per_app_name: false`) and every caller; existing tests unchanged in meaning.
- [ ] Step 2: `nice -n 10 cargo test` — all 42 pass; with `-p swab --features capture` 23 pass.
- [ ] Step 3: commit `refactor(core): rule kinds for searching, commands and locks`.

### Task 2: Project build folders (search)

**Files:** `catalog.rs` (rule `build-folders`), `scan.rs` (`search_jobs`), `tests/engine.rs`.

- [ ] Step 1: tests in `engine.rs`:
  `build_folders_are_found_only_beside_their_project_file` — a home with `a/Cargo.toml`+`a/target/x`,
  `b/package.json`+`b/node_modules/m/x`, `c/target/x` (no Cargo.toml), `d/build/x` (no gradle file),
  `e/node_modules/n/node_modules/x` beside `e/package.json`, `Library/p/Cargo.toml`+`Library/p/target/x`,
  `f/target` a link to `a/target`: items are exactly `a/target`, `b/node_modules`, `e/node_modules`;
  all unticked; labels `"a · Rust build"`, `"b · Node packages"`.
- [ ] Step 2: run, expect FAIL.
- [ ] Step 3: implement `fn search_jobs(rule: &Rule, search: &Search, skipped: &mut Vec<PathBuf>) -> Vec<Job>`:
  an iterative walk from each root using `DirEntry::file_type()` (no extra stat), never into links,
  hidden folders, `search.skip` or deeper than `depth`; a folder whose name is a target and whose parent
  holds one of `beside` becomes a job and is not entered. Rule targets: `target`/Cargo.toml,
  `node_modules`/package.json, `.next` `.nuxt` `.svelte-kit` `.turbo` `.parcel-cache`/package.json,
  `Pods`/Podfile, `build`/build.gradle build.gradle.kts, `.gradle`/settings.gradle settings.gradle.kts,
  `DerivedData`/`*.xcodeproj`, `.venv`/pyproject.toml. Kinds for labels: "Rust build", "Node packages",
  "web build", "CocoaPods", "Gradle build", "Gradle cache", "Xcode build", "Python environment". Roots:
  home; skip: `~/Library`, `~/.Trash`. Depth 8.
- [ ] Step 4: pass; commit `feat(core): project build folders`.

### Task 3: Every searched item still matches at clean time; "being built"

**Files:** `catalog.rs` (`Rule::still_matches(&self, path: &Path) -> bool`), `clean.rs`, `scan.rs`.

- [ ] Step 1: tests: `a_searched_item_is_checked_again_before_it_goes` (scan `a/target`, then remove
  `a/Cargo.toml` → clean refuses, `a/target` stays; scan again, replace `a/target` by a link → refused);
  `a_build_folder_changed_in_the_last_quarter_hour_is_locked` (fresh `target` → `being_built`,
  `in_use`, unticked; a target dated 1 hour back is not).
- [ ] Step 2: FAIL; Step 3: implement (`still_matches` checks target name, `beside`, not in `skip`;
  `remove` calls it for `Mode::Search`); `being_built` when `modified` is within 15 minutes.
- [ ] Step 4: pass; commit `feat(core): searched items checked again; folders being built are locked`.

### Task 4: Caches inside apps, tool caches, Rust toolchains

**Files:** `catalog.rs`, `scan.rs` (`mark_in_use` by names), `tests/engine.rs`.

- [ ] Step 1: tests:
  `caches_inside_apps_are_found_and_locked_by_the_app_name` — `Library/Application Support/Code/Cache/x`,
  `…/Code/Code Cache/js/x`, `…/Slack/Service Worker/CacheStorage/x`, `…/Notes/Data/x` (not a cache):
  three items, ticked; `Running { names: {"Code"} }` locks both Code items.
  `tool_caches_start_ticked_but_model_stores` — `.cache/uv`, `.cache/huggingface`: uv ticked, huggingface
  unticked and `slow`.
  `the_default_rust_toolchain_is_never_offered` — `.rustup/settings.toml` with
  `default_toolchain = "stable-aarch64-apple-darwin"`, toolchains `stable-…`, `1.80.0-…`: only `1.80.0-…`.
- [ ] Step 2: FAIL; Step 3: rules `app-caches-inside` (Search, root Application Support, depth 3,
  targets `Cache Caches "Code Cache" GPUCache DawnCache GrShaderCache ShaderCache CachedData CacheStorage`,
  `per_app_name`), `tool-caches` (Children of `~/.cache`, `slow: huggingface torch whisper lm-studio`),
  `rust-toolchains` (Children of `~/.rustup/toolchains`, `keep` = default from settings.toml,
  `Action::Command(Tool::RustToolchain)`, Review). Running names = localized name, executable name and
  bundle file stem (`apps::running`).
- [ ] Step 4: pass; commit `feat(core): caches inside apps, tool caches, Rust toolchains`.

### Task 5: iOS simulators through `xcrun simctl`

**Files:** `catalog.rs`, `scan.rs` (labels from `device.plist`), `clean.rs` (command removal).

- [ ] Step 1: tests: `simulators_are_named_and_removed_by_their_tool` — `Devices/<uuid>/device.plist` (XML
  with `name` "iPhone 16" and `runtime` "com.apple.CoreSimulator.SimRuntime.iOS-18-2"): label
  "iPhone 16 · iOS 18.2"; clean calls the stand-in with `("xcrun", ["simctl","delete",<uuid>])`; the
  folder is not touched by Swab. `a_command_removal_refuses_what_the_scan_did_not_find` — an item whose
  name is not a UUID (`../x`, `a b`) → refused, no command run. Locked by `com.apple.iphonesimulator`.
- [ ] Step 2: FAIL; Step 3: implement (labels read with `plutil -convert json -o - <plist>` or a plain XML
  read of the two keys; ids checked: simulator = 36-char UUID, toolchain = `[A-Za-z0-9._-]+` and a folder
  in `~/.rustup/toolchains`); `system_effects().command` runs the program and fails on a non-zero exit.
- [ ] Step 4: pass; commit `feat(core): iOS simulators, removed through simctl`.

### Task 6: Virtual machine disks

**Files:** `catalog.rs` (`Mode::Paths`), `scan.rs`, `clean.rs`; `crates/swab/src/view.rs` (confirmation).

- [ ] Step 1: tests: `virtual_machine_disks_are_offered_unticked_and_locked_while_their_app_runs` —
  `Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw` (a 1 MB file): one item, unticked,
  label "Docker Desktop"; `Running { bundle_ids: {"com.docker.docker"} }` locks it; clean removes the file
  only. App test `the_confirmation_warns_when_a_virtual_machine_disk_is_ticked`: the dialog's description
  contains "Everything inside the virtual machine disks is lost".
- [ ] Step 2: FAIL; Step 3: paths: Docker `Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw`
  (Docker Desktop, locked by `com.docker.docker`); OrbStack `Library/Group Containers/HUAQ24HBR6.dev.orbstack/data/data.img`
  (OrbStack, `dev.kdrag0n.MacVirt`); UTM packages in `Library/Containers/com.utmapp.UTM/Data/Documents/*.utm`
  (`com.utmapp.UTM`); Parallels `Parallels/*.pvm` (`com.parallels.desktop.console`). `Mode::Paths` items are
  the paths themselves; their check: the item is one of the rule's paths, not a link.
- [ ] Step 4: pass; commit `feat(core): virtual machine disks`.

### Task 7: Large forgotten files

**Files:** `catalog.rs`, `scan.rs`.

- [ ] Step 1: tests: `large_forgotten_files_skip_packages_build_folders_and_icloud` — in Downloads a 600 MB
  sparse-free file dated 100 days back (write 600 MB? use a small threshold: the rule's `at_least` is a
  parameter; the test builds the rule with `at_least: 1_000_000`), one dated 10 days back, one inside
  `x.photoslibrary/`, one inside `p/node_modules/` beside `p/package.json`, a `.dmg` (left to old
  installers): only the first. With `Library/Mobile Documents/com~apple~CloudDocs/Documents` present,
  Documents and Desktop are not searched.
- [ ] Step 2: FAIL; Step 3: rule `large-files` (Search over Downloads, Desktop, Documents minus the
  iCloud-synced ones, `LargeFiles { at_least: 500_000_000, older_than: 90 days, leave_out: dmg pkg zip }`,
  packages = folders whose extension is `app photoslibrary fcpbundle utm pvm bundle logicx band imovielibrary`,
  build folders of Task 2 left out, `Action::Trash`, Review).
- [ ] Step 4: pass; commit `feat(core): large forgotten files`.

### Task 8: The panel, measurements, docs

**Files:** `crates/swab/src/{view.rs,apps.rs,brand.rs,view/tests.rs}`, `docs/BENCH.md`,
`docs/technique/{catalog,scan,clean,window}.md`, `docs/DECISIONS.md`.

- [ ] Step 1: rows: item names from `label`; status lines "Built in the last 15 minutes: wait for the
  build to finish" (`being_built`) and "Large to download again" (`slow`); icons and colours for the seven
  rules; app test `new_categories_show_with_their_names_and_locks`.
- [ ] Step 2: `scan_time` on this Mac (read only): before (current `main`) and after, 3 runs each; under
  15 s; record in `docs/BENCH.md`.
- [ ] Step 3: technique notes and D-021 (the owner's ask and the calls of the design).
- [ ] Step 4: full checks, captures of the new rows on a made-up home, bundle (no Swab of the owner's
  open); commit.
