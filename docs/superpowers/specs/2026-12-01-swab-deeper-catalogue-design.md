# Swab — a deeper catalogue (part A of "find all the space")

Asked by the owner on 2026-12-01: his Mac has a 500 GB disk and he fights for space all day; after a
clean-up with Swab, System Settings still showed 255 GB of "System Data" and 118 GB of "Documents". He
wants Swab to go all the way: clean a Mac easily and calmly to make room. He chose, among three ways,
**C**: first a deeper catalogue (this document, part A), then a "where did my space go?" explorer
(part B, a separate design later).

## What was found on his Mac (read only, 2026-12-01)

| What | Real size | Comes back by itself? |
| --- | --- | --- |
| Docker Desktop's virtual disk (`Docker.raw`, 128 GB declared) | 49 GB | No: images and volumes are lost. Untouched since August 2025. |
| Build folders in his projects (`target/`, `node_modules`, `.next`…: 103 of them) | 46 GB | Yes, at the next build or install |
| Tool caches in `~/.cache` (Hugging Face models 6.2 GB, `uv` 5.1 GB, others) | 14 GB | Yes, downloaded again when needed |
| iOS simulators (14 devices) | 12 GB | Yes, Xcode makes them again |
| Caches inside apps' data in `~/Library/Application Support` (part of 24 GB) | a few GB | Yes |
| Rust toolchains in `~/.rustup` | 2.3 GB | Yes, installed again when needed |

## Goals

- Find and offer this space with Swab's usual promise: each line belongs to a rule that knows what it
  is, says in plain words what removing it does, and is checked again right before it goes.
- What regenerates by itself starts ticked; what costs the user something (a rebuild, a download, data
  that does not come back) starts unticked, with its age, so the user decides line by line.
- Keep the panel as it is: new categories are new rows, with the same look, words, locks and
  confirmation.

## Non-goals

- Part B, the explorer of the largest folders anywhere: a later design.
- Uninstalling apps, cleaning other users' folders or system folders outside the home (they need an
  administrator), Time Machine snapshots.
- An AI agent; launch at login; automatic cleaning.

## Anti-goals

- Removing a folder that only looks like a build folder (a `build` folder of the user's own, a committed
  `dist`): a build folder counts only beside the file that makes it.
- Touching anything inside `~/Library` with the project search, or following a link anywhere.
- Removing anything of an app that is running (Docker, Simulator, VS Code…).
- A scan that becomes slow enough to make the panel feel stuck: it must stay in seconds on this Mac.

## Approaches considered

- **A. Rules that search (chosen first).** Some rules walk a folder looking for known patterns instead of
  listing fixed paths. Safe, line by line, covers the ~115 GB found here.
- **B. An explorer of the largest folders.** Sees everything, protects nothing: the user alone judges.
  Chosen second, as a net for what no rule knows.
- **C. A, then B** — the owner's choice.

## The new rules (macOS)

Each is a category in the panel, with everyday words, a "What is this?" text and its locks.

1. **Project build folders** — `Review`, `Delete`, unticked.
   - Search from the home folder, skipping `~/Library`, the Trash, hidden folders (but those listed below)
     and anything behind a link, down to a depth of 8; once a build folder is found, its inside is not
     searched again (no `node_modules` inside `node_modules`).
   - A folder is a build folder only beside its project file:
     `target` + `Cargo.toml`; `node_modules` + `package.json`; `.next` / `.nuxt` / `.svelte-kit` /
     `.turbo` / `.parcel-cache` + `package.json`; `Pods` + `Podfile`; `build` + `build.gradle` or
     `build.gradle.kts`; `.gradle` + `settings.gradle` or `settings.gradle.kts`; `DerivedData` +
     an `*.xcodeproj` beside it; `.venv` + `pyproject.toml` (a virtual environment: rebuilt by the tool
     that made it).
   - Each item shows the project's name and the kind ("kerno · Rust build"), its size and when it was
     last built (the newest change inside it).
   - Ticking the whole category ticks every build folder; the age shown and the largest-first order let
     the user leave out a project worked on this week.
2. **Caches inside apps** — `Safe`, `Delete`, ticked.
   - In each folder of `~/Library/Application Support` (depth up to 3): folders named `Cache`,
     `Caches`, `Code Cache`, `GPUCache`, `DawnCache`, `GrShaderCache`, `ShaderCache`, `CachedData`,
     `Service Worker/CacheStorage`. These are the Chromium/Electron caches apps like VS Code, Slack and
     Claude keep.
   - Locked while the app owning the folder runs: the app is matched by the folder's name against the
     running apps' names and bundle ids.
3. **Tool caches** — in `~/.cache`, each entry is an item. `Safe`, `Delete`, ticked, except model stores
   that cost a long download (`huggingface`, `torch`, `whisper`, `lm-studio`): `Review`, unticked.
4. **Rust toolchains** — each toolchain in `~/.rustup/toolchains` but the default one
   (`~/.rustup/settings.toml`) and any pinned by a `rust-toolchain.toml` found by rule 1's search.
   `Review`, `Delete`, unticked.
5. **iOS simulators** — each device in `~/Library/Developer/CoreSimulator/Devices`, named from its
   `device.plist` (name and iOS version), with when it was last used. `Review`, unticked. Removed with
   `xcrun simctl delete <id>`, not by removing the folder, so Xcode's list stays right. Locked while
   Simulator runs.
6. **Virtual machine disks** — `Review`, `Delete`, unticked, with the warning "everything inside is lost:
   images, containers, volumes".
   - Docker Desktop: `~/Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw`.
   - OrbStack, UTM and Parallels: their disk images in their known places.
   - Locked while the app runs. Size is the real allocated size, not the declared one.
7. **Large forgotten files** — files over 500 MB in Downloads, Desktop and Documents, unmodified for 90
   days, not already offered by "Old installers". `Review`, `Trash`, unticked.

## What must still hold (engine)

- **Checks before each removal.** Today an item must be strictly inside one of its rule's roots. A
  searching rule's root is the home folder, which would allow almost anything: so each item must also
  still match its rule right before it goes (same name pattern, its project file still beside it, not a
  link, not inside an excluded folder). That check lives in the engine and has its tests, like today's.
- **No link followed**, unreadable folders skipped and reported, one `lstat` per entry, three threads.
- **Sizes are what removing frees**, as today (hard links, APFS clones).
- **Tests** build made-up homes with each pattern and its traps: a `build` folder without its project
  file, a `target` that is a link, a `node_modules` inside a `node_modules`, a project inside `~/Library`.
  Nothing is removed on the owner's Mac during development.

## Constraints

- Searching Desktop, Documents and Downloads makes macOS ask once per folder for access when Swab has no
  Full Disk Access: the access banner must explain it, and the scan must not wait on those questions.
- The scan of this Mac must stay in seconds: measure before and after (`docs/BENCH.md`), with the
  search pruned as described.
- The idle cost of the menu bar app does not change: searching happens only during a scan.

## Left to the builder

- The exact plain-language names and "What is this?" texts, in the voice of the existing categories.
- Whether rule 1 groups items by project in the list or shows one line per build folder.
- How the search is shared between threads.
- The UI of the virtual machine warning: in the row, in the confirmation, or both (at least the
  confirmation must say it when such an item is ticked).

## Calls made after the builder's review (the writer's calls, to check)

1. **Build folders in use.** No app lock (an open editor would lock them all day). Instead, a build folder
   changed in the last 15 minutes is locked as "being built": a `cargo` or `npm` run is probably writing
   to it.
2. **Large forgotten files.** The search goes down through Downloads, Desktop and Documents, but never
   into a package (a folder macOS shows as one file: `.app`, `.photoslibrary`, `.fcpbundle`, `.utm`,
   `.pvm`, `.bundle`…), never into a build folder rule 1 offers, and never into folders kept in iCloud
   Drive: trashing a synced file deletes it on every device, and a file kept only in iCloud frees nothing
   here. Files already offered elsewhere (old installers, virtual machine disks) are left out.
3. **Speed.** The target is a scan of this Mac under 15 seconds, sizes in the same pass, measured before
   and after in `docs/BENCH.md`. Only if it misses would rows show first and sizes after.
4. **Caches inside apps, and running apps.** An app folder is locked when its name matches a running
   app's name, its bundle name (VS Code's is "Code") or its bundle id. With no match it is offered, ticked:
   these are caches the apps rebuild.
5. **Removal through the tools' own commands.** Simulators go with `xcrun simctl delete <device id>`, Rust
   toolchains with `rustup toolchain uninstall <name>`. The engine gains a second kind of removal, a
   command, with the same checks first: the id must be a device found by the scan in its folder, the
   toolchain one listed in `~/.rustup/toolchains` and not the default.
6. **Virtual machine disks.** Removing the disk file while the app is quit is the intended removal (Docker
   Desktop makes a new empty disk at its next start). macOS may ask the user to let Swab reach another
   app's container; a refusal is reported in plain words ("macOS did not allow it"), never as a crash.
