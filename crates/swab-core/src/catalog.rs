use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Safety {
    #[default]
    Safe,
    Review,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Action {
    #[default]
    Delete,
    Trash,
    Command(Tool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Simulator,
    RustToolchain,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Children,
    Whole,
    Search(Search),
    Paths,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    pub targets: &'static [Target],
    pub depth: usize,
    pub skip: Vec<PathBuf>,
    pub large_files: Option<LargeFiles>,
    pub recent_lock: Option<Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub folder: &'static str,
    pub beside: &'static [&'static str],
    pub kind: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LargeFiles {
    pub at_least: u64,
    pub older_than: Duration,
    pub leave_out: &'static [&'static str],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub extensions: &'static [&'static str],
    pub older_than: Duration,
}

#[derive(Clone, Debug, Default)]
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

    pub keep: Vec<String>,
    pub slow: &'static [&'static str],
    pub locked_by: &'static [&'static str],
    pub per_app_name: bool,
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

const BUILD_FOLDERS: &[Target] = &[
    Target {
        folder: "target",
        beside: &["Cargo.toml"],
        kind: "Rust build",
    },
    Target {
        folder: "node_modules",
        beside: &["package.json"],
        kind: "Node packages",
    },
    Target {
        folder: ".next",
        beside: &["package.json"],
        kind: "web build",
    },
    Target {
        folder: ".nuxt",
        beside: &["package.json"],
        kind: "web build",
    },
    Target {
        folder: ".svelte-kit",
        beside: &["package.json"],
        kind: "web build",
    },
    Target {
        folder: ".turbo",
        beside: &["package.json"],
        kind: "web build",
    },
    Target {
        folder: ".parcel-cache",
        beside: &["package.json"],
        kind: "web build",
    },
    Target {
        folder: "Pods",
        beside: &["Podfile"],
        kind: "CocoaPods",
    },
    Target {
        folder: "build",
        beside: &["build.gradle", "build.gradle.kts"],
        kind: "Gradle build",
    },
    Target {
        folder: ".gradle",
        beside: &["settings.gradle", "settings.gradle.kts"],
        kind: "Gradle cache",
    },
    Target {
        folder: "DerivedData",
        beside: &["*.xcodeproj", "*.xcworkspace"],
        kind: "Xcode build",
    },
    Target {
        folder: ".venv",
        beside: &["pyproject.toml"],
        kind: "Python environment",
    },
];

const APP_DATA_CACHES: &[Target] = &[
    Target {
        folder: "Cache",
        beside: &[],
        kind: "cache",
    },
    Target {
        folder: "Caches",
        beside: &[],
        kind: "caches",
    },
    Target {
        folder: "Code Cache",
        beside: &[],
        kind: "code cache",
    },
    Target {
        folder: "GPUCache",
        beside: &[],
        kind: "graphics cache",
    },
    Target {
        folder: "DawnCache",
        beside: &[],
        kind: "graphics cache",
    },
    Target {
        folder: "GrShaderCache",
        beside: &[],
        kind: "shader cache",
    },
    Target {
        folder: "ShaderCache",
        beside: &[],
        kind: "shader cache",
    },
    Target {
        folder: "CachedData",
        beside: &[],
        kind: "cached data",
    },
    Target {
        folder: "CacheStorage",
        beside: &[],
        kind: "web cache",
    },
];

const MINUTE: u64 = 60;
const DAY: u64 = 24 * 60 * MINUTE;

pub fn macos(home: &Path) -> Vec<Rule> {
    let mut rules = macos_folders(home);
    rules.extend(macos_searches(home));
    rules
}

fn macos_searches(home: &Path) -> Vec<Rule> {
    let at = |path: &str| home.join(path);
    let icloud = at("Library/Mobile Documents/com~apple~CloudDocs");
    let kept_out_of_icloud = |folder: &str| !icloud.join(folder).exists();
    let personal_folders: Vec<PathBuf> = ["Downloads", "Desktop", "Documents"]
        .into_iter()
        .filter(|folder| *folder == "Downloads" || kept_out_of_icloud(folder))
        .map(at)
        .collect();

    let rustup = at(".rustup");
    let default_toolchain = crate::search::default_toolchain(&rustup);

    let utm_documents = at("Library/Containers/com.utmapp.UTM/Data/Documents");
    let mut machines = vec![
        at("Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw"),
        at("Library/Group Containers/HUAQ24HBR6.dev.orbstack/data/data.img"),
    ];
    machines.extend(packages_in(&utm_documents, "utm"));
    machines.extend(packages_in(&at("Parallels"), "pvm"));

    vec![
        Rule {
            id: "build-folders",
            name: "Project build folders",
            description: "What your coding projects build and download: Rust builds, Node packages, web builds.",
            details: "Each one sits beside its project's file and is made again by the next build or install, which then takes longer. A folder changed in the last 15 minutes is left alone: a build is probably writing to it.",
            safety: Safety::Review,
            action: Action::Delete,
            mode: Mode::Search(Search {
                targets: BUILD_FOLDERS,
                depth: 8,
                skip: vec![at("Library"), at(".Trash")],
                large_files: None,
                recent_lock: Some(Duration::from_secs(15 * MINUTE)),
            }),
            roots: vec![home.to_path_buf()],
            ..Rule::default()
        },
        Rule {
            id: "app-data-caches",
            name: "Caches inside apps",
            description: "Caches apps keep with their own data, like VS Code, Slack or Claude.",
            details: "They hold copies of pages, code and pictures the app rebuilds when it needs them. Nothing of yours is in them. The caches of apps that are open are left alone.",
            safety: Safety::Safe,
            action: Action::Delete,
            mode: Mode::Search(Search {
                targets: APP_DATA_CACHES,
                depth: 3,
                skip: Vec::new(),
                large_files: None,
                recent_lock: None,
            }),
            roots: vec![at("Library/Application Support")],
            per_app_name: true,
            ..Rule::default()
        },
        Rule {
            id: "tool-caches",
            name: "Tool caches",
            description: "Downloads kept by command-line tools in the hidden .cache folder.",
            details: "Tools download these again when they need them. Model stores and runtimes (Hugging Face, PyTorch, Whisper, Codex, Chroma) start unticked: they can be large and slow to download again. Browsers that test tools do not fetch again by themselves start unticked too.",
            safety: Safety::Safe,
            action: Action::Delete,
            mode: Mode::Children,
            roots: vec![at(".cache")],
            slow: &[
                "huggingface",
                "torch",
                "whisper",
                "lm-studio",
                "codex-runtimes",
                "hyperframes",
                "chroma",
            ],
            manual: &[
                "puppeteer",
                "ms-playwright",
                "Cypress",
                "electron",
                "pypoetry",
            ],
            ..Rule::default()
        },
        Rule {
            id: "rust-toolchains",
            name: "Rust toolchains",
            description: "Versions of the Rust compiler installed by rustup, but the default one.",
            details: "A project that needs one of them installs it again on its next build. Removed with rustup itself.",
            safety: Safety::Review,
            action: Action::Command(Tool::RustToolchain),
            mode: Mode::Children,
            roots: vec![rustup.join("toolchains")],
            keep: default_toolchain.into_iter().collect(),
            ..Rule::default()
        },
        Rule {
            id: "simulators",
            name: "iOS simulators",
            description: "Simulated iPhones and iPads Xcode made to test apps.",
            details: "Xcode makes a simulator again when you choose it to run an app; what was installed in it is lost. Removed with Xcode's own tool, so its list stays right. Left alone while Simulator is open.",
            safety: Safety::Review,
            action: Action::Command(Tool::Simulator),
            mode: Mode::Children,
            roots: vec![at("Library/Developer/CoreSimulator/Devices")],
            locked_by: &["com.apple.iphonesimulator"],
            ..Rule::default()
        },
        Rule {
            id: "vm-disks",
            name: "Virtual machine disks",
            description: "The disks of Docker Desktop, OrbStack, UTM or Parallels.",
            details: "Everything inside is lost: images, containers, volumes, the systems installed in them. The app makes a new, empty disk the next time it starts. Left alone while the app is open.",
            safety: Safety::Review,
            action: Action::Delete,
            mode: Mode::Paths,
            roots: machines,
            labels: &["Docker Desktop", "OrbStack"],
            locked_by: &[
                "com.docker.docker",
                "dev.kdrag0n.MacVirt",
                "com.utmapp.UTM",
                "com.parallels.desktop.console",
            ],
            ..Rule::default()
        },
        Rule {
            id: "large-files",
            name: "Large forgotten files",
            description: "Files over 500 MB in Downloads, Desktop and Documents untouched for 90 days.",
            details: "Your own files: look before ticking. They go to the Trash, so you can get them back. Folders kept in iCloud Drive are not searched: removing a synced file removes it everywhere.",
            safety: Safety::Review,
            action: Action::Trash,
            mode: Mode::Search(Search {
                targets: BUILD_FOLDERS,
                depth: 8,
                skip: Vec::new(),
                large_files: Some(LargeFiles {
                    at_least: 500_000_000,
                    older_than: Duration::from_secs(90 * DAY),
                    leave_out: &["dmg", "pkg", "zip"],
                }),
                recent_lock: None,
            }),
            roots: personal_folders,
            ..Rule::default()
        },
    ]
}

fn packages_in(folder: &Path, extension: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };

    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .collect()
}

fn macos_folders(home: &Path) -> Vec<Rule> {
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
            ..Rule::default()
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
            ..Rule::default()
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
            ..Rule::default()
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
            ..Rule::default()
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
            ..Rule::default()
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
            ..Rule::default()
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
            ..Rule::default()
        },
    ]
}
