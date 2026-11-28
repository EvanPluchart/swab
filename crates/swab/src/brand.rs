//! Swab's look: the icon's teal-to-blue on the kit's neutral surfaces, and the few icons Swab
//! embeds (from Lucide, ISC licence: `assets/icons/LICENSE-LUCIDE`).

use std::borrow::Cow;

use gpui_kit::component::{Theme, ThemeToken};
use gpui_kit::{
    App, AssetSource, Hsla, Result, SharedString, linear_color_stop, linear_gradient, rgb,
};

/// The kit's assets, plus Swab's icons under `swab/`.
pub struct Assets;

const ICONS: [(&str, &[u8]); 9] = [
    (
        "swab/laptop.svg",
        include_bytes!("../assets/icons/laptop.svg"),
    ),
    (
        "swab/trash.svg",
        include_bytes!("../assets/icons/trash.svg"),
    ),
    (
        "swab/app-window.svg",
        include_bytes!("../assets/icons/app-window.svg"),
    ),
    (
        "swab/scroll-text.svg",
        include_bytes!("../assets/icons/scroll-text.svg"),
    ),
    (
        "swab/hammer.svg",
        include_bytes!("../assets/icons/hammer.svg"),
    ),
    (
        "swab/archive.svg",
        include_bytes!("../assets/icons/archive.svg"),
    ),
    (
        "swab/package.svg",
        include_bytes!("../assets/icons/package.svg"),
    ),
    (
        "swab/download.svg",
        include_bytes!("../assets/icons/download.svg"),
    ),
    ("swab/file.svg", include_bytes!("../assets/icons/file.svg")),
];

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match ICONS.iter().find(|(name, _)| *name == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(bytes))),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut found: Vec<SharedString> = ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect();
        found.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(found)
    }
}

/// A category's icon and its tile's colour: one look per category, recognised before it is read.
pub fn category_icon(rule_id: &str) -> (&'static str, Hsla) {
    let (icon, colour) = match rule_id {
        "trash" => ("swab/trash.svg", 0x8A94A6),
        "app-caches" => ("swab/app-window.svg", 0x14B8A6),
        "logs" => ("swab/scroll-text.svg", 0xE0A030),
        "xcode-build" => ("swab/hammer.svg", 0x3B82F6),
        "xcode-archives" => ("swab/archive.svg", 0x6366F1),
        "package-caches" => ("swab/package.svg", 0x9B6BE8),
        "old-downloads" => ("swab/download.svg", 0xF07A3A),
        _ => ("swab/file.svg", 0x8A94A6),
    };
    (icon, rgb(colour).into())
}

/// The colour of what can be freed: the icon's teal.
pub fn ready(dark: bool) -> Hsla {
    rgb(if dark { 0x2DD4AE } else { 0x0E9F82 }).into()
}

/// Warning text, dark enough to read on the light surface.
pub fn caution(dark: bool) -> Hsla {
    rgb(if dark { 0xF2B84B } else { 0xA86200 }).into()
}

/// The icon's teal and blue, for the summary's tint.
pub fn gradient_ends() -> (Hsla, Hsla) {
    (rgb(0x36D6B2).into(), rgb(0x145FD6).into())
}

/// Swab's blue for the primary action, focus and selection, in the current mode. Called after every
/// change of light or dark, since the kit reloads its theme then.
pub fn apply(cx: &mut App) {
    Theme::update(cx, |theme| {
        let dark = theme.is_dark();
        let (primary, hover, active) = if dark {
            (0x3D8BFF, 0x5A9CFF, 0x2F78E6)
        } else {
            (0x1B6FE0, 0x175FC2, 0x1452A8)
        };
        theme.primary = rgb(primary).into();
        theme.primary_hover = rgb(hover).into();
        theme.primary_active = rgb(active).into();
        theme.primary_foreground = rgb(0xFFFFFF).into();
        theme.ring = rgb(primary).into();
        theme.progress_bar = rgb(primary).into();
        // The main button wears the icon's gradient, deep enough for white text: (teal, blue) at
        // rest, under the pointer and pressed.
        let [rest, hover, pressed] = if dark {
            [
                (0x0F9E86, 0x2F78E6),
                (0x0C8C76, 0x2A6CD0),
                (0x0A7A67, 0x245FB8),
            ]
        } else {
            [
                (0x0B8A73, 0x1B6FE0),
                (0x097A66, 0x175FC2),
                (0x086A59, 0x1452A8),
            ]
        };
        let gradient = |(from, to): (u32, u32)| {
            ThemeToken::new(
                rgb(to).into(),
                linear_gradient(
                    100.,
                    linear_color_stop(rgb(from), 0.),
                    linear_color_stop(rgb(to), 1.),
                ),
            )
        };
        theme.tokens.button_primary = gradient(rest);
        theme.tokens.button_primary_hover = gradient(hover);
        theme.tokens.button_primary_active = gradient(pressed);
        theme.button_primary_foreground = rgb(0xFFFFFF).into();
        // A dialog veils the whole window: nothing behind it looks usable.
        theme.overlay = if dark {
            gpui_kit::hsla(0., 0., 0., 0.55)
        } else {
            gpui_kit::hsla(0., 0., 0., 0.32)
        };
    });
}
