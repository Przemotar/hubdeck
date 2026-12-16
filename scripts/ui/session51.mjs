// What session 51 added, on a test copy with an empty data folder (virtual modules, its window off screen,
// never the focus): the user's own GIF as the screensaver plays across the keys and a press ends it; a page is
// copied from another profile's page in the window; a clock shows another time zone and a second one; a fader
// between two values stays still. Screenshots and key pictures in logs/session51/.
//   node scripts/ui/session51.mjs [path to hubdeck.exe]    # default: the test build
import { chromium } from "playwright-core";
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-session51");
const shots = path.join(root, "logs", "session51");
const PORT = 9493;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (name, ok, detail) => {
  results.push(!!ok);
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`);
};
for (const d of [dir, shots]) {
  fs.rmSync(d, { recursive: true, force: true });
  fs.mkdirSync(d, { recursive: true });
}
fs.mkdirSync(path.join(dir, "images"));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ autoSwitch: false, language: "en" }));
// a GIF of ten clearly different frames: a white bar walking over blue
const py = path.join(root, process.platform === "win32" ? ".venv/Scripts/python.exe" : ".venv/bin/python");
execFileSync(py, ["-I", "-c", `
from PIL import Image, ImageDraw
import sys
f=[]
for i in range(10):
    im=Image.new("RGB",(480,272),(20,40,160)); ImageDraw.Draw(im).rectangle((i*48,0,i*48+47,271),fill=(255,255,255)); f.append(im)
f[0].save(sys.argv[1],save_all=True,append_images=f[1:],duration=200,loop=0)`, path.join(dir, "images", "walk51.gif")]);

const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
let browser;
const errors = [];
try {
  for (let i = 0; i < 60 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
  await sleep(1500);
  for (let i = 0; i < 30 && !browser; i++) {
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`); } catch (e) { if (i === 29) throw e; await sleep(1000); }
  }
  let win;
  for (let i = 0; i < 40 && !win; i++) {
    win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
    if (!win) await sleep(500);
  }
  win.on("pageerror", (e) => errors.push(e.message));
  const cdp = await win.context().newCDPSession(win);
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
  await sleep(2500);
  for (const name of [/^Not now$/, /^Got it$/, /^Skip/, /^Close$/]) {
    const b = win.getByRole("button", { name }).first();
    if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
  }
  const call = (cmd, args) => win.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args ?? {}]);
  const api = async (method, route, body) => {
    const port = fs.readFileSync(path.join(dir, "api-http-port"), "utf8").trim();
    const token = fs.readFileSync(path.join(dir, "api-token"), "utf8").trim();
    const r = await fetch(`http://127.0.0.1:${port}/api/${route}`, { method, headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) });
    return r.json();
  };
  const keys = async (name) => {
    const shown = await api("GET", "deck/keys");
    const bytes = Buffer.from(shown.jpeg ?? "", "base64");
    if (name) fs.writeFileSync(path.join(shots, `${name}.jpg`), bytes);
    return bytes;
  };
  const state = () => call("engine_state");
  const first = await state();
  const active = first.profiles.find((p) => p.id === first.active);
  check("a profile is on the deck", active, active?.name);

  // the clock: Tokyo, and New York under it
  const look = { label: "", icon: "clock" };
  await call("binding_set", { profile: active.id, control: "keys.0", binding: { action: "core.clock", params: { show: "time", hours: "24", zone: "Asia/Tokyo", zone2: "America/New_York" }, look } });
  await sleep(1500);
  // its face is drawn by the engine only: look at logs/session51/1-clock.jpg, Key 1
  check("the clock is drawn", (await keys("1-clock")).length > 2000);

  // a page copied from this profile's main page
  await win.locator(".page-bar .icon-only").click();
  const from = win.locator(".page-from");
  await from.waitFor();
  await from.selectOption({ index: 1 });
  await win.locator(".page-new button[type=submit]").click();
  await sleep(1500);
  const after = await call("profile_get", { id: active.id }).catch(() => null);
  const page = after?.pages?.at(-1);
  const count = (prefix) => Object.keys(after?.controls ?? {}).filter((c) => c.startsWith(`${prefix}keys.`)).length;
  check("the new page has the main page's keys", page && count(`${page.id}/`) >= count("") && count("") > 3, `${page?.name}: ${count(`${page?.id}/`)} of ${count("")}`);
  check("and it is shown", (await state()).page === page?.id);
  await win.screenshot({ path: path.join(shots, "2-page.png") });

  // the screensaver of his own GIF
  await call("saver_try", { effect: "picture:walk51.gif", layers: null });
  await sleep(1200);
  const frames = new Set();
  for (let i = 0; i < 12; i++) {
    frames.add((await keys(i === 0 ? "3-saver" : "")).toString("base64").slice(200, 4000));
    await sleep(170);
  }
  check("the GIF plays across the keys", frames.size >= 4, `${frames.size} different pictures in 2 s`);
  const before = (await keys()).length;
  await call("saver_end").catch(() => {});
  await sleep(900);
  await keys("4-after");
  check("and ends", Math.abs((await keys()).length - before) > 200);
  const saved = await call("screens_set", { screens: { ...(await call("screens_get")), saver: "picture:walk51.gif", saverAfterMinutes: 5 } }).then(() => call("screens_get"));
  check("it is kept as the screensaver of all profiles", saved.saver === "picture:walk51.gif", saved.saver);
  await win.getByRole("button", { name: /^Screensaver/ }).first().click();
  await sleep(1200);
  check("its tile shows the picture", await win.locator(".saver-own img").isVisible());
  await win.screenshot({ path: path.join(shots, "5-saver-panel.png") });

  check("no error in the window", errors.length === 0, errors.join("; "));
  check("nothing of the test copy on the screen", screenClean(dir));
} catch (e) {
  check("the walk ran to its end", false, String(e).split("\n")[0]);
} finally {
  await browser?.close().catch(() => {});
  app.kill();
}
console.log(`${results.filter(Boolean).length} of ${results.length}`);
process.exit(results.every(Boolean) ? 0 : 1);
