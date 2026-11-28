//! The read-only scan. It never follows a symbolic link and never writes.

use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::catalog::{Mode, Rule, Safety};

#[derive(Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    /// Bytes allocated on disk.
    pub size: u64,
    /// The newest modification inside it.
    pub modified: Option<SystemTime>,
    pub selected: bool,
    /// It does not come back by itself (see [`Rule::manual`]).
    pub manual: bool,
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

    pub fn selected_size(&self) -> u64 {
        self.items
            .iter()
            .filter(|item| item.selected)
            .map(|item| item.size)
            .sum()
    }

    /// `Some(true)` all ticked, `Some(false)` none, `None` some.
    pub fn ticked(&self) -> Option<bool> {
        let ticked = self.items.iter().filter(|item| item.selected).count();
        match ticked {
            0 => Some(false),
            n if n == self.items.len() => Some(true),
            _ => None,
        }
    }

    pub fn set_all(&mut self, selected: bool) {
        for item in &mut self.items {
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

    /// The ticked items, with their rule.
    pub fn selected(&self) -> impl Iterator<Item = (&Rule, &Item)> {
        self.categories
            .iter()
            .flat_map(|category| {
                category
                    .items
                    .iter()
                    .map(move |item| (&category.rule, item))
            })
            .filter(|(_, item)| item.selected)
    }
}

pub fn scan(rules: Vec<Rule>) -> Scan {
    let now = SystemTime::now();
    let categories = rules
        .into_iter()
        .map(|rule| scan_rule(rule, now))
        .filter(|category| !category.items.is_empty() || !category.skipped.is_empty())
        .collect();
    Scan { categories }
}

fn scan_rule(rule: Rule, now: SystemTime) -> Category {
    let mut items = Vec::new();
    let mut skipped = Vec::new();
    let selected = rule.safety == Safety::Safe;
    for root in &rule.roots {
        // A missing root is the usual case (no Xcode, no Gradle); a linked root is never entered.
        let Ok(meta) = fs::symlink_metadata(root) else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        match rule.mode {
            Mode::Whole => {
                let (size, modified) = measure(root, &meta, &mut skipped);
                items.push(Item {
                    path: root.clone(),
                    size,
                    modified,
                    selected,
                    manual: false,
                });
            }
            Mode::Children => {
                let entries = match fs::read_dir(root) {
                    Ok(entries) => entries,
                    Err(_) => {
                        skipped.push(root.clone());
                        continue;
                    }
                };
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = entry.file_name();
                    if rule.exclude.iter().any(|excluded| name == *excluded) {
                        continue;
                    }
                    let Ok(meta) = fs::symlink_metadata(&path) else {
                        continue;
                    };
                    if meta.is_symlink() {
                        continue;
                    }
                    if let Some(filter) = &rule.filter {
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
                        if !(meta.is_file() && matches && old) {
                            continue;
                        }
                    }
                    let manual = rule.manual.iter().any(|m| name == *m);
                    let (size, modified) = measure(&path, &meta, &mut skipped);
                    items.push(Item {
                        path,
                        size,
                        modified,
                        selected: selected && !manual,
                        manual,
                    });
                }
            }
        }
    }
    items.retain(|item| item.size > 0);
    items.sort_by_key(|item| std::cmp::Reverse(item.size));
    Category {
        rule,
        items,
        skipped,
    }
}

/// Bytes allocated under `path` and its newest modification. Symbolic links count for themselves only.
/// Unreadable folders go to `skipped`.
// ponytail: hard links are counted once per link, so a pnpm store can look bigger than it frees.
pub(crate) fn measure(
    path: &Path,
    meta: &Metadata,
    skipped: &mut Vec<PathBuf>,
) -> (u64, Option<SystemTime>) {
    let mut size = 0;
    let mut newest = None;
    let mut stack = vec![(path.to_path_buf(), meta.clone())];
    while let Some((path, meta)) = stack.pop() {
        size += allocated(&meta);
        newest = newest.max(meta.modified().ok());
        if !meta.is_dir() {
            continue;
        }
        match fs::read_dir(&path) {
            Ok(entries) => {
                for entry in entries.flatten() {
                    if let Ok(meta) = fs::symlink_metadata(entry.path()) {
                        stack.push((entry.path(), meta));
                    }
                }
            }
            Err(_) => skipped.push(path),
        }
    }
    (size, newest)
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
