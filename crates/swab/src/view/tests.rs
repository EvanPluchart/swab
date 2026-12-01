use std::path::PathBuf;

use gpui_kit::{TestAppContext, VisualTestContext};
use swab_core::catalog::{Action, Mode, Rule, Safety, Tool};
use swab_core::{Category, Item, Scan};

use super::*;

fn category(safety: Safety, action: Action, sizes: &[u64]) -> Category {
    Category {
        rule: Rule {
            id: "t",
            name: "Test",
            description: "",
            details: "",
            safety,
            action,
            mode: Mode::Children,
            roots: vec![PathBuf::from("/nowhere")],
            labels: &[],
            per_app: false,
            clones: false,
            exclude: &[],
            manual: &[],
            filter: None,
            ..Rule::default()
        },
        items: sizes
            .iter()
            .enumerate()
            .map(|(i, &size)| Item {
                path: PathBuf::from(format!("/nowhere/{i}")),
                label: None,
                size,
                modified: None,
                selected: safety == Safety::Safe,
                manual: false,
                slow: false,
                in_use: false,
                being_built: false,
            })
            .collect(),
        skipped: vec![],
    }
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx);
    });
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..40 {
        cx.executor().advance_clock(POLL);
        cx.run_until_parked();
    }
}

fn open_with_root(
    cx: &mut TestAppContext,
    home: PathBuf,
    startup: Startup,
) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<Swab>) {
    cx.update(|cx| {
        let options = gpui_kit::WindowOptions {
            window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds {
                origin: gpui_kit::Point::default(),
                size: gpui_kit::size(px(460.), px(760.)),
            })),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| Swab::new(Some(home), startup, window, cx))
        })
        .unwrap()
    })
}

fn home_with_two_files() -> (tempfile::TempDir, Vec<PathBuf>) {
    let home = tempfile::tempdir().unwrap();
    let files = vec![
        home.path().join("Library/Caches/com.example.tool/blob"),
        home.path().join("Library/Logs/app.log"),
    ];
    for file in &files {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, vec![1u8; 50_000]).unwrap();
    }
    (home, files)
}

fn nothing_open() -> Option<Running> {
    Some(Running::default())
}

#[gpui_kit::test]
fn ticks_change_the_selected_total(cx: &mut TestAppContext) {
    init(cx);

    let scan = Scan {
        categories: vec![
            category(Safety::Safe, Action::Delete, &[2_000_000, 1_000_000]),
            category(Safety::Review, Action::Trash, &[5_000_000]),
        ],
    };
    let window = cx.add_window(|window, cx| Swab::with_scan(scan, window, cx));
    let view = window.root(cx).unwrap();
    let cx = &mut VisualTestContext::from_window(*window, cx);
    cx.run_until_parked();

    let total = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| {
            selected_text(view.scan.selected_count(), view.scan.selected_size())
        })
    };
    assert_eq!(total(cx), "2 items selected · 3.0 MB");

    view.update(cx, |view, cx| view.toggle_category(1, true, cx));
    assert_eq!(total(cx), "3 items selected · 8.0 MB");

    view.update(cx, |view, cx| view.toggle_item(0, 0, false, cx));
    assert_eq!(total(cx), "2 items selected · 6.0 MB");

    view.update(cx, |view, cx| view.toggle_category(0, false, cx));
    view.update(cx, |view, cx| view.toggle_category(1, false, cx));
    assert_eq!(total(cx), "Nothing selected");

    view.update(cx, |view, cx| {
        view.toggle_expanded(0, cx);
        view.toggle_expanded(1, cx);
        view.toggle_info(0, cx);
    });
    cx.run_until_parked();

    assert!(cx.debug_bounds("info-text-0").is_some());
}

#[gpui_kit::test]
fn a_click_on_a_category_tick_does_not_expand_it(cx: &mut TestAppContext) {
    init(cx);

    let scan = Scan {
        categories: vec![category(Safety::Review, Action::Trash, &[1_000, 2_000])],
    };
    let window = cx.add_window(|window, cx| Swab::with_scan(scan, window, cx));
    let view = window.root(cx).unwrap();
    let cx = &mut VisualTestContext::from_window(*window, cx);
    cx.run_until_parked();

    let tick = cx
        .debug_bounds("category-tick-0")
        .expect("the tick is drawn");
    cx.simulate_click(tick.center(), gpui_kit::Modifiers::none());
    cx.run_until_parked();

    view.read_with(cx, |view, _| {
        assert_eq!(
            view.scan.categories[0].ticked(),
            Some(true),
            "the click ticked it"
        );
        assert!(view.expanded.is_empty(), "the click did not expand the row");
    });

    cx.simulate_click(
        tick.center() + gpui_kit::point(px(200.), px(0.)),
        gpui_kit::Modifiers::none(),
    );
    cx.run_until_parked();

    view.read_with(cx, |view, _| assert!(view.expanded.contains(&0)));
}

fn drawn_mark(cx: &mut VisualTestContext) -> &'static str {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    assert!(
        cx.debug_bounds("category-tick-0").is_some(),
        "the box is drawn"
    );

    match (
        cx.debug_bounds("category-tick-0-ticked").is_some(),
        cx.debug_bounds("category-tick-0-mixed").is_some(),
    ) {
        (true, false) => "ticked",
        (false, true) => "mixed",
        (false, false) => "empty",
        _ => panic!("two marks at once"),
    }
}

#[gpui_kit::test]
fn the_category_tick_shows_three_states_and_clicks_through_them(cx: &mut TestAppContext) {
    init(cx);

    let scan = Scan {
        categories: vec![category(
            Safety::Safe,
            Action::Delete,
            &[1_000, 2_000, 3_000],
        )],
    };
    let window = cx.add_window(|window, cx| Swab::with_scan(scan, window, cx));
    let view = window.root(cx).unwrap();
    let cx = &mut VisualTestContext::from_window(*window, cx);

    let ticked =
        |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.scan.categories[0].ticked());
    assert_eq!(drawn_mark(cx), "ticked");

    view.update(cx, |view, cx| view.toggle_item(0, 1, false, cx));
    assert_eq!(ticked(cx), None);
    assert_eq!(drawn_mark(cx), "mixed");

    let center = cx.debug_bounds("category-tick-0").unwrap().center();

    cx.simulate_click(center, gpui_kit::Modifiers::none());
    assert_eq!(ticked(cx), Some(false));
    assert_eq!(drawn_mark(cx), "empty");

    cx.simulate_click(center, gpui_kit::Modifiers::none());
    assert_eq!(ticked(cx), Some(true));
    assert_eq!(drawn_mark(cx), "ticked");
    view.read_with(cx, |view, _| assert!(view.expanded.is_empty()));
}

#[gpui_kit::test]
fn the_keyboard_moves_ticks_and_opens_rows(cx: &mut TestAppContext) {
    init(cx);

    let scan = Scan {
        categories: vec![
            category(Safety::Safe, Action::Delete, &[1_000, 2_000]),
            category(Safety::Review, Action::Trash, &[3_000]),
        ],
    };
    let window = cx.add_window(|window, cx| Swab::with_scan(scan, window, cx));
    let view = window.root(cx).unwrap();
    let cx = &mut VisualTestContext::from_window(*window, cx);
    cx.run_until_parked();

    cx.simulate_keystrokes("down space");
    view.read_with(cx, |view, _| {
        assert_eq!(view.cursor, 1);
        assert_eq!(
            view.scan.categories[1].ticked(),
            Some(true),
            "Space ticked the second"
        );
    });

    cx.simulate_keystrokes("up right");
    view.read_with(cx, |view, _| {
        assert!(view.expanded.contains(&0), "→ opened the first")
    });

    cx.simulate_keystrokes("down space");
    view.read_with(cx, |view, _| {
        assert!(
            !view.scan.categories[0].items[0].selected,
            "Space unticked the item"
        );
    });

    cx.simulate_keystrokes("left");
    view.read_with(cx, |view, _| {
        assert!(!view.expanded.contains(&0), "← closed it");
        assert_eq!(view.cursor, 0, "and went back to the category");
    });
}

#[gpui_kit::test]
fn cmd_r_scans_again(cx: &mut TestAppContext) {
    init(cx);

    let (home, _) = home_with_two_files();
    let startup = Startup {
        running: nothing_open(),
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    std::fs::write(home.path().join("Library/Logs/new.log"), vec![1u8; 20_000]).unwrap();

    cx.simulate_keystrokes("cmd-r");
    view.read_with(cx, |view, _| assert!(matches!(view.phase, Phase::Scanning)));
    settle(cx);

    view.read_with(cx, |view, _| {
        let logs = view
            .scan
            .categories
            .iter()
            .find(|category| category.rule.id == "logs")
            .unwrap();
        assert_eq!(logs.items.len(), 2, "the new log was found");
    });
}

#[gpui_kit::test]
fn the_scan_starts_by_itself_and_cleaning_reports_what_was_freed(cx: &mut TestAppContext) {
    init(cx);

    let (home, files) = home_with_two_files();
    let startup = Startup {
        running: nothing_open(),
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    let ids = view.read_with(cx, |view, _| {
        assert!(
            matches!(view.phase, Phase::Ready),
            "the scan ran without a click"
        );
        view.scan
            .categories
            .iter()
            .map(|category| category.rule.id)
            .collect::<Vec<_>>()
    });
    assert_eq!(ids, ["app-caches", "logs"]);

    view.update(cx, |view, cx| view.clean(cx));
    settle(cx);

    assert!(
        files.iter().all(|file| !file.exists()),
        "both files are gone"
    );
    assert!(
        home.path().join("Library/Caches").exists(),
        "the rules' folders stay"
    );

    view.read_with(cx, |view, _| {
        let Phase::Done(report) = &view.phase else {
            panic!("the result screen is shown");
        };
        assert!(report.deleted_bytes >= 100_000, "{}", report.deleted_bytes);
        assert!(report.failures.is_empty() && !report.stopped && report.trashed == 0);

        let cleaned: Vec<_> = report
            .cleaned
            .iter()
            .map(|&(id, name, items, _)| (id, name, items))
            .collect();
        assert_eq!(
            cleaned,
            [
                ("app-caches", "App temporary files", 1),
                ("logs", "Activity and crash reports", 1)
            ]
        );
        assert!(report.free_before.is_some() && report.free_after.is_some());
    });

    assert!(
        cx.debug_bounds("result-categories").is_some(),
        "the result screen says what went, per category"
    );
}

#[gpui_kit::test]
fn an_open_apps_cache_is_locked_and_says_why(cx: &mut TestAppContext) {
    init(cx);

    let (home, files) = home_with_two_files();
    let startup = Startup {
        running: Some(Running {
            bundle_ids: ["com.example.tool".to_string()].into_iter().collect(),
            ..Running::default()
        }),
        expand: Some("app-caches".into()),
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    view.read_with(cx, |view, _| {
        let item = &view.scan.categories[0].items[0];
        assert!(item.in_use && !item.selected);
    });
    assert!(
        cx.debug_bounds("status-0").is_some(),
        "its row says it is open"
    );

    view.update(cx, |view, cx| {
        view.toggle_category(0, true, cx);
        view.toggle_item(0, 0, true, cx);
        view.clean(cx);
    });
    view.read_with(cx, |view, _| {
        let Phase::Cleaning(cleaning) = &view.phase else {
            panic!("cleaning");
        };
        assert_eq!(
            cleaning.names.get(&files[1]).map(String::as_str),
            Some("App.log")
        );
    });
    settle(cx);

    view.read_with(cx, |view, _| {
        let Phase::Done(report) = &view.phase else {
            panic!("done");
        };
        assert_eq!(report.open_apps, ["Tool"]);
        assert!(
            report.open_bytes >= 50_000,
            "quitting it would free its cache"
        );
    });
    assert!(files[0].exists(), "the open app's cache stays");
    assert!(!files[1].exists(), "the log went");
}

#[gpui_kit::test]
fn return_cancels_the_confirmation_and_only_a_click_or_cmd_backspace_cleans(
    cx: &mut TestAppContext,
) {
    init(cx);

    let (home, files) = home_with_two_files();
    let startup = Startup {
        running: nothing_open(),
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    let open = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| view.update(cx, |view, cx| view.confirm_clean(window, cx)));
        cx.run_until_parked();
        assert!(cx.update(|window, cx| window.has_active_dialog(cx)));
    };

    open(cx);

    cx.simulate_keystrokes("enter");
    settle(cx);

    assert!(
        !cx.update(|window, cx| window.has_active_dialog(cx)),
        "Return closed it"
    );
    assert!(
        files.iter().all(|file| file.exists()),
        "Return cleaned nothing"
    );

    open(cx);

    cx.simulate_keystrokes("escape");
    settle(cx);

    assert!(
        files.iter().all(|file| file.exists()),
        "Escape cleaned nothing"
    );

    open(cx);

    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    let button = cx
        .debug_bounds("confirm-clean")
        .expect("the Clean Up button is drawn");
    cx.simulate_click(button.center(), gpui_kit::Modifiers::none());
    settle(cx);

    assert!(
        files.iter().all(|file| !file.exists()),
        "the button cleaned"
    );
}

#[gpui_kit::test]
fn cmd_backspace_opens_the_confirmation_then_confirms_it(cx: &mut TestAppContext) {
    init(cx);

    let (home, files) = home_with_two_files();
    let startup = Startup {
        running: nothing_open(),
        ..Startup::default()
    };
    let (window, _view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    cx.simulate_keystrokes("cmd-backspace");
    cx.run_until_parked();

    assert!(
        cx.update(|window, cx| window.has_active_dialog(cx)),
        "⌘⌫ asked first"
    );
    assert!(files.iter().all(|file| file.exists()));

    cx.simulate_keystrokes("cmd-backspace");
    settle(cx);

    assert!(files.iter().all(|file| !file.exists()), "⌘⌫ again cleaned");
}

#[gpui_kit::test]
fn a_preview_opens_the_confirmation_and_cannot_clean(cx: &mut TestAppContext) {
    init(cx);

    let (home, files) = home_with_two_files();
    let startup = Startup {
        preview_confirmation: true,
        running: nothing_open(),
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    assert!(
        cx.update(|window, cx| window.has_active_dialog(cx)),
        "it opened by itself"
    );

    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    let button = cx
        .debug_bounds("confirm-clean")
        .expect("the Clean Up button is drawn");
    cx.simulate_click(button.center(), gpui_kit::Modifiers::none());
    settle(cx);

    assert!(
        files.iter().all(|file| file.exists()),
        "a preview never cleans"
    );
    view.read_with(cx, |view, _| {
        assert_eq!(view.note.as_deref(), Some("Preview: nothing was cleaned."));
    });
}

#[gpui_kit::test]
fn the_access_banner_shows_once_for_every_hidden_folder(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;

    init(cx);

    let (home, _) = home_with_two_files();
    let trash = home.path().join(".Trash");
    let logs = home.path().join("Library/Logs/private");
    for folder in [&trash, &logs] {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o000)).unwrap();
    }
    let startup = Startup {
        running: nothing_open(),
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    for folder in [&trash, &logs] {
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    view.read_with(cx, |view, _| assert_eq!(view.scan.skipped().count(), 2));
    assert!(cx.debug_bounds("access-banner").is_some(), "one banner");
    assert!(
        cx.debug_bounds("access-steps").is_none(),
        "folded to one line"
    );

    view.update(cx, |view, cx| {
        view.banner_open = true;
        cx.notify();
    });
    cx.run_until_parked();

    assert!(
        cx.debug_bounds("access-steps").is_some(),
        "it opens on the steps"
    );
    let dismiss = cx
        .debug_bounds("access-dismiss")
        .expect("it can be put aside");
    cx.simulate_click(dismiss.center(), gpui_kit::Modifiers::none());
    cx.simulate_keystrokes("cmd-r");
    settle(cx);

    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    assert!(cx.debug_bounds("access-banner").is_none());
}

#[cfg(feature = "capture")]
#[test]
fn a_demo_clean_up_only_runs_on_a_temporary_home() {
    let temp = tempfile::tempdir().unwrap();
    assert!(demo_home_allowed(temp.path()));
    assert!(!demo_home_allowed(Path::new("/Users/someone")));
    if let Some(home) = std::env::var_os("HOME") {
        assert!(!demo_home_allowed(Path::new(&home)));
    }
}

#[test]
fn new_categories_say_why_a_line_waits_and_warn_before_a_disk_goes() {
    let mut build = category(Safety::Review, Action::Delete, &[10, 20]);
    build.items[0].being_built = true;
    build.items[0].in_use = true;
    build.items[1].slow = true;
    assert_eq!(
        item_status(&build.rule, &build.items[0], "kerno · Rust build").as_deref(),
        Some("Built in the last 15 minutes: wait for the build to finish")
    );
    assert_eq!(
        item_status(&build.rule, &build.items[1], "huggingface").as_deref(),
        Some("Large to download again")
    );

    let mut disks = category(Safety::Review, Action::Delete, &[30]);
    disks.rule.id = "vm-disks";
    disks.items[0].in_use = true;
    assert_eq!(
        item_status(&disks.rule, &disks.items[0], "Docker Desktop").as_deref(),
        Some("Its app is open: quit it to clean this")
    );

    disks.items[0].in_use = false;
    disks.items[0].selected = true;
    let mut simulators = category(Safety::Review, Action::Command(Tool::Simulator), &[40]);
    simulators.items[0].selected = true;
    let scan = Scan {
        categories: vec![disks, simulators],
    };
    assert_eq!(
        confirmation_text(&scan),
        "2 items will be deleted permanently and cannot be recovered. \
         Everything inside the virtual machine disks is lost: images, containers, volumes."
    );

    for id in [
        "build-folders",
        "app-data-caches",
        "tool-caches",
        "rust-toolchains",
        "simulators",
        "vm-disks",
        "large-files",
    ] {
        assert_ne!(brand::category_icon(id).0, "swab/file.svg", "{id}");
    }
}

#[test]
fn the_confirmation_says_what_is_permanent() {
    assert_eq!(
        cleanup_summary(3, 1),
        "3 items will be deleted permanently and cannot be recovered. 1 item will be moved to the Trash."
    );
    assert_eq!(cleanup_summary(0, 2), "2 items will be moved to the Trash.");
    assert_eq!(
        shown_path(
            Path::new("/Users/a/Library/Logs"),
            Some(Path::new("/Users/a"))
        ),
        "~/Library/Logs"
    );
}

#[gpui_kit::test]
fn an_expanded_category_of_thousands_of_items_draws_only_what_shows(cx: &mut TestAppContext) {
    init(cx);

    let sizes: Vec<u64> = (0..5_000).map(|i| 1_000 + i).collect();
    let scan = Scan {
        categories: vec![category(Safety::Safe, Action::Delete, &sizes)],
    };
    let window = cx.add_window(|window, cx| Swab::with_scan(scan, window, cx));
    let view = window.root(cx).unwrap();
    let cx = &mut VisualTestContext::from_window(*window, cx);

    view.update(cx, |view, cx| view.toggle_expanded(0, cx));
    let start = std::time::Instant::now();
    for _ in 0..10 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    let per_frame = start.elapsed() / 10;
    assert!(
        per_frame < std::time::Duration::from_millis(60),
        "{per_frame:?} per frame"
    );

    view.update(cx, |view, cx| {
        for _ in 0..5_000 {
            view.move_cursor(1, cx);
        }
    });
    cx.run_until_parked();

    view.read_with(cx, |view, _| assert_eq!(view.cursor, 5_000));
}

#[gpui_kit::test]
fn the_gauges_sample_while_shown_and_stop_once_closed(cx: &mut TestAppContext) {
    init(cx);

    let (home, _) = home_with_two_files();
    let startup = Startup {
        running: nothing_open(),
        gauges: true,
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    view.read_with(cx, |view, _| {
        let reading = view.reading.as_ref().expect("sampled while shown");
        assert!(reading.memory_percent > 0.);
        assert!(view.sampling.is_some());
    });

    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    assert!(cx.debug_bounds("gauges").is_some());
    assert!(cx.debug_bounds("busy-apps").is_some());
    view.read_with(cx, |view, _| {
        assert_eq!(view.rows.last(), Some(&Row::Busy));
        assert!(matches!(view.rows.first(), Some(Row::Category(_))));
    });

    view.update(cx, |view, _| view.detach());
    view.read_with(cx, |view, _| assert!(view.sampling.is_none()));
}

#[gpui_kit::test]
fn the_banner_scrolls_first_and_the_scan_names_where_it_looks(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;

    init(cx);

    let (home, _) = home_with_two_files();
    let trash = home.path().join(".Trash");
    std::fs::create_dir_all(&trash).unwrap();
    std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o000)).unwrap();
    let startup = Startup {
        running: nothing_open(),
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    std::fs::set_permissions(&trash, std::fs::Permissions::from_mode(0o755)).unwrap();
    view.read_with(cx, |view, _| {
        assert_eq!(
            view.rows.first(),
            Some(&Row::Banner),
            "the banner scrolls with the list"
        );
        let deep = home.path().join("Library/Caches/com.example.tool/a/b/c");
        assert_eq!(view.place_of(&deep), Some("App temporary files"));
        assert_eq!(view.place_of(Path::new("/elsewhere")), None);
    });
}

#[gpui_kit::test]
fn a_long_result_scrolls_and_keeps_done_in_reach(cx: &mut TestAppContext) {
    init(cx);

    let home = tempfile::tempdir().unwrap();
    let startup = Startup {
        running: nothing_open(),
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    view.update(cx, |view, cx| {
        view.phase = Phase::Done(Report {
            deleted_bytes: 90_000_000_000,
            trashed: 3,
            trashed_bytes: 2_000_000_000,
            failures: (0..4)
                .map(|n| (format!("item {n}"), "it is in use or locked.".to_string()))
                .collect(),
            cleaned: (0..14)
                .map(|_| ("build-folders", "Project build folders", 27, 43_000_000_000))
                .collect(),
            open_apps: vec!["Code".into(), "Slack".into()],
            open_bytes: 1_000_000_000,
            stopped: false,
            free_before: Some(34_000_000_000),
            free_after: Some(120_000_000_000),
        });
        cx.notify();
    });
    cx.run_until_parked();

    let window_height = cx.update(|window, _| window.viewport_size().height);
    let done = cx
        .debug_bounds("result-done")
        .expect("the Done button is drawn");
    let details = cx
        .debug_bounds("result-details")
        .expect("the details are drawn");
    assert!(
        done.bottom() <= window_height,
        "{done:?} within {window_height:?}"
    );
    assert!(
        details.bottom() <= done.top(),
        "the details stop above Done"
    );
}

struct FakeGitHub {
    calls: Mutex<Vec<String>>,
}

impl crate::update::Runner for FakeGitHub {
    fn output(&self, program: &Path, args: &[std::ffi::OsString]) -> Result<Vec<u8>, String> {
        let args: Vec<String> = args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        self.calls
            .lock()
            .unwrap()
            .push(format!("{} {}", program.display(), args.join(" ")));
        if args.contains(&"--head".to_string()) {
            return Ok(b"HTTP/2 302\r\nlocation: https://github.com/EvanPluchart/swab/releases/tag/v2027.1.1\r\n\r\n".to_vec());
        }
        Err("offline".into())
    }

    fn start(&self, program: &Path, _: &[std::ffi::OsString]) -> Result<(), String> {
        panic!("nothing starts here: {}", program.display())
    }
}

#[gpui_kit::test]
fn a_newer_release_shows_a_row_and_a_failed_install_keeps_this_version(cx: &mut TestAppContext) {
    init(cx);

    let home = tempfile::tempdir().unwrap();
    let github = Arc::new(FakeGitHub {
        calls: Mutex::new(Vec::new()),
    });
    let updater = crate::update::Updater {
        runner: github.clone(),
        bundle: home.path().join("Applications/Swab.app"),
        current: "2026.12.1".into(),
        temp: home.path().to_path_buf(),
    };
    let startup = Startup {
        running: nothing_open(),
        updater: Some(Arc::new(updater)),
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    let next = swab_core::update::Version::parse("2027.1.1").unwrap();
    view.read_with(cx, |view, _| {
        assert_eq!(view.update, updates::UpdateState::Available(next));
    });
    assert!(cx.debug_bounds("update-row").is_some());
    assert!(cx.debug_bounds("update-button").is_some());

    view.update(cx, |view, cx| view.check_for_update_if_due(cx));
    settle(cx);
    assert_eq!(
        github.calls.lock().unwrap().len(),
        1,
        "one check per six hours"
    );

    view.update(cx, |view, cx| {
        view.phase = Phase::Cleaning(Arc::new(Cleaning {
            stop: AtomicBool::new(false),
            total_bytes: 0,
            names: HashMap::new(),
            state: Mutex::new(CleanState::default()),
        }));
        view.install_update(cx);
        assert_eq!(
            view.update,
            updates::UpdateState::Available(next),
            "never during a clean-up"
        );
        view.phase = Phase::Ready;
        view.install_update(cx);
    });
    settle(cx);

    view.read_with(cx, |view, _| {
        let updates::UpdateState::Failed(version, why) = &view.update else {
            panic!("{:?}", view.update);
        };
        assert_eq!(*version, next);
        assert!(why.contains("offline"), "{why}");
    });
    assert!(
        cx.debug_bounds("update-button").is_some(),
        "it can be tried again"
    );
}

#[gpui_kit::test]
fn without_an_updater_nothing_asks_the_network(cx: &mut TestAppContext) {
    init(cx);

    let home = tempfile::tempdir().unwrap();
    let startup = Startup {
        running: nothing_open(),
        ..Startup::default()
    };
    let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
    let cx = &mut VisualTestContext::from_window(window, cx);
    settle(cx);

    view.read_with(cx, |view, _| {
        assert_eq!(view.update, updates::UpdateState::Unknown);
    });
    assert!(cx.debug_bounds("update-row").is_none());
}
