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
    pub name: &'static str,
    pub description: &'static str,
    pub safety: Safety,
    pub action: Action,
    pub mode: Mode,
    /// The only folders this rule may touch; nothing is removed outside them, nor the folders themselves.
    pub roots: Vec<PathBuf>,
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
            description: "Files you already threw away. Emptying it is permanent.",
            safety: Safety::Review,
            action: Action::Delete,
            mode: Mode::Children,
            roots: vec![at(".Trash")],
            exclude: &[],
            manual: &[],
            filter: None,
        },
        Rule {
            id: "app-caches",
            name: "App caches",
            description: "Files apps keep to go faster. They rebuild them when needed.",
            safety: Safety::Safe,
            action: Action::Delete,
            mode: Mode::Children,
            roots: vec![at("Library/Caches")],
            // Shown under "Package manager caches".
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
            name: "Logs and crash reports",
            description: "Records apps write about what they did and how they crashed.",
            safety: Safety::Safe,
            action: Action::Delete,
            mode: Mode::Children,
            roots: vec![at("Library/Logs")],
            exclude: &[],
            manual: &[],
            filter: None,
        },
        Rule {
            id: "xcode-build",
            name: "Xcode build data",
            description: "Build products, device symbols and simulator caches. Xcode makes them again.",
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
            exclude: &[],
            manual: &[],
            filter: None,
        },
        Rule {
            id: "xcode-archives",
            name: "Xcode archives",
            description: "Builds you archived to ship or to symbolicate crashes. Moved to the Trash.",
            safety: Safety::Review,
            action: Action::Trash,
            mode: Mode::Children,
            roots: vec![dev("Xcode/Archives")],
            exclude: &[],
            manual: &[],
            filter: None,
        },
        Rule {
            id: "package-caches",
            name: "Package manager caches",
            description: "Downloaded packages kept by npm, Yarn, pnpm, Bun, pip, Homebrew, CocoaPods, Gradle and Cargo.",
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
            exclude: &[],
            manual: &[],
            filter: None,
        },
        Rule {
            id: "old-downloads",
            name: "Old installers and archives",
            description: "Disk images, installers and zip files in Downloads untouched for 30 days. Moved to the Trash.",
            safety: Safety::Review,
            action: Action::Trash,
            mode: Mode::Children,
            roots: vec![at("Downloads")],
            exclude: &[],
            manual: &[],
            filter: Some(Filter {
                extensions: &["dmg", "pkg", "zip"],
                older_than: Duration::from_secs(30 * 24 * 60 * 60),
            }),
        },
    ]
}
