// What the program holds a while after its start, and after somebody opens the scenes: on hidden copies with his profiles and virtual
// modules, one after another.   node scripts/ui/memory-start.mjs <name>=<hubdeck.exe> ...
import { chromium } from "playwright-core";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), real = path.join(process.env.APPDATA ?? "", "dev.hubdeck.app");
const mb = (pid) => execFileSync("powershell", ["-NoProfile", "-c", `$p = Get-Process -Id ${pid}; "$([math]::Round($p.PrivateMemorySize64/1MB)) private, $([math]::Round($p.WorkingSet64/1MB)) in memory"`]).toString().trim();
let port = 9790, n = 0;
for (const a of process.argv.slice(2)) {
  const name = a.slice(0, a.indexOf("=")), exe = path.resolve(a.slice(a.indexOf("=") + 1)), dir = path.join(os.tmpdir(), `hubdeck-mem-${process.pid}-${++n}`);
  fs.mkdirSync(dir, { recursive: true });
  for (const item of ["profiles", "images", "settings.json", "placements.json"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
  const settings = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
  fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ ...settings, autoSwitch: false, onboarded: true }));
  const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(++port), HUBDECK_VIRTUAL_MODULES: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3" }, stdio: "ignore" });
  let browser;
  try {
    await sleep(45000);
    const start = mb(app.pid);
    for (let i = 0; i < 40 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(300).then(() => null));
    const win = browser.contexts()[0].pages().find((p) => /localhost/.test(p.url()));
    await win.evaluate(() => (localStorage.setItem("hubdeck.whatsNewSeen", "99.0"), 0));
    await win.reload();
    await win.waitForSelector(".sh-rail", { timeout: 40000 });
    await win.locator('[data-place="look"]').click({ timeout: 20000 });
    await sleep(25000);
    console.log(`${name}: 45 s after the start ${start} MB; with the scenes open ${mb(app.pid)} MB`);
  } catch (e) {
    console.log(`${name}: failed: ${e.message.split("\n")[0]}`);
  } finally {
    await browser?.close().catch(() => {});
    spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
    const logs = path.join(dir, "logs"), text = fs.existsSync(logs) ? fs.readdirSync(logs).map((f) => fs.readFileSync(path.join(logs, f), "utf8")).join("\n") : "";
    console.log(text.split("\n").filter((l) => /living deck: .*(compiled|ready|picked)/.test(l)).map((l) => `   ${l.slice(12, 21)} ${l.split("] ").pop()}`).join("\n"));
    console.log("  ", screenClean(dir)[1]);
  }
}
process.exit(0);
