// The screensaver's clock on the dial (2026-12-21): its colon beats, also over a page where nothing else moves; a preset
// with a scene for the dial has it behind the clock, unless the dial's switch is off. A test copy with virtual modules.
//   node scripts/ui/saver-clock.mjs [path to hubdeck.exe] [folder for the pictures]    # default: the test build
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const [given, out = path.join(os.tmpdir(), "hubdeck-saver-clock-shots")] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });
const exe = given ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-saver-clock");
const PORT = 9482;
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
  for (let i = 0; i < 3 && (await win.locator(".sheet-backdrop, .confirm-backdrop, .wn").count()); i++) (await win.keyboard.press("Escape"), await sleep(500));
  // nothing on this page moves by itself: there the screensaver once stood still and its clock kept the minute it began
  const make = async (name, effects) => {
    const made = await api("profiles", { name, ...(effects ? { effects } : {}), controls: { "keys.0": { action: "core.hotkey", params: { keys: "F13" }, look: { label: "Plain" } }, dial: { action: "core.deckBrightness", params: {}, look: { label: "Plain", bg: "#202020" } } } });
    await api(`profiles/${made.profile?.id ?? made.id}/activate`, {});
    await sleep(1500);
  };
  // the dial's picture as the window mirrors it, for 3 s: how many differ
  const dial = async (name) => {
    const seen = new Set();
    for (let i = 0; i < 20; i++) {
      // a blob of its own for each picture
      const src = await win.evaluate(async () => {
        const at = [...document.querySelectorAll(".dk image")].map((e) => e.getAttribute("href") ?? "").filter((h) => /^(blob|data):/.test(h)).at(-1);
        if (!at) return "";
        const bytes = new Uint8Array(await (await fetch(at)).arrayBuffer().catch(() => new ArrayBuffer(0)));
        return btoa(String.fromCharCode(...bytes));
      }).catch(() => "");
      if (src) {
        if (!seen.size) fs.writeFileSync(path.join(out, `${name}.jpg`), Buffer.from(src, "base64"));
        seen.add(src);
      }
      await sleep(150);
    }
    return seen.size;
  };
  console.log("pictures in the drawing:", await win.evaluate(() => [...document.querySelectorAll(".dk image")].map((e) => (e.getAttribute("href") ?? "").slice(0, 30)).join(" ")));
  const layers = [{ kind: "clockwork" }];
  await make("Still");
  check("the page itself stands still", (await dial("still")) <= 1);
  await invoke("saver_try", { effect: "aurora", layers: null });
  await sleep(2500);
  const plain = await dial("aurora");
  check("the clock beats on black, over a page where nothing moves", plain >= 5 && plain <= 8, `${plain} pictures in 3 s`);
  await invoke("saver_try", { effect: "preset:clockwork", layers });
  await sleep(4000);
  const scene = await dial("clockwork");
  check("the preset's scene moves behind the clock", scene >= 12, `${scene} pictures in 3 s`);
  await invoke("saver_end");
  await sleep(1500);
  check("after a touch the dial is its own again", (await dial("after")) <= 1);
  await make("Scene off", { layers, dial: false });
  await invoke("saver_try", { effect: "preset:clockwork", layers });
  await sleep(4000);
  const off = await dial("clockwork-off");
  check("with the dial's switch off the clock stands on black", off >= 5 && off <= 8, `${off} pictures in 3 s`);
} finally {
  await browser?.close().catch(() => {});
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exitCode = failed ? 1 : 0;
