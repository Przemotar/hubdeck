// A touch on the deck ends the screensaver: the lights and the dial take their own look back at once, not at
// the next thing that happens to draw them (2026-12-17). A test copy of its own (virtual modules, never the
// focus): the base in green, the dial with a plain face.
//   node scripts/ui/saver-touch.mjs [path to hubdeck.exe]    # default: the test build
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-saver-touch");
const PORT = 9481;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
let failed = 0;
const check = (name, ok, detail) => {
  if (!ok) failed++;
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`);
};
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = async (route, body) => {
  const r = await fetch(`http://127.0.0.1:${read("api-http-port")}/api/${route}`, { method: body ? "POST" : "GET", headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body ? JSON.stringify(body) : undefined });
  const a = await r.json();
  if (!r.ok) throw new Error(`${route}: ${JSON.stringify(a)}`);
  return a;
};
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
let browser;
try {
  for (let i = 0; i < 80 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
  await sleep(2500);
  browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
  let win;
  for (let i = 0; i < 40 && !win; i++) {
    win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
    if (!win) await sleep(500);
  }
  const invoke = (cmd, a) => win.evaluate(([c, x]) => window.__TAURI_INTERNALS__.invoke(c, x), [cmd, a ?? {}]);
  const made = await api("profiles", {
    name: "Saver touch",
    edge: "#00ff00",
    controls: { "keys.0": { action: "core.saver", params: { effect: "aurora" }, look: { label: "Saver" } }, dial: { action: "core.deckBrightness", params: {}, look: { label: "Plain", bg: "#202020" } } },
  });
  await api(`profiles/${made.profile?.id ?? made.id}/activate`, {});
  await sleep(2000);
  const lights = async () => JSON.stringify(await invoke("leds_get"));
  const before = await lights();
  await api("test/input", { kind: "keys", index: 0, gesture: "press" });
  await sleep(2000);
  const during = await lights();
  check("the screensaver dresses the lights", during !== before, `${before.slice(0, 120)} -> ${during.slice(0, 120)}`);
  await api("test/input", { kind: "keys", index: 7, gesture: "press" });
  await sleep(700);
  const after = await lights();
  check("a touch gives the lights back", after === before, after.slice(0, 160));
} finally {
  await browser?.close().catch(() => {});
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exitCode = failed ? 1 : 0;
