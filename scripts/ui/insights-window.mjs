// The question about the weekly usage report, its preview and the switch in Settings, in the browser
// demo (headless): a yes is only possible beside the report, and nothing sticks out of the window.
//   node scripts/ui/insights-window.mjs [folder for pictures]     # needs the Vite server (cd app && pnpm dev)
import { chromium } from "playwright-core";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const base = process.env.HUBDECK_URL || "http://localhost:1460/";
const shots = process.argv[2];
function findChromium() {
  const cache = path.join(os.homedir(), process.platform === "win32" ? "AppData/Local/ms-playwright" : process.platform === "darwin" ? "Library/Caches/ms-playwright" : ".cache/ms-playwright");
  for (const dir of fs.existsSync(cache) ? fs.readdirSync(cache).filter((d) => d.startsWith("chromium")).sort().reverse() : []) {
    const stack = [path.join(cache, dir)];
    while (stack.length) {
      const d = stack.pop();
      for (const e of fs.readdirSync(d, { withFileTypes: true })) {
        const p = path.join(d, e.name);
        if (e.isDirectory() && !p.includes(".app/Contents/Frameworks")) stack.push(p);
        else if (/^(chrome-headless-shell|chrome|Chromium|headless_shell)(\.exe)?$/.test(e.name)) return p;
      }
    }
  }
}
let failed = 0;
const check = (what, ok, note = "") => (ok || failed++, console.log(`${ok ? "ok  " : "FAIL"} ${what}${note ? ` (${note})` : ""}`));
const browser = await chromium.launch({ executablePath: findChromium() });
const shot = async (page, name) => shots && (fs.mkdirSync(shots, { recursive: true }), await page.screenshot({ path: path.join(shots, `${name}.png`) }));
try {
  for (const [lang, w, h, theme] of [["en", 1280, 800, "dark"], ["pl", 1100, 700, "light"]]) {
    const page = await browser.newPage({ viewport: { width: w, height: h }, colorScheme: theme });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(([l, th]) => (localStorage.setItem("lang", l), localStorage.setItem("hubdeck.lang", l), localStorage.setItem("theme", th)), [lang, theme]);
    await page.goto(`${base}?demo&insights=ask&lang=${lang}&theme=${theme}`);
    await page.locator(".dk-ctl").first().waitFor();
    await page.waitForTimeout(600);
    const banner = page.locator(".ask-card");
    check(`${lang}: the question is there`, await banner.isVisible());
    const text = await banner.innerText();
    check(`${lang}: what is sent and what never is stand beside the yes and the no`, (await banner.locator(".ask-what li").count()) === 2 && (await banner.locator(".ask-row button").count()) === 2, text.replace(/\s+/g, " ").slice(0, 60));
    check(`${lang}: the whole card is in the window`, await banner.evaluate((e) => e.getBoundingClientRect().bottom <= innerHeight && e.scrollWidth <= e.clientWidth));
    await shot(page, `${lang}-1-question`);
    await banner.locator(".link-btn").click();
    const dialog = page.locator(".confirm.insights");
    await dialog.waitFor();
    await page.waitForTimeout(300);
    check(`${lang}: seven rows and what is never sent`, (await dialog.locator(".insights-rows > div").count()) === 7 && (await dialog.locator(".insights-never").isVisible()));
    const box = await dialog.boundingBox();
    check(`${lang}: the dialog fits the window`, box.y >= 0 && box.y + box.height <= h && (await dialog.evaluate((e) => e.scrollWidth <= e.clientWidth)), `${Math.round(box.width)} x ${Math.round(box.height)}`);
    await shot(page, `${lang}-2-report`);
    await dialog.locator("summary").click();
    check(`${lang}: the exact report`, (await dialog.locator("pre").innerText()).includes('"install"'));
    const foot = await dialog.locator(".confirm-foot").boundingBox();
    await page.waitForTimeout(150);
    const exact = await dialog.locator("pre").boundingBox();
    check(`${lang}: the answer stays in view with it open, and the report stands whole above it`, foot.y + foot.height <= h && exact.y > 0 && exact.y + exact.height <= foot.y + 1, `report ${Math.round(exact.y)} to ${Math.round(exact.y + exact.height)}, the answer ${Math.round(foot.y)} to ${Math.round(foot.y + foot.height)} of ${h}`);
    await shot(page, `${lang}-3-exact`);
    await page.keyboard.press("Escape");
    check(`${lang}: Escape closes it, the question stays`, (await dialog.count()) === 0 && (await banner.isVisible()));
    await banner.locator(".ask-row .primary").click();
    check(`${lang}: one press says yes, and thanks`, (await page.locator(".ask-done").isVisible()) && (await page.evaluate(() => window.__demoCalls.filter((c) => c === "insights_set").length)) === 1);
    check(`${lang}: no errors in the page`, errors.length === 0, errors[0]);
    await page.close();
  }
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  await page.goto(`${base}?demo`);
  await page.locator(".dk-ctl").first().waitFor();
  await page.waitForTimeout(600);
  check("a build without a server asks nothing", !(await page.getByText("Help improve HubDeck").count()));
} finally {
  await browser.close();
}
console.log(failed ? `${failed} failed` : "all ok");
process.exit(failed ? 1 : 0);
