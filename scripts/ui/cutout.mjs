// A part of a window alive on a key, on a test copy (virtual modules, off screen): the picker opens from the key's editor
// over the copy's own window, a box drawn there lands on the key, the key's picture changes as that part does, Esc leaves
// all as it was, a window that is not there says so, and what one and five of them cost. The copy looks at no window but
// its own.   node scripts/ui/cutout.mjs [hubdeck.exe] [out-dir]
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "cutout"));
const dir = path.join(os.tmpdir(), "hubdeck-cutout"), PORT = 9478, sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const controls = { dial: { action: "core.volume", params: {}, look: {} }, "keys.0": { action: "core.cutout", params: { window: null, tell: "off" }, look: { label: "Live cut-out", icon: "crop" } } };
for (let i = 1; i < 15; i++) controls[`keys.${i}`] = { action: "core.text", params: { text: "x" }, look: { label: `K${i}`, bg: "#204060" } };
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "c.json"), JSON.stringify({ id: "c", name: "Cut-outs", apps: [], pages: [{ id: "two", name: "Two" }], controls }));
// the same keys on a living scene, which draws all of them sixteen times a second anyway
fs.writeFileSync(path.join(dir, "profiles", "s.json"), JSON.stringify({ id: "s", name: "Scene", apps: [], controls, effects: { layers: [{ kind: "clockwork" }] } }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "c", fallback: "c" }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
let bad = 0, browser;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const done = () => (spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]), check("nothing came up on the owner's screen", ...screenClean(dir)), process.exit(bad ? 1 : 0));
setTimeout(() => (check("the walk ends in time", false), done()), 220000);
try {
  for (let i = 0; i < 160 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(250);
  for (let i = 0; i < 60 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => sleep(250).then(() => null));
  const ctx = browser.contexts()[0], page = async (what, ms = 15000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(150)) { const p = ctx.pages().find((q) => what.test(q.url())); if (p) return p; } return null; };
  const win = await page(/localhost(:\d+)?\/?$|localhost(:\d+)?\/index/);
  win.on("pageerror", (e) => check("no error in the page", false, e.message));
  win.setDefaultTimeout(10000);
  await win.evaluate(() => localStorage.setItem("hubdeck.whatsNewSeen", "99.0"));
  await win.waitForSelector('[data-place="look"]');
  await sleep(1500);
  for (const b of await win.locator(".sheet-backdrop button, .confirm button").all()) await b.click({ timeout: 500 }).catch(() => {});
  const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
  const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
  const keys = async () => (await api("GET", "deck/keys")).jpeg, save = (n, j) => fs.writeFileSync(path.join(out, `${n}.jpg`), Buffer.from(j, "base64"));
  const kept = () => JSON.parse(read("profiles/c.json")).controls["keys.0"];
  // something that goes on in our window: a bar and its number
  await win.evaluate(() => {
    const d = Object.assign(document.createElement("div"), { id: "goes-on" });
    d.style.cssText = "position:fixed;left:520px;top:300px;width:260px;height:240px;z-index:99999;background:#2a1d12;color:#fff;font:700 74px Outfit,sans-serif;display:grid;place-content:center;text-align:center";
    d.innerHTML = '<span></span><i style="display:block;width:200px;height:34px;background:#ffffff30"><b style="display:block;height:34px;background:#ff9a3d"></b></i>';
    document.body.append(d); let n = 0;
    window.goesOn = setInterval(() => { n = (n + 1) % 101; d.firstChild.textContent = `${n} %`; d.querySelector("b").style.width = `${n * 2}px`; }, 200);
  });
  await win.locator('.dk-ctl[data-kind="keys"][data-index="0"]').click();
  await win.screenshot({ path: path.join(out, "editor-before.png") });
  const open = async () => (await win.locator("#param-window").click(), page(/cut\.html/));
  // Esc: nothing changes, the picker is gone
  let pick = await open();
  check("the picker opens from the key's editor", !!pick);
  await pick.waitForFunction(() => document.getElementById("say").textContent);
  await sleep(500);
  await pick.keyboard.press("Escape");
  for (let i = 0; i < 30 && ctx.pages().some((p) => /cut\.html/.test(p.url())); i++) await sleep(100);
  check("Esc takes it away and changes nothing", !ctx.pages().some((p) => /cut\.html/.test(p.url())) && kept().params.window === null);
  // the other way in: the empty key itself, pressed on the deck
  await api("POST", "test/input", { kind: "keys", index: 0, gesture: "press" });
  pick = await page(/cut\.html/);
  check("a press on the empty key opens it, too", !!pick);
  await pick.waitForFunction(() => document.getElementById("say").textContent);
  await sleep(500);
  const see = (n) => pick.screenshot({ path: path.join(out, `${n}.png`), omitBackground: true });
  await see("picker-1-opened");
  await pick.mouse.move(700, 260);
  await see("picker-2-over-a-window");
  // where the bar lies on the picker's page: our window's place, its page's, and the picker's list of what is under it
  const at = await win.evaluate(async () => { const I = window.__TAURI_INTERNALS__.invoke, q = (c) => I(`plugin:window|${c}`, { label: "main" }), v = (p) => p.Physical ?? p; return { dpr: devicePixelRatio, inner: v(await q("inner_position")), outer: v(await q("outer_position")), size: v(await q("outer_size")) }; });
  const u = (await pick.evaluate(() => window.__TAURI_INTERNALS__.invoke("cut_screen"))).under[0];
  const frame = { x: at.outer.x + (at.size.width - u.w) / 2, y: at.outer.y };
  const [x, y] = [(at.inner.x + 520 * at.dpr - frame.x + u.x) / at.dpr, (at.inner.y + 300 * at.dpr - frame.y + u.y) / at.dpr];
  await pick.mouse.move(x, y);
  await pick.mouse.down();
  await pick.mouse.move(x + 130, y + 120, { steps: 4 });
  await pick.mouse.move(x + 260, y + 240, { steps: 4 });
  await see("picker-3-drawing");
  await pick.mouse.up();
  await sleep(1800);
  const w = kept().params.window;
  check("the box is kept on the key", w?.exe === "hubdeck.exe" && w.title === "HubDeck" && w.w > 0.1 && w.h > 0.15, JSON.stringify(w && { ...w, path: "…" }));
  check("the picker is gone", !ctx.pages().some((p) => /cut\.html/.test(p.url())));
  await win.screenshot({ path: path.join(out, "editor-after.png") });
  const seen = new Set();
  for (const end = Date.now() + 5000; Date.now() < end; await sleep(60)) { const j = await keys(); if (j) seen.add(j); }
  const shots = [...seen];
  shots.slice(-3).forEach((j, i) => save(`key-${i}`, j));
  check("the key goes on as the window does", shots.length >= 15, `${shots.length} pictures in 5 s`);
  await win.evaluate(() => clearInterval(window.goesOn));
  await sleep(1200);
  const still = new Set();
  for (const end = Date.now() + 2500; Date.now() < end; await sleep(100)) still.add(await keys());
  check("it stands when the window does", still.size <= 2, `${still.size} pictures in 2.5 s`);
  await win.evaluate(() => { let n = 0; window.goesOn = setInterval(() => { n = (n + 1) % 101; const d = document.getElementById("goes-on"); d.firstChild.textContent = `${n} %`; d.querySelector("b").style.width = `${n * 2}px`; }, 200); });
  // what it costs the engine: none, one, five
  const cpu = () => Number(spawnSync("powershell", ["-NoProfile", "-Command", `(Get-Process -Id ${app.pid}).TotalProcessorTime.TotalMilliseconds`], { encoding: "utf8" }).stdout.trim().replace(",", "."));
  const set = (i, window, id = "c") => api("POST", `profiles/${id}/controls`, { control: `keys.${i}`, binding: window ? { action: "core.cutout", params: { window, tell: "off" }, look: {} } : { action: "core.text", params: { text: "x" }, look: { label: `K${i}`, bg: "#204060" } } });
  const cost = async (n, id) => { for (let i = 0; i < 5; i++) await set(i, i < n ? { ...w, x: w.x + i * 0.004, w: w.w - 0.018 } : null, id); await sleep(1500); const from = cpu(), at = Date.now(); await sleep(6000); return (cpu() - from) / (Date.now() - at) * 100; };
  // the work of a start is over: two calm spells one after another
  for (let i = 0, calm = 0; i < 16 && calm < 2; i++) { const c = cpu(); await sleep(2500); calm = (cpu() - c) / 25 < 18 ? calm + 1 : 0; }
  // a test copy packs the whole panel for each new picture; a deck gets the changed key alone, so these are too high
  const [none, five, one] = [await cost(0), await cost(5), await cost(1)];
  console.log(`      on still keys: none ${none.toFixed(1)} % of a core, one ${one.toFixed(1)}, five ${five.toFixed(1)}`);
  await cost(5);
  save("five", await keys());
  await api("POST", "profiles/s/activate");
  await sleep(5000);
  const [a, five2, one2, b] = [await cost(0, "s"), await cost(5, "s"), await cost(1, "s"), await cost(0, "s")];
  check("on a living scene they cost little more", five2 - Math.max(a, b) < 5, `none ${a.toFixed(1)} and ${b.toFixed(1)} % of a core, one ${one2.toFixed(1)}, five ${five2.toFixed(1)}`);
  await cost(5, "s");
  save("five-on-a-scene", await keys());
  await api("POST", "profiles/c/activate");
  await sleep(1000);
  // it went on and stands: the edge says so once, when it is asked to
  for (let i = 1; i < 5; i++) await set(i, null);
  await api("POST", "profiles/c/controls", { control: "keys.0", binding: { action: "core.cutout", params: { window: w, tell: "on" }, look: {} } });
  await sleep(9000);
  await win.evaluate(() => clearInterval(window.goesOn));
  const green = async () => Object.entries((await api("GET", "leds")).shown ?? {}).some(([m, l]) => m.startsWith("base") && l.some((q) => { const [r, g, b] = [1, 3, 5].map((i) => parseInt(q.color.slice(i, i + 2), 16)); return g > 60 && Math.abs(r / g - 75 / 224) < 0.06 && Math.abs(b / g - 141 / 224) < 0.06; }));
  const from = Date.now(); let flash = 0;
  while (Date.now() - from < 17000 && !flash) (await green()) ? (flash = Date.now() - from) : await sleep(80);
  check("the edge glows once when it has stopped", flash > 9000 && flash < 16000, flash ? `after ${(flash / 1000).toFixed(1)} s` : JSON.stringify(await api("GET", "leds")).slice(0, 200));
  // its window is not there: its name, and no end of tries in the log
  for (let i = 1; i < 5; i++) await set(i, null);
  await set(0, { ...w, exe: "not-open.exe", path: "C:\\Nowhere\\not-open.exe", title: "Export" });
  await sleep(3000);
  save("gone", await keys());
  await api("POST", "test/input", { kind: "keys", index: 0, gesture: "press" });
  await sleep(500);
  const dial = (await api("GET", "deck/dial")).jpeg;
  if (dial) save("gone-dial", dial);
  const log = fs.readdirSync(path.join(dir, "logs")).filter((f) => f.endsWith(".log")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
  check("no error in the log", !/panicked|panic in thread|\[ERROR\]|cut-out:/.test(log), log.split("\n").filter((l) => /panic|ERROR|cut-out:/.test(l)).slice(0, 3).join(" | "));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
} finally {
  done();
}
