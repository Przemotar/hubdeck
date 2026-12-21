// A graphics driver that ends HubDeck while a scene is compiled ahead (a user's Intel card, 2026-12-20): on a test copy
// the program ends at the scene named in HUBDECK_GPU_DIES. The first run must end there, the second must live on with
// nothing compiled ahead, and a run that is quit in time must leave no note.
//   node scripts/ui/gpu-dies.mjs [path to hubdeck.exe]
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-gpu-dies");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
fs.mkdirSync(dir, { recursive: true });
const note = path.join(dir, "gpu-trouble.json");
const log = () => (fs.existsSync(path.join(dir, "logs")) ? fs.readdirSync(path.join(dir, "logs")).filter((f) => f.endsWith(".log")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("") : "");
const start = (port, dies) => {
  const app = spawn(exe, ["--hidden"], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: port, HUBDECK_VIRTUAL_MODULES: "base@6.1.4.4,keys@6.2.3", ...(dies ? { HUBDECK_GPU_DIES: dies } : {}) }, stdio: "ignore" });
  app.ended = new Promise((r) => app.on("exit", (code) => r(code)));
  return app;
};
const within = (app, ms) => Promise.race([app.ended.then(() => true), sleep(ms).then(() => false)]);

const first = start("9511", "tokyorain");
check("the first run ends at the scene", await within(first, 30000));
check("and leaves its name", fs.existsSync(note) && JSON.parse(fs.readFileSync(note, "utf8")).running.includes("tokyorain"), fs.existsSync(note) ? fs.readFileSync(note, "utf8") : "no note");
const second = start("9512", "tokyorain");
check("the second lives on past the time scenes are compiled ahead", !(await within(second, 18000)));
check("it says why", /ended while the graphics driver worked on tokyorain \(1\)/.test(log()));
check("nothing was compiled ahead", !/scene programs compiled ahead/.test(log()));
const quit = async () => {
  const token = fs.readFileSync(path.join(dir, "api-token"), "utf8").trim();
  const port = fs.readFileSync(path.join(dir, "api-http-port"), "utf8").trim();
  await fetch(`http://127.0.0.1:${port}/api/quit`, { method: "POST", headers: { Authorization: `Bearer ${token}` } }).catch(() => {});
};
await quit();
if (!(await within(second, 8000))) spawn("taskkill", ["/F", "/T", "/PID", String(second.pid)]);
await sleep(1000);
fs.rmSync(note, { force: true });
const third = start("9513");
await within(third, 11000); // in the middle of compiling ahead, or just after
await quit();
check("a run that is quit ends", await within(third, 8000));
check("and leaves no note", !fs.existsSync(note), fs.existsSync(note) ? fs.readFileSync(note, "utf8") : "");
for (const p of [first, second, third]) spawn("taskkill", ["/F", "/T", "/PID", String(p.pid)]);
console.log(`${results.filter(Boolean).length}/${results.length}`);
process.exit(results.every(Boolean) ? 0 : 1);
