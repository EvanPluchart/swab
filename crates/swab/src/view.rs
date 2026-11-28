//! Swab's one window: the disk, the scan, the categories and their items, the clean-up.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, Theme,
    TitleBar, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window,
    div, px,
};
use swab_core::catalog::{self, Action, Safety};
use swab_core::disk::{self, Space};
use swab_core::format;
use swab_core::{Category, Scan};

/// Rows shown under an expanded category; the rest is counted.
// ponytail: a plain list, a virtual list if a category ever holds thousands of items.
const MAX_ROWS: usize = 200;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Busy {
    Scanning,
    Cleaning,
}

pub struct Swab {
    home: Option<PathBuf>,
    space: Option<Space>,
    scan: Option<Scan>,
    expanded: HashSet<usize>,
    busy: Option<Busy>,
    /// What the last clean-up did.
    note: Option<SharedString>,
    task: Option<Task<()>>,
    _appearance: Subscription,
}

impl Swab {
    pub fn new(
        home: Option<PathBuf>,
        scan_at_start: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx)
        });
        let mut this = Self {
            home,
            space: disk::startup_disk().ok(),
            scan: None,
            expanded: HashSet::new(),
            busy: None,
            note: None,
            task: None,
            _appearance: appearance,
        };
        if scan_at_start {
            this.start_scan(cx);
        }
        this
    }

    #[cfg(test)]
    pub fn with_scan(scan: Scan, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::new(None, false, window, cx);
        this.scan = Some(scan);
        this
    }

    fn start_scan(&mut self, cx: &mut Context<Self>) {
        let Some(home) = self.home.clone() else {
            self.note =
                Some("Swab cannot tell where your home folder is (HOME is not set).".into());
            return;
        };
        self.busy = Some(Busy::Scanning);
        self.note = None;
        let work = cx.background_spawn(async move {
            (
                swab_core::scan(catalog::for_this_platform(&home)),
                disk::startup_disk().ok(),
            )
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let (scan, space) = work.await;
            this.update(cx, |this, cx| {
                this.scan = Some(scan);
                this.space = space.or(this.space);
                this.busy = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn confirm_clean(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scan) = &self.scan else { return };
        let (mut deleted, mut trashed) = (0, 0);
        for (rule, _) in scan.selected() {
            match rule.action {
                Action::Delete => deleted += 1,
                Action::Trash => trashed += 1,
            }
        }
        let total = format::bytes(scan.selected_size());
        let description = cleanup_summary(deleted, trashed);
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            alert
                .title(SharedString::from(format!("Clean up {total}?")))
                .description(SharedString::from(description.clone()))
                .confirm()
                .ok_text("Clean Up")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, _, cx| {
                    this.update(cx, |this, cx| this.clean(cx)).ok();
                    true
                })
        });
    }

    fn clean(&mut self, cx: &mut Context<Self>) {
        let Some(scan) = self.scan.clone() else {
            return;
        };
        self.busy = Some(Busy::Cleaning);
        let work = cx.background_spawn(async move { swab_core::clean(&scan) });
        self.task = Some(cx.spawn(async move |this, cx| {
            let outcome = work.await;
            this.update(cx, |this, cx| {
                let mut note = format!("Freed {}.", format::bytes(outcome.freed));
                if !outcome.failures.is_empty() {
                    note.push_str(&format!(
                        " {} could not be removed (in use or protected) and were left as they were.",
                        plural(outcome.failures.len(), "item")
                    ));
                }
                this.expanded.clear();
                // The rescan clears the note: it is set after.
                this.start_scan(cx);
                this.note = Some(note.into());
            })
            .ok();
        }));
        cx.notify();
    }

    fn toggle_category(&mut self, index: usize, selected: bool, cx: &mut Context<Self>) {
        if let Some(category) = self
            .scan
            .as_mut()
            .and_then(|scan| scan.categories.get_mut(index))
        {
            category.set_all(selected);
            cx.notify();
        }
    }

    fn toggle_item(&mut self, index: usize, item: usize, selected: bool, cx: &mut Context<Self>) {
        if let Some(item) = self
            .scan
            .as_mut()
            .and_then(|scan| scan.categories.get_mut(index))
            .and_then(|category| category.items.get_mut(item))
        {
            item.selected = selected;
            cx.notify();
        }
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (title, detail, used) = match self.space {
            Some(space) => (
                format!("{} free", format::bytes(space.free)),
                format!(
                    "{} used of {}",
                    format::bytes(space.used()),
                    format::bytes(space.total)
                ),
                space.used() as f32 / space.total.max(1) as f32 * 100.,
            ),
            None => (
                "Startup disk".into(),
                "Its size could not be read.".into(),
                0.,
            ),
        };
        let scan_label = match (self.busy, &self.scan) {
            (Some(Busy::Scanning), _) => "Scanning…",
            (_, Some(_)) => "Scan Again",
            (_, None) => "Scan",
        };
        v_flex()
            .gap_3()
            .p_5()
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .justify_between()
                    .items_end()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(div().text_2xl().font_semibold().child(title))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child(detail),
                            ),
                    )
                    .child(
                        Button::new("scan")
                            .label(scan_label)
                            .when(self.scan.is_none(), |button| button.primary())
                            .loading(self.busy == Some(Busy::Scanning))
                            .disabled(self.busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx))),
                    ),
            )
            .child(
                Progress::new("disk")
                    .value(used)
                    .accessibility_label("Startup disk used"),
            )
            .when_some(self.note.clone(), |this, note| {
                this.child(div().text_sm().child(note))
            })
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let Some(scan) = &self.scan else {
            let text = if self.busy == Some(Busy::Scanning) {
                "Looking through caches, logs and build data. Nothing is changed while Swab looks."
            } else {
                "Scan to see what can go. Nothing is removed until you choose it and confirm."
            };
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .p_8()
                .text_color(theme.muted_foreground)
                .child(text)
                .into_any_element();
        };
        if scan.categories.is_empty() {
            return div()
                .flex_1()
                .p_8()
                .text_color(theme.muted_foreground)
                .child("Nothing to clean up.")
                .into_any_element();
        }
        let now = SystemTime::now();
        let home = self.home.clone();
        let mut list = v_flex().id("categories").flex_1().overflow_y_scroll();
        for (index, category) in scan.categories.iter().enumerate() {
            list = list.child(self.category_row(index, category, cx));
            if self.expanded.contains(&index) {
                for (item_index, item) in category.items.iter().enumerate().take(MAX_ROWS) {
                    let theme = cx.theme();
                    list = list.child(
                        h_flex()
                            .id(("item", index * 100_000 + item_index))
                            .gap_3()
                            .pl(px(52.))
                            .pr_5()
                            .py_1()
                            .text_sm()
                            .child(
                                Checkbox::new(("item-tick", index * 100_000 + item_index))
                                    .checked(item.selected)
                                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                        this.toggle_item(index, item_index, *checked, cx)
                                    })),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(shown_path(&item.path, home.as_deref())),
                            )
                            .child(
                                div().w(px(110.)).text_color(theme.muted_foreground).child(
                                    item.modified
                                        .map(|t| format::age(t, now))
                                        .unwrap_or_default(),
                                ),
                            )
                            .child(
                                div()
                                    .w(px(80.))
                                    .text_right()
                                    .child(format::bytes(item.size)),
                            ),
                    );
                }
                if category.items.len() > MAX_ROWS {
                    list = list.child(
                        div()
                            .pl(px(52.))
                            .py_1()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("and {} more", category.items.len() - MAX_ROWS)),
                    );
                }
            }
        }
        list.into_any_element()
    }

    fn category_row(
        &self,
        index: usize,
        category: &Category,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let expanded = self.expanded.contains(&index);
        let safety = match category.rule.safety {
            Safety::Safe => Tag::success().small().child("Safe"),
            Safety::Review => Tag::warning().small().child("Review"),
        };
        let skipped = (!category.skipped.is_empty()).then(|| {
            h_flex()
                .gap_1()
                .text_xs()
                .text_color(theme.warning)
                .child(Icon::new(IconName::TriangleAlert).xsmall())
                .child(format!(
                    "{} could not be read and {} skipped. Full Disk Access in System Settings lets Swab include them.",
                    plural(category.skipped.len(), "folder"),
                    if category.skipped.len() == 1 { "was" } else { "were" }
                ))
        });
        h_flex()
            .id(("category", index))
            .gap_3()
            .px_5()
            .py_3()
            .border_b_1()
            .border_color(theme.border)
            .items_start()
            .cursor_pointer()
            .hover(|style| style.bg(theme.muted))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.expanded.remove(&index) {
                    this.expanded.insert(index);
                }
                cx.notify();
            }))
            .child(
                Icon::new(if expanded {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .small()
                .text_color(theme.muted_foreground)
                .mt(px(3.)),
            )
            .child(
                Checkbox::new(("category-tick", index))
                    .checked(category.ticked() == Some(true))
                    .disabled(category.items.is_empty())
                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                        cx.stop_propagation();
                        this.toggle_category(index, *checked, cx)
                    })),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().font_medium().child(category.rule.name))
                            .child(safety)
                            .when(category.rule.action == Action::Trash, |row| {
                                row.child(Tag::secondary().small().child("To Trash"))
                            }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(category.rule.description),
                    )
                    .children(skipped),
            )
            .child(
                v_flex()
                    .flex_none()
                    .items_end()
                    .child(div().font_medium().child(format::bytes(category.size())))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(plural(category.items.len(), "item")),
                    ),
            )
    }

    fn footer(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = window;
        let theme = cx.theme();
        let (count, size) = self
            .scan
            .as_ref()
            .map_or((0, 0), |scan| (scan.selected_count(), scan.selected_size()));
        h_flex()
            .justify_between()
            .px_5()
            .py_3()
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .id("selected-total")
                    .text_sm()
                    .child(selected_text(count, size)),
            )
            .child(
                Button::new("clean")
                    .primary()
                    .label("Clean Up…")
                    .loading(self.busy == Some(Busy::Cleaning))
                    .disabled(count == 0 || self.busy.is_some())
                    .on_click(cx.listener(|this, _, window, cx| this.confirm_clean(window, cx))),
            )
    }
}

impl Render for Swab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(TitleBar::new().child(div().text_sm().font_medium().child("Swab")))
            .child(self.header(cx))
            .child(self.body(cx))
            .child(self.footer(window, cx))
    }
}

/// `~/Library/Caches/…` rather than the full path.
fn shown_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

pub(crate) fn selected_text(count: usize, size: u64) -> String {
    if count == 0 {
        "Nothing selected".into()
    } else {
        format!(
            "{} selected · {}",
            plural(count, "item"),
            format::bytes(size)
        )
    }
}

/// What the confirmation says will happen.
pub(crate) fn cleanup_summary(deleted: usize, trashed: usize) -> String {
    let mut parts = Vec::new();
    if deleted > 0 {
        parts.push(format!(
            "{} will be deleted permanently and cannot be recovered.",
            plural(deleted, "item")
        ));
    }
    if trashed > 0 {
        parts.push(format!(
            "{} will be moved to the Trash.",
            plural(trashed, "item")
        ));
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use gpui_kit::{TestAppContext, VisualTestContext};
    use swab_core::catalog::{Action, Mode, Rule, Safety};
    use swab_core::{Category, Item, Scan};

    use super::*;

    fn category(safety: Safety, action: Action, sizes: &[u64]) -> Category {
        Category {
            rule: Rule {
                id: "t",
                name: "Test",
                description: "",
                safety,
                action,
                mode: Mode::Children,
                roots: vec![PathBuf::from("/nowhere")],
                exclude: &[],
                filter: None,
            },
            items: sizes
                .iter()
                .enumerate()
                .map(|(i, &size)| Item {
                    path: PathBuf::from(format!("/nowhere/{i}")),
                    size,
                    modified: None,
                    selected: safety == Safety::Safe,
                })
                .collect(),
            skipped: vec![],
        }
    }

    #[gpui_kit::test]
    fn ticks_change_the_selected_total(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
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
                let scan = view.scan.as_ref().unwrap();
                selected_text(scan.selected_count(), scan.selected_size())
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
        // The window still draws with everything expanded.
        view.update(cx, |view, cx| {
            view.expanded.extend([0, 1]);
            cx.notify();
        });
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn cleaning_removes_the_ticked_items_and_says_what_was_freed(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        // Only Safe rules find something here, so nothing goes to the real Trash.
        let home = tempfile::tempdir().unwrap();
        let caches = home.path().join("Library/Caches");
        let logs = home.path().join("Library/Logs");
        for file in [caches.join("app/blob"), logs.join("app.log")] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, vec![1u8; 50_000]).unwrap();
        }
        let home_path = home.path().to_path_buf();
        let window = cx.add_window(move |window, cx| Swab::new(Some(home_path), true, window, cx));
        let view = window.root(cx).unwrap();
        let cx = &mut VisualTestContext::from_window(*window, cx);
        cx.run_until_parked();
        let ids = view.read_with(cx, |view, _| {
            let scan = view.scan.as_ref().expect("the scan finished");
            scan.categories
                .iter()
                .map(|c| c.rule.id)
                .collect::<Vec<_>>()
        });
        assert_eq!(ids, ["app-caches", "logs"]);

        view.update(cx, |view, cx| view.clean(cx));
        cx.run_until_parked();
        assert!(!caches.join("app").exists());
        assert!(!logs.join("app.log").exists());
        assert!(caches.exists() && logs.exists(), "the rules' folders stay");
        view.read_with(cx, |view, _| {
            let note = view.note.clone().unwrap_or_default();
            assert!(
                note.starts_with("Freed ") && !note.contains("could not"),
                "{note}"
            );
            assert!(view.busy.is_none());
            assert!(
                view.scan.as_ref().unwrap().categories.is_empty(),
                "the rescan found nothing left"
            );
        });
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
}
