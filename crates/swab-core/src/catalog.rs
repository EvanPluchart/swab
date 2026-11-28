//! What Swab looks at. One function per platform; v1 has macOS only (D-005).

use std::path::{Path, PathBuf};
use std::time::Duration;

/// How sure Swab is that an item can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Safety {
    /// It regenerates by itself: ticked by default.
    Safe,
    /// The user's own files: unticked by default.
    Review,
}

/// What cleaning an item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Removed for good, so the space comes back at once.
    Delete,
    /// Moved to the Trash.
    Trash,
}

/// How a rule's folders turn into items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Each entry of a folder is one item (each app's cache, each DerivedData project).
    Children,
    /// Each folder is one item; cleaning it empties it and keeps the folder.
    Whole,
}

/// Only the entries that match: files with one of these extensions, unmodified for this long.
#[derive(Clone, Debug)]
pub struct Filter {
    pub extensions: &'static [&'static str],
    pub older_than: Duration,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub id: &'static str,
    /// Everyday words: no jargon.
    pub name: &'static str,
    pub description: &'static str,
    /// "What is this?": what it is and what happens once it is removed.
    pub details: &'static str,
    pub safety: Safety,
    pub action: Action,
    pub mode: Mode,
    /// The only folders this rule may touch; nothing is removed outside them, nor the folders themselves.
    pub roots: Vec<PathBuf>,
    /// Names shown for the roots, in the same order (tools' names for [`Mode::Whole`]); empty to show
    /// each entry's own name.
    pub labels: &'static [&'static str],
    /// Each entry is an app's folder named by its bundle id: open apps' entries are locked
    /// ([`crate::Scan::mark_in_use`]).
    pub per_app: bool,
    /// Its files may be APFS clones of files elsewhere (pnpm and Bun install packages that way): their
    /// size is what they hold alone, at the cost of one more system call per file.
    pub clones: bool,
    /// Entry names left out in [`Mode::Children`] (another rule shows them).
    pub exclude: &'static [&'static str],
    /// Entry names that do not come back by themselves (they must be reinstalled by hand): unticked by
    /// default whatever the rule's safety.
    pub manual: &'static [&'static str],
    pub filter: Option<Filter>,
}

/// The rules of this platform, under `home`.
pub fn for_this_platform(home: &Path) -> Vec<Rule> {
    #[cfg(target_os = "macos")]
    return macos(home);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = home;
        Vec::new()
    }
}

/// The macOS catalogue.
pub fn macos(home: &Path) -> Vec<Rule> {
    let at = |path: &str| home.join(path);
    let dev = |path: &str| home.join("Library/Developer").join(path);
    vec![
        Rule {
            id: "trash",
            name: "Trash",
            description: "Files you already deleted, waiting in the Trash.",
            details: "Emptying the Trash removes these files for good: they cannot be brought back. Open the Trash in Finder first if you are unsure.",
            safety: Safety::Review,
            action: Action::Delete,
            mode: Mode::Children,
            roots: vec![at(".Trash")],
            labels: &[],
            per_app: false,
            clones: false,
            exclude: &[],
            manual: &[],
            filter: None,
        },
        Rule {
            id: "app-caches",
            name: "App temporary files",
            description: "Copies apps keep so they can open things faster.",
            details: "Apps call these \u{201c}caches\u{201d}. Removing them is safe: each app rebuilds what it needs, so it may be a little slower the first time. The files of apps that are open are left alone.",
            safety: Safety::Safe,
            action: Action::Delete,
            mode: Mode::Children,
            roots: vec![at("Library/Caches")],
            labels: &[],
            per_app: true,
            clones: false,
            // Shown under "Developer downloads".
            exclude: &["Homebrew", "pip", "CocoaPods", "Yarn"],
            // Downloaded browsers and runtimes, and Poetry's virtual environments: tools do not fetch
            // them again on their own.
            manual: &[
                "ms-playwright",
                "ms-playwright-go",
                "Cypress",
                "pypoetry",
                "electron",
                "puppeteer",
            ],
            filter: None,
        },
        Rule {
            id: "logs",
            name: "Activity and crash reports",
            description: "Notes apps write about what they did and why they stopped.",
            details: "They only help when someone troubleshoots a problem. Apps start new ones on their own.",
            safety: Safety::Safe,
            action: Action::Delete,
            mode: Mode::Children,
            roots: vec![at("Library/Logs")],
            labels: &[],
            per_app: false,
            clones: false,
            exclude: &[],
            manual: &[],
            filter: None,
        },
        Rule {
            id: "xcode-build",
            name: "Xcode build files",
            description: "Files Xcode makes while it builds apps and runs simulators.",
            details: "Xcode is Apple's tool for making apps. It makes these files again the next time you build, so that first build takes longer.",
            safety: Safety::Safe,
            action: Action::Delete,
            mode: Mode::Children,
            roots: vec![
                dev("Xcode/DerivedData"),
                dev("Xcode/iOS DeviceSupport"),
                dev("Xcode/watchOS DeviceSupport"),
                dev("Xcode/tvOS DeviceSupport"),
                dev("Xcode/visionOS DeviceSupport"),
                dev("CoreSimulator/Caches"),
            ],
            labels: &[],
            per_app: false,
            clones: false,
            exclude: &[],
            manual: &[],
            filter: None,
        },
        Rule {
            id: "xcode-archives",
            name: "Saved Xcode builds",
            description: "Copies of apps you built and archived in Xcode.",
            details: "Keep the ones you may still send to the App Store or need to read crash reports. They go to the Trash, so you can get them back.",
            safety: Safety::Review,
            action: Action::Trash,
            mode: Mode::Children,
            roots: vec![dev("Xcode/Archives")],
            labels: &[],
            per_app: false,
            clones: false,
            exclude: &[],
            manual: &[],
            filter: None,
        },
        Rule {
            id: "package-caches",
            name: "Developer downloads",
            description: "Packages that coding tools such as Homebrew, npm or pip downloaded and kept.",
            details: "These tools download a package again when a project needs it, which takes a little time and internet. Your projects themselves are not touched.",
            safety: Safety::Safe,
            action: Action::Delete,
            mode: Mode::Whole,
            roots: vec![
                at(".npm/_cacache"),
                at("Library/Caches/Yarn"),
                at("Library/pnpm/store"),
                at(".bun/install/cache"),
                at("Library/Caches/pip"),
                at("Library/Caches/Homebrew"),
                at("Library/Caches/CocoaPods"),
                at(".gradle/caches"),
                at(".cargo/registry/cache"),
            ],
            labels: &[
                "npm",
                "Yarn",
                "pnpm",
                "Bun",
                "pip",
                "Homebrew",
                "CocoaPods",
                "Gradle",
                "Cargo",
            ],
            per_app: false,
            clones: false,
            exclude: &[],
            manual: &[],
            filter: None,
        },
        Rule {
            id: "old-downloads",
            name: "Old installers",
            description: "Disk images, installers and zip files in Downloads untouched for 30 days.",
            details: "Once an app is installed, its installer is no longer needed. They go to the Trash, so you can get them back.",
            safety: Safety::Review,
            action: Action::Trash,
            mode: Mode::Children,
            roots: vec![at("Downloads")],
            labels: &[],
            per_app: false,
            clones: false,
            exclude: &[],
            manual: &[],
            filter: Some(Filter {
                extensions: &["dmg", "pkg", "zip"],
                older_than: Duration::from_secs(30 * 24 * 60 * 60),
            }),
        },
    ]
}
