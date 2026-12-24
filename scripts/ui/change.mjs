// "Change something" on a test copy (virtual modules, off screen): a ready key, a scene and an earlier version, each on trial first; Keep,
// Another way, Undo; what the profile on the disk says after each; a copy killed in the middle of a trial starts with what was there.
//   node scripts/ui/change.mjs <hubdeck.exe> <out-dir>
import { spawn, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");

const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3]), port = 9563;
const dir = path.join(os.tmpdir(), "hubdeck-change"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, icon, iconColor = "#79d9ec") => ({ action, params, look: { label, icon, iconColor, bg: "#1b1a20", fg: "#ffffff" } });
const controls = { dial: key("core.clock", {}, "", "clock"), "keys.0": key("core.launch", { target: "chrome.exe" }, "Chrome", "globe"), "keys.1": key("core.media", { command: "playPause" }, "Play", "play", "#79ecc2") };
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "mine.json"), JSON.stringify({ id: "mine", name: "My deck", apps: [], controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "mine", fallback: "mine", language: "pl" }));
let app, browser, win, bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const kill = () => spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
const done = () => (kill(), check("nothing came up on the owner's screen", ...screenClean(dir)), process.exit(bad ? 1 : 0));
setTimeout(() => (check("the walk ends in time", false), done()), 100000);
const start = async () => {
  app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port) }, stdio: "ignore" });
  for (let i = 0; i < 80 && !browser?.isConnected(); i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(400).then(() => null));
  for (let i = 0; i < 60 && !(win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))); i++) await sleep(250);
  win.setDefaultTimeout(8000);
  await win.waitForSelector(".sh-rail");
  await win.evaluate(() => (localStorage.setItem("hubdeck.language", "pl"), 0));
  await sleep(2500);
  for (let i = 0; i < 3 && (await win.locator(".sheet-backdrop, .confirm-backdrop, .wn").count()); i++) (await win.keyboard.press("Escape"), await sleep(400));
};
const saved = () => JSON.parse(fs.readFileSync(path.join(dir, "profiles", "mine.json"), "utf8"));
const files = () => fs.readdirSync(path.join(dir, "profiles")).filter((f) => f.startsWith("trial-")).length;
const shot = async (n) => fs.writeFileSync(path.join(out, `${n}.png`), await win.screenshot({ timeout: 15000 }));
const bar = win0 => win.locator(".change-bar"), press = async (sel) => (await win.locator(sel).first().click(), await sleep(700));
const button = (i) => win.locator(".change-bar button").nth(i);
try {
  await start();
  await shot("start");
  check("the panel stands beside the deck, nothing chosen", await win.locator(".change-panel").isVisible());
  await win.fill("#change-q", "minutnik");
  await sleep(300);
  check("a word finds something ready", (await win.locator("#change-found .change-row").count()) >= 1, (await win.locator("#change-found").innerText()).split("\n")[0]);
  await shot("found");
  await win.fill("#change-q", "xyzq");
  await sleep(200);
  check("a word nobody knows says so, or goes to Claude where there is one", /xyzq|Claude/.test(await win.locator("#change-found").innerText()));
  await win.fill("#change-q", "");
  await press('[data-go="things"]');
  await shot("things");
  await press(".change-row button");
  check("a ready key is on trial, the profile is as it was", (await bar().isVisible()) && files() === 1 && Object.keys(saved().controls).length === 3, (await bar().locator("b").innerText()));
  await shot("trial-key");
  const first = await bar().locator("b").innerText();
  check("three things to press", (await win.locator(".change-bar button").count()) === 3);
  await button(1).click();
  await sleep(700);
  check("another way stays on trial", (await bar().isVisible()) && files() === 1, first);
  await button(0).click();
  await sleep(900);
  check("kept: the key is in the profile, no copy is left", Object.keys(saved().controls).length === 4 && files() === 0 && !(await bar().isVisible()));
  await press(".change-back");
  await press('[data-go="look"]');
  await shot("look");
  await press(".dl-tile[data-scene]");
  check("a scene is on trial", (await bar().isVisible()) && !saved().effects);
  await sleep(2500);
  await shot("trial-scene");
  await win.locator(".change-bar button").last().click();
  await sleep(900);
  check("undone: the profile has no scene", !saved().effects && files() === 0 && !(await bar().isVisible()));
  await press(".dl-tile[data-scene] >> nth=1");
  await button(0).click();
  await sleep(900);
  check("kept: the scene is in the profile", !!saved().effects?.theme, saved().effects?.theme);
  await press(".change-back");
  await shot("last");
  const rows = win.locator(".change-panel .rows .change-row");
  check("both changes are on the list", (await rows.count()) === 2);
  await rows.first().locator("button").click();
  await sleep(900);
  check("the earlier version is back, with the key", !saved().effects && Object.keys(saved().controls).length === 4);
  check("and that is a change, too", (await rows.count()) === 3);
  // a control chosen, then the way back
  await win.locator(".dk-ctl").first().click();
  await sleep(600);
  await shot("control");
  if (await win.locator(".change-chip").count()) (await press(".change-chip"), check("the button over the deck brings the panel back", await win.locator(".change-panel").isVisible()));
  else check("the button over the deck is there while a control is chosen", false);
  // killed in the middle of a trial
  await press('[data-go="things"]');
  await press(".change-row button");
  check("on trial before the stop", files() === 1);
  await browser.close().catch(() => {});
  kill();
  await sleep(1500);
  await start();
  check("after the stop the deck starts with what was there", files() === 0 && Object.keys(saved().controls).length === 4 && !(await bar().isVisible()));
  const log = fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
  check("no panic in the log", !/panicked/.test(log));
} catch (e) {
  await shot("failed").catch(() => {});
  check("the walk", false, e.message.split("\n")[0]);
}
done();
