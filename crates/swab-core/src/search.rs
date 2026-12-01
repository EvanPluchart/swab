use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::SystemTime;

use crate::catalog::{LargeFiles, Search, Target};

const PACKAGES: [&str; 11] = [
    "app",
    "photoslibrary",
    "fcpbundle",
    "utm",
    "pvm",
    "bundle",
    "logicx",
    "band",
    "imovielibrary",
    "musiclibrary",
    "tvlibrary",
];

pub(crate) struct Found {
    pub path: PathBuf,
    pub meta: Metadata,
    pub label: Option<String>,
}

pub(crate) fn find(
    search: &Search,
    roots: &[PathBuf],
    now: SystemTime,
    threads: usize,
    skipped: &mut Vec<PathBuf>,
) -> Vec<Found> {
    let folders: Vec<Folder> = roots
        .iter()
        .filter(|root| {
            fs::symlink_metadata(root).is_ok_and(|meta| meta.is_dir() && !meta.is_symlink())
        })
        .map(|root| Folder {
            path: root.clone(),
            root: root.clone(),
            depth: 0,
        })
        .collect();

    let walk = Walk {
        queue: Mutex::new(Queue {
            waiting: folders,
            busy: 0,
        }),
        changed: Condvar::new(),
        found: Mutex::new(Vec::new()),
        skipped: Mutex::new(Vec::new()),
    };

    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| walk.work(search, now));
        }
    });

    skipped.extend(walk.skipped.into_inner().unwrap());
    walk.found.into_inner().unwrap()
}

struct Folder {
    path: PathBuf,
    root: PathBuf,
    depth: usize,
}

struct Queue {
    waiting: Vec<Folder>,
    busy: usize,
}

struct Walk {
    queue: Mutex<Queue>,
    changed: Condvar,
    found: Mutex<Vec<Found>>,
    skipped: Mutex<Vec<PathBuf>>,
}

impl Walk {
    fn work(&self, search: &Search, now: SystemTime) {
        loop {
            let folder = {
                let mut queue = self.queue.lock().unwrap();
                loop {
                    if let Some(folder) = queue.waiting.pop() {
                        queue.busy += 1;
                        break folder;
                    }
                    if queue.busy == 0 {
                        self.changed.notify_all();
                        return;
                    }
                    queue = self.changed.wait(queue).unwrap();
                }
            };

            let deeper = self.visit(&folder, search, now);

            let mut queue = self.queue.lock().unwrap();
            queue.waiting.extend(deeper);
            queue.busy -= 1;
            self.changed.notify_all();
        }
    }

    fn visit(&self, folder: &Folder, search: &Search, now: SystemTime) -> Vec<Folder> {
        let Ok(entries) = fs::read_dir(&folder.path) else {
            self.skipped.lock().unwrap().push(folder.path.clone());
            return Vec::new();
        };

        let entries: Vec<fs::DirEntry> = entries.flatten().collect();
        let names: Vec<String> = entries
            .iter()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();

        let mut found = Vec::new();
        let mut deeper = Vec::new();

        for (entry, name) in entries.iter().zip(&names) {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }

            let path = entry.path();

            if file_type.is_file() {
                if let Some(large_files) = &search.large_files
                    && let Some(meta) = large_and_old(&path, large_files, now)
                {
                    found.push(Found {
                        path,
                        meta,
                        label: None,
                    });
                }
                continue;
            }

            if !file_type.is_dir() || search.skip.iter().any(|skip| path.starts_with(skip)) {
                continue;
            }

            if let Some(target) = matching_target(search.targets, name, &names) {
                if search.large_files.is_some() {
                    continue;
                }

                let Ok(meta) = fs::symlink_metadata(&path) else {
                    continue;
                };
                let label = label_for(target, &folder.path, &folder.root);
                found.push(Found {
                    path,
                    meta,
                    label: Some(label),
                });
                continue;
            }

            let hidden = name.starts_with('.');
            let package = is_package(name);
            let deeper_allowed = folder.depth + 1 < search.depth;
            if !hidden && !package && deeper_allowed {
                deeper.push(Folder {
                    path,
                    root: folder.root.clone(),
                    depth: folder.depth + 1,
                });
            }
        }

        self.found.lock().unwrap().extend(found);
        deeper
    }
}

pub(crate) fn still_matches(search: &Search, path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.is_symlink() || search.skip.iter().any(|skip| path.starts_with(skip)) {
        return false;
    }

    if let Some(large_files) = &search.large_files {
        return meta.is_file() && meta.len() >= large_files.at_least;
    }

    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    let Ok(entries) = fs::read_dir(parent) else {
        return false;
    };
    let names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();

    let name = name.to_string_lossy();
    meta.is_dir() && matching_target(search.targets, &name, &names).is_some()
}

fn matching_target<'a>(
    targets: &'a [Target],
    name: &str,
    siblings: &[String],
) -> Option<&'a Target> {
    targets.iter().find(|target| {
        target.folder == name
            && (target.beside.is_empty()
                || target
                    .beside
                    .iter()
                    .any(|marker| siblings.iter().any(|sibling| marks(marker, sibling))))
    })
}

fn marks(marker: &str, sibling: &str) -> bool {
    match marker.strip_prefix("*.") {
        Some(extension) => Path::new(sibling)
            .extension()
            .is_some_and(|found| found == extension),
        None => marker == sibling,
    }
}

fn label_for(target: &Target, folder: &Path, root: &Path) -> String {
    let owner = if target.beside.is_empty() {
        folder
            .strip_prefix(root)
            .ok()
            .and_then(|inside| inside.components().next())
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
    } else {
        folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    };

    match owner {
        Some(owner) => format!("{owner} · {}", target.kind),
        None => target.kind.to_string(),
    }
}

fn is_package(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            PACKAGES
                .iter()
                .any(|package| package.eq_ignore_ascii_case(extension))
        })
}

fn large_and_old(path: &Path, large_files: &LargeFiles, now: SystemTime) -> Option<Metadata> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("");
    let left_out = large_files
        .leave_out
        .iter()
        .any(|left_out| left_out.eq_ignore_ascii_case(extension));
    if left_out {
        return None;
    }

    let meta = fs::symlink_metadata(path).ok()?;
    let age = meta
        .modified()
        .ok()
        .and_then(|modified| now.duration_since(modified).ok());
    let old = age.is_some_and(|age| age >= large_files.older_than);

    (meta.len() >= large_files.at_least && old).then_some(meta)
}

pub(crate) fn simulator_label(device: &Path) -> Option<String> {
    let plist = device.join("device.plist");
    let output = std::process::Command::new("/usr/bin/plutil")
        .args(["-convert", "xml1", "-o", "-"])
        .arg(&plist)
        .output()
        .ok()?;
    let xml = String::from_utf8_lossy(&output.stdout);

    let name = plist_string(&xml, "name")?;
    let runtime = plist_string(&xml, "runtime").unwrap_or_default();
    let version = runtime
        .rsplit('.')
        .next()
        .map(|last| last.replacen('-', " ", 1).replace('-', "."))
        .unwrap_or_default();

    if version.is_empty() {
        Some(name)
    } else {
        Some(format!("{name} · {version}"))
    }
}

fn plist_string(xml: &str, key: &str) -> Option<String> {
    let key_tag = format!("<key>{key}</key>");
    let after_key = &xml[xml.find(&key_tag)? + key_tag.len()..];
    let start = after_key.find("<string>")? + "<string>".len();
    let end = after_key[start..].find("</string>")? + start;

    Some(after_key[start..end].to_string())
}

pub(crate) fn default_toolchain(rustup: &Path) -> Option<String> {
    let settings = fs::read_to_string(rustup.join("settings.toml")).ok()?;

    settings
        .lines()
        .filter_map(|line| line.trim().strip_prefix("default_toolchain"))
        .filter_map(|rest| rest.trim().strip_prefix('='))
        .map(|value| value.trim().trim_matches('"').to_string())
        .next()
}
