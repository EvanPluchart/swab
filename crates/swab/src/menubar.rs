#![expect(
    unsafe_code,
    reason = "objc2 has no safe setTarget:, setAction: or init"
)]

use gpui_kit::{Bounds, Pixels, point, px, size};
#[cfg(target_os = "macos")]
pub use macos::MenuBarItem;

#[cfg(target_os = "macos")]
mod macos {
    use futures_channel::mpsc::UnboundedSender;
    use gpui_kit::{Bounds, Pixels, point, px, size};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{
        AnyThread as _, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
    };
    use objc2_app_kit::{NSCellImagePosition, NSImage, NSScreen, NSStatusBar, NSStatusItem};
    use objc2_foundation::{NSData, NSSize, NSString};

    const GLYPH: &[u8] = include_bytes!("../assets/icons/menubar.svg");
    const GLYPH_POINTS: f64 = 18.0;
    const VARIABLE_STATUS_ITEM_LENGTH: f64 = -1.0;

    pub struct Ivars {
        clicks: UnboundedSender<()>,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirement, and `Target` does not implement `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "SwabMenuBarTarget"]
        #[ivars = Ivars]
        pub struct Target;

        impl Target {
            #[unsafe(method(click:))]
            fn click(&self, _sender: Option<&AnyObject>) {
                let _ = self.ivars().clicks.unbounded_send(());
            }
        }
    );

    impl Target {
        fn new(mtm: MainThreadMarker, clicks: UnboundedSender<()>) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(Ivars { clicks });

            // SAFETY: NSObject's designated initialiser, called once on a freshly allocated object.
            unsafe { msg_send![super(this), init] }
        }
    }

    pub struct MenuBarItem {
        item: Retained<NSStatusItem>,
        _target: Retained<Target>,
        mtm: MainThreadMarker,
    }

    impl MenuBarItem {
        pub fn install(clicks: UnboundedSender<()>) -> Option<Self> {
            let mtm = MainThreadMarker::new()?;
            let item =
                NSStatusBar::systemStatusBar().statusItemWithLength(VARIABLE_STATUS_ITEM_LENGTH);
            let button = item.button(mtm)?;

            let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(GLYPH))?;
            image.setTemplate(true);
            image.setSize(NSSize::new(GLYPH_POINTS, GLYPH_POINTS));
            button.setImage(Some(&image));
            button.setImagePosition(NSCellImagePosition::ImageLeading);

            let target = Target::new(mtm, clicks);
            // SAFETY: `target` is a `Target`, which answers `click:` (test `the_target_answers_its_action`),
            // and it lives as long as the button: both are kept in the returned value.
            unsafe {
                button.setTarget(Some(&target));
                button.setAction(Some(sel!(click:)));
            }

            Some(Self {
                item,
                _target: target,
                mtm,
            })
        }

        pub fn set_title(&self, text: &str) {
            if let Some(button) = self.item.button(self.mtm) {
                button.setTitle(&NSString::from_str(&format!(" {text}")));
            }
        }

        pub fn anchor(&self) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
            let window = self.item.button(self.mtm)?.window()?;
            let screen = window.screen()?;
            let main_screen = NSScreen::screens(self.mtm).firstObject()?;
            let main_height = main_screen.frame().size.height;

            let flip_to_window_coordinates = |frame: objc2_foundation::NSRect| {
                let top = main_height - frame.origin.y - frame.size.height;
                Bounds::new(
                    point(px(frame.origin.x as f32), px(top as f32)),
                    size(px(frame.size.width as f32), px(frame.size.height as f32)),
                )
            };

            Some((
                flip_to_window_coordinates(window.frame()),
                flip_to_window_coordinates(screen.visibleFrame()),
            ))
        }
    }
}

pub fn panel_bounds(
    item: Bounds<Pixels>,
    screen: Bounds<Pixels>,
    wanted: gpui_kit::Size<Pixels>,
) -> Bounds<Pixels> {
    let gap = px(6.);
    let margin = px(8.);

    let width = wanted.width.min(screen.size.width - margin * 2.);
    let top = (item.origin.y + item.size.height + gap).max(screen.origin.y);
    let height = wanted
        .height
        .min(screen.origin.y + screen.size.height - top - margin);

    let centred = item.origin.x + item.size.width / 2. - width / 2.;
    let left = centred
        .max(screen.origin.x + margin)
        .min(screen.origin.x + screen.size.width - margin - width);

    Bounds::new(point(left, top), size(width, height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::ClassType as _;

    #[cfg(target_os = "macos")]
    #[test]
    fn the_target_answers_its_action() {
        assert!(super::macos::Target::class().responds_to(objc2::sel!(click:)));
    }

    #[test]
    fn the_panel_stays_on_screen() {
        let screen = Bounds::new(point(px(0.), px(25.)), size(px(1440.), px(875.)));
        let wanted = size(px(440.), px(820.));
        let under_item_at = |left: f32| {
            panel_bounds(
                Bounds::new(point(px(left), px(0.)), size(px(60.), px(24.))),
                screen,
                wanted,
            )
        };

        let middle = under_item_at(700.);
        assert_eq!(middle.origin.x, px(730. - 220.));
        assert_eq!(middle.origin.y, px(30.));

        assert_eq!(under_item_at(1400.).origin.x, px(1440. - 8. - 440.));
        assert_eq!(under_item_at(0.).origin.x, px(8.));

        assert_eq!(middle.size.height, px(820.));
        let short = Bounds::new(point(px(0.), px(25.)), size(px(1280.), px(675.)));
        let item = Bounds::new(point(px(600.), px(0.)), size(px(60.), px(24.)));
        assert_eq!(
            panel_bounds(item, short, wanted).size.height,
            px(700. - 30. - 8.)
        );
    }
}
