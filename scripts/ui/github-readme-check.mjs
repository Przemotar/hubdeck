// The public README as GitHub renders it: every image loaded (BROKEN when not) and its shown width, and
// the whole README as %TEMP%/gh-article.png. Run after any README change, before saying it is done (session 50).
//   node scripts/ui/github-readme-check.mjs
import { createRequire } from "node:module";
const require = createRequire(new URL("./package.json", import.meta.url));
const { chromium } = require("playwright-core");
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", headless: true });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
await page.goto("https://github.com/Przemotar/hubdeck", { waitUntil: "load", timeout: 60000 });
const h = await page.evaluate(() => document.documentElement.scrollHeight);
for (let y = 0; y < h; y += 500) { await page.evaluate((v) => scrollTo(0, v), y); await page.waitForTimeout(150); }
await page.waitForTimeout(3000);
const r = await page.evaluate(() => [...document.querySelectorAll("article img")].map((i) => ({ alt: (i.alt || "").slice(0, 50), src: (i.getAttribute("data-canonical-src") || i.src).split("/").pop().slice(0, 40), w: i.naturalWidth, shown: Math.round(i.getBoundingClientRect().width) })));
console.log(r.filter((x) => !/shields|badge/.test(x.src)).map((x) => `${x.w ? "ok  " : "BROKEN"} ${x.shown}px ${x.src} | ${x.alt}`).join("\n"));
await page.locator("article").first().screenshot({ path: (process.env.TEMP || ".") + "/gh-article.png" });

await browser.close();
