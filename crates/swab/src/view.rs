//! Swab's one window, compact and in one column: the answer first (what is free, what is ready, one
//! sentence and one button), then the categories in two levels, then the clean-up and its result.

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
use swab_core::catalog::{self, Action, Safety};
use swab_core::clean::{Progress as CleanProgress, clean_with, system_trash};
use swab_core::disk::{self, Space};
use swab_core::scan::{Event, THREADS, scan_with};
use swab_core::{Category, Item, Scan, format};

use crate::apps;
use crate::brand;
use crate::gauges;

/// Where macOS lists the apps that have Full Disk Access.
const FULL_DISK_ACCESS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";
/// The key context of Swab's window.
const CONTEXT: &str = "Swab";
/// How often the window reads a running scan or clean-up.
const POLL: Duration = Duration::from_millis(80);
/// How often the gauges are read while the panel shows.
const SAMPLE_EVERY: Duration = Duration::from_secs(2);
/// A panel opened later than this after the last scan scans again.
const RESCAN_AFTER: Duration = Duration::from_secs(5 * 60);

gpui_kit::actions!(
    swab,
    [
        /// The next row.
        Next,
        /// The previous row.
        Previous,
        /// Tick or untick the row.
        Toggle,
        /// Open the row (a category shows its items, an item its place on disk).
        Expand,
        /// Close the row, or go back to its category.
        Collapse,
        /// Scan again.
        Rescan,
        /// Open the confirmation; inside it, clean up.
        CleanUp,
        /// Close the panel.
        Dismiss,
        /// Quit Swab.
        Quit,
    ]
);

/// Swab's keys. ⌘⌫ is bound everywhere so it also confirms inside the confirmation; Return never
/// cleans.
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

/// The window's view, for ⌘⌫ wherever the focus is (the confirmation is not inside the view).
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
    // The window is busy dispatching this key: act once it is done.
    cx.defer(move |cx| {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |this, cx| {
                    if this.confirming && window.has_active_dialog(cx) {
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

/// How the window starts; the defaults are a plain launch. Captures and tests set the rest.
#[derive(Clone, Debug)]
pub struct Startup {
    pub scan: bool,
    /// The id of a rule whose category opens expanded once scanned.
    pub expand: Option<String>,
    /// Follow the system's light or dark appearance (off when one is pinned for a capture).
    pub follow_system: bool,
    /// Open the confirmation once scanned, in a run that cannot clean (for its capture).
    pub preview_confirmation: bool,
    /// Clean up what is ticked as soon as the scan ends, without asking: only for a home under the
    /// temporary folder (captures of the clean-up; see [`demo_home_allowed`]), and only in a build
    /// with the `capture` feature.
    #[cfg(feature = "capture")]
    pub demo_clean: bool,
    /// Wait this long at each folder and each removed item, so a capture can catch the progress.
    #[cfg(feature = "capture")]
    pub demo_slow: Option<Duration>,
    /// The apps to treat as open, instead of asking macOS (tests).
    pub running: Option<HashSet<String>>,
    /// Shown in the menu bar panel: losing focus or Escape closes it (except while asking or cleaning).
    pub panel: bool,
    /// Sample the gauges and the busy apps while shown.
    pub gauges: bool,
    /// Keep the panel open when it loses focus (captures and measurements).
    pub pinned: bool,
    /// Fixed gauges, Apple's apps and a plain Mac name, for captures that must not show this Mac.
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
            panel: false,
            gauges: false,
            pinned: false,
            #[cfg(feature = "capture")]
            demo_gauges: false,
        }
    }
}

/// A demonstration clean-up only ever runs on a home under the system's temporary folder.
#[cfg(feature = "capture")]
pub fn demo_home_allowed(home: &Path) -> bool {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let home = real(home);
    home.starts_with(real(&std::env::temp_dir())) || home.starts_with("/private/tmp")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Row {
    /// The Full Disk Access banner, first, scrolling with the list.
    Banner,
    Category(usize),
    Item(usize, usize),
    /// Nothing found.
    Empty,
    /// The busiest apps, last.
    Busy,
}

/// What a running scan has found so far, filled by the scanning threads.
#[derive(Default)]
struct Live {
    looking: Option<PathBuf>,
    arrived: Vec<Category>,
    running: Option<HashSet<String>>,
    finished: bool,
}

/// A running clean-up, shared with the thread that removes.
struct Cleaning {
    stop: AtomicBool,
    total_bytes: u64,
    /// The name each ticked item has in the list, so progress speaks the same words.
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

/// What a clean-up did, as the result screen says it.
#[derive(Clone, Debug, Default)]
struct Report {
    /// Removed for good.
    deleted_bytes: u64,
    trashed: usize,
    trashed_bytes: u64,
    /// (what, why) in plain words.
    failures: Vec<(String, String)>,
    /// What went, per category: (rule id, name, items, bytes).
    cleaned: Vec<(&'static str, &'static str, usize, u64)>,
    /// Apps left open whose files were left alone, and how much quitting them would free.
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

/// An app's name and icon, once macOS has said.
#[derive(Clone)]
struct AppLook {
    name: String,
    icon: Option<Arc<Image>>,
}

/// The few colours a frame uses, read once from the theme.
#[derive(Clone, Copy)]
struct Colors {
    fg: Hsla,
    muted: Hsla,
    surface: Hsla,
    hover: Hsla,
    border: Hsla,
    primary: Hsla,
    warning: Hsla,
    /// Text that warns, readable on the surface (the kit's yellow is too light on white).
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
    running: HashSet<String>,
    expanded: HashSet<usize>,
    /// Categories whose "what is this?" is open.
    info: HashSet<usize>,
    /// The item whose place on disk and "Show in Finder" are shown.
    details: Option<(usize, usize)>,
    /// The keyboard's row, outlined once the keyboard has been used.
    cursor: usize,
    keyboard: bool,
    list: ListState,
    /// What the list shows, rebuilt by [`Swab::rows_changed`].
    rows: Vec<Row>,
    apps: HashMap<String, Option<AppLook>>,
    focus: FocusHandle,
    confirming: bool,
    /// The access banner shows its steps.
    banner_open: bool,
    /// The access banner was put aside; it comes back at the next launch.
    banner_dismissed: bool,
    /// What went wrong, and what to do about it.
    note: Option<SharedString>,
    startup: Startup,
    preview_only: bool,
    confirm_when_scanned: bool,
    task: Option<Task<()>>,
    _appearance: Option<Subscription>,
    _activation: Option<Subscription>,
    /// The latest gauges, and what keeps sampling them while the panel shows.
    reading: Option<gauges::Reading>,
    sampler: Arc<Mutex<Option<gauges::Sampler>>>,
    sampling: Option<Task<()>>,
    busy_by: BusyBy,
    /// Names and icons of apps by bundle, for the busy apps.
    bundles: HashMap<PathBuf, Option<AppLook>>,
    /// The Mac's name, as Sharing settings give it.
    mac_name: Option<String>,
}

/// What the busy apps are sorted by.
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
            running: HashSet::new(),
            expanded: HashSet::new(),
            info: HashSet::new(),
            details: None,
            cursor: 0,
            keyboard: false,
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
        };
        if this.startup.scan {
            this.start_scan(cx);
        }
        this.attach(window, cx);
        this
    }

    /// Shows this view in `window` (the panel, each time it opens): keys, theme, closing on losing
    /// focus, gauges, and a new scan when the last one is old.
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
        self._activation = (self.startup.panel && !self.startup.pinned).then(|| {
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
        if stale && matches!(self.phase, Phase::Ready | Phase::Done(_)) {
            self.start_scan(cx);
        }
    }

    /// The panel closed: nothing is sampled until it opens again.
    pub fn detach(&mut self) {
        self.sampling = None;
        self._activation = None;
        self._appearance = None;
    }

    /// Closes the panel, unless a confirmation is open or a clean-up runs.
    fn dismiss_panel(&mut self, cx: &mut Context<Self>) {
        if !self.startup.panel || self.confirming || matches!(self.phase, Phase::Cleaning(_)) {
            return;
        }
        cx.defer(crate::panel::close);
    }

    fn dismiss(&mut self, _: &Dismiss, _: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_panel(cx);
    }

    // ---- Gauges ----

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

    /// Asks macOS for the names and icons of the busy apps not met yet.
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
                for (info, bundle) in found {
                    this.bundles.insert(bundle, info.map(look));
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

    // ---- Scanning ----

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
        self.info.clear();
        self.details = None;
        self.cursor = 0;
        self.looking = None;
        self.rows_changed();
        let live = Arc::new(Mutex::new(Live::default()));
        let running = self.startup.running.clone();
        // A demonstration clean-up slows the clean-up only, so its capture catches it.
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

    /// Moves what the scanning threads found into the window.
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
            && let Some(index) = self.scan.categories.iter().position(|c| c.rule.id == id)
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

    /// Asks macOS for the names and icons of the apps whose caches were found.
    fn resolve_apps(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<String> = self
            .scan
            .categories
            .iter()
            .filter(|c| c.rule.per_app)
            .flat_map(|c| c.items.iter())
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
                for (info, id) in found {
                    this.apps.insert(id, info.map(look));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // ---- Ticks and rows ----

    fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// What scrolls under the fixed header: the banner, the categories and their items, the busy
    /// apps.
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
        if self.scan.categories.is_empty() && matches!(self.phase, Phase::Ready) {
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

    /// The rows changed in number or height: the list measures them again, where it was.
    fn rows_changed(&mut self) {
        let top = self.list.logical_scroll_top();
        self.rows = self.build_rows();
        let count = self.rows.len();
        self.list.reset(count);
        self.list.scroll_to(top);
        self.cursor = self.cursor.min(count.saturating_sub(1));
    }

    /// An empty box ticks everything; a mixed or ticked one unticks everything.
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
        if let Some(item) = self
            .scan
            .categories
            .get_mut(index)
            .and_then(|category| category.items.get_mut(item))
            .filter(|item| !item.in_use)
        {
            item.selected = selected;
            cx.notify();
        }
    }

    fn toggle_expanded(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.expanded.remove(&index) {
            self.expanded.insert(index);
        }
        if self.details.is_some_and(|(category, _)| category == index) {
            self.details = None;
        }
        self.rows_changed();
        cx.notify();
    }

    fn toggle_info(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.info.remove(&index) {
            self.info.insert(index);
        }
        self.rows_changed();
        cx.notify();
    }

    fn toggle_details(&mut self, index: usize, item: usize, cx: &mut Context<Self>) {
        self.details = if self.details == Some((index, item)) {
            None
        } else {
            Some((index, item))
        };
        self.rows_changed();
        cx.notify();
    }

    fn row_index(&self, row: Row) -> usize {
        self.rows().iter().position(|r| *r == row).unwrap_or(0)
    }

    // ---- Keys ----

    fn move_cursor(&mut self, by: isize, cx: &mut Context<Self>) {
        let count = self.rows().len();
        if count == 0 {
            return;
        }
        self.keyboard = true;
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
        self.keyboard = true;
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
        self.keyboard = true;
        match self.rows().get(self.cursor).copied() {
            Some(Row::Category(index)) => self.toggle_expanded(index, cx),
            Some(Row::Item(index, item)) => self.toggle_details(index, item, cx),
            Some(Row::Banner | Row::Empty | Row::Busy) | None => {}
        }
    }

    fn collapse(&mut self, _: &Collapse, _: &mut Window, cx: &mut Context<Self>) {
        self.keyboard = true;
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

    // ---- Cleaning ----

    fn confirm_clean(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.phase, Phase::Ready) || self.scan.selected_count() == 0 {
            return;
        }
        let (mut deleted, mut trashed) = (0, 0);
        for (rule, _) in self.scan.selected() {
            match rule.action {
                Action::Delete => deleted += 1,
                Action::Trash => trashed += 1,
            }
        }
        let total = format::bytes(self.scan.selected_size());
        let description = cleanup_summary(deleted, trashed);
        let this = cx.entity().downgrade();
        self.confirming = true;
        // Cancel is the default: Return and Escape both close the dialog and clean nothing. Only a
        // click on "Clean Up", or ⌘⌫, cleans.
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            let cancelled = this.clone();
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
                        .child(
                            div().debug_selector(|| "confirm-clean".into()).child(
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
        if !matches!(self.phase, Phase::Ready) || self.scan.selected_count() == 0 {
            return;
        }
        let scan = self.scan.clone();
        let names = self
            .scan
            .categories
            .iter()
            .flat_map(|category| {
                category
                    .items
                    .iter()
                    .filter(|item| item.selected)
                    .map(move |item| (category, item))
            })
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
            .map(|c| (c.rule.id, c.rule.name))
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
            let outcome = clean_with(&scan, &system_trash, &shared.stop, &mut report_progress);
            let report = Report {
                deleted_bytes: outcome.freed - outcome.trashed_bytes,
                trashed: outcome.trashed,
                trashed_bytes: outcome.trashed_bytes,
                failures: outcome
                    .failures
                    .iter()
                    .map(|failure| (apps::readable_name(&failure.path), plain_why(failure.kind)))
                    .collect(),
                cleaned: outcome
                    .by_rule
                    .iter()
                    .map(|&(id, items, bytes)| {
                        (id, rule_names.get(id).copied().unwrap_or(id), items, bytes)
                    })
                    .collect(),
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

    // ---- Full Disk Access ----

    fn open_full_disk_access(&mut self, cx: &mut Context<Self>) {
        if std::process::Command::new("open")
            .arg(FULL_DISK_ACCESS)
            .spawn()
            .is_err()
        {
            self.note = Some(
                "System Settings didn't open. Open it from the Apple menu, then Privacy & Security › Full Disk Access."
                    .into(),
            );
            cx.notify();
        }
    }

    /// Opens Swab again and quits this one, so macOS applies the new access.
    fn relaunch(&mut self, cx: &mut Context<Self>) {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let app = exe
            .ancestors()
            .find(|path| path.extension().is_some_and(|e| e == "app"));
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

    // ---- Drawing ----

    /// The category a folder being scanned belongs to, by name.
    fn place_of(&self, path: &Path) -> Option<&'static str> {
        let home = self.home.as_deref()?;
        catalog::for_this_platform(home)
            .into_iter()
            .find(|rule| rule.roots.iter().any(|root| path.starts_with(root)))
            .map(|rule| rule.name)
    }

    fn item_name(&self, category: &Category, item: &Item) -> String {
        if let Some(label) = item.label {
            return label.to_string();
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
        v_flex()
            .gap_3()
            .px_4()
            .pt_3()
            .pb_4()
            .child(
                h_flex()
                    .justify_between()
                    .items_end()
                    .child(
                        h_flex()
                            .items_end()
                            .gap_1()
                            .child(div().text_3xl().font_bold().child(free_text))
                            .child(div().pb_1().text_color(colors.muted).child("free")),
                    )
                    .child(
                        h_flex()
                            .id("ready-total")
                            .items_end()
                            .gap_1()
                            .text_color(colors.ready)
                            .child(div().text_xl().font_semibold().child(ready_text))
                            .child(div().pb_0p5().child(ready_word)),
                    ),
            )
            .child(disk_bar(
                self.space,
                if matches!(self.phase, Phase::Done(_)) {
                    0
                } else {
                    ready
                },
                colors,
            ))
            .when(settled, |header| {
                header
                    .child(self.sentence(colors))
                    .child(self.primary_button(cx))
            })
    }

    /// One sentence with the answer: how much, mostly from where, and what is free after.
    fn sentence(&self, colors: Colors) -> impl IntoElement + use<> {
        let mut words: Vec<AnyElement> = Vec::new();
        let say = |words: &mut Vec<AnyElement>, text: &str, strong: bool| {
            for word in text.split(' ').filter(|w| !w.is_empty()) {
                words.push(
                    div()
                        .when(strong, |d| d.font_semibold().text_color(colors.fg))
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
            // The two or three categories that weigh most in what is ticked.
            let mut heavy: Vec<&Category> = self
                .scan
                .categories
                .iter()
                .filter(|c| c.selected_size() > 0)
                .collect();
            heavy.sort_by_key(|c| std::cmp::Reverse(c.selected_size()));
            heavy.truncate(3);
            let count = heavy.len();
            for (i, category) in heavy.into_iter().enumerate() {
                let (icon, colour) = brand::category_icon(category.rule.id);
                let after = match count - i {
                    1 => ".",
                    2 => " and",
                    _ => ",",
                };
                words.push(
                    h_flex()
                        .gap_1()
                        .child(tile(icon, colour, 16.))
                        .child(
                            div()
                                .font_semibold()
                                .text_color(colors.fg)
                                .child(format!("{}{after}", category.rule.name)),
                        )
                        .into_any_element(),
                );
            }
            if let Some(space) = self.space {
                say(&mut words, "You'll then have", false);
                // A decimal when whole units would hide the difference ("42 GB" twice).
                let after = space.free + ready;
                let shown = if format::bytes(after) == format::bytes(space.free) {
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
        Button::new("clean")
            .primary()
            .w_full()
            .label(label)
            .loading(scanning)
            .disabled(ready == 0 || !matches!(self.phase, Phase::Ready))
            .on_click(cx.listener(|this, _, window, cx| this.confirm_clean(window, cx)))
    }

    /// One banner for every folder macOS keeps from Swab.
    /// One line for every folder macOS keeps from Swab; it opens on the steps and can be put aside
    /// until the next launch.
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
        let trash = self
            .scan
            .categories
            .iter()
            .any(|c| c.rule.id == "trash" && !c.skipped.is_empty());
        let what = if trash {
            format!("Can't see {}, the Trash included", plural(hidden, "place"))
        } else {
            format!("Can't see {}", plural(hidden, "place"))
        };
        let open = self.banner_open;
        let line = h_flex()
            .gap_2()
            .child(
                Icon::new(IconName::TriangleAlert)
                    .xsmall()
                    .flex_none()
                    .text_color(colors.warning),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(what),
            )
            .child(
                Button::new("access-how")
                    .xsmall()
                    .ghost()
                    .label(if open { "Hide" } else { "Let Swab see" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.banner_open = !this.banner_open;
                        this.rows_changed();
                        cx.notify();
                    })),
            )
            .child(
                div()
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
                    })),
            );
        let steps = open.then(|| {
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
                        .child(
                            Button::new("open-settings")
                                .xsmall()
                                .outline()
                                .label("Open Settings")
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open_full_disk_access(cx)),
                                ),
                        )
                        .child(
                            Button::new("relaunch")
                                .xsmall()
                                .ghost()
                                .label("Relaunch Swab")
                                .on_click(cx.listener(|this, _, _, cx| this.relaunch(cx))),
                        ),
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
        let focused = self.keyboard && self.cursor == ix;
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
        let info_open = self.info.contains(&index);
        let row = h_flex()
            .id(("category", index))
            .group(group.clone())
            .mx_2()
            .px_2()
            .py_1p5()
            .gap_2p5()
            .rounded_lg()
            .border_1()
            .border_color(if focused {
                colors.primary.opacity(0.5)
            } else {
                gpui_kit::transparent_black()
            })
            .cursor_pointer()
            .hover(|style| style.bg(colors.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cursor = this.row_index(Row::Category(index));
                this.toggle_expanded(index, cx)
            }))
            .child(
                tick_box(index, category.ticked(), category.items.is_empty(), cx).on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.click_category_tick(index, cx)
                    }),
                ),
            )
            .child(tile(icon, colour, 28.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                div()
                                    .font_medium()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(category.rule.name),
                            )
                            .child(
                                div()
                                    .id(("info", index))
                                    .debug_selector(move || format!("info-{index}"))
                                    .opacity(if info_open || focused { 1. } else { 0. })
                                    .group_hover(group, |style| style.opacity(1.))
                                    .text_color(colors.muted)
                                    .child(Icon::new(IconName::Info).xsmall())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_info(index, cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted)
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(facts),
                    ),
            )
            .child(
                v_flex()
                    .flex_none()
                    .items_end()
                    .gap_1()
                    .child(div().text_sm().font_medium().child(if hidden_only {
                        "—".to_string()
                    } else {
                        format::bytes(category.size())
                    }))
                    .child(
                        div()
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
                            ),
                    ),
            )
            .child(
                Icon::new(if expanded {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .xsmall()
                .text_color(colors.muted),
            );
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
        let icon = match self
            .app_look(item)
            .and_then(|look| look.as_ref()?.icon.clone())
        {
            Some(icon) => img(icon).size(px(20.)).flex_none().into_any_element(),
            None => tile(glyph, colour, 20.).into_any_element(),
        };
        let used = item
            .modified
            .map(|modified| format!("used {}", format::age(modified, SystemTime::now())))
            .unwrap_or_default();
        let status = if item.in_use {
            Some(format!("{name} is open: quit it to clean this"))
        } else if item.manual {
            Some("Comes back only if you reinstall it".to_string())
        } else {
            None
        };
        let has_status = status.is_some();
        let age_right = item
            .modified
            .map(|modified| format::age(modified, SystemTime::now()))
            .unwrap_or_default();
        let key = index * 100_000 + item_index;
        let open = self.details == Some((index, item_index));
        let path = item.path.clone();
        let shown = shown_path(&item.path, self.home.as_deref());
        v_flex()
            .w_full()
            .child(
                h_flex()
                    .id(("item", key))
                    .ml(px(40.))
                    .mr_2()
                    .px_2()
                    .py_1()
                    .gap_2p5()
                    .rounded_lg()
                    .border_1()
                    .border_color(if focused {
                        colors.primary.opacity(0.5)
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .text_sm()
                    .cursor_pointer()
                    .hover(|style| style.bg(colors.hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cursor = this.row_index(Row::Item(index, item_index));
                        this.toggle_details(index, item_index, cx)
                    }))
                    .child(
                        Checkbox::new(("item-tick", key))
                            .checked(item.selected)
                            .disabled(item.in_use)
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                cx.stop_propagation();
                                this.toggle_item(index, item_index, *checked, cx)
                            })),
                    )
                    .child(icon)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(name),
                            )
                            .child(
                                h_flex()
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
                                    }),
                            ),
                    )
                    .child(
                        v_flex()
                            .flex_none()
                            .items_end()
                            .child(div().text_sm().child(format::bytes(item.size)))
                            .when(has_status, |column| {
                                column.child(
                                    div().text_xs().text_color(colors.muted).child(age_right),
                                )
                            }),
                    ),
            )
            .when(open, |this| {
                this.child(
                    h_flex()
                        .ml(px(98.))
                        .mr_4()
                        .mb_1()
                        .gap_2()
                        .text_xs()
                        .text_color(colors.muted)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(shown),
                        )
                        .child(
                            Button::new(("finder", key))
                                .xsmall()
                                .ghost()
                                .label("Show in Finder")
                                .on_click(move |_, _, _| {
                                    std::process::Command::new("open")
                                        .arg("-R")
                                        .arg(&path)
                                        .spawn()
                                        .ok();
                                }),
                        ),
                )
            })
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
        h_flex()
            .justify_between()
            .px_4()
            .py_1p5()
            .border_t_1()
            .border_color(colors.border)
            .text_xs()
            .text_color(colors.muted)
            .child(status)
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("rescan")
                            .xsmall()
                            .ghost()
                            .label("Scan Again")
                            .disabled(!matches!(self.phase, Phase::Ready | Phase::Done(_)))
                            .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx))),
                    )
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
                    }),
            )
    }

    /// The Mac's name and its three gauges.
    fn gauges(&self, colors: Colors) -> impl IntoElement + use<> {
        let reading = self.reading.clone();
        let value = |pick: fn(&gauges::Reading) -> Option<f32>| reading.as_ref().and_then(pick);
        v_flex()
            .px_4()
            .pt_3()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .font_medium()
                    .child(
                        Icon::empty()
                            .path("swab/laptop.svg")
                            .small()
                            .text_color(colors.muted),
                    )
                    .child(self.mac_name.clone().unwrap_or_else(|| "This Mac".into())),
            )
            .child(
                h_flex()
                    .id("gauges")
                    .debug_selector(|| "gauges".into())
                    .items_start()
                    .child(gauge(
                        "Memory",
                        value(|r| Some(r.memory)),
                        self.reading.is_some(),
                        self.reading.as_ref().map(|r| {
                            format!(
                                "{} of {}",
                                format::bytes_precise(r.memory_used),
                                format::bytes_precise(r.memory_total)
                            )
                        }),
                        colors,
                    ))
                    .child(gauge(
                        "CPU",
                        value(|r| Some(r.cpu)),
                        self.reading.is_some(),
                        None,
                        colors,
                    ))
                    .child(gauge(
                        "GPU",
                        value(|r| r.gpu),
                        self.reading.is_some(),
                        None,
                        colors,
                    )),
            )
            .child(div().border_t_1().border_color(colors.border))
    }

    /// The five apps using the most memory or processor, read only.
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
                h_flex()
                    .gap_2()
                    .py_0p5()
                    .text_sm()
                    .child(icon)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(name),
                    )
                    .child(div().flex_none().text_color(colors.muted).child(figure))
                    .into_any_element()
            })
            .collect();
        let switch = |label: &'static str, which: BusyBy| {
            Button::new(label)
                .xsmall()
                .when(by == which, |b| b.outline())
                .when(by != which, |b| b.ghost())
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.busy_by = which;
                    cx.notify();
                }))
        };
        Some(
            v_flex()
                .id("busy-apps")
                .debug_selector(|| "busy-apps".into())
                .px_4()
                .py_2()
                .gap_1()
                .border_t_1()
                .border_color(colors.border)
                .child(
                    h_flex()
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
                        ),
                )
                .children(rows),
        )
    }
}

impl Render for Swab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        timing("first frame");
        if self.confirm_when_scanned
            && matches!(self.phase, Phase::Ready)
            && self.scanned_at.is_some()
        {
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
        let gauges = self.startup.gauges.then(|| self.gauges(colors));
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
            .when_some(self.note.clone(), |this, note| {
                this.child(
                    div()
                        .mx_4()
                        .mb_2()
                        .text_xs()
                        .text_color(colors.danger)
                        .child(note),
                )
            })
            .child(div().mx_4().border_t_1().border_color(colors.border))
            .child(body)
            .child(footer)
    }
}

/// "65 items · used 17 min ago", or what stands out about the category.
fn category_facts(category: &Category, hidden_only: bool) -> String {
    if hidden_only {
        return "needs Full Disk Access".into();
    }
    let mut facts = Vec::new();
    match category.ticked() {
        None => {
            let ticked = category.items.iter().filter(|i| i.selected).count();
            let tickable = category.items.iter().filter(|i| !i.in_use).count();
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

/// The disk in three parts: used, ready to free (what is ticked), free.
fn disk_bar(space: Option<Space>, ready: u64, colors: Colors) -> impl IntoElement {
    let (used, free, total) = space.map_or((0, 0, 1), |s| (s.used(), s.free, s.total.max(1)));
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
    v_flex()
        .gap_1p5()
        .child(
            h_flex()
                .id("disk-bar")
                .h(px(8.))
                .w_full()
                .gap(px(2.))
                .child(
                    div()
                        .h_full()
                        .rounded_l_full()
                        .bg(colors.muted.opacity(0.55))
                        .w(part(used - ready)),
                )
                .when(ready > 0, |bar| {
                    bar.child(
                        div()
                            .h_full()
                            .bg(gpui_kit::linear_gradient(
                                90.,
                                gpui_kit::linear_color_stop(teal, 0.),
                                gpui_kit::linear_color_stop(blue, 1.),
                            ))
                            .w(part(ready))
                            .min_w(px(4.)),
                    )
                })
                .child(div().h_full().flex_1().rounded_r_full().bg(colors.track)),
        )
        .child(
            h_flex()
                .gap_3()
                .text_xs()
                .text_color(colors.muted)
                .child(legend(colors.muted.opacity(0.55), "Used", used - ready))
                .child(legend(colors.ready, "Can go", ready))
                .child(legend(colors.track, "Free", free)),
        )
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
    v_flex()
        .id("cleaning")
        .debug_selector(|| "cleaning".into())
        .flex_1()
        .p_5()
        .gap_3()
        .child(div().text_lg().font_semibold().child(if stopping {
            "Stopping…"
        } else {
            "Cleaning up…"
        }))
        .child(
            Progress::new("clean-progress")
                .value(share)
                .accessibility_label("Clean-up progress"),
        )
        .child(
            h_flex()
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
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(colors.muted)
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(what),
        )
        .child(
            div().child(
                Button::new("stop")
                    .outline()
                    .label("Stop")
                    .disabled(stopping)
                    .on_click(cx.listener(|this, _, _, cx| this.stop_cleaning(cx))),
            ),
        )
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
    // What went, per category.
    let cleaned = report.cleaned.iter().map(|&(id, name, items, bytes)| {
        let (icon, colour) = brand::category_icon(id);
        h_flex()
            .gap_2p5()
            .py_1()
            .child(tile(icon, colour, 22.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().child(name))
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted)
                            .child(plural(items, "item")),
                    ),
            )
            .child(div().text_sm().flex_none().child(format::bytes(bytes)))
    });
    // What else can be done, one line each.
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
        if report.deleted_bytes > 0 && measured < report.deleted_bytes / 10 * 7 {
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
    v_flex()
        .id("result")
        .debug_selector(|| "result".into())
        .flex_1()
        .px_4()
        .py_4()
        .gap_3()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(Icon::new(IconName::CircleCheck).text_color(colors.ready))
                .child(
                    div()
                        .text_xl()
                        .font_semibold()
                        .child(format!("Freed {}", format::bytes(report.deleted_bytes))),
                ),
        )
        .child(
            v_flex()
                .debug_selector(|| "result-categories".into())
                .children(cleaned),
        )
        .child(div().border_t_1().border_color(colors.border))
        .child(v_flex().gap_1p5().children(next))
        .child(
            div().pt_1().child(
                Button::new("done")
                    .primary()
                    .w_full()
                    .label("Done")
                    .on_click(cx.listener(|this, _, _, cx| this.start_scan(cx))),
            ),
        )
}

/// "Music", "Music and Finder", "Music, Finder and 2 more".
fn names_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

/// A failure in words anyone can act on.
fn plain_why(kind: std::io::ErrorKind) -> String {
    match kind {
        std::io::ErrorKind::PermissionDenied => {
            "macOS didn't allow it. Give Swab Full Disk Access, or leave it.".into()
        }
        _ => "it is in use or locked. Quit the app using it, then scan again.".into(),
    }
}

/// An app's name and icon as the list shows them.
fn look(info: apps::AppInfo) -> AppLook {
    AppLook {
        name: info.name,
        icon: info
            .icon
            .map(|png| Arc::new(Image::from_bytes(ImageFormat::Png, png))),
    }
}

/// The colour of a load: the icon's teal, then its blue, then amber and red as it fills.
fn load_colour(percent: f32) -> Hsla {
    let hex = match percent {
        p if p < 50. => 0x14B8A6,
        p if p < 75. => 0x3B82F6,
        p if p < 90. => 0xE0A030,
        _ => 0xE5484D,
    };
    gpui_kit::rgb(hex).into()
}

/// A gauge: an open ring (three quarters of a circle) filled as far as `value`, the percent inside.
/// `None` once sampled means the source does not report it.
fn gauge(
    label: &'static str,
    value: Option<f32>,
    sampled: bool,
    detail: Option<String>,
    colors: Colors,
) -> impl IntoElement {
    let fill = value.map(|v| v.clamp(0., 100.));
    let track = colors.muted.opacity(0.22);
    let colour = fill.map(load_colour).unwrap_or(colors.muted);
    let ring = gpui_kit::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let centre = bounds.center();
            let radius = bounds.size.width.min(bounds.size.height) / 2. - px(4.);
            let at = |degrees: f32| {
                let rad = degrees.to_radians();
                gpui_kit::point(centre.x + radius * rad.cos(), centre.y + radius * rad.sin())
            };
            let arc = |from: f32, sweep: f32, colour: Hsla, window: &mut Window| {
                if sweep <= 0.5 {
                    return;
                }
                let mut path = gpui_kit::PathBuilder::stroke(px(6.));
                path.move_to(at(from));
                // Two halves, so a ring over half a turn keeps its shape.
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
    // Three equal columns: a long detail is cut, never widens its column.
    v_flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap_0p5()
        .child(
            div().relative().size(px(64.)).child(ring).child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .font_semibold()
                    .child(text),
            ),
        )
        .child(div().text_xs().text_color(colors.muted).child(label))
        .when(sampled && fill.is_none(), |gauge| {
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

/// A category's coloured tile with its icon.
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

/// A key as printed on the keyboard.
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

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// With `SWAB_TIMING=1`, prints once per label how long after the start it happened.
fn timing(label: &'static str) {
    static SEEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    if !cfg!(feature = "capture") || std::env::var_os("SWAB_TIMING").is_none() {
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
mod tests;
