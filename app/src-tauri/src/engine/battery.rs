//! How much is left in what works without a cable: mice, keyboards, pens and earphones that speak Bluetooth's own battery
//! service, and game pads. A source of "Live value" (`live.rs`): read every few minutes while a control shows it, never
//! else. Only what Windows and Linux document for it: Windows has no documented way to ask a headset that is connected as
//! classic audio, so such a one is not here (`docs/KNOWLEDGE.md` > "Functions for 1.1").

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;

/// The list of what has a battery, for the window (`names_list`).
pub const NAMES: &str = "battery.device";
pub const EVERY: Duration = Duration::from_secs(300);
/// Below this it is red, and the dial says it once.
pub const LOW: u8 = 20;
/// Charged above this it may be said again.
const CHARGED: u8 = 30;

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub name: String,
    pub left: u8,
}

/// The device asked for by its name, or the one with the least left.
pub fn pick<'a>(all: &'a [Device], wanted: &str) -> Option<&'a Device> {
    if wanted.is_empty() { all.iter().min_by_key(|d| d.left) } else { all.iter().find(|d| d.name == wanted) }
}

/// Reads them all now. Blocks: a device may take a second to answer.
pub fn read() -> Result<Vec<Device>, String> {
    let mut all = match sample() {
        Some(made) => made,
        None => platform::read()?,
    };
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all.dedup_by(|a, b| a.name == b.name);
    super::names::set(NAMES, all.iter().map(|d| super::names::Name { value: d.name.clone(), label: format!("{} ({} %)", d.name, d.left) }).collect());
    Ok(all)
}

/// A test copy's own, for its pictures: `HUBDECK_SAMPLE_BATTERY=Mouse=72,Pad=18`.
fn sample() -> Option<Vec<Device>> {
    crate::automation::get()?;
    let one = |d: &str| d.split_once('=').and_then(|(name, left)| Some(Device { name: name.into(), left: left.parse().ok()? }));
    Some(std::env::var("HUBDECK_SAMPLE_BATTERY").ok()?.split(',').filter_map(one).collect())
}

static SAID: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Whether this one's low battery is to be said now: once, until it was charged.
pub fn to_say(d: &Device) -> bool {
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    let said = said.get_or_insert_with(HashSet::new);
    if d.left >= CHARGED {
        said.remove(&d.name);
    }
    d.left < LOW && said.insert(d.name.clone())
}

#[cfg(windows)]
mod platform {
    use windows::Devices::Bluetooth::GenericAttributeProfile::{GattCharacteristicUuids, GattCommunicationStatus, GattServiceUuids};
    use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothLEDevice};
    use windows::Devices::Enumeration::DeviceInformation;
    use windows::Gaming::Input::RawGameController;
    use windows::Storage::Streams::DataReader;
    use windows::core::Result;

    use super::Device;

    pub fn read() -> std::result::Result<Vec<Device>, String> {
        // each reading fails alone: a computer without Bluetooth still has a pad
        let mut out = bluetooth().unwrap_or_else(|e| {
            log::info!("batteries over Bluetooth: {}", e.message());
            Vec::new()
        });
        out.extend(pads().unwrap_or_default());
        Ok(out)
    }

    /// Everything connected that has Bluetooth's battery service (0x180F).
    fn bluetooth() -> Result<Vec<Device>> {
        let connected = BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)?;
        let mut out = Vec::new();
        for info in DeviceInformation::FindAllAsyncAqsFilter(&connected)?.join()? {
            let Ok(Some(left)) = level(&info) else { continue };
            out.push(Device { name: info.Name()?.to_string(), left });
        }
        Ok(out)
    }

    fn level(info: &DeviceInformation) -> Result<Option<u8>> {
        let device = BluetoothLEDevice::FromIdAsync(&info.Id()?)?.join()?;
        let services = device.GetGattServicesForUuidAsync(GattServiceUuids::Battery()?)?.join()?;
        if services.Status()? != GattCommunicationStatus::Success {
            return Ok(None);
        }
        for service in services.Services()? {
            let found = service.GetCharacteristicsForUuidAsync(GattCharacteristicUuids::BatteryLevel()?)?.join()?;
            if found.Status()? != GattCommunicationStatus::Success {
                continue;
            }
            for c in found.Characteristics()? {
                // from the device: without this Windows answers with what it read once, days ago perhaps
                let read = c.ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached)?.join()?;
                if read.Status()? == GattCommunicationStatus::Success {
                    let left = DataReader::FromBuffer(&read.Value()?)?.ReadByte()?;
                    return Ok(Some(left.min(100)));
                }
            }
        }
        Ok(None)
    }

    fn pads() -> Result<Vec<Device>> {
        // the first look asks the system to find them; the list fills a moment later
        if RawGameController::RawGameControllers()?.Size()? == 0 {
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        let mut out = Vec::new();
        for pad in RawGameController::RawGameControllers()? {
            if !pad.IsWireless()? {
                continue;
            }
            let left = || -> Result<u8> {
                let r = pad.TryGetBatteryReport()?;
                let (now, full) = (r.RemainingCapacityInMilliwattHours()?.Value()?, r.FullChargeCapacityInMilliwattHours()?.Value()?);
                Ok((i64::from(now) * 100 / i64::from(full.max(1))).clamp(0, 100) as u8)
            };
            if let Ok(left) = left() {
                out.push(Device { name: pad.DisplayName()?.to_string(), left });
            }
        }
        Ok(out)
    }
}

/// The kernel's own list (`Documentation/power/power_supply_class`): what is not the computer's own battery has the scope
/// "Device".
#[cfg(any(target_os = "linux", test))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn supplies(root: &std::path::Path) -> Vec<Device> {
    let text = |dir: &std::path::Path, file: &str| std::fs::read_to_string(dir.join(file)).map(|t| t.trim().to_string()).unwrap_or_default();
    let one = |dir: std::path::PathBuf| {
        let left = text(&dir, "capacity").parse::<u8>().ok()?.min(100);
        let name = Some(text(&dir, "model_name")).filter(|n| !n.is_empty()).or_else(|| Some(dir.file_name()?.to_string_lossy().to_string()))?;
        (text(&dir, "scope") == "Device").then_some(Device { name, left })
    };
    std::fs::read_dir(root).into_iter().flatten().flatten().filter_map(|e| one(e.path())).collect()
}

#[cfg(target_os = "linux")]
mod platform {
    pub fn read() -> Result<Vec<super::Device>, String> {
        Ok(super::supplies(std::path::Path::new("/sys/class/power_supply")))
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    pub fn read() -> Result<Vec<super::Device>, String> {
        Err("batteries are read on Windows and Linux only so far".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(name: &str, left: u8) -> Device {
        Device { name: name.into(), left }
    }

    #[test]
    fn the_one_asked_for_or_the_emptiest() {
        let all = [d("Mouse", 72), d("Pad", 18), d("Pen", 90)];
        assert_eq!(pick(&all, "").map(|d| d.name.as_str()), Some("Pad"));
        assert_eq!(pick(&all, "Mouse").map(|d| d.left), Some(72));
        assert!(pick(&all, "Headphones").is_none() && pick(&[], "").is_none());
    }

    #[test]
    fn a_low_battery_is_said_once_until_it_was_charged() {
        let says = |left| to_say(&d("test mouse", left));
        assert_eq!([says(20), says(19), says(18), says(25), says(19), says(80), says(12)], [false, true, false, false, false, false, true]);
        assert!(to_say(&d("another", 5)), "each for itself");
    }

    #[test]
    fn linux_lists_devices_and_leaves_out_the_computers_own() {
        let root = std::env::temp_dir().join(format!("hubdeck-supplies-{}", std::process::id()));
        for (dir, files) in
            [("hidpp_battery_0", vec![("scope", "Device\n"), ("capacity", "64\n"), ("model_name", "MX Master\n")]), ("BAT0", vec![("capacity", "90\n")]), ("no_level", vec![("scope", "Device\n")])]
        {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            files.iter().for_each(|(f, t)| std::fs::write(root.join(dir).join(f), t).unwrap());
        }
        assert_eq!(supplies(&root), [d("MX Master", 64)]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// What is connected here and how long it takes to ask: `cargo test -p hubdeck batteries_here -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn batteries_here() {
        for _ in 0..2 {
            let t = std::time::Instant::now();
            println!("{:?} in {:?}", read(), t.elapsed());
        }
    }
}
