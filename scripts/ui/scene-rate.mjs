// How fast every scene really goes to the deck, at work (his page of keys over it) and as the screensaver (nothing over it).
// On a test copy with his profiles (virtual modules, off screen): the weight of the pictures the keys module is sent and what
// each costs to draw. The wire decides the pace: his real module takes 0.47 ms a KB (his deck's log, 2026-12-23, 34,000 lines of
// ten seconds, 50 to 140 KB), so the rate on the deck is min(24, 1000 / (0.47 * KB)); the log's `deck:` line has the real one.
//   node scripts/ui/scene-rate.mjs <hubdeck.exe> <out.json> [id,id...]      about 12 s a scene
//   FILM=5 ...: five seconds of the pictures at work besides, each with its time (`frames/<id>/`); PART=1/2: every second scene, for two copies at once
import { spawn, spawnSync, execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3]), only = process.argv[4]?.split(",");
const [part, of] = (process.env.PART ?? "1/1").split("/").map(Number), film = Number(process.env.FILM ?? 0) * 1000;
const PORT = 9570 + part, WIRE = 0.47, sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const dir = path.join(os.tmpdir(), `hubdeck-scene-rate-${part}`), real = path.join(process.env.APPDATA, "dev.hubdeck.app");
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
for (const item of ["profiles", "images", "settings.json", "placements.json", "pet.json", "taste.json"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const settings = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8")), id = settings.active;
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ ...settings, onboarded: true, autoSwitch: false, fallback: id, motion: { page: false, next: false } }));
// the window's own list of presets, bundled as scene-films.mjs does
const js = path.join(dir, "lists.mjs");
fs.writeFileSync(path.join(dir, "lists.ts"), `export { THEMES, PRESETS_HIDDEN } from ${JSON.stringify(path.join(root, "app/src/engine.ts").replaceAll("\\", "/"))};`);
const pnpm = path.join(root, "app/node_modules/.pnpm"), esbuild = path.join(pnpm, fs.readdirSync(pnpm).filter((d) => d.startsWith("esbuild@")).at(-1), "node_modules/esbuild/bin/esbuild");
execFileSync(process.execPath, [esbuild, path.join(dir, "lists.ts"), "--bundle", "--format=esm", "--platform=node", `--outfile=${js}`, "--log-level=error"], { cwd: path.join(root, "app") });
const none = new Proxy(function () {}, { get: (_, k) => (k === Symbol.toPrimitive ? () => "" : k === "matches" ? false : none), apply: () => none });
for (const k of ["window", "document", "matchMedia", "addEventListener", "requestAnimationFrame"]) globalThis[k] ??= none;
Object.defineProperty(globalThis, "localStorage", { value: { getItem: () => null, setItem() {} }, configurable: true });
const { THEMES, PRESETS_HIDDEN } = await import(pathToFileURL(js).href);
const ids = new Set(THEMES.filter((t) => !PRESETS_HIDDEN.has(t.id)).map((t) => t.id));
// an upright copy only where the scene has no lying one
const scenes = THEMES.filter((t) => !PRESETS_HIDDEN.has(t.id) && (!/-up$/.test(t.id) || !ids.has(t.id.slice(0, -3))) && (!only || only.includes(t.id))).filter((_, i) => i % of === part - 1);

const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT), HUBDECK_SAMPLE_LEVEL: "0.62" }, stdio: "ignore" });
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (url) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { headers: { Authorization: `Bearer ${read("api-token")}` } }).then((r) => r.json());
const rows = [];
let bad = 0;
try {
  for (let i = 0; i < 200 && !(fs.existsSync(path.join(dir, "api-http-port")) && (await api("state").catch(() => null))?.active === id); i++) await sleep(250);
  let win, browser;
  for (let i = 0; i < 80 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => sleep(300).then(() => null));
  for (let i = 0; i < 60 && !win; i++) (win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))) || (await sleep(250));
  await sleep(8000);
  const invoke = (cmd, args) => win.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
  const mine = await api(`profiles/${id}`);
  const frames = path.join(path.dirname(out), "frames");
  fs.mkdirSync(frames, { recursive: true });
  const measure = async (name) => {
    await invoke("frame_cost");
    const kb = [];
    let last;
    for (const end = Date.now() + 2500; Date.now() < end; await sleep(15)) {
      const { jpeg } = await api("deck/keys");
      if (jpeg && jpeg !== last) kb.push((jpeg.length * 0.75) / 1024), (last = jpeg);
    }
    if (last) fs.writeFileSync(path.join(frames, `${name}.jpg`), Buffer.from(last, "base64"));
    const c = await invoke("frame_cost"), size = kb.reduce((a, b) => a + b, 0) / Math.max(1, kb.length);
    return { kb: size, most: Math.max(0, ...kb), pictures: kb.length, draw: c.layersMs + c.keysMs + c.encodeMs, layers: c.layersMs, icons: c.keysMs, pack: c.encodeMs, rate: Math.min(24, 1000 / (WIRE * size)) };
  };
  // the first picture of a scene compiles its program
  const settled = async () => { for (let i = 0; i < 40; i++) { await sleep(500); await invoke("frame_cost"); await sleep(400); if ((await invoke("frame_cost")).frames > 5) break; } };
  for (const t of scenes) {
    await invoke("profile_save", { profile: { ...mine, effects: { layers: t.layers, theme: t.id } } });
    await settled();
    // the pace finds its quality in the first pictures, a step up takes two seconds
    await sleep(3000);
    const work = await measure(`${t.id}-work`);
    if (film) {
      const to = path.join(frames, t.id), times = [];
      fs.rmSync(to, { recursive: true, force: true });
      fs.mkdirSync(to, { recursive: true });
      for (let last, start = Date.now(); Date.now() - start < film; await sleep(8)) {
        const { jpeg } = await api("deck/keys");
        if (!jpeg || jpeg === last) continue;
        last = jpeg;
        fs.writeFileSync(path.join(to, `${String(times.length).padStart(4, "0")}.jpg`), Buffer.from(jpeg, "base64"));
        times.push(Date.now() - start);
      }
      fs.writeFileSync(path.join(to, "times.json"), JSON.stringify(times));
    }
    await invoke("saver_try", { effect: `preset:${t.id}`, layers: t.layers });
    await sleep(1200);
    const saver = await measure(`${t.id}-saver`);
    await invoke("saver_end").catch(() => {});
    rows.push({ id: t.id, work, saver });
    const say = (m) => `${m.kb.toFixed(0).padStart(4)} KB -> ${m.rate.toFixed(1)}/s, draws ${m.draw.toFixed(1)} ms (${m.pictures})`;
    console.log(`${t.id.padEnd(24)} work ${say(work)}   saver ${say(saver)}`);
  }
} catch (e) {
  bad = 1;
  console.log("FAIL", e.message.split("\n")[0]);
} finally {
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  fs.writeFileSync(out, JSON.stringify(rows, null, 1));
  console.log(rows.length, "of", scenes.length, "scenes;", ...screenClean(dir));
  await sleep(800);
  fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
  process.exit(bad);
}
