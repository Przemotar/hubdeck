//! Tauri commands for the settings window: profiles, bindings, the action catalog, icons,
//! previews, export and import.

use serde::Serialize;
use tauri::State;

use super::actions::{self, ActionDef};
use super::profile::{Binding, Look, PROFILE_VERSION, Page, Profile};
use super::{Engine, EngineState, hotkey, icons, render};

type Res<T> = Result<T, String>;

fn io<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[tauri::command]
pub fn engine_state(engine: State<'_, Engine>) -> EngineState {
    engine.lock().state()
}

/// The key screen's pictures a second and HubDeck's CPU since the last call (the Living deck
/// panel shows them live).
#[tauri::command]
pub fn deck_rate() -> serde_json::Value {
    let (fps, cpu) = super::deck_rate();
    serde_json::json!({ "fps": fps, "cpu": cpu })
}

/// Where the key panel's frames spend their time since the last call, in ms a frame (the Living
/// deck panel's frame cost debugger, asked once a second while it is open).
#[tauri::command]
pub fn frame_cost() -> serde_json::Value {
    super::frame_cost()
}

/// Whether the living deck's GPU layers can run here (a graphics card HubDeck can use): the panel
/// says so when not (they were left out of the deck without a word). The first call starts the
/// card (about a second), on a blocking thread.
#[tauri::command]
pub async fn living_gpu() -> bool {
    tauri::async_runtime::spawn_blocking(|| super::gpu::get().is_some()).await.unwrap_or(false)
}

#[tauri::command]
pub fn gpu_left_alone() -> bool {
    super::gpu_guard::left_alone()
}

/// The scenes this computer's card cannot run (`canvas::left_out`): the window leaves their presets
/// out of its lists.
#[tauri::command]
pub async fn living_left_out() -> Vec<&'static str> {
    tauri::async_runtime::spawn_blocking(|| super::canvas::left_out().to_vec()).await.unwrap_or_default()
}

/// Somebody opened a place where scenes are picked: the ones nobody wears are made ready now (`canvas::warm_rest`).
#[tauri::command]
pub fn living_picking() {
    super::canvas::warm_rest();
}

/// The looks being tried (`x-<name>.wgsl`, A/B branches) the shader folder holds, as (kind, name):
/// the Deck look view lists one test preset for each, so a new one needs no build (owner,
/// 2026-10-29). None in a release.
#[tauri::command]
pub fn living_trials() -> Vec<(String, String)> {
    super::canvas::trials()
}

/// Stop a timer that ran out, wherever it is (the window's "Timer ran out" bar).
#[tauri::command]
pub fn timer_stop(engine: State<'_, Engine>, profile: String, control: String) {
    engine.stop_timer(profile, control);
}

/// Draw every key and the dial again, e.g. after the identify marks of arrange mode.
#[tauri::command]
pub fn engine_redraw(engine: State<'_, Engine>) {
    let _ = engine.sender().send(super::Msg::DeckChanged);
}

/// Draw the keys with one of the comparison variants (`None` = normal drawing). A diagnostic for
/// dev builds; an installed build always draws variant B.
#[tauri::command]
pub fn render_compare(engine: State<'_, Engine>, variant: Option<super::CompareVariant>) {
    if !cfg!(debug_assertions) {
        return;
    }
    engine.lock().compare = variant;
    let _ = engine.sender().send(super::Msg::DeckChanged);
}

/// Start calibrating the key panel from the saved geometry.
#[tauri::command]
pub fn calibration_start(engine: State<'_, Engine>) -> super::Calibration {
    let cal = {
        let mut s = engine.lock();
        let cal = super::Calibration { geometry: s.store.settings.panel, selected: 0 };
        s.calibration = Some(cal.clone());
        cal
    };
    engine.changed();
    cal
}

/// Change the draft from the window's buttons.
#[tauri::command]
pub fn calibration_set(engine: State<'_, Engine>, geometry: super::render::PanelGeometry, selected: usize) -> Res<()> {
    {
        let mut s = engine.lock();
        let cal = s.calibration.as_mut().ok_or("not calibrating")?;
        cal.geometry = geometry;
        cal.selected = selected % super::render::GEOMETRY_PARAMS.len();
    }
    let payload = engine.lock().calibration.clone();
    let _ = tauri::Emitter::emit(&engine.app, super::CALIBRATION_EVENT, payload);
    engine.changed();
    Ok(())
}

/// Finish calibrating; `save` keeps the draft, otherwise the saved geometry stays.
#[tauri::command]
pub fn calibration_stop(engine: State<'_, Engine>, save: bool) -> Res<()> {
    {
        let mut s = engine.lock();
        if let Some(cal) = s.calibration.take()
            && save
        {
            s.store.settings.panel = cal.geometry;
            s.store.save_settings().map_err(io)?;
        }
    }
    let _ = tauri::Emitter::emit(&engine.app, super::CALIBRATION_EVENT, Option::<super::Calibration>::None);
    let _ = engine.sender().send(super::Msg::DeckChanged);
    engine.changed();
    Ok(())
}

#[tauri::command]
pub fn profile_get(engine: State<'_, Engine>, id: String) -> Res<Profile> {
    engine.lock().store.profiles.get(&id).cloned().ok_or_else(|| format!("no profile {id}"))
}

/// Replace a whole profile (name, apps, bindings).
#[tauri::command]
pub fn profile_save(engine: State<'_, Engine>, profile: Profile) -> Res<()> {
    if profile.name.trim().is_empty() {
        return Err("a profile needs a name".into());
    }
    engine.lock().store.save_profile(profile).map_err(io)?;
    engine.changed();
    Ok(())
}

/// New empty profile, or a copy of `from`.
#[tauri::command]
pub fn profile_create(engine: State<'_, Engine>, name: String, from: Option<String>) -> Res<Profile> {
    let mut profile = engine.lock().for_window(Profile::new(name.trim()));
    if let Some(src) = from.and_then(|id| engine.lock().store.profiles.get(&id).cloned()) {
        profile.controls = src.controls;
        profile.pages = src.pages;
    }
    engine.lock().store.save_profile(profile.clone()).map_err(io)?;
    engine.changed();
    Ok(profile)
}

/// The whole of profile `id` for another of several hubs: a copy of its own there, on it at once.
#[tauri::command]
pub fn profile_copy(engine: State<'_, Engine>, id: String, hub: String) -> Res<Profile> {
    let copy = {
        let mut s = engine.lock();
        let to = s.hub_named(Some(&hub));
        let from = s.store.profiles.get(&id).cloned().ok_or_else(|| format!("no profile {id}"))?;
        let copy = Profile { id: uuid::Uuid::new_v4().to_string(), hub: s.hub_id(to), version_of: None, ..from };
        s.store.save_profile(copy.clone()).map_err(io)?;
        copy
    };
    super::insights::note_step("hub.copied");
    engine.activate(&copy.id)?;
    Ok(copy)
}

#[tauri::command]
pub fn profile_delete(engine: State<'_, Engine>, id: String) -> Res<()> {
    super::backup::create(engine.data_dir(), "before delete").map_err(io)?;
    {
        let mut s = engine.lock();
        // (of several hubs each keeps one)
        let hub = s.store.profiles.get(&id).map_or(0, |p| s.store.hub_of(p));
        if s.store.profiles.values().filter(|p| s.store.hub_of(p) == hub).count() <= 1 {
            return Err("keep at least one profile".into());
        }
        s.store.delete_profile(&id).map_err(io)?;
        if hub < s.hubs() {
            let home = s.store.home_of(hub);
            let on = s.of_mut(hub);
            if on.active.as_deref() == Some(id.as_str()) {
                on.active.clone_from(&home);
            }
            // the profile picked last goes too: app profiles give back to the new home
            if on.home.as_deref() == Some(id.as_str()) {
                on.home = home;
            }
        }
    }
    engine.changed();
    Ok(())
}

/// The user picks a profile: it shows now and becomes home (app profiles give back to it).
#[tauri::command]
pub fn profile_activate(engine: State<'_, Engine>, id: String) -> Res<()> {
    engine.activate(&id)
}

/// Apps to link to a profile: open now, then seen in front recently, with their icons.
#[tauri::command]
pub async fn apps_list() -> Vec<super::apps::AppInfo> {
    tauri::async_runtime::spawn_blocking(super::apps::list).await.unwrap_or_default()
}

/// The lights of a hub (the one named, else the one the window shows): style, brightness, reactions.
#[tauri::command]
pub fn lights_get(engine: State<'_, Engine>, hub: Option<String>) -> super::profile::LightSettings {
    let s = engine.lock();
    s.store.settings.lights_on(s.hub_named(hub.as_deref())).clone()
}

#[tauri::command]
pub fn lights_set(engine: State<'_, Engine>, lights: super::profile::LightSettings, hub: Option<String>) -> Res<()> {
    {
        let mut s = engine.lock();
        let hub = s.hub_named(hub.as_deref());
        let lights = super::profile::LightSettings { brightness: lights.brightness.min(100), ..lights };
        match s.change_style(hub, |own| own.lights = Some(lights.clone())) {
            Some(done) => done?,
            None => {
                s.store.settings.lights = lights;
                s.store.save_settings().map_err(io)?;
            }
        }
    }
    engine.changed();
    Ok(())
}

/// Is counting presses on (the Assistant tab's switch)?
#[tauri::command]
pub fn presses_counting(engine: State<'_, Engine>) -> bool {
    engine.lock().store.settings.count_presses
}

/// Count presses or not; turning it off forgets what was counted.
#[tauri::command]
pub fn presses_count_set(engine: State<'_, Engine>, on: bool) -> Res<()> {
    {
        let mut s = engine.lock();
        s.store.settings.count_presses = on;
        s.store.save_settings().map_err(io)?;
    }
    if !on {
        super::presses::forget();
    }
    Ok(())
}

/// Controls of a profile that point at something this computer does not have (after an import).
#[tauri::command]
pub async fn profile_check(engine: State<'_, Engine>, id: String) -> Res<Vec<super::check::Issue>> {
    let profile = engine.lock().store.profiles.get(&id).cloned().ok_or_else(|| format!("no profile {id}"))?;
    tauri::async_runtime::spawn_blocking(move || {
        let (audio, midi) = super::check::needs(&profile);
        let audio_devices = audio.then(|| {
            super::volume::init_thread();
            // a device is found by its name or its system id (audiodev::find)
            let devices = [super::audiodev::list(false).unwrap_or_default(), super::audiodev::list(true).unwrap_or_default()].concat();
            devices.into_iter().flat_map(|d| [d.name, d.id]).collect()
        });
        let env = super::check::Env {
            file_exists: &|p: &str| std::path::Path::new(p).exists(),
            image_exists: &super::images::exists,
            audio_devices,
            midi_ports: midi.then(super::midi::ports),
            obs: super::obs::known(),
            ha_missing: super::homeassistant::missing(),
            name_opens: &super::check::name_opens,
            plugin_installed: &super::plugins::installed,
        };
        super::check::issues(&profile, &env)
    })
    .await
    .map_err(io)
}

/// Apps and games installed on this PC (cached; `refresh` scans again), with small icons.
#[tauri::command]
pub async fn installed_list(refresh: bool) -> super::installed::Installed {
    tauri::async_runtime::spawn_blocking(move || super::installed::list_with_icons(refresh)).await.unwrap_or_default()
}

/// A key picture for an installed app or game: its cover from the launcher's cache on this PC,
/// else the program's icon. Returns the picture's name for the look.
#[tauri::command]
pub async fn installed_picture(item: super::installed::Item) -> Res<String> {
    tauri::async_runtime::spawn_blocking(move || super::installed::picture(&item)).await.map_err(io)?
}

/// "Pin this profile": no automatic switching until unpinned.
#[tauri::command]
pub fn profile_pin(engine: State<'_, Engine>, pinned: bool) -> Res<()> {
    engine.set_pinned(pinned)
}

/// "Switch in with the app" of a ready profile.
#[tauri::command]
pub fn profile_switch_in(engine: State<'_, Engine>, id: String, on: bool) -> Result<(), String> {
    engine.set_switch_in(&id, on)
}

#[tauri::command]
pub fn settings_set(engine: State<'_, Engine>, auto_switch: Option<bool>, fallback: Option<String>) -> Res<()> {
    {
        let mut s = engine.lock();
        if let Some(a) = auto_switch {
            s.store.settings.auto_switch = a;
        }
        if let Some(f) = fallback {
            if !s.store.profiles.contains_key(&f) {
                return Err(format!("no profile {f}"));
            }
            s.set_home(&f);
        }
        s.store.save_settings().map_err(io)?;
    }
    engine.changed();
    Ok(())
}

/// Save a key's drawing as a PNG (288 px), drawn off the window's thread.
#[tauri::command]
pub async fn key_png_save(look: Look, path: String) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let png = render::Renderer::default().png(&render::key_svg_sized(&look, 288))?;
        std::fs::write(&path, png).map_err(io)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The keys of a profile's page (None = the main one) as a Stream Deck icon pack; returns how many.
#[tauri::command]
pub async fn keys_export_pack(engine: State<'_, Engine>, profile: String, page: Option<String>, path: String) -> Res<usize> {
    let p = engine.lock().store.profiles.get(&profile).cloned().ok_or_else(|| format!("no profile {profile}"))?;
    let keys: Vec<(String, Look)> = (0..15)
        .filter_map(|i| {
            let id = match &page {
                Some(pg) => format!("{pg}/keys.{i}"),
                None => format!("keys.{i}"),
            };
            let b = p.controls.get(&id)?;
            let label = b.look.label.clone().filter(|l| !l.trim().is_empty()).unwrap_or_else(|| format!("Key {}", i + 1));
            Some((label.replace('\n', " "), b.look.clone()))
        })
        .collect();
    let name = p.name.clone();
    tauri::async_runtime::spawn_blocking(move || super::iconpacks::export_stream_deck(&name, &keys, std::path::Path::new(&path))).await.map_err(|e| e.to_string())?
}

/// The icons picked lately, newest first.
#[tauri::command]
pub fn recent_icons(engine: State<'_, Engine>) -> Vec<String> {
    engine.lock().store.settings.recent_icons.clone()
}

/// An icon was picked: first in the recent ones (built-in, `game:` and `emoji:` names only).
#[tauri::command]
pub fn recent_icon_add(engine: State<'_, Engine>, icon: String) -> Res<Vec<String>> {
    let known = render::icon_svg(&icon).is_some() || icon.strip_prefix(render::EMOJI_PREFIX).is_some_and(|e| !e.trim().is_empty() && e.chars().count() <= 8);
    let mut s = engine.lock();
    if known {
        let list = &mut s.store.settings.recent_icons;
        list.retain(|i| *i != icon);
        list.insert(0, icon);
        list.truncate(24);
        s.store.save_settings().map_err(io)?;
    }
    Ok(s.store.settings.recent_icons.clone())
}

/// The user's own key looks of the icon editor.
#[tauri::command]
pub fn look_templates_get(engine: State<'_, Engine>) -> Vec<super::profile::LookTemplate> {
    engine.lock().store.settings.look_templates.clone()
}

/// Replace the user's own key looks (save, rename, delete in the icon editor). A template keeps
/// only how a key looks: no label, icon or picture, and at most 60 of them.
#[tauri::command]
pub fn look_templates_set(engine: State<'_, Engine>, templates: Vec<super::profile::LookTemplate>) -> Res<()> {
    let templates: Vec<_> = templates
        .into_iter()
        .filter(|t| !t.name.trim().is_empty())
        .take(60)
        .map(|mut t| {
            t.name = t.name.trim().chars().take(40).collect();
            (t.look.label, t.look.icon, t.look.image, t.look.note) = (None, None, None, None);
            t
        })
        .collect();
    let mut s = engine.lock();
    s.store.settings.look_templates = templates;
    s.store.save_settings().map_err(io)
}

/// Set (or with `None`, clear) what one control does in a profile.
#[tauri::command]
pub fn binding_set(engine: State<'_, Engine>, profile: String, control: String, binding: Option<Binding>) -> Res<()> {
    super::insights::note_by_hand();
    if let Some(b) = &binding {
        actions::find(&b.action).ok_or_else(|| format!("unknown action {}", b.action))?;
    }
    {
        let mut s = engine.lock();
        let mut p = s.store.profiles.get(&profile).cloned().ok_or_else(|| format!("no profile {profile}"))?;
        match binding {
            Some(b) => p.controls.insert(control, b),
            None => p.controls.remove(&control),
        };
        s.store.save_profile(p).map_err(io)?;
    }
    engine.changed();
    Ok(())
}

/// Set or clear several controls of a profile in one go (a paste or a delete of a key's press,
/// hold and double press): changed on the engine's copy, so a change made just before, which the
/// window may not have heard of yet, is kept (8bitcanvascode, Discussions #3, 2026-10-19).
#[tauri::command]
pub fn bindings_set(engine: State<'_, Engine>, profile: String, bindings: std::collections::BTreeMap<String, Option<Binding>>) -> Res<()> {
    super::insights::note_by_hand();
    for b in bindings.values().flatten() {
        actions::find(&b.action).ok_or_else(|| format!("unknown action {}", b.action))?;
    }
    {
        let mut s = engine.lock();
        let mut p = s.store.profiles.get(&profile).cloned().ok_or_else(|| format!("no profile {profile}"))?;
        for (control, binding) in bindings {
            match binding {
                Some(b) => p.controls.insert(control, b),
                None => p.controls.remove(&control),
            };
        }
        s.store.save_profile(p).map_err(io)?;
    }
    engine.changed();
    Ok(())
}

#[derive(Serialize)]
pub struct PresetSummary {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    /// A test profile: the "+" menu shows these under their own heading.
    test: bool,
    /// The group it is listed in (`presets::group`).
    group: &'static str,
}

#[tauri::command]
pub fn presets_list() -> Vec<PresetSummary> {
    super::presets::catalog().into_iter().map(|p| PresetSummary { id: p.id, name: p.name, description: p.description, test: p.test, group: super::presets::group(p.id) }).collect()
}

/// Add a preset as a new profile (a fresh copy; the user's profiles are never overwritten).
#[tauri::command]
/// `kinds`: the module kinds the user has (attached and owned); None = the preset as it is.
pub fn preset_add(engine: State<'_, Engine>, id: String, kinds: Option<Vec<String>>, draft: Option<bool>) -> Res<Profile> {
    let preset = super::presets::catalog().into_iter().find(|p| p.id == id).ok_or_else(|| format!("no preset {id}"))?;
    let profile = match kinds {
        Some(k) => super::presets::adapt(preset.make(), &k),
        None => preset.make(),
    };
    let profile = engine.lock().for_window(profile);
    {
        let mut s = engine.lock();
        s.store.save_profile(profile.clone()).map_err(io)?;
        // a draft, to try on the deck first (owner's 1a, 2026-10-20: picking one only to look at it
        // added it and made it home): kept out of the bar and of switching until Add
        if draft == Some(true) {
            s.store.settings.drafts.push(profile.id.clone());
            s.store.save_settings().map_err(io)?;
        }
    }
    engine.changed();
    Ok(profile)
}

#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Screens {
    brightness: u8,
    blank_after_minutes: u32,
    blank_when_locked: bool,
    /// How app icons show on keys (Settings > Screens).
    #[serde(default)]
    app_icons: String,
    /// What HubDeck's own icons are made of (Deck look); empty = leave it (a window that does not know it).
    #[serde(default)]
    icon_material: String,
    /// The dial's face for a level (`steel`, `plain`); empty = leave it.
    #[serde(default)]
    dial_face: String,
    /// The font for text on the deck (empty = HubDeck's own).
    #[serde(default)]
    deck_font: String,
    /// Dates and hours the deck writes by itself: `dmy`/`mdy`, `24`/`12`; empty = as the computer;
    /// None = leave them (a window that does not know them).
    #[serde(default)]
    date_order: Option<String>,
    #[serde(default)]
    clock_hours: Option<String>,
    /// The screensaver's effect (empty = none) and its idle minutes.
    #[serde(default)]
    saver: String,
    #[serde(default)]
    saver_after_minutes: u32,
    /// A preset's layers when `saver` is one.
    #[serde(default)]
    saver_layers: Option<Vec<super::profile::Layer>>,
    /// The dial and the lights while it runs (`clock`/`same`/`off`, `scene`/`same`/`off`).
    #[serde(default)]
    saver_dial: String,
    #[serde(default)]
    saver_lights: String,
}

/// Whether the official MasterHUB app runs now: two apps cannot drive the deck at once, and somebody who
/// comes from it usually has it starting with the computer. By the program's name, nothing else is read.
#[tauri::command]
pub async fn official_running() -> bool {
    tauri::async_runtime::spawn_blocking(|| {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
        let mut sys = System::new();
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        sys.processes().values().any(|p| is_official(&p.name().to_string_lossy()))
    })
    .await
    .unwrap_or(false)
}

fn is_official(program: &str) -> bool {
    let name = program.to_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name) == "masterhub"
}

#[cfg(test)]
#[test]
fn the_official_app_is_known_by_its_name() {
    assert!(is_official("MasterHUB.exe") && is_official("MasterHUB"));
    assert!(!is_official("hubdeck.exe") && !is_official("MasterHUB-Setup_1.0.0.113.exe"));
}

/// A few icons in each material, as pictures (the choice in Deck look).
#[tauri::command]
pub async fn icon_materials() -> Vec<(&'static str, Vec<String>)> {
    super::render::material_samples()
}

/// The dial's faces for a level, as pictures (the choice in Deck look).
#[tauri::command]
pub async fn dial_styles() -> Vec<(&'static str, String)> {
    tauri::async_runtime::spawn_blocking(super::render::dial_face_samples).await.unwrap_or_default()
}

/// Icons as the deck draws them, by name (the icon picker); none when they are plain lines there.
#[tauri::command]
pub async fn icon_pictures(names: Vec<String>) -> Vec<(String, String)> {
    let some = names.into_iter().take(64).collect::<Vec<_>>();
    tauri::async_runtime::spawn_blocking(move || super::render::icon_pictures(&some)).await.unwrap_or_default()
}

/// Look > Motion: what moves across the deck.
#[tauri::command]
pub fn motion_get(engine: State<'_, Engine>, hub: Option<String>) -> super::motion::Settings {
    let s = engine.lock();
    s.store.settings.motion_on(s.hub_named(hub.as_deref()))
}

/// The next change of page and the next song go by it.
#[tauri::command]
pub fn motion_set(engine: State<'_, Engine>, motion: super::motion::Settings, hub: Option<String>) -> Res<()> {
    {
        let mut s = engine.lock();
        let hub = s.hub_named(hub.as_deref());
        let motion = motion.checked();
        super::tips::switched(&s.store.settings.motion, &motion);
        // on a further hub the change of page and the song's cover are its own; what the hands and the moments do is one for all
        let was = s.store.settings.motion_on(hub);
        let page = super::motion::Settings { song_any: was.song_any, hold: was.hold, catch: was.catch, next: was.next, keep: was.keep, moments: was.moments.clone(), ..motion.clone() };
        if hub > 0 {
            let settings = &mut s.store.settings;
            let shared = std::mem::take(&mut settings.motion);
            settings.motion = super::motion::Settings {
                page: shared.page,
                kind: shared.kind,
                speed: shared.speed,
                around: shared.around,
                song: shared.song,
                song_seconds: shared.song_seconds,
                song_colours: shared.song_colours,
                ..motion
            };
            if page != was
                && let Some(own) = settings.own_style(hub)
            {
                own.motion = Some(page);
            }
        } else {
            s.store.settings.motion = motion;
        }
        s.store.save_settings().map_err(io)?;
    }
    engine.changed();
    Ok(())
}

#[tauri::command]
pub fn screens_get(engine: State<'_, Engine>, hub: Option<String>) -> Screens {
    let shared = engine.lock();
    let hub = shared.hub_named(hub.as_deref());
    let s = &shared.store.settings;
    let (saver, text) = (s.saver_on(hub), s.text_on(hub));
    Screens {
        brightness: s.screen_brightness,
        blank_after_minutes: s.blank_after_minutes,
        blank_when_locked: s.blank_when_locked,
        app_icons: text.app_icons,
        icon_material: text.icon_material,
        dial_face: text.dial_face,
        deck_font: text.deck_font.unwrap_or_default(),
        date_order: Some(s.date_order.clone().unwrap_or_default()),
        clock_hours: Some(s.clock_hours.clone().unwrap_or_default()),
        saver: saver.effect,
        saver_after_minutes: saver.after_minutes,
        saver_layers: saver.layers,
        saver_dial: saver.dial.unwrap_or_else(|| "clock".into()),
        saver_lights: saver.lights.unwrap_or_else(|| "scene".into()),
    }
}

/// Screen brightness and when screens turn off; applied within half a second.
#[tauri::command]
pub fn screens_set(engine: State<'_, Engine>, screens: Screens, hub: Option<String>) -> Res<()> {
    let hub = engine.lock().hub_named(hub.as_deref());
    if hub > 0 {
        return further_screens_set(&engine, screens, hub);
    }
    let icons_changed = {
        let mut s = engine.lock();
        s.store.settings.screen_brightness = screens.brightness.clamp(5, 100);
        s.store.settings.blank_after_minutes = screens.blank_after_minutes.min(240);
        s.store.settings.blank_when_locked = screens.blank_when_locked;
        s.store.settings.saver = Some(screens.saver.clone()).filter(|e| super::saver::known(e)).unwrap_or_default();
        s.store.settings.saver_layers = screens.saver_layers.clone().filter(|_| super::saver::preset(&s.store.settings.saver).is_some());
        if !screens.saver_dial.is_empty() {
            s.store.settings.saver_dial = Some(screens.saver_dial.clone()).filter(|d| d != "clock" && ["same", "off"].contains(&d.as_str()));
        }
        if !screens.saver_lights.is_empty() {
            s.store.settings.saver_lights = Some(screens.saver_lights.clone()).filter(|l| l != "scene" && ["same", "off"].contains(&l.as_str()));
        }
        if screens.saver_after_minutes > 0 {
            s.store.settings.saver_after_minutes = screens.saver_after_minutes.min(240);
        }
        let mut changed = !screens.app_icons.is_empty() && screens.app_icons != s.store.settings.app_icons;
        if changed {
            s.store.settings.app_icons = screens.app_icons.clone();
            super::render::set_app_icons(&screens.app_icons);
        }
        if ["enamel", "glass", "clay", "line"].contains(&screens.icon_material.as_str()) && screens.icon_material != s.store.settings.icon_material {
            s.store.settings.icon_material = screens.icon_material.clone();
            super::render::set_icon_material(&screens.icon_material);
            super::render::warm_icons(s.store.looks());
            changed = true;
        }
        if ["steel", "plain"].contains(&screens.dial_face.as_str()) && screens.dial_face != s.store.settings.dial_face {
            s.store.settings.dial_face = screens.dial_face.clone();
            s.store.settings.dial_picked = true;
            changed = true;
        }
        let font = Some(screens.deck_font.trim().to_string()).filter(|f| !f.is_empty());
        if font != s.store.settings.deck_font {
            super::render::set_deck_font(font.as_deref());
            s.store.settings.deck_font = font;
            changed = true;
        }
        let one_of = |v: &str, known: [&str; 2]| known.contains(&v).then(|| v.to_string());
        let before = (s.store.settings.date_order.clone(), s.store.settings.clock_hours.clone());
        if let Some(order) = &screens.date_order {
            s.store.settings.date_order = one_of(order, ["dmy", "mdy"]);
        }
        if let Some(hours) = &screens.clock_hours {
            s.store.settings.clock_hours = one_of(hours, ["24", "12"]);
        }
        if before != (s.store.settings.date_order.clone(), s.store.settings.clock_hours.clone()) {
            super::when::set(s.store.settings.date_order.as_deref().unwrap_or_default(), s.store.settings.clock_hours.as_deref().unwrap_or_default());
            changed = true;
        }
        s.store.save_settings().map_err(io)?;
        changed
    };
    if icons_changed {
        engine.changed(); // redraw the keys
    }
    Ok(())
}

/// The same for a further hub: its screensaver, icons and letters are its own from the first change on, the rest is every hub's.
fn further_screens_set(engine: &Engine, screens: Screens, hub: usize) -> Res<()> {
    use super::hubs::{SaverStyle, TextStyle};
    {
        let mut s = engine.lock();
        let settings = &mut s.store.settings;
        let (was, text_was) = (settings.saver_on(hub), settings.text_on(hub));
        let of = |v: &str, usual: &str, before: &Option<String>| if v.is_empty() { before.clone() } else { Some(v.to_string()).filter(|v| v != usual && ["same", "off"].contains(&v.as_str())) };
        let effect = Some(screens.saver.clone()).filter(|e| super::saver::known(e)).unwrap_or_default();
        let saver = SaverStyle {
            layers: screens.saver_layers.clone().filter(|_| super::saver::preset(&effect).is_some()),
            effect,
            after_minutes: if screens.saver_after_minutes > 0 { screens.saver_after_minutes.min(240) } else { was.after_minutes },
            dial: of(&screens.saver_dial, "clock", &was.dial),
            lights: of(&screens.saver_lights, "scene", &was.lights),
        };
        let one_of = |v: &str, known: &[&str], before: &str| if known.contains(&v) { v.to_string() } else { before.to_string() };
        let text = TextStyle {
            app_icons: one_of(&screens.app_icons, &["icon", "fill", "fillLabel"], &text_was.app_icons),
            icon_material: one_of(&screens.icon_material, &["enamel", "glass", "clay", "line"], &text_was.icon_material),
            dial_face: one_of(&screens.dial_face, &["steel", "plain"], &text_was.dial_face),
            deck_font: Some(screens.deck_font.trim().to_string()).filter(|f| !f.is_empty()),
        };
        settings.screen_brightness = screens.brightness.clamp(5, 100);
        settings.blank_after_minutes = screens.blank_after_minutes.min(240);
        settings.blank_when_locked = screens.blank_when_locked;
        if let Some(own) = settings.own_style(hub) {
            if saver != was {
                own.saver = Some(saver);
            }
            if text != text_was {
                own.text = Some(text);
            }
        }
        s.store.save_settings().map_err(io)?;
    }
    engine.changed();
    Ok(())
}

/// Part of a further hub's look (`hubs::PARTS`) its own, from what it shows now, or as on the first hub again.
#[tauri::command]
pub fn hub_style(engine: State<'_, Engine>, hub: String, part: String, own: bool) -> Res<()> {
    {
        let mut s = engine.lock();
        let hub = s.hub_named(Some(&hub));
        let settings = &s.store.settings;
        let (lights, motion, saver, text) = (settings.lights_on(hub).clone(), settings.motion_on(hub), settings.saver_on(hub), settings.text_on(hub));
        s.change_style(hub, |style| match part.as_str() {
            "lights" => style.lights = own.then_some(lights),
            "motion" => style.motion = own.then_some(motion),
            "saver" => style.saver = own.then_some(saver),
            _ => style.text = own.then_some(text),
        })
        .unwrap_or_else(|| Err("the first hub is what the others are like".into()))?;
    }
    super::insights::note_step(if own { "hub.own" } else { "hub.shared" });
    engine.changed();
    Ok(())
}

/// macOS: whether HubDeck hides its icon in the Dock (it stays in the menu bar).
#[tauri::command]
pub fn dock_hidden(engine: State<'_, Engine>) -> bool {
    engine.lock().store.settings.hide_dock
}

#[tauri::command]
pub fn dock_hide(app: tauri::AppHandle, engine: State<'_, Engine>, hide: bool) -> Res<()> {
    {
        let mut s = engine.lock();
        s.store.settings.hide_dock = hide;
        s.store.save_settings().map_err(io)?;
    }
    crate::tray::dock(&app, hide);
    Ok(())
}

/// Mochi with a binding's body picture in four moments (happy, petted, hungry, asleep), as SVG,
/// for the body's Fit field (owner's 2a, 2026-10-18).
#[tauri::command]
pub async fn pet_preview(params: serde_json::Value) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || super::pet::previews(&params)).await.unwrap_or_default()
}

/// A small picture from the pictures folder for the window (a field's preview), as a data URI.
#[tauri::command]
pub async fn image_thumb(name: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || super::images::fitted(&name, 96).map(|(uri, _)| uri)).await.ok().flatten()
}

/// The font families on this computer, for the deck's text (Settings > Screens).
#[tauri::command]
pub async fn deck_fonts() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(super::render::deck_fonts).await.unwrap_or_default()
}

/// Where the profiles live now.
#[tauri::command]
pub fn profiles_dir_get(engine: State<'_, Engine>) -> (String, bool) {
    let s = engine.lock();
    (s.store.dir().to_string_lossy().to_string(), s.store.settings.profiles_dir.is_some())
}

/// Keep the profiles in another folder (None = back to the app's own). Profiles there are used;
/// the current ones are copied in when they are not there yet.
#[tauri::command]
pub fn profiles_dir_set(engine: State<'_, Engine>, dir: Option<String>) -> Res<()> {
    let data = engine.data_dir().to_path_buf();
    super::backup::create(&data, "before folder change").map_err(io)?;
    let (from, mut settings) = {
        let s = engine.lock();
        (s.store.dir().to_path_buf(), s.store.settings.clone())
    };
    settings.profiles_dir = dir.map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
    let to = super::profile::profiles_dir(&data, &settings);
    std::fs::create_dir_all(&to).map_err(io)?;
    if let Ok(entries) = std::fs::read_dir(&from) {
        for e in entries.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")) {
            let target = to.join(e.file_name());
            if !target.exists() {
                std::fs::copy(e.path(), target).map_err(io)?;
            }
        }
    }
    {
        let mut s = engine.lock();
        s.store.settings.profiles_dir = settings.profiles_dir.clone();
        s.store.save_settings().map_err(io)?;
    }
    engine.reload();
    Ok(())
}

#[tauri::command]
pub fn backups_list(engine: State<'_, Engine>) -> Vec<super::backup::BackupInfo> {
    super::backup::list(engine.data_dir())
}

#[tauri::command]
pub fn backup_now(engine: State<'_, Engine>) -> Res<String> {
    super::backup::create(engine.data_dir(), "by hand").map_err(io)
}

/// Put a backup back (the current state is backed up first) and reload the profiles.
#[tauri::command]
pub fn backup_restore(engine: State<'_, Engine>, id: String) -> Res<()> {
    super::backup::restore(engine.data_dir(), &id)?;
    engine.reload();
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    icon: &'static str,
    best: Option<u32>,
}

#[tauri::command]
pub fn games_list(app: tauri::AppHandle) -> Vec<GameSummary> {
    use tauri::Manager as _;
    let scores: std::collections::HashMap<String, u32> =
        app.path().app_data_dir().ok().and_then(|d| std::fs::read(d.join("games.json")).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    super::games::catalog().into_iter().map(|e| GameSummary { id: e.id, name: e.name, about: e.about, icon: e.icon, best: scores.get(e.id).copied() }).collect()
}

/// The wheel's fields.
#[tauri::command]
pub fn wheel_get(engine: State<'_, Engine>) -> Vec<String> {
    super::games::load_settings(engine.data_dir());
    super::games::wheel_choices()
}

/// Set the wheel's fields (2..=12; fewer means the defaults); returns what is used.
#[tauri::command]
pub fn wheel_set(engine: State<'_, Engine>, choices: Vec<String>) -> Res<Vec<String>> {
    let used = super::games::set_wheel_choices(choices);
    super::games::save_settings(engine.data_dir()).map_err(io)?;
    Ok(used)
}

/// Start (`true`) or end game mode on the deck.
#[tauri::command]
pub fn games_play(engine: State<'_, Engine>, on: bool) {
    engine.lock().games_request = Some(on);
}

#[tauri::command]
pub fn plugin_stop(id: String) -> Res<()> {
    super::plugins::stop_one(&id)
}

#[tauri::command]
pub fn plugin_start(id: String) -> Res<()> {
    super::plugins::start_one(&id)
}

/// Where a plugin's actions stand in the profiles (the question before Uninstall names them):
/// `{profile, pages, control, label}` each, profiles by name.
#[tauri::command]
pub fn plugin_uses(engine: State<'_, Engine>, id: String) -> Vec<serde_json::Value> {
    let prefix = format!("{id}/");
    let s = engine.lock();
    let mut out: Vec<serde_json::Value> = Vec::new();
    for p in s.store.profiles.values() {
        for (control, b) in &p.controls {
            if b.action.starts_with(&prefix) {
                out.push(serde_json::json!({"profile": p.name, "pages": p.pages, "control": control, "label": b.look.label}));
            }
        }
    }
    out.sort_by(|a, b| a["profile"].as_str().cmp(&b["profile"].as_str()));
    out
}

/// Uninstall a plugin: its program ends, its actions leave the library and its folder goes
/// (issue #8, 2026-10-23: there was no way to remove one). Keys that used it say it is missing.
#[tauri::command]
pub async fn plugin_uninstall(app: tauri::AppHandle, id: String) -> Res<()> {
    use tauri::Emitter as _;
    tauri::async_runtime::spawn_blocking(move || super::plugins::remove(&id)).await.map_err(|e| e.to_string())??;
    let _ = app.emit("engine://catalog", ());
    Ok(())
}

#[tauri::command]
pub fn plugins_list() -> Vec<super::plugins::PluginInfo> {
    super::plugins::list()
}

/// Install a Stream Deck plugin file (`.streamDeckPlugin`) and start it; the window re-reads the
/// action library. Returns the plugin's id.
#[tauri::command]
pub async fn sd_install(app: tauri::AppHandle, path: String) -> Res<String> {
    use tauri::Emitter as _;
    let id = tauri::async_runtime::spawn_blocking(move || std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| super::plugins::install_sd(&b))).await.map_err(|e| e.to_string())??;
    let _ = app.emit("engine://catalog", ());
    Ok(id)
}

/// A profile of the ready layout a Stream Deck plugin brings, on the deck at once. The plugin starts anew: it is told of the
/// Stream Deck the layout is for.
#[tauri::command]
pub async fn sd_layout_make(app: tauri::AppHandle, plugin: String) -> Res<String> {
    use tauri::Manager as _;
    tauri::async_runtime::spawn_blocking(move || {
        let engine = app.state::<Engine>();
        let made = super::sdprofiles::make(&plugin)?;
        let id = made.id.clone();
        {
            let mut s = engine.lock();
            let made = s.for_window(made);
            s.store.save_profile(made).map_err(io)?;
            super::sdprofiles::known(s.store.profiles.values());
        }
        engine.changed();
        super::plugins::stop_one(&plugin)?;
        super::plugins::start_one(&plugin)?;
        engine.activate(&id)?;
        Ok(id)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The address of a Stream Deck action's settings page for a control (None: it has none).
#[tauri::command]
pub fn sd_inspector(engine: State<'_, Engine>, control: String, action: String, settings: serde_json::Value) -> Option<String> {
    // a plugin knows a control by its number on the deck
    let control = engine.lock().deck_id(&control).unwrap_or(control);
    let (plugin, _) = action.split_once('/')?;
    let (sd, dir) = super::plugins::sd_of(plugin)?;
    super::sdplugins::inspector_url(plugin, &dir, &action, &control, &settings, &sd)
}

/// A web or mail link from the window, in the system's browser or mail app.
#[tauri::command]
pub fn open_link(url: String) -> Res<()> {
    if !(url.starts_with("https://") || url.starts_with("mailto:")) {
        return Err(format!("not a web or mail link: {url}"));
    }
    if crate::automation::blocks_opening(&url) {
        return Ok(());
    }
    tauri_plugin_opener::open_url(&url, None::<&str>).map_err(io)
}

/// Open the folder plugins are installed into.
#[tauri::command]
pub fn plugins_open_folder(app: tauri::AppHandle) -> Res<()> {
    use tauri_plugin_opener::OpenerExt as _;
    let dir = super::plugins::folder().ok_or("plugins are not running")?;
    if crate::automation::blocks_opening(&dir.to_string_lossy()) {
        return Ok(());
    }
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(io)
}

/// Active audio devices: (outputs, inputs).
#[tauri::command]
pub async fn audio_devices() -> (Vec<super::audiodev::Device>, Vec<super::audiodev::Device>) {
    tauri::async_runtime::spawn_blocking(|| {
        super::volume::init_thread();
        (super::audiodev::list(false).unwrap_or_default(), super::audiodev::list(true).unwrap_or_default())
    })
    .await
    .unwrap_or_default()
}

/// MIDI output ports by name (loopMIDI, IAC driver, hardware synths...).
#[tauri::command]
pub async fn midi_ports() -> Vec<String> {
    tauri::async_runtime::spawn_blocking(super::midi::ports).await.unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Integrations {
    obs_url: String,
    obs_password_set: bool,
    /// OBS answers right now (it is asked only while a profile uses it).
    obs_connected: bool,
    ha_url: String,
    ha_token_set: bool,
    streamlabs_url: String,
    streamlabs_token_set: bool,
}

#[tauri::command(async)]
pub fn integrations_get(engine: State<'_, Engine>) -> Integrations {
    // not under the engine's lock: a locked password store waits for the user
    let settings = engine.lock().store.settings.clone();
    Integrations {
        obs_url: settings.obs_url.clone().unwrap_or_else(|| super::obs::DEFAULT_URL.into()),
        obs_password_set: super::secrets::get("obs").is_some(),
        obs_connected: super::obs::names().is_some(),
        ha_url: settings.ha_url.clone().unwrap_or_default(),
        ha_token_set: super::secrets::get("homeassistant").is_some(),
        streamlabs_url: settings.streamlabs_url.clone().unwrap_or_else(|| super::streamlabs::DEFAULT_URL.into()),
        streamlabs_token_set: super::secrets::get("streamlabs").is_some(),
    }
}

/// Streamlabs Desktop: its remote-control address and, if given, the API token (empty = remove).
#[tauri::command(async)]
pub fn streamlabs_set(engine: State<'_, Engine>, url: String, token: Option<String>) -> Res<()> {
    let url = url.trim();
    let url = if url.is_empty() { super::streamlabs::DEFAULT_URL } else { url };
    if !(url.starts_with("ws://") || url.starts_with("wss://")) {
        return Err(format!("the Streamlabs address starts with ws://, e.g. {}", super::streamlabs::DEFAULT_URL));
    }
    if let Some(t) = &token {
        super::secrets::set("streamlabs", t.trim())?;
    }
    {
        let mut s = engine.lock();
        s.store.settings.streamlabs_url = (url != super::streamlabs::DEFAULT_URL).then(|| url.to_string());
        s.store.save_settings().map_err(io)?;
    }
    super::streamlabs::configure(url.to_string(), super::secrets::get("streamlabs"));
    Ok(())
}

/// Lights to the music: an 8 s metronome on the speakers while the edge follows it, to set how
/// early the predicted beats flash (Settings > Lights; owner's "2", 2026-10-19).
#[tauri::command]
pub fn music_test(engine: State<'_, Engine>) -> Res<()> {
    let file = engine.data_dir().join("metronome.wav");
    if !file.is_file() {
        std::fs::write(&file, super::beat::metronome_wav(8)).map_err(io)?;
    }
    super::beat::want(true);
    super::beat::start_test(8);
    super::sound::send(super::sound::Cmd::Play { file: file.to_string_lossy().into_owned(), volume: 0.7, device: String::new(), mode: super::sound::Mode::Restart });
    Ok(())
}

/// Spotify: (Client ID, signed in).
#[tauri::command(async)]
pub fn spotify_status(engine: State<'_, Engine>) -> (String, bool) {
    let client_id = engine.lock().store.settings.spotify_client_id.clone().unwrap_or_default();
    (client_id, super::secrets::get("spotify").is_some())
}

/// Sign in to Spotify in the browser with the user's own app (PKCE); waits up to three minutes.
#[tauri::command]
pub async fn spotify_connect(engine: State<'_, Engine>, client_id: String) -> Res<super::spotify::Account> {
    {
        let mut s = engine.lock();
        s.store.settings.spotify_client_id = Some(client_id.trim().to_string());
        s.store.save_settings().map_err(io)?;
    }
    tauri::async_runtime::spawn_blocking(move || {
        super::spotify::connect(&client_id, |url| {
            let _ = tauri_plugin_opener::open_url(url, None::<&str>);
        })
    })
    .await
    .map_err(io)?
}

/// Start recording the user's keys for a multi-action (Windows; stops by itself after 2 minutes).
#[tauri::command]
pub fn macro_record_start() -> Res<()> {
    super::recorder::start()
}

/// Stop recording: the keys as multi-action steps (Hotkey steps with the pauses in between).
#[tauri::command]
pub fn macro_record_stop() -> Vec<serde_json::Value> {
    super::recorder::stop()
}

/// Twitch: the user's own Client ID, whether this build has one of HubDeck's, signed in.
#[tauri::command(async)]
pub fn twitch_status() -> super::twitch::Status {
    super::twitch::status()
}

/// Sign in to Twitch through the user's own app ("" = the one of this build) with the device code flow; waits for the
/// approval in the browser and says who it is. The ID is kept once it worked.
#[tauri::command]
pub async fn twitch_connect(app: tauri::AppHandle, engine: State<'_, Engine>, client_id: String) -> Res<String> {
    let id = client_id.trim().to_string();
    let who = tauri::async_runtime::spawn_blocking({
        let id = id.clone();
        move || {
            super::twitch::connect(&id, |url, code| {
                let _ = tauri::Emitter::emit(&app, "twitch://code", code);
                if !crate::automation::blocks_opening("Twitch's page") {
                    let _ = tauri_plugin_opener::open_url(url, None::<&str>);
                }
            })
        }
    })
    .await
    .map_err(io)??;
    let mut s = engine.lock();
    s.store.settings.twitch_client_id = Some(id).filter(|i| !i.is_empty());
    s.store.save_settings().map_err(io)?;
    Ok(who)
}

#[tauri::command(async)]
pub fn twitch_disconnect() -> Res<()> {
    super::twitch::disconnect()
}

#[tauri::command(async)]
pub fn spotify_disconnect() -> Res<()> {
    super::secrets::set("spotify", "")
}

/// Home Assistant address and, if given, its long-lived token (empty = remove it).
#[tauri::command(async)]
pub fn homeassistant_set(engine: State<'_, Engine>, url: String, token: Option<String>) -> Res<()> {
    let url = url.trim().trim_end_matches('/');
    if !(url.is_empty() || url.starts_with("http://") || url.starts_with("https://")) {
        return Err("the Home Assistant address starts with http:// or https://, e.g. http://homeassistant.local:8123".into());
    }
    if let Some(t) = &token {
        super::secrets::set("homeassistant", t.trim())?;
    }
    {
        let mut s = engine.lock();
        s.store.settings.ha_url = (!url.is_empty()).then(|| url.to_string());
        s.store.save_settings().map_err(io)?;
    }
    super::homeassistant::configure(url.to_string(), super::secrets::get("homeassistant"));
    Ok(())
}

/// Change the OBS address and, if given, its password (empty = no password). The password goes to
/// the system's credential store.
#[tauri::command(async)]
pub fn integrations_set(engine: State<'_, Engine>, obs_url: String, obs_password: Option<String>) -> Res<()> {
    let url = obs_url.trim();
    if !(url.starts_with("ws://") || url.starts_with("wss://")) {
        return Err("the OBS address starts with ws://, e.g. ws://127.0.0.1:4455".into());
    }
    if let Some(pw) = &obs_password {
        super::secrets::set("obs", pw)?;
    }
    {
        let mut s = engine.lock();
        s.store.settings.obs_url = (url != super::obs::DEFAULT_URL).then(|| url.to_string());
        s.store.save_settings().map_err(io)?;
    }
    super::obs::configure(url.to_string(), super::secrets::get("obs"));
    Ok(())
}

/// The first-run welcome was dismissed.
#[tauri::command]
pub fn onboarding_done(engine: State<'_, Engine>) -> Res<()> {
    {
        let mut s = engine.lock();
        s.store.settings.onboarded = true;
        super::insights::set_up();
        s.store.save_settings().map_err(io)?;
    }
    engine.changed();
    Ok(())
}

/// The names a service knows for a list field (`ParamKind::Named`): `what` as in the catalog,
/// `arg` the source of an OBS filter or the text typed for a Twitch category. None while the
/// service has not answered (not connected): the window keeps a typed field. Asking also starts a
/// fresh read where the list comes from the network; the window asks again a moment later.
#[tauri::command]
pub async fn names_list(what: String, arg: Option<String>) -> Option<Vec<super::names::Name>> {
    use super::names::{Name, get};
    let arg = arg.unwrap_or_default();
    match what.as_str() {
        #[cfg(windows)]
        "monitor.physical" => {
            let models = tauri::async_runtime::spawn_blocking(super::brightness::platform::descriptions).await.ok()?;
            Some(models.into_iter().enumerate().map(|(index, label)| Name { value: (index + 1).to_string(), label }).collect())
        }
        super::camera::NAMES => tauri::async_runtime::spawn_blocking(super::camera::names).await.ok(),
        super::battery::NAMES => {
            let _ = tauri::async_runtime::spawn_blocking(super::battery::read).await;
            Some(get(&what).unwrap_or_default())
        }
        super::lamps::NAMES => tauri::async_runtime::spawn_blocking(super::lamps::list).await.ok(),
        w if w.starts_with("obs.") => {
            let all = super::obs::names()?;
            let kind = match &w[4..] {
                "filter" => format!("filter:{arg}"),
                k => k.to_string(),
            };
            Some(all.get(&kind).cloned().unwrap_or_default().iter().map(|n| Name::same(n)).collect())
        }
        w if w.starts_with("ha.") => {
            super::homeassistant::list();
            get(w)
        }
        "spotify.playlist" => {
            super::spotify::request(super::spotify::Request::ListPlaylists);
            get(&what)
        }
        "twitch.category" => {
            if arg.trim().chars().count() >= 2 {
                let _ = super::twitch::request(super::twitch::Request::SearchCategories(arg.trim().to_string()));
            }
            get(&what)
        }
        w => get(w),
    }
}

/// A line from the window's page for HubDeck's log: that it started, and every error it hits (the
/// release window has no inspector; a black window on macOS left no trace, 2026-10-15).
#[tauri::command]
pub fn window_log(error: bool, message: String) {
    let message: String = message.chars().take(2000).collect();
    if error {
        log::error!("window: {message}");
    } else {
        log::info!("window: {message}");
        super::slowlog::window(&message);
    }
}

/// Forgets what the clipboard's action remembers (`clips.rs`).
#[tauri::command]
pub fn clips_forget() {
    super::clips::forget();
}

/// Forgets what was learnt of the keys pressed next (`next.rs`).
#[tauri::command]
pub fn next_forget(engine: State<'_, Engine>) {
    let _ = engine.sender().send(super::Msg::ForgetNext);
}

/// The icon of a program as a picture for a key; returns the image name.
#[tauri::command]
pub async fn app_icon(path: String) -> Res<String> {
    tauri::async_runtime::spawn_blocking(move || super::appicon::png(&path).and_then(|png| super::images::import_bytes(&png, "png"))).await.map_err(io)?
}

/// Icons of the programs profiles are linked to, also ones not seen in front lately (by exe).
#[tauri::command]
pub async fn app_icons(exes: Vec<String>) -> std::collections::HashMap<String, Option<String>> {
    tauri::async_runtime::spawn_blocking(move || exes.into_iter().map(|e| (e.clone(), super::apps::icon_for_exe(&e))).collect()).await.unwrap_or_default()
}

/// Copy a picture into the app's images folder; returns the name to put in a look.
#[tauri::command]
pub async fn image_import(path: String) -> Res<String> {
    tauri::async_runtime::spawn_blocking(move || super::images::import(std::path::Path::new(&path))).await.map_err(io)?
}

/// Show a key page on the deck (`None` = the main page).
#[tauri::command]
pub fn page_set(engine: State<'_, Engine>, page: Option<String>, hub: Option<String>) -> Res<()> {
    let hub = engine.lock().hub_named(hub.as_deref());
    engine.set_page(hub, page)
}

/// The page a new one is copied from: a page of any profile (`page` None = its main one).
#[derive(serde::Deserialize)]
pub struct PageFrom {
    profile: String,
    page: Option<String>,
}

/// The keys of `page` (None = the main one) of `from`, with their hold and double press, as keys of the page
/// `to`. Only keys belong to pages. A key that opens a page the new page's profile does not have is left
/// out: it would do nothing there.
fn copied_keys(from: &Profile, page: Option<&str>, to: &str, has_page: impl Fn(&str) -> bool) -> Vec<(String, Binding)> {
    let prefix = page.map(|p| format!("{p}/")).unwrap_or_default();
    from.controls
        .iter()
        .filter_map(|(id, b)| Some((id.strip_prefix(&prefix)?, b)))
        .filter(|(key, _)| key.starts_with("keys."))
        .filter(|(_, b)| b.action != "core.page" || Some(actions::param_str(&b.params, "page")).is_some_and(|p| p.is_empty() || has_page(p)))
        .map(|(key, b)| (format!("{to}/{key}"), b.clone()))
        .collect()
}

/// Add a key page to a profile, empty or with the keys of another page (`from`, #20); returns it.
#[tauri::command]
pub fn page_create(engine: State<'_, Engine>, profile: String, name: String, from: Option<PageFrom>) -> Res<Page> {
    let page = Page { id: format!("p{}", &uuid::Uuid::new_v4().simple().to_string()[..8]), name: name.trim().to_string() };
    if page.name.is_empty() {
        return Err("a page needs a name".into());
    }
    {
        let mut s = engine.lock();
        let mut p = s.store.profiles.get(&profile).cloned().ok_or_else(|| format!("no profile {profile}"))?;
        let before = p.pages.last().map(|pg| pg.id.clone());
        if let Some(from) = from {
            let source = s.store.profiles.get(&from.profile).ok_or_else(|| format!("no profile {}", from.profile))?;
            if let Some(id) = from.page.as_ref().filter(|id| !source.pages.iter().any(|x| &x.id == *id)) {
                return Err(format!("no page {id}"));
            }
            let keys = copied_keys(source, from.page.as_deref(), &page.id, |id| p.pages.iter().any(|x| x.id == id));
            p.controls.extend(keys);
        }
        p.pages.push(page.clone());
        let polish = s.store.settings.language.starts_with("pl");
        // corners the copied keys use stay theirs
        for (control, binding) in page_arrows(&page.id, polish) {
            p.controls.entry(control).or_insert(binding);
        }
        // the page before gets its way on, as in Stream Deck (owner, 2026-10-16: with only the new
        // page's arrows the main page had no way to the next one)
        if let Some(control) = way_on(&p.controls, before.as_deref()) {
            let next = page_arrows(before.as_deref().unwrap_or(""), polish).pop().expect("two arrows").1;
            p.controls.insert(control, next);
        }
        s.store.save_profile(p).map_err(io)?;
    }
    engine.changed();
    Ok(page)
}

/// A new page's bottom corners step back and on through the pages, as Stream Deck does (owner's
/// pick 2a, 2026-10-16); they are ordinary keys, moved or cleared like any other.
fn page_arrows(page: &str, polish: bool) -> Vec<(String, Binding)> {
    [(10, "core.previousPage", "Previous", "Wstecz", "arrow-left"), (14, "core.nextPage", "Next", "Dalej", "skip-forward")]
        .into_iter()
        .filter_map(|(index, action, en, pl, icon)| {
            let look = serde_json::json!({"label": if polish { pl } else { en }, "icon": icon});
            let b: Binding = serde_json::from_value(serde_json::json!({"action": action, "params": {}, "look": look})).ok()?;
            Some((super::profile::control_id(Some(page), &format!("keys.{index}")), b))
        })
        .collect()
}

/// Where the page `page` (None: the main one) gets a Next page key: none when it has one already,
/// else its bottom right key, or the free key nearest to it (from the end); none when all are used.
fn way_on(controls: &std::collections::BTreeMap<String, Binding>, page: Option<&str>) -> Option<String> {
    let id = |i: usize| super::profile::control_id(page, &format!("keys.{i}"));
    if (0..15).any(|i| controls.get(&id(i)).is_some_and(|b| b.action == "core.nextPage")) {
        return None;
    }
    (0..15).rev().map(id).find(|c| controls.get(c).is_none_or(|b| b.action.is_empty()))
}

/// The page before `page` gets a Next page key (the window's "Add Next page" when nothing on the
/// deck opens the page, owner's pick 1a, 2026-10-16).
#[tauri::command]
pub fn page_add_way(engine: State<'_, Engine>, profile: String, page: String) -> Res<()> {
    {
        let mut s = engine.lock();
        let mut p = s.store.profiles.get(&profile).cloned().ok_or_else(|| format!("no profile {profile}"))?;
        let at = p.pages.iter().position(|x| x.id == page).ok_or_else(|| format!("no page {page}"))?;
        let before = (at > 0).then(|| p.pages[at - 1].id.clone());
        let polish = s.store.settings.language.starts_with("pl");
        let control = way_on(&p.controls, before.as_deref()).ok_or("the page before this one has no free key: clear one and try again")?;
        let next = page_arrows(before.as_deref().unwrap_or(""), polish).pop().expect("two arrows").1;
        p.controls.insert(control, next);
        s.store.save_profile(p).map_err(io)?;
    }
    engine.changed();
    Ok(())
}

#[tauri::command]
pub fn page_rename(engine: State<'_, Engine>, profile: String, page: String, name: String) -> Res<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a page needs a name".into());
    }
    {
        let mut s = engine.lock();
        let mut p = s.store.profiles.get(&profile).cloned().ok_or_else(|| format!("no profile {profile}"))?;
        p.pages.iter_mut().find(|x| x.id == page).ok_or_else(|| format!("no page {page}"))?.name = name.to_string();
        s.store.save_profile(p).map_err(io)?;
    }
    engine.changed();
    Ok(())
}

/// The pages with `page` moved to index `to`, the rest keeping their order; none when the page
/// is not there or `to` is past the end. Only the order changes: the keys stay under the
/// page's own id in `controls`.
fn moved_pages(pages: &[Page], page: &str, to: usize) -> Option<Vec<Page>> {
    let from = pages.iter().position(|x| x.id == page)?;
    if to >= pages.len() {
        return None;
    }
    let mut moved = pages.to_vec();
    let page = moved.remove(from);
    moved.insert(to, page);
    Some(moved)
}

#[tauri::command]
pub fn page_reorder(engine: State<'_, Engine>, profile: String, page: String, to: usize) -> Res<()> {
    {
        let mut s = engine.lock();
        let mut p = s.store.profiles.get(&profile).cloned().ok_or_else(|| format!("no profile {profile}"))?;
        p.pages = moved_pages(&p.pages, &page, to).ok_or_else(|| format!("no page {page}"))?;
        s.store.save_profile(p).map_err(io)?;
    }
    engine.changed();
    Ok(())
}

/// Remove a page and its keys; keys elsewhere that went to it now do nothing.
#[tauri::command]
pub fn page_delete(engine: State<'_, Engine>, profile: String, page: String) -> Res<()> {
    // as before deleting a profile: a page and its keys can be brought back from Backups
    super::backup::create(engine.data_dir(), "before delete").map_err(io)?;
    {
        let mut s = engine.lock();
        let mut p = s.store.profiles.get(&profile).cloned().ok_or_else(|| format!("no profile {profile}"))?;
        p.pages.retain(|x| x.id != page);
        let prefix = format!("{page}/");
        p.controls.retain(|id, _| !id.starts_with(&prefix));
        s.store.save_profile(p).map_err(io)?;
        for hub in 0..s.hubs() {
            // (two hubs' profiles may each have a page of that name)
            if s.of(hub).page.as_deref() == Some(page.as_str()) && (s.hubs() == 1 || s.of(hub).active.as_deref() == Some(profile.as_str())) {
                s.of_mut(hub).page = None;
            }
        }
    }
    engine.changed();
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    actions: Vec<ActionDef>,
    special_keys: Vec<&'static str>,
    /// The icon's colour of a key with this action, by its group (`house.rs`).
    colors: std::collections::BTreeMap<&'static str, String>,
    /// Pictures of plugin groups in the library, by group name.
    group_icons: std::collections::BTreeMap<String, String>,
}

#[tauri::command]
pub fn actions_list() -> Catalog {
    let mut actions: Vec<actions::ActionDef> = actions::all().into_iter().filter(|a| super::games::GAMES_ENABLED || a.id != actions::GAMES).collect();
    // options this system does not have are not offered (Windows' volume popup on a Mac)
    for a in &mut actions {
        a.params.retain(|p| super::volume::POPUP_AVAILABLE || p.key != "popup");
    }
    // the monitors by name where the system gives them (Linux: the model, "DELL U2720Q (DP-1)")
    super::brightness::refresh_names();
    let monitors = super::brightness::names();
    if !monitors.is_empty()
        && let Some(param) = actions.iter_mut().filter(|a| a.id == "core.brightness").flat_map(|a| a.params.iter_mut()).find(|p| p.key == "monitor")
    {
        let all = std::iter::once(("all".to_string(), "All monitors".to_string()));
        param.kind = actions::ParamKind::Select { options: all.chain(monitors.into_iter().enumerate().map(|(i, name)| ((i + 1).to_string(), name))).collect() };
    }
    let colors = actions.iter().filter_map(|a| Some((a.id, super::house::icon_color(super::house::hue_for_action(a.id, &serde_json::Value::Null)?)))).collect();
    Catalog { actions, colors, special_keys: hotkey::SPECIAL_KEYS.to_vec(), group_icons: super::sdplugins::group_icons() }
}

#[derive(Serialize)]
pub struct Icon {
    name: &'static str,
    svg: &'static str,
}

#[tauri::command]
pub fn icons_list() -> Vec<Icon> {
    icons::ICONS.iter().map(|(name, svg)| Icon { name, svg }).collect()
}

/// The exact SVG the hardware gets (unrotated), for the live preview.
#[tauri::command]
pub fn preview_svg(screen: String, mut look: Look, t: Option<f32>) -> String {
    // a frame of the key's motion for the full editor's live preview (the deck's own pictures)
    look.t = t.filter(|t| t.is_finite() && *t > 0.0).map_or(0.0, |t| t % 3600.0);
    match screen.as_str() {
        "dial" => render::dial_svg(&look, None, 0),
        _ => render::key_svg(&look, 0),
    }
}

#[tauri::command]
pub fn profile_export(engine: State<'_, Engine>, id: String, path: String) -> Res<()> {
    // a .hubdeck package carries the pictures too; plain JSON only the settings
    if path.to_lowercase().ends_with(&format!(".{}", super::share::EXT)) {
        return super::share::export_package(&engine, &id, std::path::Path::new(&path));
    }
    let profile = engine.lock().store.profiles.get(&id).cloned().ok_or_else(|| format!("no profile {id}"))?;
    // whose hub it was for is this computer's matter
    std::fs::write(path, serde_json::to_vec_pretty(&Profile { hub: None, ..profile }).map_err(io)?).map_err(io)
}

/// An imported profile and what was copied to fit the user's modules (`moved` in JSON, next to
/// the profile's own fields).
#[derive(Serialize)]
pub struct Imported {
    #[serde(flatten)]
    pub profile: Profile,
    pub moved: Vec<super::presets::Moved>,
    /// Commands, web requests and scripts the profile runs: the window asks before it is used.
    pub runs: Vec<String>,
}

impl Imported {
    pub fn new(profile: Profile, moved: Vec<super::presets::Moved>) -> Self {
        let runs = super::share::runs(&profile);
        Self { profile, moved, runs }
    }
}

/// Import a profile file as a new profile (fresh id, so it never overwrites one), adapted to the
/// user's modules (the original bindings stay).
#[tauri::command]
pub fn profile_import(app: tauri::AppHandle, engine: State<'_, Engine>, path: String) -> Res<Imported> {
    super::backup::create(engine.data_dir(), "before import").map_err(io)?;
    let bytes = std::fs::read(&path).map_err(io)?;
    let adapt = |p: Profile| {
        // (its lock is free again before the modules are asked for)
        let p = engine.lock().for_window(p);
        super::api::adapt_to_user(&app, p)
    };
    // a HubDeck package (.hubdeck): the profile with its pictures
    if super::share::is_package(&bytes) {
        return super::share::import_package(&engine, &bytes, &adapt);
    }
    // a profile exported by the official MasterHUB app: a zip (starts with "PK")
    if path.to_lowercase().ends_with(".mhz") || bytes.starts_with(b"PK\x03\x04") {
        let file_name = std::path::Path::new(&path).file_name().and_then(|n| n.to_str()).unwrap_or("MasterHUB.mhz").to_string();
        let profiles = super::mhz::import(&bytes, &file_name, &mut |data, ext| super::images::import_bytes(data, ext).map_err(|e| log::warn!("mhz picture: {e}")).ok())?;
        let mut adapted: Vec<(Profile, Vec<super::presets::Moved>)> = profiles.into_iter().map(adapt).collect();
        if adapted.is_empty() {
            return Err("the .mhz file holds no profile".into());
        }
        let (first, moved) = adapted.remove(0);
        {
            let mut shared = engine.lock();
            for p in std::iter::once(first.clone()).chain(adapted.into_iter().map(|(p, _)| p)) {
                shared.store.save_profile(p).map_err(io)?;
            }
        }
        engine.changed();
        // the caller activates the returned (first) profile
        return Ok(Imported::new(first, moved));
    }
    let mut profile: Profile = serde_json::from_slice(&bytes).map_err(|e| format!("not a HubDeck profile: {e}"))?;
    if profile.version > PROFILE_VERSION {
        return Err(format!("this profile was made by a newer version (format {})", profile.version));
    }
    // actions of plugins that are not installed are kept: they work again once the plugin is there
    profile.id = uuid::Uuid::new_v4().to_string();
    profile.version = PROFILE_VERSION;
    let (profile, moved) = adapt(profile);
    engine.lock().store.save_profile(profile.clone()).map_err(io)?;
    engine.changed();
    Ok(Imported::new(profile, moved))
}

/// "Adapt to my modules": copy the turn jobs of the module kinds the user does not have to the
/// ones they have (the original bindings stay); returns what moved, empty when nothing had to.
#[tauri::command]
pub fn profile_adapt(app: tauri::AppHandle, engine: State<'_, Engine>, id: String) -> Res<Vec<super::presets::Moved>> {
    let profile = engine.lock().store.profiles.get(&id).cloned().ok_or_else(|| format!("no profile {id}"))?;
    let (profile, moved) = super::api::adapt_to_user(&app, profile);
    if !moved.is_empty() {
        engine.lock().store.save_profile(profile).map_err(io)?;
        engine.changed();
    }
    Ok(moved)
}

/// What the knob, fader and base LEDs show now, by module id (None = the module's rainbow);
/// changes come as `engine://leds`.
#[tauri::command]
pub fn leds_get(engine: State<'_, Engine>) -> std::collections::HashMap<String, Option<Vec<super::leds::LedView>>> {
    engine.lock().leds.clone()
}

/// Settings: during a call the deck shows the call app's profile (on) or switches nothing.
#[tauri::command]
pub fn call_switch_set(engine: State<'_, Engine>, on: bool) -> Res<()> {
    {
        let mut s = engine.lock();
        s.store.settings.call_switch = on;
        s.store.save_settings().map_err(io)?;
    }
    engine.changed();
    Ok(())
}

/// Settings > Plugins: plugins and other programs may run controls and actions (`run`, `run.rs`).
/// The next `run` follows it: no restart.
#[tauri::command]
pub fn api_run_set(engine: State<'_, Engine>, on: bool) -> Res<()> {
    {
        let mut s = engine.lock();
        s.store.settings.api_run = on;
        s.store.save_settings().map_err(io)?;
    }
    engine.changed();
    Ok(())
}

#[tauri::command]
pub fn language_set(engine: State<'_, Engine>, language: String) -> Res<()> {
    let language = super::localize::spoken(&language);
    let changed = {
        let mut s = engine.lock();
        let changed = s.store.settings.language != language;
        super::demo::set_language(language);
        if changed {
            s.store.settings.language = language.into();
            s.store.save_settings().map_err(io)?;
        }
        changed
    };
    if changed {
        engine.changed();
    }
    Ok(())
}

/// Whether Claude Code reports to HubDeck (HubDeck's hooks are in `~/.claude/settings.json`).
#[tauri::command]
pub fn claude_status() -> bool {
    super::agents::connected()
}

/// Connect (add HubDeck's hooks to the user's Claude Code settings) or disconnect (remove them).
/// The previous settings are kept as `settings.json.hubdeck-backup`.
#[tauri::command]
pub fn claude_connect(on: bool, approve: Option<bool>) -> Res<bool> {
    super::agents::set_connected_with(on, approve.unwrap_or_else(super::agents::approving))
}

/// Whether permission prompts of safe tools are answered on the deck.
#[tauri::command]
pub fn claude_approving() -> bool {
    super::agents::approving()
}

/// macOS: may HubDeck send keys and type (Accessibility)? Elsewhere always yes.
#[tauri::command]
pub fn accessibility_ok() -> bool {
    // the dev app gets its permissions from the program that started it (a terminal): it cannot be
    // allowed by itself, so it does not ask (the owner kept seeing the banner after allowing)
    cfg!(debug_assertions) || accessibility::trusted(false)
}

/// macOS: ask for Accessibility (the system's own dialog, which leads to System Settings). A switch
/// left on for an earlier copy signed differently (another build, the local certificate) does not
/// count for this one and stops the system from asking again, so HubDeck's own entry is cleared
/// first (the owner had to run `tccutil` by hand after installing the release .dmg, 2026-10-13).
#[tauri::command]
pub fn accessibility_ask(app: tauri::AppHandle) -> bool {
    if accessibility::trusted(false) {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        // once a run: a second reset would take away what the user has just added by hand
        static CLEARED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !CLEARED.swap(true, std::sync::atomic::Ordering::SeqCst)
            && let Err(e) = std::process::Command::new("/usr/bin/tccutil").args(["reset", "Accessibility", &app.config().identifier]).output()
        {
            log::warn!("tccutil reset: {e}");
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    let trusted = accessibility::trusted(true);
    #[cfg(target_os = "macos")]
    if !trusted && !system_lists_it(&sysinfo::System::os_version().unwrap_or_default()) {
        let page = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
        if let Err(e) = std::process::Command::new("/usr/bin/open").arg(page).spawn() {
            log::warn!("System Settings: {e}");
        }
    }
    trusted
}

// From macOS 27.3 on the system shows no question and puts no program on its Accessibility list by itself.
#[cfg(any(test, target_os = "macos"))]
fn system_lists_it(version: &str) -> bool {
    let mut parts = version.split('.').map(|n| n.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) < (27, 3)
}

#[cfg(target_os = "macos")]
mod accessibility {
    use objc2_foundation::{NSDictionary, NSNumber, NSString};

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrustedWithOptions(options: *const std::ffi::c_void) -> bool;
    }

    /// `prompt`: show the system's dialog when not trusted yet.
    pub fn trusted(prompt: bool) -> bool {
        let key = NSString::from_str("AXTrustedCheckOptionPrompt");
        let value = NSNumber::new_bool(prompt);
        let options = NSDictionary::from_slices(&[&*key], &[&*value]);
        // SAFETY: a CFDictionary (toll-free bridged NSDictionary) we own for the call.
        unsafe { AXIsProcessTrustedWithOptions((&*options as *const NSDictionary<NSString, NSNumber>).cast()) }
    }
}

#[cfg(not(target_os = "macos"))]
mod accessibility {
    pub fn trusted(_prompt: bool) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mac_from_27_3_on_leaves_its_list_to_the_user() {
        assert!(["12.7.6", "26.3.2", "27", "27.2.1"].into_iter().all(system_lists_it));
        assert!(!["27.3", "27.3.1", "27.10", "28.0"].into_iter().any(system_lists_it));
    }

    #[test]
    fn a_new_page_gets_its_arrows_in_the_bottom_corners() {
        let arrows = page_arrows("p1", false);
        assert_eq!(arrows.iter().map(|(c, b)| (c.as_str(), b.action.as_str())).collect::<Vec<_>>(), [("p1/keys.10", "core.previousPage"), ("p1/keys.14", "core.nextPage")]);
        assert_eq!(page_arrows("p1", true)[1].1.look.label.as_deref(), Some("Dalej"));
    }

    #[test]
    fn a_page_is_copied_with_its_keys_only() {
        let b = |action: &str, page: &str| serde_json::from_value::<Binding>(serde_json::json!({"action": action, "params": {"page": page}})).unwrap();
        let mut from = Profile::new("Everyday desk");
        for (id, action, page) in [
            ("keys.0", "core.launch", ""),
            ("keys.0:hold", "core.hotkey", ""),
            ("keys.16", "core.media", ""),
            ("keys.3", "core.page", "tools"),
            ("keys.4", "core.page", ""),
            ("dial", "core.volume", ""),
            ("knobs.1", "core.volume", ""),
            ("tools/keys.0", "core.text", ""),
            ("tools/keys.2:double", "core.mic", ""),
        ] {
            from.controls.insert(id.into(), b(action, page));
        }
        let ids = |page, known: bool| copied_keys(&from, page, "new", |_| known).into_iter().map(|(id, _)| id).collect::<Vec<_>>();
        // the main page: its keys and gestures, not the dial and knobs (the same on every page), not another
        // page's keys, and no key that opens a page this profile does not have
        assert_eq!(ids(None, false), ["new/keys.0", "new/keys.0:hold", "new/keys.16", "new/keys.4"]);
        assert_eq!(ids(None, true), ["new/keys.0", "new/keys.0:hold", "new/keys.16", "new/keys.3", "new/keys.4"], "copied inside its own profile");
        assert_eq!(ids(Some("tools"), false), ["new/keys.0", "new/keys.2:double"]);
    }

    #[test]
    fn the_page_before_gets_a_next_page_key_where_one_is_free() {
        let b = |action: &str| serde_json::from_value::<Binding>(serde_json::json!({"action": action, "params": {}})).unwrap();
        let mut controls = std::collections::BTreeMap::new();
        assert_eq!(way_on(&controls, None).as_deref(), Some("keys.14"));
        controls.insert("keys.14".to_string(), b("core.hotkey"));
        controls.insert("keys.13".to_string(), b("core.hotkey"));
        assert_eq!(way_on(&controls, None).as_deref(), Some("keys.12"));
        controls.insert("keys.3".to_string(), b("core.nextPage"));
        assert_eq!(way_on(&controls, None), None);
        assert_eq!(way_on(&controls, Some("p1")).as_deref(), Some("p1/keys.14"));
        for i in 0..15 {
            controls.insert(format!("p2/keys.{i}"), b("core.hotkey"));
        }
        assert_eq!(way_on(&controls, Some("p2")), None);
    }

    #[test]
    fn a_page_moves_and_keeps_everything_else_in_order() {
        let mk = |id: &str| Page { id: id.into(), name: id.into() };
        let pages = [mk("a"), mk("b"), mk("c")];
        let ids = |v: Vec<Page>| v.into_iter().map(|p| p.id).collect::<Vec<_>>();
        assert_eq!(ids(moved_pages(&pages, "a", 2).unwrap()), ["b".to_string(), "c".to_string(), "a".to_string()]);
        assert_eq!(ids(moved_pages(&pages, "c", 0).unwrap()), ["c".to_string(), "a".to_string(), "b".to_string()]);
        assert_eq!(ids(moved_pages(&pages, "b", 1).unwrap()), ["a".to_string(), "b".to_string(), "c".to_string()]);
        assert!(moved_pages(&pages, "nope", 0).is_none());
        assert!(moved_pages(&pages, "a", 3).is_none());
    }
}
