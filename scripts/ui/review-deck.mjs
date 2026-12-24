// Everything the deck can show, in pictures, for a review of its quality (2026-12-22): every action as a key and on the dial, every
// key style, every preset on keys and dial. On a test copy (virtual modules, off screen) with a profile of its own.
//   node scripts/ui/review-deck.mjs [hubdeck.exe] <out-dir> [keys,dial,styles,presets,savers]      then scripts/review-sheets.py
import { spawn, spawnSync, execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3]), parts = (process.argv[4] ?? "keys,dial,styles,presets").split(",");
const port = 9511 + ["keys", "dial", "styles", "presets", "savers"].indexOf(parts[0]), dir = path.join(os.tmpdir(), `hubdeck-review-${parts.join("-")}`), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(path.join(d, "profiles"), { recursive: true }));
fs.mkdirSync(out, { recursive: true });
// the window's own lists of presets
const js = path.join(dir, "lists.mjs");
fs.writeFileSync(path.join(dir, "lists.ts"), `export { THEMES, PRESETS_HIDDEN, SKINS, SKIN_MOTION, startLabel } from ${JSON.stringify(path.join(root, "app/src/engine.ts").replaceAll("\\", "/"))};`);
const pnpm = path.join(root, "app/node_modules/.pnpm"), esbuild = path.join(pnpm, fs.readdirSync(pnpm).filter((d) => d.startsWith("esbuild@")).at(-1), "node_modules/esbuild/bin/esbuild");
execFileSync(process.execPath, [esbuild, path.join(dir, "lists.ts"), "--bundle", "--format=esm", "--platform=node", `--outfile=${js}`, "--log-level=error"], { cwd: path.join(root, "app") });
// it is written for a browser: what it touches at its start answers nothing here
const none = new Proxy(function () {}, { get: (_, k) => (k === Symbol.toPrimitive ? () => "" : k === "matches" ? false : none), apply: () => none });
for (const k of ["window", "document", "matchMedia", "addEventListener", "requestAnimationFrame"]) globalThis[k] ??= none;
Object.defineProperty(globalThis, "localStorage", { value: { getItem: () => null, setItem() {} }, configurable: true });
const { THEMES, PRESETS_HIDDEN, SKINS, SKIN_MOTION, startLabel } = await import(pathToFileURL(js).href);
const DEMO = [["folder", "Files"], ["globe", "Web"], ["message-square", "Chat"], ["mic", "Mic"], ["play", "Play"], ["heart", "Like"], ["volume-2", ""], ["camera", ""], ["lightbulb", ""], ["skip-forward", "Next"], ["monitor", "Screen"], ["cpu", "CPU"], ["headphones", ""], ["music", "Music"], ["sparkles", "Fun"]];
const demo = Object.fromEntries(DEMO.map(([icon, label], i) => [`keys.${i}`, { action: "core.page", params: { page: "" }, look: { icon, label, bg: "#1b1a20", fg: "#ffffff" } }]));
const base = { id: "r", name: "Review", apps: [], pages: [], controls: { ...demo, dial: { action: "core.clock", params: {}, look: {} } } };
fs.writeFileSync(path.join(dir, "profiles", "r.json"), JSON.stringify(base));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "r", fallback: "r", motion: { page: false, next: false } }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port), HUBDECK_SAMPLE_LEVEL: "0.62" }, stdio: "ignore" });
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method: body ? "POST" : "GET", headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const list = [];
try {
  for (let i = 0; i < 200 && !(fs.existsSync(path.join(dir, "api-http-port")) && (await api("state").catch(() => null))?.active === "r"); i++) await sleep(250);
  let win, browser;
  for (let i = 0; i < 80 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(300).then(() => null));
  for (let i = 0; i < 60 && !win; i++) (win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))) || (await sleep(250));
  await sleep(2000);
  const put = (over) => win.evaluate((profile) => window.__TAURI_INTERNALS__.invoke("profile_save", { profile }), { ...base, ...over });
  const shot = async (name, of, text) => { const p = await api(`deck/${of}`); if (p?.jpeg) fs.writeFileSync(path.join(out, `${name}.jpg`), Buffer.from(p.jpeg, "base64")), list.push({ file: `${name}.jpg`, of, text }); else console.log("no picture", name); };
  const catalog = await api("catalog"), params = (a) => Object.fromEntries((a.params ?? []).map((p) => [p.key, p.default]));
  // a new key as the window puts it down (`newBinding`): its group's colour, its first label
  const { colors = {} } = await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("actions_list"));
  const bind = (a) => ({ action: a.id, params: params(a), look: { icon: a.icon, label: startLabel(a.name), bg: "#1b1a20", ...(colors[a.id] ? { fg: "#e6e4ee", iconColor: colors[a.id] } : { fg: "#ffffff" }) } });
  if (parts.includes("keys")) {
    const all = catalog.actions.filter((a) => a.inputs.includes("press"));
    for (let n = 0; n * 15 < all.length; n++) {
      const some = all.slice(n * 15, n * 15 + 15);
      await put({ controls: { ...Object.fromEntries(some.map((a, i) => [`keys.${i}`, bind(a)])), dial: base.controls.dial } });
      await sleep(1500);
      await shot(`keys-${n}`, "keys", some.map((a) => a.id));
    }
  }
  if (parts.includes("dial"))
    for (const a of catalog.actions.filter((q) => q.inputs.includes("turn") || /clock|timer|pet|live|states|monitor|nowPlaying/i.test(q.id))) {
      await put({ controls: { ...demo, dial: bind(a) } });
      await sleep(900);
      await shot(`dial-${a.id}`, "dial", a.id);
    }
  if (parts.includes("styles")) {
    // four grounds and five skins; colours as one gives his keys
    const tone = ["#5b8cff", "#ff8a4c", "#37d67a", "#ff5d73", "#b06bff"];
    const looks = [...catalog.keyStyles.map((style) => [style, { style }]), ...SKINS.map((skin) => [`skin ${skin}`, { skin, motion: SKIN_MOTION[skin] }]), ...["slide", "pulse", "shine", "glow", "sweep", "sparkle", "flow", "sparks"].map((motion) => [`motion ${motion}`, { motion }]), ...["stripes", "dots", "grid", "noise", "waves", "hex"].map((pattern) => [`pattern ${pattern}`, { pattern }])];
    for (const [name, over] of looks) {
      await put({ controls: { ...Object.fromEntries(Object.entries(demo).map(([k, b], i) => [k, { ...b, look: { ...b.look, bg: tone[i % 5], ...over } }])), dial: base.controls.dial } });
      await sleep(1300);
      await shot(`style-${name.replace(" ", "-")}`, "keys", name);
    }
  }
  if (parts.includes("savers")) {
    await put({});
    const invoke = (cmd, args) => win.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
    for (const effect of ["aurora", "aquarium", "lava", "fire", "snowfall", "fireflies", "neon", "haunted"]) {
      const ok = await invoke("saver_try", { effect, layers: null }).then(() => true, (e) => (console.log(effect, String(e).slice(0, 90)), false));
      if (!ok) continue;
      await sleep(3500);
      await shot(`saver-${effect}`, "keys", effect);
      await shot(`saver-${effect}-dial`, "dial", effect);
      await invoke("saver_end").catch(() => {});
      await sleep(400);
    }
  }
  if (parts.includes("presets"))
    for (const t of THEMES.filter((q) => !PRESETS_HIDDEN.has(q.id) && !/-up$/.test(q.id))) {
      await put({ effects: { layers: t.layers, theme: t.id } });
      await sleep(6000);
      await shot(`preset-${t.id}`, "keys", t.id);
      await shot(`preset-${t.id}-dial`, "dial", t.id);
      const rate = await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("deck_rate")).catch(() => null);
      list.at(-2).rate = rate;
    }
} catch (e) {
  console.log("FAIL", e.message.split("\n")[0]);
} finally {
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  fs.writeFileSync(path.join(out, `list-${parts.join("-")}.json`), JSON.stringify(list, null, 1));
  console.log(parts.join(","), list.length, "pictures;", ...screenClean(dir));
  process.exit(0);
}
