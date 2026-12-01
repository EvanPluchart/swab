use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use swab_core::update::{self as releases, Version};

pub const BUNDLE_ID: &str = "dev.swab.Swab";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

const CURL: &str = "/usr/bin/curl";
const HDIUTIL: &str = "/usr/bin/hdiutil";
const DITTO: &str = "/usr/bin/ditto";
const PLUTIL: &str = "/usr/bin/plutil";
const CODESIGN: &str = "/usr/bin/codesign";
const OPEN: &str = "/usr/bin/open";

const LEFTOVER_PREFIXES: [&str; 2] = ["Swab.app.old-", "Swab.app.new-"];

pub trait Runner: Send + Sync {
    fn output(&self, program: &Path, args: &[OsString]) -> Result<Vec<u8>, String>;
    fn start(&self, program: &Path, args: &[OsString]) -> Result<(), String>;
}

pub struct System;

impl Runner for System {
    fn output(&self, program: &Path, args: &[OsString]) -> Result<Vec<u8>, String> {
        let output = std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|error| format!("{} could not run: {error}", program.display()))?;

        if output.status.success() {
            return Ok(output.stdout);
        }

        let stderr = String::from_utf8_lossy(&output.stderr);
        let why = stderr.lines().next().unwrap_or("").trim();
        Err(
            format!("{} failed ({}) {why}", program.display(), output.status)
                .trim()
                .to_string(),
        )
    }

    fn start(&self, program: &Path, args: &[OsString]) -> Result<(), String> {
        std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(drop)
            .map_err(|error| format!("{} could not start: {error}", program.display()))
    }
}

pub struct Updater {
    pub runner: Arc<dyn Runner>,
    pub bundle: PathBuf,
    pub current: String,
    pub temp: PathBuf,
}

impl std::fmt::Debug for Updater {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Updater")
            .field("bundle", &self.bundle)
            .field("current", &self.current)
            .finish_non_exhaustive()
    }
}

impl Updater {
    pub fn for_this_copy() -> Option<Updater> {
        let exe = std::env::current_exe().ok()?;

        Some(Updater {
            runner: Arc::new(System),
            bundle: installed_bundle(&exe)?,
            current: CURRENT.to_string(),
            temp: std::env::temp_dir(),
        })
    }

    pub fn check(&self) -> Result<Option<Version>, String> {
        let head = self
            .runner
            .output(Path::new(CURL), &releases::check_args(&self.current))?;
        let latest = releases::latest_from_head(&String::from_utf8_lossy(&head))
            .ok_or("GitHub named no release")?;

        Ok(releases::newer(&self.current, latest))
    }

    pub fn update(&self, version: Version) -> Result<(), String> {
        let folder = private_dir(&self.temp, "swab-update")?;

        let done = self
            .download(version, &folder)
            .and_then(|image| self.install(version, &image));
        let _ = fs::remove_dir_all(&folder);

        done
    }

    fn download(&self, version: Version, folder: &Path) -> Result<PathBuf, String> {
        let name = version.artifact();

        let sums_path = folder.join("SHA256SUMS");
        let sums_url = version.download_url("SHA256SUMS");
        let args = releases::download_args(
            &self.current,
            &sums_url,
            &sums_path,
            releases::SUMS_MAX_BYTES,
        );
        self.runner.output(Path::new(CURL), &args)?;

        let sums = fs::read_to_string(&sums_path).map_err(|_| "the checksums could not be read")?;
        let expected = releases::checksum_for(&sums, &name)
            .ok_or_else(|| format!("the release lists no checksum for {name}"))?;

        let image = folder.join(&name);
        let args = releases::download_args(
            &self.current,
            &version.download_url(&name),
            &image,
            releases::ARTIFACT_MAX_BYTES,
        );
        self.runner.output(Path::new(CURL), &args)?;

        if sha256(&image)? != expected {
            return Err("the download does not match its checksum".into());
        }

        Ok(image)
    }

    fn install(&self, version: Version, image: &Path) -> Result<(), String> {
        let parent = self.bundle.parent().ok_or("the app has no folder")?;
        let work = image.parent().ok_or("the download has no folder")?;
        let mount = private_dir(work, "mount")?;
        let pid = std::process::id();
        let staged = parent.join(format!("Swab.app.new-{pid}"));

        let attach = [
            "attach".into(),
            "-nobrowse".into(),
            "-readonly".into(),
            "-noautoopen".into(),
            "-mountpoint".into(),
            mount.clone().into(),
            image.into(),
        ];
        self.runner.output(Path::new(HDIUTIL), &attach)?;

        let copied = self.copy_out(&mount.join("Swab.app"), &staged);

        let detach = ["detach".into(), mount.clone().into(), "-quiet".into()];
        let _ = self.runner.output(Path::new(HDIUTIL), &detach);
        let _ = fs::remove_dir(&mount);

        let checked = copied.and_then(|()| self.check_copy(&staged, version));
        if let Err(error) = checked {
            let _ = fs::remove_dir_all(&staged);
            return Err(error);
        }

        let old = parent.join(format!("Swab.app.old-{pid}"));
        swap_in(&self.bundle, &staged, &old)?;

        let open = ["-n".into(), self.bundle.clone().into()];
        if let Err(error) = self.runner.start(Path::new(OPEN), &open) {
            undo_swap(&self.bundle, &staged, &old);
            let _ = fs::remove_dir_all(&staged);
            return Err(error);
        }

        Ok(())
    }

    fn copy_out(&self, source: &Path, staged: &Path) -> Result<(), String> {
        if !source.join("Contents/MacOS/swab").is_file() {
            return Err("the disk image holds no Swab.app".into());
        }

        self.runner
            .output(Path::new(DITTO), &[source.into(), staged.into()])
            .map(drop)
    }

    fn check_copy(&self, staged: &Path, version: Version) -> Result<(), String> {
        if !staged.join("Contents/MacOS/swab").is_file() {
            return Err("the copied app has no program".into());
        }

        let info = staged.join("Contents/Info.plist");
        let read = |key: &str| -> Result<String, String> {
            let args = [
                "-extract".into(),
                key.into(),
                "raw".into(),
                "-o".into(),
                "-".into(),
                info.clone().into(),
            ];
            let value = self.runner.output(Path::new(PLUTIL), &args)?;
            Ok(String::from_utf8_lossy(&value).trim().to_string())
        };

        if read("CFBundleIdentifier")? != BUNDLE_ID {
            return Err("the downloaded app is not Swab".into());
        }
        if read("CFBundleShortVersionString")? != version.to_string() {
            return Err(format!("the downloaded app is not Swab {version}"));
        }

        let verify = ["--verify".into(), "--strict".into(), staged.into()];
        self.runner
            .output(Path::new(CODESIGN), &verify)
            .map(drop)
            .map_err(|_| "the downloaded app's signature does not hold".to_string())
    }
}

pub fn installed_bundle(exe: &Path) -> Option<PathBuf> {
    let name = |path: Option<&Path>| {
        path.and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
    };

    let program_folder = exe.parent();
    let contents = program_folder.and_then(Path::parent);
    let bundle = contents.and_then(Path::parent)?;

    let laid_out = name(Some(exe)).as_deref() == Some("swab")
        && name(program_folder).as_deref() == Some("MacOS")
        && name(contents).as_deref() == Some("Contents")
        && name(Some(bundle)).as_deref() == Some("Swab.app");
    let translocated = bundle.to_string_lossy().contains("/AppTranslocation/");
    let folder_writable = bundle.parent().is_some_and(writable);

    (laid_out && !translocated && folder_writable).then(|| bundle.to_path_buf())
}

pub fn remove_leftovers(bundle: &Path) {
    let Some(Ok(entries)) = bundle.parent().map(fs::read_dir) else {
        return;
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = LEFTOVER_PREFIXES.iter().any(|prefix| {
            name.strip_prefix(prefix)
                .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|byte| byte.is_ascii_digit()))
        });
        let a_real_folder = fs::symlink_metadata(entry.path())
            .is_ok_and(|meta| meta.is_dir() && !meta.is_symlink());

        if ours && a_real_folder {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn writable(folder: &Path) -> bool {
    let probe = folder.join(format!(".swab-update-probe-{}", std::process::id()));
    fs::create_dir(&probe).is_ok() && fs::remove_dir(&probe).is_ok()
}

fn private_dir(parent: &Path, prefix: &str) -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or_default();
    let folder = parent.join(format!("{prefix}-{}-{stamp}", std::process::id()));

    fs::DirBuilder::new()
        .mode(0o700)
        .create(&folder)
        .map_err(|error| format!("could not make {}: {error}", folder.display()))?;

    Ok(folder)
}

fn sha256(path: &Path) -> Result<[u8; 32], String> {
    let mut file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 16];

    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    Ok(hasher.finalize().into())
}

fn swap_in(current: &Path, new: &Path, old: &Path) -> Result<(), String> {
    fs::rename(current, old).map_err(|error| {
        let _ = fs::remove_dir_all(new);
        format!("could not move {} aside: {error}", current.display())
    })?;

    if let Err(error) = fs::rename(new, current) {
        let _ = fs::rename(old, current);
        let _ = fs::remove_dir_all(new);
        return Err(format!("could not put the new version in place: {error}"));
    }

    Ok(())
}

fn undo_swap(current: &Path, new: &Path, old: &Path) {
    if fs::rename(current, new).is_ok() {
        let _ = fs::rename(old, current);
    }
}

#[cfg(test)]
mod tests;
