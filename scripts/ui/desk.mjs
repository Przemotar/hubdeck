// The AI agents' desk on a test copy (virtual modules, off screen): one key lays the sessions out, each new one comes by
// itself, one that asks blinks, a press on a session does not run the key under it, the desk is still there half a minute
// later, the same key and the dial close it. The sessions come from the walk, none of the owner's is told of.
//   node scripts/ui/desk.mjs [hubdeck.exe] [out-dir]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "desk"));
const dir = path.join(os.tmpdir(), "hubdeck-desk"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, icon) => ({ action, params, look: { label, icon, bg: "#1b1a20", fg: "#ffffff" } });
const controls = { dial: key("core.clock", {}, "Mine", "clock"), "keys.14": key("claude.desk", {}, "Agents", "bot"), "two/keys.0": key("core.page", { page: "" }, "Back", "arrow-left") };
for (let i = 0; i < 14; i++) controls[`keys.${i}`] = key("core.page", { page: "two" }, `K${i}`, "layers");
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "d.json"), JSON.stringify({ id: "d", name: "Desk", apps: [], pages: [{ id: "two", name: "Two" }], controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "d", fallback: "d", motion: { page: false, moments: { on: false } } }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9475" }, stdio: "ignore" });
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const done = () => (spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]), check("nothing came up on the owner's screen", ...screenClean(dir)), process.exit(bad ? 1 : 0));
setTimeout(() => (check("the walk ends in time", false), done()), 100000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const hook = (name, hook, more = {}) => api("POST", "agent", { session: name, hook, cwd: `C:\\work\\${name}`, ...more });
const tap = async (i) => (await api("POST", "test/input", { kind: "keys", index: i, gesture: "down" }), await api("POST", "test/input", { kind: "keys", index: i, gesture: "up" }));
const picture = async (s) => (await api("GET", `deck/${s}`)).jpeg;
const save = async (name) => { for (const s of ["dial", "keys"]) fs.writeFileSync(path.join(out, `${name}-${s}.jpg`), Buffer.from(await picture(s), "base64")); };
const until = async (f, ms = 5000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) if (await f()) return true; return false; };
try {
  await until(async () => fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "d", 40000);
  await sleep(3000);
  const plain = await picture("keys");
  for (const n of ["travel-planner", "web-shop", "photo_sorter", "notes"]) await hook(n, "UserPromptSubmit");
  await hook("notes", "Stop");
  await sleep(500);
  await tap(14);
  check("one key lays the desk out", await until(async () => (await picture("keys")) !== plain));
  await sleep(600);
  const four = await picture("keys");
  await save("four");
  await hook("garden-robot", "UserPromptSubmit");
  check("a new session comes by itself", await until(async () => (await picture("keys")) !== four));
  await hook("web-shop", "PermissionRequest", { tool: "Bash" });
  await sleep(500);
  const seen = new Set();
  for (let i = 0; i < 12; i++) (seen.add(await picture("keys")), await sleep(200));
  check("one that asks blinks", seen.size >= 2, `${seen.size} pictures`);
  await save("asks");
  await tap(1);
  await sleep(500);
  check("a press on a session is the session's, not the key's under it", ((await api("GET", "state")).page ?? "") === "" && (await picture("keys")) !== plain);
  await hook("web-shop", "PostToolUse");
  await sleep(32000);
  check("left alone, the desk is still there", (await picture("keys")) !== plain);
  await tap(14);
  check("the same key closes it", await until(async () => (await picture("keys")) === plain));
  await tap(14);
  await until(async () => (await picture("keys")) !== plain);
  await api("POST", "test/input", { kind: "dial", index: 0, gesture: "press" });
  check("so does the dial's press", await until(async () => (await picture("keys")) === plain));
  const wrong = fs.readdirSync(path.join(dir, "logs")).flatMap((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8").split("\n")).filter((l) => /panicked|ERROR/.test(l) && !l.includes("wgpu_hal"));
  check("no error in the log", !wrong.length, wrong[0]?.slice(0, 200) ?? "");
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
}
done();
