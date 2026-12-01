use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, Theme,
    WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, AnyWindowHandle, App, AppContext as _, Context,
    ElementId, FocusHandle, Focusable, Global, Hsla, Image, ImageFormat, InteractiveElement as _,
    IntoElement, KeyBinding, ListAlignment, ListState, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, WeakEntity, Window, div, img,
    list, px, relative,
};
use swab_core::catalog::{self, Action, Rule, Safety};
use swab_core::clean::{Progress as CleanProgress, clean_with, system_effects};
use swab_core::disk::{self, Space};
use swab_core::scan::{Event, THREADS, scan_with};
use swab_core::{Category, Item, Running, Scan, format};

use crate::apps;
use crate::brand;
use crate::gauges;

const FULL_DISK_ACCESS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";
const CONTEXT: &str = "Swab";
const POLL: Duration = Duration::from_millis(80);
const SAMPLE_EVERY: Duration = Duration::from_secs(2);
const RESCAN_AFTER: Duration = Duration::from_secs(5 * 60);

gpui_kit::actions!(
    swab,
    [
        Next, Previous, Toggle, Expand, Collapse, Rescan, CleanUp, Dismiss, Quit,
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("down", Next, Some(CONTEXT)),
        KeyBinding::new("up", Previous, Some(CONTEXT)),
        KeyBinding::new("space", Toggle, Some(CONTEXT)),
        KeyBinding::new("right", Expand, Some(CONTEXT)),
        KeyBinding::new("enter", Expand, Some(CONTEXT)),
        KeyBinding::new("left", Collapse, Some(CONTEXT)),
        KeyBinding::new("cmd-r", Rescan, Some(CONTEXT)),
        KeyBinding::new("cmd-backspace", CleanUp, None),
        KeyBinding::new("escape", Dismiss, Some(CONTEXT)),
        KeyBinding::new("cmd-q", Quit, None),
    ]);

    cx.on_action(|_: &CleanUp, cx| clean_up_key(cx));
    cx.on_action(|_: &Quit, cx| cx.quit());
}

struct Main {
    view: WeakEntity<Swab>,
    window: AnyWindowHandle,
}

impl Global for Main {}

fn clean_up_key(cx: &mut App) {
    let Some(main) = cx.try_global::<Main>() else {
        return;
    };

    let (view, window) = (main.view.clone(), main.window);
    cx.defer(move |cx| {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |this, cx| {
                    let is_confirming = this.confirming && window.has_active_dialog(cx);
                    if is_confirming {
                        window.close_dialog(cx);
                        this.confirming = false;
                        this.clean(cx);
                    } else {
                        this.confirm_clean(window, cx);
                    }
                })
                .ok();
            })
            .ok();
    });
}

#[derive(Clone, Debug)]
pub struct Startup {
    pub scan: bool,
    pub expand: Option<String>,
    pub follow_system: bool,
    pub preview_confirmation: bool,
    #[cfg(feature = "capture")]
    pub demo_clean: bool,
    #[cfg(feature = "capture")]
    pub demo_slow: Option<Duration>,
    pub running: Option<Running>,
    pub updater: Option<Arc<crate::update::Updater>>,
    pub panel: bool,
    pub gauges: bool,
    pub pinned: bool,
    #[cfg(feature = "capture")]
    pub demo_gauges: bool,
}

impl Default for Startup {
    fn default() -> Self {
        Self {
            scan: true,
            expand: None,
            follow_system: true,
            preview_confirmation: false,
            #[cfg(feature = "capture")]
            demo_clean: false,
            #[cfg(feature = "capture")]
            demo_slow: None,
            running: None,
            updater: None,
            panel: false,
            gauges: false,
            pinned: false,
            #[cfg(feature = "capture")]
            demo_gauges: false,
        }
    }
}

#[cfg(feature = "capture")]
pub fn demo_home_allowed(home: &Path) -> bool {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let home = real(home);

    home.starts_with(real(&std::env::temp_dir())) || home.starts_with("/private/tmp")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Row {
    Banner,
    Category(usize),
    Item(usize, usize),
    Empty,
    Busy,
}

#[derive(Default)]
struct Live {
    looking: Option<PathBuf>,
    arrived: Vec<Category>,
    running: Option<Running>,
    finished: bool,
}

struct Cleaning {
    stop: AtomicBool,
    total_bytes: u64,
    names: HashMap<PathBuf, String>,
    state: Mutex<CleanState>,
}

#[derive(Default)]
struct CleanState {
    done: usize,
    total: usize,
    freed: u64,
    path: Option<PathBuf>,
    report: Option<Report>,
}

#[derive(Clone, Debug, Default)]
struct Report {
    deleted_bytes: u64,
    trashed: usize,
    trashed_bytes: u64,
    failures: Vec<(String, String)>,
    cleaned: Vec<(&'static str, &'static str, usize, u64)>,
    open_apps: Vec<String>,
    open_bytes: u64,
    stopped: bool,
    free_before: Option<u64>,
    free_after: Option<u64>,
}

enum Phase {
    Scanning,
    Ready,
    Cleaning(Arc<Cleaning>),
    Done(Report),
}

#[derive(Clone)]
struct AppLook {
    name: String,
    icon: Option<Arc<Image>>,
}

#[derive(Clone, Copy)]
struct Colors {
    fg: Hsla,
    muted: Hsla,
    surface: Hsla,
    hover: Hsla,
    border: Hsla,
    primary: Hsla,
    warning: Hsla,
    caution: Hsla,
    danger: Hsla,
    ready: Hsla,
    track: Hsla,
}

impl Colors {
    fn of(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            surface: theme.background,
            hover: theme.muted,
            border: theme.border.opacity(0.6),
            primary: theme.primary,
            warning: theme.warning,
            caution: brand::caution(theme.is_dark()),
            danger: theme.danger,
            ready: brand::ready(theme.is_dark()),
            track: theme.muted,
        }
    }
}

pub struct Swab {
    home: Option<PathBuf>,
    space: Option<Space>,
    scan: Scan,
    phase: Phase,
    looking: Option<PathBuf>,
    scanned_at: Option<SystemTime>,
    running: Running,

    expanded: HashSet<usize>,
    explained: HashSet<usize>,
    place_shown: Option<(usize, usize)>,
    cursor: usize,
    keyboard_used: bool,
    list: ListState,
    rows: Vec<Row>,
    apps: HashMap<String, Option<AppLook>>,
    focus: FocusHandle,

    confirming: bool,
    banner_open: bool,
    banner_dismissed: bool,
    note: Option<SharedString>,

    startup: Startup,
    preview_only: bool,
    confirm_when_scanned: bool,
    task: Option<Task<()>>,
    _appearance: Option<Subscription>,
    _activation: Option<Subscription>,

    reading: Option<gauges::Reading>,
    sampler: Arc<Mutex<Option<gauges::Sampler>>>,
    sampling: Option<Task<()>>,
    busy_by: BusyBy,
    bundles: HashMap<PathBuf, Option<AppLook>>,
    mac_name: Option<String>,

    update: updates::UpdateState,
    update_checked_at: Option<std::time::Instant>,
    update_task: Option<Task<()>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BusyBy {
    Memory,
    Cpu,
}

impl Focusable for Swab {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Swab {
    pub fn new(
        home: Option<PathBuf>,
        startup: Startup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let mut this = Self {
            home,
            space: disk::startup_disk().ok(),
            scan: Scan::default(),
            phase: Phase::Ready,
            looking: None,
            scanned_at: None,
            running: Running::default(),

            expanded: HashSet::new(),
            explained: HashSet::new(),
            place_shown: None,
            cursor: 0,
            keyboard_used: false,
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            rows: Vec::new(),
            apps: HashMap::new(),
            focus,

            confirming: false,
            banner_open: false,
            banner_dismissed: false,
            note: None,

            preview_only: startup.preview_confirmation,
            confirm_when_scanned: startup.preview_confirmation,
            startup,
            task: None,
            _appearance: None,
            _activation: None,

            reading: None,
            sampler: Arc::new(Mutex::new(None)),
            sampling: None,
            busy_by: BusyBy::Memory,
            bundles: HashMap::new(),
            mac_name: apps::mac_name(),

            update: updates::UpdateState::default(),
            update_checked_at: None,
            update_task: None,
        };

        if this.startup.scan {
            this.start_scan(cx);
        }
        this.attach(window, cx);

        this
    }

    pub fn attach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity().downgrade();
        cx.set_global(Main {
            view,
            window: window.window_handle(),
        });
        window.focus(&self.focus, cx);

        self._appearance = self.startup.follow_system.then(|| {
            cx.observe_window_appearance(window, |_, window, cx| {
                Theme::sync_system_appearance(Some(window), cx);
                brand::apply(cx);
            })
        });

        let closes_on_losing_focus = self.startup.panel && !self.startup.pinned;
        self._activation = closes_on_losing_focus.then(|| {
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.dismiss_panel(cx);
                }
            })
        });

        if self.startup.gauges {
            self.start_sampling(cx);
        }

        let stale = self.scanned_at.is_some_and(|at| {
            SystemTime::now()
                .duration_since(at)
                .is_ok_and(|age| age > RESCAN_AFTER)
        });
        let is_idle = matches!(self.phase, Phase::Ready | Phase::Done(_));
        if stale && is_idle {
            self.start_scan(cx);
        }

        self.check_for_update_if_due(cx);
    }

    pub fn detach(&mut self) {
        self.sampling = None;
        self._activation = None;
        self._appearance = None;
    }

    fn dismiss_panel(&mut self, cx: &mut Context<Self>) {
        let is_cleaning = matches!(self.phase, Phase::Cleaning(_));
        if !self.startup.panel || self.confirming || is_cleaning {
            return;
        }

        cx.defer(crate::panel::close);
    }

    fn dismiss(&mut self, _: &Dismiss, _: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_panel(cx);
    }

    fn start_sampling(&mut self, cx: &mut Context<Self>) {
        #[cfg(feature = "capture")]
        if self.startup.demo_gauges {
            self.mac_name = Some("MacBook Pro".into());
            self.reading = Some(gauges::demo());
            self.rows_changed();
            self.resolve_bundles(cx);
            return;
        }

        let sampler = self.sampler.clone();
        self.sampling = Some(cx.spawn(async move |this, cx| {
            loop {
                let shared = sampler.clone();
                let reading = cx
                    .background_spawn(async move {
                        let mut sampler = lock(&shared);
                        sampler.get_or_insert_with(gauges::Sampler::new).sample()
                    })
                    .await;

                let alive = this.update(cx, |this, cx| {
                    let first = this.reading.is_none();
                    this.reading = Some(reading);
                    if first {
                        this.rows_changed();
                    }
                    this.resolve_bundles(cx);
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }

                cx.background_executor().timer(SAMPLE_EVERY).await;
            }
        }));
    }

    fn resolve_bundles(&mut self, cx: &mut Context<Self>) {
        let Some(reading) = &self.reading else { return };

        let missing: Vec<PathBuf> = reading
            .by_memory
            .iter()
            .chain(&reading.by_cpu)
            .map(|app| app.bundle.clone())
            .filter(|bundle| !self.bundles.contains_key(bundle))
            .collect();
        if missing.is_empty() {
            return;
        }

        for bundle in &missing {
            self.bundles.insert(bundle.clone(), None);
        }

        let work = cx.background_spawn(async move {
            missing
                .into_iter()
                .map(|bundle| (apps::resolve_path(&bundle), bundle))
                .collect::<Vec<_>>()
        });

        cx.spawn(async move |this, cx| {
            let found = work.await;
            this.update(cx, |this, cx| {
                for (app, bundle) in found {
                    this.bundles.insert(bundle, app.map(look));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    #[cfg(test)]
    pub fn with_scan(scan: Scan, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let startup = Startup {
            scan: false,
            ..Startup::default()
        };

        let mut this = Self::new(None, startup, window, cx);
        this.scan = scan;
        this.scanned_at = Some(SystemTime::now());
        this.rows_changed();

        this
    }

    fn start_scan(&mut self, cx: &mut Context<Self>) {
        let Some(home) = self.home.clone() else {
            self.note = Some(
                "Swab can't tell where your home folder is. Quit Swab and open it again from Finder."
                    .into(),
            );
            return;
        };

        self.phase = Phase::Scanning;
        self.scan = Scan::default();
        self.expanded.clear();
        self.explained.clear();
        self.place_shown = None;
        self.cursor = 0;
        self.looking = None;
        self.rows_changed();

        let live = Arc::new(Mutex::new(Live::default()));
        let running = self.startup.running.clone();
        #[cfg(feature = "capture")]
        let slow = self.startup.demo_slow.filter(|_| !self.startup.demo_clean);
        #[cfg(not(feature = "capture"))]
        let slow: Option<Duration> = None;

        let shared = live.clone();
        let work = cx.background_spawn(async move {
            let running = running.unwrap_or_else(apps::running);
            lock(&shared).running = Some(running);

            scan_with(catalog::for_this_platform(&home), THREADS, &|event| {
                let looking = matches!(event, Event::Looking(_));
                {
                    let mut live = lock(&shared);
                    match event {
                        Event::Looking(path) => live.looking = Some(path.to_path_buf()),
                        Event::Category(category) => live.arrived.push(category.clone()),
                    }
                }

                if let (Some(slow), true) = (slow, looking) {
                    std::thread::sleep(slow);
                }
            });
            lock(&shared).finished = true;

            disk::startup_disk().ok()
        });

        self.task = Some(cx.spawn(async move |this, cx| {
            let mut work = Some(work);
            loop {
                cx.background_executor().timer(POLL).await;

                let finished = lock(&live).finished;
                let space = if finished {
                    match work.take() {
                        Some(work) => work.await,
                        None => None,
                    }
                } else {
                    None
                };

                let alive = this.update(cx, |this, cx| {
                    this.take_live(&live);
                    if finished {
                        this.space = space.or(this.space);
                        this.scan_finished(cx);
                    }
                    cx.notify();
                });
                if alive.is_err() || finished {
                    break;
                }
            }
        }));

        cx.notify();
    }

    fn take_live(&mut self, live: &Mutex<Live>) {
        let mut live = lock(live);
        if let Some(running) = live.running.take() {
            self.running = running;
        }
        self.looking = live.looking.clone();

        if live.arrived.is_empty() {
            return;
        }

        let mut arrived = Scan {
            categories: std::mem::take(&mut live.arrived),
        };
        drop(live);

        arrived.mark_in_use(&self.running);
        self.scan.categories.extend(arrived.categories);
        self.rows_changed();
    }

    fn scan_finished(&mut self, cx: &mut Context<Self>) {
        timing("scan done");
        self.phase = Phase::Ready;
        self.looking = None;
        self.scanned_at = Some(SystemTime::now());

        if let Some(id) = self.startup.expand.take()
            && let Some(index) = self
                .scan
                .categories
                .iter()
                .position(|category| category.rule.id == id)
        {
            self.expanded.insert(index);
            self.rows_changed();
        }
        self.rows_changed();
        self.resolve_apps(cx);

        #[cfg(feature = "capture")]
        if self.startup.demo_clean {
            self.startup.demo_clean = false;
            if self.home.as_deref().is_some_and(demo_home_allowed) {
                self.clean(cx);
            }
        }
    }

    fn resolve_apps(&mut self, cx: &mut Context<Self>) {
        let per_app_items = self
            .scan
            .categories
            .iter()
            .filter(|category| category.rule.per_app)
            .flat_map(|category| category.items.iter());
        let ids: Vec<String> = per_app_items
            .filter_map(|item| item.path.file_name()?.to_str().map(String::from))
            .filter(|id| !self.apps.contains_key(id))
            .collect();
        if ids.is_empty() {
            return;
        }

        let work = cx.background_spawn(async move {
            ids.into_iter()
                .map(|id| (apps::resolve(&id), id))
                .collect::<Vec<_>>()
        });

        cx.spawn(async move |this, cx| {
            let found = work.await;
            this.update(cx, |this, cx| {
                for (app, id) in found {
                    this.apps.insert(id, app.map(look));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn rows(&self) -> &[Row] {
        &self.rows
    }

    fn build_rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();

        if self.banner_shows() {
            rows.push(Row::Banner);
        }

        for (index, category) in self.scan.categories.iter().enumerate() {
            rows.push(Row::Category(index));
            if self.expanded.contains(&index) {
                rows.extend((0..category.items.len()).map(|item| Row::Item(index, item)));
            }
        }

        let found_nothing = self.scan.categories.is_empty() && matches!(self.phase, Phase::Ready);
        if found_nothing {
            rows.push(Row::Empty);
        }

        if self.startup.gauges && self.reading.is_some() {
            rows.push(Row::Busy);
        }

        rows
    }

    fn banner_shows(&self) -> bool {
        matches!(self.phase, Phase::Ready)
            && !self.banner_dismissed
            && self.scan.skipped().next().is_some()
    }

    fn rows_changed(&mut self) {
        let top = self.list.logical_scroll_top();
        self.rows = self.build_rows();

        let count = self.rows.len();
        self.list.reset(count);
        self.list.scroll_to(top);
        self.cursor = self.cursor.min(count.saturating_sub(1));
    }

    fn click_category_tick(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(category) = self.scan.categories.get(index) {
            let tick = category.ticked() == Some(false);
            self.toggle_category(index, tick, cx);
        }
    }

    fn toggle_category(&mut self, index: usize, selected: bool, cx: &mut Context<Self>) {
        if let Some(category) = self.scan.categories.get_mut(index) {
            category.set_all(selected);
            cx.notify();
        }
    }

    fn toggle_item(&mut self, index: usize, item: usize, selected: bool, cx: &mut Context<Self>) {
        let item = self
            .scan
            .categories
            .get_mut(index)
            .and_then(|category| category.items.get_mut(item));

        if let Some(item) = item.filter(|item| !item.in_use) {
            item.selected = selected;
            cx.notify();
        }
    }

    fn toggle_expanded(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.expanded.remove(&index) {
            self.expanded.insert(index);
        }

        if self
            .place_shown
            .is_some_and(|(category, _)| category == index)
        {
            self.place_shown = None;
        }

        self.rows_changed();
        cx.notify();
    }

    fn toggle_info(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.explained.remove(&index) {
            self.explained.insert(index);
        }

        self.rows_changed();
        cx.notify();
    }

    fn toggle_details(&mut self, index: usize, item: usize, cx: &mut Context<Self>) {
        self.place_shown = if self.place_shown == Some((index, item)) {
            None
        } else {
            Some((index, item))
        };

        self.rows_changed();
        cx.notify();
    }

    fn row_index(&self, row: Row) -> usize {
        self.rows()
            .iter()
            .position(|candidate| *candidate == row)
            .unwrap_or(0)
    }

    fn move_cursor(&mut self, by: isize, cx: &mut Context<Self>) {
        let count = self.rows().len();
        if count == 0 {
            return;
        }

        self.keyboard_used = true;
        let movable = |row: Option<&Row>| matches!(row, Some(Row::Category(_) | Row::Item(..)));
        let mut cursor = self.cursor;
        loop {
            let next = cursor.saturating_add_signed(by).min(count - 1);
            if next == cursor {
                break;
            }

            cursor = next;
            if movable(self.rows.get(cursor)) {
                self.cursor = cursor;
                break;
            }
        }

        self.list.scroll_to_reveal_item(self.cursor);
        cx.notify();
    }

    fn next(&mut self, _: &Next, _: &mut Window, cx: &mut Context<Self>) {
        self.move_cursor(1, cx);
    }

    fn previous(&mut self, _: &Previous, _: &mut Window, cx: &mut Context<Self>) {
        self.move_cursor(-1, cx);
    }

    fn toggle(&mut self, _: &Toggle, _: &mut Window, cx: &mut Context<Self>) {
        self.keyboard_used = true;
        match self.rows().get(self.cursor).copied() {
            Some(Row::Category(index)) => self.click_category_tick(index, cx),
            Some(Row::Item(index, item)) => {
                let selected = self.scan.categories[index].items[item].selected;
                self.toggle_item(index, item, !selected, cx);
            }
            Some(Row::Banner | Row::Empty | Row::Busy) | None => {}
        }
    }

    fn expand(&mut self, _: &Expand, _: &mut Window, cx: &mut Context<Self>) {
        self.keyboard_used = true;
        match self.rows().get(self.cursor).copied() {
            Some(Row::Category(index)) => self.toggle_expanded(index, cx),
            Some(Row::Item(index, item)) => self.toggle_details(index, item, cx),
            Some(Row::Banner | Row::Empty | Row::Busy) | None => {}
        }
    }

    fn collapse(&mut self, _: &Collapse, _: &mut Window, cx: &mut Context<Self>) {
        self.keyboard_used = true;
        let index = match self.rows().get(self.cursor).copied() {
            Some(Row::Category(index)) | Some(Row::Item(index, _)) => index,
            Some(Row::Banner | Row::Empty | Row::Busy) => return,
            None => return,
        };

        if self.expanded.contains(&index) {
            self.toggle_expanded(index, cx);
        }

        self.cursor = self.row_index(Row::Category(index));
        self.list.scroll_to_reveal_item(self.cursor);
        cx.notify();
    }

    fn rescan(&mut self, _: &Rescan, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.phase, Phase::Ready | Phase::Done(_)) {
            self.start_scan(cx);
        }
    }

    fn confirm_clean(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let has_something_to_clean =
            matches!(self.phase, Phase::Ready) && self.scan.selected_count() > 0;
        if !has_something_to_clean {
            return;
        }

        let total = format::bytes(self.scan.selected_size());
        let description = confirmation_text(&self.scan);

        let this = cx.entity().downgrade();
        self.confirming = true;
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            let cancelled = this.clone();
            let clean_up_button = div().debug_selector(|| "confirm-clean".into()).child(
                Button::new("confirm-clean")
                    .label("Clean Up  ⌘⌫")
                    .with_variant(ButtonVariant::Danger)
                    .outline()
                    .on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        this.update(cx, |this, cx| {
                            this.confirming = false;
                            this.clean(cx)
                        })
                        .ok();
                    }),
            );

            let cancel_button = Button::new("cancel-clean")
                .label("Cancel")
                .primary()
                .on_click(|_, window, cx| window.close_dialog(cx));

            alert
                .centered()
                .title(SharedString::from(format!("Clean up {total}?")))
                .description(SharedString::from(description.clone()))
                .on_ok(|_, _, _| true)
                .on_close(move |_, _, cx| {
                    cancelled.update(cx, |this, _| this.confirming = false).ok();
                })
                .footer(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .justify_end()
                        .child(clean_up_button)
                        .child(cancel_button),
                )
        });
    }

    fn clean(&mut self, cx: &mut Context<Self>) {
        if self.preview_only {
            self.note = Some("Preview: nothing was cleaned.".into());
            cx.notify();
            return;
        }

        let has_something_to_clean =
            matches!(self.phase, Phase::Ready) && self.scan.selected_count() > 0;
        if !has_something_to_clean {
            return;
        }

        let scan = self.scan.clone();
        let ticked_items = self.scan.categories.iter().flat_map(|category| {
            category
                .items
                .iter()
                .filter(|item| item.selected)
                .map(move |item| (category, item))
        });
        let names = ticked_items
            .map(|(category, item)| (item.path.clone(), self.item_name(category, item)))
            .collect();

        let (mut open_apps, mut open_bytes) = (Vec::new(), 0);
        for category in &self.scan.categories {
            for item in category.items.iter().filter(|item| item.in_use) {
                open_apps.push(self.item_name(category, item));
                open_bytes += item.size;
            }
        }

        let rule_names: HashMap<&'static str, &'static str> = self
            .scan
            .categories
            .iter()
            .map(|category| (category.rule.id, category.rule.name))
            .collect();

        let cleaning = Arc::new(Cleaning {
            stop: AtomicBool::new(false),
            total_bytes: scan.selected_size(),
            names,
            state: Mutex::default(),
        });
        self.phase = Phase::Cleaning(cleaning.clone());
        self.note = None;
        let free_before = disk::startup_disk().ok().map(|space| space.free);

        #[cfg(feature = "capture")]
        let slow = self.startup.demo_slow;
        #[cfg(not(feature = "capture"))]
        let slow: Option<Duration> = None;

        let shared = cleaning.clone();
        cx.background_spawn(async move {
            let mut report_progress = |progress: CleanProgress| {
                {
                    let mut state = lock(&shared.state);
                    state.done = progress.done;
                    state.total = progress.total;
                    state.freed = progress.freed;
                    state.path = Some(progress.path.to_path_buf());
                }

                if let Some(slow) = slow {
                    std::thread::sleep(slow);
                }
            };

            let outcome = clean_with(&scan, &system_effects(), &shared.stop, &mut report_progress);

            let failures = outcome
                .failures
                .iter()
                .map(|failure| (apps::readable_name(&failure.path), plain_why(failure.kind)))
                .collect();

            let cleaned = outcome
                .by_rule
                .iter()
                .map(|&(id, items, bytes)| {
                    (id, rule_names.get(id).copied().unwrap_or(id), items, bytes)
                })
                .collect();

            let report = Report {
                deleted_bytes: outcome.freed - outcome.trashed_bytes,
                trashed: outcome.trashed,
                trashed_bytes: outcome.trashed_bytes,
                failures,
                cleaned,
                open_apps,
                open_bytes,
                stopped: outcome.stopped,
                free_before,
                free_after: disk::startup_disk().ok().map(|space| space.free),
            };

            lock(&shared.state).report = Some(report);
        })
        .detach();

        self.task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;

                let report = lock(&cleaning.state).report.clone();
                let finished = report.is_some();
                let alive = this.update(cx, |this, cx| {
                    if let Some(report) = report {
                        this.space = disk::startup_disk().ok().or(this.space);
                        this.phase = Phase::Done(report);
                    }
                    cx.notify();
                });
                if alive.is_err() || finished {
                    break;
                }
            }
        }));

        cx.notify();
    }

    fn stop_cleaning(&mut self, cx: &mut Context<Self>) {
        if let Phase::Cleaning(cleaning) = &self.phase {
            cleaning.stop.store(true, Ordering::Relaxed);
            cx.notify();
        }
    }

    fn open_full_disk_access(&mut self, cx: &mut Context<Self>) {
        let opened = std::process::Command::new("open")
            .arg(FULL_DISK_ACCESS)
            .spawn();

        if opened.is_err() {
            self.note = Some(
                "System Settings didn't open. Open it from the Apple menu, then Privacy & Security › Full Disk Access."
                    .into(),
            );
            cx.notify();
        }
    }

    fn relaunch(&mut self, cx: &mut Context<Self>) {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };

        let app = exe
            .ancestors()
            .find(|path| path.extension().is_some_and(|extension| extension == "app"));
        let started = match app {
            Some(app) => std::process::Command::new("/bin/sh")
                .arg("-c")
                .arg("sleep 1; open -n \"$0\"")
                .arg(app)
                .spawn(),
            None => std::process::Command::new(&exe).spawn(),
        };

        match started {
            Ok(_) => cx.quit(),
            Err(_) => {
                self.note =
                    Some("Swab couldn't reopen itself. Quit it, then open it again.".into());
                cx.notify();
            }
        }
    }

    fn place_of(&self, path: &Path) -> Option<&'static str> {
        let home = self.home.as_deref()?;

        catalog::for_this_platform(home)
            .into_iter()
            .find(|rule| rule.roots.iter().any(|root| path.starts_with(root)))
            .map(|rule| rule.name)
    }

    fn item_name(&self, category: &Category, item: &Item) -> String {
        if let Some(label) = &item.label {
            return label.clone();
        }

        if category.rule.per_app
            && let Some(Some(look)) = self.app_look(item)
        {
            return look.name.clone();
        }

        apps::readable_name(&item.path)
    }

    fn app_look(&self, item: &Item) -> Option<&Option<AppLook>> {
        let id = item.path.file_name()?.to_str()?;

        self.apps.get(id)
    }

    fn header(&self, colors: Colors, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ready = self.scan.selected_size();
        let free_text = self
            .space
            .map_or("—".to_string(), |space| format::bytes(space.free));
        let (ready_text, ready_word) = match &self.phase {
            Phase::Done(report) => (format::bytes(report.deleted_bytes), "freed"),
            Phase::Cleaning(cleaning) => (format::bytes(cleaning.total_bytes), "to free"),
            Phase::Scanning if ready == 0 => ("…".to_string(), "can go"),
            _ => (format::bytes(ready), "can go"),
        };
        let settled = matches!(self.phase, Phase::Scanning | Phase::Ready);
        let ready_on_the_bar = if matches!(self.phase, Phase::Done(_)) {
            0
        } else {
            ready
        };

        let free_figure = h_flex()
            .items_end()
            .gap_1()
            .child(div().text_3xl().font_bold().child(free_text))
            .child(div().pb_1().text_color(colors.muted).child("free"));

        let ready_figure = h_flex()
            .id("ready-total")
            .items_end()
            .gap_1()
            .text_color(colors.ready)
            .child(div().text_xl().font_semibold().child(ready_text))
            .child(div().pb_0p5().child(ready_word));

        v_flex()
            .gap_3()
            .px_4()
            .pt_3()
            .pb_4()
            .child(
                h_flex()
                    .justify_between()
                    .items_end()
                    .child(free_figure)
                    .child(ready_figure),
            )
            .child(disk_bar(self.space, ready_on_the_bar, colors))
            .when(settled, |header| {
                header
                    .child(self.sentence(colors))
                    .child(self.primary_button(cx))
            })
    }

    fn sentence(&self, colors: Colors) -> impl IntoElement + use<> {
        let mut words: Vec<AnyElement> = Vec::new();
        let say = |words: &mut Vec<AnyElement>, text: &str, strong: bool| {
            for word in text.split(' ').filter(|word| !word.is_empty()) {
                words.push(
                    div()
                        .when(strong, |element| {
                            element.font_semibold().text_color(colors.fg)
                        })
                        .child(word.to_string())
                        .into_any_element(),
                );
            }
        };

        if let Phase::Scanning = self.phase {
            say(&mut words, "Looking for space you can free…", false);
            let place = self
                .looking
                .as_deref()
                .and_then(|path| self.place_of(path))
                .map(|name| format!("Looking in {name}"))
                .unwrap_or_default();

            return v_flex()
                .gap_0p5()
                .text_sm()
                .text_color(colors.muted)
                .child(h_flex().flex_wrap().gap_x_1().children(words))
                .child(
                    div()
                        .text_xs()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(place),
                );
        }

        let ready = self.scan.selected_size();
        if self.scan.categories.is_empty() {
            say(
                &mut words,
                "Nothing to clean up right now: your Mac is tidy.",
                false,
            );
        } else if ready == 0 {
            say(
                &mut words,
                "Nothing is ticked. Tick what you want to remove below.",
                false,
            );
        } else {
            let safe = self
                .scan
                .selected()
                .all(|(rule, _)| rule.safety == Safety::Safe);

            say(&mut words, "Swab can free", false);
            say(&mut words, &format::bytes(ready), true);
            say(
                &mut words,
                if safe {
                    "safely, mostly from"
                } else {
                    "mostly from"
                },
                false,
            );

            let heaviest = self.heaviest_ticked_categories();
            let count = heaviest.len();
            for (i, category) in heaviest.into_iter().enumerate() {
                let (icon, colour) = brand::category_icon(category.rule.id);
                let after = match count - i {
                    1 => ".",
                    2 => " and",
                    _ => ",",
                };

                let name = div()
                    .font_semibold()
                    .text_color(colors.fg)
                    .child(format!("{}{after}", category.rule.name));
                words.push(
                    h_flex()
                        .gap_1()
                        .child(tile(icon, colour, 16.))
                        .child(name)
                        .into_any_element(),
                );
            }

            if let Some(space) = self.space {
                say(&mut words, "You'll then have", false);
                let after = space.free + ready;
                let whole_units_look_the_same = format::bytes(after) == format::bytes(space.free);
                let shown = if whole_units_look_the_same {
                    format::bytes_precise(after)
                } else {
                    format::bytes(after)
                };
                say(&mut words, &shown, true);
                say(&mut words, "free.", false);
            }
        }

        v_flex().text_sm().text_color(colors.muted).child(
            h_flex()
                .id("sentence")
                .flex_wrap()
                .items_center()
                .gap_x_1()
                .gap_y_0p5()
                .children(words),
        )
    }

    fn heaviest_ticked_categories(&self) -> Vec<&Category> {
        let mut heaviest: Vec<&Category> = self
            .scan
            .categories
            .iter()
            .filter(|category| category.selected_size() > 0)
            .collect();
        heaviest.sort_by_key(|category| std::cmp::Reverse(category.selected_size()));
        heaviest.truncate(3);

        heaviest
    }

    fn primary_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ready = self.scan.selected_size();
        let scanning = matches!(self.phase, Phase::Scanning);
        let label = if scanning {
            "Scanning…".to_string()
        } else if ready == 0 {
            "Nothing to clean".to_string()
        } else {
            format!("Clean Up {}  ⌘⌫", format::bytes(ready))
        };
        let can_clean = ready > 0 && matches!(self.phase, Phase::Ready);

        Button::new("clean")
            .primary()
            .w_full()
            .label(label)
            .loading(scanning)
            .disabled(!can_clean)
            .on_click(cx.listener(|this, _, window, cx| this.confirm_clean(window, cx)))
    }

    fn access_banner(
        &self,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if !matches!(self.phase, Phase::Ready) || self.banner_dismissed {
            return None;
        }

        let hidden = self.scan.skipped().count();
        if hidden == 0 {
            return None;
        }

        let trash_hidden = self
            .scan
            .categories
            .iter()
            .any(|category| category.rule.id == "trash" && !category.skipped.is_empty());
        let what = if trash_hidden {
            format!("Can't see {}, the Trash included", plural(hidden, "place"))
        } else {
            format!("Can't see {}", plural(hidden, "place"))
        };
        let open = self.banner_open;

        let warning_icon = Icon::new(IconName::TriangleAlert)
            .xsmall()
            .flex_none()
            .text_color(colors.warning);

        let what_text = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .child(what);

        let how_button = Button::new("access-how")
            .xsmall()
            .ghost()
            .label(if open { "Hide" } else { "Let Swab see" })
            .on_click(cx.listener(|this, _, _, cx| {
                this.banner_open = !this.banner_open;
                this.rows_changed();
                cx.notify();
            }));

        let dismiss_button = div()
            .id("access-dismiss")
            .debug_selector(|| "access-dismiss".into())
            .flex_none()
            .cursor_pointer()
            .text_color(colors.muted)
            .child(Icon::new(IconName::Close).xsmall())
            .on_click(cx.listener(|this, _, _, cx| {
                this.banner_dismissed = true;
                this.rows_changed();
                cx.notify();
            }));

        let line = h_flex()
            .gap_2()
            .child(warning_icon)
            .child(what_text)
            .child(how_button)
            .child(dismiss_button);

        let steps = open.then(|| {
            let open_settings_button = Button::new("open-settings")
                .xsmall()
                .outline()
                .label("Open Settings")
                .on_click(cx.listener(|this, _, _, cx| this.open_full_disk_access(cx)));

            let relaunch_button = Button::new("relaunch")
                .xsmall()
                .ghost()
                .label("Relaunch Swab")
                .on_click(cx.listener(|this, _, _, cx| this.relaunch(cx)));

            v_flex()
                .debug_selector(|| "access-steps".into())
                .gap_2()
                .pl_5()
                .pb_1()
                .child(div().text_xs().text_color(colors.muted).child(
                    "macOS keeps some folders private. In System Settings, open Privacy & Security › Full Disk Access, turn on Swab, then relaunch it.",
                ))
                .child(
                    h_flex()
                        .gap_2()
                        .child(open_settings_button)
                        .child(relaunch_button),
                )
        });

        Some(
            v_flex()
                .id("access-banner")
                .debug_selector(|| "access-banner".into())
                .mx_3()
                .mb_2()
                .px_2p5()
                .py_1()
                .gap_1()
                .rounded_lg()
                .bg(colors.warning.opacity(0.08))
                .text_xs()
                .child(line)
                .children(steps),
        )
    }

    fn render_row(&mut self, ix: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let colors = Colors::of(cx);
        let focused = self.keyboard_used && self.cursor == ix;

        match self.rows().get(ix).copied() {
            Some(Row::Category(index)) => self
                .category_row(index, focused, colors, cx)
                .into_any_element(),
            Some(Row::Item(index, item)) => self
                .item_row(index, item, focused, colors, cx)
                .into_any_element(),
            Some(Row::Banner) => match self.access_banner(colors, cx) {
                Some(banner) => div().pt_1().child(banner).into_any_element(),
                None => div().into_any_element(),
            },
            Some(Row::Empty) => div()
                .p_6()
                .text_sm()
                .text_color(colors.muted)
                .child(
                    "Nothing found to clean. Scan again later, after using your Mac for a while.",
                )
                .into_any_element(),
            Some(Row::Busy) => match self.busy_apps(colors, cx) {
                Some(busy) => div().pt_2().child(busy).into_any_element(),
                None => div().into_any_element(),
            },
            None => div().into_any_element(),
        }
    }

    fn category_row(
        &self,
        index: usize,
        focused: bool,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let category = &self.scan.categories[index];
        let (icon, colour) = brand::category_icon(category.rule.id);
        let expanded = self.expanded.contains(&index);
        let largest = self
            .scan
            .categories
            .iter()
            .map(Category::size)
            .max()
            .unwrap_or(1)
            .max(1);

        let hidden_only = category.items.is_empty() && !category.skipped.is_empty();
        let facts = category_facts(category, hidden_only);
        let group: SharedString = format!("category-{index}").into();
        let info_open = self.explained.contains(&index);
        let outline = if focused {
            colors.primary.opacity(0.5)
        } else {
            gpui_kit::transparent_black()
        };

        let tick = tick_box(index, category.ticked(), category.items.is_empty(), cx).on_click(
            cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.click_category_tick(index, cx)
            }),
        );

        let name = div()
            .font_medium()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .child(category.rule.name);

        let info_button = div()
            .id(("info", index))
            .debug_selector(move || format!("info-{index}"))
            .opacity(if info_open || focused { 1. } else { 0. })
            .group_hover(group.clone(), |style| style.opacity(1.))
            .text_color(colors.muted)
            .child(Icon::new(IconName::Info).xsmall())
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_info(index, cx)
            }));

        let facts_line = div()
            .text_xs()
            .text_color(colors.muted)
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .child(facts);

        let title = v_flex()
            .flex_1()
            .min_w_0()
            .child(h_flex().gap_1().child(name).child(info_button))
            .child(facts_line);

        let size_text = if hidden_only {
            "—".to_string()
        } else {
            format::bytes(category.size())
        };
        let size_bar = div()
            .w(px(44.))
            .h(px(3.))
            .rounded_full()
            .bg(colors.track)
            .child(
                div()
                    .h_full()
                    .rounded_full()
                    .bg(colour)
                    .w(relative(category.size() as f32 / largest as f32)),
            );

        let size = v_flex()
            .flex_none()
            .items_end()
            .gap_1()
            .child(div().text_sm().font_medium().child(size_text))
            .child(size_bar);

        let chevron = Icon::new(if expanded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        })
        .xsmall()
        .text_color(colors.muted);

        let row = h_flex()
            .id(("category", index))
            .group(group)
            .mx_2()
            .px_2()
            .py_1p5()
            .gap_2p5()
            .rounded_lg()
            .border_1()
            .border_color(outline)
            .cursor_pointer()
            .hover(|style| style.bg(colors.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cursor = this.row_index(Row::Category(index));
                this.toggle_expanded(index, cx)
            }))
            .child(tick)
            .child(tile(icon, colour, 28.))
            .child(title)
            .child(size)
            .child(chevron);

        let details = info_open.then(|| {
            v_flex()
                .debug_selector(move || format!("info-text-{index}"))
                .ml(px(84.))
                .mr_4()
                .mb_1()
                .gap_1()
                .text_xs()
                .text_color(colors.muted)
                .child(div().text_color(colors.fg).child(category.rule.description))
                .child(category.rule.details)
        });

        let id = ElementId::NamedInteger("category-in".into(), index as u64);
        v_flex()
            .w_full()
            .child(row)
            .children(details)
            .with_animation(
                id,
                Animation::new(Duration::from_millis(220)),
                |row, delta| row.opacity(delta),
            )
    }

    fn item_row(
        &self,
        index: usize,
        item_index: usize,
        focused: bool,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let category = &self.scan.categories[index];
        let item = &category.items[item_index];
        let name = self.item_name(category, item);
        let (glyph, colour) = brand::category_icon(category.rule.id);
        let app_icon = self
            .app_look(item)
            .and_then(|look| look.as_ref()?.icon.clone());
        let icon = match app_icon {
            Some(icon) => img(icon).size(px(20.)).flex_none().into_any_element(),
            None => tile(glyph, colour, 20.).into_any_element(),
        };

        let used = item
            .modified
            .map(|modified| format!("used {}", format::age(modified, SystemTime::now())))
            .unwrap_or_default();
        let status = item_status(&category.rule, item, &name);
        let has_status = status.is_some();
        let age_right = item
            .modified
            .map(|modified| format::age(modified, SystemTime::now()))
            .unwrap_or_default();

        let key = index * 100_000 + item_index;
        let open = self.place_shown == Some((index, item_index));
        let path = item.path.clone();
        let shown = shown_path(&item.path, self.home.as_deref());
        let outline = if focused {
            colors.primary.opacity(0.5)
        } else {
            gpui_kit::transparent_black()
        };

        let tick = Checkbox::new(("item-tick", key))
            .checked(item.selected)
            .disabled(item.in_use)
            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                cx.stop_propagation();
                this.toggle_item(index, item_index, *checked, cx)
            }));

        let name_line = div()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .child(name);

        let facts_line = h_flex()
            .gap_1()
            .text_xs()
            .text_color(colors.muted)
            .when(status.is_none(), |row| row.child(used))
            .when_some(status, |row, text| {
                row.child(
                    div()
                        .debug_selector(move || format!("status-{key}"))
                        .text_color(colors.caution)
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(text),
                )
            });

        let title = v_flex()
            .flex_1()
            .min_w_0()
            .child(name_line)
            .child(facts_line);

        let size = v_flex()
            .flex_none()
            .items_end()
            .child(div().text_sm().child(format::bytes(item.size)))
            .when(has_status, |column| {
                column.child(div().text_xs().text_color(colors.muted).child(age_right))
            });

        let row = h_flex()
            .id(("item", key))
            .ml(px(40.))
            .mr_2()
            .px_2()
            .py_1()
            .gap_2p5()
            .rounded_lg()
            .border_1()
            .border_color(outline)
            .text_sm()
            .cursor_pointer()
            .hover(|style| style.bg(colors.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cursor = this.row_index(Row::Item(index, item_index));
                this.toggle_details(index, item_index, cx)
            }))
            .child(tick)
            .child(icon)
            .child(title)
            .child(size);

        let place = open.then(|| {
            let path_text = div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(shown);

            let finder_button = Button::new(("finder", key))
                .xsmall()
                .ghost()
                .label("Show in Finder")
                .on_click(move |_, _, _| {
                    std::process::Command::new("open")
                        .arg("-R")
                        .arg(&path)
                        .spawn()
                        .ok();
                });

            h_flex()
                .ml(px(98.))
                .mr_4()
                .mb_1()
                .gap_2()
                .text_xs()
                .text_color(colors.muted)
                .child(path_text)
                .child(finder_button)
        });

        v_flex().w_full().child(row).children(place)
    }

    fn body(&mut self, colors: Colors, cx: &mut Context<Self>) -> AnyElement {
        match &self.phase {
            Phase::Cleaning(cleaning) => {
                return cleaning_screen(cleaning, colors, self.home.as_deref(), cx)
                    .into_any_element();
            }
            Phase::Done(report) => return result_screen(report, colors, cx).into_any_element(),
            Phase::Scanning | Phase::Ready => {}
        }

        list(
            self.list.clone(),
            cx.processor(|this, ix, window, cx| this.render_row(ix, window, cx)),
        )
        .flex_1()
        .w_full()
        .py_1()
        .into_any_element()
    }

    fn footer(&self, colors: Colors, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let status = match (&self.phase, self.scanned_at) {
            (Phase::Scanning, _) => "Scanning…".to_string(),
            (_, Some(at)) => format!("Scanned {}", format::age(at, SystemTime::now())),
            _ => String::new(),
        };
        let can_scan = matches!(self.phase, Phase::Ready | Phase::Done(_));

        let scan_again_button = Button::new("rescan")
            .xsmall()
            .ghost()
            .label("Scan Again")
            .disabled(!can_scan)
            .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx)));

        let actions = h_flex()
            .gap_1()
            .child(scan_again_button)
            .child(keycap("⌘R", colors))
            .when(self.startup.panel, |row| {
                row.child(
                    Button::new("quit")
                        .xsmall()
                        .ghost()
                        .label("Quit")
                        .on_click(|_, _, cx| cx.quit()),
                )
                .child(keycap("⌘Q", colors))
            });

        h_flex()
            .justify_between()
            .px_4()
            .py_1p5()
            .border_t_1()
            .border_color(colors.border)
            .text_xs()
            .text_color(colors.muted)
            .child(status)
            .child(actions)
    }

    fn gauges(&self, colors: Colors) -> impl IntoElement + use<> {
        let reading = self.reading.clone();
        let value = |pick: fn(&gauges::Reading) -> Option<f32>| reading.as_ref().and_then(pick);
        let sampled = self.reading.is_some();
        let memory_detail = self.reading.as_ref().map(|sample| {
            format!(
                "{} of {}",
                format::bytes_precise(sample.memory_used),
                format::bytes_precise(sample.memory_total)
            )
        });

        let mac_line = h_flex()
            .gap_2()
            .text_sm()
            .font_medium()
            .child(
                Icon::empty()
                    .path("swab/laptop.svg")
                    .small()
                    .text_color(colors.muted),
            )
            .child(self.mac_name.clone().unwrap_or_else(|| "This Mac".into()));

        let memory = gauge(
            "Memory",
            value(|sample| Some(sample.memory_percent)),
            sampled,
            memory_detail,
            colors,
        );

        let cpu = gauge(
            "CPU",
            value(|sample| Some(sample.cpu_percent)),
            sampled,
            None,
            colors,
        );

        let gpu = gauge(
            "GPU",
            value(|sample| sample.gpu_percent),
            sampled,
            None,
            colors,
        );

        v_flex()
            .px_4()
            .pt_3()
            .gap_2()
            .child(mac_line)
            .child(
                h_flex()
                    .id("gauges")
                    .debug_selector(|| "gauges".into())
                    .items_start()
                    .child(memory)
                    .child(cpu)
                    .child(gpu),
            )
            .child(div().border_t_1().border_color(colors.border))
    }

    fn busy_apps(
        &self,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let reading = self.reading.as_ref()?;
        let by = self.busy_by;
        let apps = match by {
            BusyBy::Memory => &reading.by_memory,
            BusyBy::Cpu => &reading.by_cpu,
        };

        let rows: Vec<AnyElement> = apps
            .iter()
            .map(|app| {
                let look = self.bundles.get(&app.bundle).cloned().flatten();
                let name = look
                    .as_ref()
                    .map(|look| look.name.clone())
                    .unwrap_or_else(|| {
                        apps::readable_name(&app.bundle)
                            .trim_end_matches(".app")
                            .to_string()
                    });
                let icon = match look.and_then(|look| look.icon) {
                    Some(icon) => img(icon).size(px(18.)).flex_none().into_any_element(),
                    None => tile("swab/app-window.svg", colors.muted, 18.).into_any_element(),
                };
                let figure = match by {
                    BusyBy::Memory => format::bytes(app.memory),
                    BusyBy::Cpu => format!("{:.0}%", app.cpu),
                };

                let name_text = div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(name);
                h_flex()
                    .gap_2()
                    .py_0p5()
                    .text_sm()
                    .child(icon)
                    .child(name_text)
                    .child(div().flex_none().text_color(colors.muted).child(figure))
                    .into_any_element()
            })
            .collect();

        let switch = |label: &'static str, which: BusyBy| {
            Button::new(label)
                .xsmall()
                .when(by == which, |button| button.outline())
                .when(by != which, |button| button.ghost())
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.busy_by = which;
                    cx.notify();
                }))
        };

        let title_line = h_flex()
            .justify_between()
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted)
                    .child("Busiest apps"),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(switch("Memory", BusyBy::Memory))
                    .child(switch("CPU", BusyBy::Cpu)),
            );

        Some(
            v_flex()
                .id("busy-apps")
                .debug_selector(|| "busy-apps".into())
                .px_4()
                .py_2()
                .gap_1()
                .border_t_1()
                .border_color(colors.border)
                .child(title_line)
                .children(rows),
        )
    }
}

impl Render for Swab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        timing("first frame");

        let scanned_and_ready = matches!(self.phase, Phase::Ready) && self.scanned_at.is_some();
        if self.confirm_when_scanned && scanned_and_ready {
            self.confirm_when_scanned = false;
            let this = cx.entity();
            window.defer(cx, move |window, cx| {
                this.update(cx, |this, cx| this.confirm_clean(window, cx))
            });
        }

        let colors = Colors::of(cx);
        let header = self.header(colors, cx);
        let body = self.body(colors, cx);
        let footer = self.footer(colors, cx);
        let update_row = self.update_row(colors, cx);
        let gauges = self.startup.gauges.then(|| self.gauges(colors));
        let note = self.note.clone().map(|note| {
            div()
                .mx_4()
                .mb_2()
                .text_xs()
                .text_color(colors.danger)
                .child(note)
        });

        v_flex()
            .id("swab")
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::next))
            .on_action(cx.listener(Self::previous))
            .on_action(cx.listener(Self::toggle))
            .on_action(cx.listener(Self::expand))
            .on_action(cx.listener(Self::collapse))
            .on_action(cx.listener(Self::rescan))
            .on_action(cx.listener(Self::dismiss))
            .size_full()
            .bg(colors.surface)
            .text_color(colors.fg)
            .when(self.startup.panel, |panel| {
                panel
                    .rounded(px(12.))
                    .border_1()
                    .border_color(colors.border)
                    .overflow_hidden()
            })
            .children(gauges)
            .child(header)
            .children(note)
            .child(div().mx_4().border_t_1().border_color(colors.border))
            .child(body)
            .children(update_row)
            .child(footer)
    }
}

fn category_facts(category: &Category, hidden_only: bool) -> String {
    if hidden_only {
        return "needs Full Disk Access".into();
    }

    let mut facts = Vec::new();
    match category.ticked() {
        None => {
            let ticked = category.items.iter().filter(|item| item.selected).count();
            let tickable = category.items.iter().filter(|item| !item.in_use).count();
            facts.push(format!("{ticked} of {tickable} ticked"));
        }
        _ => facts.push(plural(category.items.len(), "item")),
    }

    if let Some(modified) = category.modified() {
        facts.push(format!("used {}", format::age(modified, SystemTime::now())));
    }

    if category.rule.action == Action::Trash {
        facts.push("to Trash".into());
    }

    facts.join(" · ")
}

fn disk_bar(space: Option<Space>, ready: u64, colors: Colors) -> impl IntoElement {
    let (used, free, total) = space.map_or((0, 0, 1), |space| {
        (space.used(), space.free, space.total.max(1))
    });
    let ready = ready.min(used);
    let part = |bytes: u64| relative(bytes as f32 / total as f32);
    let (teal, blue) = brand::gradient_ends();

    let legend = |colour: Hsla, label: &str, bytes: u64| {
        h_flex()
            .gap_1()
            .child(
                div()
                    .size(px(7.))
                    .rounded_full()
                    .bg(colour)
                    .border_1()
                    .border_color(colors.muted.opacity(0.35)),
            )
            .child(format!("{label} {}", format::bytes(bytes)))
    };

    let used_part = div()
        .h_full()
        .rounded_l_full()
        .bg(colors.muted.opacity(0.55))
        .w(part(used - ready));
    let ready_part = (ready > 0).then(|| {
        div()
            .h_full()
            .bg(gpui_kit::linear_gradient(
                90.,
                gpui_kit::linear_color_stop(teal, 0.),
                gpui_kit::linear_color_stop(blue, 1.),
            ))
            .w(part(ready))
            .min_w(px(4.))
    });

    let free_part = div().h_full().flex_1().rounded_r_full().bg(colors.track);
    let bar = h_flex()
        .id("disk-bar")
        .h(px(8.))
        .w_full()
        .gap(px(2.))
        .child(used_part)
        .children(ready_part)
        .child(free_part);

    let legends = h_flex()
        .gap_3()
        .text_xs()
        .text_color(colors.muted)
        .child(legend(colors.muted.opacity(0.55), "Used", used - ready))
        .child(legend(colors.ready, "Can go", ready))
        .child(legend(colors.track, "Free", free));

    v_flex().gap_1p5().child(bar).child(legends)
}

fn cleaning_screen(
    cleaning: &Cleaning,
    colors: Colors,
    home: Option<&Path>,
    cx: &mut Context<Swab>,
) -> impl IntoElement + use<> {
    let state = lock(&cleaning.state);
    let stopping = cleaning.stop.load(Ordering::Relaxed);
    let share = if cleaning.total_bytes == 0 {
        0.
    } else {
        state.freed as f32 / cleaning.total_bytes as f32 * 100.
    };

    let what = state
        .path
        .as_deref()
        .filter(|path| !path.as_os_str().is_empty())
        .map(|path| match cleaning.names.get(path) {
            Some(name) => format!("Removing {name}"),
            None => format!("Removing {}", shown_path(path, home)),
        })
        .unwrap_or_else(|| "Starting…".into());

    let title = div().text_lg().font_semibold().child(if stopping {
        "Stopping…"
    } else {
        "Cleaning up…"
    });
    let figures = h_flex()
        .justify_between()
        .text_sm()
        .child(format!(
            "{} of {} freed",
            format::bytes(state.freed),
            format::bytes(cleaning.total_bytes)
        ))
        .child(
            div()
                .text_color(colors.muted)
                .child(format!("{} of {} items", state.done, state.total)),
        );

    let what_line = div()
        .text_xs()
        .text_color(colors.muted)
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .child(what);

    let stop_button = Button::new("stop")
        .outline()
        .label("Stop")
        .disabled(stopping)
        .on_click(cx.listener(|this, _, _, cx| this.stop_cleaning(cx)));

    v_flex()
        .id("cleaning")
        .debug_selector(|| "cleaning".into())
        .flex_1()
        .p_5()
        .gap_3()
        .child(title)
        .child(
            Progress::new("clean-progress")
                .value(share)
                .accessibility_label("Clean-up progress"),
        )
        .child(figures)
        .child(what_line)
        .child(div().child(stop_button))
        .child(
            div()
                .text_xs()
                .text_color(colors.muted)
                .child("Stop leaves everything not yet reached as it is."),
        )
}

fn result_screen(
    report: &Report,
    colors: Colors,
    cx: &mut Context<Swab>,
) -> impl IntoElement + use<> {
    let cleaned = report.cleaned.iter().map(|&(id, name, items, bytes)| {
        let (icon, colour) = brand::category_icon(id);
        let name_and_count = v_flex()
            .flex_1()
            .min_w_0()
            .child(div().text_sm().child(name))
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted)
                    .child(plural(items, "item")),
            );

        h_flex()
            .gap_2p5()
            .py_1()
            .child(tile(icon, colour, 22.))
            .child(name_and_count)
            .child(div().text_sm().flex_none().child(format::bytes(bytes)))
    });

    let mut next: Vec<AnyElement> = Vec::new();
    let mut line = |text: String, colour: Hsla| {
        next.push(
            div()
                .text_sm()
                .text_color(colour)
                .child(text)
                .into_any_element(),
        );
    };

    if let (Some(before), Some(after)) = (report.free_before, report.free_after) {
        let measured = after.saturating_sub(before);
        line(
            format!(
                "macOS now shows {} free, {} more than before.",
                format::bytes(after),
                format::bytes(measured)
            ),
            colors.fg,
        );

        let macos_shows_much_less =
            report.deleted_bytes > 0 && measured < report.deleted_bytes / 10 * 7;
        if macos_shows_much_less {
            line(
                format!(
                    "macOS shows only {} more so far: it may still be catching up, or part of what was removed shared its space with copies elsewhere.",
                    format::bytes(measured)
                ),
                colors.muted,
            );
        }
    }

    if report.trashed > 0 {
        line(
            format!(
                "{} ({}) went to the Trash: empty it to get that space, or put them back from there.",
                plural(report.trashed, "item"),
                format::bytes(report.trashed_bytes)
            ),
            colors.fg,
        );
    }

    if report.open_bytes > 0 {
        line(
            format!(
                "Quitting {} would free {} more: quit, then scan again.",
                names_list(&report.open_apps),
                format::bytes(report.open_bytes)
            ),
            colors.fg,
        );
    }

    if report.stopped {
        line(
            "You stopped the clean-up: everything not reached is still there.".into(),
            colors.muted,
        );
    }

    if !report.failures.is_empty() {
        line(
            format!(
                "{} stayed where they were:",
                plural(report.failures.len(), "item")
            ),
            colors.caution,
        );
        for (what, why) in report.failures.iter().take(4) {
            line(format!("{what}: {why}"), colors.muted);
        }
    }

    let title = h_flex()
        .gap_2()
        .items_center()
        .child(Icon::new(IconName::CircleCheck).text_color(colors.ready))
        .child(
            div()
                .text_xl()
                .font_semibold()
                .child(format!("Freed {}", format::bytes(report.deleted_bytes))),
        );

    let done_button = Button::new("done")
        .primary()
        .w_full()
        .label("Done")
        .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx)));

    v_flex()
        .id("result")
        .debug_selector(|| "result".into())
        .flex_1()
        .min_h_0()
        .px_4()
        .py_4()
        .gap_3()
        .child(title)
        .child(
            v_flex()
                .id("result-details")
                .debug_selector(|| "result-details".into())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .gap_3()
                .child(
                    v_flex()
                        .debug_selector(|| "result-categories".into())
                        .children(cleaned),
                )
                .child(div().border_t_1().border_color(colors.border))
                .child(v_flex().gap_1p5().children(next)),
        )
        .child(
            div()
                .debug_selector(|| "result-done".into())
                .flex_none()
                .pt_1()
                .child(done_button),
        )
}

fn names_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [first, second, rest @ ..] => format!("{first}, {second} and {} more", rest.len()),
    }
}

fn plain_why(kind: std::io::ErrorKind) -> String {
    match kind {
        std::io::ErrorKind::PermissionDenied => {
            "macOS didn't allow it. Give Swab Full Disk Access, or leave it.".into()
        }
        _ => "it is in use or locked. Quit the app using it, then scan again.".into(),
    }
}

fn look(app: apps::AppInfo) -> AppLook {
    let icon = app
        .icon
        .map(|png| Arc::new(Image::from_bytes(ImageFormat::Png, png)));

    AppLook {
        name: app.name,
        icon,
    }
}

fn load_colour(percent: f32) -> Hsla {
    let hex = if percent < 50. {
        0x14B8A6
    } else if percent < 75. {
        0x3B82F6
    } else if percent < 90. {
        0xE0A030
    } else {
        0xE5484D
    };

    gpui_kit::rgb(hex).into()
}

fn gauge(
    label: &'static str,
    value: Option<f32>,
    sampled: bool,
    detail: Option<String>,
    colors: Colors,
) -> impl IntoElement {
    let fill = value.map(|value| value.clamp(0., 100.));
    let track = colors.muted.opacity(0.22);
    let colour = fill.map(load_colour).unwrap_or(colors.muted);

    let ring = gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let centre = bounds.center();
            let radius = bounds.size.width.min(bounds.size.height) / 2. - px(4.);
            let at = |degrees: f32| {
                let radians = degrees.to_radians();
                gpui_kit::point(
                    centre.x + radius * radians.cos(),
                    centre.y + radius * radians.sin(),
                )
            };

            let arc = |from: f32, sweep: f32, colour: Hsla, window: &mut Window| {
                if sweep <= 0.5 {
                    return;
                }

                let mut path = gpui_kit::PathBuilder::stroke(px(6.));
                path.move_to(at(from));
                let middle = from + sweep / 2.;
                path.arc_to(
                    gpui_kit::point(radius, radius),
                    px(0.),
                    false,
                    true,
                    at(middle),
                );
                path.arc_to(
                    gpui_kit::point(radius, radius),
                    px(0.),
                    false,
                    true,
                    at(from + sweep),
                );

                if let Ok(path) = path.build() {
                    window.paint_path(path, colour);
                }
            };

            arc(135., 270., track, window);
            if let Some(fill) = fill {
                arc(135., 270. * fill / 100., colour, window);
            }
        },
    )
    .size_full();

    let text = match (fill, sampled) {
        (Some(fill), _) => format!("{fill:.0}%"),
        (None, true) => "—".into(),
        (None, false) => String::new(),
    };

    let figure = div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .text_sm()
        .font_semibold()
        .child(text);
    let not_reported = sampled && fill.is_none();

    v_flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap_0p5()
        .child(div().relative().size(px(64.)).child(ring).child(figure))
        .child(div().text_xs().text_color(colors.muted).child(label))
        .when(not_reported, |gauge| {
            gauge.child(
                div()
                    .text_xs()
                    .text_color(colors.muted)
                    .child("not reported"),
            )
        })
        .when_some(detail, |gauge, detail| {
            gauge.child(
                div()
                    .max_w_full()
                    .text_xs()
                    .text_color(colors.muted)
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(detail),
            )
        })
}

fn tile(icon: &'static str, colour: Hsla, size: f32) -> impl IntoElement {
    div()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.28))
        .bg(colour.opacity(0.16))
        .child(
            Icon::empty()
                .path(icon)
                .size(px(size * 0.58))
                .text_color(colour),
        )
}

fn keycap(keys: &'static str, colors: Colors) -> impl IntoElement {
    div()
        .px_1()
        .rounded_sm()
        .border_1()
        .border_color(colors.border)
        .text_xs()
        .text_color(colors.muted)
        .child(keys)
}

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

    let mark = mark.map(|mark| {
        div()
            .debug_selector(move || format!("category-tick-{index}-{name}"))
            .child(
                Icon::new(mark)
                    .xsmall()
                    .text_color(theme.primary_foreground),
            )
    });

    div()
        .id(("category-tick", index))
        .debug_selector(move || format!("category-tick-{index}"))
        .flex_none()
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
        .children(mark)
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn timing(label: &'static str) {
    static SEEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

    let is_timed = cfg!(feature = "capture") && std::env::var_os("SWAB_TIMING").is_some();
    if !is_timed {
        return;
    }

    let mut seen = lock(&SEEN);
    if !seen.contains(&label) {
        seen.push(label);
        let ms = crate::STARTED
            .get()
            .map_or(0, |start| start.elapsed().as_millis());
        eprintln!("swab timing: {label} after {ms} ms");
    }
}

fn shown_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

fn plural(count: usize, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

#[cfg(test)]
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

pub(crate) fn item_status(rule: &Rule, item: &Item, name: &str) -> Option<String> {
    let status = if item.being_built {
        "Built in the last 15 minutes: wait for the build to finish".to_string()
    } else if item.in_use && rule.per_app {
        format!("{name} is open: quit it to clean this")
    } else if item.in_use {
        "Its app is open: quit it to clean this".to_string()
    } else if item.slow {
        "Large to download again".to_string()
    } else if item.manual {
        "Comes back only if you reinstall it".to_string()
    } else {
        return None;
    };

    Some(status)
}

pub(crate) fn confirmation_text(scan: &Scan) -> String {
    let (mut deleted, mut trashed) = (0, 0);
    for (rule, _) in scan.selected() {
        match rule.action {
            Action::Delete | Action::Command(_) => deleted += 1,
            Action::Trash => trashed += 1,
        }
    }

    let mut text = cleanup_summary(deleted, trashed);
    if scan.selected().any(|(rule, _)| rule.id == "vm-disks") {
        text.push_str(
            " Everything inside the virtual machine disks is lost: images, containers, volumes.",
        );
    }

    text
}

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

mod updates;

pub(crate) use updates::updater_for_this_copy;

#[cfg(test)]
mod tests;
