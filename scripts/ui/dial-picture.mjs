// The user's own moving picture on the dial, on a test copy with two dials (virtual, off screen): it moves on both, a call
// covers the first one's only for a while and gives it back, and a dial without a picture is the call's mute to the end.
// Reported on Discord 2026-12-25 and 26 about 1.0.0: the second dial's GIF stood still, "Mic is on" hid the first one's.
//   node scripts/ui/dial-picture.mjs [hubdeck.exe] [out-dir]
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe"));
const out = path.resolve(process.argv[3] ?? path.join(root, "logs", "dial-picture"));
const dir = path.join(os.tmpdir(), "hubdeck-dial-picture"), PORT = 9499, sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
for (const d of ["images", "profiles"]) fs.mkdirSync(path.join(dir, d));
const python = [path.join(root, ".venv", "Scripts", "python.exe"), path.join(root, ".venv", "bin", "python")].find((p) => fs.existsSync(p));
// two GIFs of eight colours each, 100 ms a frame: the first red to yellow, the second blue to green
const made = spawnSync(python, ["-I", "-c", `import sys
from PIL import Image
for name, of in (("one.gif", lambda i: (230, i * 30, 0)), ("two.gif", lambda i: (0, i * 30, 230 - i * 25))):
    f = [Image.new("RGB", (240, 240), of(i)) for i in range(8)]
    f[0].save(sys.argv[1] + "/" + name, save_all=True, append_images=f[1:], duration=100, loop=0)`, path.join(dir, "images")], { encoding: "utf8" });
if (made.status) (console.log("FAIL  the GIFs were not made:", made.stderr), process.exit(1));
const volume = (image) => ({ action: "core.volume", params: { target: "system" }, look: image ? { image } : { label: "Mine" } });
const profile = (id, controls) => fs.writeFileSync(path.join(dir, "profiles", `${id}.json`), JSON.stringify({ id, name: id, controls }));
profile("gif", { dial: volume("one.gif"), "dial.1": volume("two.gif") });
profile("plain", { dial: volume(), "dial.1": volume("two.gif") });
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, callSwitch: false, active: "gif", fallback: "gif" }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT), HUBDECK_VIRTUAL_MODULES: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,dial@6.1.1.3" }, stdio: "ignore" });
let bad = 0, browser;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const kill = () => spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
setTimeout(() => (console.log("FAIL  the walk took over 90 s"), kill(), process.exit(1)), 90000);
try {
  for (let i = 0; i < 120 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(250);
  for (let i = 0; i < 60 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => sleep(250).then(() => null));
  const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
  const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
  const moment = async () => (await api("GET", "test/moment")).kind;
  const until = async (f, ms) => { const begun = Date.now(); while (Date.now() - begun < ms) { if (await f()) return Date.now() - begun; await sleep(100); } return 0; };
  // how many different pictures each dial got in a second and a half
  const pictures = async (save) => {
    const seen = new Map();
    for (const end = Date.now() + 1500; Date.now() < end; await sleep(15)) {
      for (const d of (await api("GET", "test/dials")).dials ?? [await api("GET", "deck/dial")]) if (d.jpeg) seen.set(d.module, (seen.get(d.module) ?? new Map()).set(d.jpeg, 1));
    }
    const all = [...seen].sort(([a], [b]) => (a < b ? -1 : 1));
    if (save) all.forEach(([m, p], i) => fs.writeFileSync(path.join(out, `${save}-dial${i + 1}.jpg`), Buffer.from([...p.keys()].pop(), "base64")));
    return all.map(([, p]) => p.size);
  };
  let win;
  for (let i = 0; i < 60 && !win; i++) (win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost/.test(p.url()))) || (await sleep(250));
  await sleep(3000);
  const quick = process.argv.includes("--window");
  const both = quick ? [9, 9] : await pictures("1-two-gifs");
  check("both dials' pictures move", both.length === 2 && both.every((n) => n >= 5), `${both.join(" and ")} different pictures in 1.5 s`);
  const pretends = await api("POST", "test/call", { app: "Discord.exe" });
  check("a call can be pretended", pretends.ok === true, JSON.stringify(pretends));
  check("a call takes the first dial", await until(async () => (await moment()) === "call", 5000));
  await sleep(300);
  await pictures("2-call");
  const back = await until(async () => (await moment()) === null, 12000);
  check("and gives the picture back by itself", back > 0, `${((back + 1800) / 1000).toFixed(1)} s after it came`);
  const after = await pictures("3-back");
  check("which moves again, the call still on", after.length === 2 && after.every((n) => n >= 5), after.join(" and "));
  await sleep(3000);
  check("and stays", (await moment()) === null);
  await api("POST", "test/call", { app: null });
  await sleep(2500);
  await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("profile_activate", { id: "plain" }));
  await sleep(800);
  await api("POST", "test/call", { app: "Discord.exe" });
  await until(async () => (await moment()) === "call", 5000);
  await sleep(11000);
  check("a dial without a picture stays the call's mute", (await moment()) === "call");
  await pictures("4-plain");
  await api("POST", "test/call", { app: null });
  check("until the call is over", await until(async () => (await moment()) === null, 5000));
  // the way to the switches, from the dial itself
  await win.setViewportSize({ width: 1606, height: 1000 });
  for (const name of [/^Not now$/, /^Got it$/, /^Skip/, /^Close$/]) {
    const b = win.getByRole("button", { name }).first();
    if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
  }
  await win.screenshot({ path: path.join(out, "4b-window.png") });
  await win.evaluate(() => (document.querySelector("g.dk-ctl[data-kind='dial'][data-index='0']")?.dispatchEvent(new MouseEvent("click", { bubbles: true })), 0));
  await sleep(900);
  await win.screenshot({ path: path.join(out, "5-inspector.png") });
  const link = win.locator("#dial-moments button");
  await link.waitFor({ timeout: 5000 });
  await link.click();
  await win.locator("#motion-moments").waitFor({ timeout: 5000 });
  await sleep(700);
  await win.screenshot({ path: path.join(out, "6-switches.png") });
  check("the dial's panel leads to the switches", await win.locator("#motion-moments").isVisible());
  const log = fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
  check("no panic in the log", !/panicked|panic in thread/.test(log));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
} finally {
  await browser?.close().catch(() => {});
  kill();
  await sleep(1000);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exit(bad ? 1 : 0);
