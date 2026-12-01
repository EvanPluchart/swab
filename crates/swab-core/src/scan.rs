use std::collections::{HashMap, HashSet};
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

use crate::catalog::{Action, Mode, Rule, Safety, Tool};
use crate::search;

pub const THREADS: usize = 3;

#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    pub label: Option<String>,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub selected: bool,
    pub manual: bool,
    pub slow: bool,
    pub in_use: bool,
    pub being_built: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Running {
    pub bundle_ids: HashSet<String>,
    pub names: HashSet<String>,
}

pub fn keeps(kept: &[String], name: &str) -> bool {
    kept.iter()
        .any(|kept_name| name == kept_name || name.starts_with(&format!("{kept_name}-")))
}

#[derive(Clone, Debug)]
pub struct Category {
    pub rule: Rule,
    pub items: Vec<Item>,
    pub skipped: Vec<PathBuf>,
}

impl Category {
    pub fn size(&self) -> u64 {
        self.items.iter().map(|item| item.size).sum()
    }

    pub fn modified(&self) -> Option<SystemTime> {
        self.items.iter().filter_map(|item| item.modified).max()
    }

    pub fn selected_size(&self) -> u64 {
        let ticked_items = self.items.iter().filter(|item| item.selected);

        ticked_items.map(|item| item.size).sum()
    }

    pub fn ticked(&self) -> Option<bool> {
        let (mut ticked, mut tickable) = (0, 0);

        for item in self.items.iter().filter(|item| !item.in_use) {
            tickable += 1;
            ticked += usize::from(item.selected);
        }

        match ticked {
            0 => Some(false),
            n if n == tickable => Some(true),
            _ => None,
        }
    }

    pub fn set_all(&mut self, selected: bool) {
        for item in self.items.iter_mut().filter(|item| !item.in_use) {
            item.selected = selected;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Scan {
    pub categories: Vec<Category>,
}

impl Scan {
    pub fn selected_size(&self) -> u64 {
        self.categories.iter().map(Category::selected_size).sum()
    }

    pub fn selected_count(&self) -> usize {
        self.selected().count()
    }

    pub fn selected(&self) -> impl Iterator<Item = (&Rule, &Item)> {
        self.categories
            .iter()
            .flat_map(|category| {
                category
                    .items
                    .iter()
                    .map(move |item| (&category.rule, item))
            })
            .filter(|(_, item)| item.selected && !item.in_use)
    }

    pub fn mark_in_use(&mut self, running: &Running) {
        for category in &mut self.categories {
            let rule = &category.rule;
            let app_running = rule
                .locked_by
                .iter()
                .any(|bundle_id| running.bundle_ids.contains(*bundle_id));

            for item in &mut category.items {
                let folder_name = item.path.file_name().and_then(|name| name.to_str());
                let open_by_bundle_id = rule.per_app
                    && folder_name.is_some_and(|name| running.bundle_ids.contains(name));

                let app_folder = rule
                    .roots
                    .iter()
                    .find_map(|root| item.path.strip_prefix(root).ok())
                    .and_then(|inside| inside.components().next())
                    .map(|component| component.as_os_str().to_string_lossy().into_owned());
                let open_by_name = rule.per_app_name
                    && app_folder.is_some_and(|folder| {
                        running
                            .names
                            .iter()
                            .any(|name| name.eq_ignore_ascii_case(&folder))
                    });

                if app_running || open_by_bundle_id || open_by_name {
                    item.in_use = true;
                    item.selected = false;
                }
            }
        }
    }

    pub fn skipped(&self) -> impl Iterator<Item = &Path> {
        self.categories
            .iter()
            .flat_map(|category| category.skipped.iter().map(PathBuf::as_path))
    }
}

pub enum Event<'a> {
    Looking(&'a Path),
    Category(&'a Category),
}

pub fn scan(rules: Vec<Rule>) -> Scan {
    scan_with(rules, THREADS, &|_| {})
}

pub fn scan_with(rules: Vec<Rule>, threads: usize, on: &(dyn Fn(Event) + Sync)) -> Scan {
    let now = SystemTime::now();
    let mut categories = Vec::new();

    for rule in rules {
        let category = scan_rule(rule, now, threads.max(1), on);

        let found_something = !category.items.is_empty() || !category.skipped.is_empty();
        if found_something {
            on(Event::Category(&category));
            categories.push(category);
        }
    }

    Scan { categories }
}

struct Job {
    path: PathBuf,
    meta: Metadata,
    label: Option<String>,
    manual: bool,
    slow: bool,
}

fn scan_rule(rule: Rule, now: SystemTime, threads: usize, on: &(dyn Fn(Event) + Sync)) -> Category {
    let mut jobs = Vec::new();
    let mut skipped = Vec::new();

    if let Mode::Search(search) = &rule.mode {
        for found in search::find(search, &rule.roots, now, threads, &mut skipped) {
            jobs.push(Job {
                path: found.path,
                meta: found.meta,
                label: found.label,
                manual: false,
                slow: false,
            });
        }
    }

    for (index, root) in rule.roots.iter().enumerate() {
        let Ok(meta) = fs::symlink_metadata(root) else {
            continue;
        };

        if rule.mode == Mode::Paths {
            if !meta.is_symlink() {
                let label = rule
                    .labels
                    .get(index)
                    .map(|label| label.to_string())
                    .or_else(|| {
                        root.file_stem()
                            .map(|stem| stem.to_string_lossy().into_owned())
                    });
                jobs.push(Job {
                    path: root.clone(),
                    meta,
                    label,
                    manual: false,
                    slow: false,
                });
            }
            continue;
        }

        if !meta.is_dir() {
            continue;
        }

        match &rule.mode {
            Mode::Search(_) | Mode::Paths => {}
            Mode::Whole => jobs.push(Job {
                path: root.clone(),
                meta,
                label: rule.labels.get(index).map(|label| label.to_string()),
                manual: false,
                slow: false,
            }),
            Mode::Children => {
                let Ok(entries) = fs::read_dir(root) else {
                    skipped.push(root.clone());
                    continue;
                };

                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let not_a_device = rule.action == Action::Command(Tool::Simulator)
                        && !crate::clean::is_device_id(&name.to_string_lossy());
                    if not_a_device {
                        continue;
                    }

                    let excluded = rule.exclude.iter().any(|excluded| name == *excluded);
                    let kept = keeps(&rule.keep, &name.to_string_lossy());
                    if excluded || kept {
                        continue;
                    }

                    let path = entry.path();
                    let Ok(meta) = fs::symlink_metadata(&path) else {
                        continue;
                    };

                    let measured = !meta.is_symlink() && wanted(&rule, &path, &meta, now);
                    if !measured {
                        continue;
                    }

                    let manual = rule.manual.iter().any(|manual_name| name == *manual_name);
                    let slow = rule.slow.iter().any(|slow_name| name == *slow_name);
                    let label = match rule.action {
                        Action::Command(Tool::Simulator) => search::simulator_label(&path),
                        _ => None,
                    };
                    jobs.push(Job {
                        path,
                        meta,
                        label,
                        manual,
                        slow,
                    });
                }
            }
        }
    }

    let selected = rule.safety == Safety::Safe;
    let (mut items, more_skipped) = measure_all(&jobs, rule.clones, threads, on);
    skipped.extend(more_skipped);

    let recent_lock = match &rule.mode {
        Mode::Search(search) => search.recent_lock,
        _ => None,
    };

    for (item, job) in items.iter_mut().zip(&jobs) {
        item.label = job.label.clone();
        item.manual = job.manual;
        item.slow = job.slow;

        let age = item
            .modified
            .map(|modified| now.duration_since(modified).unwrap_or_default());
        item.being_built = recent_lock.zip(age).is_some_and(|(lock, age)| age < lock);
        item.in_use = item.being_built;

        item.selected = selected && !job.manual && !job.slow && !item.being_built;
    }

    items.retain(|item| item.size > 0);
    items.sort_by_key(|item| std::cmp::Reverse(item.size));
    skipped.sort();

    Category {
        rule,
        items,
        skipped,
    }
}

fn wanted(rule: &Rule, path: &Path, meta: &Metadata, now: SystemTime) -> bool {
    let Some(filter) = &rule.filter else {
        return true;
    };

    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("");
    let matches = filter
        .extensions
        .iter()
        .any(|wanted_extension| wanted_extension.eq_ignore_ascii_case(extension));

    let modified = meta.modified().ok();
    let age = modified.and_then(|modified| now.duration_since(modified).ok());
    let old = age.is_some_and(|age| age >= filter.older_than);

    meta.is_file() && matches && old
}

#[derive(Default)]
struct Tally {
    sizes: Vec<u64>,
    newest: Vec<Option<SystemTime>>,
    linked: HashMap<(usize, u64, u64), (u64, u64, u64)>,
    skipped: Vec<PathBuf>,
}

impl Tally {
    fn new(items: usize) -> Self {
        Self {
            sizes: vec![0; items],
            newest: vec![None; items],
            ..Self::default()
        }
    }

    fn count(&mut self, item: usize, path: &Path, meta: &Metadata, clones: bool) {
        self.newest[item] = self.newest[item].max(meta.modified().ok());

        match hard_link(meta) {
            Some(((dev, ino), links)) => {
                let entry =
                    self.linked
                        .entry((item, dev, ino))
                        .or_insert((links, 0, allocated(meta)));
                entry.1 += 1;
            }
            None if clones => self.sizes[item] += own_bytes(path, meta),
            None => self.sizes[item] += allocated(meta),
        }
    }
}

fn measure_all(
    jobs: &[Job],
    clones: bool,
    threads: usize,
    on: &(dyn Fn(Event) + Sync),
) -> (Vec<Item>, Vec<PathBuf>) {
    let mut first = Tally::new(jobs.len());
    let mut folders_to_read = Vec::new();

    for (index, job) in jobs.iter().enumerate() {
        first.count(index, &job.path, &job.meta, clones);

        if job.meta.is_dir() {
            folders_to_read.push((index, job.path.clone()));
        }
    }

    let pending = AtomicUsize::new(folders_to_read.len());
    let queue = Mutex::new(folders_to_read);
    let tallies = Mutex::new(vec![first]);

    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut tally = Tally::new(jobs.len());

                loop {
                    let next = queue
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .pop();

                    let Some((item, folder)) = next else {
                        if pending.load(Ordering::Acquire) == 0 {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(1));
                        continue;
                    };

                    on(Event::Looking(&folder));

                    match fs::read_dir(&folder) {
                        Ok(entries) => {
                            let mut found = Vec::new();

                            for entry in entries.flatten() {
                                let path = entry.path();
                                let Ok(meta) = fs::symlink_metadata(&path) else {
                                    continue;
                                };

                                tally.count(item, &path, &meta, clones);

                                if meta.is_dir() {
                                    found.push((item, path));
                                }
                            }

                            if !found.is_empty() {
                                pending.fetch_add(found.len(), Ordering::AcqRel);
                                queue
                                    .lock()
                                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                                    .extend(found);
                            }
                        }
                        Err(_) => tally.skipped.push(folder),
                    }

                    pending.fetch_sub(1, Ordering::AcqRel);
                }

                tallies
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push(tally);
            });
        }
    });

    let mut total = Tally::new(jobs.len());
    let finished_tallies = tallies
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    for tally in finished_tallies {
        for item in 0..jobs.len() {
            total.sizes[item] += tally.sizes[item];
            total.newest[item] = total.newest[item].max(tally.newest[item]);
        }

        for (key, (links, seen, bytes)) in tally.linked {
            let entry = total.linked.entry(key).or_insert((links, 0, bytes));
            entry.1 += seen;
        }

        total.skipped.extend(tally.skipped);
    }

    for ((item, _, _), (links, seen, bytes)) in &total.linked {
        if seen >= links {
            total.sizes[*item] += bytes;
        }
    }

    let items = jobs
        .iter()
        .enumerate()
        .map(|(index, job)| Item {
            path: job.path.clone(),
            label: None,
            size: total.sizes[index],
            modified: total.newest[index],
            selected: false,
            manual: false,
            slow: false,
            in_use: false,
            being_built: false,
        })
        .collect();

    (items, total.skipped)
}

pub(crate) fn measure(
    path: &Path,
    meta: &Metadata,
    skipped: &mut Vec<PathBuf>,
) -> (u64, Option<SystemTime>) {
    let mut size = 0;
    let mut newest = None;
    let mut linked: HashMap<(u64, u64), (u64, u64, u64)> = HashMap::new();
    let mut stack = vec![(path.to_path_buf(), meta.clone())];

    while let Some((path, meta)) = stack.pop() {
        newest = newest.max(meta.modified().ok());

        match hard_link(&meta) {
            Some((key, links)) => {
                let entry = linked.entry(key).or_insert((links, 0, allocated(&meta)));
                entry.1 += 1;
            }
            None => size += allocated(&meta),
        }

        if !meta.is_dir() {
            continue;
        }

        match fs::read_dir(&path) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Ok(meta) = fs::symlink_metadata(&path) {
                        stack.push((path, meta));
                    }
                }
            }
            Err(_) => skipped.push(path),
        }
    }

    let fully_inside = linked.values().filter(|(links, seen, _)| seen >= links);
    size += fully_inside.map(|(_, _, bytes)| bytes).sum::<u64>();

    (size, newest)
}

#[cfg(unix)]
fn hard_link(meta: &Metadata) -> Option<((u64, u64), u64)> {
    use std::os::unix::fs::MetadataExt as _;

    (!meta.is_dir() && meta.nlink() > 1).then(|| ((meta.dev(), meta.ino()), meta.nlink()))
}

#[cfg(not(unix))]
fn hard_link(_: &Metadata) -> Option<((u64, u64), u64)> {
    None
}

pub fn own_bytes(path: &Path, meta: &Metadata) -> u64 {
    #[cfg(target_os = "macos")]
    if meta.is_file()
        && let Some(private) = private_bytes(path)
    {
        return private;
    }

    let _ = path;
    allocated(meta)
}

#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "getattrlist has no safe binding; the buffer is sized and owned here"
)]
pub fn private_bytes(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt as _;

    #[repr(C, packed(4))]
    struct Answer {
        length: u32,
        private: libc::off_t,
    }

    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut list = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: 0,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: libc::ATTR_CMNEXT_PRIVATESIZE,
    };
    let mut answer = Answer {
        length: 0,
        private: 0,
    };

    // SAFETY: `path` is a NUL-terminated string, `list` and `answer` live for the call, and the
    // size given is `answer`'s, so the kernel writes inside it.
    let status = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            (&raw mut list).cast(),
            (&raw mut answer).cast(),
            std::mem::size_of::<Answer>(),
            libc::FSOPT_NOFOLLOW | libc::FSOPT_ATTR_CMN_EXTENDED,
        )
    };

    let (length, private) = (answer.length, answer.private);
    let answered = status == 0 && length as usize >= std::mem::size_of::<Answer>();

    answered.then(|| u64::try_from(private).ok()).flatten()
}

#[cfg(unix)]
fn allocated(meta: &Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt as _;

    meta.blocks() * 512
}

#[cfg(not(unix))]
fn allocated(meta: &Metadata) -> u64 {
    meta.len()
}
