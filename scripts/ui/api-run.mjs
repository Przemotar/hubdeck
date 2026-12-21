// Settings > Plugins > "Let other programs run your controls and actions" (PR #40) on a test copy with his profiles
// and virtual modules (the window off screen): off in his settings, a `run` refused with 403 while it is off, taken once
// it is on, refused again at once when it is off. Only the page action is run: nothing outside the test copy changes.
// Dark and light, two window sizes, nothing cut. Screenshots in logs/api-run/.
//   node scripts/ui/api-run.mjs [path to hubdeck.exe]
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { clipped } from "./clipped.mjs";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-api-run");
const real = path.join(process.env.APPDATA, "dev.hubdeck.app");
const shots = path.join(root, "logs", "api-run");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
fs.mkdirSync(dir, { recursive: true });
fs.rmSync(shots, { recursive: true, force: true });
fs.mkdirSync(shots, { recursive: true });
for (const item of ["profiles", "images", "settings.json", "placements.json", "nudges.json"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const MODULES = "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3,faders@6.1.1.3,rollers@6.3.3";
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9497", HUBDECK_VIRTUAL_MODULES: MODULES }, stdio: "ignore" });
for (let i = 0; i < 60 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
await sleep(1500);
const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
const api = (method, route, body) => {
  const token = fs.readFileSync(path.join(dir, "api-token"), "utf8").trim();
  const port = fs.readFileSync(path.join(dir, "api-http-port"), "utf8").trim();
  return fetch(`http://127.0.0.1:${port}/api/${route}`, { method, headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" }, body: body ? JSON.stringify(body) : undefined }).then(async (r) => ({ status: r.status, body: await r.json().catch(() => null) }));
};
let browser;
try {
  browser = await chromium.connectOverCDP("http://127.0.0.1:9497");
  let win;
  for (let i = 0; i < 40 && !win; i++) {
    win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
    if (!win) await sleep(500);
  }
  let errors = 0;
  win.on("pageerror", (e) => (errors++, console.log("page error:", e.message)));
  await win.setViewportSize({ width: 1606, height: 1000 });
  await sleep(3000);
  for (const name of [/^Not now$/, /^Got it$/, /^Skip/, /^Close$/]) {
    const b = win.getByRole("button", { name }).first();
    if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
  }
  await win.getByRole("button", { name: /^(Settings|Ustawienia)$/ }).first().click();
  await win.locator(".settings-nav-item", { hasText: /^(Plugins|Wtyczki)$/ }).click();
  const box = win.locator("label.check", { hasText: /Let other programs run|Pozwól innym programom/ }).locator("input");
  await box.waitFor({ timeout: 10000 });
  await box.scrollIntoViewIfNeeded();
  const run = (body) => api("POST", "run", body);
  const page = { action: "core.page", params: { page: "" } };
  check("off in his settings", !(await box.isChecked()));
  const off = await run(page);
  check("refused while off, the answer names the switch", off.status === 403 && /Let other programs/.test(off.body?.error ?? ""), `${off.status}`);
  await box.click();
  await sleep(500);
  const on = await run(page);
  check("taken once it is on", on.status === 200 && (await box.isChecked()), `${on.status}`);
  check("an unknown action is 404", (await run({ action: "core.nothing" })).status === 404);
  const state = await api("GET", "state");
  check("the state says it is on", state.body?.apiRun === true);
  for (const [w, h] of [[1606, 1000], [1100, 720]])
    for (const theme of ["dark", "light"]) {
      await win.setViewportSize({ width: w, height: h });
      await win.evaluate((t) => (document.documentElement.dataset.theme = t), theme);
      await box.scrollIntoViewIfNeeded();
      await sleep(400);
      const cut = (await clipped(win)).filter((x) => x.text);
      check(`nothing cut, ${w}x${h} ${theme}`, !cut.length, cut.map((x) => x.text).join(" | "));
      await win.screenshot({ path: path.join(shots, `${w}-${theme}.png`) });
    }
  await box.click();
  await sleep(500);
  check("refused again once it is off", (await run(page)).status === 403);
  check("no error in the page", errors === 0, `${errors}`);
} finally {
  await browser?.close().catch(() => {});
  app.kill();
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(2500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
const log = fs
  .readdirSync(path.join(dir, "logs"))
  .filter((f) => f.endsWith(".log"))
  .flatMap((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8").split("\n"))
  .filter((l) => / ERROR /.test(l));
check("no ERROR in the copy's log", log.length === 0, log.slice(0, 3).join(" | "));
console.log(`${results.filter(Boolean).length}/${results.length}`);
process.exit(results.every(Boolean) ? 0 : 1);
