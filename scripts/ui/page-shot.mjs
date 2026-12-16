// Screenshot a page (URL or local file) at desktop and phone width, fold and full page, headless Edge;
// scrolls first so lazy images load. Prints the height and any horizontal overflow (session 50).
//   node scripts/ui/page-shot.mjs <url-or-file> <out-prefix>
import { createRequire } from "node:module";
import path from "node:path";
import { pathToFileURL } from "node:url";
import fs from "node:fs";
const require = createRequire(new URL("./package.json", import.meta.url));
const { chromium } = require("playwright-core");

const [target, prefix] = process.argv.slice(2);
const url = /^https?:/.test(target) ? target : pathToFileURL(path.resolve(target)).href;
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", headless: true });
for (const [name, vp, mobile] of [["desktop", { width: 1440, height: 900 }, false], ["phone", { width: 390, height: 844 }, true]]) {
  const ctx = await browser.newContext({ viewport: vp, deviceScaleFactor: mobile ? 2 : 1, isMobile: mobile, colorScheme: "dark" });
  const page = await ctx.newPage();
  await page.goto(url, { waitUntil: "networkidle", timeout: 60000 }).catch(() => {});
  await page.waitForTimeout(1500);
  await page.screenshot({ path: `${prefix}-${name}-fold.png` });
  // lazy images load only when scrolled into view
  const total = await page.evaluate(() => document.documentElement.scrollHeight);
  for (let y = 0; y < total; y += 600) { await page.evaluate((v) => window.scrollTo(0, v), y); await page.waitForTimeout(120); }
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.waitForTimeout(1200);
  await page.screenshot({ path: `${prefix}-${name}-full.png`, fullPage: true });
  const h = await page.evaluate(() => document.documentElement.scrollHeight);
  const over = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  console.log(name, "height", h, "horizontal overflow", over);
  await ctx.close();
}
await browser.close();
