// "The same scene as at work" on a profile without a scene is no screensaver: after its idle minute the keys stay and the
// first press is a press; a profile with a scene gets it (2026-12-23). A test copy, virtual modules, about 80 s.
//   node scripts/ui/saver-same.mjs <hubdeck.exe>
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";
const dir = path.join(os.tmpdir(), "hubdeck-saver-same"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
const key = { action: "core.page", params: { page: "two" }, look: { label: "Two" } }, base = { apps: [], pages: [{ id: "two", name: "Two" }], controls: { "keys.0": key } };
fs.writeFileSync(path.join(dir, "profiles", "bare.json"), JSON.stringify({ ...base, id: "bare", name: "Bare" }));
fs.writeFileSync(path.join(dir, "profiles", "scene.json"), JSON.stringify({ ...base, id: "scene", name: "Scene", effects: { layers: [{ kind: "lavalamp" }], theme: "calm-lava-lamp" } }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "bare", fallback: "bare", saver: "preset", saverAfterMinutes: 1 }));
const app = spawn(path.resolve(process.argv[2]), [], { env: { ...process.env, HUBDECK_AUTOMATION: dir }, stdio: "ignore" });
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim(), log = () => read("logs/hubdeck.log");
const api = (u, b) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${u}`, { method: b ? "POST" : "GET", headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: b && JSON.stringify(b) }).then((r) => r.json());
let bad = 0;
const say = (name, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${name} ${more}`));
try {
  for (let i = 0; i < 160 && !(fs.existsSync(path.join(dir, "api-http-port")) && (await api("state").catch(() => null))?.active === "bare"); i++) await sleep(250);
  await sleep(66000);
  say("no screensaver on a profile without a scene", !/screensaver on/.test(log()));
  await api("profiles/scene/activate", {});
  for (let i = 0; i < 16 && !/screensaver on \(preset\)/.test(log()); i++) await sleep(500);
  say("a profile with one gets it", /screensaver on \(preset\)/.test(log()));
  await api("profiles/bare/activate", {});
  for (let i = 0; i < 16 && !/screensaver off/.test(log()); i++) await sleep(500);
  say("back on the bare one it ends", /screensaver off/.test(log()));
  await api("test/input", { kind: "keys", index: 0, gesture: "press" });
  await sleep(1200);
  const s = await api("state");
  say("the first press is a press", s.page === "two", JSON.stringify(s.page));
} catch (e) {
  say("the walk", false, e.message);
} finally {
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  const clean = screenClean(dir);
  say("nothing on his screen", clean[0], clean[1]);
  await sleep(800);
  fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
  process.exit(bad ? 1 : 0);
}
