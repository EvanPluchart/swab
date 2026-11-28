use std::path::PathBuf;
use std::time::{Duration, Instant};

use futures_util::StreamExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Global, Pixels, Size,
    WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, point, px, size,
};
use swab_core::{disk, format};

use crate::view::{Startup, Swab};

const WANTED: Size<Pixels> = Size {
    width: px(440.),
    height: px(860.),
};
const TITLE_EVERY: Duration = Duration::from_secs(60);
const SAME_CLICK: Duration = Duration::from_millis(350);
const OPEN_AFTER_LAUNCH: Duration = Duration::from_millis(300);

struct Panel {
    home: Option<PathBuf>,
    startup: Startup,
    size: Size<Pixels>,
    view: Option<Entity<Swab>>,
    window: Option<AnyWindowHandle>,
    closed_at: Option<Instant>,
    #[cfg(target_os = "macos")]
    item: Option<crate::menubar::MenuBarItem>,
}

impl Global for Panel {}

pub fn install(home: Option<PathBuf>, startup: Startup, size: Option<Size<Pixels>>, cx: &mut App) {
    let (clicks, mut clicked) = futures_channel::mpsc::unbounded();
    #[cfg(not(target_os = "macos"))]
    drop(clicks);

    cx.set_global(Panel {
        home,
        startup,
        size: size.unwrap_or(WANTED),
        view: None,
        window: None,
        closed_at: None,
        #[cfg(target_os = "macos")]
        item: crate::menubar::MenuBarItem::install(clicks),
    });
    refresh_title(cx);

    cx.spawn(async move |cx| {
        while clicked.next().await.is_some() {
            cx.update(toggle);
        }
    })
    .detach();

    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(TITLE_EVERY).await;
            cx.update(refresh_title);
        }
    })
    .detach();
}

pub fn refresh_title(cx: &mut App) {
    #[cfg(target_os = "macos")]
    if let Some(panel) = cx.try_global::<Panel>()
        && let Some(item) = &panel.item
        && let Ok(space) = disk::startup_disk()
    {
        item.set_title(&format::bytes(space.free));
    }

    let _ = cx;
}

fn toggle(cx: &mut App) {
    let Some(panel) = cx.try_global::<Panel>() else {
        return;
    };

    let is_open = panel.window.is_some();
    let is_the_closing_click = panel
        .closed_at
        .is_some_and(|closed| closed.elapsed() <= SAME_CLICK);

    if is_open {
        close(cx);
    } else if !is_the_closing_click {
        open(cx);
    }
}

pub fn open_soon(cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(OPEN_AFTER_LAUNCH).await;
        cx.update(open);
    })
    .detach();
}

pub fn open(cx: &mut App) {
    let Some(panel) = cx.try_global::<Panel>() else {
        return;
    };

    if let Some(window) = panel.window {
        window
            .update(cx, |_, window, _| window.activate_window())
            .ok();
        cx.activate(true);
        return;
    }

    let bounds = place(panel, cx);
    let (home, startup, existing) = (
        panel.home.clone(),
        panel.startup.clone(),
        panel.view.clone(),
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        kind: WindowKind::PopUp,
        focus: true,
        show: true,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        app_id: Some("swab".into()),
        ..WindowOptions::default()
    };

    let opened = gpui_kit::open_window(options, cx, move |window, cx| match existing {
        Some(view) => {
            view.update(cx, |view, cx| view.attach(window, cx));
            view
        }
        None => cx.new(|cx| Swab::new(home, startup, window, cx)),
    });

    if let Ok((window, view)) = opened {
        let panel = cx.global_mut::<Panel>();
        panel.window = Some(window);
        panel.view = Some(view);
        cx.activate(true);
    }
}

pub fn close(cx: &mut App) {
    let Some(panel) = cx.try_global::<Panel>() else {
        return;
    };

    let (window, view) = (panel.window, panel.view.clone());
    if let Some(view) = view {
        view.update(cx, |view, _| view.detach());
    }
    if let Some(window) = window {
        window
            .update(cx, |_, window, _| window.remove_window())
            .ok();
    }

    let panel = cx.global_mut::<Panel>();
    panel.window = None;
    panel.closed_at = Some(Instant::now());
}

fn place(panel: &Panel, cx: &App) -> Bounds<Pixels> {
    #[cfg(target_os = "macos")]
    if let Some((item, screen)) = panel.item.as_ref().and_then(|item| item.anchor()) {
        let has_a_place = item.size.height > px(0.);
        let sits_in_the_menu_bar = item.origin.y + item.size.height <= screen.origin.y + px(2.);

        if has_a_place && sits_in_the_menu_bar {
            return crate::menubar::panel_bounds(item, screen, panel.size);
        }
    }

    let screen = cx
        .primary_display()
        .map(|display| display.bounds())
        .unwrap_or_else(|| Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.))));
    let top_right_item = Bounds::new(
        point(
            screen.origin.x + screen.size.width - px(220.),
            screen.origin.y,
        ),
        size(px(60.), px(24.)),
    );

    crate::menubar::panel_bounds(top_right_item, screen, panel.size)
}
