// A graphics driver that ends HubDeck (a user's Intel card, 2026-12-20; a Radeon RX 550 on several scenes, 2026-12-28): on a test copy the
// program ends at the scene named in HUBDECK_GPU_DIES. It ends on one scene, then on another; the third run lives with a scene on the deck, leaves
// the card alone and the window says so. A run that is quit in time leaves no note.
//   node scripts/ui/gpu-dies.mjs [path to hubdeck.exe]
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-gpu-dies");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
fs.mkdirSync(dir, { recursive: true });
const note = path.join(dir, "gpu-trouble.json");
const log = () => (fs.existsSync(path.join(dir, "logs")) ? fs.readdirSync(path.join(dir, "logs")).filter((f) => f.endsWith(".log")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("") : "");
const wear = (kind) => {
  fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
  fs.writeFileSync(path.join(dir, "profiles", "s.json"), JSON.stringify({ version: 1, id: "s", name: "Scene", apps: [], pages: [], controls: { "keys.0": { action: "core.media", params: { command: "playPause" }, look: { label: "Play", icon: "play" } } }, effects: { layers: [{ kind }], theme: kind } }));
  fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, autoProfiles: false, active: "s", fallback: "s", language: "en" }));
};
const running = [];
const start = (port, dies) => {
  const app = spawn(exe, ["--hidden"], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: port, HUBDECK_VIRTUAL_MODULES: "base@6.1.4.4,keys@6.2.3", ...(dies ? { HUBDECK_GPU_DIES: dies } : {}) }, stdio: "ignore" });
  app.ended = new Promise((r) => app.on("exit", (code) => r(code)));
  running.push(app);
  return app;
};
const within = (app, ms) => Promise.race([app.ended.then(() => true), sleep(ms).then(() => false)]);
const noted = () => (fs.existsSync(note) ? JSON.parse(fs.readFileSync(note, "utf8")) : null);
const quit = async (app) => {
  const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
  await fetch(`http://127.0.0.1:${read("api-http-port")}/api/quit`, { method: "POST", headers: { Authorization: `Bearer ${read("api-token")}` } }).catch(() => {});
  return within(app, 8000);
};

wear("midnightriver");
const first = start("9511", "midnightriver");
check("the first run ends at the scene on the deck", await within(first, 40000));
check("and leaves its name", noted()?.running.includes("midnightriver"), JSON.stringify(noted()));
await sleep(1500);
wear("tokyorain");
const second = start("9512", "tokyorain");
check("the second ends at another scene", await within(second, 40000));
check("the first end is kept", noted()?.ends.length === 1 && noted().running.includes("tokyorain"), JSON.stringify(noted()));
check("nothing was compiled ahead after it", !/scene programs compiled ahead/.test(log()));
await sleep(1500);
const third = start("9513", "tokyorain");
check("the third lives, with the same scene on the deck", !(await within(third, 25000)));
check("the log says why", /worked on .*midnightriver.*, then on .*tokyorain.*; the graphics card is left alone until the next version/.test(log()));
let browser;
try {
  for (let i = 0; i < 40 && !browser; i++) browser = await chromium.connectOverCDP("http://127.0.0.1:9513").catch(() => sleep(500).then(() => null));
  const page = browser.contexts()[0].pages().find((p) => /localhost/.test(p.url()));
  page.setDefaultTimeout(10000);
  await page.evaluate(() => (localStorage.setItem("hubdeck.whatsNewSeen", "99.0"), localStorage.setItem("hubdeck.language", "en"), 0));
  await page.reload();
  await page.locator('[data-place="look"]').click();
  await page.getByText(/leaves the card alone/).first().waitFor();
  check("the window says so in Look", true);
} catch (e) {
  check("the window says so in Look", false, e.message.split("\n")[0]);
}
await browser?.close().catch(() => {});
check("the third ends when it is quit", await quit(third));
fs.rmSync(note, { force: true });
await sleep(1500);
const fourth = start("9514");
await within(fourth, 11000);
check("a run that is quit in the middle ends", await quit(fourth));
check("and leaves no note", !fs.existsSync(note), JSON.stringify(noted()));
for (const p of running) spawn("taskkill", ["/F", "/T", "/PID", String(p.pid)]);
console.log(`${results.filter(Boolean).length}/${results.length}`);
process.exit(results.every(Boolean) ? 0 : 1);
