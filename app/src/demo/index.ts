// Browser demo: `pnpm dev`, then open http://localhost:1420/?demo (or ?demo=welcome for the
// first-run screen). The engine is mocked with the real action catalog, icons, presets and key
// pictures from `fixture.json` (written by `cargo test -p hubdeck dump_demo_fixture -- --ignored`)
// and the owner's modules, so the UI can be designed and screenshotted without hardware.
// `&touch=keys.1` (or dial, knobs.0...) presses that control once after start, which selects it.
// `&lang=pl`: the window in Polish.
import dialStyles from "./dialStyles.json";
import materials from "./materials.json";
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { DeckSnapshot } from "../deck";
import type { Binding, EngineState, Profile } from "../engine";
import fixture from "./fixture.json";
import { setLanguage } from "../i18n";
import { demoParam } from "./params";

// `&banner=paused,dial,error`: the deck paused, a module not responding, an action error
const banners = (demoParam("banner") ?? "").split(",");

/** A sample gallery made of fixture profiles (the real one: docs/SHARING.md). */
const GALLERY_BASE = "https://raw.githubusercontent.com/Przemotar/hubdeck-profiles/main";
const GALLERY = [
  { id: "demo-obs", name: "OBS streaming", author: "Przemotar", description: "Scenes, record, stream and replay on the keys with live state; mic level on the dial; the OBS mixer on the faders.", kinds: ["keys", "dial", "faders"], tags: ["streaming", "obs"], preview: null, package: `${GALLERY_BASE}/obs-streaming/obs-streaming.hubdeck`, version: "1.0" },
  { id: fixture.profiles[0].id, name: fixture.profiles[0].name, author: "Przemotar", description: "Media, copy and paste, app volumes on the faders, scrolling on the rollers.", kinds: ["keys", "faders", "rollers"], tags: ["everyday"], preview: null, package: `${GALLERY_BASE}/everyday/everyday.hubdeck`, version: "1.0" },
  // by id, not by place in the fixture: the description must belong to the profile it names
  { id: "demo-photoshop", name: fixture.profiles.find((p) => p.id === "demo-photoshop")?.name ?? "Photoshop", author: "a HubDeck user", description: "Tools on the keys, brush size on the dial, zoom and history on the knobs.", kinds: ["keys", "dial", "knobs"], tags: ["design", "adobe"], preview: null, package: `${GALLERY_BASE}/photoshop/photoshop.hubdeck`, version: "0.9" },
];

const UPDATE = {
  version: "0.2.0",
  notes: "New look: Pro studio window and the deck drawn like the real kit.\nMy modules: set up modules you own before attaching them.\nStreamlabs, Twitch and a soundboard key.",
  date: "2026-10-20 10:00:00 +00:00",
};

// `&tests=off` leaves out the fixture's "Test: …" profiles (the README's screenshots, 2026-10-31)
const withTests = new URLSearchParams(location.search).get("tests") !== "off";
const profiles = new Map<string, Profile>((fixture.profiles as unknown as Profile[]).filter((p) => withTests || !p.name.startsWith("Test:")).map((p) => [p.id, p]));

// the first minutes in the browser demo: the steps of the demo's kit (screenshots, flows)
const tourStop = (id: string) => ({ id, keep: true, look: 0, looks: 3, controls: [] as string[], tryControl: null });
const tour = { draft: "demo-everyday", focus: "games", kit: "dialKnobs", mac: false, call: "discord", music: "Spotify", games: 12, rollers: true, steps: [] as object[], stops: ["volume", "mute", "music", "apps", "dial"].map(tourStop) };
function tourView() {
  const faders = demoParam("kit") === "faders";
  tour.kit = faders ? "faders" : "dialKnobs";
  const step = (id: string, stop = "", control: string | null = null, label = "", instead: number[] = [], on = "", others: string[] = []) => ({ id, on, stop, control, label, others, instead });
  tour.steps = [
    step("sound", "volume", faders ? "faders.4" : "knobs.2", "System", faders ? [1] : [1, 2], faders ? "faders" : "knobs", ["Discord", "Spotify"]),
    step("mic", "mute", "keys.5", "Mic", [1, 2]),
    step("apps", "apps", "keys.0", "Chrome"),
    step("look"),
    ...(faders ? [] : [step("rest", "dial")]),
  ];
  return tour;
}

// `&kit=faders`: the kit with faders instead of the dial and the knobs (screenshots of both kits)
const FADERS_KIT = demoParam("kit") === "faders";

/** Settings > Diagnostics in the demo: sample answers (firmware versions, brightness 100 and LED mode
 * 9 as PROTOCOL.md records them; the reads never recorded say so). */
type DiagRead = { name: string; id: number; hex: string | null; text: string | null; error: string | null; ms: number };
const ascii = (s: string) => [...s].map((c) => c.charCodeAt(0).toString(16).padStart(2, "0")).join(" ");
const fw = (id: number, v: string): DiagRead => ({ name: "firmware", id, hex: ascii(v), text: v, error: null, ms: 1.8 });
const val = (name: string, id: number, hex: string): DiagRead => ({ name, id, hex, text: null, error: null, ms: 1.2 });
const none = (name: string, id: number): DiagRead => ({ name, id, hex: null, text: null, error: "no sample in the demo", ms: 0 });
const m0 = (v: string, extra: DiagRead[]): DiagRead[] => [fw(0x2e, v), none("firmware parts", 0x2d), none("firmware parts 2", 0x2f), none("device info", 0x31), ...extra, none("stored config", 0x36)];
const DIAG_READS: Record<string, DiagRead[]> = {
  faders: m0("01.00.05.00", [val("brightness", 0x32, "64"), val("fader values", 0x33, "00 0c 64 32 00"), val("LED mode", 0x34, "09")]),
  knobs: m0("01.00.05.00", [val("brightness", 0x32, "64"), val("LED mode", 0x34, "09")]),
  rollers: m0("01.00.03.01", []),
  keys: [fw(0x38, "02.00.01.00"), val("screen info", 0x3b, "14 03 05 0f e0 01 10 01 01 48 48"), val("backlight", 0x3c, "64")],
  dial: [fw(0x48, "01.00.04.00"), val("screen info", 0x4b, "14 00 00 00 f0 00 f0 00 01 f0 f0"), val("backlight", 0x4c, "64")],
};

const deck: DeckSnapshot = {
  modules: [
    { id: "keys:DEMO-KEYS", kind: "keys", serial: "MHKD15DEMO0001", firmware: "02.00.01.00", slot: "2-3" },
    { id: "rollers:DEMO-ROLLERS", kind: "rollers", serial: "MHRR02DEMO0001", firmware: "01.00.03.01", slot: "3-3" },
    ...(FADERS_KIT
      ? [{ id: "faders:DEMO-FADERS", kind: "faders" as const, serial: "MHFD05DEMO0001", firmware: "01.00.05.00", slot: "1-1-3" }]
      : [
          { id: "dial:DEMO-DIAL", kind: "dial" as const, serial: "MHDD01DEMO0001", firmware: "01.00.04.00", slot: "1-3-4" },
          { id: "knobs:DEMO-KNOBS", kind: "knobs" as const, serial: "MHKB03DEMO0001", firmware: "01.00.05.00", slot: "1-4-3" },
        ]),
  ],
  orientation: "horizontal",
  turn: 270,
  turnOverride: null,
  unresponsive: banners.includes("dial") ? ["dial"] : [],
  paused: banners.includes("paused"),
};

// the owner's arrangement (2026-10-11): base turned 270 degrees on the desk
const placements: Record<string, { col: number; row: number; rotation: number }> = {
  "dial@1-3-4": { col: 0, row: 4, rotation: 90 },
  "keys@2-3": { col: 0, row: 0, rotation: 90 },
  "knobs@1-4-3": { col: 2, row: 4, rotation: 270 },
  "rollers@3-3": { col: 3, row: 0, rotation: 270 },
  // seen on the base before, detached now: on the shelf of owned modules
  "faders@1-1-3": { col: 0, row: 4, rotation: 0 },
};

let active = demoParam("profile") ?? "demo-obs";
let page: string | null = null;
let beforeTour: string | null = null;
let onboarded = new URLSearchParams(location.search).get("demo") !== "welcome" && demoParam("panel") !== "welcome";

// "Ready for your apps": profiles HubDeck made for installed apps, switching in only once switched on
const ready = new Map<string, boolean>();
for (const [id, name, exe] of [["demo-ready-firefox", "Firefox", "firefox.exe"], ["demo-ready-steam", "Steam", "steam.exe"], ["demo-ready-whatsapp", "WhatsApp", "WhatsApp.exe"]]) {
  profiles.set(id, { ...(fixture.profiles[0] as unknown as Profile), id, name, apps: [exe], inBar: false });
  ready.set(id, false);
}

const state = (): EngineState => ({
  profiles: [...profiles.values()].map((p) => ({ id: p.id, name: p.name, apps: p.apps, inBar: p.inBar ?? p.apps.length === 0, ready: ready.has(p.id), switchIn: ready.get(p.id) ?? true, keys: Array.from({ length: 15 }, (_, i) => { const l = p.controls[`keys.${i}`]?.look; return l ? (l.iconColor ?? l.bg ?? "#8b7cf6") : null; }) })),
  active,
  fallback: fixture.profiles[0].id,
  home: fixture.profiles[0].id,
  autoApp: active === "demo-obs" ? "obs64.exe" : null,
  pinned: false,
  autoSwitch: true,
  foreground: "obs64.exe",
  page,
  onboarded,
  playing: false,
});

/** A plain key picture for looks the fixture does not have (edited in the demo). */
function fallbackSvg(screen: string, look: { label?: string; bg?: string; fg?: string }) {
  const size = screen === "dial" ? 240 : 96;
  const label = (look.label ?? "").replace(/[<&>]/g, "");
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}"><rect width="100%" height="100%" fill="${look.bg ?? "#26232e"}"/><text x="50%" y="55%" text-anchor="middle" font-family="IBM Plex Sans" font-size="${size / 6}" fill="${look.fg ?? "#fff"}">${label}</text></svg>`;
}

/** JSON with the keys in order, as the fixture writes them (the look's keys come in any order). */
const sortedJson = (v: unknown) => JSON.stringify(v, (_k, x) => (x && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => (a < b ? -1 : 1))) : x));

const changed = () => void emit("engine://state", state());

let demoTemplates: { name: string; look: Record<string, unknown> }[] = [];
const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
  engine_state: () => state(),
  deck_snapshot: () => deck,
  // Settings > Diagnostics: reads as the owner's modules answered them (session 44)
  diag_read: ({ module }) => DIAG_READS[String(module).split(":")[0]] ?? [],
  diag_hold: () => null,
  diag_notes: () => ({
    notes: deck.modules.map((m) => ({ at: Date.now() - 41 * 60_000, module: m.id, what: `attached: firmware ${m.firmware}` })),
    counts: deck.modules.map((m) => ({ module: m.id, kind: "attached", count: 1 })),
  }),
  set_leds: () => null,
  draw_jpeg: () => null,
  placements_get: () => placements,
  placement_set: ({ key, placement }) => {
    if (placement) placements[key as string] = placement as (typeof placements)[string];
    else delete placements[key as string];
  },
  actions_list: () => fixture.catalog,
  icons_list: () => fixture.icons,
  // the real catalog, test presets included
  presets_list: () => fixture.presets,
  macro_record_start: () => null,
  macro_record_stop: () => [
    { action: "core.hotkey", params: { keys: "Ctrl+C", mode: "normal", hold: 30 }, delay: 0 },
    { action: "core.hotkey", params: { keys: "Alt+Tab", mode: "normal", hold: 30 }, delay: 420 },
    { action: "core.hotkey", params: { keys: "Ctrl+V", mode: "normal", hold: 30 }, delay: 310 },
  ],
  profile_get: ({ id }) => profiles.get(id as string),
  profile_activate: ({ id }) => {
    active = id as string;
    changed();
  },
  profile_delete: ({ id }) => {
    profiles.delete(id as string);
    changed();
  },
  profile_create: ({ name, from }) => {
    const base = from ? profiles.get(from as string) : undefined;
    const p = { ...(base ? structuredClone(base) : { version: 1, apps: [], controls: {} }), id: `demo-${Date.now()}`, name: name as string } as Profile;
    profiles.set(p.id, p);
    changed();
    return p;
  },
  profile_save: ({ profile }) => {
    profiles.set((profile as Profile).id, profile as Profile);
    changed();
  },
  binding_set: ({ profile, control, binding }) => {
    const p = profiles.get(profile as string);
    if (!p) return;
    if (binding) p.controls[control as string] = binding as Binding;
    else delete p.controls[control as string];
    changed();
  },
  icon_pictures: ({ names }) => (fixture.iconPictures as [string, string][]).filter(([n]) => (names as string[]).includes(n)),
  preview_svg: ({ screen, look }) =>
    (fixture.previews as Record<string, string>)[`${screen}|${sortedJson(look)}`]?.replace(/"@(\d+)@"/g, (_, i) => `"${(fixture.pictures as string[])[Number(i)]}"`) ?? fallbackSvg(screen as string, look as never),
  image_thumb: () => null,
  pet_preview: () => [],
  // the dialog plugin's confirm: the browser's own question, answered with the button's label
  "plugin:dialog|message": ({ message, buttons }) => {
    const ok = typeof buttons === "object" && buttons && "ok" in buttons ? String((buttons as { ok: unknown }).ok) : "Ok";
    return buttons ? (window.confirm(String(message)) ? ok : "Cancel") : (window.alert(String(message)), ok);
  },
  dial_styles: () => dialStyles,
  changes: () => [],
  tip_get: () => demoParam("tip") || null,
  tip_answer: () => null,
  icon_materials: () => materials,
  deck_fonts: () => ["Arial", "Meiryo", "Segoe UI", "Yu Gothic"],
  dock_hidden: () => false,
  motion_get: () => ({ page: true, kind: "cards", speed: 100, around: true, song: true, songSeconds: 3, songColours: true, songAny: false, moments: { on: true, call: true, shot: true, claude: false, download: true, timer: true, song: true } }),
  motion_set: () => null,
  screens_get: () => ({ brightness: 100, blankAfterMinutes: 0, blankWhenLocked: true }),
  integrations_get: () => ({ obsUrl: "ws://127.0.0.1:4455", obsPasswordSet: true, obsConnected: true, haUrl: "http://homeassistant.local:8123", haTokenSet: true, streamlabsUrl: "ws://127.0.0.1:59650", streamlabsTokenSet: false }),
  plugins_list: () => [
    { id: "com.example.weather", name: "Weather", version: "1.2.0", actions: 3, status: "running", connected: true, restarts: 0, permissions: ["network"], cpu: 0.4, memoryMb: 18, held: false },
    { id: "com.example.meters", name: "Hardware meters", version: "2.0.3", actions: 6, status: "running", connected: true, restarts: 0, permissions: ["processes"], cpu: 34.5, memoryMb: 212, held: false },
    { id: "com.example.pomodoro", name: "Pomodoro", version: "0.9.1", actions: 2, status: "exited (code 1)", connected: false, restarts: 2, permissions: [], cpu: null, memoryMb: null, held: false },
  ],
  plugin_stop: () => null,
  // `&runs=1`: Import picks a shared profile that runs a script, so it asks first (scripts/ui/questions.mjs)
  "plugin:dialog|open": () => (demoParam("runs") ? "C:/Users/you/Downloads/Photo backup.hubdeck" : null),
  profile_import: () => {
    const source = profiles.get("demo-everyday") ?? [...profiles.values()][0];
    const copy = { ...structuredClone(source), id: `import-${Date.now()}`, name: "Photo backup", runs: ["powershell -NoProfile -File backup-photos.ps1"], moved: [] };
    profiles.set(copy.id, copy);
    changed();
    return copy;
  },
  plugin_uses: ({ id }) => (id === "com.example.weather" ? [{ profile: "Everyday desk", pages: [], control: "keys.4", label: "Weather" }] : []),
  plugin_uninstall: () => null,
  iconpack_remove: () => null,
  plugin_start: () => null,
  backups_list: () => [
    { id: "b3", when: "2026-10-11 09:12", reason: "daily", profiles: 7 },
    { id: "b2", when: "2026-10-10 22:40", reason: "before import", profiles: 6 },
    { id: "b1", when: "2026-10-10 09:05", reason: "daily", profiles: 6 },
  ],
  calibration_start: () => ({ geometry: { x0: 0, y0: 0, dx: 100, dy: 99, w: 79, h: 75 }, selected: 1 }),
  calibration_set: () => null,
  calibration_stop: () => null,
  // `?twitch=on`: signed in, `built`: a build with an ID of HubDeck's; a sign-in answers by the first letter of the ID
  twitch_status: () => ({ clientId: "", builtIn: demoParam("twitch") === "built", connected: demoParam("twitch") === "on" }),
  twitch_connect: ({ clientId }) => new Promise((done, fail) => window.setTimeout(() => {
    const trouble = ({ t: "type", i: "id", e: "expired", d: "denied", o: "offline" } as Record<string, string>)[String(clientId)[0]];
    if (trouble) fail(trouble);
    else done("Anna");
  }, 700)),
  "plugin:app|version": () => demoParam("version") ?? "0.1.0",
  "plugin:opener|open_url": () => null,
  update_settings_get: () => [true, true, true],
  update_settings_set: () => null,
  // the key look editor's own templates, kept for the page's life
  look_templates_get: () => demoTemplates,
  look_templates_set: (a) => ((demoTemplates = (a.templates as typeof demoTemplates) ?? []), null),
  lights_get: () => ({
    style: "rainbow",
    color: "#8b7cf6",
    brightness: 100,
    react: { mic: { on: true, color: "#ff2020" }, live: { on: true, color: "#ff2020" }, agents: { on: true, color: "#ff8a00" }, timer: { on: true, color: "#ffffff" }, call: { on: true, color: "#ff2020" }, levels: true },
  }),
  lights_set: () => null,
  profile_check: () =>
    demoParam("check")
      ? [
          { control: "keys.0", message: String.raw`Program not found: C:\Tools\scene-helper.exe` },
          { control: "dial:hold", message: "Sound file not found: alert.wav" },
          { control: "knobs.1", message: "Audio device not found: USB Headset" },
        ]
      : [],
  installed_list: () => ({
    apps: ["Blender", "Visual Studio Code", "Google Chrome", "Discord", "Spotify", "Notion", "Figma", "Slack", "VLC media player"].map((name) => ({ name, target: name, exe: `${name.split(" ")[0]}.exe`, source: "startMenu" })),
    games: [],
  }),
  installed_picture: () => "",
  // the lists connected services give (shapes as names_list answers); Twitch and Home Assistant
  // are left "not connected" so both states show in the demo
  names_list: ({ what, arg }) => {
    const same = (xs: string[]) => xs.map((x) => ({ value: x, label: x }));
    const lists: Record<string, { value: string; label: string }[]> = {
      "monitor.physical": [{ value: "1", label: "DELL U2723QE" }, { value: "2", label: "" }],
      "lamp.any": [{ value: "elgato:192.168.1.21", label: "Key Light (Elgato)" }, { value: "hue:192.168.1.5/grouped_light/1", label: "Living room (Hue, room)" }, { value: "hue:192.168.1.5/light/2", label: "Desk (Hue)" }, { value: "govee:192.168.1.23", label: "Govee H618A (192.168.1.23)" }],
      "camera.device": same(["Webcam"]),
      "battery.device": [{ value: "Mouse", label: "Mouse (72 %)" }, { value: "Headset", label: "Headset (18 %)" }],
      "obs.scene": same(["Starting soon", "Live", "Be right back", "Ending"]),
      "obs.input": same(["Mic/Aux", "Desktop Audio", "Camera", "Game capture"]),
      "obs.transition": same(["Cut", "Fade", "Stinger"]),
      "obs.collection": same(["Main", "Podcast"]),
      "obs.profile": same(["Untitled", "1080p60"]),
      "obs.filter": arg === "Camera" ? same(["Color Correction", "Chroma Key"]) : [],
      "streamlabs.scene": same(["Gameplay", "Just chatting"]),
      "streamlabs.source": same(["Webcam", "Alerts", "Mic/Aux"]),
      "streamlabs.audio": same(["Mic/Aux", "Desktop Audio"]),
      "spotify.playlist": [{ value: "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M", label: "Today's Top Hits" }, { value: "spotify:playlist:1", label: "Focus" }],
    };
    return lists[what as string] ?? null;
  },
  profile_pin: () => null,
  update_check: () => UPDATE,
  update_install: () => null,
  update_previous: () => ({ version: "0.1.0", notes: "", date: null }),
  diagnostics_save: () => null,
  engine_redraw: () => null,
  apps_list: () => [
    { exe: "obs64.exe", name: "OBS Studio", path: "", title: "OBS 31.0.2 - Profile: Untitled", lastSeen: Date.now(), running: true, icon: "" },
    { exe: "Discord.exe", path: "", title: "Discord", lastSeen: Date.now() - 60_000, running: true, icon: "" },
    { exe: "Photoshop.exe", path: "", title: "Adobe Photoshop", lastSeen: Date.now() - 3_600_000, running: false, icon: "" },
  ],
  profile_for_app: ({ exe, name }) => {
    const base = profiles.get("demo-everyday")!;
    const p = { ...structuredClone(base), id: `demo-app-${Date.now()}`, name: name as string, apps: [exe as string] } as Profile;
    profiles.set(p.id, p);
    changed();
    return p;
  },
  claude_status: () => false,
  // `&leds=hub`: HubDeck's own rainbow on the knobs and the edge, as on the owner's deck
  leds_get: () =>
    demoParam("leds") === "hub"
      ? {
          "knobs:DEMO-KNOBS": [0, 1, 2].map(() => ({ color: "", effect: "hubRainbow" })),
        }
      : {},
  language_set: () => null,
  languages_list: () => [],
  language_file: () => {
    throw new Error("no language files in the demo");
  },
  language_template: () => "languages/template.json",
  languages_open_folder: () => null,
  dial_gallery: () => (fixture as unknown as { dialGallery?: unknown[] }).dialGallery ?? [],
  auto_seen: () => null,
  auto_set: () => null,
  profile_fill: () => 0,
  suggestions: ({ control }) =>
    String(control).startsWith("keys")
      ? [
          { action: "core.hotkey", params: { keys: "Ctrl+T" }, look: { label: "New tab", icon: "square", bg: "#1f2a33" } },
          { action: "core.hotkey", params: { keys: "Ctrl+Shift+T" }, look: { label: "Reopen tab", icon: "refresh-cw", bg: "#1f2a33" } },
          { action: "core.hotkey", params: { keys: "Ctrl+F" }, look: { label: "Find", icon: "search", bg: "#1f2a33" } },
          { action: "core.media", params: { command: "playPause" }, look: { label: "Play", icon: "play" } },
          { action: "core.mic", params: { mode: "toggle" }, look: { label: "Mic", icon: "mic" } },
          { action: "core.hotkey", params: { keys: "Win+Shift+S" }, look: { label: "Snip", icon: "camera" } },
          { action: "core.clock", params: {}, look: { label: "Clock", icon: "clock" } },
          { action: "core.hotkey", params: { keys: "Win+L" }, look: { label: "Lock", icon: "lock" } },
        ]
      : [
          { action: "core.volume", params: { target: "system" }, look: { label: "System", icon: "volume-2" } },
          { action: "core.volume", params: { target: "app", app: "Discord.exe" }, look: { label: "Discord", icon: "headphones" } },
          { action: "core.volume", params: { target: "mic" }, look: { label: "Mic level", icon: "mic" } },
          { action: "core.brightness", params: { monitor: "all" }, look: { label: "Brightness", icon: "sun" } },
        ],
  mcp_info: () => ({
    exe: "C:\\Program Files\\HubDeck\\hubdeck.exe",
    desktop: false,
    codeCli: true,
    codeCommand: 'claude mcp add --scope user hubdeck -- "C:\\Program Files\\HubDeck\\hubdeck.exe" --mcp',
    snippet: '{ "mcpServers": { "hubdeck": { "command": "C:\\\\Program Files\\\\HubDeck\\\\hubdeck.exe", "args": ["--mcp"] } } }',
  }),
  profile_adapt: () => [{ label: "Volume", from: "dial", to: ["knobs.0"] }],
  // a sample pack only when asked for (`&icons=pack:neon-shapes`), so other screenshots show no fake pack
  live_looks: () => ({ profile: "", looks: {} }),
  builder_options: (args) =>
    args.kind === "dial"
      ? [
          { id: "nowPlayingSeek", group: "Music", name: "What's playing", does: "Turn: move in the song · press: play or pause", source: "Built in, no setup", setup: false, binding: { action: "core.nowPlaying", params: { turn: "seek" }, look: { icon: "music" } }, svg: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 240"><rect width="240" height="240" fill="#2a1a3a"/><text x="120" y="130" fill="#fff" font-size="28" text-anchor="middle" font-family="sans-serif">Song</text></svg>' },
          { id: "volume", group: "One dial, many jobs", name: "Volume, big", does: "Turn: system volume · press: mute", source: "Built in, no setup", setup: false, binding: { action: "core.volume", params: { target: "system" }, look: { icon: "volume-2" } }, svg: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 240"><rect width="240" height="240" fill="#1d1b2b"/><text x="120" y="135" fill="#fff" font-size="44" text-anchor="middle" font-family="sans-serif">45%</text></svg>' },
          { id: "spotifySong", group: "Music", name: "Song with its cover", does: "Turn: move in the song · hold and turn: songs · press: play or pause", source: "Essentials for Spotify", setup: true, binding: { action: "x/y", params: {}, look: {} }, svg: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 240"><rect width="240" height="240" fill="#7a2b8f"/></svg>' },
        ]
      : [
          { id: "volume", group: "One dial, many jobs", name: "System volume", does: "Turn: volume · press: mute", source: "Built in, no setup", setup: false, binding: { action: "core.volume", params: {}, look: { icon: "volume-2" } }, svg: null },
          { id: "tracks", group: "Music", name: "Songs", does: "Turn: next or previous song · press: play or pause", source: "Built in, no setup", setup: false, binding: { action: "core.nowPlaying", params: { turn: "tracks" }, look: { icon: "music" } }, svg: null },
        ],
  // the deck assistant: `&assistant=none` (no Claude Code) or `signin` (not signed in)
  assistant_info: () => {
    const how = demoParam("assistant");
    return {
      cli: how === "none" ? null : "/usr/local/bin/claude",
      version: "2.1.0",
      loggedIn: how !== "signin" && how !== "none",
      authMethod: "claude.ai",
      plan: "max",
      email: "you@example.com",
      model: null,
      session: null,
      contextUsed: 0,
      contextWindow: 0,
      folder: "",
      command: "claude",
      rules: "",
      chosenModel: null,
      chosenEffort: null,
      defaultModel: "claude-opus-5-6",
      defaultEffort: null,
      power: false,
    };
  },
  assistant_scan: () => {
    const deck = "- Deck modules attached now (build for these): keys, dial, knobs, rollers\n- Owned but not attached now: faders\n- Profiles the user has now: Everyday desk, OBS streaming";
    return {
      used: [["Spotify", 6.2, 4], ["Visual Studio Code", 12.5, 5]],
      since: "2026-10-12 16:30",
      known: ["Discord", "Figma", "Spotify", "Visual Studio Code"],
      modules: ["keys", "dial", "knobs", "rollers"],
      detached: ["faders"],
      profiles: ["Everyday desk", "OBS streaming"],
      text: `What HubDeck found on this computer (the user saw this before it was sent):\n- Apps used most (time in front, counted since 2026-10-12 16:30): Visual Studio Code (12.5 h on 5 days), Spotify (6.2 h on 4 days)\n- Installed apps HubDeck has checked shortcuts or a preset for: Discord, Figma, Spotify, Visual Studio Code\n${deck}`,
      deckText: `What HubDeck found on this computer (the user saw this before it was sent):\n- Apps used most: the user chose not to send them\n${deck}`,
    };
  },
  assistant_send: () => {
    setTimeout(() => void emit("assistant://event", { kind: "text", text: "Here are two ideas for the dial (demo answer).", choices: [], ideas: [] }), 300);
    setTimeout(() => void emit("assistant://event", { kind: "done" }), 400);
    return null;
  },
  profile_switch_in: ({ id, on }) => {
    if (ready.has(id as string)) ready.set(id as string, !!on);
    changed();
  },
  draft_settle: (a) => (a.keep ? { id: a.id, replaced: null } : null),
  builder_draft: () => ({ ...fixture.profiles[0], id: "demo-builder-draft", name: "My deck" }),
  onboarding_done: () => {
    onboarded = true;
    changed();
  },
  iconpacks_list: () => (demoParam("icons")?.startsWith("pack:") ? [{ id: "neon-shapes", name: "Neon shapes (sample)", author: "Demo", count: 12 }] : []),
  iconpack_icons: () =>
    ["#7c5cff", "#22d3ee", "#f472b6", "#ff9f43", "#4ade80", "#facc15", "#60a5fa", "#f87171", "#a78bfa", "#34d399", "#fb923c", "#e879f9"].map((c, i) => ({
      file: `icons/${String(i).padStart(4, "0")}.svg`,
      name: `Shape ${i + 1}`,
      tags: [],
      uri: `data:image/svg+xml;utf8,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 72 72"><rect width="72" height="72" fill="#111"/><circle cx="36" cy="36" r="${14 + (i % 4) * 4}" fill="none" stroke="${c}" stroke-width="5"/></svg>`)}`,
    })),
  iconpack_use: () => "demo.png",
  claude_connect: ({ on }) => Boolean(on),
  tour_suggest: () => ({ focus: "games", games: 12, obs: true, call: "discord", music: "Spotify", kit: FADERS_KIT ? "faders" : "dialKnobs", mac: false }),
  // the tour's deck: Everyday desk stands in for it on the drawing; Exit and Throw away go back
  tour_start: () => {
    const made = () => {
      beforeTour ??= active;
      active = "demo-everyday";
      changed();
      return tourView();
    };
    // `&slowtour`: as long as a real first tour takes, to see the making steps
    return demoParam("slowtour") !== undefined && demoParam("slowtour") !== null ? new Promise((done) => setTimeout(() => done(made()), 4000)) : made();
  },
  tour_scene: () => tour,
  tour_set: ({ stop, keep, look }) => {
    const s = tour.stops.find((x) => x.id === stop);
    if (s && keep !== null && keep !== undefined) s.keep = keep as boolean;
    if (s && look !== null && look !== undefined) s.look = look as number;
    return tour;
  },
  tour_sound: () => null,
  tour_stage: () => null,
  tour_highlight: () => null,
  // key pages: made, renamed and shown like the engine does
  page_create: ({ profile, name, from }) => {
    const p = profiles.get(profile as string);
    if (!p) return null;
    const made = { id: `page-${Date.now().toString(36)}`, name: name as string };
    const source = from as { profile: string; page: string | null } | null;
    const prefix = source?.page ? `${source.page}/` : "";
    for (const [id, b] of Object.entries(profiles.get(source?.profile ?? "")?.controls ?? {})) if (id.startsWith(`${prefix}keys.`)) p.controls[`${made.id}/${id.slice(prefix.length)}`] = b;
    p.pages = [...(p.pages ?? []), made];
    // as the engine does: the new page's bottom corners step back and on
    p.controls[`${made.id}/keys.10`] ??= { action: "core.previousPage", params: {}, look: { label: "Previous", icon: "arrow-left" } } as Profile["controls"][string];
    p.controls[`${made.id}/keys.14`] ??= { action: "core.nextPage", params: {}, look: { label: "Next", icon: "skip-forward" } } as Profile["controls"][string];
    changed();
    return made;
  },
  page_rename: ({ profile, page: id, name }) => {
    const p = profiles.get(profile as string);
    const found = p?.pages?.find((x) => x.id === id);
    if (found) found.name = name as string;
    changed();
  },
  page_delete: ({ profile, page: id }) => {
    const p = profiles.get(profile as string);
    if (!p) return null;
    p.pages = (p.pages ?? []).filter((x) => x.id !== id);
    for (const c of Object.keys(p.controls)) if (c.startsWith(`${id as string}/`)) delete p.controls[c];
    if (page === id) page = null;
    changed();
  },
  page_reorder: ({ profile, page: id, to }) => {
    const p = profiles.get(profile as string);
    if (!p) return null;
    const list = [...(p.pages ?? [])];
    const from = list.findIndex((x) => x.id === id);
    if (from < 0 || (to as number) >= list.length) return null;
    const [moved] = list.splice(from, 1);
    list.splice(to as number, 0, moved);
    p.pages = list;
    changed();
  },
  page_set: ({ page: id }) => {
    page = (id as string | null) ?? null;
    changed();
  },
  // `&nudge=unused`: the next-day card about a control of the tour's deck nobody touched
  tour_done: () => demoParam("tourdone") === "1",
  nudge_get: () => (demoParam("nudge") === "unused" ? { subject: "unused:knobs.2", kind: "unused", exe: "knobs.2", name: "Music", hours: 0, deck: "My deck · dial and knobs", since: "2026-10-13" } : null),
  presses_counting: () => false,
  // `&insights=ask`: the question about the weekly report; `on`: switched on; `more`: whether it may say more
  insights_get: () => ({ available: !!demoParam("insights"), on: demoParam("insights") === "on", ask: demoParam("insights") === "ask", wider: demoParam("insights") !== "more", askWider: demoParam("insights") === "more", sent: null }),
  insights_wider: () => null,
  insights_place: () => null,
  insights_step: ({ step }) => void ((window as unknown as { __steps?: unknown[] }).__steps ??= []).push(step),
  insights_first_start: ({ at }) => void ((window as unknown as { __steps?: unknown[] }).__steps ??= []).push(`first.${at}`),
  // `&letter=due`: the author's card comes by itself; `&letter=fail`: a message does not go through
  letter_due: () => demoParam("letter") === "due",
  letter_shown: () => null,
  letter_never: () => null,
  letter_coffee: () => null,
  diagnostics_brief: () => "HubDeck 1.1.0, Windows 11\nbase, keys, dial, knobs, rollers\n11:42 WARN obs: OBS is not running",
  letter_send: () => {
    if (demoParam("letter") === "fail") throw new Error("offline");
    return null;
  },
  insights_report: () => ({ schema: 1, version: "0.2.8", os: "windows", osVersion: "11", arch: "x86_64", language: "en", days: 7, modules: { base: 1, keys: 1, dial: 1, knobs: 1, rollers: 1 }, profiles: 4, presets: ["winter-aurora", "neon-circuit"], layers: ["auroraspruce", "circuit", "snow"], savers: ["aurora"], shown: { "winter-aurora": { minutes: 1840, picked: 1 }, "neon-circuit": { minutes: 95, picked: 1 } }, saverMinutes: { aurora: 210 }, features: ["autoSwitch"], actions: { "core.launch": { set: 9, used: 41, failed: 1, minutes: 1610, dialMinutes: 0 }, "core.volume": { set: 3, used: 66, failed: 0, minutes: 240, dialMinutes: 1935 } }, places: { deck: 22, look: 9, settings: 3 }, errors: { "engine/spotify.rs:412": 3 }, crashes: 0, install: "made when you say yes" }),
  tour_finish: ({ keep }) => {
    if (!keep && beforeTour) active = beforeTour;
    beforeTour = null;
    changed();
    return keep ? tour.draft : null;
  },
  tour_exit: () => {
    if (beforeTour) active = beforeTour;
    beforeTour = null;
    changed();
  },
  // README pictures put the real catalog here (scripts/ui/readme-shots.mjs), else six samples
  sd_catalog: () => (window as unknown as { __DEMO_CATALOG__?: unknown[] }).__DEMO_CATALOG__ ?? [
    { id: "com.fredemmott.audiooutputswitch", name: "Audio Switcher", author: "Fred Emmott", description: "StreamDeck plugin for setting active audio devices", repository: "https://github.com/fredemmott/StreamDeck-AudioSwitcher", icon: "", aiAssisted: false, source: "elgato", popular: 10, stars: 281, updated: "2024-05-13", systems: ["macOS", "Windows"], category: "Audio", dial: false, tried: "Windows" },
    { id: "de.perdoctus.streamdeck.homeassistant", name: "Home Assistant", author: "Christoph Giesche", description: "Control your Home Assistant devices from StreamDeck", repository: "https://github.com/cgiesche/streamdeck-homeassistant", icon: "", aiAssisted: false, source: "elgato", popular: 28, stars: 1059, updated: "2026-10-16", systems: ["macOS", "Windows"], category: "Smart home", dial: true, tried: "Windows" },
    { id: "me.amankhanna.oadiscord", name: "Discord", author: "nekename", description: "An OpenAction plugin for controlling the Discord desktop client", repository: "https://github.com/OpenActionPlugins/discord", icon: "", aiAssisted: false, source: "openaction", popular: null, stars: 40, updated: "2026-09-01", systems: ["Windows", "macOS"], category: "Communication", dial: false, tried: "Windows" },
    { id: "com.moeilijk.hwinfo", name: "HWiNFO", author: "moeilijk", description: "Show HWiNFO sensor readings on your keys", repository: "https://github.com/moeilijk/hwinfo-streamdeck", icon: "", aiAssisted: false, source: "openaction", popular: null, stars: 262, updated: "2026-10-16", systems: ["Windows"], category: "Monitoring", dial: false, tried: "Windows" },
    { id: "com.refractored.mystreamtimer", name: "My Stream Timer", author: "Refractored LLC", description: "Start and control My Stream Timer app timers or independent file timers.", repository: "https://github.com/jamesmontemagno/MyStreamTimer", icon: "", aiAssisted: false, source: "github", popular: null, stars: 104, updated: "2026-10-18", systems: ["macOS", "Windows"], category: "Productivity", dial: false, tried: null },
    { id: "de.shells.osc", name: "Send OSC Command", author: "shells", description: "Send OpenSoundControl messages to any device or application", repository: "https://github.com/shells-dw/streamdeck-osc", icon: "", aiAssisted: false, source: "github", popular: null, stars: 38, updated: "2026-10-16", systems: ["Windows", "macOS"], category: "Developer", dial: true, tried: null },
  ],
  sd_catalog_install: ({ id }) => id,
  sd_stream_deck: () => [
    { id: "com.fredemmott.audiooutputswitch", name: "Audio Switcher", author: "Fred Emmott", version: "3.2.1", icon: null, problem: null },
    { id: "com.example.store-only", name: "com.example.store-only", author: "", version: "", icon: null, problem: "this plugin is encrypted for Elgato's Stream Deck app; other apps cannot read it" },
  ],
  sd_import: ({ id }) => id,
  sd_peek: () => ({ id: "com.fredemmott.audiooutputswitch", name: "Audio Switcher", author: "Fred Emmott", version: "3.2.1", icon: null, problem: null }),
  sd_opened: () => [],
  sd_install: ({ path }) => String(path),
  gallery_list: () => {
    if (demoParam("gallery") === "offline") throw new Error("offline");
    return GALLERY;
  },
  gallery_add: ({ package: url }) => {
    const entry = GALLERY.find((g) => g.package === url);
    const source = entry && profiles.get(entry.id);
    if (!source) throw new Error("not in the gallery");
    const copy = { ...structuredClone(source), id: `gallery-${Date.now()}`, name: `${source.name} (shared)` };
    profiles.set(copy.id, copy);
    changed();
    return copy;
  },
  profiles_dir_get: () => [String.raw`C:\Users\you\AppData\Roaming\HubDeck\profiles`, false],
  spotify_status: () => ["", false],
  midi_ports: () => [],
  audio_devices: () => [[], []],
};

export function installDemo() {
  // `&lang=pl` / `&lang=en`: the window language (remembered like the Settings choice)
  const lang = demoParam("lang");
  if (lang === "pl" || lang === "en") setLanguage(lang);
  mockWindows("main");
  mockIPC(
    (cmd, args) => {
      const handler = handlers[cmd];
      // what the window asked for, for walks: a question answered Cancel must ask for nothing
      // (scripts/ui/questions.mjs)
      ((window as unknown as { __demoCalls?: string[] }).__demoCalls ??= []).push(cmd);
      if (!handler) console.info("demo: no mock for", cmd, args);
      return handler?.((args ?? {}) as Record<string, unknown>) ?? null;
    },
    { shouldMockEvents: true },
  );
  if (banners.includes("update")) setTimeout(() => void emit("update://available", UPDATE), 500);
  // screenshot scripts stand in for the deck: `demoEmit("tour://gesture", "dial:turn")`
  Object.assign(window, { demoEmit: (event: string, payload: unknown) => emit(event, payload) });
  if (banners.includes("error")) {
    const fail = () => void emit("engine://error", { control: "keys.2", message: "OBS is not running (ws://127.0.0.1:4455)" });
    setTimeout(fail, 500);
    setInterval(fail, 4000);
  }
  // a multi-action on key 5's hold and modes on knob 1, to show their editors
  const obs = profiles.get("demo-obs");
  if (obs) {
    obs.controls["keys.4:hold"] = {
      action: "core.multi",
      look: {},
      params: {
        steps: [
          { action: "core.hotkey", params: { keys: "Ctrl+Shift+F13", mode: "normal", hold: 30 }, delay: 0 },
          { action: "core.media", params: { command: "playPause" }, delay: 250, when: "obsRecording" },
        ],
      },
    };
    obs.controls["knobs.1"] = { action: "core.volume", look: { label: "Game", led: "#22d3ee", ledEffect: "breathing", ledSpeed: 40 }, params: { target: "app", app: "game.exe", step: 2, popup: "show" } };
    obs.controls["knobs.0"] = {
      action: "core.modes",
      look: { label: "Mixer" },
      params: {
        modes: [
          { label: "Game", action: "core.volume", params: { target: "app", app: "game.exe", step: 2, popup: "show" } },
          { label: "Discord", action: "core.volume", params: { target: "app", app: "Discord.exe", step: 2, popup: "show" } },
        ],
      },
    };
  }
  const touch = new URLSearchParams(location.search).get("touch");
  if (touch) {
    const [kind, n] = touch.split(".");
    const module = deck.modules.find((m) => m.kind === kind)?.id;
    const index = Number(n ?? 0);
    if (module)
      setTimeout(() => {
        if (kind === "keys") void emit("deck://event", { type: "keyDown", module, index }).then(() => emit("deck://event", { type: "keyUp", module, index }));
        else if (kind === "dial") void emit("deck://event", { type: "dial", module, delta: 1 });
        else if (kind === "knobs" || kind === "rollers") void emit("deck://event", { type: kind === "knobs" ? "knob" : "roller", module, index, delta: 1 });
      }, 600);
  }
}
