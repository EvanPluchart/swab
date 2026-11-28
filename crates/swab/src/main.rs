//! Swab: clean up your Mac's storage, easily and safely.

mod apps;
mod brand;
mod gauges;
mod menubar;
mod panel;
mod view;

use std::path::PathBuf;

use gpui_kit::component::Theme;
use gpui_kit::{ActivationPolicy, px, size};

/// When the process started; `SWAB_TIMING=1` prints the time to the first frame and the scan's.
pub(crate) static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn main() {
    STARTED.get_or_init(std::time::Instant::now);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    // SWAB_HOME scans another folder as if it were the home (captures on a made-up home).
    #[cfg(feature = "capture")]
    let home = std::env::var_os("SWAB_HOME").map(PathBuf::from).or(home);
    let app = gpui_kit::application().with_assets(brand::Assets);
    // Opened again from Finder while it runs (macOS keeps one instance of the app): the panel.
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
        // A menu bar app: no Dock icon, no menu bar of its own.
        cx.set_activation_policy(ActivationPolicy::Accessory);
        let startup = capture::startup(view::Startup {
            follow_system: pinned.is_none(),
            panel: true,
            gauges: true,
            ..view::Startup::default()
        });
        let panel_size = capture::window_size().map(|(w, h)| size(px(w), px(h)));
        panel::install(home, startup, panel_size, cx);
        // Nobody should launch Swab and see nothing: the panel opens at launch.
        if !capture::start_closed() {
            panel::open_soon(cx);
        }
    });
}

/// The capture hooks, read from the environment, only in a build with the `capture` feature.
#[cfg(feature = "capture")]
mod capture {
    use std::time::Duration;

    use gpui_kit::component::ThemeMode;

    use crate::view::Startup;

    /// SWAB_APPEARANCE=light|dark pins the theme for one run.
    pub fn pinned_theme() -> Option<ThemeMode> {
        match std::env::var("SWAB_APPEARANCE").as_deref() {
            Ok("light") => Some(ThemeMode::Light),
            Ok("dark") => Some(ThemeMode::Dark),
            _ => None,
        }
    }

    /// SWAB_WINDOW_SIZE=WxH opens the window at another size.
    pub fn window_size() -> Option<(f32, f32)> {
        let value = std::env::var("SWAB_WINDOW_SIZE").ok()?;
        let (w, h) = value.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    }

    /// SWAB_PANEL_CLOSED=1 starts with the panel closed (measurements of the closed cost).
    pub fn start_closed() -> bool {
        std::env::var_os("SWAB_PANEL_CLOSED").is_some()
    }

    pub fn startup(startup: Startup) -> Startup {
        Startup {
            // SWAB_DEMO_GAUGES=1 shows fixed gauges, Apple's apps and a plain Mac name.
            demo_gauges: std::env::var_os("SWAB_DEMO_GAUGES").is_some(),
            // SWAB_PANEL_PINNED=1 keeps the panel open when it loses focus (captures, measurements).
            pinned: std::env::var_os("SWAB_PANEL_PINNED").is_some(),
            // SWAB_EXPAND=<rule id> opens that category once scanned.
            expand: std::env::var("SWAB_EXPAND").ok(),
            // SWAB_PREVIEW_CONFIRMATION=1 opens the confirmation once scanned, in a run that
            // cannot clean.
            preview_confirmation: std::env::var_os("SWAB_PREVIEW_CONFIRMATION").is_some(),
            // SWAB_DEMO_CLEAN=1 cleans what is ticked once scanned, only when SWAB_HOME is under the
            // temporary folder (view::demo_home_allowed); SWAB_DEMO_SLOW_MS slows it down.
            demo_clean: std::env::var_os("SWAB_DEMO_CLEAN").is_some()
                && std::env::var_os("SWAB_HOME").is_some(),
            demo_slow: std::env::var("SWAB_DEMO_SLOW_MS")
                .ok()
                .and_then(|ms| ms.parse().ok())
                .map(Duration::from_millis),
            ..startup
        }
    }
}

/// Without the `capture` feature: no hook, whatever the environment says.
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
