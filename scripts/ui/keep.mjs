// An empty key held keeps the place in front, and a key says what goes on while a program opens, on a test copy (virtual
// modules, off screen). Where the user "is" and how programs "open" come from the walk: his windows are never read, nothing opens.
//   node scripts/ui/keep.mjs [hubdeck.exe] [out-dir]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "debug", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "keep"));
const dir = path.join(os.tmpdir(), "hubdeck-keep"), sleep = (ms) => new Promise((r) => setTimeout(r, ms)), app = {};
const start = () => (app.now = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9507" }, stdio: "ignore" }));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, icon, more = {}) => ({ action, params, look: { label, icon, bg: "#1b1a20", fg: "#ffffff", ...more } });
const controls = {
  dial: key("core.clock", {}, "Mine", "clock"),
  "keys.0": key("core.launch", { target: "C:\\Apps\\Montage\\montage.exe" }, "Montage", "film", { iconColor: "#ff9a5a" }),
  "keys.1": key("ha.toggle", { entity: "light.desk" }, "Lamp", "lightbulb", { iconColor: "#ffe27a" }),
  "keys.2": key("core.page", { page: "two" }, "Two", "layers"),
  "keys.3:hold": key("core.clock", {}, "Held", "clock"),
  "two/keys.2": key("core.page", { page: "" }, "Back", "arrow-left"),
};
fs.mkdirSync(path.join(dir, "profiles"));
const file = path.join(dir, "profiles", "k.json"), stored = () => JSON.parse(fs.readFileSync(file, "utf8")).controls;
fs.writeFileSync(file, JSON.stringify({ id: "k", name: "Keep", apps: [], pages: [{ id: "two", name: "Two" }], controls }));
const settings = (keep) => fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "k", fallback: "k", motion: { page: false, song: false, keep, moments: { song: false } } }));
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const stop = () => spawnSync("taskkill", ["/F", "/T", "/PID", String(app.now.pid)]);
setTimeout(() => (console.log("FAIL  the walk took over 100 s"), stop(), process.exit(1)), 100000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const ready = async () => { for (let i = 0; i < 200; i++) { if (fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "k") return sleep(2500); await sleep(250); } throw new Error("the test copy did not start"); };
const go = (kind, index, gesture) => api("POST", "test/input", { kind, index, gesture }), seen = async () => (await api("GET", "test/opening")) ?? {}, keep = async () => (await seen()).keep ?? {};
const save = async (name) => { await sleep(250); for (const s of ["dial", "keys"]) { const p = await api("GET", `deck/${s}`); if (p.jpeg) fs.writeFileSync(path.join(out, `${name}-${s}.jpg`), Buffer.from(p.jpeg, "base64")); } };
const until = async (f, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(40)) if (await f()) return true; return false; };
const at = (p) => api("POST", "test/place", p), opens = (r) => api("POST", "test/opening", r);
try {
  settings(true);
  start();
  await ready();
  await save("empty");
  await at({ kind: "page", url: "https://drive.google.com/invoices", title: "Invoices 2026 - Google Drive" });
  await go("keys", 6, "down");
  check("held, the light goes round an empty key", await until(async () => (await keep()).share > 0.3), JSON.stringify(await keep()));
  await save("holding");
  check("closed, the key keeps the page", await until(async () => /^kept: Invoices 2026$/.test((await keep()).said ?? "")), JSON.stringify(await keep()));
  await save("kept");
  await go("keys", 6, "up");
  const k = stored()["keys.6"];
  check("it is written in the profile, whole", k?.action === "core.launch" && k.params.target === "https://drive.google.com/invoices" && k.params.back === "go" && k.look.label === "Invoices 2026" && !!k.look.icon, JSON.stringify(k));
  await at({ kind: "folder", path: "D:\\Photos\\Mountains" });
  await go("keys", 7, "down");
  await until(async () => (await keep()).share > 0.2);
  await go("keys", 7, "up");
  await sleep(1500);
  check("let go too soon, nothing is kept", !stored()["keys.7"]);
  await go("keys", 7, "press");
  check("a short press says what a long one does", await until(async () => (await keep()).said === "hold"));
  await save("hint");
  await go("keys", 7, "down");
  await until(async () => (await keep()).said === "kept: Mountains");
  await go("keys", 7, "up");
  check("a folder is kept", stored()["keys.7"]?.look.label === "Mountains", JSON.stringify(stored()["keys.7"]?.params));
  await at({ kind: "page", url: "https://other.example", title: "Other" });
  await go("keys", 6, "down");
  await sleep(1700);
  await go("keys", 6, "up");
  check("a key that has something is never written over", stored()["keys.6"].look.label === "Invoices 2026");
  await go("keys", 3, "down");
  await sleep(1700);
  await go("keys", 3, "up");
  check("nor one with only a hold of its own", !stored()["keys.3"]);
  await at({});
  await go("keys", 8, "down");
  check("with nothing in front it says so", await until(async () => (await keep()).said === "nothing: Nowhere"));
  await save("nothing");
  await go("keys", 8, "up");
  check("and keeps nothing", !stored()["keys.8"]);
  await go("keys", 2, "press");
  await until(async () => (await api("GET", "state")).page === "two");
  await at({ kind: "page", url: "https://maps.example/x", title: "" });
  await go("keys", 6, "down");
  await until(async () => /^kept/.test((await keep()).said ?? ""));
  await go("keys", 6, "up");
  check("on another page the key is that page's", !!stored()["two/keys.6"] && stored()["keys.6"].look.label === "Invoices 2026", stored()["two/keys.6"]?.look.label);
  await go("keys", 2, "press");
  await until(async () => !(await api("GET", "state")).page);

  await opens({ ms: 3000, came: true });
  await go("keys", 0, "press");
  await sleep(250);
  check("a program that has just been pressed shows nothing yet", (await seen()).keys?.[0]?.runs !== true);
  check("after half a second a light runs round its key", await until(async () => (await seen()).keys?.[0]?.runs), JSON.stringify(await seen()));
  check("the dial says what opens", (await seen()).opens === "Montage" && !(await keep()).said, JSON.stringify(await seen()));
  await save("opening");
  await go("keys", 0, "press");
  await sleep(150);
  check("a second press opens nothing twice", (await seen()).keys?.length === 1);
  check("its window came: the key shines green", await until(async () => (await seen()).keys?.[0]?.came));
  await save("came");
  check("and is as it was", await until(async () => (await seen()).keys?.length === 0));
  await opens({ ms: 200, came: true });
  await go("keys", 0, "press");
  let any = false;
  for (let i = 0; i < 15; i++) (await sleep(50), (any ||= (await seen()).keys?.some((o) => o.runs || o.came)));
  check("one that opens at once shows nothing at all", !any);
  await opens({ ms: 1500, came: false });
  await go("keys", 0, "press");
  await until(async () => (await seen()).keys?.[0]?.runs);
  let green = false;
  await until(async () => { const s = await seen(); green ||= !!s.keys?.[0]?.came; return s.keys?.length === 0; });
  check("no window: the light goes out and never turns green", !green);
  await opens({ ms: 100, error: 'cannot open "C:\\Apps\\Montage\\montage.exe": no such file' });
  await go("keys", 0, "press");
  check("it did not open: the dial says why", await until(async () => /not there any more/.test((await seen()).trouble ?? "")), (await seen()).trouble);
  await save("trouble");
  check("for a moment", await until(async () => !(await seen()).trouble, 6000));
  await save("trouble-after");

  stop();
  await sleep(800);
  fs.rmSync(path.join(dir, "api-http-port"), { force: true });
  settings(false);
  start();
  await ready();
  check("what was kept is there after a restart", stored()["keys.6"].look.label === "Invoices 2026");
  await save("restarted");
  await at({ kind: "folder", path: "D:\\X" });
  await go("keys", 9, "down");
  await sleep(1700);
  await go("keys", 9, "up");
  check("switched off, an empty key stays empty", !stored()["keys.9"]);
  check("no panic in the log", !fs.readdirSync(path.join(dir, "logs")).some((f) => /panicked|panic in thread/.test(fs.readFileSync(path.join(dir, "logs", f), "utf8"))));
  check("no address in the log", !fs.readdirSync(path.join(dir, "logs")).some((f) => /drive\.google\.com|Invoices|Mountains/.test(fs.readFileSync(path.join(dir, "logs", f), "utf8"))));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
} finally {
  stop();
  check("nothing came up on the owner's screen", ...screenClean(dir));
  process.exit(bad ? 1 : 0);
}
