// The window's own pictures in What's new, from the browser demo (vite on :1460): the look in light and dark, the deck, a wish typed, the
// first start. The webp files (1120 x 700, PIL, quality 80) go to app/public/whatsnew.
//   node scripts/ui/wn-pictures.mjs <out-dir> [en,ja]
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const out = process.argv[2], langs = (process.argv[3] ?? "en,ja").split(","), WISH = { en: "calmer", ja: "落ち着いた", pl: "spokojniej" };
fs.mkdirSync(out, { recursive: true });
const b = await chromium.launch({ channel: "chrome", headless: true });
for (const lang of langs) {
  const open = async (query, theme) => {
    const c = await b.newContext({ viewport: { width: 1280, height: 800 } }), p = await c.newPage();
    await p.addInitScript(([l, th]) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", th)), [lang, theme]);
    await p.goto(`http://localhost:1460/?demo=${query}&lang=${lang}&version=1.0.0`);
    await p.waitForTimeout(1200);
    await p.locator(".wn-x").click({ timeout: 1500 }).catch(() => {});
    if (query !== "welcome") {
      await p.locator(".sh-profile").click();
      await p.locator(".sh-profiles .prow", { hasText: "Everyday desk" }).first().locator(".prow-main").click();
      await p.waitForTimeout(500);
      await p.keyboard.press("Escape");
    }
    return p;
  };
  const shot = async (p, name) => (await p.mouse.move(0, 0), await p.waitForTimeout(900), await p.evaluate(() => [...document.querySelectorAll("button")].filter((x) => /\(dev\)/.test(x.textContent)).forEach((x) => (x.style.display = "none"))), await p.screenshot({ path: path.join(out, `${name}-${lang}.png`) }));
  for (const [name, theme] of [["look", "dark"], ["light", "light"]]) {
    const p = await open("everyday", theme);
    await p.locator('[data-place="look"]').click();
    await shot(p, name);
    await p.context().close();
  }
  const p = await open("everyday", "dark");
  await shot(p, "deck");
  await p.locator(".change-panel input").first().fill(WISH[lang]);
  await shot(p, "panel");
  await p.context().close();
  const q = await open("welcome", "dark");
  await q.locator(".tour-desk-actions .primary").click();
  await q.locator(".tour-stop > .tour-big").click({ timeout: 20000 });
  await shot(q, "start");
  await q.context().close();
}
await b.close();
