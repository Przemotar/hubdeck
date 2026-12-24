//! The default speakers and microphone: list them and make one the default. Windows has no public
//! call for setting the default; every tool (SoundSwitch, EarTrumpet, NirCmd) uses the same
//! undocumented `IPolicyConfig` interface of the audio service, and so do we. Linux asks the
//! PulseAudio/PipeWire server through `pactl`, a Mac Core Audio (`macos/audiodev.m`).

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub default: bool,
}

/// Active output (`input` false) or input devices.
pub fn list(input: bool) -> Result<Vec<Device>, String> {
    platform::list(input)
}

/// The devices as [`list`] gives them, for whoever asks every second: which one is the default is asked each time, all the rest
/// (every device's name from its property store, 38 ms of processor time a second on the owner's PC, 2026-12-23) only when the
/// default is one not seen yet, and every 15 s. Empty when the system does not say.
pub fn now(input: bool) -> Vec<Device> {
    type Kept = Option<(std::time::Instant, Vec<Device>)>;
    static KEPT: [std::sync::Mutex<Kept>; 2] = [const { std::sync::Mutex::new(None) }; 2];
    let mut kept = KEPT[usize::from(input)].lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, devices)) = kept.as_mut()
        && at.elapsed() < std::time::Duration::from_secs(15)
        && let Some(default) = platform::default_id(input)
        && devices.iter().any(|d| d.id == default)
    {
        devices.iter_mut().for_each(|d| d.default = d.id == default);
        return devices.clone();
    }
    let devices = list(input).unwrap_or_default();
    *kept = Some((std::time::Instant::now(), devices.clone()));
    devices
}

/// The device a saved value names: its system id (what Stream Deck's Audio Switcher keeps, and
/// what a converted key carries), else the same name, else the same name without Windows'
/// numbering (see [`plain`]), else a name that contains it (all case-insensitive).
pub fn find<'a>(devices: &'a [Device], wanted: &str) -> Option<&'a Device> {
    let wanted = wanted.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    let bare = plain(&wanted);
    devices
        .iter()
        .find(|d| d.id.to_lowercase() == wanted)
        .or_else(|| devices.iter().find(|d| d.name.to_lowercase() == wanted))
        .or_else(|| devices.iter().find(|d| plain(&d.name) == bare))
        .or_else(|| devices.iter().find(|d| d.name.to_lowercase().contains(&wanted)))
        .or_else(|| devices.iter().find(|d| plain(&d.name).contains(&bare)))
}

/// Does a saved device value name one of these names or system ids (as [`find`] would)?
pub fn known(names_or_ids: &[String], wanted: &str) -> bool {
    let devices: Vec<Device> = names_or_ids.iter().map(|n| Device { id: n.clone(), name: n.clone(), default: false }).collect();
    find(&devices, wanted).is_some()
}

/// A device name lowercased and without the number Windows puts before a name it has seen twice:
/// "Głośniki (2 — Realtek(R) Audio)", "1 - BenQ EW277HDR (...)". The number comes and goes when
/// Windows installs the devices again (the owner's upgrade to Windows 11, 2026-11-01: "2 — "
/// was gone and his key found no speakers).
pub fn plain(name: &str) -> String {
    let c: Vec<char> = name.trim().to_lowercase().chars().collect();
    let mut out = String::with_capacity(name.len());
    let mut i = 0;
    while i < c.len() {
        if i == 0 || c[i - 1] == '(' {
            let mut j = i;
            while j < c.len() && c[j].is_ascii_digit() {
                j += 1;
            }
            let digits = j > i;
            while j < c.len() && c[j] == ' ' {
                j += 1;
            }
            if digits && j < c.len() && matches!(c[j], '—' | '–' | '-') {
                j += 1;
                while j < c.len() && c[j] == ' ' {
                    j += 1;
                }
                i = j;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

/// Devices by name and which of them is the default now: what a switch chose from.
pub type Chosen = (Vec<String>, usize);

/// Make the device `name` names (see [`find`]) the default for every role; returns the one before it and it.
pub fn set_default(input: bool, name: &str) -> Result<Chosen, String> {
    let devices = list(input)?;
    let d = find(&devices, name).ok_or_else(|| format!("no {} device named {name:?}", if input { "input" } else { "output" }))?;
    platform::set_default(&d.id)?;
    Ok(match devices.iter().find(|o| o.default && o.id != d.id) {
        Some(before) => (vec![before.name.clone(), d.name.clone()], 1),
        None => (vec![d.name.clone()], 0),
    })
}

/// Of two devices, the one to make the default: `b` while `a` is the default now, else `a`.
pub fn pick_between<'a>(devices: &'a [Device], a: &str, b: &str) -> Result<&'a Device, String> {
    let first = find(devices, a).ok_or_else(|| format!("no device named {a:?}"))?;
    let second = find(devices, b).ok_or_else(|| format!("no device named {b:?}"))?;
    Ok(if first.default { second } else { first })
}

/// A press of a key with two devices: switch to the other one.
pub fn switch_between(input: bool, a: &str, b: &str) -> Result<Chosen, String> {
    let devices = list(input)?;
    let d = pick_between(&devices, a, b)?;
    platform::set_default(&d.id)?;
    let names: Vec<String> = [a, b].iter().filter_map(|n| find(&devices, n)).map(|d| d.name.clone()).collect();
    let at = names.iter().position(|n| *n == d.name).unwrap_or(0);
    Ok((names, at))
}

/// Make the next (or previous) device the default.
pub fn cycle(input: bool, step: i32) -> Result<Chosen, String> {
    let devices = list(input)?;
    if devices.is_empty() {
        return Err(if input {
            "no microphone found: connect one, or check it in the system's sound settings"
        } else {
            "no speakers or headphones found: connect some, or check them in the system's sound settings"
        }
        .into());
    }
    let now = devices.iter().position(|d| d.default).unwrap_or(0) as i32;
    let next = (now + step).rem_euclid(devices.len() as i32) as usize;
    platform::set_default(&devices[next].id)?;
    Ok((devices.into_iter().map(|d| d.name).collect(), next))
}

#[cfg(windows)]
#[allow(non_snake_case)] // COM method names as Windows defines them
mod platform {
    use std::ffi::c_void;

    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{DEVICE_STATE_ACTIVE, ERole, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eCommunications, eConsole, eMultimedia, eRender};
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
    use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, interface};

    use super::Device;

    /// CPolicyConfigClient, the audio service's policy object.
    const POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

    // Only SetDefaultEndpoint is called; the slots before it keep the vtable in order.
    #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    unsafe trait IPolicyConfig: IUnknown {
        fn GetMixFormat(&self, a: PCWSTR, b: *mut *mut c_void) -> HRESULT;
        fn GetDeviceFormat(&self, a: PCWSTR, b: i32, c: *mut *mut c_void) -> HRESULT;
        fn ResetDeviceFormat(&self, a: PCWSTR) -> HRESULT;
        fn SetDeviceFormat(&self, a: PCWSTR, b: *mut c_void, c: *mut c_void) -> HRESULT;
        fn GetProcessingPeriod(&self, a: PCWSTR, b: i32, c: *mut i64, d: *mut i64) -> HRESULT;
        fn SetProcessingPeriod(&self, a: PCWSTR, b: *mut i64) -> HRESULT;
        fn GetShareMode(&self, a: PCWSTR, b: *mut c_void) -> HRESULT;
        fn SetShareMode(&self, a: PCWSTR, b: *mut c_void) -> HRESULT;
        fn GetPropertyValue(&self, a: PCWSTR, b: *const c_void, c: *mut c_void) -> HRESULT;
        fn SetPropertyValue(&self, a: PCWSTR, b: *const c_void, c: *mut c_void) -> HRESULT;
        fn SetDefaultEndpoint(&self, device: PCWSTR, role: ERole) -> HRESULT;
        fn SetEndpointVisibility(&self, a: PCWSTR, b: i32) -> HRESULT;
    }

    fn err(e: windows::core::Error) -> String {
        e.message().to_string()
    }

    thread_local! {
        /// One enumerator a thread, for [`default_id`].
        static ENUMERATOR: std::cell::RefCell<Option<IMMDeviceEnumerator>> = const { std::cell::RefCell::new(None) };
    }

    /// The default device's id.
    pub fn default_id(input: bool) -> Option<String> {
        ENUMERATOR.with_borrow_mut(|kept| {
            // SAFETY: COM calls on a thread the engine initialised for COM; the string is freed.
            unsafe {
                if kept.is_none() {
                    *kept = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
                }
                let id = kept.as_ref()?.GetDefaultAudioEndpoint(if input { eCapture } else { eRender }, eConsole).and_then(|d| d.GetId());
                let Ok(id) = id else {
                    // the audio service may have started again: a new one next time
                    *kept = None;
                    return None;
                };
                let s = id.to_string().ok();
                CoTaskMemFree(Some(id.0 as *const c_void));
                s
            }
        })
    }

    pub fn list(input: bool) -> Result<Vec<Device>, String> {
        let flow = if input { eCapture } else { eRender };
        // SAFETY: COM calls on a thread the engine initialised for COM; strings are freed.
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(err)?;
            let default_id = e.GetDefaultAudioEndpoint(flow, eConsole).ok().and_then(|d| d.GetId().ok()).map(|p| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const c_void));
                s
            });
            let all = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE).map_err(err)?;
            let mut out = Vec::new();
            for i in 0..all.GetCount().map_err(err)? {
                let Ok(d) = all.Item(i) else { continue };
                let Ok(pid) = d.GetId() else { continue };
                let id = pid.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pid.0 as *const c_void));
                let name = d.OpenPropertyStore(STGM_READ).ok().and_then(|store| store.GetValue(&PKEY_Device_FriendlyName).ok()).map(|v| v.to_string()).unwrap_or_else(|| id.clone());
                out.push(Device { default: Some(&id) == default_id.as_ref(), id, name });
            }
            Ok(out)
        }
    }

    pub fn set_default(id: &str) -> Result<(), String> {
        let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
        // SAFETY: COM on an initialised thread; the id buffer outlives the calls.
        unsafe {
            let policy: IPolicyConfig = CoCreateInstance(&POLICY_CONFIG_CLIENT, None, CLSCTX_ALL).map_err(err)?;
            for role in [eConsole, eMultimedia, eCommunications] {
                policy.SetDefaultEndpoint(PCWSTR(wide.as_ptr()), role).ok().map_err(err)?;
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::Device;
    use crate::engine::volume::pactl;

    /// The sinks or sources of the PulseAudio/PipeWire server. A device's id is its `pactl` name
    /// (`alsa_output.pci-0000_00_1f.3.analog-stereo`), its name the description the desktop's
    /// own sound settings show.
    pub fn list(input: bool) -> Result<Vec<Device>, String> {
        let json = pactl(&["--format=json", "list", if input { "sources" } else { "sinks" }])?;
        let default = pactl(&[if input { "get-default-source" } else { "get-default-sink" }]).unwrap_or_default();
        parse(&json, default.trim(), input)
    }

    /// The default device's id.
    pub fn default_id(input: bool) -> Option<String> {
        let id = pactl(&[if input { "get-default-source" } else { "get-default-sink" }]).ok()?;
        Some(id.trim().to_string()).filter(|id| !id.is_empty())
    }

    pub fn set_default(id: &str) -> Result<(), String> {
        pactl(&[if id_is_source(id)? { "set-default-source" } else { "set-default-sink" }, id]).map(|_| ())
    }

    /// `set_default` gets only the id: a source is what `list sources short` names.
    fn id_is_source(id: &str) -> Result<bool, String> {
        let sources = pactl(&["list", "sources", "short"])?;
        Ok(sources.lines().any(|l| l.split('\t').nth(1) == Some(id)))
    }

    /// `pactl --format=json list sinks|sources` (PulseAudio 16 or newer, and PipeWire's
    /// pipewire-pulse, whose `pactl` is PulseAudio's). Every sink has a source that records what
    /// it plays, its monitor: that is no microphone and is left out.
    pub(super) fn parse(json: &str, default: &str, input: bool) -> Result<Vec<Device>, String> {
        let all: Vec<serde_json::Value> = serde_json::from_str(json.trim()).map_err(|e| format!("pactl's device list was not understood: {e}"))?;
        let text = |v: &serde_json::Value, key: &str| v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string();
        Ok(all
            .iter()
            .filter(|d| {
                let monitor = !text(d, "monitor_source").is_empty() || text(d, "name").ends_with(".monitor") || d.pointer("/properties/device.class").and_then(|c| c.as_str()) == Some("monitor");
                !(input && monitor)
            })
            .filter_map(|d| {
                let id = text(d, "name");
                if id.is_empty() {
                    return None;
                }
                let name = Some(text(d, "description")).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
                Some(Device { default: id == default, id, name })
            })
            .collect())
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{CStr, CString, c_char};

    use super::Device;

    unsafe extern "C" {
        fn mh_audio_devices(input: i32) -> *mut c_char;
        fn mh_audio_set_default(input: i32, uid: *const c_char) -> i32;
        fn mh_free(p: *mut c_char);
    }

    /// A headset may be one device that both plays and hears, under one uid: which of the two is meant goes before it.
    const SIDES: [&str; 2] = ["out:", "in:"];

    pub fn list(input: bool) -> Result<Vec<Device>, String> {
        // SAFETY: a malloc'd, NUL-ended string from the helper or NULL, copied, then freed by it
        let text = unsafe {
            let p = mh_audio_devices(i32::from(input));
            if p.is_null() {
                return Err("Core Audio did not name its devices".into());
            }
            let text = CStr::from_ptr(p).to_string_lossy().into_owned();
            mh_free(p);
            text
        };
        Ok(parse(&text, input))
    }

    pub(super) fn parse(text: &str, input: bool) -> Vec<Device> {
        text.lines()
            .filter_map(|l| {
                let mut parts = l.split('\t');
                let (uid, name, default) = (parts.next()?, parts.next()?, parts.next()?);
                Some(Device { id: format!("{}{uid}", SIDES[usize::from(input)]), name: if name.is_empty() { uid } else { name }.to_string(), default: default == "1" })
            })
            .collect()
    }

    pub fn default_id(input: bool) -> Option<String> {
        list(input).ok()?.into_iter().find(|d| d.default).map(|d| d.id)
    }

    pub fn set_default(id: &str) -> Result<(), String> {
        let (input, uid) = id.strip_prefix(SIDES[1]).map(|u| (1, u)).or_else(|| id.strip_prefix(SIDES[0]).map(|u| (0, u))).ok_or("not a sound device of this Mac")?;
        let uid = CString::new(uid).map_err(|e| e.to_string())?;
        // SAFETY: a NUL-terminated string we own, alive for the call.
        match unsafe { mh_audio_set_default(input, uid.as_ptr()) } {
            0 => Ok(()),
            1 => Err("this device is not connected now".into()),
            e => Err(format!("macOS did not switch the device ({e})")),
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod mac_tests {
    #[test]
    fn a_line_is_a_device() {
        let all = super::platform::parse("BuiltInMic\tMikrofon\t1\nUSB:1\t\t0\nbroken\n", true);
        assert_eq!(all.iter().map(|d| (d.id.as_str(), d.name.as_str(), d.default)).collect::<Vec<_>>(), [("in:BuiltInMic", "Mikrofon", true), ("in:USB:1", "USB:1", false)]);
    }

    /// `cargo test -p hubdeck this_macs_devices -- --ignored --nocapture`: each one is made the default for a moment, then the one before.
    #[test]
    #[ignore]
    fn this_macs_devices() {
        for input in [false, true] {
            let all = super::list(input).unwrap();
            let own = all.iter().find(|d| d.default).expect("a default device").clone();
            for d in &all {
                println!("input {input}: {d:?}");
                super::platform::set_default(&d.id).unwrap();
                assert_eq!(super::platform::default_id(input).as_deref(), Some(d.id.as_str()));
            }
            super::platform::set_default(&own.id).unwrap();
            assert_eq!(super::platform::default_id(input), Some(own.id));
        }
        assert!(super::platform::set_default("out:gone").is_err());
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod platform {
    use super::Device;

    pub fn list(_input: bool) -> Result<Vec<Device>, String> {
        Err("switching audio devices is not available on this system yet".into())
    }

    pub fn default_id(_input: bool) -> Option<String> {
        None
    }

    pub fn set_default(_id: &str) -> Result<(), String> {
        Err("switching audio devices is not available on this system yet".into())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod linux_tests {
    use super::platform::parse;

    // the fields `pactl --format=json` writes (PulseAudio src/utils/pactl.c), cut to what is read
    const SINKS: &str = r#"[{"index":54,"state":"SUSPENDED","name":"alsa_output.pci-0000_00_1f.3.analog-stereo","description":"Built-in Audio Analog Stereo","monitor_source":"alsa_output.pci-0000_00_1f.3.analog-stereo.monitor","properties":{"device.class":"sound"}},
        {"index":70,"state":"RUNNING","name":"alsa_output.usb-FiiO_DAC-E10-00.iec958-stereo","description":"FiiO USB DAC-E10 Digital Stereo (IEC958)","monitor_source":"alsa_output.usb-FiiO_DAC-E10-00.iec958-stereo.monitor","properties":{}}]"#;
    const SOURCES: &str = r#"[{"index":54,"name":"alsa_output.pci-0000_00_1f.3.analog-stereo.monitor","description":"Monitor of Built-in Audio Analog Stereo","monitor_source":"alsa_output.pci-0000_00_1f.3.analog-stereo","properties":{"device.class":"monitor"}},
        {"index":55,"name":"alsa_input.pci-0000_00_1f.3.analog-stereo","description":"Built-in Audio Analog Stereo","monitor_source":"","properties":{"device.class":"sound"}},
        {"index":71,"name":"alsa_input.usb-fifine_Microphone-00.mono-fallback","description":"","monitor_source":"","properties":{}}]"#;

    #[test]
    fn sinks_are_listed_with_the_default_marked() {
        let d = parse(SINKS, "alsa_output.usb-FiiO_DAC-E10-00.iec958-stereo", false).unwrap();
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].name, "Built-in Audio Analog Stereo");
        assert_eq!(d[0].id, "alsa_output.pci-0000_00_1f.3.analog-stereo");
        assert!(!d[0].default && d[1].default);
        assert_eq!(super::find(&d, "fiio").unwrap().id, "alsa_output.usb-FiiO_DAC-E10-00.iec958-stereo");
    }

    #[test]
    fn a_monitor_is_no_microphone() {
        let d = parse(SOURCES, "alsa_input.pci-0000_00_1f.3.analog-stereo", true).unwrap();
        assert_eq!(d.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Built-in Audio Analog Stereo", "alsa_input.usb-fifine_Microphone-00.mono-fallback"]);
        assert!(d[0].default);
    }

    #[test]
    fn what_is_no_list_is_an_error() {
        assert!(parse("Invalid format value", "", false).is_err());
        assert!(parse("[]", "", false).unwrap().is_empty());
    }

    /// Lists (never changes) the audio devices: `cargo test -p hubdeck list_audio -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn list_audio_devices() {
        println!("outputs: {:?}", super::list(false));
        println!("inputs: {:?}", super::list(true));
        // setting the device that already is the default changes nothing but proves the call works
        let current = super::list(false).unwrap().into_iter().find(|d| d.default).expect("a default output");
        super::platform::set_default(&current.id).expect("pactl set-default-sink works");
        assert!(super::list(false).unwrap().iter().any(|d| d.default && d.id == current.id));
    }
}

#[cfg(test)]
mod find_tests {
    use super::{Device, find, pick_between};

    #[test]
    fn two_devices_take_turns() {
        let dev = |id: &str, name: &str, default: bool| Device { id: id.into(), name: name.into(), default };
        let now_speakers = [dev("{1}", "Speakers (Realtek)", true), dev("{2}", "Headphones (USB)", false)];
        assert_eq!(pick_between(&now_speakers, "Speakers", "Headphones").unwrap().name, "Headphones (USB)");
        let now_headphones = [dev("{1}", "Speakers (Realtek)", false), dev("{2}", "Headphones (USB)", true)];
        assert_eq!(pick_between(&now_headphones, "Speakers", "Headphones").unwrap().name, "Speakers (Realtek)");
        // a third device is the default: the first one comes
        let other = [dev("{1}", "Speakers (Realtek)", false), dev("{2}", "Headphones (USB)", false), dev("{3}", "Monitor", true)];
        assert_eq!(pick_between(&other, "Speakers", "Headphones").unwrap().name, "Speakers (Realtek)");
        assert!(pick_between(&now_speakers, "Speakers", "TV").is_err());
    }

    #[test]
    fn a_device_is_found_by_id_name_or_part_of_the_name() {
        let d = |id: &str, name: &str| Device { id: id.into(), name: name.into(), default: false };
        let devices = [d("{0.0.0.00000000}.{5306ea6f}", "LG ULTRAGEAR (NVIDIA High Definition Audio)"), d("{0.0.0.00000000}.{9c79ccff-8f51}", "Głośniki (Realtek(R) Audio)")];
        // the owner's Key 15 after its Audio Switcher key became a built-in one (2026-10-23)
        assert_eq!(find(&devices, "{0.0.0.00000000}.{9C79CCFF-8f51}").unwrap().name, "Głośniki (Realtek(R) Audio)");
        assert_eq!(find(&devices, "głośniki (realtek(r) audio)").unwrap().name, "Głośniki (Realtek(R) Audio)");
        assert_eq!(find(&devices, "ultragear").unwrap().name, "LG ULTRAGEAR (NVIDIA High Definition Audio)");
        assert!(find(&devices, "fifine").is_none());
        assert!(find(&devices, " ").is_none());
    }

    #[test]
    fn windows_numbering_does_not_lose_the_device() {
        let d = |id: &str, name: &str| Device { id: id.into(), name: name.into(), default: false };
        // the owner's speakers before and after the upgrade to Windows 11 (2026-11-01), new ids
        let after = [d("{0ddeae63}", "Głośniki (Realtek(R) Audio)"), d("{b378d7b1}", "Interfejs SPDIF (FiiO USB DAC-E10)")];
        assert_eq!(find(&after, "Głośniki (2 — Realtek(R) Audio)").unwrap().id, "{0ddeae63}");
        let before = [d("{9c79ccff}", "Głośniki (2 — Realtek(R) Audio)"), d("{2a748d9b}", "1 - BenQ EW277HDR (NVIDIA High Definition Audio)")];
        assert_eq!(find(&before, "Głośniki (Realtek(R) Audio)").unwrap().id, "{9c79ccff}");
        assert_eq!(find(&before, "BenQ EW277HDR (NVIDIA High Definition Audio)").unwrap().id, "{2a748d9b}");
        // a number that is part of the name stays
        assert_eq!(super::plain("Realtek HD Audio 2nd output (Realtek(R) Audio)"), "realtek hd audio 2nd output (realtek(r) audio)");
        assert_eq!(super::plain("Speakers (2- USB Audio)"), "speakers (usb audio)");
        assert!(super::known(&["Głośniki (Realtek(R) Audio)".into()], "Głośniki (2 — Realtek(R) Audio)"));
        assert!(!super::known(&["Głośniki (Realtek(R) Audio)".into()], "Słuchawki (USB)"));
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// Lists (never changes) the audio devices: `cargo test -p hubdeck list_audio -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn list_audio_devices() {
        crate::engine::volume::init_thread();
        println!("outputs: {:?}", super::list(false));
        println!("inputs: {:?}", super::list(true));
        // setting the device that already is the default changes nothing but proves the call works
        let current = super::list(false).unwrap().into_iter().find(|d| d.default).expect("a default output");
        super::platform::set_default(&current.id).expect("IPolicyConfig works");
        assert!(super::list(false).unwrap().iter().any(|d| d.default && d.id == current.id));
    }

    /// Reads only: `cargo test -p hubdeck the_quick_look -- --ignored --nocapture`, what [`super::now`] says beside the whole list.
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn the_quick_look_says_what_the_list_says() {
        crate::engine::volume::init_thread();
        for input in [false, true] {
            let all = super::list(input).unwrap();
            for _ in 0..3 {
                assert_eq!(super::now(input), all);
            }
            let time = |f: &dyn Fn()| (0..20).map(|_| (std::time::Instant::now(), f()).0.elapsed()).min().unwrap();
            println!(
                "{} devices, the default {:?}; the list {:?}, the quick look {:?}",
                all.len(),
                all.iter().find(|d| d.default).map(|d| &d.name),
                time(&|| drop(super::list(input))),
                time(&|| drop(super::now(input)))
            );
        }
    }
}
