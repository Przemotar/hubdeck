// The graphics card opened anew, in the running app (session 51's long-run fix, gpu::renew): on
// 2026-12-16 the owner's deck stood for 16 minutes after it. A test copy with his data (so his shader
// folder too), virtual modules and the window off screen opens its card after every RENEW pictures; after
// each time the scene must go on within 5 s, and the driver's memory must not grow from round to round.
//   node scripts/ui/card-renewed.mjs [path to hubdeck.exe]      # ROUNDS=4 RENEW=2500 by default
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const ROUNDS = Number(process.env.ROUNDS ?? 4);
const RENEW = process.env.RENEW ?? "2500";
const dir = path.join(os.tmpdir(), "hubdeck-card-renewed");
const real = path.join(process.env.APPDATA, "dev.hubdeck.app");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
for (const item of ["profiles", "images", "settings.json", "placements.json", "nudges.json", "shader-dir.txt"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const settings = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
settings.autoSwitch = false;
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify(settings, null, 2));

const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_RENEW_AFTER: RENEW }, stdio: "ignore" });
const log = () => fs.readFileSync(path.join(dir, "logs", "hubdeck.log"), "utf8").split("\n");
const count = (re) => log().filter((l) => re.test(l)).length;
const memory = () => {
  const said = execFileSync(path.join(root, ".venv", "Scripts", "python.exe"), ["-I", path.join(root, "scripts", "leak-stamps.py"), String(app.pid)], { encoding: "utf8" });
  return { private: Number(/private (\d+) MB/.exec(said)?.[1]), stamps: Number(/timestamps (\d+)/.exec(said)?.[1]) };
};
try {
  for (let i = 0; i < 60 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
  const api = (route) => {
    const token = fs.readFileSync(path.join(dir, "api-token"), "utf8").trim();
    const port = fs.readFileSync(path.join(dir, "api-http-port"), "utf8").trim();
    return fetch(`http://127.0.0.1:${port}/api/${route}`, { headers: { Authorization: `Bearer ${token}` } }).then((r) => r.json());
  };
  const moving = async () => {
    const seen = new Set();
    for (let i = 0; i < 8; i++) (seen.add((await api("deck/keys"))?.jpeg), await sleep(250));
    return seen.size;
  };
  await sleep(20_000);
  check("the scene moves", (await moving()) >= 5);
  const rounds = [];
  for (let n = 1; n <= ROUNDS; n++) {
    for (let i = 0; i < 1200 && count(/opened anew/) < n; i++) await sleep(500);
    const opened = count(/opened anew/) >= n;
    await sleep(5_000);
    const pictures = opened ? await moving() : 0;
    check(`round ${n}: the card is opened anew and the scene goes on`, opened && pictures >= 5 && count(/made again on the graphics card/) >= n, `${pictures} different pictures of 8`);
    rounds.push(memory());
    console.log(`      memory: ${rounds.at(-1).private} MB, the driver's timestamps ${rounds.at(-1).stamps}`);
  }
  check("the driver's notes do not pile up", rounds.at(-1).stamps < rounds[0].stamps * 1.5 + 2000, rounds.map((r) => r.stamps).join(", "));
  const bad = log().filter((l) => /panicked|ERROR|GPU error|could not be read back/.test(l));
  check("no error in the log", bad.length === 0, bad.slice(-3).join(" / "));
} finally {
  app.kill();
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
console.log(`${results.filter(Boolean).length}/${results.length}`);
process.exit(results.every(Boolean) ? 0 : 1);
