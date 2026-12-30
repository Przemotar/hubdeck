// What a report may hold. Everything not named here is dropped, and every name must look like an
// identifier from HubDeck's own code: a text typed by a person cannot pass.

const ID = /^[a-z0-9][a-zA-Z0-9._-]{0,47}$/;
const PLACE = /^[a-z0-9_]+(\/[a-z0-9_]+){0,4}\.rs:\d{1,6}$/;
// what failed and how (since 1.1.0): a module's kind and the system's error number, why a plugin did not start, how HubDeck ended
const FAULT = /^((base|keys|dial|knobs|faders|rollers)\.(picture|leds)\.[a-z0-9]{1,16}|plugin\.[a-z]{2,12}|end\.([0-9a-f]{8}|unknown)(\.start)?)$/;
const VERSION = /^\d{1,3}\.\d{1,3}\.\d{1,3}(-[a-z0-9.]{1,16})?$/;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const OS_VERSION = /^[0-9][0-9.]{0,15}$/;
const SYSTEMS = ["windows", "macos", "linux"];
// a year: a computer offline that long sends one report for it all
const MINUTES = 366 * 24 * 60;
const MODULES = ["base", "keys", "dial", "knobs", "faders", "rollers"];

// the places of the window (since 0.3.0, as the time an action stands on the deck)
/** What comes up by itself: the first word of a step is one of these, the rest small letters of HubDeck's own code. */
const STEP = /^(card|news|update|search|twitch|dial|tip|start|help|hub)(\.[a-z]{2,12}){1,2}$/;
const FIRST_START = /^(desk|making|hello|step[1-5]|end)$/;
const PLACES = ["deck", "look", "games", "assistant", "services", "settings"];

// the programs a report may name (since 0.3.0): the same list as `PROGRAMS` in `insights.rs`, any other counts as "other"
export const PROGRAMS = [
  "1password", "adobeaudition", "afterfx", "battle.net", "bitwarden", "blender", "brave", "calculator", "chrome", "claude", "code", "cs2", "cursor",
  "davinci-resolve", "discord", "ea", "epicgameslauncher", "excel", "explorer", "figma", "firefox", "gimp", "gog-galaxy", "illustrator", "inkscape",
  "keepass", "krita", "lightroom", "msedge", "notepad", "notepad++", "notion", "obs64", "obsidian", "olk", "onenote", "opera", "outlook",
  "photoshop", "powerpnt", "powershell", "premiere-pro", "reaper", "rider", "signal", "slack", "spotify", "starcitizen", "steam", "streamlabs-obs",
  "teams", "telegram", "thunderbird", "tidal", "unity", "unrealeditor", "vivaldi", "vlc", "whatsapp", "windowsterminal", "winword", "zen", "zoom",
];
// how the first deck was made
const STARTS = ["starter", "assistant", "hand"];

const count = (v, max = 1_000_000) => (Number.isInteger(v) && v >= 0 ? Math.min(v, max) : 0);
const ids = (v, max) => (Array.isArray(v) ? [...new Set(v.filter((x) => typeof x === "string" && ID.test(x)))].slice(0, max) : []);
const entries = (v) => (v && typeof v === "object" && !Array.isArray(v) ? Object.entries(v) : []);

export const isInstall = (v) => typeof v === "string" && UUID.test(v);

function head(v) {
  if (!v || typeof v !== "object" || v.schema !== 1) return null;
  if (typeof v.version !== "string" || !VERSION.test(v.version) || !SYSTEMS.includes(v.os)) return null;
  return { version: v.version, os: v.os, osVersion: typeof v.osVersion === "string" && OS_VERSION.test(v.osVersion) ? v.osVersion : "", arch: ids([v.arch], 1)[0] ?? "" };
}

/** A report cleaned to what is allowed, or null when it is not one. */
export function cleanReport(v) {
  const h = head(v);
  if (!h || !isInstall(v.install)) return null;
  const body = {
    ...h,
    test: v.test === true,
    language: ids([v.language], 1)[0] ?? "",
    days: count(v.days, 366),
    modules: Object.fromEntries(entries(v.modules).filter(([k]) => MODULES.includes(k)).map(([k, n]) => [k, count(n, 20)])),
    profiles: count(v.profiles, 1000),
    presets: ids(v.presets, 40),
    layers: ids(v.layers, 60),
    savers: ids(v.savers, 20),
    shown: Object.fromEntries(
      entries(v.shown)
        .filter(([k]) => ID.test(k))
        .slice(0, 60)
        .map(([k, p]) => [k, { minutes: count(p?.minutes, MINUTES), picked: count(p?.picked, 10_000) }]),
    ),
    saverMinutes: Object.fromEntries(entries(v.saverMinutes).filter(([k]) => ID.test(k)).slice(0, 60).map(([k, n]) => [k, count(n, MINUTES)])),
    features: ids(v.features, 40),
    actions: Object.fromEntries(
      entries(v.actions)
        .filter(([k]) => ID.test(k))
        .slice(0, 200)
        .map(([k, a]) => [k, { set: count(a?.set, 10_000), used: count(a?.used), failed: count(a?.failed), ...(a && "minutes" in Object(a) ? { minutes: count(a.minutes, MINUTES), dialMinutes: count(a.dialMinutes, MINUTES) } : {}) }]),
    ),
    ...(v.places ? { places: Object.fromEntries(entries(v.places).filter(([k]) => PLACES.includes(k)).map(([k, n]) => [k, count(n, 100_000)])) } : {}),
    ...(v.steps ? { steps: Object.fromEntries(entries(v.steps).filter(([k]) => STEP.test(k)).slice(0, 80).map(([k, n]) => [k, count(n, 100_000)])) } : {}),
    ...(FIRST_START.test(v.firstStart) ? { firstStart: v.firstStart } : {}),
    ...(v.programs ? { programs: Object.fromEntries(entries(v.programs).filter(([k]) => k === "other" || PROGRAMS.includes(k)).map(([k, n]) => [k, count(n, 1000)])) } : {}),
    ...(STARTS.includes(v.start) ? { start: v.start } : {}),
    ...(v.daily === true ? { daily: true, reports: 1 } : {}),
    errors: Object.fromEntries(entries(v.errors).filter(([k]) => PLACE.test(k)).slice(0, 60).map(([k, n]) => [k, count(n)])),
    ...(v.faults ? { faults: Object.fromEntries(entries(v.faults).filter(([k]) => FAULT.test(k)).slice(0, 60).map(([k, n]) => [k, count(n)])) } : {}),
    crashes: count(v.crashes, 1000),
  };
  return { install: v.install, body };
}

/** A day's report on top of the week's so far: what is counted adds up, what is set up is as the newest one says. */
export function addDay(week, body) {
  if (!week?.daily || !body.daily) return body;
  const add = (a, b, max) => Math.min((a ?? 0) + (b ?? 0), max);
  /** Both maps' names; `fields`: the counted ones of each, the others the newest's. A name only the week has keeps its counts. */
  const maps = (a = {}, b = {}, fields, max, rest = {}) =>
    Object.fromEntries([...new Set([...Object.keys(a), ...Object.keys(b)])].slice(0, max).map((k) => [k, fields ? { ...(a[k] ?? {}), ...rest, ...(b[k] ?? {}), ...Object.fromEntries(fields.filter((f) => f in (a[k] ?? {}) || f in (b[k] ?? {})).map((f) => [f, add(a[k]?.[f], b[k]?.[f], 1_000_000)])) } : add(a[k], b[k], 1_000_000)]));
  return {
    ...body,
    days: add(week.days, body.days, 366),
    reports: add(week.reports, 1, 7),
    shown: maps(week.shown, body.shown, ["minutes", "picked"], 60),
    saverMinutes: maps(week.saverMinutes, body.saverMinutes, null, 60),
    actions: maps(week.actions, body.actions, ["used", "failed", "minutes", "dialMinutes"], 200, { set: 0 }),
    ...(week.places || body.places ? { places: maps(week.places, body.places, null, 20) } : {}),
    ...(week.steps || body.steps ? { steps: maps(week.steps, body.steps, null, 80) } : {}),
    errors: maps(week.errors, body.errors, null, 60),
    ...(week.faults || body.faults ? { faults: maps(week.faults, body.faults, null, 60) } : {}),
    crashes: add(week.crashes, body.crashes, 1000),
  };
}

/** What HubDeck leaves out itself since 0.2.9, for the reports of older ones: the account's name in a path and serial numbers. */
export const withoutPrivate = (text) =>
  text.replace(/([\\/](?:users|home)[\\/]+)[^\\/\r\n]+(?=[\\/])/gi, "$1(name)").replace(/\bMH[A-Z0-9]{10,}([A-Z0-9]{4})\b/g, "...$1");

const KINDS = ["missing", "trouble", "like"];
// eslint-disable-next-line no-control-regex
const plain = (v, max) => (typeof v === "string" ? v.replace(/[\u0000-\u0008\u000b-\u001f\u007f\u202a-\u202e\u2066-\u2069]/g, "").trim().slice(0, max) : "");

/** A message from the author's card: the person's own words, and a way to answer only when they gave one. */
export function cleanFeedback(v) {
  const h = head(v);
  const text = plain(v?.text, 4000);
  if (!h || !text) return null;
  return { version: h.version, os: `${h.os} ${h.osVersion}`.trim(), kind: KINDS.includes(v.kind) ? v.kind : "", text, contact: plain(v.contact, 200) };
}

/** A crash report: the person saw its text before sending it. */
export function cleanCrash(v) {
  const h = head(v);
  if (!h || typeof v.text !== "string" || !v.text.trim()) return null;
  const place = typeof v.place === "string" && PLACE.test(v.place) ? v.place : "unknown";
  return { ...h, place, text: withoutPrivate(v.text.slice(0, 20_000)) };
}
