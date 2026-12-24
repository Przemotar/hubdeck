// Two builds side by side on hidden copies with the owner's profile, at the same time, so both meet the same load of the PC: the processor of
// each thread and what a key panel and a dial cost the engine. Test copies draw for the window only; nothing goes to the deck.
//   node scripts/ui/two-builds.mjs <folder of build A> <folder of build B> [seconds=20] [profile id]      (each folder holds a hubdeck.exe)
import { spawn, execFile, spawnSync } from "node:child_process"; import fs from "node:fs"; import os from "node:os"; import path from "node:path"; import { fileURLToPath } from "node:url";
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../.."), src = path.join(process.env.APPDATA, "dev.hubdeck.app"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const { screenClean } = await import("./screen.mjs");
const [a, b, seconds = "20", profile] = process.argv.slice(2);
if (!b) { console.log("two folders with a hubdeck.exe each"); process.exit(2); }
const copies = [a, b].map((exe, i) => {
  const dir = path.join(os.tmpdir(), `hubdeck-two-${"ab"[i]}`);
  fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true });
  for (const f of ["profiles", "images", "settings.json", "placements.json", "pet.json"]) if (fs.existsSync(path.join(src, f))) fs.cpSync(path.join(src, f), path.join(dir, f), { recursive: true });
  const s = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
  fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ ...s, onboarded: true, autoSwitch: false, ...(profile ? { active: profile } : {}) }));
  const app = spawn(path.join(exe, "hubdeck.exe"), ["--hidden"], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(9591 + i) }, stdio: "ignore" });
  const log = () => { try { return fs.readFileSync(path.join(dir, "logs", "hubdeck.log"), "utf8"); } catch { return ""; } };
  return { name: "AB"[i], dir, app, log };
});
try {
  for (let i = 0; i < 100 && !copies.every((c) => /compiled ahead/.test(c.log())); i++) await sleep(500);
  await sleep(12000);
  const from = copies.map((c) => c.log().length);
  const cpu = await Promise.all(copies.map((c) => new Promise((done) => execFile(root + "/.venv/Scripts/python.exe", ["-X", "utf8", "-I", "scripts/thread-cpu.py", seconds, "hubdeck.exe", String(c.app.pid)], { cwd: root }, (_, out) => done(out)))));
  copies.forEach((c, i) => {
    const lines = c.log().slice(from[i]).split("\n").filter((l) => /deck: keys/.test(l)), mean = (re) => { const v = lines.map((l) => Number(re.exec(l)?.[1])).filter((n) => n >= 0); return v.reduce((x, y) => x + y, 0) / v.length; };
    const engine = Number(/([\d.]+) %\s+engine/.exec(cpu[i])?.[1]), keys = mean(/of ([\d.]+) drawn/), dial = mean(/dial [\d.]+\/s of ([\d.]+)/);
    console.log(cpu[i].split("\n").slice(1, 7).map((l) => l.trim()).join("; "));
    console.log(`${c.name}: whole ${/([\d.]+) % of one core/.exec(cpu[i])?.[1]} %, engine ${engine} %, main ${/([\d.]+) %\s+main/.exec(cpu[i])?.[1] ?? 0} %; keys ${keys.toFixed(1)}/s (${mean(/drawn \(([\d.]+) ms/).toFixed(1)} ms, painting ${mean(/of it ([\d.]+) painting/).toFixed(1)}), dial ${dial.toFixed(1)}/s (${mean(/dial [^(]*\(([\d.]+) ms/).toFixed(1)} ms); the engine's processor for a key panel and a dial: ${(engine * 10 / ((keys + dial) / 2)).toFixed(2)} ms`);
  });
} finally {
  for (const c of copies) { spawnSync("taskkill", ["/F", "/T", "/PID", String(c.app.pid)]); console.log(...screenClean(c.dir)); }
  await sleep(800);
  for (const c of copies) try { fs.rmSync(c.dir, { recursive: true, force: true, maxRetries: 8, retryDelay: 500 }); } catch {}
  process.exit(0);
}
