// The looks being tried (`shader-dir.txt`, `trials.json`) in the window, before the owner is told to look: a
// test copy with his profiles (window off screen) lists each in Deck look, draws it on the keys, moving, and
// says how big its pictures are with his icons (the keys' USB takes about 2.1 MB a second).
//   node scripts/ui/trials-walk.mjs [path to hubdeck.exe]
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-trials-walk");
const real = path.join(process.env.APPDATA, "dev.hubdeck.app");
const shots = path.join(root, "logs", "trials-walk");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, shots]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
for (const item of ["profiles", "images", "settings.json", "placements.json", "nudges.json", "shader-dir.txt"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9498" }, stdio: "ignore" });
for (let i = 0; i < 60 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
await sleep(1500);
const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
let browser;
try {
  browser = await chromium.connectOverCDP("http://127.0.0.1:9498");
  let win;
  for (let i = 0; i < 40 && !win; i++) {
    win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
    if (!win) await sleep(500);
  }
  await win.setViewportSize({ width: 1606, height: 1000 });
  await sleep(2500);
  for (const name of [/^(Not now|Nie teraz)$/, /^(Got it|Rozumiem)$/, /^(Skip|Pomiń)/, /^(Close|Zamknij)$/]) {
    const b = win.getByRole("button", { name }).first();
    if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
  }
  const keys = () => {
    const token = fs.readFileSync(path.join(dir, "api-token"), "utf8").trim();
    const port = fs.readFileSync(path.join(dir, "api-http-port"), "utf8").trim();
    return fetch(`http://127.0.0.1:${port}/api/deck/keys`, { headers: { Authorization: `Bearer ${token}` } }).then((r) => r.json()).then((r) => Buffer.from(r?.jpeg ?? "", "base64"));
  };
  const trials = await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("living_trials"));
  check("there are looks to try", trials.length > 0, trials.map((t) => t[1]).join(", "));
  await win.getByRole("button", { name: /^(Living deck|Żywy deck|Wygląd decku)/ }).first().click();
  await sleep(1800);
  for (const [kind, name] of trials) {
    // the tile shows the name after its group ("Test: ...")
    const tile = win.locator(".dl-tile", { has: win.locator(".dl-name", { hasText: new RegExp(`^${name.replace(/^.*?: /, "")}$`) }) }).first();
    check(`${name} is in the list`, await tile.isVisible(), await tile.locator(".dl-name").textContent({ timeout: 3000 }).catch(() => "no such tile"));
    await tile.click();
    await sleep(7000);
    const pictures = [];
    for (let i = 0; i < 8; i++) (pictures.push(await keys()), await sleep(250));
    fs.writeFileSync(path.join(shots, `${kind}.jpg`), pictures.at(-1));
    const kb = pictures.reduce((a, b) => a + b.length, 0) / pictures.length / 1024;
    check(`${name} is drawn and moves`, new Set(pictures.map((p) => p.toString("base64"))).size > 4, `${Math.round(kb)} KB a picture, about ${Math.min(25, 2100 / kb).toFixed(0)} a second over USB`);
  }
  await win.screenshot({ path: path.join(shots, "window.png") });
  const log = fs.readFileSync(path.join(dir, "logs", "hubdeck.log"), "utf8").split("\n").filter((l) => /does not compile|panicked|ERROR/.test(l) && !/missing text: effects\.canvas\.x-/.test(l));
  check("no error in the log", log.length === 0, log.slice(-3).join(" / "));
} finally {
  await browser?.close().catch(() => {});
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exit(results.every(Boolean) ? 0 : 1);
