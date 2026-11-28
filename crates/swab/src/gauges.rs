//! The panel's gauges and its list of busy apps, from public sources only: the system's memory and
//! processor statistics (`sysinfo`), and the GPU utilisation its driver publishes in the IOKit registry.
//! Sampled only while the panel is open.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use sysinfo::{MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// One reading of the gauges.
#[derive(Clone, Debug, Default)]
pub struct Reading {
    /// Percent of memory in use.
    pub memory: f32,
    pub memory_used: u64,
    pub memory_total: u64,
    /// Percent of all processor cores in use.
    pub cpu: f32,
    /// Percent of the GPU in use, when the driver publishes it.
    pub gpu: Option<f32>,
    /// The apps using the most memory, then the most processor (five each).
    pub by_memory: Vec<AppUse>,
    pub by_cpu: Vec<AppUse>,
}

/// An app and what its processes use together.
#[derive(Clone, Debug, PartialEq)]
pub struct AppUse {
    /// The app's bundle (`/Applications/Safari.app`).
    pub bundle: PathBuf,
    pub memory: u64,
    /// Percent of one core, as Activity Monitor counts.
    pub cpu: f32,
}

/// Keeps what processor readings need between two samples.
pub struct Sampler {
    system: System,
}

impl Sampler {
    pub fn new() -> Self {
        Self {
            system: System::new(),
        }
    }

    /// Reads everything once. The processor figures compare with the previous call: the first one
    /// after [`Sampler::new`] reads zero.
    pub fn sample(&mut self) -> Reading {
        let system = &mut self.system;
        system.refresh_memory_specifics(MemoryRefreshKind::new().with_ram());
        system.refresh_cpu_usage();
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            ProcessRefreshKind::new()
                .with_memory()
                .with_cpu()
                .with_exe(UpdateKind::OnlyIfNotSet),
        );
        let total = system.total_memory().max(1);
        let used = system.used_memory();
        let processes = system
            .processes()
            .values()
            .filter_map(|p| Some((p.exe()?.to_path_buf(), p.memory(), p.cpu_usage())));
        // Swab does not list itself among the busy apps.
        let own = std::env::current_exe().ok().and_then(|exe| app_of(&exe));
        let apps = others(by_app(processes), own.as_deref());
        Reading {
            memory: used as f32 / total as f32 * 100.,
            memory_used: used,
            memory_total: total,
            cpu: system.global_cpu_usage(),
            gpu: gpu_utilisation(),
            by_memory: top(&apps, |a, b| b.memory.cmp(&a.memory)),
            by_cpu: top(&apps, |a, b| b.cpu.total_cmp(&a.cpu)),
        }
    }
}

/// A fixed reading with Apple's own apps, for captures that must not show the owner's Mac.
#[cfg(feature = "capture")]
pub fn demo() -> Reading {
    let app = |bundle: &str, memory: u64, cpu: f32| AppUse {
        bundle: PathBuf::from(bundle),
        memory,
        cpu,
    };
    let apps = vec![
        app("/Applications/Safari.app", 1_840_000_000, 12.0),
        app("/System/Applications/Music.app", 620_000_000, 4.5),
        app("/System/Applications/Mail.app", 410_000_000, 1.2),
        app("/System/Applications/Notes.app", 280_000_000, 0.6),
        app("/System/Applications/Preview.app", 190_000_000, 0.3),
    ];
    let mut by_cpu = apps.clone();
    by_cpu.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
    Reading {
        memory: 62.0,
        memory_used: 10_100_000_000,
        memory_total: 16_300_000_000,
        cpu: 23.0,
        gpu: Some(8.0),
        by_memory: apps,
        by_cpu,
    }
}

/// The app bundle an executable belongs to: the outermost `.app` in its path, so helpers
/// (`Safari.app/…/Safari Web Content.app/…`) count for their app. `None` outside any app.
pub fn app_of(exe: &Path) -> Option<PathBuf> {
    let mut found = None;
    for ancestor in exe.ancestors() {
        if ancestor.extension().is_some_and(|e| e == "app") {
            found = Some(ancestor.to_path_buf());
        }
    }
    found
}

/// Sums processes (executable, bytes, percent of a core) per app.
fn by_app(processes: impl Iterator<Item = (PathBuf, u64, f32)>) -> Vec<AppUse> {
    let mut apps: HashMap<PathBuf, AppUse> = HashMap::new();
    for (exe, memory, cpu) in processes {
        let Some(bundle) = app_of(&exe) else { continue };
        let app = apps.entry(bundle.clone()).or_insert(AppUse {
            bundle,
            memory: 0,
            cpu: 0.,
        });
        app.memory += memory;
        app.cpu += cpu;
    }
    apps.into_values().collect()
}

/// The apps but `own`.
fn others(mut apps: Vec<AppUse>, own: Option<&Path>) -> Vec<AppUse> {
    apps.retain(|app| Some(app.bundle.as_path()) != own);
    apps
}

fn top(apps: &[AppUse], order: impl Fn(&AppUse, &AppUse) -> std::cmp::Ordering) -> Vec<AppUse> {
    let mut sorted = apps.to_vec();
    sorted.sort_by(|a, b| order(a, b).then_with(|| a.bundle.cmp(&b.bundle)));
    sorted.truncate(5);
    sorted
}

/// The GPU's "Device Utilization %" from the IOKit registry, as `ioreg` prints it. On Macs with
/// several GPUs, the busiest one.
// ponytail: one `ioreg` process per reading (every 2 s, panel open only); IOKit calls if it shows up
// in the measurements.
fn gpu_utilisation() -> Option<f32> {
    let output = std::process::Command::new("/usr/sbin/ioreg")
        .args(["-r", "-c", "IOAccelerator", "-d", "1", "-w", "0"])
        .output()
        .ok()?;
    parse_gpu(&String::from_utf8_lossy(&output.stdout))
}

fn parse_gpu(ioreg: &str) -> Option<f32> {
    const KEY: &str = "\"Device Utilization %\"=";
    ioreg
        .match_indices(KEY)
        .filter_map(|(at, _)| {
            let digits: String = ioreg[at + KEY.len()..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            digits.parse::<f32>().ok()
        })
        .reduce(f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_count_for_their_app() {
        let safari = Path::new("/Applications/Safari.app");
        assert_eq!(
            app_of(Path::new("/Applications/Safari.app/Contents/MacOS/Safari")).as_deref(),
            Some(safari)
        );
        assert_eq!(
            app_of(Path::new(
                "/Applications/Safari.app/Contents/XPCServices/Web.app/Contents/MacOS/Web"
            ))
            .as_deref(),
            Some(safari)
        );
        assert_eq!(app_of(Path::new("/usr/sbin/cfprefsd")), None);

        let apps = by_app(
            [
                ("/Applications/Safari.app/Contents/MacOS/Safari", 100, 2.0),
                (
                    "/Applications/Safari.app/Contents/XPCServices/Web.app/Contents/MacOS/Web",
                    300,
                    10.0,
                ),
                ("/Applications/Notes.app/Contents/MacOS/Notes", 250, 30.0),
                ("/usr/sbin/cfprefsd", 999, 50.0),
            ]
            .into_iter()
            .map(|(exe, memory, cpu)| (PathBuf::from(exe), memory, cpu)),
        );
        let by_memory = top(&apps, |a, b| b.memory.cmp(&a.memory));
        assert_eq!(by_memory[0].bundle, safari);
        assert_eq!(by_memory[0].memory, 400);
        let by_cpu = top(&apps, |a, b| b.cpu.total_cmp(&a.cpu));
        assert_eq!(by_cpu[0].bundle, Path::new("/Applications/Notes.app"));
        assert_eq!(by_cpu.len(), 2, "a process outside any app is not an app");
        // Swab leaves itself out.
        let without = others(apps, Some(Path::new("/Applications/Notes.app")));
        assert!(
            without
                .iter()
                .all(|app| app.bundle != Path::new("/Applications/Notes.app"))
        );
        assert_eq!(without.len(), 1);
    }

    #[test]
    fn the_gpu_reading_comes_from_the_driver_or_is_missing() {
        let ioreg = r#"+-o AGXAcceleratorG14X  <class AGXAcceleratorG14X>
    | "PerformanceStatistics" = {"Tiler Utilization %"=3,"Device Utilization %"=17,"Renderer Utilization %"=12}"#;
        assert_eq!(parse_gpu(ioreg), Some(17.0));
        assert_eq!(parse_gpu("+-o IOAccelerator"), None);
    }

    #[test]
    fn a_reading_of_this_mac_is_sane() {
        let mut sampler = Sampler::new();
        sampler.sample();
        let reading = sampler.sample();
        assert!(reading.memory > 0. && reading.memory <= 100.);
        assert!(reading.memory_used > 0 && reading.memory_used <= reading.memory_total);
        assert!((0. ..=100.).contains(&reading.cpu));
        assert!(reading.gpu.is_none_or(|gpu| (0. ..=100.).contains(&gpu)));
        assert!(!reading.by_memory.is_empty(), "Finder at least is an app");
    }
}
