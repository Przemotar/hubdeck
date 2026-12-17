// A film of the clockwork on the whole device, from the window's own drawing of the deck, on a test copy with
// the owner's profiles (window off screen; logs/clockwork-walk/film). Checks: clockwork-walk.mjs. The
// preset put on as Deck look puts it, its scene behind the dial's face (Mochi, a plain face, a clock, a
// cover), the lights' answer to a press, and what it costs: pictures a second of keys and dial, CPU.
//   node scripts/ui/clockwork-film.mjs [path to hubdeck.exe]
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-clockwork-walk");
const real = path.join(process.env.APPDATA, "dev.hubdeck.app");
const shots = path.join(root, "logs", "clockwork-walk");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, shots]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
for (const item of ["profiles", "images", "settings.json", "placements.json", "nudges.json", "pet.json", "shader-dir.txt"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const at = path.join(dir, "settings.json"), settings = JSON.parse(fs.readFileSync(at, "utf8"));
settings.autoSwitch = false;
fs.writeFileSync(at, JSON.stringify(settings));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9497" }, stdio: "ignore" });
for (let i = 0; i < 60 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
await sleep(1500);
const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
let browser;
try {
  // a fresh exe starts slowly (the virus scanner): the window's port comes some seconds later
  for (let i = 0; i < 30 && !browser; i++) browser = await chromium.connectOverCDP("http://127.0.0.1:9497").catch(() => sleep(1000));
  let win;
  for (let i = 0; i < 40 && !win; i++) {
    win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
    if (!win) await sleep(500);
  }
  await win.setViewportSize({ width: 1440, height: 900 });
  await sleep(2500);
  for (const name of [/^(Not now|Nie teraz)$/, /^(Got it|Rozumiem)$/, /^(Skip|Pomiń)/, /^(Close|Zamknij)$/]) {
    const b = win.getByRole("button", { name }).first();
    if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
  }
  const api = { token: fs.readFileSync(path.join(dir, "api-token"), "utf8").trim(), port: fs.readFileSync(path.join(dir, "api-http-port"), "utf8").trim() };
  const call = (method, p, body) => fetch(`http://127.0.0.1:${api.port}/api/${p}`, { method, headers: { Authorization: `Bearer ${api.token}` }, body: body && JSON.stringify(body) }).then((r) => r.json());
  const invoke = (cmd, args) => win.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
  // the dial's pictures as they go to the deck (the window gets the same ones)
  await win.evaluate(async () => {
    window.__dial = [];
    const id = window.__TAURI_INTERNALS__.transformCallback((e) => window.__dial.push([Date.now(), e.payload?.jpeg ?? ""]));
    for (const event of ["engine://dial"]) await window.__TAURI_INTERNALS__.invoke("plugin:event|listen", { event, target: { kind: "Any" }, handler: id }).catch(() => {});
  });
  const rates = () => {
    const l = fs.readFileSync(path.join(dir, "logs", "hubdeck.log"), "utf8").split("\n").filter((x) => x.includes("] deck: keys"));
    return l.at(-1)?.split("deck: ")[1] ?? "no line";
  };
  const preset = { layers: [{ kind: "clockwork" }], theme: "clockwork", lights: ["#ff9d26", "#265eff"] };
  await win.setViewportSize({ width: 1900, height: 1200 });
  await invoke("effects_try", { effects: preset });
  const keep = setInterval(() => invoke("effects_try", { effects: preset }).catch(() => {}), 4000);
  await sleep(12000);
  // the window's own pictures of the deck, with their times
  const cdp = await win.context().newCDPSession(win);
  const frames = [];
  cdp.on("Page.screencastFrame", (f) => (frames.push([f.metadata.timestamp, f.data]), cdp.send("Page.screencastFrameAck", { sessionId: f.sessionId }).catch(() => {})));
  await cdp.send("Page.startScreencast", { format: "jpeg", quality: 95, everyNthFrame: 1 });
  await sleep(9000);
  await invoke("effects_press", { key: 6 }); // the scene answers, no action runs
  await sleep(9000);
  await cdp.send("Page.stopScreencast");
  clearInterval(keep);
  const box = await win.evaluate(() => { const r = [...document.querySelectorAll("*")].filter((e) => /dk-base|dk-frame|deck-frame|dk-stage/.test(e.className?.baseVal ?? e.className ?? "")).map((e) => [String(e.className?.baseVal ?? e.className), e.getBoundingClientRect()]).map(([c, b]) => [c, b.x, b.y, b.width, b.height]); return r; });
  const out = path.join(shots, "film");
  fs.mkdirSync(out, { recursive: true });
  frames.forEach(([, d], i) => fs.writeFileSync(path.join(out, `${String(i).padStart(4, "0")}.jpg`), Buffer.from(d, "base64")));
  fs.writeFileSync(path.join(out, "times.json"), JSON.stringify(frames.map(([t]) => t)));
  console.log(`      ${frames.length} pictures in ${(frames.at(-1)[0] - frames[0][0]).toFixed(1)} s; ${JSON.stringify(box).slice(0, 400)}`);
  const bad = fs.readFileSync(path.join(dir, "logs", "hubdeck.log"), "utf8").split("\n").filter((l) => /does not compile|panicked|\[ERROR\]/.test(l));
  check("no error in the log", bad.length === 0, bad[0]);
} catch (e) {
  check("the walk went to its end", false, e.message.split("\n")[0]);
} finally {
  await browser?.close().catch(() => {});
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exit(results.every(Boolean) ? 0 : 1);
