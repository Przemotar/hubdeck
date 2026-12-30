// The Star Citizen makers' StarDeck plugin in a test copy (virtual modules, off screen), without the game: it installs,
// connects, and its keys and dials draw OFFLINE. Running it accepts the makers' terms (docs/ROADMAP.md > Star Citizen).
//   node scripts/ui/stardeck.mjs <hubdeck.exe> <StarDeck.streamDeckPlugin> [out-dir]
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const [exe, file, given] = process.argv.slice(2).map((p) => path.resolve(p));
const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", ".."), out = given ?? path.join(root, "logs", "stardeck");
const dir = path.join(os.tmpdir(), "hubdeck-stardeck"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const ID = "com.cloudimperiumgames.stardeck", names = ["trigger", "state-toggle", "gauge", "boost", "master-mode", "operator-mode", "quantum-drive", "navigation", "mission", "flight-instrument", "pilot", "ship-status", "page-nav", "annunciator", "status"];
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "s.json"), JSON.stringify({ id: "s", name: "Star", apps: [], controls: {} }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "s", fallback: "s" }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9473" }, stdio: "ignore" });
let bad = 0, browser;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const done = () => (spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]), check("nothing came up on the owner's screen", ...screenClean(dir)), process.exit(bad ? 1 : 0));
setTimeout(() => (check("the walk ends in time", false), done()), 120000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const log = () => fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
const save = async (name) => { for (const s of ["dial", "keys"]) { const p = await api("GET", `deck/${s}`); if (p.jpeg) fs.writeFileSync(path.join(out, `${name}-${s}.jpg`), Buffer.from(p.jpeg, "base64")); } };
try {
  for (let i = 0; i < 160 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(250);
  for (let i = 0; i < 60 && !browser; i++) browser = await chromium.connectOverCDP("http://127.0.0.1:9473").catch(() => sleep(250).then(() => null));
  let win;
  for (let i = 0; i < 60 && !win; i++) (win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))) || (await sleep(250));
  await sleep(2500);
  const invoke = (cmd, args) => win.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a).then((v) => ({ v }), (e) => ({ e: String(e) })), [cmd, args ?? {}]);
  const put = await invoke("sd_install", { path: file });
  check("it installs", !put.e, put.e ?? put.v);
  for (let i = 0; i < 60 && !log().includes(`plugin ${put.v} connected`); i++) await sleep(500);
  check("it starts and connects", log().includes(`plugin ${put.v} connected`));
  const actions = (await invoke("actions_list")).v?.actions.filter((a) => a.id.startsWith(`${put.v}/`)) ?? [];
  check("its actions are in the library", actions.length === 22, `${actions.length}`);
  const id = (n) => actions.find((a) => a.id.endsWith(`.${n}`))?.id;
  for (const [i, n] of names.entries()) { const r = await api("POST", "profiles/s/controls", { control: `keys.${i}`, binding: { action: id(n), params: {}, look: {} } }); if (!r.ok) check(`${n} on a key`, false, JSON.stringify(r)); }
  await api("POST", "profiles/s/controls", { control: "dial", binding: { action: id("encoder-instruments"), params: {}, look: {} } });
  await sleep(6000);
  await save("offline");
  await api("POST", "test/input", { kind: "keys", index: 0, gesture: "press" });
  await api("POST", "test/input", { kind: "dial", index: 0, gesture: "turn", value: 1 });
  await sleep(1500);
  await save("after-a-press");
  // the way a person takes: Services, plugins > Installed plugins > the plugin's card
  await win.setViewportSize({ width: 1280, height: 820 });
  await win.evaluate(() => localStorage.setItem("hubdeck.whatsNewSeen", "99.0"));
  for (let i = 0; i < 3 && (await win.locator(".sheet-backdrop, .confirm-backdrop, .wn").count()); i++) (await win.keyboard.press("Escape"), await sleep(400));
  await win.locator('[data-place="services"]').click({ timeout: 8000 });
  await sleep(600);
  await win.screenshot({ path: path.join(out, "services.png") });
  await win.getByText("Installed plugins", { exact: true }).first().click({ timeout: 5000 });
  await sleep(2500);
  const use = win.getByRole("button", { name: "Use its layout" });
  check("the card offers it", await use.first().isVisible().catch(() => false));
  await use.first().scrollIntoViewIfNeeded({ timeout: 4000 }).catch(() => {});
  await win.screenshot({ path: path.join(out, "card.png") });
  const made = await invoke("sd_layout_make", { plugin: put.v });
  check("its own layout becomes a profile, on the deck", !made.e, made.e ?? "");
  const prof = await api("GET", `profiles/${made.v}`);
  check("seven pages, and it comes up with the game", prof.pages?.length === 6 && prof.apps?.includes("StarCitizen.exe"), `${["(main)", ...(prof.pages ?? []).map((p) => p.name)].join(", ")}; ${Object.keys(prof.controls ?? {}).length} keys; ${prof.apps}`);
  await sleep(6000);
  await save("layout");
  // the key that goes to another page: the plugin asks HubDeck for it
  const nav = Object.entries(prof.controls ?? {}).filter(([c, b]) => /^keys\./.test(c) && b.action.endsWith(".page-nav"));
  for (const [c] of nav) await api("POST", "test/input", { kind: "keys", index: Number(c.slice(5)), gesture: "press" });
  await sleep(2500);
  const page = (await api("GET", "state")).page;
  check("its page key turns the page", !!page, `${nav.map(([c]) => c)} -> ${page}`);
  await save("next-page");
  const pid = spawnSync("powershell", ["-NoProfile", "-c", "Get-Process sc-streamdeck -ErrorAction SilentlyContinue | ForEach-Object { '{0} {1:N1} s cpu {2:N0} MB' -f $_.Id, $_.CPU, ($_.WorkingSet64/1MB) }"]).stdout.toString().trim();
  check("its program runs on", !!pid, pid);
  const lines = log().split("\n").filter((l) => /stardeck|streamdeck/i.test(l));
  fs.writeFileSync(path.join(out, "log.txt"), lines.join("\n"));
  const wrong = log().split("\n").filter((l) => /panicked|ERROR/.test(l) && !l.includes("wgpu_hal"));
  check("no error in the log", !wrong.length, wrong[0]?.slice(0, 200) ?? "");
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
}
done();
