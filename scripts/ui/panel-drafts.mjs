// A panel left open keeps what others changed meanwhile (session 55, 2026-12-17): profile settings after
// "Fill with suggestions", a name or a colour not yet saved when the panel is closed by a click beside it, the
// deck's brightness turned on the hardware while the Screensaver panel is open, and "Preview on the deck" for a
// preset. A test copy of its own (virtual modules, never the focus).
//   node scripts/ui/panel-drafts.mjs [path to hubdeck.exe]    # default: the test build
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-panel-drafts");
const PORT = 9487;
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
  await win.setViewportSize({ width: 1280, height: 800 });
  const invoke = (cmd, a) => win.evaluate(([c, x]) => window.__TAURI_INTERNALS__.invoke(c, x), [cmd, a ?? {}]);
  const made = await api("profiles", {
    name: "Drafts",
    controls: { "keys.0": { action: "core.deckBrightness", params: { level: 40 }, look: { label: "Level" } }, dial: { action: "core.deckBrightness", params: {}, look: { label: "Deck" } } },
  });
  const id = made.profile?.id ?? made.id;
  await api(`profiles/${id}/activate`, {});
  await invoke("settings_set", { onboarded: true }).catch(() => {});
  // the first start's pages out of the way
  for (let i = 0; i < 4; i++) {
    const skip = win.getByRole("button", { name: /^(Skip|Not now|Close|Got it|Skip the tour|Later)/ }).first();
    if (await skip.count()) await skip.click({ timeout: 1500 }).catch(() => {});
    await sleep(400);
  }
  const saved = () => invoke("profile_get", { id });
  const tab = win.locator(".tabs-row .tab.is-active");
  const sheet = win.locator(".sheet");
  // beside the sheet, as a user closes it
  const beside = () => win.mouse.click(20, 700);

  // --- profile settings: "Fill", then a new name
  await tab.click();
  await sheet.waitFor();
  const name = win.locator("#profile-name");
  await sheet.getByRole("button", { name: "Fill empty controls" }).or(sheet.locator(".btn-grid .tool").first()).first().click();
  await sleep(800);
  const filled = Object.keys((await saved()).controls).length;
  check("Fill puts keys on the profile", filled > 2, `${filled} controls`);
  await name.fill("Drafts two");
  await name.blur();
  await sleep(800);
  const after = await saved();
  check("a new name keeps them", after.name === "Drafts two" && Object.keys(after.controls).length === filled, `${after.name}, ${Object.keys(after.controls).length} controls`);

  // --- a name typed, then a click beside the panel
  await name.fill("Drafts three");
  await beside();
  await sleep(800);
  check("a click beside the panel closes it", (await sheet.count()) === 0);
  check("the typed name is kept", (await saved()).name === "Drafts three", (await saved()).name);

  // --- a name typed, then Escape
  await tab.click();
  await sheet.waitFor();
  await name.fill("Drafts four");
  await name.press("Escape");
  await sleep(800);
  check("Escape keeps it too", (await saved()).name === "Drafts four", `${(await saved()).name}, panel open: ${await sheet.count()}`);
  if (await sheet.count()) await beside();

  // --- the edge's colour, then a click beside the panel
  await win.locator('button.dk-chip[data-guide="edge"]').or(win.getByRole("button", { name: /^Edge/ })).first().click();
  await sheet.waitFor();
  await sheet.getByRole("radio").nth(1).click();
  await sleep(500);
  const colour = sheet.locator('input[type="color"]').first();
  await colour.focus();
  await colour.evaluate((el) => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(el, "#12ab34");
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  });
  await sleep(200);
  await beside();
  await sleep(800);
  check("the edge's colour is kept", (await saved()).edge === "#12ab34", (await saved()).edge);

  // --- the deck's brightness changed on the deck while the Screensaver panel is open
  await win.locator('button.dk-chip[data-guide="saver"]').click();
  const panel = win.locator("aside.living-panel");
  await panel.waitFor();
  await sleep(600);
  const was = (await invoke("screens_get")).brightness;
  for (let i = 0; i < 3; i++) await api("test/input", { kind: "dial", index: 0, gesture: "turn", value: -5 }).catch((e) => console.log("turn:", e.message));
  await api("test/input", { kind: "keys", index: 0, gesture: "press" });
  await sleep(800);
  const turned = (await invoke("screens_get")).brightness;
  check("the deck changes its brightness", turned !== was, `${was} -> ${turned}`);
  await panel.getByRole("radio", { name: /Aurora/ }).first().click();
  await sleep(800);
  const left = await invoke("screens_get");
  check("picking a screensaver leaves the brightness", left.brightness === turned && left.saver === "aurora", `${left.brightness}, ${left.saver}`);

  // --- "Preview on the deck" with a preset
  const bright = async () => Buffer.from((await api("deck/keys")).jpeg, "base64");
  await panel.getByRole("radio", { name: /Nebula|Fuji|Matrix/ }).first().click();
  await sleep(800);
  await invoke("saver_end").catch(() => {});
  await sleep(1500);
  const still = await bright();
  await panel.getByRole("button", { name: "Preview on the deck" }).click();
  await sleep(3000);
  const a = await bright();
  await sleep(700);
  const b = await bright();
  fs.writeFileSync(path.join(dir, "saver-still.jpg"), still);
  fs.writeFileSync(path.join(dir, "saver-preview.jpg"), a);
  check("the preview draws the preset (its pictures move)", !a.equals(still) && !a.equals(b), `${still.length} -> ${a.length}, ${b.length} bytes; ${(await invoke("screens_get")).saver}`);
} catch (e) {
  failed++;
  console.log("stopped:", e.message);
} finally {
  await browser?.close().catch(() => {});
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exitCode = failed ? 1 : 0;
