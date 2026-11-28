//! Swab: clean up your Mac's storage, easily and safely.

mod view;

use gpui_kit::component::{Theme, ThemeMode, TitleBar};
use gpui_kit::{AppContext as _, Bounds, WindowBounds, WindowOptions, px, size};

/// When the process started; `SWAB_TIMING=1` prints the time to the first frame and the scan's.
pub(crate) static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn main() {
    STARTED.get_or_init(std::time::Instant::now);
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            // SWAB_APPEARANCE=light|dark pins the theme for one run; captures use it.
            let pinned = match std::env::var("SWAB_APPEARANCE").as_deref() {
                Ok("light") => Some(ThemeMode::Light),
                Ok("dark") => Some(ThemeMode::Dark),
                _ => None,
            };
            match pinned {
                Some(mode) => Theme::change(mode, None, cx),
                None => Theme::sync_system_appearance(None, cx),
            }
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(760.), px(800.)),
                    cx,
                ))),
                window_min_size: Some(size(px(560.), px(420.))),
                app_id: Some("swab".into()),
                ..TitleBar::window_options()
            };
            let startup = view::Startup {
                scan: std::env::var_os("SWAB_SCAN_AT_START").is_some(),
                // SWAB_EXPAND=<rule id> opens that category once scanned; captures use it.
                expand: std::env::var("SWAB_EXPAND").ok(),
                follow_system: pinned.is_none(),
                // SWAB_PREVIEW_CONFIRMATION=1 opens the confirmation once scanned, in a run that
                // cannot clean; its capture uses it.
                preview_confirmation: std::env::var_os("SWAB_PREVIEW_CONFIRMATION").is_some(),
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                window.set_window_title("Swab");
                cx.new(|cx| view::Swab::new(home, startup, window, cx))
            })
            .expect("the window opens");
            cx.activate(true);
        });
}
