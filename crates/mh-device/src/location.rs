//! Where a module sits: its USB port path. The base is a tree of USB hubs, so the slot a module
//! is attached to (and which way round it is) shows up as the chain of hub port numbers.

use std::ffi::CStr;
use std::fmt;
use std::str::FromStr;

/// The base's own controller sits three hub levels below the top of the base's hub tree.
const BASE_DEPTH: usize = 3;

/// Where a device is plugged in: the USB controller and the port numbers from its root hub down,
/// e.g. `[6, 1, 4, 3]`. Two controllers of one computer both have a port 1, so with several bases the
/// ports alone do not tell them apart.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UsbPlace {
    /// As the system names it: `PCIROOT(0)#PCI(0102)#USBROOT(0)` on Windows, the bus on macOS and Linux.
    pub controller: String,
    pub ports: Vec<u8>,
}

impl UsbPlace {
    /// The place only when it says something: a path without ports is none.
    fn some(controller: impl Into<String>, ports: Vec<u8>) -> Option<Self> {
        (!ports.is_empty()).then(|| Self { controller: controller.into(), ports })
    }

    /// Whether the device sits under `top` (or is it).
    pub fn under(&self, top: &UsbPlace) -> bool {
        self.controller == top.controller && self.ports.starts_with(&top.ports)
    }

    /// Eight signs for the place (FNV-1a of its text), to tell apart two modules with one serial number.
    pub fn tag(&self) -> String {
        format!("{:08x}", self.to_string().bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193)))
    }

    /// [`slot_in_base`] for a base on the same controller.
    pub fn slot_in(&self, base: &UsbPlace) -> Option<String> {
        (self.controller == base.controller).then(|| slot_in_base(&self.ports, &base.ports))?
    }
}

/// `<controller>/6.1.4.3`, as settings keep it; without a controller only the ports.
impl fmt::Display for UsbPlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.controller.is_empty() {
            write!(f, "{}/", self.controller)?;
        }
        f.write_str(&self.ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("."))
    }
}

impl FromStr for UsbPlace {
    type Err = std::num::ParseIntError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (controller, ports) = s.rsplit_once('/').unwrap_or(("", s));
        Ok(Self { controller: controller.into(), ports: ports.split('.').map(str::parse).collect::<Result<_, _>>()? })
    }
}

/// Where the device behind a HID path is plugged in; `None` when the platform does not expose it.
pub fn usb_place(hid_path: &CStr) -> Option<UsbPlace> {
    platform::usb_place(hid_path)
}

/// The top of a base's own hub tree, from where the base's controller sits: everything under it is
/// on that base.
pub fn base_root(base: &UsbPlace) -> Option<UsbPlace> {
    let ports = base.ports.get(..base.ports.len().checked_sub(BASE_DEPTH)?)?;
    Some(UsbPlace { controller: base.controller.clone(), ports: ports.to_vec() })
}

/// Slot of a module inside its base as dash-separated port numbers relative to the top of the
/// base's hub tree, e.g. `"1-4-3"`. Returns `None` if the module is not under that base.
pub fn slot_in_base(module_path: &[u8], base_path: &[u8]) -> Option<String> {
    let root = base_path.get(..base_path.len().checked_sub(BASE_DEPTH)?)?;
    let rest = module_path.strip_prefix(root)?;
    (!rest.is_empty()).then(|| rest.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("-"))
}

/// `PCIROOT(0)#PCI(0102)#USBROOT(0)#USB(6)#USB(1)#USB(4)#USB(3)` -> `PCIROOT(0)#PCI(0102)#USBROOT(0)`
/// and `[6, 1, 4, 3]`.
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_location_path(s: &str) -> Option<UsbPlace> {
    let ports = s.split('#').filter_map(|part| part.strip_prefix("USB(")?.strip_suffix(')')?.parse().ok()).collect();
    UsbPlace::some(s.split("#USB(").next().unwrap_or(""), ports)
}

#[cfg(windows)]
mod platform {
    use std::ffi::CStr;

    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{CM_Get_DevNode_PropertyW, CM_Get_Parent, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS};
    use windows_sys::Win32::Devices::Properties::DEVPKEY_Device_LocationPaths;

    use super::UsbPlace;

    /// `\\?\HID#VID_2516&PID_01FE#9&3620a662&0&0000#{4d1e55b2-...}` -> `HID\VID_2516&PID_01FE\9&3620a662&0&0000`
    fn instance_id(hid_path: &str) -> Option<String> {
        let trimmed = hid_path.strip_prefix(r"\\?\")?;
        let without_guid = trimmed.rsplit_once("#{").map_or(trimmed, |(head, _)| head);
        Some(without_guid.replace('#', r"\"))
    }

    pub fn usb_place(hid_path: &CStr) -> Option<UsbPlace> {
        let id = instance_id(hid_path.to_str().ok()?)?;
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        let mut hid_node = 0u32;
        let mut usb_node = 0u32;
        // SAFETY: plain CfgMgr32 calls with valid, NUL-terminated input and owned out-params.
        unsafe {
            if CM_Locate_DevNodeW(&mut hid_node, wide.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
                return None;
            }
            // the HID node has no location; its parent (the USB device) does
            if CM_Get_Parent(&mut usb_node, hid_node, 0) != CR_SUCCESS {
                return None;
            }
            let mut prop_type = 0u32;
            let mut size = 0u32;
            CM_Get_DevNode_PropertyW(usb_node, &DEVPKEY_Device_LocationPaths, &mut prop_type, std::ptr::null_mut(), &mut size, 0);
            if size == 0 {
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            if CM_Get_DevNode_PropertyW(usb_node, &DEVPKEY_Device_LocationPaths, &mut prop_type, buf.as_mut_ptr(), &mut size, 0) != CR_SUCCESS {
                return None;
            }
            // REG_MULTI_SZ in UTF-16; the first string is the PCI path
            let wide: Vec<u16> = buf.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            let first = wide.split(|c| *c == 0).next()?;
            super::parse_location_path(&String::from_utf16_lossy(first))
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn instance_id_from_hid_path() {
            let p = r"\\?\HID#VID_2516&PID_01FE#9&3620a662&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
            assert_eq!(super::instance_id(p).as_deref(), Some(r"HID\VID_2516&PID_01FE\9&3620a662&0&0000"));
        }
    }
}

/// macOS `locationID`: the top byte is the bus, then one nibble per port from the root down,
/// ending at the first zero nibble. `0x00114300` -> bus `00`, `[1, 1, 4, 3]`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_location_id(id: u32) -> Option<UsbPlace> {
    let ports = (0..6).map(|i| ((id >> (20 - 4 * i)) & 0xF) as u8).take_while(|&p| p != 0).collect();
    UsbPlace::some(format!("{:02x}", id >> 24), ports)
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{CStr, c_char, c_void};

    use core_foundation_sys::base::{CFRelease, CFTypeRef, kCFAllocatorDefault};
    use core_foundation_sys::dictionary::CFMutableDictionaryRef;
    use core_foundation_sys::number::{CFNumberGetValue, CFNumberRef, kCFNumberSInt64Type};
    use core_foundation_sys::string::{CFStringCreateWithCString, CFStringRef, kCFStringEncodingUTF8};

    use super::UsbPlace;

    type IoObject = u32;

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IORegistryEntryIDMatching(entry_id: u64) -> CFMutableDictionaryRef;
        fn IOServiceGetMatchingService(main_port: u32, matching: CFMutableDictionaryRef) -> IoObject;
        fn IORegistryEntryGetParentEntry(entry: IoObject, plane: *const c_char, parent: *mut IoObject) -> i32;
        fn IORegistryEntryCreateCFProperty(entry: IoObject, key: CFStringRef, allocator: *const c_void, options: u32) -> CFTypeRef;
        fn IOObjectRelease(object: IoObject) -> i32;
    }

    /// hidapi's macOS path is `DevSrvsID:<registry entry id>`; walk up from the HID service to
    /// the first entry that carries `locationID` (the USB device or its interface).
    pub fn usb_place(hid_path: &CStr) -> Option<UsbPlace> {
        let entry_id: u64 = hid_path.to_str().ok()?.strip_prefix("DevSrvsID:")?.parse().ok()?;
        // SAFETY: IOKit/CoreFoundation calls with owned objects; every object we get is released.
        unsafe {
            let key = CFStringCreateWithCString(kCFAllocatorDefault, c"locationID".as_ptr(), kCFStringEncodingUTF8);
            if key.is_null() {
                return None;
            }
            // IOServiceGetMatchingService consumes the matching dictionary
            let mut entry = IOServiceGetMatchingService(0, IORegistryEntryIDMatching(entry_id));
            let mut found = None;
            for _ in 0..8 {
                if entry == 0 {
                    break;
                }
                let value = IORegistryEntryCreateCFProperty(entry, key, kCFAllocatorDefault, 0);
                if !value.is_null() {
                    let mut id = 0i64;
                    if CFNumberGetValue(value as CFNumberRef, kCFNumberSInt64Type, &mut id as *mut i64 as *mut c_void) {
                        found = Some(id as u32);
                    }
                    CFRelease(value);
                    if found.is_some() {
                        break;
                    }
                }
                let mut parent = 0;
                let ok = IORegistryEntryGetParentEntry(entry, c"IOService".as_ptr(), &mut parent) == 0;
                IOObjectRelease(entry);
                entry = if ok { parent } else { 0 };
            }
            if entry != 0 {
                IOObjectRelease(entry);
            }
            CFRelease(key as CFTypeRef);
            super::parse_location_id(found?)
        }
    }
}

/// hidapi's libusb path (the backend HubDeck uses on Linux): `<bus>-<port>.<port>...:<config>.<interface>`,
/// built from `libusb_get_port_numbers` (hidapi `libusb/hid.c`, `get_path`). `5-1.1.3.4:1.0` -> bus `5`,
/// `[1, 1, 3, 4]`.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn parse_libusb_path(s: &str) -> Option<UsbPlace> {
    let device = s.split_once(':').map_or(s, |(device, _)| device);
    let (bus, ports) = device.split_once('-')?;
    UsbPlace::some(bus, ports.split('.').map(|p| p.parse().ok()).collect::<Option<Vec<u8>>>()?)
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    use std::ffi::CStr;

    use super::UsbPlace;

    /// The libusb backend's path already carries the port chain (issue #17/#18 reporter's deck:
    /// every module logged `port path None` before this).
    pub fn usb_place(hid_path: &CStr) -> Option<UsbPlace> {
        super::parse_libusb_path(hid_path.to_str().ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The port numbers alone, as every test before the second base had them.
    fn ports(place: Option<UsbPlace>) -> Vec<u8> {
        place.map(|p| p.ports).unwrap_or_default()
    }

    #[test]
    fn parses_windows_location_paths() {
        assert_eq!(ports(parse_location_path("PCIROOT(0)#PCI(0102)#PCI(0000)#USBROOT(0)#USB(6)#USB(1)#USB(4)#USB(3)")), vec![6, 1, 4, 3]);
        assert_eq!(ports(parse_location_path("ACPI(_SB_)#ACPI(PCI0)")), Vec::<u8>::new());
    }

    #[test]
    fn the_same_ports_on_two_controllers_are_two_places() {
        let windows = |root: &str| parse_location_path(&format!("{root}#USBROOT(0)#USB(6)#USB(1)#USB(4)#USB(4)")).unwrap();
        let (a, b) = (windows("PCIROOT(0)#PCI(0102)#PCI(0000)"), windows("PCIROOT(0)#PCI(0801)#PCI(0003)"));
        assert_eq!(a.controller, "PCIROOT(0)#PCI(0102)#PCI(0000)#USBROOT(0)", "the root hub itself is no port");
        assert_eq!(a.ports, b.ports);
        assert_ne!(a, b);
        let module = UsbPlace { ports: vec![6, 2, 3], ..a.clone() };
        assert_eq!(module.slot_in(&a).as_deref(), Some("2-3"));
        assert_eq!(module.slot_in(&b), None, "the other controller's base is not this module's");
        assert!(module.under(&base_root(&a).unwrap()) && !module.under(&base_root(&b).unwrap()));
        // macOS: the top byte of the location; Linux: the bus
        let (a, b) = (parse_location_id(0x0011_4400).unwrap(), parse_location_id(0x1411_4400).unwrap());
        assert_eq!((a.controller.as_str(), b.controller.as_str()), ("00", "14"));
        assert_eq!(a.ports, b.ports);
        let (a, b) = (parse_libusb_path("5-1.1.4.4:1.0").unwrap(), parse_libusb_path("3-1.1.4.4:1.0").unwrap());
        assert_eq!((a.controller.as_str(), b.controller.as_str()), ("5", "3"));
        assert_eq!(a.ports, b.ports);
    }

    #[test]
    fn a_place_is_the_same_after_the_settings_file() {
        for s in ["PCIROOT(0)#PCI(0102)#PCI(0000)#USBROOT(0)/6.1.4.4", "14/1.2.3", "6.1.4.4"] {
            assert_eq!(s.parse::<UsbPlace>().unwrap().to_string(), s);
        }
        assert_eq!("5/1.1".parse::<UsbPlace>().unwrap(), UsbPlace { controller: "5".into(), ports: vec![1, 1] });
        let tag = |s: &str| s.parse::<UsbPlace>().unwrap().tag();
        assert!(tag("5/1.1").len() == 8 && tag("5/1.1") == tag("5/1.1") && tag("5/1.1") != tag("3/1.1"));
        assert!("5/".parse::<UsbPlace>().is_err() && "5/1.x".parse::<UsbPlace>().is_err());
    }

    #[test]
    fn a_base_plugged_in_behind_another_has_a_top_of_its_own() {
        let place = |ports: &[u8]| UsbPlace { controller: "0".into(), ports: ports.to_vec() };
        let (first, behind) = (place(&[6, 1, 4, 4]), place(&[6, 2, 1, 1, 4, 4]));
        let keys = place(&[6, 2, 1, 2, 3]);
        assert_eq!((base_root(&first), base_root(&behind)), (Some(place(&[6])), Some(place(&[6, 2, 1]))));
        // under both: whoever asks takes the longer one
        assert!(keys.under(&base_root(&first).unwrap()) && keys.under(&base_root(&behind).unwrap()));
        assert_eq!(keys.slot_in(&behind).as_deref(), Some("2-3"));
        assert_eq!(base_root(&place(&[4, 4])), None, "too short to be a base's");
    }

    #[test]
    fn parses_macos_location_ids_measured_2026_10_13() {
        assert_eq!(ports(parse_location_id(0x0011_4300)), vec![1, 1, 4, 3]); // knobs
        assert_eq!(ports(parse_location_id(0x0011_4400)), vec![1, 1, 4, 4]); // base
        assert_eq!(ports(parse_location_id(0x0012_3000)), vec![1, 2, 3]); // keys
        assert_eq!(ports(parse_location_id(0x0100_0000)), Vec::<u8>::new());
        assert_eq!(slot_in_base(&ports(parse_location_id(0x0011_3400)), &ports(parse_location_id(0x0011_4400))).as_deref(), Some("1-3-4")); // dial
    }

    #[test]
    fn parses_libusb_paths() {
        assert_eq!(ports(parse_libusb_path("5-1.1.3.4:1.0")), vec![1, 1, 3, 4]);
        assert_eq!(ports(parse_libusb_path("1-2:1.0")), vec![2]);
        assert_eq!(ports(parse_libusb_path("/dev/hidraw3")), Vec::<u8>::new());
        assert_eq!(ports(parse_libusb_path("5-1.x.3:1.0")), Vec::<u8>::new());
        // the same slots as on Windows and macOS: relative to the base, the root port drops out
        assert_eq!(slot_in_base(&ports(parse_libusb_path("5-1.1.3.4:1.0")), &ports(parse_libusb_path("5-1.1.4.4:1.0"))).as_deref(), Some("1-3-4"));
    }

    #[test]
    fn slots_relative_to_the_base_measured_2026_10_09() {
        let base = [6, 1, 4, 4];
        assert_eq!(slot_in_base(&[6, 1, 4, 3], &base).as_deref(), Some("1-4-3")); // knobs
        assert_eq!(slot_in_base(&[6, 1, 3, 4], &base).as_deref(), Some("1-3-4")); // dial
        assert_eq!(slot_in_base(&[6, 2, 3], &base).as_deref(), Some("2-3")); // keys
        assert_eq!(slot_in_base(&[6, 3, 3], &base).as_deref(), Some("3-3")); // rollers
        assert_eq!(slot_in_base(&[7, 1], &base), None, "other USB branch");
        assert_eq!(slot_in_base(&[6, 1], &[4, 4]), None, "base path too short");
    }
}
