// The author's card (Letter.tsx) in the browser demo (`pnpm dev` in app/): it comes when due and only then, sends, keeps the text
// when sending fails or the card is closed. Pictures in the folder given.  node scripts/ui/letter.mjs [out-dir]
import { chromium } from "playwright-core";
import fs from "node:fs"; import path from "node:path"; import os from "node:os";
const find = (d) => { for (const e of fs.readdirSync(d, { withFileTypes: true })) { const p = path.join(d, e.name); if (e.isDirectory()) { const f = find(p); if (f) return f; } else if (/^(chrome-headless-shell|headless_shell)\.exe$/.test(e.name)) return p; } };
const out = process.argv[2] ?? path.join(os.tmpdir(), "hubdeck-letter");
fs.mkdirSync(out, { recursive: true });
const b = await chromium.launch({ executablePath: find(path.join(os.homedir(), "AppData/Local/ms-playwright")) });
const run = async (name, w, h, scheme, lang, q, f) => {
  const c = await b.newContext({ viewport: { width: w, height: h }, colorScheme: scheme, locale: lang });
  const p = await c.newPage(); p.on("pageerror", (e) => console.log(name, "page error", e.message));
  await p.goto("http://localhost:1460/?demo=everyday" + q); await p.waitForSelector(".deck-area");
  await f(p, (n) => p.screenshot({ path: `${out}/${name}-${n}.png` })); await c.close();
};
const by = async (p) => { await p.waitForSelector(".letter", { timeout: 24000 }); await p.waitForTimeout(2400); };
await Promise.all([
  run("dark", 1280, 820, "dark", "en", "&letter=due", async (p, s) => {
    await by(p); await s("1"); await p.locator(".letter-go").click(); await p.locator(".letter textarea").fill("Please add a way to group my knobs."); await p.locator(".letter-chip").first().click(); await s("2");
    await p.locator(".letter-go").click(); await p.waitForTimeout(700); await s("3"); await p.keyboard.press("Escape"); await p.waitForTimeout(200); console.log("Esc closes:", !(await p.locator(".letter").count())); }),
  run("light", 1280, 820, "light", "en", "&letter=due&theme=light", async (p, s) => { await by(p); await s("1"); }),
  run("pl", 1000, 640, "dark", "pl", "&letter=due&lang=pl", async (p, s) => { await by(p); await s("1"); }),
  run("fail", 1280, 820, "dark", "en", "&letter=fail", async (p, s) => { await p.evaluate(() => window.dispatchEvent(new Event("hubdeck:letter"))); await p.locator(".letter textarea").fill("Hello"); await p.locator(".letter-go").click(); await p.waitForTimeout(500); await s("1"); const kept = await p.locator(".letter textarea").inputValue(); await p.locator(".letter-x").click(); await p.evaluate(() => window.dispatchEvent(new Event("hubdeck:letter"))); console.log("text kept after a failure and after closing:", kept === "Hello" && (await p.locator(".letter textarea").inputValue()) === "Hello"); }),
  run("no", 1280, 820, "dark", "en", "", async (p) => { await p.waitForTimeout(23000); console.log("not due, not shown:", !(await p.locator(".letter").count())); }),
]);
await b.close();
