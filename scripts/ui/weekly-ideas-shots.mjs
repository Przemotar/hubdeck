import { createRequire } from "node:module";
import path from "node:path";
import fs from "node:fs";
import { pathToFileURL } from "node:url";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const [dir, out] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", headless: true, args: ["--disable-gpu"] });
const url = pathToFileURL(path.resolve(dir, "index.html")).href;
await Promise.all([["desktop", 1440, 900, "light"], ["phone", 390, 844, "dark"]].map(async ([name, width, height, colorScheme]) => {
  const page = await (await browser.newContext({ viewport: { width, height }, colorScheme })).newPage();
  page.on("pageerror", (e) => console.log(name, "ERROR", e.message));
  await page.goto(url, { waitUntil: "load" });
  await page.screenshot({ path: `${out}/${name}-top.png` });
  const ids = await page.evaluate(() => IDEAS.map((o) => o.id));
  for (const id of ids) {
    await page.evaluate((q) => document.getElementById(q).scrollIntoView(), id);
    for (const [n, wait] of [["a", 2600], ["b", 2600]]) { await page.waitForTimeout(wait); await page.screenshot({ path: `${out}/${name}-${id}-${n}.png` }); }
  }
  console.log(name, "overflow", await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), "said", await page.evaluate(() => [...document.querySelectorAll(".say")].map((e) => e.textContent)));
}));
await browser.close();
