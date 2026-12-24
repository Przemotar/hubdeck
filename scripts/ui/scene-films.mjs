// A film of every scene as the deck gets it, keys and dial side by side, for a page he picks from (2026-12-22). On a test copy
// (virtual modules, off screen); the pictures are the ones the modules are sent, each at the time it came.
//   node scripts/ui/scene-films.mjs <hubdeck.exe> <out-dir> <presets|savers|bare|tried> [part/of] [id,id...]      then scripts/scene-films.py
// `tried`: scenes from HUBDECK_SHADER_DIR (`x-<name>.wgsl`, its dial `x-<name>-dial.wgsl`; `films.json` there: {name: {with: [layers], saver: true, layers: [...]}}).
// `bare`: the presets as a screensaver, without his keys over them. `1/2` and `2/2`: two copies at once, each with half of the scenes.
import { spawn, spawnSync, execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const [exe, out] = [path.resolve(process.argv[2]), path.resolve(process.argv[3])], what = process.argv[4], [part, of] = (process.argv[5] ?? "1/1").split("/").map(Number), only = process.argv[6]?.split(",");
const FILM = 9000, SETTLE = 5000, savers = ["savers", "bare"].includes(what);
const port = 9530 + part + { presets: 0, savers: 4, bare: 6, tried: 10 }[what], dir = path.join(os.tmpdir(), `hubdeck-films-${what}-${part}`), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
// the window's own list of presets
const js = path.join(dir, "lists.mjs");
fs.writeFileSync(path.join(dir, "lists.ts"), `export { THEMES, PRESETS_HIDDEN } from ${JSON.stringify(path.join(root, "app/src/engine.ts").replaceAll("\\", "/"))};`);
const pnpm = path.join(root, "app/node_modules/.pnpm"), esbuild = path.join(pnpm, fs.readdirSync(pnpm).filter((d) => d.startsWith("esbuild@")).at(-1), "node_modules/esbuild/bin/esbuild");
execFileSync(process.execPath, [esbuild, path.join(dir, "lists.ts"), "--bundle", "--format=esm", "--platform=node", `--outfile=${js}`, "--log-level=error"], { cwd: path.join(root, "app") });
// it is written for a browser: what it touches at its start answers nothing here
const none = new Proxy(function () {}, { get: (_, k) => (k === Symbol.toPrimitive ? () => "" : k === "matches" ? false : none), apply: () => none });
for (const k of ["window", "document", "matchMedia", "addEventListener", "requestAnimationFrame"]) globalThis[k] ??= none;
Object.defineProperty(globalThis, "localStorage", { value: { getItem: () => null, setItem() {} }, configurable: true });
const { THEMES, PRESETS_HIDDEN } = await import(pathToFileURL(js).href);
const SAVERS = ["aurora", "aquarium", "lava", "fire", "snowfall", "fireflies", "neon", "haunted"];
const lab = process.env.HUBDECK_SHADER_DIR, more = what === "tried" && fs.existsSync(path.join(lab, "films.json")) ? JSON.parse(fs.readFileSync(path.join(lab, "films.json"), "utf8")) : {};
const all = what === "tried" ? [...new Set([...fs.readdirSync(lab).filter((f) => /^x-.*\.wgsl$/.test(f) && !/-dial\.wgsl$/.test(f)).map((f) => f.slice(2, -5)), ...Object.keys(more)])].map((id) => ({ id, layers: more[id]?.layers ?? [{ kind: `x-${id}` }, ...(more[id]?.with ?? [])], saver: more[id]?.saver })) : what === "savers" ? SAVERS.map((id) => ({ id })) : THEMES.filter((q) => !PRESETS_HIDDEN.has(q.id) && !/-up$/.test(q.id));
const scenes = all.filter((q, i) => (only ? only.includes(q.id) : i % of === part - 1));
const DEMO = [["folder", "Files"], ["globe", "Web"], ["message-square", "Chat"], ["mic", "Mic"], ["play", "Play"], ["heart", "Like"], ["volume-2", ""], ["camera", ""], ["lightbulb", ""], ["skip-forward", "Next"], ["monitor", "Screen"], ["cpu", "CPU"], ["headphones", "Music"], ["calendar", "Today"], ["settings", ""]];
const demo = Object.fromEntries(DEMO.map(([icon, label], i) => [`keys.${i}`, { action: "core.page", params: { page: "" }, look: { icon, label, bg: "#1b1a20", fg: "#ffffff" } }]));
const base = { id: "r", name: "Films", apps: [], pages: [], controls: { ...demo, dial: { action: "core.clock", params: {}, look: {} } } };
fs.writeFileSync(path.join(dir, "profiles", "r.json"), JSON.stringify(base));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "r", fallback: "r", motion: { page: false, next: false } }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port), HUBDECK_SAMPLE_LEVEL: "0.62" }, stdio: "ignore" });
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method: body ? "POST" : "GET", headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
let bad = 0;
try {
  for (let i = 0; i < 200 && !(fs.existsSync(path.join(dir, "api-http-port")) && (await api("state").catch(() => null))?.active === "r"); i++) await sleep(250);
  let win, browser;
  for (let i = 0; i < 80 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(300).then(() => null));
  for (let i = 0; i < 60 && !win; i++) (win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))) || (await sleep(250));
  await sleep(2000);
  const invoke = (cmd, args) => win.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
  const press = async (i) => (await api("test/input", { kind: "keys", index: i, gesture: "down" }), await sleep(180), await api("test/input", { kind: "keys", index: i, gesture: "up" }));
  for (const t of scenes) {
    const saver = savers || t.saver;
    if (saver) await invoke("saver_try", { effect: t.layers ? `preset:${t.id}` : t.id, layers: t.layers ?? null });
    else await invoke("profile_save", { profile: { ...base, effects: { layers: t.layers, theme: t.id } } });
    await sleep(SETTLE);
    const to = path.join(out, `${what.replace(/s$/, "")}-${t.id}`), times = { keys: [], dial: [] }, start = Date.now();
    fs.rmSync(to, { recursive: true, force: true });
    fs.mkdirSync(to, { recursive: true });
    const film = async (s) => {
      for (let last; Date.now() - start < FILM; await sleep(12)) {
        const { jpeg } = await api(`deck/${s}`);
        if (!jpeg || jpeg === last) continue;
        last = jpeg;
        fs.writeFileSync(path.join(to, `${s}-${String(times[s].length).padStart(4, "0")}.jpg`), Buffer.from(jpeg, "base64"));
        times[s].push(Date.now() - start);
      }
    };
    // what a press does belongs to a scene; a screensaver ends at a touch
    const presses = saver ? null : sleep(3500).then(() => press(7)).then(() => sleep(2300)).then(() => press(11));
    await Promise.all([film("keys"), film("dial"), presses]);
    fs.writeFileSync(path.join(to, "times.json"), JSON.stringify({ ...times, length: FILM }));
    console.log(t.id, `keys ${(times.keys.length / FILM * 1000).toFixed(1)}/s, dial ${(times.dial.length / FILM * 1000).toFixed(1)}/s`);
    if (saver) await invoke("saver_end").catch(() => {}), await sleep(400);
  }
} catch (e) {
  bad = 1;
  console.log("FAIL", e.message.split("\n")[0]);
} finally {
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  console.log(what, scenes.length, "scenes;", ...screenClean(dir));
  process.exit(bad);
}
