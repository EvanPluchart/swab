use std::path::Path;

use swab_core::Running;

#[derive(Clone, Debug)]
pub struct AppInfo {
    pub name: String,
    pub icon: Option<Vec<u8>>,
}

#[cfg(target_os = "macos")]
pub fn running() -> Running {
    use objc2_app_kit::NSWorkspace;

    let mut running = Running::default();
    for app in NSWorkspace::sharedWorkspace().runningApplications().iter() {
        if let Some(id) = app.bundleIdentifier() {
            running.bundle_ids.insert(id.to_string());
        }
        if let Some(name) = app.localizedName() {
            running.names.insert(name.to_string());
        }
        for url in [app.bundleURL(), app.executableURL()].into_iter().flatten() {
            let stem = url.path().and_then(|path| {
                Path::new(&path.to_string())
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
            });
            if let Some(stem) = stem {
                running.names.insert(stem);
            }
        }
    }

    running
}

#[cfg(not(target_os = "macos"))]
pub fn running() -> Running {
    Running::default()
}

#[cfg(target_os = "macos")]
pub fn resolve(bundle_id: &str) -> Option<AppInfo> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::NSString;

    if !bundle_id.contains('.') {
        return None;
    }

    let url = NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))?;

    resolve_path(Path::new(&url.path()?.to_string()))
}

#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "an untyped PNG properties dictionary")]
pub fn resolve_path(bundle: &Path) -> Option<AppInfo> {
    use objc2::AnyThread as _;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSWorkspace};
    use objc2_foundation::{NSDictionary, NSFileManager, NSSize, NSString};

    const ICON_PIXELS: isize = 64;

    let path = NSString::from_str(bundle.to_str()?);
    if !bundle.exists() {
        return None;
    }

    let display_name = NSFileManager::defaultManager()
        .displayNameAtPath(&path)
        .to_string();
    let name = display_name
        .strip_suffix(".app")
        .unwrap_or(&display_name)
        .to_string();

    let full_icon = NSWorkspace::sharedWorkspace().iconForFile(&path);
    let representations = full_icon.representations();
    let nearest = representations
        .iter()
        .min_by_key(|representation| (representation.pixelsWide() - ICON_PIXELS).abs())?;
    let small = NSImage::initWithSize(NSImage::alloc(), NSSize::new(32.0, 32.0));
    small.addRepresentation(&nearest);

    let bitmap = small
        .TIFFRepresentation()
        .and_then(|tiff| NSBitmapImageRep::imageRepWithData(&tiff));
    let icon = bitmap
        .and_then(|bitmap| {
            // SAFETY: an empty dictionary is a valid properties argument (no options).
            unsafe {
                bitmap.representationUsingType_properties(
                    NSBitmapImageFileType::PNG,
                    &NSDictionary::new(),
                )
            }
        })
        .map(|png| png.to_vec());

    Some(AppInfo { name, icon })
}

#[cfg(target_os = "macos")]
pub fn mac_name() -> Option<String> {
    let output = std::process::Command::new("/usr/sbin/scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()?;
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();

    let is_set = output.status.success() && !name.is_empty();
    is_set.then_some(name)
}

#[cfg(not(target_os = "macos"))]
pub fn mac_name() -> Option<String> {
    None
}

#[cfg(not(target_os = "macos"))]
pub fn resolve_path(_: &Path) -> Option<AppInfo> {
    None
}

#[cfg(not(target_os = "macos"))]
pub fn resolve(_: &str) -> Option<AppInfo> {
    None
}

const PLAIN_NAMES: [(&str, &str); 8] = [
    ("ms-playwright", "Playwright browsers"),
    ("ms-playwright-go", "Playwright browsers (Go)"),
    ("pypoetry", "Poetry environments"),
    ("puppeteer", "Puppeteer browsers"),
    ("electron", "Electron downloads"),
    ("DiagnosticReports", "Crash reports"),
    ("CrashReporter", "Crash reporter"),
    ("CoreSimulator", "Simulators"),
];

const BUNDLE_ID_PREFIXES: [&str; 10] = [
    "com", "org", "net", "io", "dev", "app", "co", "me", "de", "fr",
];

pub fn readable_name(folder: &Path) -> String {
    let name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    let plain_name = PLAIN_NAMES.iter().find(|(folder, _)| *folder == name);
    if let Some((_, plain)) = plain_name {
        return plain.to_string();
    }

    let name = name.trim_start_matches('.');
    let parts: Vec<&str> = name.split('.').filter(|part| !part.is_empty()).collect();
    let has_bundle_id_prefix = parts
        .first()
        .is_some_and(|first| BUNDLE_ID_PREFIXES.contains(&first.to_ascii_lowercase().as_str()));
    let is_bundle_id = parts.len() >= 3 && has_bundle_id_prefix;
    let base = if is_bundle_id {
        parts[parts.len() - 1]
    } else {
        name
    };

    let words = base.replace(['-', '_'], " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::from("Unnamed folder"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_names_without_an_app() {
        let name = |folder: &str| readable_name(Path::new(folder));

        assert_eq!(name("/c/org.mozilla.firefox"), "Firefox");
        assert_eq!(name("/c/com.example.SomeTool"), "SomeTool");
        assert_eq!(name("/c/node-gyp"), "Node gyp");
        assert_eq!(name("/c/Homebrew"), "Homebrew");
        assert_eq!(name("/c/.npm"), "Npm");
        assert_eq!(name("/c/fsck_hfs.log"), "Fsck hfs.log");
        assert_eq!(name("/c/ms-playwright"), "Playwright browsers");
        assert_eq!(name("/c/app.log"), "App.log");
        assert_eq!(name("/c/DiagnosticReports"), "Crash reports");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_names_apps_and_says_which_are_open() {
        let finder = resolve("com.apple.finder").expect("Finder is installed");
        assert_eq!(finder.name, "Finder");

        let png = finder.icon.expect("Finder has an icon");
        assert_eq!(&png[1..4], b"PNG");

        assert!(resolve("com.example.not-an-app").is_none());
        let running = running();
        assert!(running.bundle_ids.contains("com.apple.finder"));
        assert!(running.names.contains("Finder"));
    }
}
