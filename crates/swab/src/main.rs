mod apps;
mod brand;
mod gauges;
mod menubar;
mod panel;
mod update;
mod view;

use std::path::PathBuf;

use gpui_kit::component::Theme;
use gpui_kit::{ActivationPolicy, px, size};

pub(crate) static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn main() {
    STARTED.get_or_init(std::time::Instant::now);

    let home = std::env::var_os("HOME").map(PathBuf::from);
    #[cfg(feature = "capture")]
    let home = std::env::var_os("SWAB_HOME").map(PathBuf::from).or(home);

    let app = gpui_kit::application().with_assets(brand::Assets);
    app.on_reopen(panel::open);

    app.run(move |cx| {
        gpui_kit::init(cx);

        let pinned = capture::pinned_theme();
        match pinned {
            Some(mode) => Theme::change(mode, None, cx),
            None => Theme::sync_system_appearance(None, cx),
        }
        brand::apply(cx);
        view::bind_keys(cx);
        cx.set_activation_policy(ActivationPolicy::Accessory);

        let updater = if cfg!(feature = "capture") {
            None
        } else {
            view::updater_for_this_copy()
        };

        let startup = capture::startup(view::Startup {
            follow_system: pinned.is_none(),
            panel: true,
            gauges: true,
            updater,
            ..view::Startup::default()
        });
        let panel_size = capture::window_size().map(|(width, height)| size(px(width), px(height)));
        panel::install(home, startup, panel_size, cx);

        if !capture::start_closed() {
            panel::open_soon(cx);
        }
    });
}

#[cfg(feature = "capture")]
mod capture {
    use std::time::Duration;

    use gpui_kit::component::ThemeMode;

    use crate::view::Startup;

    pub fn pinned_theme() -> Option<ThemeMode> {
        match std::env::var("SWAB_APPEARANCE").as_deref() {
            Ok("light") => Some(ThemeMode::Light),
            Ok("dark") => Some(ThemeMode::Dark),
            _ => None,
        }
    }

    pub fn window_size() -> Option<(f32, f32)> {
        let value = std::env::var("SWAB_WINDOW_SIZE").ok()?;
        let (width, height) = value.split_once('x')?;

        Some((width.parse().ok()?, height.parse().ok()?))
    }

    pub fn start_closed() -> bool {
        std::env::var_os("SWAB_PANEL_CLOSED").is_some()
    }

    pub fn startup(startup: Startup) -> Startup {
        let is_set = |name: &str| std::env::var_os(name).is_some();
        let demo_slow = std::env::var("SWAB_DEMO_SLOW_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map(Duration::from_millis);

        Startup {
            demo_gauges: is_set("SWAB_DEMO_GAUGES"),
            pinned: is_set("SWAB_PANEL_PINNED"),
            expand: std::env::var("SWAB_EXPAND").ok(),
            preview_confirmation: is_set("SWAB_PREVIEW_CONFIRMATION"),
            demo_clean: is_set("SWAB_DEMO_CLEAN") && is_set("SWAB_HOME"),
            demo_slow,
            ..startup
        }
    }
}

#[cfg(not(feature = "capture"))]
mod capture {
    use gpui_kit::component::ThemeMode;

    use crate::view::Startup;

    pub fn pinned_theme() -> Option<ThemeMode> {
        None
    }

    pub fn window_size() -> Option<(f32, f32)> {
        None
    }

    pub fn start_closed() -> bool {
        false
    }

    pub fn startup(startup: Startup) -> Startup {
        startup
    }
}
