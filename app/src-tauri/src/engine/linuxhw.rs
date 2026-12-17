//! Linux sensors from the kernel's own files, so they work on any machine without a tool of ours
//! or root: the CPU temperature from hwmon (`k10temp`/`zenpower` on AMD, `coretemp` on Intel,
//! `cpu_thermal` on ARM boards) or else a thermal zone, and a GPU from `/sys/class/drm`: AMD's
//! load, memory and temperature (`amdgpu`), and the temperature of other cards where their driver
//! gives one (`i915`, `xe`, `nouveau`, `radeon`). Intel's and nouveau's load need the perf
//! counters (root or `CAP_PERFMON`), so those show a dash. NVIDIA's own driver is read through
//! NVML (`gpureader.rs`), which wins over these.
//!
//! The files are found once and kept; when one is gone (a resume or a hot-plug can number hwmon
//! anew) they are looked for again.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Look for sensors again this long after none were found.
const RETRY: Duration = Duration::from_secs(30);

/// What HubDeck shows from the kernel's sensors; None where this machine does not tell.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    pub cpu_temp: Option<f32>,
    pub gpu_load: Option<f32>,
    pub gpu_temp: Option<f32>,
    /// Memory in use, 0..=100.
    pub vram: Option<f32>,
}

/// The files one GPU is read from.
#[derive(Debug, Clone, Default, PartialEq)]
struct Gpu {
    /// `/sys/class/drm/cardN/device`.
    device: PathBuf,
    /// The driver's name from its hwmon (`amdgpu`, `i915`...), for the log.
    driver: String,
    load: Option<PathBuf>,
    temp: Option<PathBuf>,
    /// Used and total bytes.
    vram: Option<(PathBuf, PathBuf)>,
}

impl Gpu {
    /// Ranks cards: one that tells its load first, then the one with more memory (a discrete card
    /// over the processor's own).
    fn rank(&self) -> (bool, bool, u64) {
        let total = self.vram.as_ref().and_then(|(_, t)| number(t)).unwrap_or(0.0) as u64;
        (self.load.is_some(), self.temp.is_some(), total)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Found {
    cpu_temp: Option<PathBuf>,
    gpu: Option<Gpu>,
}

impl Found {
    fn is_empty(&self) -> bool {
        self.cpu_temp.is_none() && self.gpu.is_none()
    }

    fn files(&self) -> impl Iterator<Item = &PathBuf> {
        let gpu = self.gpu.iter().flat_map(|g| g.load.iter().chain(g.temp.iter()).chain(g.vram.iter().flat_map(|(u, t)| [u, t])));
        self.cpu_temp.iter().chain(gpu)
    }
}

/// The sensors under a sysfs root (`/sys`; a folder of its own in tests).
pub struct Sensors {
    root: PathBuf,
    found: Option<Found>,
    looked: Option<Instant>,
}

impl Sensors {
    pub fn system() -> Self {
        Self::new("/sys")
    }

    pub fn new(root: impl Into<PathBuf>) -> Self {
        Sensors { root: root.into(), found: None, looked: None }
    }

    /// The values now (a few small file reads); finds the files first when needed.
    pub fn read(&mut self) -> Reading {
        if self.found.is_none() && self.looked.is_none_or(|t| t.elapsed() >= RETRY) {
            self.looked = Some(Instant::now());
            let found = find(&self.root);
            log::info!("Linux sensors: {}", describe(&found));
            self.found = (!found.is_empty()).then_some(found);
        }
        let Some(found) = &self.found else { return Reading::default() };
        let mut r = Reading { cpu_temp: found.cpu_temp.as_deref().and_then(temperature), ..Reading::default() };
        if let Some(g) = &found.gpu {
            // a card asleep (a laptop's discrete GPU) is left asleep: amdgpu can wake it to answer
            let asleep = fs::read_to_string(g.device.join("power/runtime_status")).is_ok_and(|s| s.trim() == "suspended");
            if asleep {
                r.gpu_load = g.load.as_ref().map(|_| 0.0);
            } else {
                r.gpu_load = g.load.as_deref().and_then(number).map(|v| (v as f32).clamp(0.0, 100.0));
                r.gpu_temp = g.temp.as_deref().and_then(temperature);
                r.vram = g.vram.as_ref().and_then(|(u, t)| {
                    let (u, t) = (number(u)?, number(t)?);
                    (t > 0.0).then(|| (u / t * 100.0).clamp(0.0, 100.0) as f32)
                });
            }
        }
        // a file gone: look for them all again on the next read
        if found.files().any(|f| !f.exists()) {
            log::info!("Linux sensors changed; looking for them again");
            self.found = None;
            self.looked = None;
        }
        r
    }
}

/// A number in a sysfs file.
fn number(path: &Path) -> Option<f64> {
    fs::read_to_string(path).ok()?.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A temperature file (millidegrees) in °C; nothing for the values a sensor gives when it has none.
fn temperature(path: &Path) -> Option<f32> {
    let c = number(path)? / 1000.0;
    (c > 0.0 && c < 150.0).then_some(c as f32)
}

fn read_trim(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

/// The entries of a folder whose names start with `prefix` and go on in digits, in number order.
fn numbered(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut out: Vec<(u32, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let n = name.strip_prefix(prefix)?.parse::<u32>().ok()?;
            Some((n, e.path()))
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, p)| p).collect()
}

/// A hwmon's temperature inputs with their labels (empty where it has none), in number order.
fn temps(hwmon: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(u32, String, PathBuf)> = fs::read_dir(hwmon)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let n = name.strip_prefix("temp")?.strip_suffix("_input")?.parse::<u32>().ok()?;
            let label = read_trim(&hwmon.join(format!("temp{n}_label"))).unwrap_or_default();
            Some((n, label, e.path()))
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, l, p)| (l, p)).collect()
}

/// The input of the first label in `prefer` (in that order, any case), else the first one that
/// reads a temperature.
fn pick_temp(list: &[(String, PathBuf)], prefer: &[&str]) -> Option<PathBuf> {
    for p in prefer {
        if let Some((_, path)) = list.iter().find(|(l, _)| l.eq_ignore_ascii_case(p)) {
            return Some(path.clone());
        }
    }
    list.iter().find(|(_, p)| temperature(p).is_some()).map(|(_, p)| p.clone())
}

/// CPU hwmon drivers and the labels to prefer on each: on AMD the die (`Tdie`, without the fan
/// offset `Tctl` may carry), on Intel the package.
const CPU_HWMON: &[(&str, &[&str])] = &[("k10temp", &["Tdie", "Tctl"]), ("zenpower", &["Tdie", "Tctl"]), ("coretemp", &["Package id 0"]), ("cpu_thermal", &[])];

/// Thermal zones for the CPU when no hwmon tells, best first (`acpitz` is the board's, near it).
const CPU_ZONES: &[&str] = &["x86_pkg_temp", "cpu_thermal", "cpu-thermal", "soc_thermal", "soc-thermal", "acpitz"];

fn find_cpu(root: &Path) -> Option<PathBuf> {
    let hwmons: Vec<(String, PathBuf)> = numbered(&root.join("class/hwmon"), "hwmon").into_iter().filter_map(|h| Some((read_trim(&h.join("name"))?, h))).collect();
    for (driver, prefer) in CPU_HWMON {
        for (_, h) in hwmons.iter().filter(|(n, _)| n == driver) {
            if let Some(p) = pick_temp(&temps(h), prefer).filter(|p| temperature(p).is_some()) {
                return Some(p);
            }
        }
    }
    let zones: Vec<(String, PathBuf)> = numbered(&root.join("class/thermal"), "thermal_zone").into_iter().filter_map(|z| Some((read_trim(&z.join("type"))?, z.join("temp")))).collect();
    CPU_ZONES.iter().find_map(|kind| zones.iter().find(|(t, p)| t == kind && temperature(p).is_some()).map(|(_, p)| p.clone()))
}

fn find_gpu(root: &Path) -> Option<Gpu> {
    let mut best: Option<Gpu> = None;
    for card in numbered(&root.join("class/drm"), "card") {
        let device = card.join("device");
        let load = Some(device.join("gpu_busy_percent")).filter(|p| p.exists());
        let vram = Some((device.join("mem_info_vram_used"), device.join("mem_info_vram_total"))).filter(|(u, t)| u.exists() && t.exists());
        let (mut driver, mut temp) = (String::new(), None);
        for h in numbered(&device.join("hwmon"), "hwmon") {
            if let Some(t) = pick_temp(&temps(&h), &["edge", "pkg", "gpu"]) {
                driver = read_trim(&h.join("name")).unwrap_or_default();
                temp = Some(t);
                break;
            }
        }
        if load.is_none() && temp.is_none() && vram.is_none() {
            continue;
        }
        let gpu = Gpu { device, driver, load, temp, vram };
        if best.as_ref().is_none_or(|b| gpu.rank() > b.rank()) {
            best = Some(gpu);
        }
    }
    best
}

fn find(root: &Path) -> Found {
    Found { cpu_temp: find_cpu(root), gpu: find_gpu(root) }
}

/// What was found, for the log.
fn describe(f: &Found) -> String {
    let cpu = f.cpu_temp.as_ref().map_or("none".to_string(), |p| p.display().to_string());
    let gpu = f.gpu.as_ref().map_or("none".to_string(), |g| {
        let has = [("load", g.load.is_some()), ("temperature", g.temp.is_some()), ("memory", g.vram.is_some())].iter().filter(|(_, y)| *y).map(|(n, _)| *n).collect::<Vec<_>>().join(", ");
        format!("{} ({}; {has})", g.device.display(), if g.driver.is_empty() { "?" } else { &g.driver })
    });
    format!("CPU temperature {cpu}; GPU {gpu}")
}

/// Every hwmon's name and its temperature labels (diagnostics: they differ from chip to chip).
pub fn sensor_names() -> Vec<String> {
    numbered(Path::new("/sys/class/hwmon"), "hwmon")
        .into_iter()
        .filter_map(|h| {
            let name = read_trim(&h.join("name"))?;
            let labels: Vec<String> = temps(&h).into_iter().map(|(l, _)| if l.is_empty() { "-".to_string() } else { l }).collect();
            Some(if labels.is_empty() { name } else { format!("{name} [{}]", labels.join(", ")) })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static N: AtomicUsize = AtomicUsize::new(0);

    /// A fake `/sys` of its own, removed at the end.
    struct Fake(PathBuf);

    impl Fake {
        fn new() -> Fake {
            let dir = std::env::temp_dir().join(format!("hubdeck-sysfs-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Fake(dir)
        }

        fn put(&self, path: &str, text: &str) -> &Fake {
            let p = self.0.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, format!("{text}\n")).unwrap();
            self
        }

        fn read(&self) -> Reading {
            Sensors::new(&self.0).read()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn amd_cpu_prefers_tdie_over_tctl() {
        let f = Fake::new();
        f.put("class/hwmon/hwmon0/name", "nvme").put("class/hwmon/hwmon0/temp1_input", "38850");
        f.put("class/hwmon/hwmon2/name", "k10temp")
            .put("class/hwmon/hwmon2/temp1_input", "71000")
            .put("class/hwmon/hwmon2/temp1_label", "Tctl")
            .put("class/hwmon/hwmon2/temp2_input", "61000")
            .put("class/hwmon/hwmon2/temp2_label", "Tdie");
        assert_eq!(f.read().cpu_temp, Some(61.0));
    }

    #[test]
    fn amd_cpu_with_tctl_only() {
        let f = Fake::new();
        f.put("class/hwmon/hwmon1/name", "k10temp").put("class/hwmon/hwmon1/temp1_input", "54250").put("class/hwmon/hwmon1/temp1_label", "Tctl");
        assert_eq!(f.read().cpu_temp, Some(54.25));
    }

    #[test]
    fn intel_cpu_uses_the_package() {
        let f = Fake::new();
        f.put("class/hwmon/hwmon3/name", "coretemp")
            .put("class/hwmon/hwmon3/temp2_input", "48000")
            .put("class/hwmon/hwmon3/temp2_label", "Core 0")
            .put("class/hwmon/hwmon3/temp1_input", "52000")
            .put("class/hwmon/hwmon3/temp1_label", "Package id 0");
        assert_eq!(f.read().cpu_temp, Some(52.0));
    }

    #[test]
    fn arm_board_and_thermal_zones() {
        let f = Fake::new();
        f.put("class/hwmon/hwmon0/name", "cpu_thermal").put("class/hwmon/hwmon0/temp1_input", "45277");
        assert_eq!(f.read().cpu_temp, Some(45.277));

        // no CPU hwmon: the package zone beats the board's
        let f = Fake::new();
        f.put("class/thermal/thermal_zone0/type", "acpitz").put("class/thermal/thermal_zone0/temp", "27800");
        f.put("class/thermal/thermal_zone1/type", "x86_pkg_temp").put("class/thermal/thermal_zone1/temp", "50000");
        assert_eq!(f.read().cpu_temp, Some(50.0));

        let f = Fake::new();
        f.put("class/thermal/thermal_zone0/type", "acpitz").put("class/thermal/thermal_zone0/temp", "27800");
        assert_eq!(f.read().cpu_temp, Some(27.8));
    }

    #[test]
    fn a_sensor_without_a_value_is_skipped() {
        let f = Fake::new();
        f.put("class/hwmon/hwmon0/name", "coretemp").put("class/hwmon/hwmon0/temp1_input", "-273000");
        f.put("class/thermal/thermal_zone0/type", "acpitz").put("class/thermal/thermal_zone0/temp", "31000");
        assert_eq!(f.read().cpu_temp, Some(31.0));
    }

    fn amd_gpu(f: &Fake, card: u32, busy: &str, used: u64, total: u64) {
        let d = format!("class/drm/card{card}/device");
        f.put(&format!("{d}/gpu_busy_percent"), busy)
            .put(&format!("{d}/mem_info_vram_used"), &used.to_string())
            .put(&format!("{d}/mem_info_vram_total"), &total.to_string())
            .put(&format!("{d}/hwmon/hwmon{}/name", card + 5), "amdgpu")
            .put(&format!("{d}/hwmon/hwmon{}/temp1_input", card + 5), "58000")
            .put(&format!("{d}/hwmon/hwmon{}/temp1_label", card + 5), "edge")
            .put(&format!("{d}/hwmon/hwmon{}/temp2_input", card + 5), "66000")
            .put(&format!("{d}/hwmon/hwmon{}/temp2_label", card + 5), "junction");
    }

    #[test]
    fn amd_gpu_load_memory_and_edge_temperature() {
        let f = Fake::new();
        amd_gpu(&f, 0, "37", 2 << 30, 8 << 30);
        let r = f.read();
        assert_eq!((r.gpu_load, r.gpu_temp, r.vram), (Some(37.0), Some(58.0), Some(25.0)));
    }

    #[test]
    fn the_discrete_amd_card_beats_the_processor_s_own() {
        let f = Fake::new();
        amd_gpu(&f, 0, "5", 256 << 20, 512 << 20);
        amd_gpu(&f, 1, "80", 1 << 30, 16 << 30);
        assert_eq!(f.read().gpu_load, Some(80.0));
    }

    #[test]
    fn a_card_asleep_is_not_woken() {
        let f = Fake::new();
        amd_gpu(&f, 0, "37", 1, 2);
        f.put("class/drm/card0/device/power/runtime_status", "suspended");
        let r = f.read();
        assert_eq!((r.gpu_load, r.gpu_temp, r.vram), (Some(0.0), None, None));
    }

    #[test]
    fn intel_gpu_gives_its_temperature_only() {
        let f = Fake::new();
        f.put("class/drm/card1/device/hwmon/hwmon4/name", "xe")
            .put("class/drm/card1/device/hwmon/hwmon4/temp2_input", "61000")
            .put("class/drm/card1/device/hwmon/hwmon4/temp2_label", "vram")
            .put("class/drm/card1/device/hwmon/hwmon4/temp1_input", "49000")
            .put("class/drm/card1/device/hwmon/hwmon4/temp1_label", "pkg");
        // a connector is not a card
        f.put("class/drm/card1-DP-1/status", "connected");
        let r = f.read();
        assert_eq!((r.gpu_load, r.gpu_temp, r.vram), (None, Some(49.0), None));
    }

    #[test]
    fn nothing_found_reads_nothing() {
        let f = Fake::new();
        f.put("class/drm/card0/device/vendor", "0x1af4");
        assert_eq!(f.read(), Reading::default());
    }

    #[test]
    fn a_renumbered_sensor_is_found_again() {
        let f = Fake::new();
        f.put("class/hwmon/hwmon1/name", "k10temp").put("class/hwmon/hwmon1/temp1_input", "50000");
        let mut s = Sensors::new(&f.0);
        assert_eq!(s.read().cpu_temp, Some(50.0));
        fs::remove_dir_all(f.0.join("class/hwmon/hwmon1")).unwrap();
        f.put("class/hwmon/hwmon4/name", "k10temp").put("class/hwmon/hwmon4/temp1_input", "52000");
        assert_eq!(s.read().cpu_temp, None);
        assert_eq!(s.read().cpu_temp, Some(52.0));
    }

    /// What this machine gives: `cargo test -p hubdeck linuxhw_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn linuxhw_live() {
        println!("hwmon: {}", sensor_names().join(", "));
        println!("found: {}", describe(&find(Path::new("/sys"))));
        let mut s = Sensors::system();
        for _ in 0..3 {
            println!("{:?}", s.read());
            std::thread::sleep(Duration::from_millis(1000));
        }
    }
}
