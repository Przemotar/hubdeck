// Who said yes to the weekly report before 0.3.0 is asked once whether it may say more; until then the time on the deck
// and the window's places are not counted. A test copy with his profiles, virtual modules, off screen; nothing is sent
// (its last report is today's).
//   node scripts/ui/insights-wider.mjs [path to hubdeck.exe]
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-insights-wider");
const real = path.join(process.env.APPDATA, "dev.hubdeck.app");
const shots = path.join(root, "logs", "insights-wider");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, shots]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
for (const item of ["profiles", "images", "settings.json", "placements.json", "nudges.json", "usage.json"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const day = new Date(Date.now() - new Date().getTimezoneOffset() * 60000).toISOString().slice(0, 10);
fs.writeFileSync(path.join(dir, "insights.json"), JSON.stringify({ asked: true, askedOn: day, on: true, install: "7d1f3b1c-0000-4000-8000-00000000000d", since: day, sent: day, counts: {}, forget: [] }));
const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9498", HUBDECK_INSIGHTS_URL: "http://127.0.0.1:9" }, stdio: "ignore" });
let browser;
try {
  for (let i = 0; i < 60 && !browser; i++) (await sleep(500), (browser = await chromium.connectOverCDP("http://127.0.0.1:9498").catch(() => undefined)));
  const win = browser.contexts()[0].pages()[0];
  win.setDefaultTimeout(8000);
  await win.waitForSelector(".sh-rail");
  await sleep(3000);
  for (let i = 0; i < 3 && (await win.locator(".sheet-backdrop, .confirm-backdrop, .wn").count()); i++) (await win.keyboard.press("Escape"), await sleep(500));
  const report = () => win.evaluate(() => window.__TAURI_INTERNALS__.invoke("insights_report", { asked: false }));
  const open = async (place) => (await win.locator(`[data-place="${place}"]`).click(), await sleep(400));
  const see = win.getByRole("button", { name: /^(See what is sent|Zobacz, co wysyła)$/ });
  check("the question is there", await see.isVisible());
  await open("look");
  await open("deck");
  await sleep(2500);
  const old = await report();
  check("before the answer nothing new is counted", !("places" in old) && Object.values(old.actions).every((a) => !("minutes" in a)));
  // no first, then the other way round in Settings
  await win.getByRole("button", { name: /^(Keep it as it was|Zostaw, jak było)$/ }).click();
  await sleep(500);
  check("a no is kept", !(await see.isVisible()) && !(await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("insights_get"))).wider);
  await open("settings");
  await win.locator(".settings-nav-item").last().click();
  await win.getByRole("button", { name: /^(Let the report say|Pozwól raportowi)/ }).click();
  await sleep(500);
  await win.screenshot({ path: path.join(shots, "question.png") });
  await win.getByRole("button", { name: /^(Yes, that is all right|Tak, zgadzam się)$/ }).click();
  await sleep(700);
  check("nothing left to ask in Settings", (await win.getByRole("button", { name: /^(Let the report say|Pozwól raportowi)/ }).count()) === 0);
  await open("look");
  await open("deck");
  await sleep(33000);
  const now = await report();
  const lit = Object.values(now.actions).filter((a) => a.minutes > 0).length, dial = Object.entries(now.actions).filter(([, a]) => a.dialMinutes > 0).map(([k]) => k);
  check("after the yes both are", now.places?.look === 1 && now.places.deck === 1 && !now.places.settings && lit > 0 && dial.length === 1, `${JSON.stringify(now.places)}, ${lit} kinds of action on the keys, ${dial} on the dial`);
  const asks = await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("insights_get"));
  check("it is not asked again", asks.wider && !asks.askWider && asks.on);
} catch (e) {
  check("the walk went to its end", false, e.message.split("\n")[0]);
} finally {
  await browser?.close().catch(() => {});
  app.kill();
}
await sleep(800);
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exit(results.every(Boolean) ? 0 : 1);
