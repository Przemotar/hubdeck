// A new page copied from another one (#20) in the browser demo: "+", the list beside the name, the copied
// name, Create (all of it inside the bar, at two widths); the page shows the keys. Headless, nothing on the
// screen. Screenshots in logs/page-copy/.
//   cd app && pnpm exec vite --port 1499    # then, from the root:
//   node scripts/ui/page-copy.mjs [http://localhost:1499]
import { chromium } from "playwright-core";
import fs from "node:fs";
import path from "node:path";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const url = process.argv[2] ?? "http://localhost:1499";
const shots = path.join(root, "logs", "page-copy");
fs.mkdirSync(shots, { recursive: true });
let bad = 0;
const check = (name, ok, detail = "") => {
  if (!ok) bad++;
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`);
};
const browser = await chromium.launch({ channel: "chrome", headless: true });
for (const [theme, width] of [["light", 1440], ["dark", 1100]]) {
  const page = await browser.newPage({ viewport: { width, height: 900 }, colorScheme: theme, deviceScaleFactor: 1 });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(`${url}/?demo`, { waitUntil: "load" });
  await page.waitForSelector(".page-bar", { timeout: 20000 });
  await page.waitForTimeout(1200);
  const tabs = () => page.locator(".page-bar .seg .tab").allInnerTexts();
  const before = await tabs();
  await page.locator(".page-bar .icon-only").click();
  const select = page.locator(".page-from");
  await select.waitFor();
  await page.screenshot({ path: path.join(shots, `${theme}-1-new.png`) });
  const bar = await page.locator(".page-bar").boundingBox();
  const button = await page.locator(".page-new button[type=submit]").boundingBox();
  // the bar fades its last 28 px out
  check(`${theme}: Create is inside the bar`, button.x + button.width <= bar.x + bar.width - 26, `${Math.round(button.x + button.width)} of ${Math.round(bar.x + bar.width)}`);
  const options = await select.locator("option").allInnerTexts();
  check(`${theme}: the list offers other profiles' pages`, options.length > 2, options.slice(0, 5).join(" | "));
  await select.selectOption({ index: 2 });
  check(`${theme}: the copy takes the page's name`, (await page.locator(".page-new .tab-input").inputValue()).length > 0, await page.locator(".page-new .tab-input").inputValue());
  await page.screenshot({ path: path.join(shots, `${theme}-2-picked.png`) });
  await page.locator(".page-new button[type=submit]").click();
  await page.waitForTimeout(700);
  const after = await tabs();
  check(`${theme}: one page more, shown`, after.length === before.length + 1, after.join(" | "));
  await page.screenshot({ path: path.join(shots, `${theme}-3-made.png`) });
  // a new page with no name typed: leaving the form makes none
  await page.locator(".page-bar .icon-only").click();
  await page.locator(".page-new .tab-input").press("Escape");
  check(`${theme}: Escape leaves it`, (await tabs()).length === after.length && (await page.locator(".page-new").count()) === 0);
  check(`${theme}: no errors in the page`, errors.length === 0, errors.join("; "));
  await page.close();
}
await browser.close();
process.exit(bad ? 1 : 0);
