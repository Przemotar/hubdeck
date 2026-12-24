// The crank on a test copy (virtual modules, off screen): a press records, another one is ready, each detent of the dial is
// one more, a turn back is an undo, the dial's press gives the dial back. A test copy never listens to the owner's keyboard
// and sends no key: only the counting and the pictures are walked here.
//   node scripts/ui/crank.mjs [hubdeck.exe] [out-dir]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "crank"));
const dir = path.join(os.tmpdir(), "hubdeck-crank"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, icon) => ({ action, params, look: { label, icon, bg: "#1b1a20", fg: "#ffffff" } });
const controls = { dial: key("core.text", { text: "x" }, "Mine", "type"), "keys.0": key("core.crank", {}, "Crank", "circle-dot"), "keys.1": key("core.text", { text: "x" }, "Other", "type") };
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "c.json"), JSON.stringify({ id: "c", name: "Crank", apps: [], controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "c", fallback: "c" }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9474" }, stdio: "ignore" });
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const done = () => (spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]), check("nothing came up on the owner's screen", ...screenClean(dir)), process.exit(bad ? 1 : 0));
setTimeout(() => (check("the walk ends in time", false), done()), 80000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const input = (kind, index, gesture, value) => api("POST", "test/input", { kind, index, gesture, value });
const tap = async (i) => (await input("keys", i, "down"), await input("keys", i, "up"));
const dial = async () => (await api("GET", "deck/dial")).jpeg, keys = async () => (await api("GET", "deck/keys")).jpeg;
const save = async (name) => (fs.writeFileSync(path.join(out, `${name}-dial.jpg`), Buffer.from(await dial(), "base64")), fs.writeFileSync(path.join(out, `${name}-keys.jpg`), Buffer.from(await keys(), "base64")));
const until = async (f, ms = 5000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) if (await f()) return true; return false; };
/** The dial shows something new and stands. */
const next = async (was) => (await until(async () => (await dial()) !== was)) && (await sleep(500), dial());
try {
  await until(async () => fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "c", 40000);
  await sleep(3000);
  const [mine, plain] = [await dial(), await keys()];
  await tap(0);
  const records = await next(mine);
  check("a press records: the dial and the key say so", records && (await keys()) !== plain);
  await save("records");
  await tap(0);
  const ready = await next(records);
  check("another press, and the dial turns it", !!ready);
  await save("ready");
  await input("dial", 0, "turn", 1);
  const two = await next(ready);
  await input("dial", 0, "turn", 1);
  const three = await next(two);
  check("each detent is one more", two && three && two !== three);
  await save("three");
  await input("dial", 0, "turn", -1);
  check("a turn back is an undo", !!(await next(three)));
  await save("undone");
  await input("dial", 0, "press");
  check("the dial's press ends it, the dial and the key are his again", await until(async () => (await dial()) === mine && (await keys()) === plain));
  const wrong = fs.readdirSync(path.join(dir, "logs")).flatMap((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8").split("\n")).filter((l) => /panicked|ERROR/.test(l) && !l.includes("wgpu_hal"));
  check("no error in the log", !wrong.length, wrong[0]?.slice(0, 200) ?? "");
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
}
done();
