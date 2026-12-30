// The lists on a Stream Deck plugin's settings page (Voicemod 6.0.8, Helium.exe on Discord, 2026-12-29): the plugin
// answers its page with `"action": null`, as Elgato's older JavaScript library does, and the page listens for
// `<action>.sendToPropertyInspector`. A made-up HTML plugin with the same habits, its page opened in the window as a
// user does; a test copy of its own (virtual modules, never the focus).
//   node scripts/ui/plugin-lists.mjs [path to hubdeck.exe] [port]    # default: the test build
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const PORT = process.argv[3] ?? "9487";
const dir = path.join(os.tmpdir(), `hubdeck-plugin-lists-${PORT}`);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
const UUID = "dev.hubdeck.test.lists", ACTION = `${UUID}.voice`;
const plugin = path.join(dir, "plugins", `${UUID}.sdPlugin`);
fs.mkdirSync(plugin, { recursive: true });
fs.writeFileSync(path.join(plugin, "manifest.json"), JSON.stringify({
  Name: "Lists test", UUID, Version: "1.0.0", SDKVersion: 2, Author: "HubDeck test", Description: "Fills its page's list", Icon: "icon", CodePath: "app.html",
  OS: [{ Platform: "windows", MinimumVersion: "10" }, { Platform: "mac", MinimumVersion: "10.15" }], Software: { MinimumVersion: "5.0" },
  Actions: [{ UUID: ACTION, Name: "Voice", Icon: "icon", States: [{ Title: "Voice" }], PropertyInspectorPath: "pi.html" }],
}));
const connect = (body) => `<script>function connectElgatoStreamDeckSocket(port, uuid, event, info, actionInfo) {
  const ws = new WebSocket("ws://127.0.0.1:" + port), act = actionInfo && JSON.parse(actionInfo).action;
  ws.onopen = () => { ws.send(JSON.stringify({ event, uuid })); if (act) ws.send(JSON.stringify({ context: uuid, event: "sendToPlugin", action: act, payload: { action: "getVoices" } })); };
  ws.onmessage = (m) => { const e = JSON.parse(m.data), name = e.action ? e.action + "." + e.event : e.event; ${body} };
}</script>`;
fs.writeFileSync(path.join(plugin, "app.html"), `<!doctype html>${connect(`if (e.event === "sendToPlugin") ws.send(JSON.stringify({ context: e.context, event: "sendToPropertyInspector", action: null, payload: { voices: ["Robot", "Cave", "Alien"] } }));`)}`);
fs.writeFileSync(path.join(plugin, "pi.html"), `<!doctype html><body><select id="voices"></select>${connect(`if (name === "${ACTION}.sendToPropertyInspector") for (const v of e.payload.voices) document.getElementById("voices").append(new Option(v));`)}</body>`);

let failed = 0;
const check = (name, ok, detail) => (ok || failed++, console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const until = async (f, ms) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(400)) { const r = await Promise.resolve().then(f).catch(() => null); if (r) return r; } return null; };
// past the first start, so that the window shows the deck
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, language: "en" }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: PORT }, stdio: "ignore" });
let browser;
try {
  if (!(await until(() => fs.existsSync(path.join(dir, "api-http-port")), 60000))) throw new Error("the test copy did not start");
  browser = await until(() => chromium.connectOverCDP(`http://127.0.0.1:${PORT}`), 60000);
  const win = await until(() => browser.contexts()[0].pages().find((p) => /tauri.localhost/.test(p.url())), 30000);
  await win.setViewportSize({ width: 1280, height: 800 });
  const api = (route, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${route}`, { method: "POST", headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: JSON.stringify(body) }).then((r) => r.json());
  const made = await api("profiles", { name: "Lists", controls: { "keys.14": { action: `${UUID}/${ACTION}`, params: {}, look: {} } } });
  await api(`profiles/${made.profile?.id ?? made.id}/activate`, {});
  const frame = await until(async () => {
    await win.locator('g.dk-ctl[aria-label^="Key 15"], g.dk-ctl[aria-label^="Klawisz 15"]').first().dispatchEvent("click");
    return win.frames().find((f) => f.url().includes("pi.html"));
  }, 40000);
  check("the plugin's settings page opens", !!frame);
  if (!frame) await win.screenshot({ path: path.join(root, "logs", `plugin-lists-${PORT}.png`) });
  const names = await until(async () => { const v = await frame.locator("#voices option").allTextContents(); return v.length ? v : null; }, 10000);
  check("its list is filled", names?.join() === "Robot,Cave,Alien", names?.join() ?? "empty");
} catch (e) {
  check("the walk went to its end", false, e.message.split("\n")[0]);
} finally {
  await browser?.close().catch(() => {});
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exitCode = failed ? 1 : 0;
