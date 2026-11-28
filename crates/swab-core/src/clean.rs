//! The clean-up: only ticked items, each re-checked right before it goes.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::catalog::{Action, Mode, Rule};
use crate::scan::{Scan, measure};

#[derive(Debug, Default)]
pub struct Outcome {
    /// Bytes removed for good or moved to the Trash.
    pub freed: u64,
    pub removed: usize,
    /// Of those, what went to the Trash (and can be brought back).
    pub trashed: usize,
    pub trashed_bytes: u64,
    pub failures: Vec<Failure>,
    /// What went, per rule in the order met: (rule id, items, bytes).
    pub by_rule: Vec<(&'static str, usize, u64)>,
    /// The clean-up was stopped before the end; what was not reached is untouched.
    pub stopped: bool,
}

#[derive(Debug)]
pub struct Failure {
    pub path: PathBuf,
    pub kind: io::ErrorKind,
    pub message: String,
}

/// Where a clean-up stands, after each item.
#[derive(Clone, Copy, Debug)]
pub struct Progress<'a> {
    /// Ticked items handled so far, of `total`.
    pub done: usize,
    pub total: usize,
    /// The item being handled.
    pub path: &'a Path,
    pub freed: u64,
}

/// Cleans the ticked items of `scan`, with the system's Trash.
pub fn clean(scan: &Scan) -> Outcome {
    clean_with(scan, &system_trash, &AtomicBool::new(false), &mut |_| {})
}

/// [`clean`] with another Trash (tests use a temporary folder), a stop switch checked before each
/// removal, and a report after each item.
pub fn clean_with(
    scan: &Scan,
    trash: &dyn Fn(&Path) -> io::Result<()>,
    stop: &AtomicBool,
    on_progress: &mut dyn FnMut(Progress),
) -> Outcome {
    let mut outcome = Outcome::default();
    let total = scan.selected_count();
    for (done, (rule, item)) in scan.selected().enumerate() {
        if stop.load(Ordering::Relaxed) {
            outcome.stopped = true;
            break;
        }
        on_progress(Progress {
            done,
            total,
            path: &item.path,
            freed: outcome.freed,
        });
        // Whole: the item is a root, emptied and kept. Children: the item is inside a root.
        let targets = match rule.mode {
            Mode::Children => vec![(item.path.clone(), item.size)],
            Mode::Whole => {
                if !rule.roots.contains(&item.path) {
                    outcome.fail(&item.path, refused("not one of its rule's folders"));
                    continue;
                }
                match children(&item.path) {
                    Ok(children) => children,
                    Err(error) => {
                        outcome.fail(&item.path, error);
                        continue;
                    }
                }
            }
        };
        for (target, size) in targets {
            if stop.load(Ordering::Relaxed) {
                outcome.stopped = true;
                break;
            }
            match remove(rule, &target, trash) {
                Ok(()) => {
                    outcome.freed += size;
                    outcome.removed += 1;
                    match outcome.by_rule.iter_mut().find(|(id, _, _)| *id == rule.id) {
                        Some((_, items, bytes)) => {
                            *items += 1;
                            *bytes += size;
                        }
                        None => outcome.by_rule.push((rule.id, 1, size)),
                    }
                    if rule.action == Action::Trash {
                        outcome.trashed += 1;
                        outcome.trashed_bytes += size;
                    }
                }
                // Gone meanwhile: nothing to do, nothing freed.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => outcome.fail(&target, error),
            }
        }
        if outcome.stopped {
            break;
        }
    }
    if !outcome.stopped {
        on_progress(Progress {
            done: total,
            total,
            path: Path::new(""),
            freed: outcome.freed,
        });
    }
    outcome
}

impl Outcome {
    fn fail(&mut self, path: &Path, error: io::Error) {
        self.failures.push(Failure {
            path: path.to_path_buf(),
            kind: error.kind(),
            message: error.to_string(),
        });
    }
}

fn children(root: &Path) -> io::Result<Vec<(PathBuf, u64)>> {
    let mut ignored = Vec::new();
    let mut children = Vec::new();
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        let meta = fs::symlink_metadata(&path)?;
        let (size, _) = measure(&path, &meta, &mut ignored);
        children.push((path, size));
    }
    Ok(children)
}

fn remove(rule: &Rule, target: &Path, trash: &dyn Fn(&Path) -> io::Result<()>) -> io::Result<()> {
    check_inside(target, &rule.roots)?;
    let meta = fs::symlink_metadata(target)?;
    if meta.is_symlink() {
        return Err(refused("a symbolic link is never removed"));
    }
    match rule.action {
        Action::Trash => trash(target),
        // Neither follows a symbolic link inside the folder.
        Action::Delete if meta.is_dir() => fs::remove_dir_all(target),
        Action::Delete => fs::remove_file(target),
    }
}

/// `target` is strictly inside one of `roots`, as written and once its parent's links are resolved; the
/// root itself is not a symbolic link.
pub fn check_inside(target: &Path, roots: &[PathBuf]) -> io::Result<()> {
    let plain = target.is_absolute()
        && target
            .components()
            .all(|c| matches!(c, Component::RootDir | Component::Normal(_)));
    if !plain {
        return Err(refused("not a plain absolute path"));
    }
    let parent = target.parent().ok_or_else(|| refused("no parent folder"))?;
    let real_parent = parent.canonicalize()?;
    let inside = roots.iter().any(|root| {
        target.starts_with(root)
            && target != root
            && fs::symlink_metadata(root).is_ok_and(|meta| !meta.is_symlink())
            && root
                .canonicalize()
                .is_ok_and(|real_root| real_parent.starts_with(real_root))
    });
    if inside {
        Ok(())
    } else {
        Err(refused("outside its rule's folders"))
    }
}

fn refused(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, format!("refused: {why}"))
}

#[cfg(target_os = "macos")]
/// Moves `path` to the Trash of its volume, as Finder does.
pub fn system_trash(path: &Path) -> io::Result<()> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let path = path
        .to_str()
        .ok_or_else(|| refused("the path is not UTF-8"))?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| io::Error::other(error.localizedDescription().to_string()))
}

#[cfg(not(target_os = "macos"))]
pub fn system_trash(_: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "no Trash on this platform yet",
    ))
}
