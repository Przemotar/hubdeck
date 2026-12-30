// The gate's soak profile (a GIF on every key, Mochi on the dial) on hidden copies of several builds at the same time: which build, and
// which thread of it, takes more. Same load of the PC for all; the order of starting matters a little, so run it both ways.
//   node scripts/ui/soak-builds.mjs <seconds> <name=hubdeck.exe> <name=hubdeck.exe> ...
import { execFile, spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { screenClean } from "./screen.mjs";
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../.."), src = path.join(process.env.APPDATA, "dev.hubdeck.app"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const [seconds, ...builds] = process.argv.slice(2);
const gifs = [...new Set(fs.readdirSync(path.join(src, "profiles")).filter((f) => f.endsWith(".json")).flatMap((f) => Object.values(JSON.parse(fs.readFileSync(path.join(src, "profiles", f), "utf8")).controls ?? {}).map((b) => b.look?.image ?? "").filter((i) => /\.gif$/i.test(i))))];
const controls = { dial: { action: "core.pet", params: { name: "Mochi", press: "pet" }, look: { label: "Mochi" } } };
for (let i = 0; i < 15; i++) controls[`keys.${i}`] = { action: "", look: { label: "", image: gifs[i % gifs.length], fit: "fill" } };
const copies = builds.map((b, i) => {
  const [name, exe] = b.split("="), dir = path.join(os.tmpdir(), `hubdeck-soak-${i}`);
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
  fs.cpSync(path.join(src, "images"), path.join(dir, "images"), { recursive: true });
  fs.writeFileSync(path.join(dir, "profiles", "soak.json"), JSON.stringify({ id: "soak", name: "Soak", apps: [], controls }));
  const s = JSON.parse(fs.readFileSync(path.join(src, "settings.json"), "utf8"));
  fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ ...s, onboarded: true, autoSwitch: false, active: "soak", fallback: "soak", drafts: [], profilesDir: undefined }));
  return { name, dir, app: spawn(path.resolve(exe), ["--hidden"], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(9581 + i) }, stdio: "ignore" }) };
});
try {
  await sleep(25000);
  const out = await Promise.all(copies.map((c) => new Promise((done) => execFile(path.join(root, ".venv/Scripts/python.exe"), ["-X", "utf8", "-I", path.join(root, "scripts/thread-cpu.py"), seconds, "hubdeck.exe", String(c.app.pid)], (_, o) => done(o)))));
  copies.forEach((c, i) => {
    const last = fs.readFileSync(path.join(c.dir, "logs", "hubdeck.log"), "utf8").split("\n").filter((l) => l.includes("deck: keys")).at(-1) ?? "";
    console.log(`${c.name.padEnd(10)} ${out[i].split("\n").slice(0, 8).map((l) => l.trim().replace(/^pid \d+: /, "")).join(" | ")}\n           ${last.replace(/^.*deck: /, "").slice(0, 190)}`);
  });
} finally {
  for (const c of copies) spawnSync("taskkill", ["/F", "/T", "/PID", String(c.app.pid)]);
  console.log(copies.every((c) => screenClean(c.dir)[0]) ? "nothing on the screen" : "SOMETHING CAME UP ON THE SCREEN");
  await sleep(800);
  for (const c of copies) try { fs.rmSync(c.dir, { recursive: true, force: true, maxRetries: 8, retryDelay: 500 }); } catch {}
}
process.exit(0);
