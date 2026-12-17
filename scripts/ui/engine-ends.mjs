// What ends is over (session 55, 2026-12-17): picking another profile, in the window or with a key, ends a try and
// is not said to be "interrupted by a restart"; a plugin that stops takes its picture over the keys and its lights
// along; a two-state Stream Deck key comes back from another page as it was left. A test copy of its own (virtual
// modules, never the focus).
//   node scripts/ui/engine-ends.mjs [path to hubdeck.exe]    # default: the test build
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-engine-ends");
const PORT = 9488;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
// a plugin that covers the keys and lights the base's edge, then crashes; started again it does nothing
const crash = path.join(dir, "plugins", "crash");
fs.mkdirSync(crash, { recursive: true });
fs.writeFileSync(path.join(crash, "manifest.json"), JSON.stringify({ id: "dev.hubdeck.test.crash", name: "Crash test", version: "1.0.0", command: "node plugin.js", permissions: [], actions: [] }));
fs.writeFileSync(
  path.join(crash, "plugin.js"),
  `const fs = require("fs");
const { HUBDECK_PORT: port, HUBDECK_PLUGIN: plugin, HUBDECK_TOKEN: token } = process.env;
const ws = new WebSocket("ws://127.0.0.1:" + port), send = (m) => ws.send(JSON.stringify(m));
ws.onclose = () => process.exit(0);
ws.onopen = () => {
  send({ event: "register", plugin, token });
  if (fs.existsSync("ran")) return;
  const wait = setInterval(() => {
    if (!fs.existsSync("go")) return;
    clearInterval(wait);
    fs.writeFileSync("ran", "");
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#ff0000"/></svg>';
    send({ event: "setPanelImage", image: "data:image/svg+xml;base64," + Buffer.from(svg).toString("base64") });
    send({ event: "setLed", context: "base", color: "#ff00ff" });
    setTimeout(() => process.exit(1), 3000);
  }, 200);
};
`,
);
// a Stream Deck plugin with a two-state key that sets nothing itself
const UUID = "dev.hubdeck.test.twostate";
const two = path.join(dir, "plugins", `${UUID}.sdPlugin`);
fs.mkdirSync(two, { recursive: true });
fs.writeFileSync(
  path.join(two, "manifest.json"),
  JSON.stringify({ Name: "Two states", UUID, Version: "1.0.0", SDKVersion: 2, Author: "HubDeck test", Description: "x", Icon: "icon", CodePath: "plugin.js", Nodejs: { Version: "20" }, OS: [{ Platform: "windows", MinimumVersion: "10" }, { Platform: "mac", MinimumVersion: "10.15" }], Software: { MinimumVersion: "6.0" }, Actions: [{ UUID: `${UUID}.key`, Name: "Two", Icon: "icon", States: [{ Title: "First" }, { Title: "Second" }] }] }),
);
fs.writeFileSync(path.join(two, "plugin.js"), `const a = process.argv, get = (k) => a[a.indexOf(k) + 1]; const ws = new WebSocket("ws://127.0.0.1:" + get("-port")); ws.onopen = () => ws.send(JSON.stringify({ event: get("-registerEvent"), uuid: get("-pluginUUID") }));`);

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
  const state = () => invoke("engine_state");
  const idOf = (m) => m.profile?.id ?? m.id;
  const press = (index) => api("test/input", { kind: "keys", index, gesture: "press" });
  const home = idOf(await api("profiles", { name: "Home", controls: { "keys.0": { action: "core.mic", params: {}, look: { label: "Mic" } } } }));
  await api(`profiles/${home}/activate`, {});

  // --- a try and another profile
  const preset = (await invoke("presets_list")).find((p) => !p.test).id;
  const draft = (await invoke("preset_add", { id: preset, kinds: null, draft: true })).id;
  await invoke("bindings_set", { profile: draft, bindings: { "keys.0": { action: "core.profile", params: { which: "named", profile: home }, look: {} } } });
  await invoke("profile_try", { id: draft });
  check("the draft is tried", (await state()).trying === draft);
  await api(`profiles/${home}/activate`, {});
  let s = await state();
  check("picking a profile in the window ends it, with nothing to put back", !s.trying && !s.interruptedTry && s.active === home, JSON.stringify([s.trying, s.interruptedTry]));
  await invoke("profile_try", { id: draft });
  await sleep(500);
  await press(0);
  await sleep(800);
  s = await state();
  check("a key that goes to a profile ends it too", !s.trying && !s.interruptedTry && s.active === home, JSON.stringify([s.trying, s.interruptedTry, s.active === home]));

  // --- a plugin that crashes
  const edge = async () => JSON.stringify(Object.entries(await invoke("leds_get")).filter(([k]) => k.startsWith("base")));
  const keys = async () => (await api("deck/keys")).jpeg;
  await sleep(1000);
  const [light, picture] = [await edge(), await keys()];
  fs.writeFileSync(path.join(crash, "go"), "");
  await sleep(1800);
  check("the plugin covers the keys and lights the edge", (await keys()) !== picture && /ff00ff/i.test(await edge()), await edge());
  await sleep(4500);
  check("after its crash the keys are back", (await keys()) === picture);
  check("and the edge's light", (await edge()) === light && !/ff00ff/i.test(await edge()), await edge());

  // --- a two-state key over a change of page
  await invoke("bindings_set", { profile: home, bindings: { "keys.1": { action: `${UUID}/${UUID}.key`, params: {}, look: {} } } });
  const other = (await invoke("page_create", { profile: home, name: "Two", from: null })).id;
  await invoke("page_set", { page: null });
  await sleep(1500);
  const look = async () => (await invoke("live_looks")).looks?.["keys.1"]?.label;
  const first = await look();
  await press(1);
  await sleep(700);
  const pressed = await look();
  await invoke("page_set", { page: other });
  await sleep(700);
  await invoke("page_set", { page: null });
  await sleep(1000);
  check("a two-state key is as it was left after another page", first === "First" && pressed === "Second" && (await look()) === "Second", `${first}, ${pressed}, ${await look()}`);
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
