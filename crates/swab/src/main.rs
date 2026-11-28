//! Swab: clean up your Mac's storage, easily and safely.

mod view;

use gpui_kit::component::{Theme, TitleBar};
use gpui_kit::{AppContext as _, Bounds, WindowBounds, WindowOptions, px, size};

fn main() {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::sync_system_appearance(None, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(760.), px(640.)),
                    cx,
                ))),
                window_min_size: Some(size(px(560.), px(420.))),
                app_id: Some("swab".into()),
                ..TitleBar::window_options()
            };
            let scan_at_start = std::env::var_os("SWAB_SCAN_AT_START").is_some();
            gpui_kit::open_window(options, cx, move |window, cx| {
                window.set_window_title("Swab");
                cx.new(|cx| view::Swab::new(home, scan_at_start, window, cx))
            })
            .expect("the window opens");
            cx.activate(true);
        });
}
