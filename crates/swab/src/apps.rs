//! Apps as people know them: a cache folder named `com.brave.Browser` shows "Brave Browser" and its
//! icon, resolved by macOS; the apps open now; a readable name when macOS knows no such app.

use std::collections::HashSet;
use std::path::Path;

/// An app macOS knows by its bundle id.
#[derive(Clone, Debug)]
pub struct AppInfo {
    pub name: String,
    /// The app's icon as PNG, about 64 pixels wide.
    pub icon: Option<Vec<u8>>,
}

/// The bundle ids of the apps open now.
#[cfg(target_os = "macos")]
pub fn running() -> HashSet<String> {
    use objc2_app_kit::NSWorkspace;
    NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .filter_map(|app| app.bundleIdentifier().map(|id| id.to_string()))
        .collect()
}

#[cfg(not(target_os = "macos"))]
pub fn running() -> HashSet<String> {
    HashSet::new()
}

/// The installed app with this bundle id: its name as Finder shows it, and its icon.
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

/// The app at this bundle path: its name as Finder shows it, and its icon.
#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "NSBitmapImageRep's PNG export takes a properties dictionary it cannot type-check"
)]
pub fn resolve_path(bundle: &Path) -> Option<AppInfo> {
    use objc2::AnyThread as _;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSWorkspace};
    use objc2_foundation::{NSDictionary, NSFileManager, NSSize, NSString};
    let path = NSString::from_str(bundle.to_str()?);
    if !bundle.exists() {
        return None;
    }
    let name = NSFileManager::defaultManager()
        .displayNameAtPath(&path)
        .to_string();
    let name = name.strip_suffix(".app").unwrap_or(&name).to_string();
    // One representation near 64 pixels, so the image stays small.
    let full = NSWorkspace::sharedWorkspace().iconForFile(&path);
    let reps = full.representations();
    let rep = reps
        .iter()
        .min_by_key(|rep| (rep.pixelsWide() - 64).abs())?;
    let small = NSImage::initWithSize(NSImage::alloc(), NSSize::new(32.0, 32.0));
    small.addRepresentation(&rep);
    let icon = small
        .TIFFRepresentation()
        .and_then(|tiff| NSBitmapImageRep::imageRepWithData(&tiff))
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

/// The Mac's name, as set in Sharing settings (read once, when the window is made).
#[cfg(target_os = "macos")]
pub fn mac_name() -> Option<String> {
    let output = std::process::Command::new("/usr/sbin/scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()?;
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !name.is_empty()).then_some(name)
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

/// A readable name for a folder when no app is found: `org.mozilla.firefox` → "Firefox",
/// `node-gyp` → "Node gyp", `Homebrew` stays "Homebrew".
pub fn readable_name(folder: &Path) -> String {
    let name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    // Folders whose name says little to most people.
    const KNOWN: [(&str, &str); 8] = [
        ("ms-playwright", "Playwright browsers"),
        ("ms-playwright-go", "Playwright browsers (Go)"),
        ("pypoetry", "Poetry environments"),
        ("puppeteer", "Puppeteer browsers"),
        ("electron", "Electron downloads"),
        ("DiagnosticReports", "Crash reports"),
        ("CrashReporter", "Crash reporter"),
        ("CoreSimulator", "Simulators"),
    ];
    if let Some((_, known)) = KNOWN.iter().find(|(folder, _)| *folder == name) {
        return known.to_string();
    }
    let name = name.trim_start_matches('.');
    let parts: Vec<&str> = name.split('.').filter(|part| !part.is_empty()).collect();
    const PREFIXES: [&str; 10] = [
        "com", "org", "net", "io", "dev", "app", "co", "me", "de", "fr",
    ];
    // A bundle id has at least three parts (`com.vendor.App`); `app.log` is a file's name.
    let base = if parts.len() >= 3 && PREFIXES.contains(&parts[0].to_ascii_lowercase().as_str()) {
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

    /// Finder is always installed and always open.
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_names_apps_and_says_which_are_open() {
        let finder = resolve("com.apple.finder").expect("Finder is installed");
        assert_eq!(finder.name, "Finder");
        let png = finder.icon.expect("Finder has an icon");
        assert_eq!(&png[1..4], b"PNG");
        assert!(resolve("com.example.not-an-app").is_none());
        assert!(running().contains("com.apple.finder"));
    }
}
