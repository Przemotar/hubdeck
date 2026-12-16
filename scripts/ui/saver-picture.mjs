// The screensaver of the user's own picture in the browser demo: its tile beside the scenes, a plus until a
// picture is picked. Headless. Screenshots in logs/saver-picture/.
//   cd app && pnpm exec vite --port 1499    # then, from the root:
//   node scripts/ui/saver-picture.mjs [http://localhost:1499]
import { chromium } from "playwright-core";
import fs from "node:fs";
import path from "node:path";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const url = process.argv[2] ?? "http://localhost:1499";
const shots = path.join(root, "logs", "saver-picture");
fs.mkdirSync(shots, { recursive: true });
let bad = 0;
const check = (name, ok, detail = "") => {
  if (!ok) bad++;
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`);
};
const browser = await chromium.launch({ channel: "chrome", headless: true });
const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
await page.goto(`${url}/?demo`, { waitUntil: "load" });
await page.waitForTimeout(1500);
await page.getByRole("button", { name: /Screensaver/ }).first().click();
const tile = page.locator(".saver-tiles .dl-tile", { hasText: "Your picture" });
await tile.waitFor({ timeout: 8000 });
await page.waitForTimeout(600);
const [own, scene] = [await tile.locator(".dl-thumb").boundingBox(), await page.locator(".saver-tiles .dl-tile .dl-thumb").nth(1).boundingBox()];
check("the tile is as big as the scenes'", Math.abs(own.width - scene.width) < 1 && Math.abs(own.height - scene.height) < 1, `${own.width}x${own.height} and ${scene.width}x${scene.height}`);
await tile.scrollIntoViewIfNeeded();
await page.screenshot({ path: path.join(shots, "1-tile.png") });
check("no errors in the page", errors.length === 0, errors.join("; "));
await browser.close();
process.exit(bad ? 1 : 0);
