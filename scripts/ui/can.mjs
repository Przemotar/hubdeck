// "What else can it do?" on test copies (virtual modules, off screen): the marks of what is new, a switch, a ready key on trial from the
// list, the way to where a thing is set; then every place of the panel looked at for cut words. One copy for each look, two at a time.
//   node scripts/ui/can.mjs <hubdeck.exe> <out-dir> [only,names]
import { spawn, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { clipped } from "./clipped.mjs";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");

const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3]), only = process.argv[4]?.split(",");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const LYING = "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3,rollers@6.3.3";
const RUNS = [
  { name: "pl-dark", lang: "pl", theme: "dark", size: [1280, 820], modules: LYING },
  { name: "ja-light", lang: "ja", theme: "light", size: [1280, 820], modules: LYING },
  { name: "pl-light-small", lang: "pl", theme: "light", size: [960, 640], modules: LYING },
  { name: "en-few", lang: "en", theme: "dark", size: [1100, 720], modules: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4" },
].filter((r) => !only || only.includes(r.name));
fs.mkdirSync(out, { recursive: true });
let bad = 0;

async function walk(r, port) {
  const dir = path.join(os.tmpdir(), `hubdeck-can-${r.name}`), lines = [];
  const check = (what, ok, more = "") => (ok || bad++, lines.push(`${ok ? "PASS" : "FAIL"}  ${r.name}: ${what}${more ? `: ${more}` : ""}`));
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
  const key = (action, params, label, icon) => ({ action, params, look: { label, icon, iconColor: "#79d9ec", bg: "#1b1a20", fg: "#ffffff" } });
  const controls = { dial: key("core.clock", {}, "", "clock"), "keys.0": key("core.launch", { target: "chrome.exe" }, "Chrome", "globe") };
  fs.writeFileSync(path.join(dir, "profiles", "mine.json"), JSON.stringify({ id: "mine", name: "My deck", apps: [], controls }));
  fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "mine", fallback: "mine", language: r.lang }));
  const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port), HUBDECK_VIRTUAL_MODULES: r.modules }, stdio: "ignore" });
  let browser, win;
  const shot = async (n) => fs.writeFileSync(path.join(out, `${r.name}-${n}.png`), await win.screenshot({ timeout: 15000 }));
  const press = async (sel) => (await win.locator(sel).first().click(), await sleep(600));
  const saved = () => JSON.parse(fs.readFileSync(path.join(dir, "profiles", "mine.json"), "utf8"));
  const settings = () => JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
  const words = async (where) => { const c = await clipped(win); check(`no word is cut: ${where}`, !c.length, c.map((x) => `${x.text} (${x.w})`).join(" | ")); };
  try {
    for (let i = 0; i < 80 && !browser?.isConnected(); i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(400).then(() => null));
    for (let i = 0; i < 60 && !(win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))); i++) await sleep(250);
    win.setDefaultTimeout(8000);
    await win.waitForSelector(".sh-rail");
    await win.evaluate(([l, th]) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", th), localStorage.removeItem("hubdeck.canSeen"), 0), [r.lang, r.theme]);
    await win.setViewportSize({ width: r.size[0], height: r.size[1] });
    await win.reload();
    await win.waitForSelector(".sh-rail");
    await sleep(2500);
    for (let i = 0; i < 3 && (await win.locator(".sheet-backdrop, .confirm-backdrop, .wn").count()); i++) (await win.keyboard.press("Escape"), await sleep(400));
    await shot("start");
    await words("start");
    const sub = await win.locator('[data-go="can"] small').innerText();
    check("the tile says how many are new", /\d/.test(sub), sub);
    await press('[data-go="can"]');
    await shot("can");
    await words("the list");
    const groups = win.locator(".can-group summary");
    let marks = 0;
    for (let i = 0; i < (await groups.count()); i++) {
      await groups.nth(i).click();
      await sleep(250);
      marks += await win.locator(".can-group[open] .can-new").count();
      await words(`group ${i + 1}`);
      if (i === 0) await shot("group");
    }
    check("new things carry their mark", marks > 5, String(marks));
    // a switch: on in the settings of the whole deck
    await groups.first().click();
    await sleep(250);
    const sw = win.locator('.can-group [data-can="catch"] input');
    const was = await sw.isChecked();
    await sw.click();
    await sleep(700);
    check("a switch changes the deck's settings", (await sw.isChecked()) !== was && JSON.stringify(settings()).includes(`"catch":${!was}`), String(!was));
    // a ready key from the list, on trial and undone
    await groups.nth(2).click();
    await sleep(250);
    await win.locator('.can-group [data-can="windows"] button').click();
    await sleep(900);
    check("a key from the list is on trial", (await win.locator(".change-bar").isVisible()) && Object.keys(saved().controls).length === 2);
    await shot("trial");
    await words("on trial");
    await win.locator(".change-bar button").last().click();
    await sleep(800);
    check("undone: the profile is as it was", Object.keys(saved().controls).length === 2 && !(await win.locator(".change-bar").count()));
    // the marks are gone once the list was seen
    await press(".change-back");
    check("the tile has nothing new any more", !/\d/.test(await win.locator('[data-go="can"] small').innerText()));
    await press('[data-go="can"]');
    check("no marks at the second opening", (await win.locator(".can-new").count()) === 0);
    await press(".change-back");
    for (const p of ["look", "things"]) (await press(`[data-go="${p}"]`), await shot(p), await words(p), await press(".change-back"));
    // where a thing is set
    await press('[data-go="can"]');
    await groups.last().click();
    await sleep(250);
    await win.locator('.can-group [data-can="services"] button').click();
    await sleep(900);
    check("the services open from the list", !(await win.locator(".change-panel").count()));
    await shot("services");
    const log = fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
    check("no panic in the log", !/panicked/.test(log));
  } catch (e) {
    if (win) await shot("failed").catch(() => {});
    check("the walk", false, e.message.split("\n")[0]);
  }
  await browser?.close().catch(() => {});
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  check("nothing came up on the owner's screen", ...screenClean(dir));
  console.log(lines.join("\n"));
}
setTimeout(() => (console.log("FAIL  the walk ends in time"), process.exit(1)), 150000);
const queue = [...RUNS];
await Promise.all([9571, 9572].map(async (port) => { for (let r; (r = queue.shift()); ) await walk(r, port); }));
process.exit(bad ? 1 : 0);
