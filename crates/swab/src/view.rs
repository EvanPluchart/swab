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
    AnyElement, AppContext as _, Context, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, Window, div, px,
};
use swab_core::catalog::{self, Action, Safety};
use swab_core::disk::{self, Space};
use swab_core::format;
use swab_core::{Category, Scan};

/// Rows shown under an expanded category; the rest is counted.
// ponytail: a plain list, a virtual list if a category ever holds thousands of items.
const MAX_ROWS: usize = 200;

/// Where macOS lists the apps that have Full Disk Access.
const FULL_DISK_ACCESS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";

/// How the window starts; the defaults are a plain launch. `scripts/capture.sh` sets the rest.
#[derive(Clone, Debug)]
pub struct Startup {
    pub scan: bool,
    /// The id of a rule whose category opens expanded once scanned.
    pub expand: Option<String>,
    /// Follow the system's light or dark appearance (off when one is pinned for a capture).
    pub follow_system: bool,
    /// Open the confirmation once scanned, in a run that cannot clean (for its capture).
    pub preview_confirmation: bool,
}

impl Default for Startup {
    fn default() -> Self {
        Self {
            scan: false,
            expand: None,
            follow_system: true,
            preview_confirmation: false,
        }
    }
}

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
    expand: Option<String>,
    /// Set by [`Startup::preview_confirmation`]: [`Swab::clean`] does nothing.
    preview_only: bool,
    /// The confirmation waits for the scan, then opens once.
    confirm_when_scanned: bool,
    _appearance: Option<Subscription>,
}

impl Swab {
    pub fn new(
        home: Option<PathBuf>,
        startup: Startup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let appearance = startup.follow_system.then(|| {
            cx.observe_window_appearance(window, |_, window, cx| {
                Theme::sync_system_appearance(Some(window), cx)
            })
        });
        let mut this = Self {
            home,
            space: disk::startup_disk().ok(),
            scan: None,
            expanded: HashSet::new(),
            busy: None,
            note: None,
            task: None,
            expand: startup.expand,
            preview_only: startup.preview_confirmation,
            confirm_when_scanned: startup.preview_confirmation,
            _appearance: appearance,
        };
        if startup.scan {
            this.start_scan(cx);
        }
        this
    }

    #[cfg(test)]
    pub fn with_scan(scan: Scan, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::new(None, Startup::default(), window, cx);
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
            timing("scan done");
            this.update(cx, |this, cx| {
                if let Some(id) = this.expand.take()
                    && let Some(index) = scan.categories.iter().position(|c| c.rule.id == id)
                {
                    this.expanded.insert(index);
                }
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
        // Cancel is the default: Return and Escape both close the dialog and clean nothing. Only a
        // click on "Clean Up" cleans.
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            alert
                .title(SharedString::from(format!("Clean up {total}?")))
                .description(SharedString::from(description.clone()))
                .on_ok(|_, _, _| true)
                .footer(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .justify_end()
                        .child(
                            div().debug_selector(|| "confirm-clean".into()).child(
                                Button::new("confirm-clean")
                                    .label("Clean Up")
                                    .with_variant(ButtonVariant::Danger)
                                    .outline()
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        this.update(cx, |this, cx| this.clean(cx)).ok();
                                    }),
                            ),
                        )
                        .child(
                            Button::new("cancel-clean")
                                .label("Cancel")
                                .primary()
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        ),
                )
        });
    }

    fn clean(&mut self, cx: &mut Context<Self>) {
        // A preview run (the confirmation's capture) never cleans, whatever is clicked or typed.
        if self.preview_only {
            self.note = Some("Preview: nothing was cleaned.".into());
            cx.notify();
            return;
        }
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

    fn open_full_disk_access(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = std::process::Command::new("open")
            .arg(FULL_DISK_ACCESS)
            .spawn()
        {
            self.note = Some(format!("System Settings did not open: {error}.").into());
            cx.notify();
        }
    }

    /// An empty box ticks everything; a mixed or ticked one unticks everything.
    fn click_category_tick(&mut self, index: usize, cx: &mut Context<Self>) {
        let ticked = self
            .scan
            .as_ref()
            .and_then(|scan| scan.categories.get(index))
            .map(Category::ticked);
        if let Some(state) = ticked {
            self.toggle_category(index, state == Some(false), cx);
        }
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
                            .when(item.manual, |row| {
                                row.child(badge(
                                    "Reinstalled by hand if removed",
                                    theme.warning,
                                    theme.foreground,
                                ))
                            })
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
            Safety::Safe => badge("Safe", theme.success, theme.foreground),
            Safety::Review => badge("Review", theme.warning, theme.foreground),
        };
        let skipped = (!category.skipped.is_empty()).then(|| {
            let count = category.skipped.len();
            v_flex()
                .gap_1()
                .items_start()
                .text_xs()
                .child(
                    h_flex()
                        .gap_2()
                        .items_start()
                        .child(
                            Icon::new(IconName::TriangleAlert)
                                .xsmall()
                                .flex_none()
                                .text_color(theme.warning),
                        )
                        .child(div().flex_1().min_w_0().child(format!(
                            "{} could not be read and {} skipped. Give Swab Full Disk Access, then quit and reopen it.",
                            plural(count, "folder"),
                            if count == 1 { "was" } else { "were" }
                        ))),
                )
                .child(
                    Button::new(("full-disk-access", index))
                        .xsmall()
                        .outline()
                        .label("Open Privacy Settings")
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.open_full_disk_access(cx);
                        })),
                )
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
                tick_box(index, category.ticked(), category.items.is_empty(), cx).on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.click_category_tick(index, cx)
                    }),
                ),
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
                    .child(div().text_xs().text_color(theme.muted_foreground).child(
                        match category.ticked() {
                            None => format!(
                                "{} of {} ticked",
                                category.items.iter().filter(|item| item.selected).count(),
                                category.items.len()
                            ),
                            _ => plural(category.items.len(), "item"),
                        },
                    )),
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
        timing("first frame");
        if self.confirm_when_scanned && self.scan.is_some() && self.busy.is_none() {
            self.confirm_when_scanned = false;
            let this = cx.entity();
            window.defer(cx, move |window, cx| {
                this.update(cx, |this, cx| this.confirm_clean(window, cx))
            });
        }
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

/// A category's tick box with three states, drawn here since the kit's checkbox has no mixed one:
/// empty (`Some(false)`), a dash (`None`, some items ticked) and a tick (`Some(true)`).
fn tick_box(
    index: usize,
    state: Option<bool>,
    disabled: bool,
    cx: &Context<Swab>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let theme = cx.theme();
    let (mark, name) = match state {
        Some(true) => (Some(IconName::Check), "ticked"),
        None => (Some(IconName::Minus), "mixed"),
        Some(false) => (None, "empty"),
    };
    let filled = mark.is_some();
    div()
        .id(("category-tick", index))
        .debug_selector(move || format!("category-tick-{index}"))
        .flex_none()
        .mt(px(2.))
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(if filled { theme.primary } else { theme.input })
        .when(filled, |this| this.bg(theme.primary))
        .when(disabled, |this| this.opacity(0.5))
        .cursor_pointer()
        .children(mark.map(|mark| {
            div()
                .debug_selector(move || format!("category-tick-{index}-{name}"))
                .child(
                    Icon::new(mark)
                        .xsmall()
                        .text_color(theme.primary_foreground),
                )
        }))
}

/// A small label tinted with `color`, its text in `text` so it reads in both themes.
fn badge(label: &'static str, color: Hsla, text: Hsla) -> impl IntoElement {
    div()
        .flex_none()
        .px_1p5()
        .rounded_sm()
        .text_xs()
        .bg(color.opacity(0.18))
        .border_1()
        .border_color(color.opacity(0.6))
        .text_color(text)
        .child(label)
}

/// With `SWAB_TIMING=1`, prints once per label how long after the start it happened.
fn timing(label: &'static str) {
    use std::sync::Mutex;
    static SEEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    if std::env::var_os("SWAB_TIMING").is_none() {
        return;
    }
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.contains(&label) {
        seen.push(label);
        let ms = crate::STARTED
            .get()
            .map_or(0, |start| start.elapsed().as_millis());
        eprintln!("swab timing: {label} after {ms} ms");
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
                manual: &[],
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
                    manual: false,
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
        let window = cx.add_window(move |window, cx| {
            Swab::new(
                Some(home_path),
                Startup {
                    scan: true,
                    ..Startup::default()
                },
                window,
                cx,
            )
        });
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

    #[gpui_kit::test]
    fn a_click_on_a_category_tick_does_not_expand_it(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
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
                view.scan.as_ref().unwrap().categories[0].ticked(),
                Some(true),
                "the click ticked it"
            );
            assert!(view.expanded.is_empty(), "the click did not expand the row");
        });
        // A click on the row itself, beside the tick, expands it.
        cx.simulate_click(
            tick.center() + gpui_kit::point(gpui_kit::px(200.), gpui_kit::px(0.)),
            gpui_kit::Modifiers::none(),
        );
        cx.run_until_parked();
        view.read_with(cx, |view, _| assert!(view.expanded.contains(&0)));
    }

    /// Which mark the category's tick box draws: "ticked", "mixed" or "empty".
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
        cx.update(gpui_kit::init);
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
        let ticked = |cx: &mut VisualTestContext| {
            view.read_with(cx, |view, _| {
                view.scan.as_ref().unwrap().categories[0].ticked()
            })
        };
        assert_eq!(drawn_mark(cx), "ticked");

        // Some ticked: a dash, never an empty box.
        view.update(cx, |view, cx| view.toggle_item(0, 1, false, cx));
        assert_eq!(ticked(cx), None);
        assert_eq!(drawn_mark(cx), "mixed");

        // A click on the dash unticks everything.
        let center = cx.debug_bounds("category-tick-0").unwrap().center();
        cx.simulate_click(center, gpui_kit::Modifiers::none());
        assert_eq!(ticked(cx), Some(false));
        assert_eq!(drawn_mark(cx), "empty");

        // A click on the empty box ticks everything.
        cx.simulate_click(center, gpui_kit::Modifiers::none());
        assert_eq!(ticked(cx), Some(true));
        assert_eq!(drawn_mark(cx), "ticked");
        view.read_with(cx, |view, _| assert!(view.expanded.is_empty()));
    }

    /// The window as the app opens it, with the kit's root (dialogs need it).
    fn open_with_root(
        cx: &mut TestAppContext,
        home: PathBuf,
        startup: Startup,
    ) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<Swab>) {
        cx.update(|cx| {
            let options = gpui_kit::WindowOptions {
                window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds {
                    origin: gpui_kit::Point::default(),
                    size: gpui_kit::size(px(760.), px(800.)),
                })),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| Swab::new(Some(home), startup, window, cx))
            })
            .unwrap()
        })
    }

    /// A temporary home with a cache and a log, both under Safe rules: nothing goes to the real Trash.
    fn home_with_two_files() -> (tempfile::TempDir, Vec<PathBuf>) {
        let home = tempfile::tempdir().unwrap();
        let files = vec![
            home.path().join("Library/Caches/app/blob"),
            home.path().join("Library/Logs/app.log"),
        ];
        for file in &files {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, vec![1u8; 50_000]).unwrap();
        }
        (home, files)
    }

    #[gpui_kit::test]
    fn return_cancels_the_confirmation_and_only_the_button_cleans(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (home, files) = home_with_two_files();
        let startup = Startup {
            scan: true,
            ..Startup::default()
        };
        let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
        let cx = &mut VisualTestContext::from_window(window, cx);
        cx.run_until_parked();
        let open = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| view.update(cx, |view, cx| view.confirm_clean(window, cx)));
            cx.run_until_parked();
            assert!(cx.update(|window, cx| window.has_active_dialog(cx)));
        };

        open(cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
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
        cx.run_until_parked();
        assert!(
            files.iter().all(|file| file.exists()),
            "Escape cleaned nothing"
        );

        open(cx);
        let button = cx
            .debug_bounds("confirm-clean")
            .expect("the Clean Up button is drawn");
        cx.simulate_click(button.center(), gpui_kit::Modifiers::none());
        cx.run_until_parked();
        assert!(
            files.iter().all(|file| !file.exists()),
            "the button cleaned"
        );
        view.read_with(cx, |view, _| {
            assert!(
                view.note
                    .as_ref()
                    .is_some_and(|note| note.starts_with("Freed "))
            );
        });
    }

    #[gpui_kit::test]
    fn a_preview_opens_the_confirmation_and_cannot_clean(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (home, files) = home_with_two_files();
        let startup = Startup {
            scan: true,
            preview_confirmation: true,
            ..Startup::default()
        };
        let (window, view) = open_with_root(cx, home.path().to_path_buf(), startup);
        let cx = &mut VisualTestContext::from_window(window, cx);
        cx.run_until_parked();
        assert!(
            cx.update(|window, cx| window.has_active_dialog(cx)),
            "it opened by itself"
        );
        let button = cx
            .debug_bounds("confirm-clean")
            .expect("the Clean Up button is drawn");
        cx.simulate_click(button.center(), gpui_kit::Modifiers::none());
        cx.run_until_parked();
        assert!(
            files.iter().all(|file| file.exists()),
            "a preview never cleans"
        );
        view.read_with(cx, |view, _| {
            assert_eq!(view.note.as_deref(), Some("Preview: nothing was cleaned."));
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
