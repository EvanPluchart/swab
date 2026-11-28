use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Safety {
    Safe,
    Review,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Delete,
    Trash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Children,
    Whole,
}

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
    pub details: &'static str,

    pub safety: Safety,
    pub action: Action,
    pub mode: Mode,

    pub roots: Vec<PathBuf>,
    pub labels: &'static [&'static str],

    pub per_app: bool,
    pub clones: bool,

    pub exclude: &'static [&'static str],
    pub manual: &'static [&'static str],
    pub filter: Option<Filter>,
}

pub fn for_this_platform(home: &Path) -> Vec<Rule> {
    #[cfg(target_os = "macos")]
    return macos(home);

    #[cfg(not(target_os = "macos"))]
    {
        let _ = home;
        Vec::new()
    }
}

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
            exclude: &["Homebrew", "pip", "CocoaPods", "Yarn"],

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
            clones: true,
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
