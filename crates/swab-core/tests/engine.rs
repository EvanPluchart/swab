use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use std::sync::atomic::{AtomicBool, Ordering};
use swab_core::catalog::{self, Action, Mode, Rule, Safety};

use swab_core::clean::{Effects, Outcome, check_inside, clean_with};
use swab_core::scan;

fn rule(id: &'static str, safety: Safety, action: Action, mode: Mode, roots: Vec<PathBuf>) -> Rule {
    Rule {
        id,
        name: id,
        description: "",
        details: "",

        safety,
        action,
        mode,
        roots,

        labels: &[],
        per_app: false,
        clones: false,
        exclude: &[],
        manual: &[],
        filter: None,
        ..Rule::default()
    }
}

fn no_command(program: &str, arguments: &[&str]) -> io::Result<()> {
    panic!("no command should run here: {program} {arguments:?}")
}

fn run(scan: &swab_core::Scan, trash: &dyn Fn(&Path) -> io::Result<()>) -> Outcome {
    let effects = Effects {
        trash,
        command: &no_command,
    };
    clean_with(scan, &effects, &AtomicBool::new(false), &mut |_| {})
}

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
}

fn no_trash(path: &Path) -> io::Result<()> {
    panic!("nothing should go to the Trash here: {}", path.display())
}

#[test]
fn sizes_count_every_file_once_and_sort_largest_first() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("cache");

    write(&root.join("small/a"), 10_000);
    write(&root.join("big/a"), 100_000);
    write(&root.join("big/deep/b"), 100_000);

    let found = scan::scan(vec![rule(
        "c",
        Safety::Safe,
        Action::Delete,
        Mode::Children,
        vec![root.clone()],
    )]);

    let items = &found.categories[0].items;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].path, root.join("big"));
    assert!(
        items[0].size >= 200_000 && items[0].size < 260_000,
        "{}",
        items[0].size
    );
    assert!(
        items[1].size >= 10_000 && items[1].size < 30_000,
        "{}",
        items[1].size
    );
    assert_eq!(found.categories[0].size(), items[0].size + items[1].size);
}

#[test]
fn selection_defaults_from_safety_and_totals_follow_the_ticks() {
    let home = tempfile::tempdir().unwrap();

    write(&home.path().join("safe/a"), 4096);
    write(&home.path().join("mine/b"), 8192);
    write(&home.path().join("mine/c"), 8192);

    let mut found = scan::scan(vec![
        rule(
            "safe",
            Safety::Safe,
            Action::Delete,
            Mode::Children,
            vec![home.path().join("safe")],
        ),
        rule(
            "mine",
            Safety::Review,
            Action::Trash,
            Mode::Children,
            vec![home.path().join("mine")],
        ),
    ]);

    let safe = found.categories[0].size();
    assert_eq!(found.categories[0].ticked(), Some(true));
    assert_eq!(found.categories[1].ticked(), Some(false));
    assert_eq!(found.selected_size(), safe);
    assert_eq!(found.selected_count(), 1);

    found.categories[1].items[0].selected = true;
    assert_eq!(found.categories[1].ticked(), None);
    assert_eq!(found.selected_count(), 2);

    found.categories[1].set_all(true);
    assert_eq!(found.selected_size(), safe + found.categories[1].size());
    found.categories[0].set_all(false);
    assert_eq!(found.selected_size(), found.categories[1].size());
}

#[test]
fn only_ticked_items_are_removed() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("cache");

    write(&root.join("keep/a"), 5000);
    write(&root.join("drop/a"), 5000);
    write(&root.join("drop.bin"), 5000);

    let mut found = scan::scan(vec![rule(
        "c",
        Safety::Safe,
        Action::Delete,
        Mode::Children,
        vec![root.clone()],
    )]);

    for item in &mut found.categories[0].items {
        item.selected = item.path != root.join("keep");
    }

    let expected: u64 = found.selected().map(|(_, item)| item.size).sum();
    let outcome = run(&found, &no_trash);

    assert!(outcome.failures.is_empty(), "{:?}", outcome.failures);
    assert_eq!(outcome.removed, 2);
    assert_eq!(outcome.freed, expected);
    assert_eq!(outcome.by_rule, [("c", 2, expected)]);
    assert!(root.join("keep/a").exists());
    assert!(!root.join("drop").exists());
    assert!(!root.join("drop.bin").exists());
    assert!(root.exists(), "the rule's folder stays");
}

#[test]
fn whole_folders_are_emptied_and_kept() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join(".npm/_cacache");

    write(&root.join("index/x"), 3000);
    write(&root.join("content/y"), 3000);

    let found = scan::scan(vec![rule(
        "p",
        Safety::Safe,
        Action::Delete,
        Mode::Whole,
        vec![root.clone()],
    )]);
    assert_eq!(found.categories[0].items[0].path, root);

    let outcome = run(&found, &no_trash);
    assert!(outcome.failures.is_empty(), "{:?}", outcome.failures);
    assert!(root.exists());
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
}

#[test]
fn trash_rules_hand_items_to_the_trash_and_delete_nothing() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("Downloads");

    write(&root.join("old.dmg"), 5000);

    let found = scan::scan(vec![rule(
        "d",
        Safety::Review,
        Action::Trash,
        Mode::Children,
        vec![root.clone()],
    )]);

    let mut found = found;
    found.categories[0].set_all(true);

    let trashed = RefCell::new(Vec::new());
    let outcome = run(&found, &|path: &Path| {
        trashed.borrow_mut().push(path.to_path_buf());
        Ok(())
    });

    assert_eq!(outcome.removed, 1);
    assert_eq!(*trashed.borrow(), vec![root.join("old.dmg")]);
    assert!(
        root.join("old.dmg").exists(),
        "the fake Trash moved nothing"
    );
}

#[test]
fn paths_outside_the_roots_are_refused() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("cache");
    let outside = home.path().join("precious");

    write(&root.join("a"), 100);
    write(&outside.join("b"), 100);

    let roots = vec![root.clone()];

    assert!(check_inside(&root.join("a"), &roots).is_ok());
    assert!(check_inside(&outside.join("b"), &roots).is_err());
    assert!(
        check_inside(&root, &roots).is_err(),
        "never the root itself"
    );
    assert!(check_inside(&root.join("../precious/b"), &roots).is_err());
    assert!(
        check_inside(Path::new("cache/a"), &roots).is_err(),
        "relative"
    );

    let mut found = scan::scan(vec![rule(
        "c",
        Safety::Safe,
        Action::Delete,
        Mode::Children,
        roots,
    )]);

    found.categories[0].items[0].path = outside.join("b");
    let outcome = run(&found, &no_trash);

    assert_eq!(outcome.removed, 0);
    assert_eq!(outcome.failures.len(), 1);
    assert!(outside.join("b").exists());
}

#[cfg(unix)]
#[test]
fn symbolic_links_are_never_followed() {
    use std::os::unix::fs::symlink;

    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("cache");
    let outside = home.path().join("precious");

    write(&outside.join("big"), 200_000);
    write(&root.join("real/a"), 1000);

    symlink(&outside, root.join("top-link")).unwrap();
    symlink(&outside, root.join("real/inner-link")).unwrap();
    let linked_root = home.path().join("linked-root");
    symlink(&outside, &linked_root).unwrap();

    let mut found = scan::scan(vec![
        rule(
            "c",
            Safety::Safe,
            Action::Delete,
            Mode::Children,
            vec![root.clone()],
        ),
        rule(
            "l",
            Safety::Safe,
            Action::Delete,
            Mode::Children,
            vec![linked_root.clone()],
        ),
    ]);

    assert_eq!(found.categories.len(), 1, "a linked root is not scanned");

    let items = &found.categories[0].items;
    assert_eq!(items.len(), 1, "a link at the top is not listed");
    assert!(
        items[0].size < 100_000,
        "the inner link was not followed: {}",
        items[0].size
    );

    let outcome = run(&found, &no_trash);
    assert!(outcome.failures.is_empty(), "{:?}", outcome.failures);
    assert!(outside.join("big").exists());
    assert!(root.join("top-link").exists());

    found.categories[0].items[0].path = root.join("top-link");
    assert_eq!(run(&found, &no_trash).removed, 0);

    assert!(check_inside(&linked_root.join("big"), std::slice::from_ref(&linked_root)).is_err());
    assert!(outside.join("big").exists());
}

#[cfg(unix)]
#[test]
fn an_unreadable_folder_is_reported_and_skipped() {
    use std::os::unix::fs::PermissionsExt as _;

    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("cache");

    write(&root.join("open/a"), 4000);
    write(&root.join("locked/inside/b"), 4000);
    write(&root.join("locked/readable"), 4000);

    let locked = root.join("locked/inside");
    let closed_root = home.path().join("closed");
    fs::create_dir(&closed_root).unwrap();

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    fs::set_permissions(&closed_root, fs::Permissions::from_mode(0o000)).unwrap();

    let found = scan::scan(vec![
        rule(
            "c",
            Safety::Safe,
            Action::Delete,
            Mode::Children,
            vec![root.clone()],
        ),
        rule(
            "x",
            Safety::Safe,
            Action::Delete,
            Mode::Children,
            vec![closed_root.clone()],
        ),
    ]);

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&closed_root, fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(
        found.categories[0].items.len(),
        2,
        "the readable part is still listed"
    );
    assert_eq!(found.categories[0].skipped, vec![locked]);
    assert!(found.categories[1].items.is_empty());
    assert_eq!(found.categories[1].skipped, vec![closed_root]);
}

#[test]
fn the_downloads_filter_keeps_old_installers_only() {
    let home = tempfile::tempdir().unwrap();
    let downloads = home.path().join("Downloads");
    let old = SystemTime::now() - Duration::from_secs(40 * 86_400);

    for name in ["old.dmg", "old.PKG", "old.pdf", "new.zip"] {
        write(&downloads.join(name), 2000);
    }

    fs::create_dir(downloads.join("folder.zip")).unwrap();

    for name in ["old.dmg", "old.PKG", "old.pdf"] {
        fs::File::options()
            .write(true)
            .open(downloads.join(name))
            .unwrap()
            .set_modified(old)
            .unwrap();
    }

    let rules: Vec<Rule> = catalog::macos(home.path())
        .into_iter()
        .filter(|rule| rule.id == "old-downloads")
        .collect();

    let found = scan::scan(rules);

    let mut names: Vec<_> = found.categories[0]
        .items
        .iter()
        .map(|item| {
            let name = item.path.file_name().unwrap();
            name.to_string_lossy().into_owned()
        })
        .collect();
    names.sort();

    assert_eq!(names, ["old.PKG", "old.dmg"]);
    assert!(found.categories[0].items.iter().all(|item| !item.selected));
}

#[test]
fn the_catalogue_stays_in_the_home_folder_and_never_overlaps() {
    let home = Path::new("/Users/someone");
    let rules = catalog::macos(home);
    let caches = rules.iter().find(|rule| rule.id == "app-caches").unwrap();

    for rule in &rules {
        assert!(!rule.roots.is_empty(), "{}", rule.id);

        for root in &rule.roots {
            assert!(root.starts_with(home), "{}: {}", rule.id, root.display());

            if root == home {
                let Mode::Search(search) = &rule.mode else {
                    panic!("{}: only a search may start from the home folder", rule.id);
                };
                assert!(search.skip.contains(&home.join("Library")), "{}", rule.id);
                assert!(search.recent_lock.is_some(), "{}", rule.id);
            }

            if rule.id != "app-caches"
                && let Ok(rest) = root.strip_prefix(&caches.roots[0])
            {
                let first = rest.components().next().unwrap().as_os_str();
                assert!(
                    caches.exclude.iter().any(|name| first == *name),
                    "{}",
                    root.display()
                );
            }
        }

        let reviewed_removal = match rule.action {
            Action::Trash => "to the Trash",
            Action::Command(_) => "through its tool",
            Action::Delete if rule.safety == Safety::Review => "for good",
            Action::Delete => "regenerates",
        };
        let expected = match rule.id {
            "trash" | "build-folders" | "vm-disks" => "for good",
            "rust-toolchains" | "simulators" => "through its tool",
            "xcode-archives" | "old-downloads" | "large-files" => "to the Trash",
            _ => "regenerates",
        };
        assert_eq!(reviewed_removal, expected, "{}", rule.id);

        if rule.action != Action::Delete || rule.safety == Safety::Review {
            assert_eq!(
                rule.safety,
                Safety::Review,
                "{} must start unticked",
                rule.id
            );
        }
    }
}

#[test]
fn caches_that_do_not_come_back_start_unticked() {
    let home = tempfile::tempdir().unwrap();
    let caches = home.path().join("Library/Caches");

    for name in ["ms-playwright", "pypoetry", "com.example.app"] {
        write(&caches.join(name).join("blob"), 3000);
    }

    let rules: Vec<Rule> = catalog::macos(home.path())
        .into_iter()
        .filter(|rule| rule.id == "app-caches")
        .collect();

    let found = scan::scan(rules);

    let ticks: Vec<(String, bool, bool)> = {
        let mut ticks: Vec<_> = found.categories[0]
            .items
            .iter()
            .map(|item| {
                let name = item.path.file_name().unwrap();
                (
                    name.to_string_lossy().into_owned(),
                    item.selected,
                    item.manual,
                )
            })
            .collect();
        ticks.sort();
        ticks
    };

    assert_eq!(
        ticks,
        [
            ("com.example.app".into(), true, false),
            ("ms-playwright".into(), false, true),
            ("pypoetry".into(), false, true),
        ]
    );

    let manual = catalog::macos(home.path())
        .into_iter()
        .find(|rule| rule.id == "app-caches")
        .unwrap()
        .manual;
    assert_eq!(manual.len(), 6);
}

#[cfg(unix)]
#[test]
fn hard_links_count_once_and_only_when_all_links_are_inside() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("cache");

    write(&root.join("both/a"), 50_000);
    fs::hard_link(root.join("both/a"), root.join("both/a-again")).unwrap();
    write(&root.join("shared/b"), 50_000);

    let outside = home.path().join("project");
    fs::create_dir_all(&outside).unwrap();
    fs::hard_link(root.join("shared/b"), outside.join("b")).unwrap();

    write(&root.join("shared/own"), 8_000);

    let found = scan::scan(vec![rule(
        "c",
        Safety::Safe,
        Action::Delete,
        Mode::Children,
        vec![root.clone()],
    )]);

    let size = |name: &str| {
        found.categories[0]
            .items
            .iter()
            .find(|item| item.path == root.join(name))
            .map(|item| item.size)
    };

    let both = size("both").unwrap();
    assert!(
        (50_000..60_000).contains(&both),
        "two links inside count once: {both}"
    );

    let shared = size("shared").unwrap();
    assert!(
        shared < 20_000,
        "a file also linked outside frees nothing: {shared}"
    );
}

#[test]
fn open_apps_caches_are_unticked_and_locked() {
    let home = tempfile::tempdir().unwrap();
    let caches = home.path().join("Library/Caches");

    write(&caches.join("com.example.open/blob"), 4000);
    write(&caches.join("com.example.closed/blob"), 4000);

    let rules: Vec<Rule> = catalog::macos(home.path())
        .into_iter()
        .filter(|rule| rule.id == "app-caches")
        .collect();

    let mut found = scan::scan(rules);
    found.mark_in_use(&swab_core::Running {
        bundle_ids: ["com.example.open".to_string()].into_iter().collect(),
        ..Default::default()
    });

    let category = &mut found.categories[0];
    let open = |category: &swab_core::Category| {
        category
            .items
            .iter()
            .find(|item| item.path.ends_with("com.example.open"))
            .unwrap()
            .clone()
    };

    assert!(open(category).in_use && !open(category).selected);

    category.set_all(true);
    assert!(
        !open(category).selected,
        "ticking the category leaves an open app alone"
    );
    assert_eq!(
        category.ticked(),
        Some(true),
        "the open app does not count as unticked"
    );

    category
        .items
        .iter_mut()
        .for_each(|item| item.selected = true);

    let outcome = run(&found, &no_trash);
    assert_eq!(outcome.removed, 1);
    assert!(caches.join("com.example.open/blob").exists());
    assert!(!caches.join("com.example.closed").exists());
}

#[test]
fn a_stopped_clean_up_leaves_what_it_did_not_reach() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("cache");

    for i in 0..5 {
        write(&root.join(format!("item{i}/a")), 4000 + i * 4096);
    }

    let found = scan::scan(vec![rule(
        "c",
        Safety::Safe,
        Action::Delete,
        Mode::Children,
        vec![root.clone()],
    )]);

    let stop = AtomicBool::new(false);
    let mut seen = Vec::new();
    let effects = Effects {
        trash: &no_trash,
        command: &no_command,
    };
    let outcome = clean_with(&found, &effects, &stop, &mut |progress| {
        seen.push((progress.done, progress.total));
        if progress.done == 2 {
            stop.store(true, Ordering::Relaxed);
        }
    });

    assert!(outcome.stopped);
    assert_eq!(seen, [(0, 5), (1, 5), (2, 5)]);

    assert_eq!(outcome.removed, 2);
    assert_eq!(fs::read_dir(&root).unwrap().count(), 3);
}

#[test]
fn the_parallel_scan_finds_what_one_thread_finds_and_reports_categories_in_order() {
    let home = tempfile::tempdir().unwrap();

    for (dir, n) in [("a", 7), ("b", 3)] {
        for i in 0..n {
            write(
                &home.path().join(dir).join(format!("{i}/f")),
                1000 * (i + 1),
            );
        }
    }

    let rules = || {
        vec![
            rule(
                "a",
                Safety::Safe,
                Action::Delete,
                Mode::Children,
                vec![home.path().join("a")],
            ),
            rule(
                "b",
                Safety::Safe,
                Action::Delete,
                Mode::Children,
                vec![home.path().join("b")],
            ),
        ]
    };

    let sizes = |scan: &swab_core::Scan| {
        scan.categories
            .iter()
            .map(|category| {
                category
                    .items
                    .iter()
                    .map(|item| (item.path.clone(), item.size))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };

    let one = scan::scan_with(rules(), 1, &|_| {});

    let order = std::sync::Mutex::new(Vec::new());
    let folders_read = std::sync::atomic::AtomicUsize::new(0);
    let three = scan::scan_with(rules(), 3, &|event| match event {
        scan::Event::Category(category) => order.lock().unwrap().push(category.rule.id),
        scan::Event::Looking(_) => {
            folders_read.fetch_add(1, Ordering::Relaxed);
        }
    });

    assert_eq!(sizes(&one), sizes(&three));
    assert_eq!(*order.lock().unwrap(), ["a", "b"]);

    assert!(folders_read.load(Ordering::Relaxed) >= 10);
}

#[cfg(target_os = "macos")]
#[test]
fn a_cloned_file_counts_only_what_it_holds_alone() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join("store");

    write(&store.join("pkg/big"), 200_000);
    write(&store.join("pkg/own"), 40_000);

    fs::create_dir_all(home.path().join("project")).unwrap();
    fs::copy(store.join("pkg/big"), home.path().join("project/big")).unwrap();

    if swab_core::scan::private_bytes(&store.join("pkg/big")) != Some(0) {
        eprintln!("this volume did not clone the copy: nothing to check");
        return;
    }

    let mut cloning = rule(
        "p",
        Safety::Safe,
        Action::Delete,
        Mode::Whole,
        vec![store.clone()],
    );
    cloning.clones = true;

    let found = scan::scan(vec![cloning]);

    let size = found.categories[0].items[0].size;
    assert!(
        (40_000..60_000).contains(&size),
        "only `own` comes back: {size}"
    );
}

#[test]
fn only_developer_downloads_count_clones_by_their_own_bytes() {
    let rules = catalog::macos(Path::new("/Users/someone"));

    let counting_clones: Vec<&str> = rules
        .iter()
        .filter(|rule| rule.clones)
        .map(|rule| rule.id)
        .collect();

    assert_eq!(counting_clones, ["package-caches"]);
}

#[cfg(target_os = "macos")]
#[test]
fn a_cloned_pnpm_store_frees_nothing_in_the_real_catalogue() {
    let home = tempfile::tempdir().unwrap();
    let store = home.path().join("Library/pnpm/store/v3/files/00");
    write(&store.join("package"), 300_000);

    let project = home.path().join("project/node_modules");
    fs::create_dir_all(&project).unwrap();
    fs::copy(store.join("package"), project.join("package")).unwrap();

    let cloned = swab_core::scan::private_bytes(&store.join("package")) == Some(0);
    if !cloned {
        eprintln!("this volume did not clone the copy: nothing to check");
        return;
    }

    let rules: Vec<Rule> = catalog::macos(home.path())
        .into_iter()
        .filter(|rule| rule.id == "package-caches")
        .collect();
    let found = scan::scan(rules);

    let store_size = found
        .categories
        .iter()
        .flat_map(|category| &category.items)
        .find(|item| item.label.as_deref() == Some("pnpm"))
        .map_or(0, |item| item.size);
    assert!(
        store_size < 50_000,
        "a cloned store frees nothing: {store_size}"
    );
}

const LONG_AGO: Duration = Duration::from_secs(40 * 86_400);

fn age(path: &Path, when: SystemTime) {
    if fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir() && !meta.is_symlink()) {
        for entry in fs::read_dir(path).unwrap().flatten() {
            age(&entry.path(), when);
        }
    }
    if !fs::symlink_metadata(path).unwrap().is_symlink() {
        fs::File::open(path).unwrap().set_modified(when).unwrap();
    }
}

fn only(home: &Path, id: &str) -> Vec<Rule> {
    catalog::macos(home)
        .into_iter()
        .filter(|rule| rule.id == id)
        .collect()
}

fn found_paths(category: &swab_core::Category, home: &Path) -> Vec<String> {
    let mut paths: Vec<String> = category
        .items
        .iter()
        .map(|item| item.path.strip_prefix(home).unwrap().display().to_string())
        .collect();
    paths.sort();
    paths
}

fn build_projects(home: &Path) {
    write(&home.join("projects/a/Cargo.toml"), 10);
    write(&home.join("projects/a/target/debug/app"), 4000);
    write(&home.join("projects/b/package.json"), 10);
    write(
        &home.join("projects/b/node_modules/dep/node_modules/inner/index.js"),
        4000,
    );
    write(&home.join("projects/c/target/notes.txt"), 4000);
    write(&home.join("projects/d/build/report.pdf"), 4000);
    write(&home.join("Library/p/Cargo.toml"), 10);
    write(&home.join("Library/p/target/debug/app"), 4000);
    write(&home.join("projects/f/Cargo.toml"), 10);
    std::os::unix::fs::symlink(
        home.join("projects/a/target"),
        home.join("projects/f/target"),
    )
    .unwrap();
    age(home, SystemTime::now() - LONG_AGO);
}

#[test]
fn build_folders_are_found_only_beside_their_project_file() {
    let home = tempfile::tempdir().unwrap();
    build_projects(home.path());

    let found = scan::scan(only(home.path(), "build-folders"));
    let category = &found.categories[0];

    assert_eq!(
        found_paths(category, home.path()),
        ["projects/a/target", "projects/b/node_modules"]
    );
    let mut labels: Vec<_> = category
        .items
        .iter()
        .map(|item| item.label.clone().unwrap())
        .collect();
    labels.sort();
    assert_eq!(labels, ["a · Rust build", "b · Node packages"]);
    assert!(
        category
            .items
            .iter()
            .all(|item| !item.selected && !item.in_use)
    );
}

#[test]
fn a_searched_item_is_checked_again_before_it_goes() {
    let home = tempfile::tempdir().unwrap();
    build_projects(home.path());

    let mut found = scan::scan(only(home.path(), "build-folders"));
    found.categories[0].set_all(true);
    fs::remove_file(home.path().join("projects/a/Cargo.toml")).unwrap();

    let outcome = run(&found, &no_trash);

    assert_eq!(outcome.removed, 1);
    assert_eq!(outcome.failures.len(), 1);
    assert!(home.path().join("projects/a/target/debug/app").exists());
    assert!(!home.path().join("projects/b/node_modules").exists());
    assert!(home.path().join("projects/b/package.json").exists());
}

#[test]
fn a_build_folder_changed_in_the_last_quarter_hour_is_locked() {
    let home = tempfile::tempdir().unwrap();
    build_projects(home.path());
    write(&home.path().join("projects/a/target/debug/fresh"), 10);

    let mut found = scan::scan(only(home.path(), "build-folders"));
    let category = &mut found.categories[0];
    category.set_all(true);

    let building = category
        .items
        .iter()
        .find(|item| item.path.ends_with("a/target"))
        .unwrap();
    assert!(building.being_built && building.in_use && !building.selected);

    let during_the_scan = SystemTime::now() + Duration::from_secs(5);
    fs::File::open(
        home.path()
            .join("projects/b/node_modules/dep/node_modules/inner/index.js"),
    )
    .unwrap()
    .set_modified(during_the_scan)
    .unwrap();
    let found_again = scan::scan(only(home.path(), "build-folders"));
    let written_while_scanning = found_again.categories[0]
        .items
        .iter()
        .find(|item| item.path.ends_with("b/node_modules"))
        .unwrap();
    assert!(
        written_while_scanning.being_built,
        "a change after the scan began is a build too"
    );

    let outcome = run(&found, &no_trash);
    assert_eq!(outcome.removed, 1);
    assert!(home.path().join("projects/a/target/debug/fresh").exists());
}

#[test]
fn caches_inside_apps_are_ticked_unless_their_app_is_open() {
    let home = tempfile::tempdir().unwrap();
    let support = home.path().join("Library/Application Support");
    write(&support.join("Code/Cache/blob"), 4000);
    write(&support.join("Code/User/settings.json"), 4000);
    write(
        &support.join("Slack/Service Worker/CacheStorage/blob"),
        4000,
    );
    write(&support.join("Notes/notes.db"), 4000);
    write(&support.join("obsidian/Cache/blob"), 4000);

    let mut found = scan::scan(only(home.path(), "app-data-caches"));
    assert_eq!(
        found_paths(&found.categories[0], home.path()),
        [
            "Library/Application Support/Code/Cache",
            "Library/Application Support/Slack/Service Worker/CacheStorage",
            "Library/Application Support/obsidian/Cache"
        ]
    );
    assert!(found.categories[0].items.iter().all(|item| item.selected));

    found.mark_in_use(&swab_core::Running {
        names: ["Code".to_string(), "Obsidian".to_string()]
            .into_iter()
            .collect(),
        ..Default::default()
    });
    let code = found.categories[0]
        .items
        .iter()
        .find(|item| item.path.ends_with("Code/Cache"))
        .unwrap();
    let slack = found.categories[0]
        .items
        .iter()
        .find(|item| item.path.ends_with("CacheStorage"))
        .unwrap();
    assert!(code.in_use && !code.selected);
    let obsidian = found.categories[0]
        .items
        .iter()
        .find(|item| item.path.ends_with("obsidian/Cache"))
        .unwrap();
    assert!(obsidian.in_use, "an app's folder name may differ in case");
    assert!(!slack.in_use && slack.selected);
    assert_eq!(slack.label.as_deref(), Some("Slack · web cache"));
}

#[test]
fn tool_caches_are_ticked_but_model_stores_wait_for_the_user() {
    let home = tempfile::tempdir().unwrap();
    write(&home.path().join(".cache/uv/wheel"), 4000);
    write(&home.path().join(".cache/huggingface/model"), 4000);
    write(&home.path().join(".cache/puppeteer/chrome"), 4000);

    let found = scan::scan(only(home.path(), "tool-caches"));
    let item = |name: &str| {
        found.categories[0]
            .items
            .iter()
            .find(|item| item.path.ends_with(name))
            .unwrap()
    };

    assert!(item("uv").selected && !item("uv").slow);
    assert!(!item("huggingface").selected && item("huggingface").slow);
    assert!(!item("puppeteer").selected && item("puppeteer").manual);
}

#[test]
fn the_default_rust_toolchain_is_kept_and_the_others_go_through_rustup() {
    let home = tempfile::tempdir().unwrap();
    let rustup = home.path().join(".rustup");
    fs::create_dir_all(&rustup).unwrap();
    fs::write(
        rustup.join("settings.toml"),
        "version = \"12\"\ndefault_toolchain = \"stable\"\n",
    )
    .unwrap();
    write(
        &rustup.join("toolchains/stable-aarch64-apple-darwin/bin/cargo"),
        4000,
    );
    write(
        &rustup.join("toolchains/nightly-2025-01-01-aarch64-apple-darwin/bin/cargo"),
        4000,
    );

    let mut found = scan::scan(only(home.path(), "rust-toolchains"));
    assert_eq!(
        found_paths(&found.categories[0], home.path()),
        [".rustup/toolchains/nightly-2025-01-01-aarch64-apple-darwin"]
    );
    assert!(!found.categories[0].items[0].selected);

    found.categories[0].set_all(true);
    let calls = RefCell::new(Vec::new());
    let record = |program: &str, arguments: &[&str]| {
        calls
            .borrow_mut()
            .push(format!("{program} {}", arguments.join(" ")));
        Ok(())
    };
    let effects = Effects {
        trash: &no_trash,
        command: &record,
    };
    let outcome = clean_with(&found, &effects, &AtomicBool::new(false), &mut |_| {});

    assert_eq!(outcome.removed, 1);
    let calls = calls.borrow();
    assert_eq!(calls.len(), 1);
    assert!(
        calls[0]
            .ends_with("/bin/rustup toolchain uninstall nightly-2025-01-01-aarch64-apple-darwin"),
        "{}",
        calls[0]
    );
    assert!(
        calls[0].starts_with('/'),
        "a menu bar app has no shell PATH"
    );

    let missing = |_: &str, _: &[&str]| Err(io::Error::from(io::ErrorKind::NotFound));
    let effects = Effects {
        trash: &no_trash,
        command: &missing,
    };
    let outcome = clean_with(&found, &effects, &AtomicBool::new(false), &mut |_| {});
    assert_eq!(outcome.removed, 0);
    assert_eq!(
        outcome.failures.len(),
        1,
        "a tool that cannot run is a failure, not 'gone'"
    );
}

const DEVICE: &str = "0A1B2C3D-4E5F-6A7B-8C9D-0E1F2A3B4C5D";

#[test]
fn simulators_are_named_from_their_plist_and_deleted_through_simctl() {
    let home = tempfile::tempdir().unwrap();
    let devices = home.path().join("Library/Developer/CoreSimulator/Devices");
    write(&devices.join(DEVICE).join("data/blob"), 4000);
    fs::write(
        devices.join(DEVICE).join("device.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>name</key><string>iPhone 16</string>
<key>runtime</key><string>com.apple.CoreSimulator.SimRuntime.iOS-18-2</string>
</dict></plist>"#,
    )
    .unwrap();
    write(&devices.join("device_set.plist"), 10);
    write(&devices.join("not-a-device/blob"), 4000);

    let mut found = scan::scan(only(home.path(), "simulators"));
    let items = &found.categories[0].items;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].label.as_deref(), Some("iPhone 16 · iOS 18.2"));
    assert!(!items[0].selected);

    found.categories[0].set_all(true);
    let calls = RefCell::new(Vec::new());
    let record = |program: &str, arguments: &[&str]| {
        calls
            .borrow_mut()
            .push(format!("{program} {}", arguments.join(" ")));
        Ok(())
    };
    let effects = Effects {
        trash: &no_trash,
        command: &record,
    };
    clean_with(&found, &effects, &AtomicBool::new(false), &mut |_| {});
    assert_eq!(
        *calls.borrow(),
        [format!("/usr/bin/xcrun simctl delete {DEVICE}")]
    );

    found.mark_in_use(&swab_core::Running {
        bundle_ids: ["com.apple.iphonesimulator".to_string()]
            .into_iter()
            .collect(),
        ..Default::default()
    });
    assert!(found.categories[0].items[0].in_use);

    assert!(swab_core::clean::is_device_id(DEVICE));
    for name in [
        "not-a-device",
        "0A1B2C3D-4E5F-6A7B-8C9D",
        "../0A1B2C3D-4E5F-6A7B-8C9D-0E1F2A3B4C5D",
    ] {
        assert!(!swab_core::clean::is_device_id(name), "{name}");
    }
}

#[test]
fn a_virtual_machine_disk_waits_unticked_and_only_its_file_goes() {
    let home = tempfile::tempdir().unwrap();
    let data = home
        .path()
        .join("Library/Containers/com.docker.docker/Data/vms/0/data");
    write(&data.join("Docker.raw"), 8000);
    write(&data.join("other.json"), 10);

    let mut found = scan::scan(only(home.path(), "vm-disks"));
    let items = &found.categories[0].items;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].label.as_deref(), Some("Docker Desktop"));
    assert!(!items[0].selected);

    found.categories[0].set_all(true);
    let mut running = found.clone();
    running.mark_in_use(&swab_core::Running {
        bundle_ids: ["com.docker.docker".to_string()].into_iter().collect(),
        ..Default::default()
    });
    assert_eq!(run(&running, &no_trash).removed, 0);
    assert!(data.join("Docker.raw").exists());

    assert_eq!(run(&found, &no_trash).removed, 1);
    assert!(!data.join("Docker.raw").exists());
    assert!(data.join("other.json").exists());
}

fn large_files_rule(home: &Path) -> Vec<Rule> {
    let mut rules = only(home, "large-files");
    if let Mode::Search(search) = &mut rules[0].mode {
        search.large_files.as_mut().unwrap().at_least = 1000;
    }
    rules
}

#[test]
fn large_forgotten_files_skip_packages_builds_installers_and_icloud() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    write(&home.join("Downloads/old.mov"), 2000);
    write(&home.join("Downloads/small.mov"), 100);
    write(&home.join("Downloads/old.dmg"), 2000);
    write(&home.join("Downloads/Film.fcpbundle/media.mov"), 2000);
    write(&home.join("Downloads/proj/Cargo.toml"), 10);
    write(&home.join("Downloads/proj/target/big.bin"), 2000);
    write(&home.join("Documents/deep/old.iso"), 2000);
    age(home, SystemTime::now() - Duration::from_secs(100 * 86_400));
    write(&home.join("Downloads/new.mov"), 2000);

    let found = scan::scan(large_files_rule(home));
    assert_eq!(
        found_paths(&found.categories[0], home),
        ["Documents/deep/old.iso", "Downloads/old.mov"]
    );
    assert!(found.categories[0].items.iter().all(|item| !item.selected));

    fs::create_dir_all(home.join("Library/Mobile Documents/com~apple~CloudDocs/Documents"))
        .unwrap();
    let found = scan::scan(large_files_rule(home));
    assert_eq!(
        found_paths(&found.categories[0], home),
        ["Downloads/old.mov"]
    );
}
