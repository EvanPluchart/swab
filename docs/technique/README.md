# Technique

The code carries no comments (decision D-020): names say what it does. The why that a name cannot carry
(a trap, a known limit, a rule applied) is here, one file per subject.

| File | Subject |
| --- | --- |
| [catalog.md](catalog.md) | What a rule says and why each rule is as it is |
| [scan.md](scan.md) | The scan: threads, one `lstat` per entry, exact sizes |
| [clean.md](clean.md) | The clean-up and its checks before each removal |
| [window.md](window.md) | The panel's view: rows, polling, keys, the confirmation, the look |
| [menubar.md](menubar.md) | The menu bar item, the panel's window, opening and closing |
| [gauges.md](gauges.md) | Memory, CPU, GPU and the busy apps |
| [apps.md](apps.md) | App names, icons and the apps open now |
| [tests.md](tests.md) | Testing with GPUI, and made-up homes |
| [packaging.md](packaging.md) | The bundle, its launch check, the disk image, capture hooks |
| [update.md](update.md) | Updates from GitHub releases: the check, the download, the swap |
