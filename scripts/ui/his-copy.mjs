// His own page on a test copy, to see what he sees: his active profile with its scene; pictures of Fun, New and the break after "Someone's here".
//   node scripts/ui/his-copy.mjs <hubdeck.exe> <out-dir>
import { spawn, spawnSync } from "node:child_process"; import fs from "node:fs"; import os from "node:os"; import path from "node:path"; import { screenClean } from "./screen.mjs";
const [exe, out] = process.argv.slice(2), dir = path.join(os.tmpdir(), `hubdeck-his-${process.pid}`), src = path.join(process.env.APPDATA, "dev.hubdeck.app"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(path.join(dir, "profiles"), { recursive: true }); fs.mkdirSync(out, { recursive: true });
const id = "8e2c7be7-07ec-436a-bf88-a9aac0e94cd7"; fs.copyFileSync(path.join(src, "profiles", `${id}.json`), path.join(dir, "profiles", `${id}.json`)); if (fs.existsSync(path.join(src, "images"))) fs.cpSync(path.join(src, "images"), path.join(dir, "images"), { recursive: true });
const set = JSON.parse(fs.readFileSync(path.join(src, "settings.json"), "utf8")); fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ ...set, onboarded: true, autoSwitch: false, active: id, fallback: id, motion: { page: false, next: false } }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9561" }, stdio: "ignore" });
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim(), api = (m, u, b) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${u}`, { method: m, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: b && JSON.stringify(b) }).then((r) => r.json());
try {
  for (let i = 0; i < 160 && !(fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === id); i++) await sleep(250);
  await sleep(6000);
  const tap = async (i) => { for (const g of ["down", "up"]) await api("POST", "test/input", { kind: "keys", index: i, gesture: g }); };
  const shot = async (n) => { for (const s of ["keys", "dial"]) { const p = await api("GET", `deck/${s}`); if (p.jpeg) fs.writeFileSync(path.join(out, `${n}-${s}.jpg`), Buffer.from(p.jpeg, "base64")); } };
  await tap(14); await sleep(2500); await shot("fun");
  await tap(4); await sleep(2500); await shot("new");
  await tap(14); await sleep(1500); await tap(1); await sleep(2500); await shot("hush");
} finally { spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]); console.log(...screenClean(dir)); process.exit(0); }
