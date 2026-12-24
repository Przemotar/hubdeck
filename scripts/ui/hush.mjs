// (with a scene behind the keys: it played on, and Back stood bare on it; owner, 2026-12-22)
// "Someone's here" on a test copy (virtual modules, off screen): a press darkens the deck but for its key and a clock on the
// dial, the other keys sleep, a restart of HubDeck goes on with the break, the dial or the key ends it. His windows, music
// and microphone are never touched: a test copy holds them back.
//   node scripts/ui/hush.mjs [hubdeck.exe] [out-dir]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "hush"));
const dir = path.join(os.tmpdir(), "hubdeck-hush"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let app;
const start = () => (app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9500" }, stdio: "ignore" })), stop = () => spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, icon) => ({ action, params, look: { label, icon, bg: "#204060", fg: "#ffffff" } });
const controls = { dial: key("core.clock", {}, "Mine", "clock"), "keys.0": key("core.page", { page: "two" }, "Two", "layers"), "keys.14": key("core.away", {}, "Quiet", "pause") };
for (let i = 1; i < 14; i++) controls[`keys.${i}`] = key("core.clock", {}, `K${i}`, "clock");
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "q.json"), JSON.stringify({ id: "q", name: "Quiet", apps: [], pages: [{ id: "two", name: "Two" }], effects: { layers: [{ kind: "scene" }, { kind: "aurora", strength: 85 }] }, controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "q", fallback: "q", motion: { page: false } }));
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
setTimeout(() => (console.log("FAIL  the walk took over 90 s"), stop(), process.exit(1)), 90000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const ready = async () => { for (let i = 0; i < 160; i++) { if (fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "q") return sleep(3000); await sleep(250); } throw new Error("the test copy did not start"); };
const go = (kind, index, gesture = "press") => api("POST", "test/input", { kind, index, gesture }), away = async () => (await api("GET", "test/held")).break, note = path.join(dir, "hush.json");
const save = async (name) => { await sleep(500); const of = {}; for (const s of ["dial", "keys"]) { const p = await api("GET", `deck/${s}`); if (p.jpeg) fs.writeFileSync(path.join(out, `${name}-${s}.jpg`), Buffer.from((of[s] = p.jpeg), "base64")); } return of; };
/** Until it is so: a debug build draws slowly. */
const until = async (f, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) if (await f()) return true; return false; };
const page = (p) => until(async () => (await api("GET", "state")).page === p);
try {
  start();
  await ready();
  const mine = await save("0-before");
  await go("keys", 14);
  check("a press begins the break", await until(away));
  check("what it took is written down", (await until(async () => fs.existsSync(note))) && JSON.parse(fs.readFileSync(note, "utf8")).control === "keys.14");
  const dark = await save("1-break");
  check("the deck is dark but for its key", dark.keys && dark.keys.length < mine.keys.length * 0.6, `${mine.keys?.length} -> ${dark.keys?.length}`);
  await sleep(1300);
  const later = await save("2-later");
  check("the dial counts it", later.dial && later.dial !== dark.dial);
  await go("keys", 0);
  await sleep(1500);
  check("the other keys sleep", (await api("GET", "state")).page === null && (await away()) === true, String((await api("GET", "state")).page));
  stop();
  await sleep(800);
  fs.rmSync(path.join(dir, "api-http-port"), { force: true });
  start();
  await ready();
  check("HubDeck that quit goes on with it", (await away()) === true);
  await save("3-after-restart");
  await go("dial", 0);
  check("the dial's press ends it", await until(async () => (await away()) === false && !fs.existsSync(note)));
  // the scene is made anew after a restart, its programs compiled first: how long that takes is said
  const ended = Date.now(), lit = await until(async () => (await api("GET", "deck/keys")).jpeg?.length > dark.keys.length * 1.5);
  check("the keys are lit again", lit, `${Date.now() - ended} ms`);
  await save("4-back");
  await go("keys", 0);
  check("and do their own jobs", await page("two"));
  await go("keys", 14);
  await sleep(300);
  check("no panic in the log", !fs.readdirSync(path.join(dir, "logs")).some((f) => /panicked|panic in thread/.test(fs.readFileSync(path.join(dir, "logs", f), "utf8"))));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
} finally {
  stop();
  check("nothing came up on the owner's screen", ...screenClean(dir));
  process.exit(bad ? 1 : 0);
}
