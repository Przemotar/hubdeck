// A key that shows its hold or its double press (issue #46), on a test copy (virtual modules, off screen): on the key while it
// is held, back when it comes up, "stays" until the same gesture again, a page of its own, what a hold did before it still does,
// and the choice in the window. The clocks show a date, so a picture that came back is the same picture, byte for byte.
//   node scripts/ui/stacked.mjs [hubdeck.exe] [out-dir]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { chromium } from "playwright-core";
import { pastGreeting, screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "stacked"));
const dir = path.join(os.tmpdir(), "hubdeck-stacked"), PORT = 9497, sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, more = {}) => ({ action, params, look: { label, bg: "#1b1a20", fg: "#ffffff", ...more } });
const date = (more) => key("core.clock", { show: "date", press: "none" }, "Date", more), week = (more, params = {}) => key("core.clock", { show: "week", press: "none", ...params }, "Week", { bg: "#123a5c", ...more });
const controls = {
  "keys.0": date(), "keys.0:hold": week(), // as heakasr has it: never said what it does with the picture
  "keys.1": date(), "keys.1:hold": week({ shows: "stays" }),
  "keys.2": date(), "keys.2:double": week({ shows: "stays" }), "keys.2:hold": week({ shows: "held", bg: "#5c1230" }),
  "keys.3": date(), "keys.3:hold": week({}, { press: "hours" }), // made before, its press does something
  "keys.4": date(), "keys.4:hold": week({ shows: "no" }),
  "keys.5": key("core.page", { page: "two" }, "Two"), "two/keys.5": key("core.page", { page: "" }, "Back"), "pic/keys.6": key("core.page", { page: "" }, "Back"),
  // what heakasr asked for, to be looked at (it moves by itself, so on a page of its own)
  "keys.6": key("core.page", { page: "pic" }, "Pic"),
  "pic/keys.0": key("core.monitor", { metric: "gpuTemp" }, "GPU"), "pic/keys.0:hold": key("core.clock", { show: "time", press: "none" }, "Clock", { bg: "#123a5c" }),
  "two/keys.0": date(), "two/keys.0:hold": week({ bg: "#145c2a" }),
};
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "s.json"), JSON.stringify({ id: "s", name: "Stacked", apps: [], pages: [{ id: "two", name: "Two" }, { id: "pic", name: "Pictures" }], controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "s", fallback: "s", language: "pl", motion: { page: false, song: false } }));
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
const stop = () => spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
setTimeout(() => (console.log("FAIL  the walk took over 90 s"), stop(), process.exit(1)), 90000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const go = (index, gesture) => api("POST", "test/input", { kind: "keys", index, gesture });
const picture = async () => (await api("GET", "deck/keys")).jpeg;
const until = async (f, ms = 5000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(60)) if (await f()) return true; return false; };
/** The picture once it stands still: the light of a press is over. */
const still = async () => { let was = await picture(); for (let i = 0; i < 40; i++) { await sleep(250); const now = await picture(); if (now === was) return now; was = now; } return was; };
const save = (name, jpeg) => fs.writeFileSync(path.join(out, `${name}.jpg`), Buffer.from(jpeg, "base64"));
const double = async (i) => { await go(i, "down"); await sleep(40); await go(i, "up"); await sleep(70); await go(i, "down"); await sleep(40); await go(i, "up"); };
const hold = async (i) => { await go(i, "down"); await sleep(750); await go(i, "up"); };
const saved = () => JSON.parse(read("profiles/s.json")).controls;
let browser;
try {
  await until(async () => fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "s", 40000);
  await sleep(2500);
  const first = await still();
  save("0-first", first);
  await go(0, "down");
  await sleep(750);
  const held = await still();
  save("1-held", held);
  check("held, the key shows its hold", held !== first);
  await sleep(1500);
  check("and goes on showing it", (await picture()) === held);
  await go(0, "up");
  check("let go, its own picture is back", await until(async () => (await picture()) === first));
  await hold(1);
  const stays = await still();
  save("2-stays", stays);
  check("'stays' is there after the key came up", stays !== first);
  await go(5, "press");
  await until(async () => (await api("GET", "state")).page === "two");
  const two = await still();
  await go(0, "down");
  await sleep(750);
  const twoHeld = await still();
  save("3-page-held", twoHeld);
  check("a page's key shows its own hold", twoHeld !== two && twoHeld !== held);
  await go(5, "press");
  await until(async () => (await api("GET", "state")).page === null);
  check("the page left with the key down: the main page as it was, 'stays' still there", (await still()) === stays);
  await go(0, "up");
  await go(5, "press");
  await until(async () => (await api("GET", "state")).page === "two");
  check("and that page's key is at its own picture again", (await still()) === two);
  await go(5, "press");
  await until(async () => (await api("GET", "state")).page === null);
  await hold(1);
  check("the same hold again puts it away", (await still()) === first);
  await double(2);
  const twice = await still();
  save("4-double", twice);
  check("a double press switches it", twice !== first);
  await go(2, "down");
  await sleep(750);
  const over = await still();
  check("a hold lies over it", over !== twice && over !== first);
  await go(2, "up");
  check("and gives it back", await until(async () => (await picture()) === twice));
  await double(2);
  check("a second double press puts it away", (await still()) === first);
  for (const [i, what] of [[3, "a hold made before, with a press that does something, changes no picture"], [4, "nor does one told not to"]]) {
    await go(i, "down");
    await sleep(750);
    check(what, (await still()) === first);
    await go(i, "up");
  }
  await go(6, "press");
  await until(async () => (await api("GET", "state")).page === "pic");
  await sleep(1800);
  save("10-asked", await picture());
  await go(0, "down");
  await sleep(1300);
  save("10-asked-held", await picture());
  await go(0, "up");
  await go(6, "press");
  await api("POST", "profiles/s/activate", {});
  await until(async () => (await api("GET", "state")).page === null);
  // the window
  browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
  const win = browser.contexts()[0].pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
  await win.setViewportSize({ width: 1280, height: 860 });
  const dress = async (theme) => { await win.evaluate((th) => (localStorage.setItem("hubdeck.language", "pl"), localStorage.setItem("hubdeck.theme", th), 0), theme); await win.reload(); await win.locator('g.dk-ctl[data-kind="keys"]').first().waitFor({ timeout: 15000 }); await pastGreeting(win); };
  await dress("light");
  const pick = async (i) => { const b = await win.locator(`g.dk-ctl[data-kind="keys"][data-index="${i}"] .dk-hov`).first().boundingBox(); await win.mouse.click(b.x + b.width / 2, b.y + b.height / 2); };
  const shot = (name) => win.locator("aside.inspector").screenshot({ path: path.join(out, `${name}.png`) });
  const tab = (n) => win.locator(".gesture-tabs .tab").nth(n).click();
  const on = () => win.locator("#shows .is-active").textContent();
  await pick(0);
  await tab(1);
  check("heakasr's hold says 'while held' in the window", (await on()) === "Gdy trzymasz", await on());
  const seen = () => win.locator("#shows").evaluate((e) => { const r = e.getBoundingClientRect(); return r.bottom < innerHeight; });
  check("the choice is seen without scrolling", await seen());
  await shot("5-window-hold-light");
  await dress("dark");
  await pick(0);
  await tab(1);
  await shot("5-window-hold");
  await win.locator("#shows .tab").nth(1).click();
  check("'stays' is saved", await until(() => saved()["keys.0:hold"].look.shows === "stays"));
  await win.locator("#shows .tab").nth(2).click();
  check("'no change' is saved, and the press can be set again", (await until(() => saved()["keys.0:hold"].look.shows === "no")) && (await win.locator("aside.inspector").textContent()).includes("Naciśnięcie"));
  await shot("6-window-no");
  await pick(3);
  await tab(1);
  check("the one from before says 'no change'", (await on()) === "Bez zmian", await on());
  await tab(2);
  // a new one: a sensor on the double press of a key
  await win.locator("#action-search").fill("Monitor systemu");
  await sleep(500);
  await shot("7-window-choose");
  await win.locator("aside.inspector").getByText("Monitor systemu", { exact: true }).first().click({ timeout: 5000 });
  await until(() => !!saved()["keys.3:double"]);
  const fresh = saved()["keys.3:double"];
  check("a sensor just given to a double press shows, in its key's colours", fresh?.look.shows === "stays" && fresh?.look.bg === "#1b1a20", JSON.stringify(fresh?.look));
  check("a double press offers two choices", (await win.locator("#shows .tab").count()) === 2);
  await shot("8-window-double");
  await tab(0);
  check("a plain press has no such choice", (await win.locator("#shows").count()) === 0);
  await double(3);
  await sleep(1500);
  save("9-sensor", await picture());
  check("no panic in the log", !fs.readdirSync(path.join(dir, "logs")).some((f) => /panicked|panic in thread/.test(fs.readFileSync(path.join(dir, "logs", f), "utf8"))));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
} finally {
  await browser?.close().catch(() => {});
  stop();
  check("nothing came up on the owner's screen", ...screenClean(dir));
  process.exit(bad ? 1 : 0);
}
