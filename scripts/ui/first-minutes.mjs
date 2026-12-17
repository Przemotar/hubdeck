// The first minutes of a new user: an empty data folder, the window as it opens at its own size, a picture at every
// step. Each argument after the exe is a step: text of a button to press ("Next"), "key:0" (a key on the deck),
// "wait:3000", "until:Next" (a button that is to come, with its time). The buttons on screen are listed after each, so the next step can be chosen. A test copy (virtual
// modules, never the focus). Pictures in logs/first-minutes/.
//   node scripts/ui/first-minutes.mjs [hubdeck.exe] [step...]
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2]?.endsWith(".exe") ? process.argv[2] : path.join(root, "target", "test-build", "release", "hubdeck.exe");
const steps = process.argv.slice(process.argv[2]?.endsWith(".exe") ? 3 : 2);
const dir = path.join(os.tmpdir(), "hubdeck-first-minutes");
const shots = path.join(root, "logs", "first-minutes");
const PORT = 9490;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, shots]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const started = Date.now();
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
let browser;
try {
  for (let i = 0; i < 80 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(250);
  for (let i = 0; i < 40 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => sleep(250).then(() => null));
  let win;
  for (let i = 0; i < 40 && !win; i++) {
    win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
    if (!win) await sleep(250);
  }
  win.on("pageerror", (e) => console.log("page error:", e.message));
  await win.setViewportSize({ width: 1280, height: 820 });
  await win.waitForSelector("button");
  console.log(`first button on screen ${((Date.now() - started) / 1000).toFixed(1)} s after the start`);
  let n = 0;
  const look = async (name) => {
    await sleep(900);
    await win.screenshot({ path: path.join(shots, `${String(n++).padStart(2, "0")}-${name.replace(/[^a-z0-9]+/gi, "-").slice(0, 40)}.png`) });
    const buttons = await win.locator("button:visible").allInnerTexts();
    console.log(`${name}\n    ${[...new Set(buttons.map((b) => b.replace(/\s+/g, " ").trim()).filter(Boolean))].slice(0, 40).join(" | ")}`);
  };
  await look("start");
  for (const step of steps) {
    if (step.startsWith("wait:")) await sleep(Number(step.slice(5)));
    else if (step.startsWith("until:")) {
      const from = Date.now();
      const there = await win.locator("button:visible", { hasText: step.slice(6) }).first().waitFor({ timeout: 60000 }).then(() => true, () => false);
      console.log(`"${step.slice(6)}" ${there ? `after ${((Date.now() - from) / 1000).toFixed(1)} s` : "did not come in 60 s"}`);
    }
    else if (step.startsWith("key:")) {
      const port = read("api-http-port");
      await fetch(`http://127.0.0.1:${port}/api/test/input`, { method: "POST", headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: JSON.stringify({ kind: "keys", index: Number(step.slice(4)), gesture: "press" }) });
    } else {
      const b = win.locator("button:visible", { hasText: step }).first();
      if (!(await b.count())) {
        console.log(`no button "${step}"`);
        break;
      }
      await b.click({ timeout: 5000 }).catch((e) => console.log(`"${step}": ${e.message.split("\n")[0]}`));
    }
    await look(step);
  }
} finally {
  await browser?.close().catch(() => {});
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
console.log("on the owner's screen:", ...screenClean(dir));
