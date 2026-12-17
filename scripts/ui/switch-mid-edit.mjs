// The deck goes to another key or another profile while something is being edited in the window (session 55,
// 2026-12-17): what was typed is saved on the key it was typed for, Deck look and the key studio never write one
// profile's keys into another. A test copy of its own (virtual modules, never the focus).
//   node scripts/ui/switch-mid-edit.mjs [path to hubdeck.exe]    # default: the test build
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-switch-mid-edit");
const PORT = 9489;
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
  win.on("pageerror", (e) => (failed++, console.log("page error:", e.message)));
  await win.setViewportSize({ width: 1440, height: 900 });
  const invoke = (cmd, a) => win.evaluate(([c, x]) => window.__TAURI_INTERNALS__.invoke(c, x), [cmd, a ?? {}]);
  const get = (id) => invoke("profile_get", { id });
  const idOf = (m) => m.profile?.id ?? m.id;
  const key = (label, command) => ({ action: "core.media", params: { command }, look: { label } });
  const a = idOf(await api("profiles", { name: "Alpha", controls: { "keys.0": key("One", "playPause"), "keys.1": key("Two", "next"), "keys.2": key("Three", "previous") } }));
  const b = idOf(await api("profiles", { name: "Beta", controls: { "keys.0": key("Beta one", "next"), "keys.5": key("Beta six", "stop") } }));
  await api(`profiles/${a}/activate`, {});
  for (let i = 0; i < 4; i++) {
    const skip = win.getByRole("button", { name: /^(Skip|Not now|Close|Got it|Skip the tour|Later)/ }).first();
    if (await skip.count()) await skip.click({ timeout: 1500 }).catch(() => {});
    await sleep(400);
  }
  await sleep(800);
  const onDeck = (i) => win.locator(`g.dk-ctl[data-kind="keys"][data-index="${i}"] rect`).first();
  const controls = async (id) => Object.fromEntries(Object.entries((await get(id)).controls).map(([k, v]) => [k, `${v.look.label}/${v.params.command}${v.look.skin ? `/${v.look.skin}` : ""}`]));

  // --- a label typed, and another key right after it
  await onDeck(0).click();
  const label = win.locator("#look-label");
  await label.waitFor();
  await label.fill("Renamed");
  await api("test/input", { kind: "keys", index: 1, gesture: "press" });
  await sleep(1500);
  let now = await controls(a);
  check("the key pressed on the deck meanwhile keeps its own action and label", now["keys.1"] === "Two/next", JSON.stringify(now));
  check("the typed label is on the key it was typed for", now["keys.0"] === "Renamed/playPause", now["keys.0"]);

  // --- a label typed, and another profile right after it
  await onDeck(0).click();
  await sleep(600);
  await label.fill("Again");
  await api(`profiles/${b}/activate`, {});
  await sleep(1500);
  check("another profile's key is not written over", (await controls(b))["keys.0"] === "Beta one/next", (await controls(b))["keys.0"]);
  check("and the label is on its own", (await controls(a))["keys.0"] === "Again/playPause", (await controls(a))["keys.0"]);

  // --- Deck look: a key style tried on Alpha, the deck goes to Beta, Discard
  await api(`profiles/${a}/activate`, {});
  await sleep(600);
  await win.locator('button.dk-chip[data-guide="living"]').click();
  const look = win.locator(".dl-tile.dl-el");
  await look.first().waitFor();
  const before = await controls(a);
  await look.nth(2).click();
  await sleep(700);
  check("the style is worn while it is tried", JSON.stringify(await controls(a)) !== JSON.stringify(before));
  await api(`profiles/${b}/activate`, {});
  await sleep(900);
  const beta = await controls(b);
  await win.getByRole("button", { name: "Discard changes" }).first().click();
  await sleep(900);
  check("Discard leaves the other profile's keys alone", JSON.stringify(await controls(b)) === JSON.stringify(beta), JSON.stringify(await controls(b)));
  check("and gives the first its keys back", JSON.stringify(await controls(a)) === JSON.stringify(before), JSON.stringify(await controls(a)));
  await win.keyboard.press("Escape");
  await sleep(500);

  // --- the key studio open on Alpha's first key, the deck goes to Beta
  await api(`profiles/${a}/activate`, {});
  await sleep(600);
  await onDeck(0).click();
  await sleep(500);
  const studio = win.getByRole("button", { name: /full editor|Open the editor|Larger editor|editor/i }).first();
  await studio.click();
  await sleep(800);
  const open = await win.locator(".studio-chip").count();
  await api(`profiles/${b}/activate`, {});
  await sleep(900);
  const field = win.locator('.key-studio input[type="text"], .studio input.input').first();
  if (await field.count()) {
    await field.fill("From Alpha").catch(() => {});
    await sleep(900);
  }
  const six = await controls(b);
  check("the studio of one profile writes nothing into another", open > 0 && !JSON.stringify(six).includes("Again") && six["keys.5"] === "Beta six/stop", `${open} chips; ${JSON.stringify(six)}`);
} catch (e) {
  failed++;
  console.log("stopped:", e.message.split("\n")[0]);
} finally {
  await browser?.close().catch(() => {});
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exitCode = failed ? 1 : 0;
