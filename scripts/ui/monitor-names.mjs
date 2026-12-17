// The monitors are asked for their own names only when an action with a "Monitor" field is open (#21:
// the question is slow on some monitors). In the browser demo, headless: the window opens and nothing
// has asked; a knob with Monitor brightness is picked and its list shows the names.
//   cd app && pnpm vite --port 1471     # then
//   node scripts/ui/monitor-names.mjs [http://localhost:1471/]
import { chromium } from "playwright-core";

const base = process.argv[2] ?? "http://localhost:1471/";
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", headless: true });
const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  await page.goto(`${base}?demo`);
  await page.waitForTimeout(3000);
  const all = () => page.evaluate(() => (window.__demoCalls ?? []).length);
  const names = () => page.evaluate(() => (window.__demoCalls ?? []).filter((a) => a === "names_list").length);
  check("the questions are written down", (await all()) > 5, String(await all()));
  check("nobody asked for names when the window opened", (await names()) === 0, String(await names()));
  let field = null;
  for (const b of await page.$$("button, [role=button], g[tabindex]")) {
    const label = `${(await b.getAttribute("aria-label")) ?? ""} ${(await b.textContent()) ?? ""}`;
    if (!/knob|brightness/i.test(label)) continue;
    await b.click({ timeout: 1000 }).catch(() => {});
    await page.waitForTimeout(400);
    if ((field = await page.$("#param-monitor"))) break;
  }
  check("a control with a Monitor field is open", !!field);
  await page.waitForTimeout(500);
  const options = field ? await page.$$eval("#param-monitor option", (o) => o.map((x) => x.textContent)) : [];
  check("the monitor's name stands beside its number", options.includes("Monitor 1: DELL U2723QE") && options.includes("Monitor 2"), options.join(" | "));
  check("asked once, when the action opened", (await names()) === 1, String(await names()));
} finally {
  await browser.close();
}
process.exit(results.every(Boolean) ? 0 : 1);
