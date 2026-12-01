use std::borrow::Cow;

use gpui_kit::component::{Theme, ThemeToken};
use gpui_kit::{
    App, AssetSource, Hsla, Result, SharedString, linear_color_stop, linear_gradient, rgb,
};

pub struct Assets;

macro_rules! icon {
    ($name:literal) => {
        (
            concat!("swab/", $name, ".svg"),
            include_bytes!(concat!("../assets/icons/", $name, ".svg")),
        )
    };
}

const ICONS: [(&str, &[u8]); 15] = [
    icon!("laptop"),
    icon!("trash"),
    icon!("app-window"),
    icon!("scroll-text"),
    icon!("hammer"),
    icon!("archive"),
    icon!("package"),
    icon!("download"),
    icon!("file"),
    icon!("folder-code"),
    icon!("database"),
    icon!("wrench"),
    icon!("smartphone"),
    icon!("hard-drive"),
    icon!("file-box"),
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

pub fn category_icon(rule_id: &str) -> (&'static str, Hsla) {
    let (icon, colour) = match rule_id {
        "trash" => ("swab/trash.svg", 0x8A94A6),
        "app-caches" => ("swab/app-window.svg", 0x14B8A6),
        "logs" => ("swab/scroll-text.svg", 0xE0A030),
        "xcode-build" => ("swab/hammer.svg", 0x3B82F6),
        "xcode-archives" => ("swab/archive.svg", 0x6366F1),
        "package-caches" => ("swab/package.svg", 0x9B6BE8),
        "old-downloads" => ("swab/download.svg", 0xF07A3A),
        "build-folders" => ("swab/folder-code.svg", 0x22A06B),
        "app-data-caches" => ("swab/database.svg", 0x0EA5C6),
        "tool-caches" => ("swab/wrench.svg", 0xC2860C),
        "rust-toolchains" => ("swab/wrench.svg", 0xD9603B),
        "simulators" => ("swab/smartphone.svg", 0x5B7CF0),
        "vm-disks" => ("swab/hard-drive.svg", 0xE0526B),
        "large-files" => ("swab/file-box.svg", 0xB565D9),
        _ => ("swab/file.svg", 0x8A94A6),
    };

    (icon, rgb(colour).into())
}

pub fn ready(dark: bool) -> Hsla {
    rgb(if dark { 0x2DD4AE } else { 0x0E9F82 }).into()
}

pub fn caution(dark: bool) -> Hsla {
    rgb(if dark { 0xF2B84B } else { 0xA86200 }).into()
}

pub fn gradient_ends() -> (Hsla, Hsla) {
    (rgb(0x36D6B2).into(), rgb(0x145FD6).into())
}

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

        let [
            teal_to_blue_at_rest,
            teal_to_blue_hovered,
            teal_to_blue_pressed,
        ] = if dark {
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
        theme.tokens.button_primary = gradient(teal_to_blue_at_rest);
        theme.tokens.button_primary_hover = gradient(teal_to_blue_hovered);
        theme.tokens.button_primary_active = gradient(teal_to_blue_pressed);
        theme.button_primary_foreground = rgb(0xFFFFFF).into();

        theme.overlay = if dark {
            gpui_kit::hsla(0., 0., 0., 0.55)
        } else {
            gpui_kit::hsla(0., 0., 0., 0.32)
        };
    });
}
