// Pages turned through with a knob on a test copy (virtual modules, off screen): slowly, back, past the last one and in a quick spin.
// Every notch is one page, the keys keep up, and the dial says the page with its neighbours. Pictures of the dial in <out-dir>.
//   node scripts/ui/page-turn.mjs <hubdeck.exe> [out-dir] [plain | still]     # the plain dial; no motion when the page changes
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "page-turn")), plain = process.argv[4] === "plain", still = process.argv[4] === "still";
const dir = path.join(os.tmpdir(), `hubdeck-page-turn-${process.argv[4] ?? "steel"}`), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const names = ["Music", "Work", "Streaming", "Home", "Games"], pages = names.map((name, i) => ({ id: `p${i}`, name })), order = [null, ...pages.map((p) => p.id)];
const controls = { dial: { action: "core.volume", params: { target: "system", step: 2 }, look: { label: "System", icon: "volume-2" } }, "knobs.0": { action: "core.nextPage", params: {}, look: {} }, "knobs.1": { action: "core.previousPage", params: {}, look: {} } };
for (const [n, p] of order.entries()) for (let i = 0; i < 15; i++) controls[`${p ? `${p}/` : ""}keys.${i}`] = { action: "core.text", params: { text: "x" }, look: { label: `${n}-${i}`, icon: "star", bg: ["#204060", "#602040", "#206040", "#604020", "#402060", "#406020"][n], fg: "#ffffff" } };
controls["keys.0"] = { action: "core.page", params: { page: "p0" }, look: { label: "Music", icon: "music" } };
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "a.json"), JSON.stringify({ id: "a", name: "A", apps: [], pages, controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "a", fallback: "a", dialPicked: true, dialFace: plain ? "plain" : "steel", ...(still ? { motion: { page: false, next: false } } : {}) }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: plain ? "9571" : still ? "9572" : "9570", HUBDECK_SAMPLE_LEVEL: "0.42" }, stdio: "ignore" });
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const done = () => (spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]), check("nothing came up on the owner's screen", ...screenClean(dir)), process.exit(bad ? 1 : 0));
setTimeout(() => (check("the walk ends in time", false), done()), 70000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const turn = (index, value) => api("POST", "test/input", { kind: "knobs", index, gesture: "turn", value });
const at = async () => order.indexOf((await api("GET", "state")).page ?? null);
const until = async (f, ms = 3000) => { for (const from = Date.now(); Date.now() - from < ms; await sleep(8)) if (await f()) return Date.now() - from; return null; };
const keys = async () => (await api("GET", "deck/keys")).jpeg, dial = async () => (await api("GET", "deck/dial")).jpeg;
const shot = async (name) => fs.writeFileSync(path.join(out, `${name}.jpg`), Buffer.from(await dial(), "base64"));
try {
  await until(async () => fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "a", 40000);
  await sleep(3500);
  const rest = await dial(), settled = [];
  // the still picture of each page, to know it again after a spin
  for (let i = 0; i < order.length; i++) {
    await sleep(700);
    settled[i] = await keys();
    if (i === 1) await shot("1-music");
    await turn(0, 1);
    await until(async () => (await at()) === (i + 1) % order.length);
  }
  check("a notch is a page, after the last one the main page", (await at()) === 0);
  await sleep(700);
  check("every page's keys came to the deck", new Set(settled).size === order.length && (await keys()) === settled[0]);
  await turn(0, -1);
  check("the other way goes back, before the main page to the last one", (await until(async () => (await at()) === 5)) !== null);
  await turn(1, -1);
  check("Previous page turned back goes forward", (await until(async () => (await at()) === 0)) !== null);
  await sleep(700);
  // how long one page takes to stand still, its own motion with it: a spin may not take longer than that after its last notch
  const single = [];
  for (const n of [1, 2, 3]) {
    await turn(0, 1);
    single.push(await until(async () => (await keys()) === settled[n]));
    await sleep(500);
  }
  // one by one: notches that wait together are one page, as with profiles
  for (const n of [2, 1, 0]) (await turn(0, -1), await until(async () => (await at()) === n));
  await until(async () => (await keys()) === settled[0]);
  await sleep(700);
  const one = Math.max(...single);
  // a quick spin: ten notches in 0.3 s, as single reports
  const from = Date.now();
  for (let i = 0; i < 10; i++) (await turn(0, 1), await sleep(22));
  const spun = Date.now() - from, late = await until(async () => (await keys()) === settled[4]);
  const landed = await at();
  await shot("2-after-the-spin");
  check("ten quick notches: where it stops", landed >= 0, `page ${landed} of ${order.length} (4 when none is merged), ${spun} ms`);
  check("the keys show the page it stopped on", late !== null && single.every((ms) => ms !== null) && late < one + 150, `${late} ms after the last notch; one page takes ${single.join(", ")} ms${still ? ", without motion" : ""}`);
  check("the dial says something else than at rest", (await dial()) !== rest);
  check("and goes back to its own face", (await until(async () => (await dial()) === rest, 6000)) !== null);
  check("no panic in the log", !fs.readdirSync(path.join(dir, "logs")).some((f) => /panicked/.test(fs.readFileSync(path.join(dir, "logs", f), "utf8"))));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
}
done();
