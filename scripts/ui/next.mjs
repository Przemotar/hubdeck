// "Knows what is next" on a test copy (virtual modules, off screen): a program comes to the front and the same key is
// pressed after, three times; the fourth time that key's edge lights up and nothing else on the keys changes, a press puts
// it out, another program lights nothing. Forgetting is in the unit tests.
//   node scripts/ui/next.mjs [hubdeck.exe] [out-dir]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "next"));
const dir = path.join(os.tmpdir(), "hubdeck-next"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const controls = { dial: { action: "core.clock", params: {}, look: {} } };
for (let i = 0; i < 15; i++) controls[`keys.${i}`] = { action: "core.text", params: { text: "x" }, look: { label: `K${i}`, bg: "#204060", fg: "#ffffff" } };
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "n.json"), JSON.stringify({ id: "n", name: "Next", apps: [], controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "n", fallback: "n" }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9476" }, stdio: "ignore" });
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const done = () => (spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]), check("nothing came up on the owner's screen", ...screenClean(dir)), process.exit(bad ? 1 : 0));
setTimeout(() => (check("the walk ends in time", false), done()), 80000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const lit = () => (fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n").match(/next: \S+ is lit/g) ?? []);
const front = (exe) => api("POST", "test/foreground", { exe, path: `C:\\Apps\\${exe}`, title: exe });
const tap = async (i) => (await api("POST", "test/input", { kind: "keys", index: i, gesture: "down" }), await api("POST", "test/input", { kind: "keys", index: i, gesture: "up" }));
const keys = async () => (await api("GET", "deck/keys")).jpeg;
const until = async (f, ms = 5000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) if (await f()) return true; return false; };
try {
  await until(async () => fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "n", 40000);
  await sleep(3000);
  const plain = await keys();
  for (let i = 0; i < 3; i++) (await front("Blender.exe"), await sleep(250), await tap(4), await sleep(250), await front("Other.exe"), await sleep(250));
  check("three times teach it, and until then nothing is lit", lit().length === 0, lit().join(" "));
  await until(async () => (await keys()) === plain);
  await front("Blender.exe");
  check("the fourth time the key is lit", await until(() => lit().at(-1) === "next: keys.4 is lit"), lit().join(" "));
  await sleep(700);
  const glows = await keys();
  fs.writeFileSync(path.join(out, "lit.jpg"), Buffer.from(glows, "base64"));
  check("and it is to be seen on the keys", glows !== plain);
  await tap(4);
  check("pressed, the keys are as they were", await until(async () => (await keys()) === plain));
  await front("Third.exe");
  await sleep(400);
  check("another program lights nothing", lit().length === 1);
  await sleep(300);
  check("no panic in the log", !fs.readdirSync(path.join(dir, "logs")).some((f) => /panicked/.test(fs.readFileSync(path.join(dir, "logs", f), "utf8"))));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
}
done();
