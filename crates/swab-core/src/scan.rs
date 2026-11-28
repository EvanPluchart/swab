//! The read-only scan. It never follows a symbolic link and never writes.
//!
//! Categories are scanned in order and handed over one by one ([`scan_with`]); inside a category the
//! items are measured on a few threads. Each entry costs one `lstat`.

use std::collections::{HashMap, HashSet};
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

use crate::catalog::{Mode, Rule, Safety};

/// Threads that measure items; the machine stays usable meanwhile.
pub const THREADS: usize = 3;

#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    /// The rule's name for this root (a tool's name), if it has one.
    pub label: Option<&'static str>,
    /// Bytes removing it would free: allocated blocks, a hard-linked file counted only when all its
    /// links are inside the item.
    pub size: u64,
    /// The newest modification inside it.
    pub modified: Option<SystemTime>,
    pub selected: bool,
    /// It does not come back by itself (see [`Rule::manual`]).
    pub manual: bool,
    /// Its app is open: it cannot be ticked (see [`Scan::mark_in_use`]).
    pub in_use: bool,
}

#[derive(Clone, Debug)]
pub struct Category {
    pub rule: Rule,
    /// Largest first.
    pub items: Vec<Item>,
    /// Folders that could not be read (no Full Disk Access, for example); left out of the sizes.
    pub skipped: Vec<PathBuf>,
}

impl Category {
    pub fn size(&self) -> u64 {
        self.items.iter().map(|item| item.size).sum()
    }

    /// The newest change among its items.
    pub fn modified(&self) -> Option<SystemTime> {
        self.items.iter().filter_map(|item| item.modified).max()
    }

    pub fn selected_size(&self) -> u64 {
        self.items
            .iter()
            .filter(|item| item.selected)
            .map(|item| item.size)
            .sum()
    }

    /// Among the items that can be ticked: `Some(true)` all ticked, `Some(false)` none, `None` some.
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

    /// Ticks or unticks every item that can be ticked.
    pub fn set_all(&mut self, selected: bool) {
        for item in self.items.iter_mut().filter(|item| !item.in_use) {
            item.selected = selected;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Scan {
    /// Only the categories that found something or could not read a folder.
    pub categories: Vec<Category>,
}

impl Scan {
    pub fn selected_size(&self) -> u64 {
        self.categories.iter().map(Category::selected_size).sum()
    }

    pub fn selected_count(&self) -> usize {
        self.selected().count()
    }

    /// The ticked items, with their rule. An item in use never is, whatever its tick says.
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

    /// Unticks and locks the items of per-app rules whose folder is named after one of `bundle_ids`
    /// (the apps open now): an open app's cache is in use.
    pub fn mark_in_use(&mut self, bundle_ids: &HashSet<String>) {
        for category in self.categories.iter_mut().filter(|c| c.rule.per_app) {
            for item in &mut category.items {
                let named = item.path.file_name().and_then(|name| name.to_str());
                if named.is_some_and(|name| bundle_ids.contains(name)) {
                    item.in_use = true;
                    item.selected = false;
                }
            }
        }
    }

    /// Folders that could not be read, in every category.
    pub fn skipped(&self) -> impl Iterator<Item = &Path> {
        self.categories
            .iter()
            .flat_map(|category| category.skipped.iter().map(PathBuf::as_path))
    }
}

/// What a scan reports while it runs.
pub enum Event<'a> {
    /// An item is being measured now.
    Looking(&'a Path),
    /// A category is complete (it is in the final [`Scan`] too).
    Category(&'a Category),
}

pub fn scan(rules: Vec<Rule>) -> Scan {
    scan_with(rules, THREADS, &|_| {})
}

/// [`scan`], measuring on `threads` threads and reporting as it goes.
pub fn scan_with(rules: Vec<Rule>, threads: usize, on: &(dyn Fn(Event) + Sync)) -> Scan {
    let now = SystemTime::now();
    let mut categories = Vec::new();
    for rule in rules {
        let category = scan_rule(rule, now, threads.max(1), on);
        if !category.items.is_empty() || !category.skipped.is_empty() {
            on(Event::Category(&category));
            categories.push(category);
        }
    }
    Scan { categories }
}

/// An entry to measure: its path, its metadata, its label and whether it starts unticked.
struct Job {
    path: PathBuf,
    meta: Metadata,
    label: Option<&'static str>,
    manual: bool,
}

fn scan_rule(rule: Rule, now: SystemTime, threads: usize, on: &(dyn Fn(Event) + Sync)) -> Category {
    let mut jobs = Vec::new();
    let mut skipped = Vec::new();
    for (index, root) in rule.roots.iter().enumerate() {
        // A missing root is the usual case (no Xcode, no Gradle); a linked root is never entered.
        let Ok(meta) = fs::symlink_metadata(root) else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        match rule.mode {
            Mode::Whole => jobs.push(Job {
                path: root.clone(),
                meta,
                label: rule.labels.get(index).copied(),
                manual: false,
            }),
            Mode::Children => {
                let Ok(entries) = fs::read_dir(root) else {
                    skipped.push(root.clone());
                    continue;
                };
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    if rule.exclude.iter().any(|excluded| name == *excluded) {
                        continue;
                    }
                    let path = entry.path();
                    let Ok(meta) = fs::symlink_metadata(&path) else {
                        continue;
                    };
                    if meta.is_symlink() || !wanted(&rule, &path, &meta, now) {
                        continue;
                    }
                    let manual = rule.manual.iter().any(|m| name == *m);
                    jobs.push(Job {
                        path,
                        meta,
                        label: None,
                        manual,
                    });
                }
            }
        }
    }

    let selected = rule.safety == Safety::Safe;
    let (mut items, more_skipped) = measure_all(&jobs, rule.clones, threads, on);
    skipped.extend(more_skipped);
    for (item, job) in items.iter_mut().zip(&jobs) {
        item.label = job.label;
        item.manual = job.manual;
        item.selected = selected && !job.manual;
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

/// The rule's filter (old installers in Downloads), if it has one.
fn wanted(rule: &Rule, path: &Path, meta: &Metadata, now: SystemTime) -> bool {
    let Some(filter) = &rule.filter else {
        return true;
    };
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let old = meta
        .modified()
        .ok()
        .and_then(|modified| now.duration_since(modified).ok())
        .is_some_and(|age| age >= filter.older_than);
    let matches = filter
        .extensions
        .iter()
        .any(|e| e.eq_ignore_ascii_case(extension));
    meta.is_file() && matches && old
}

/// What one thread has measured: per item, its bytes and newest change; hard-linked files apart.
#[derive(Default)]
struct Tally {
    sizes: Vec<u64>,
    newest: Vec<Option<SystemTime>>,
    /// (item, device, inode) → (links, links seen, bytes)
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

/// Measures every job on `threads` threads, which share the folders still to read, so one big item
/// is spread over all of them. Items come back in the jobs' order.
fn measure_all(
    jobs: &[Job],
    clones: bool,
    threads: usize,
    on: &(dyn Fn(Event) + Sync),
) -> (Vec<Item>, Vec<PathBuf>) {
    let mut first = Tally::new(jobs.len());
    // (item, folder) still to read, and how many are queued or being read.
    let mut folders = Vec::new();
    for (index, job) in jobs.iter().enumerate() {
        first.count(index, &job.path, &job.meta, clones);
        if job.meta.is_dir() {
            folders.push((index, job.path.clone()));
        }
    }
    let pending = AtomicUsize::new(folders.len());
    let queue = Mutex::new(folders);
    let tallies = Mutex::new(vec![first]);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut tally = Tally::new(jobs.len());
                loop {
                    let next = queue.lock().unwrap_or_else(|e| e.into_inner()).pop();
                    let Some((item, folder)) = next else {
                        if pending.load(Ordering::Acquire) == 0 {
                            break;
                        }
                        // Another thread is reading the last folders; they may hand out more.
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
                                    .unwrap_or_else(|e| e.into_inner())
                                    .extend(found);
                            }
                        }
                        Err(_) => tally.skipped.push(folder),
                    }
                    pending.fetch_sub(1, Ordering::AcqRel);
                }
                tallies
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(tally);
            });
        }
    });

    let mut total = Tally::new(jobs.len());
    for tally in tallies.into_inner().unwrap_or_else(|e| e.into_inner()) {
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
            in_use: false,
        })
        .collect();
    (items, total.skipped)
}

/// Bytes removing `path` would free, and its newest modification. Symbolic links count for themselves
/// only. A file with several hard links counts only when all its links are under `path`: otherwise
/// removing `path` frees nothing of it. Unreadable folders go to `skipped`.
pub(crate) fn measure(
    path: &Path,
    meta: &Metadata,
    skipped: &mut Vec<PathBuf>,
) -> (u64, Option<SystemTime>) {
    let mut size = 0;
    let mut newest = None;
    // (device, inode) → (links, links seen here, bytes)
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
    size += linked
        .values()
        .filter(|(links, seen, _)| seen >= links)
        .map(|(_, _, bytes)| bytes)
        .sum::<u64>();
    (size, newest)
}

/// A file (not a folder) with more than one hard link: its identity and its number of links.
#[cfg(unix)]
fn hard_link(meta: &Metadata) -> Option<((u64, u64), u64)> {
    use std::os::unix::fs::MetadataExt as _;
    (!meta.is_dir() && meta.nlink() > 1).then(|| ((meta.dev(), meta.ino()), meta.nlink()))
}

#[cfg(not(unix))]
fn hard_link(_: &Metadata) -> Option<((u64, u64), u64)> {
    None
}

/// The bytes removing a file would give back. On macOS a file cloned from another (APFS copy on write,
/// as pnpm installs packages) shares its blocks: only its private bytes come back.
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

/// The bytes of a file no clone shares, from `getattrlist(ATTR_CMNEXT_PRIVATESIZE)`; `None` when
/// the file system does not say.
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
    (status == 0 && length as usize >= std::mem::size_of::<Answer>())
        .then(|| u64::try_from(private).ok())
        .flatten()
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
