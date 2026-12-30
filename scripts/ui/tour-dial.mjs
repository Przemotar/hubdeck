// The guide's step about the dial in the browser demo (vite on :1460): what its round screen shows at rest. Every choice can be picked, one at
// a time, no word is cut, and the step goes on.
//   node scripts/ui/tour-dial.mjs [out-dir]
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { clipped } from "./clipped.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const out = process.argv[2] ?? path.join(os.tmpdir(), "hubdeck-tour-dial");
fs.mkdirSync(out, { recursive: true });
const b = await chromium.launch({ channel: "chrome", headless: true });
let bad = 0;
await Promise.all([["pl", "dark", 960, 760], ["en", "light", 1440, 900], ["ja", "dark", 1280, 820]].map(async ([lang, theme, width, height]) => {
  const p = await b.newPage({ viewport: { width, height } }), errors = [], check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${lang}: ${what}${more ? `: ${more}` : ""}`));
  p.on("pageerror", (e) => errors.push(e.message));
  await p.addInitScript(([l, th]) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", th)), [lang, theme]);
  await p.goto(`http://localhost:1460/?demo=everyday&panel=tour&lang=${lang}`);
  await p.locator(".tour-big").click();
  for (let i = 0; i < 6 && !(await p.locator(".tour-choice").count()); i++) (await p.locator(".tour-stop > .tool").first().click().catch(() => {}), await p.waitForTimeout(300), (await p.locator(".tour-choice").count()) || (await p.locator(".tour-big").click({ timeout: 700 }).catch(() => {})), await p.waitForTimeout(300));
  const choices = p.locator(".tour-choice"), n = await choices.count();
  check("the step has its choices", n === 3, String(n));
  for (let i = 0; i < n; i++) {
    await choices.nth(i).click();
    await p.waitForTimeout(250);
    check(`choice ${i + 1} is the one picked`, (await p.locator(".tour-choice.is-on").count()) === 1 && (await choices.nth(i).evaluate((e) => e.classList.contains("is-on"))), await choices.nth(i).innerText());
  }
  const cut = await clipped(p);
  check("no word is cut", !cut.length, cut.map((x) => x.text).join(" | "));
  await p.screenshot({ path: path.join(out, `${lang}.png`) });
  await p.locator(".tour-big").click();
  await p.waitForTimeout(500);
  check("it goes on", !(await choices.count()));
  check("no errors in the page", !errors.length, errors[0]);
  await p.close();
}));
await b.close();
process.exit(bad ? 1 : 0);
