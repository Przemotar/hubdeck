//! Windows: which modules are attached, from the system's own list of HID devices, without opening one.
//! hidapi opens every HID device of the computer and asks ours for their names on the way (150 ms of processor a scan).
//! A keys module that is taking pictures sometimes does not answer that: Windows gives up after 5 s, and for so long a
//! module just attached was not seen (2026-12-21: 114 times in a day's log; the maker's name of the keys, 5004 ms in one
//! round of 34, everything else under 18 ms). The list alone takes 0.4 ms, and the path says which module it is.

use std::ffi::CString;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW, CM_Get_Device_Interface_ListW, CR_BUFFER_SMALL, CR_SUCCESS};
use windows_sys::Win32::Devices::HumanInterfaceDevice::GUID_DEVINTERFACE_HID;

use mh_protocol::{ModuleKind, VENDOR_ID};

/// The attached modules and their paths; None when Windows does not give the list.
pub fn modules() -> Option<Vec<(ModuleKind, CString)>> {
    let mut list = Vec::new();
    // a device that arrives between the two calls makes the list longer than asked
    for _ in 0..4 {
        let mut len = 0u32;
        // SAFETY: a valid GUID and a length to fill in; no device is named.
        if unsafe { CM_Get_Device_Interface_List_SizeW(&mut len, &GUID_DEVINTERFACE_HID, std::ptr::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) } != CR_SUCCESS {
            return None;
        }
        list = vec![0u16; len as usize];
        // SAFETY: the buffer is as long as said.
        match unsafe { CM_Get_Device_Interface_ListW(&GUID_DEVINTERFACE_HID, std::ptr::null(), list.as_mut_ptr(), len, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) } {
            CR_SUCCESS => return Some(list.split(|c| *c == 0).filter_map(|p| of_path(&String::from_utf16_lossy(p))).collect()),
            CR_BUFFER_SMALL => list.clear(),
            _ => return None,
        }
    }
    drop(list);
    None
}

/// `\\?\HID#VID_xxxx&PID_yyyy#...` of one of ours.
fn of_path(path: &str) -> Option<(ModuleKind, CString)> {
    let low = path.to_ascii_lowercase();
    let number = |key: &str| u16::from_str_radix(low.split_once(key)?.1.get(..4)?, 16).ok();
    let kind = (number("vid_")? == VENDOR_ID).then(|| number("pid_")).flatten().and_then(ModuleKind::from_product_id)?;
    Some((kind, CString::new(path).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_says_which_module_it_is() {
        let path = |vid: u16, pid: u16| format!(r"\\?\HID#VID_{vid:04X}&PID_{pid:04X}#8&2f0c&0&0000#{{4d1e55b2-f16f-11cf-88cb-001111000030}}");
        let keys = path(VENDOR_ID, ModuleKind::Keys.product_id());
        assert_eq!(of_path(&keys).map(|(k, p)| (k, p.into_string().unwrap())), Some((ModuleKind::Keys, keys)));
        assert!(of_path(&path(0x046D, ModuleKind::Keys.product_id())).is_none(), "another maker's");
        assert!(of_path(&path(VENDOR_ID, 0x0001)).is_none(), "another device of the same maker");
        assert!(of_path("").is_none() && of_path(r"\\?\HID#VID_").is_none());
    }

    #[test]
    fn the_system_gives_its_list() {
        assert!(modules().is_some());
    }
}
