use std::collections::HashMap;
use std::sync::Mutex;

use super::*;

#[derive(Default)]
struct Fake {
    files: HashMap<String, Vec<u8>>,
    head: String,
    app_in_image: Option<(String, String)>,
    fail: Vec<&'static str>,
    calls: Mutex<Vec<String>>,
}

fn words(args: &[OsString]) -> Vec<String> {
    args.iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

fn fake_bundle(at: &Path, id: &str, version: &str, marker: &str) {
    fs::create_dir_all(at.join("Contents/MacOS")).unwrap();
    fs::write(at.join("Contents/MacOS/swab"), marker).unwrap();
    fs::write(at.join("Contents/Info.plist"), format!("{id}\n{version}\n")).unwrap();
}

fn marker(bundle: &Path) -> String {
    fs::read_to_string(bundle.join("Contents/MacOS/swab")).unwrap()
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

impl Runner for Fake {
    fn output(&self, program: &Path, args: &[OsString]) -> Result<Vec<u8>, String> {
        let args = words(args);
        let tool = program.file_name().unwrap().to_string_lossy().into_owned();
        self.calls
            .lock()
            .unwrap()
            .push(format!("{} {}", program.display(), args.join(" ")));
        if self.fail.contains(&tool.as_str()) {
            return Err(format!("{tool} failed"));
        }

        match tool.as_str() {
            "curl" if args.contains(&"--head".to_string()) => Ok(self.head.clone().into_bytes()),
            "curl" => {
                let url = args.last().unwrap();
                let output = &args[args.iter().position(|arg| arg == "--output").unwrap() + 1];
                let body = self.files.get(url).ok_or("404")?;
                fs::write(output, body).unwrap();
                Ok(Vec::new())
            }
            "hdiutil" if args[0] == "attach" => {
                let mount = Path::new(&args[5]);
                if let Some((id, version)) = &self.app_in_image {
                    fake_bundle(&mount.join("Swab.app"), id, version, "new");
                }
                Ok(Vec::new())
            }
            "hdiutil" => {
                let _ = fs::remove_dir_all(Path::new(&args[1]).join("Swab.app"));
                Ok(Vec::new())
            }
            "ditto" => {
                copy_tree(Path::new(&args[0]), Path::new(&args[1]));
                Ok(Vec::new())
            }
            "plutil" => {
                let info = fs::read_to_string(&args[5]).unwrap();
                let mut lines = info.lines();
                let value = match args[1].as_str() {
                    "CFBundleIdentifier" => lines.next(),
                    _ => lines.nth(1),
                };
                Ok(value.unwrap_or_default().as_bytes().to_vec())
            }
            "codesign" => Ok(Vec::new()),
            other => panic!("unexpected program {other}"),
        }
    }

    fn start(&self, program: &Path, args: &[OsString]) -> Result<(), String> {
        let tool = program.file_name().unwrap().to_string_lossy().into_owned();
        self.calls
            .lock()
            .unwrap()
            .push(format!("{} {}", program.display(), words(args).join(" ")));
        if self.fail.contains(&tool.as_str()) {
            return Err(format!("{tool} failed"));
        }
        Ok(())
    }
}

const NEXT: &str = "2027.1.1";

fn release(image: &[u8], listed: &[u8]) -> HashMap<String, Vec<u8>> {
    let version = Version::parse(NEXT).unwrap();
    let hex: String = Sha256::digest(listed)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let sums = format!("{hex}  {}\n", version.artifact());

    HashMap::from([
        (version.download_url("SHA256SUMS"), sums.into_bytes()),
        (version.download_url(&version.artifact()), image.to_vec()),
    ])
}

struct Setup {
    _folder: tempfile::TempDir,
    apps: PathBuf,
    bundle: PathBuf,
    temp: PathBuf,
}

fn setup() -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let apps = folder.path().join("Applications");
    let bundle = apps.join("Swab.app");
    let temp = folder.path().join("temp");
    fake_bundle(&bundle, BUNDLE_ID, "2026.12.1", "old");
    fs::create_dir_all(&temp).unwrap();

    Setup {
        _folder: folder,
        apps,
        bundle,
        temp,
    }
}

fn updater(setup: &Setup, fake: Fake) -> (Updater, Arc<Fake>) {
    let fake = Arc::new(fake);
    let updater = Updater {
        runner: fake.clone(),
        bundle: setup.bundle.clone(),
        current: "2026.12.1".into(),
        temp: setup.temp.clone(),
    };
    (updater, fake)
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn the_check_asks_github_once_and_reads_the_redirect() {
    let setup = setup();
    let head = |tag: &str| {
        format!(
            "HTTP/2 302\r\nlocation: https://github.com/EvanPluchart/swab/releases/tag/{tag}\r\n\r\n"
        )
    };

    let (newer, fake) = updater(
        &setup,
        Fake {
            head: head("v2027.1.1"),
            ..Fake::default()
        },
    );
    assert_eq!(newer.check(), Ok(Version::parse("2027.1.1")));
    let calls = fake.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert!(
        calls[0].starts_with("/usr/bin/curl --disable"),
        "{}",
        calls[0]
    );

    let (same, _) = updater(
        &setup,
        Fake {
            head: head("v2026.12.1"),
            ..Fake::default()
        },
    );
    assert_eq!(same.check(), Ok(None));

    let (nothing, _) = updater(
        &setup,
        Fake {
            head: "HTTP/2 404\r\n\r\n".into(),
            ..Fake::default()
        },
    );
    assert!(nothing.check().is_err());
}

#[test]
fn an_update_swaps_the_app_in_and_starts_the_new_one() {
    let setup = setup();
    let (updater, fake) = updater(
        &setup,
        Fake {
            files: release(b"image", b"image"),
            app_in_image: Some((BUNDLE_ID.into(), NEXT.into())),
            ..Fake::default()
        },
    );

    updater.update(Version::parse(NEXT).unwrap()).unwrap();

    assert_eq!(marker(&setup.bundle), "new");
    let old = format!("Swab.app.old-{}", std::process::id());
    assert_eq!(names_in(&setup.apps), ["Swab.app".to_string(), old.clone()]);
    assert_eq!(marker(&setup.apps.join(&old)), "old");
    assert!(
        names_in(&setup.temp).is_empty(),
        "the download's folder is gone"
    );

    let calls = fake.calls.lock().unwrap();
    let last = calls.last().unwrap();
    assert_eq!(
        last,
        &format!("/usr/bin/open -n {}", setup.bundle.display())
    );
    assert!(
        calls
            .iter()
            .any(|call| call.starts_with("/usr/bin/hdiutil attach -nobrowse -readonly"))
    );
    assert!(
        calls
            .iter()
            .any(|call| call.starts_with("/usr/bin/codesign --verify --strict"))
    );

    remove_leftovers(&setup.bundle);
    assert_eq!(names_in(&setup.apps), ["Swab.app"]);
}

#[test]
fn a_download_that_does_not_match_its_checksum_is_never_opened() {
    let setup = setup();
    let (updater, fake) = updater(
        &setup,
        Fake {
            files: release(b"tampered", b"image"),
            app_in_image: Some((BUNDLE_ID.into(), NEXT.into())),
            ..Fake::default()
        },
    );

    let error = updater.update(Version::parse(NEXT).unwrap()).unwrap_err();

    assert!(error.contains("checksum"), "{error}");
    assert_eq!(marker(&setup.bundle), "old");
    assert!(names_in(&setup.temp).is_empty());
    assert!(
        !fake
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|call| call.contains("hdiutil"))
    );
}

type Case = (
    Option<(&'static str, &'static str)>,
    Vec<&'static str>,
    &'static str,
);

#[test]
fn a_wrong_app_or_a_failure_leaves_the_running_version_in_place() {
    let cases: [Case; 5] = [
        (Some(("com.example.other", NEXT)), vec![], "not Swab"),
        (Some((BUNDLE_ID, "2026.12.2")), vec![], "not Swab 2027.1.1"),
        (None, vec![], "no Swab.app"),
        (Some((BUNDLE_ID, NEXT)), vec!["ditto"], "ditto"),
        (Some((BUNDLE_ID, NEXT)), vec!["open"], "open"),
    ];

    for (app, fail, expected) in cases {
        let setup = setup();
        let (updater, _) = updater(
            &setup,
            Fake {
                files: release(b"image", b"image"),
                app_in_image: app.map(|(id, version)| (id.to_string(), version.to_string())),
                fail,
                ..Fake::default()
            },
        );

        let error = updater.update(Version::parse(NEXT).unwrap()).unwrap_err();

        assert!(error.contains(expected), "{expected}: {error}");
        assert_eq!(marker(&setup.bundle), "old", "{expected}");
        assert_eq!(names_in(&setup.apps), ["Swab.app"], "{expected}");
        assert!(names_in(&setup.temp).is_empty(), "{expected}");
    }
}

#[test]
fn only_a_swab_app_in_a_writable_folder_updates_itself() {
    let folder = tempfile::tempdir().unwrap();
    let apps = folder.path().join("Applications");
    let exe = apps.join("Swab.app/Contents/MacOS/swab");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::write(&exe, "").unwrap();

    assert_eq!(installed_bundle(&exe), Some(apps.join("Swab.app")));
    assert_eq!(
        installed_bundle(Path::new("/repo/target/release/swab")),
        None
    );
    assert_eq!(
        installed_bundle(Path::new(
            "/private/var/folders/x/AppTranslocation/ABC/d/Swab.app/Contents/MacOS/swab"
        )),
        None
    );
    assert_eq!(
        installed_bundle(&folder.path().join("Other.app/Contents/MacOS/swab")),
        None
    );

    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&apps, fs::Permissions::from_mode(0o555)).unwrap();
    assert_eq!(installed_bundle(&exe), None, "a folder Swab may not write");
    fs::set_permissions(&apps, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn the_sweep_removes_only_swabs_own_leftovers() {
    let setup = setup();
    let keep = setup.apps.join("Keep.app");
    for name in [
        "Swab.app.old-123",
        "Swab.app.new-45",
        "Swab.app.old-abc",
        "Swab.app.old-",
        "Other.app.old-1",
    ] {
        fs::create_dir_all(setup.apps.join(name).join("inside")).unwrap();
    }
    fs::create_dir_all(keep.join("inside")).unwrap();
    std::os::unix::fs::symlink(&keep, setup.apps.join("Swab.app.old-9")).unwrap();

    remove_leftovers(&setup.bundle);

    assert_eq!(
        names_in(&setup.apps),
        [
            "Keep.app",
            "Other.app.old-1",
            "Swab.app",
            "Swab.app.old-",
            "Swab.app.old-9",
            "Swab.app.old-abc"
        ]
    );
    assert!(keep.join("inside").exists(), "a link is never followed");
}
