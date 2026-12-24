// A key's look by a Home Assistant state (jhuang0 on Discord; the owner's yes to the sketch, 2026-12-21) on a test copy
// against a Home Assistant of its own here (REST only, so the states are read every two seconds): the rule is made in the
// key's "When" tab, the door opens and shuts, the deck's look follows. The copy keeps its token in its own folder.
//   node scripts/ui/ha-rule.mjs [path to hubdeck.exe]     # a debug build needs Vite on 1460
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { clipped } from "./clipped.mjs";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-ha-rule");
const shots = path.join(root, "logs", "ha-rule");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));

const DOOR = "binary_sensor.front_door";
const home = { [DOOR]: ["Front door", "off"], "sensor.living_room": ["Living room temperature", "21.5"], "light.desk": ["Desk lamp", "on"] };
const state = (id) => ({ entity_id: id, state: home[id][1], attributes: { friendly_name: home[id][0] } });
const ha = http.createServer((q, r) => {
  const id = q.url.replace("/api/states/", "");
  const body = q.url === "/api/states" ? Object.keys(home).map(state) : home[id] ? state(id) : null;
  r.writeHead(q.headers.authorization !== "Bearer test" ? 401 : body ? 200 : 404, { "Content-Type": "application/json" });
  r.end(JSON.stringify(body));
});
await new Promise((r) => ha.listen(0, "127.0.0.1", r));

fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
for (const d of [dir, shots]) fs.mkdirSync(d, { recursive: true });
const real = path.join(process.env.APPDATA, "dev.hubdeck.app");
for (const item of ["profiles", "images", "settings.json", "placements.json", "nudges.json"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const settings = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
Object.assign(settings, { autoSwitch: false, haUrl: `http://127.0.0.1:${ha.address().port}` });
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify(settings));
fs.writeFileSync(path.join(dir, "secrets.json"), JSON.stringify({ homeassistant: "test" }));
const profile = settings.active;
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9515", HUBDECK_VIRTUAL_MODULES: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3" }, stdio: "ignore" });
for (let i = 0; i < 60 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
await sleep(1500);
const api = (route, body) => {
  const [token, port] = ["api-token", "api-http-port"].map((f) => fs.readFileSync(path.join(dir, f), "utf8").trim());
  return fetch(`http://127.0.0.1:${port}/api/${route}`, { method: body ? "POST" : "GET", headers: { Authorization: `Bearer ${token}` }, body: body ? JSON.stringify(body) : undefined }).then((r) => r.json());
};
const saved = async () => (await api(`profiles/${profile}`)).controls?.["keys.6"]?.look ?? {};
let browser;
try {
  await api(`profiles/${profile}/controls`, { control: "keys.6", binding: { action: "core.hotkey", params: { keys: "Ctrl+Alt+F8", mode: "normal" }, look: { label: "Door", icon: "lock", bg: "#222233" } } });
  await api(`profiles/${profile}/activate`, {});
  browser = await chromium.connectOverCDP("http://127.0.0.1:9515");
  let win;
  for (let i = 0; i < 40 && !win; i++) {
    win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
    if (!win) await sleep(500);
  }
  let errors = 0;
  win.setDefaultTimeout(8000);
  win.on("pageerror", (e) => (errors++, console.log("page error:", e.message)));
  await win.setViewportSize({ width: 1400, height: 950 });
  await sleep(3000);
  for (const name of [/^Not now$/, /^Got it$/, /^Skip/, /^OK$/]) {
    const b = win.getByRole("button", { name }).first();
    if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
  }
  const shown = async () => (await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("live_looks"))).looks?.["keys.6"] ?? null;
  const box = await win.locator('g.dk-ctl[data-kind="keys"][data-index="6"] .dk-hov').first().boundingBox();
  await win.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await sleep(800);
  await win.getByRole("button", { name: "Full editor" }).click();
  await sleep(1200);
  const studio = win.getByRole("region", { name: "Key editor" });
  await studio.getByRole("tab", { name: "When", exact: true }).click();
  await studio.getByRole("button", { name: "Add a rule" }).click();
  const rule = studio.getByRole("region", { name: "Rule 1" });
  await rule.getByRole("combobox", { name: "When" }).selectOption({ label: "A Home Assistant state" });
  await sleep(2500);
  await rule.locator("select").nth(1).selectOption(DOOR);
  await sleep(600);
  check("the state it has now is said", /Now: off/.test(await rule.innerText()));
  await rule.getByLabel("Icon", { exact: true }).check();
  await sleep(500);
  check("the icons open", (await rule.locator(".rule-icons").count()) === 1);
  await rule.screenshot({ path: path.join(shots, "1-icons.png") });
  await rule.getByRole("button", { name: "Change icon" }).click();
  await rule.getByLabel("Label", { exact: true }).check();
  await rule.getByLabel("Label while it holds").fill("Open!");
  await sleep(1500);
  const r = (await saved()).rules?.[0];
  check("the rule is kept", r?.when.kind === "homeAssistant" && r.when.entity === DOOR && r.when.value === "on" && r.look.icon === "bell" && r.look.label === "Open!", JSON.stringify(r));
  let s = await shown();
  check("shut: the key's own look", s?.icon === "lock" && s?.label === "Door", JSON.stringify([s?.icon, s?.label]));
  home[DOOR][1] = "on";
  await sleep(4000);
  s = await shown();
  check("open: the rule's icon, label and color", s?.icon === "bell" && s?.label === "Open!" && s?.bg === "#c0392b", JSON.stringify([s?.icon, s?.label, s?.bg]));
  await win.screenshot({ path: path.join(shots, "2-open.png") });
  await rule.screenshot({ path: path.join(shots, "2-rule.png") });
  for (const [w, h] of [[1400, 950], [1100, 720]])
    for (const look of ["dark", "light"]) {
      await win.setViewportSize({ width: w, height: h });
      await win.evaluate((l) => document.documentElement.setAttribute("data-theme", l), look);
      await sleep(500);
      const cut = (await clipped(win)).filter((x) => x.text);
      check(`nothing cut, ${w}x${h} ${look}`, !cut.length, cut.map((x) => x.text).join(" | "));
      await win.screenshot({ path: path.join(shots, `3-${w}-${look}.png`) });
    }
  home[DOOR][1] = "off";
  await sleep(4000);
  check("shut again: back", (await shown())?.icon === "lock");
  // the deck in the window, shut and open
  await win.setViewportSize({ width: 1400, height: 950 });
  await win.evaluate(() => document.documentElement.setAttribute("data-theme", "dark"));
  await win.getByRole("button", { name: "Done", exact: true }).click();
  await sleep(2500);
  const deck = async (name) => {
    const b = await win.locator('g.dk-ctl[data-kind="keys"][data-index="6"] .dk-hov').first().boundingBox();
    await win.screenshot({ path: path.join(shots, name), clip: { x: b.x - b.width * 1.25, y: b.y - b.height * 0.2, width: b.width * 3.5, height: b.height * 1.4 } });
  };
  await deck("4-shut.png");
  home[DOOR][1] = "on";
  await sleep(4500);
  await deck("4-open.png");
  check("no error in the page", errors === 0, `${errors}`);
} catch (e) {
  check("the walk ran to its end", false, e.message.split("\n").slice(0, 4).join(" "));
  await browser?.contexts()[0]?.pages()[0]?.screenshot({ path: path.join(shots, "fail.png") }).catch(() => {});
} finally {
  await browser?.close().catch(() => {});
  app.kill();
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  ha.close();
  await sleep(2000);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
console.log(`${results.filter(Boolean).length}/${results.length}`);
process.exit(results.every(Boolean) ? 0 : 1);
