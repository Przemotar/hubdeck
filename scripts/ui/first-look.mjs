// The one stop of the window after an install (ROADMAP > Next): the first press of Look and the way back to Deck, each time with a data
// folder that never was, so the graphics card has nothing compiled. Variants are plain CSS over the deck's drawing, or a window built
// anew (`dist:<folder>`: its files are served in place of the program's), so nothing has to be built into the program to try an idea.
//   node scripts/ui/first-look.mjs <hubdeck.exe> <runs> [name=css | name=dist:<folder>] ...      # in turns: every variant, then again
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";
const exe = path.resolve(process.argv[2]), runs = Number(process.argv[3]), variants = [["as it is", ""], ...process.argv.slice(4).map((a) => [a.slice(0, a.indexOf("=")), a.slice(a.indexOf("=") + 1)])];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), real = path.join(process.env.APPDATA ?? "", "dev.hubdeck.app"), got = Object.fromEntries(variants.map(([n]) => [n, []]));
const TYPES = { ".js": "text/javascript", ".css": "text/css", ".html": "text/html" };
let port = 9720, n = 0;
for (let r = 0; r < runs; r++)
  for (const [name, change] of variants) {
    const dir = path.join(os.tmpdir(), `hubdeck-first-${process.pid}-${++n}`);
    fs.mkdirSync(dir, { recursive: true });
    for (const item of ["profiles", "images", "settings.json", "placements.json"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
    const settings = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
    fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ ...settings, autoSwitch: false, onboarded: true }));
    const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(++port) }, stdio: "ignore" });
    let browser, win;
    try {
      for (let i = 0; i < 80 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(300).then(() => null));
      for (let i = 0; i < 60 && !(win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))); i++) await sleep(250);
      win.setDefaultTimeout(8000);
      await win.setViewportSize({ width: 1500, height: 940 });
      const dist = change.startsWith("dist:") ? path.resolve(change.slice(5)) : null;
      if (dist)
        await win.route(/localhost/, (route) => {
          const p = new URL(route.request().url()).pathname, f = path.join(dist, p === "/" ? "index.html" : decodeURIComponent(p)), t = TYPES[path.extname(f)];
          return t && fs.existsSync(f) ? route.fulfill({ body: fs.readFileSync(f), contentType: t }) : route.continue();
        });
      await win.addInitScript((css) => {
        localStorage.setItem("hubdeck.whatsNewSeen", "99.0");
        const m = (window.__m = { gaps: [], last: 0 });
        const tick = (t) => (m.last && m.gaps.push([t, t - m.last]), (m.last = t), requestAnimationFrame(tick));
        requestAnimationFrame(tick);
        if (css) document.addEventListener("DOMContentLoaded", () => { const s = document.createElement("style"); s.textContent = css; document.head.append(s); });
      }, dist ? "" : change);
      await win.reload();
      await win.waitForSelector(".sh-rail");
      await sleep(7000);
      const press = async (place) => {
        const b = await win.locator(`[data-place="${place}"]`).boundingBox(), from = await win.evaluate(() => performance.now());
        await win.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
        await sleep(2200);
        return Math.round(await win.evaluate((from) => Math.max(...window.__m.gaps.filter((g) => g[0] > from).map((g) => g[1])), from));
      };
      got[name].push([await press("look"), await press("deck"), await press("look"), await press("deck")]);
      const [ok, what] = screenClean(dir);
      if (!ok) console.log("ON HIS SCREEN", what);
    } catch (e) {
      got[name].push([`failed: ${e.message.split("\n")[0]}`]);
    } finally {
      await browser?.close().catch(() => {});
      spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
      await sleep(1500);
      try { fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 400 }); } catch { console.log("left behind:", dir); }
    }
  }
console.log("longest stop in ms: first Look, first back to Deck, Look again, Deck again");
for (const [name, all] of Object.entries(got)) console.log(`${name.padEnd(18)} ${all.map((x) => x.join(" / ")).join("   ||   ")}`);
process.exit(0);
