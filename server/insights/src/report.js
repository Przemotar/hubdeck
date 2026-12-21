// What a report may hold. Everything not named here is dropped, and every name must look like an
// identifier from HubDeck's own code: a text typed by a person cannot pass.

const ID = /^[a-z0-9][a-zA-Z0-9._-]{0,47}$/;
const PLACE = /^[a-z0-9_]+(\/[a-z0-9_]+){0,4}\.rs:\d{1,6}$/;
const VERSION = /^\d{1,3}\.\d{1,3}\.\d{1,3}(-[a-z0-9.]{1,16})?$/;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const OS_VERSION = /^[0-9][0-9.]{0,15}$/;
const SYSTEMS = ["windows", "macos", "linux"];
// a year: a computer offline that long sends one report for it all
const MINUTES = 366 * 24 * 60;
const MODULES = ["base", "keys", "dial", "knobs", "faders", "rollers"];

const count = (v, max = 1_000_000) => (Number.isInteger(v) && v >= 0 ? Math.min(v, max) : 0);
const ids = (v, max) => (Array.isArray(v) ? [...new Set(v.filter((x) => typeof x === "string" && ID.test(x)))].slice(0, max) : []);
const entries = (v) => (v && typeof v === "object" && !Array.isArray(v) ? Object.entries(v) : []);

export const isInstall = (v) => typeof v === "string" && UUID.test(v);

function head(v) {
  if (!v || typeof v !== "object" || v.schema !== 1) return null;
  if (typeof v.version !== "string" || !VERSION.test(v.version) || !SYSTEMS.includes(v.os)) return null;
  return { version: v.version, os: v.os, osVersion: typeof v.osVersion === "string" && OS_VERSION.test(v.osVersion) ? v.osVersion : "", arch: ids([v.arch], 1)[0] ?? "" };
}

/** A weekly report cleaned to what is allowed, or null when it is not one. */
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
        .map(([k, a]) => [k, { set: count(a?.set, 10_000), used: count(a?.used), failed: count(a?.failed) }]),
    ),
    errors: Object.fromEntries(entries(v.errors).filter(([k]) => PLACE.test(k)).slice(0, 60).map(([k, n]) => [k, count(n)])),
    crashes: count(v.crashes, 1000),
  };
  return { install: v.install, body };
}

/** What HubDeck leaves out itself since 0.2.9, for the reports of older ones: the account's name in a path and serial numbers. */
export const withoutPrivate = (text) =>
  text.replace(/([\\/](?:users|home)[\\/]+)[^\\/\r\n]+(?=[\\/])/gi, "$1(name)").replace(/\bMH[A-Z0-9]{10,}([A-Z0-9]{4})\b/g, "...$1");

/** A crash report: the person saw its text before sending it. */
export function cleanCrash(v) {
  const h = head(v);
  if (!h || typeof v.text !== "string" || !v.text.trim()) return null;
  const place = typeof v.place === "string" && PLACE.test(v.place) ? v.place : "unknown";
  return { ...h, place, text: withoutPrivate(v.text.slice(0, 20_000)) };
}
