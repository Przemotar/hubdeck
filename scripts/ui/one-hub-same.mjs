// One hub, nothing changed: an old and a new build of the program start one after the other on the same copied data (the owner's
// settings and profiles, a still profile of this script on the deck: no clock, no GIF, no scene) and everything a person with one hub can
// get is compared, by checksum: the keys' and the dials' pictures, the lights, the answers of the API, the window's drawing and its box,
// the settings, the modules' numbers and every profile file; at four turns of the hub, with one module of a kind and with two.
//   node scripts/ui/one-hub-same.mjs <old hubdeck.exe> <new hubdeck.exe>      (the pictures of a difference stay in logs/one-hub-same/)
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const [before, after] = process.argv.slice(2).filter((a) => !a.startsWith("--"));
if (!after) (console.log("two programs: <old hubdeck.exe> <new hubdeck.exe>"), process.exit(2));
const real = path.join(process.env.APPDATA, "dev.hubdeck.app");
// the same folder for both: a path in an answer is no difference
const dir = path.join(os.tmpdir(), "hubdeck-one-hub");
const out = path.join(root, "logs", "one-hub-same");
const PORT = 9497;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const sha = (x) => createHash("sha256").update(x).digest("hex").slice(0, 16);
// what is in the folder, not the folder: Windows holds it for a moment after the program that had it open is gone
// (on a full PC for over the 8 s that were enough on a quiet one: a run whose comparison was still to come ended there)
async function clear(d) {
  for (const end = Date.now() + 90000; fs.existsSync(d); await sleep(500)) {
    try {
      return fs.readdirSync(d).forEach((e) => fs.rmSync(path.join(d, e), { recursive: true, force: true }));
    } catch (e) {
      if (Date.now() > end) throw e;
    }
  }
}

// his set; the same with a second keys module, a second dial and faders; and only the second keys module of the two, so its picture is the
// one the program shows (rollers hold keys 1's place in the list: the serial is the place)
const SETS = {
  one: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3,rollers@6.3.3",
  two: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,keys@6.3.3,dial@6.1.1.3,faders@6.4.2",
  second: "base@6.1.4.4,rollers@6.2.3,dial@6.1.3.4,keys@6.3.3,dial@6.1.1.3,faders@6.4.2",
};
// nobody's numbers remembered yet: the order of the places gives them, not the order in the list (the first draft of the numbers for
// several hubs changed it, and every set above had them remembered from the one before)
SETS.fresh = SETS.two;
const TURNS = [0, 90, 180, 270, null];
const ANSWERS = ["modules", "hubdeck", "profiles", "profiles/one-hub-still", "controls", "lights", "leds", "catalog", "drafts"];

/** Every control with a look that stands still. */
function still() {
  const icons = ["play", "mic", "folder", "volume-2", "camera", "star", "bell", "sun", "moon", "home"];
  const b = (i, label, extra = {}) => ({ action: "core.deckBrightness", params: { step: 10 }, look: { label, icon: icons[i % icons.length], bg: `#${(0x203040 + i * 0x070b05).toString(16)}`, ...extra } });
  const controls = { dial: b(0, "Dial"), "dial.1": b(1, "Dial 2") };
  for (let i = 0; i < 30; i++) controls[`keys.${i}`] = b(i, `K${i + 1}`, i % 4 === 1 ? { style: "gradient" } : i % 4 === 2 ? { style: "glass" } : i % 4 === 3 ? { icon: undefined } : {});
  for (let i = 0; i < 6; i++) controls[`knobs.${i}`] = b(i, `Knob ${i + 1}`, { led: ["#ff2200", "#00ff66", "#2266ff"][i % 3] });
  for (let i = 0; i < 10; i++) controls[`faders.${i}`] = b(i, `Fader ${i + 1}`, { led: ["#ffcc00", "#00ccff"][i % 2] });
  return { id: "one-hub-still", name: "Still", apps: [], controls };
}

async function data() {
  await clear(dir);
  fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
  for (const f of ["profiles", "images", "placements.json"]) if (fs.existsSync(path.join(real, f))) fs.cpSync(path.join(real, f), path.join(dir, f), { recursive: true });
  fs.writeFileSync(path.join(dir, "profiles", "one-hub-still.json"), JSON.stringify(still(), null, 2));
  const his = JSON.parse(fs.readFileSync(path.join(real, "settings.json"), "utf8"));
  // nothing that moves, nothing that comes by itself, and never his shared folder of profiles
  const quiet = { active: "one-hub-still", fallback: "one-hub-still", pinned: true, autoSwitch: false, autoProfiles: false, onboarded: true, autostartOffered: true, checkUpdates: false, saver: "", blankAfterMinutes: 0, blankWhenLocked: false, callSwitch: false, countPresses: false, apps: [], baseTurn: 0 };
  const settings = { ...his, ...quiet, lights: { ...his.lights, style: "color", color: "#8b7cf6", react: undefined } };
  for (const k of ["profilesDir", "trying", "obsUrl", "haUrl", "streamlabsUrl"]) delete settings[k];
  fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify(settings, null, 2));
}

/** The files a person has, by name: what the program keeps for itself (its port, its logs, the web view) is no part of it. */
function files() {
  const found = {};
  const walk = (d, rel) => {
    for (const e of fs.readdirSync(d, { withFileTypes: true })) {
      const name = rel ? `${rel}/${e.name}` : e.name;
      if (e.isDirectory()) {
        if (!["webview", "logs", "images", "backups", "cache"].includes(name)) walk(path.join(d, e.name), name);
      } else if (/^(settings|module-numbers|placements)\.json$|^profiles\//.test(name)) found[`file ${name}`] = fs.readFileSync(path.join(d, e.name));
      else if (!/^api-|\.lock$|\.log$/.test(name)) found[`there is ${name}`] = "";
    }
  };
  walk(dir, "");
  return found;
}

/** Waits until `read` gives the same answer for a second, one that `fresh` lets through; its last answer. */
async function settled(what, read, fresh = () => true) {
  let last, since = Date.now();
  for (const end = Date.now() + 40000; Date.now() < end; await sleep(150)) {
    const now = await read().catch(() => undefined);
    if (now === undefined || now !== last) ((last = now), (since = Date.now()));
    else if (Date.now() - since > 1000 && fresh(now)) return now;
  }
  throw new Error(`${what} did not come to rest`);
}

/** Ends the copy, and waits until its web view let the port and the folder go: the next copy's page would come up in the old one's. */
async function stop(app) {
  const port = fs.readFileSync(path.join(dir, "api-http-port"), "utf8").trim(), token = fs.readFileSync(path.join(dir, "api-token"), "utf8").trim();
  await fetch(`http://127.0.0.1:${port}/api/quit`, { method: "POST", headers: { Authorization: `Bearer ${token}` } }).catch(() => {});
  const gone = async (test, ms) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(200)) if (await test()) return true; };
  if (!(await gone(() => app.exitCode !== null || app.signalCode, 15000))) spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  if (!(await gone(() => fetch(`http://127.0.0.1:${PORT}/json/version`).then(() => false, () => true), 30000))) throw new Error("the web view of the copy before did not end");
}

async function run(exe, name, spec) {
  const seen = {};
  for (const f of ["api-http-port", "api-port", ...(name === "fresh" ? ["module-numbers.json"] : [])]) fs.rmSync(path.join(dir, f), { force: true });
  const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT), HUBDECK_VIRTUAL_MODULES: spec }, stdio: "ignore" });
  let browser;
  try {
    for (let i = 0; i < 120 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
    const port = fs.readFileSync(path.join(dir, "api-http-port"), "utf8").trim(), token = fs.readFileSync(path.join(dir, "api-token"), "utf8").trim();
    const get = async (p) => (await fetch(`http://127.0.0.1:${port}/api/${p}`, { headers: { Authorization: `Bearer ${token}` } })).text();
    let win;
    for (let i = 0; i < 80 && !win; i++) {
      browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => undefined);
      win = browser?.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
      if (!win) (await browser?.close().catch(() => {}), await sleep(500));
    }
    await win.setViewportSize({ width: 1280, height: 820 });
    await win.locator(".dk-stage").waitFor({ timeout: 60000 });
    await win.locator(".wn-x").click({ timeout: 3000 }).catch(() => {});
    for (const label of [/^Not now$/, /^Got it$/, /^Skip/, /^Close$/]) await win.getByRole("button", { name: label }).first().click({ timeout: 400 }).catch(() => {});
    const dials = spec.split("dial@").length - 1;
    const pictures = async () => {
      const [k, d] = [JSON.parse(await get("deck/keys")), JSON.parse(await get("test/dials"))];
      if (!k.jpeg || d.dials?.length !== dials || k.profile !== "one-hub-still") return undefined;
      return JSON.stringify({ keys: k, dials: d.dials.sort((a, b) => a.module.localeCompare(b.module)) });
    };
    let was = "";
    for (const turn of name === "fresh" ? [null] : TURNS) {
      await win.evaluate((t) => window.__TAURI_INTERNALS__.invoke("base_turn_set", { turn: t }), turn);
      const at = `${name}, turn ${turn ?? "by the sensor"}: `;
      // the sensor of a test copy says lying, which is 270: the same pictures as the turn before
      const now = await settled(`${at}pictures`, pictures, (n) => turn === null || n !== was);
      was = now;
      const { keys, dials: ds } = JSON.parse(now);
      seen[`${at}keys picture`] = Buffer.from(keys.jpeg, "base64");
      seen[`${at}keys frame`] = JSON.stringify({ ...keys, jpeg: undefined });
      for (const d of ds) seen[`${at}${d.module} picture`] = Buffer.from(d.jpeg, "base64");
      seen[`${at}snapshot`] = await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("deck_snapshot").then(JSON.stringify));
      seen[`${at}leds`] = await settled(`${at}lights`, async () => JSON.stringify(JSON.parse(await get("leds")).shown));
      seen[`${at}drawing`] = await settled(`${at}drawing`, () => win.locator(".dk-stage").evaluate((e) => e.outerHTML.replace(/\bdk[a-zA-Z0-9]*-(b-)?/g, "dk-").replace(/blob:[^"]*/g, "blob:")));
      seen[`${at}drawing's box`] = await win.locator(".dk-stage").evaluate((e) => [e, ...e.querySelectorAll("svg")].map((x) => x.getAttribute("viewBox")).filter(Boolean).slice(0, 1).join() + " " + JSON.stringify(e.getBoundingClientRect()));
      // the file is written at the turn
      seen[`${at}settings.json`] = fs.readFileSync(path.join(dir, "settings.json"));
    }
    for (const a of ANSWERS) seen[`${name}: GET ${a}`] = (await get(a)).replace(/"sends":\d+/g, '"sends":0');
    seen[`${name}: the window`] = await win.evaluate(() => document.body.innerText);
    seen[`${name}: the window's page`] = await win.evaluate(() => [...document.querySelectorAll("#root *")].map((e) => `${e.tagName} ${e.getAttribute("class") ?? ""}`).join("\n"));
    await win.mouse.move(2, 2);
    await sleep(1000);
    seen[`${name}: the window's picture`] = await win.screenshot({ animations: "disabled", caret: "hide" });
  } finally {
    await browser?.close().catch(() => {});
    await stop(app);
  }
  for (const [f, bytes] of Object.entries(files())) seen[`${name}: ${f}`] = bytes;
  return seen;
}

const clean = [];
async function build(exe) {
  await data();
  let all = {};
  for (const [name, spec] of Object.entries(SETS)) all = { ...all, ...(await run(exe, name, spec)) };
  clean.push(screenClean(dir));
  return all;
}

const started = Date.now();
await clear(out);
const [a, b] = [await build(path.resolve(before)), await build(path.resolve(after))];
await clear(dir);
/** Two shots of the window: the web view draws the same text a shade off from one second to the next (13 of 255 measured), so a pixel
 * counts from 40 on. */
function sameShot(x, y) {
  fs.mkdirSync(out, { recursive: true });
  const [p, q] = ["a", "b"].map((n) => path.join(out, `shot-${n}.png`));
  (fs.writeFileSync(p, x), fs.writeFileSync(q, y));
  const py = "import sys; from PIL import Image, ImageChops; a, b = (Image.open(f).convert('RGB') for f in sys.argv[1:]); print(max(v[1] for v in ImageChops.difference(a, b).getextrema()) if a.size == b.size else 999)";
  const most = Number(spawnSync(path.join(root, ".venv", "Scripts", "python.exe"), ["-I", "-c", py, p, q], { encoding: "utf8" }).stdout || 999);
  (fs.rmSync(p), fs.rmSync(q));
  return most < 40;
}
let differ = 0;
for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
  if (a[k] !== undefined && b[k] !== undefined && (sha(a[k]) === sha(b[k]) || (/window's picture$/.test(k) && sameShot(a[k], b[k])))) continue;
  differ++;
  console.log(`DIFFERS  ${k}${a[k] === undefined ? " (only in the new one)" : b[k] === undefined ? " (only in the old one)" : ""}`);
  fs.mkdirSync(out, { recursive: true });
  const file = k.replace(/[^\w.-]+/g, "-"), ext = Buffer.isBuffer(a[k] ?? b[k]) && !/json/.test(k) ? (/window/.test(k) ? ".png" : ".jpg") : ".txt";
  for (const [which, v] of [["old", a[k]], ["new", b[k]]]) if (v !== undefined) fs.writeFileSync(path.join(out, `${file}-${which}${ext}`), v);
}
const kinds = Object.keys(a).reduce((n, k) => ((n[/picture$/.test(k) ? "pictures" : /file |there is/.test(k) ? "files" : /GET/.test(k) ? "answers" : "the rest"] ??= 0), n[/picture$/.test(k) ? "pictures" : /file |there is/.test(k) ? "files" : /GET/.test(k) ? "answers" : "the rest"]++, n), {});
for (const [ok, detail] of clean) if (!ok) (differ++, console.log(`ON THE SCREEN  ${detail}`));
console.log(`${Object.keys(a).length - Math.min(differ, Object.keys(a).length)}/${Object.keys(a).length} equal (${Object.entries(kinds).map(([k, n]) => `${n} ${k}`).join(", ")})${differ ? `, ${differ} DIFFER: ${out}` : ""}; ${Math.round((Date.now() - started) / 1000)} s`);
process.exit(differ ? 1 : 0);
