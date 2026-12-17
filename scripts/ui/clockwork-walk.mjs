// The clockwork on the whole device, on a test copy with the owner's profiles (window off screen): the
// preset put on as Deck look puts it, its scene behind the dial's face (Mochi, a plain face, a clock, a
// cover), the lights' answer to a press, and what it costs: pictures a second of keys and dial, CPU.
//   node scripts/ui/clockwork-walk.mjs [path to hubdeck.exe]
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
  await sleep(21000);
  console.log(`      before: ${rates()}`);
  await invoke("effects_try", { effects: preset });
  const keep = setInterval(() => invoke("effects_try", { effects: preset }).catch(() => {}), 4000);
  await sleep(24000);
  const now = rates();
  console.log(`      clockwork, his dial: ${now}`);
  const dial = Number(now.match(/dial [\d.]+\/s of ([\d.]+)/)?.[1] ?? 0);
  const keysNow = Number(now.match(/sent of ([\d.]+) drawn/)?.[1] ?? 0);
  check("the dial moves and the keys keep their pace", dial > 15 && keysNow > 23, `dial ${dial}, keys ${keysNow} pictures a second`);
  await sleep(50000);
  console.log(`      the same after 50 s more (Mochi's loop kept): ${rates()}`);
  await win.screenshot({ path: path.join(shots, "window.png") });
  const deck = win.locator(".dk-module.is-dial, [data-kind=dial], .dk-dial").first();
  if (await deck.count()) await deck.screenshot({ path: path.join(shots, "dial.png") }).catch(() => {});
  const leds = async () => (await invoke("leds_get"))?.base?.[0] ?? null;
  const calm = JSON.stringify(await invoke("leds_get"));
  await invoke("effects_press", { key: 6 }); // the scene answers, no action runs
  const seen = new Set();
  for (let i = 0; i < 14; i++) (seen.add(JSON.stringify(await invoke("leds_get"))), await sleep(40));
  await sleep(1200);
  check("the lights answer a press and settle", seen.size >= 3 && JSON.stringify(await invoke("leds_get")) === calm, `${seen.size} steps seen; at rest ${calm.slice(0, 160)}`);
  clearInterval(keep);
  await invoke("effects_try", { effects: null });
  await sleep(21000);
  console.log(`      after: ${rates()}`);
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
