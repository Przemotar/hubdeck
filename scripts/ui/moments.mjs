// The moments on the dial, on a test copy (virtual modules, off screen): a Claude Code session that waits takes the dial,
// a press lets it go, one that works again leaves by itself, a timer that rang gets a minute more by a turn, two wait and a
// turn looks through them, the dial is the user's again after, Look > Motion switches them off.
// Not here: a call, a player and a browser's download, which a test copy does not hear.
//   node scripts/ui/moments.mjs [hubdeck.exe] [out-dir]
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe"));
const out = path.resolve(process.argv[3] ?? path.join(root, "logs", "moments"));
const dir = path.join(os.tmpdir(), "hubdeck-moments"), PORT = 9497, sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const controls = { dial: { action: "core.volume", params: { target: "system" }, look: { label: "Mine" } }, "keys.3": { action: "core.timer", params: { minutes: 0.05, sound: "off" }, look: { label: "Tea" } }, "keys.5": { action: "core.saver", params: { effect: "aurora" }, look: { label: "Saver" } } };
fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
fs.writeFileSync(path.join(dir, "profiles", "m.json"), JSON.stringify({ id: "m", name: "Moments", controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "m", fallback: "m", motion: { moments: { claude: true } } }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
let bad = 0, browser;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
setTimeout(() => (console.log("FAIL  the walk took over 100 s"), spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]), process.exit(1)), 100000);
try {
  for (let i = 0; i < 120 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(250);
  for (let i = 0; i < 60 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => sleep(250).then(() => null));
  const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
  const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
  const input = (kind, index, gesture, value) => api("POST", "test/input", { kind, index, gesture, value }), moment = () => api("GET", "test/moment");
  const until = async (f, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(120)) if (await f()) return true; return false; };
  const is = (kind) => until(async () => (await moment()).kind === kind);
  const claude = (session, hook, project = "alpha") => api("POST", "agent", { session, hook, cwd: `C:/work/${project}` });
  const picture = async (n) => { await sleep(400); const d = await api("GET", "deck/dial"); if (d.jpeg) fs.writeFileSync(path.join(out, `${n}.jpg`), Buffer.from(d.jpeg, "base64")); return d.jpeg; };
  let win;
  for (let i = 0; i < 60 && !win; i++) (win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost/.test(p.url()))) || (await sleep(250));
  await sleep(2500);
  console.log("profile:", (await api("GET", "state")).active);
  check("nothing waits: the dial is the user's", (await moment()).kind === null);
  const mine = await picture("0-mine");
  await claude("a", "Stop");
  check("a session that waits takes the dial", await is("claude"));
  check("its picture is on the dial", (await picture("1-claude")) !== mine);
  await claude("a", "UserPromptSubmit");
  check("it works again: the moment goes by itself", await is(null));
  await claude("a", "Stop");
  await is("claude");
  await sleep(800);
  await input("dial", 0, "press");
  check("a press lets it go", await is(null));
  await sleep(1200);
  check("and it does not come back until it waits anew", (await moment()).kind === null);
  await input("keys", 3, "press");
  check("a timer that rang takes the dial", await until(async () => (await moment()).kind === "timer", 12000), JSON.stringify(await moment()));
  await picture("2-timer");
  await claude("b", "Stop", "beta");
  check("the newest is shown first", await is("claude"));
  await picture("3-two");
  await sleep(900); // a turn at the very moment one comes was meant for what was there: it is let go
  await input("dial", 0, "turn", 1);
  check("a turn looks at the other", await is("timer"));
  await claude("b", "UserPromptSubmit");
  await sleep(900);
  await input("dial", 0, "turn", 1);
  check("alone, a turn gives the timer a minute more", await is(null));
  // it is looked at twice a second: work shorter than that is not seen, and nothing new would come
  await claude("a", "UserPromptSubmit");
  await sleep(1200);
  await claude("a", "Stop");
  check("it waits anew: the dial says so again", await is("claude"));
  // over the screensaver the dial says it, too, and its press answers it (owner, 2026-12-22)
  await input("keys", 5, "press");
  await sleep(1500);
  check("a moment stays on the dial over the screensaver", (await moment()).kind === "claude");
  await picture("4-over-saver");
  await input("dial", 0, "press");
  check("a press on it there answers it", await is(null));
  await picture("5-after");
  await claude("a", "UserPromptSubmit");
  await sleep(1200);
  await claude("a", "Stop");
  await is("claude");
  await win.evaluate(async () => { const I = window.__TAURI_INTERNALS__.invoke, m = await I("motion_get"); await I("motion_set", { motion: { ...m, moments: { ...m.moments, claude: false } } }); });
  check("switched off in the window, it goes at once", await is(null));
  const log = fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
  check("no panic in the log", !/panicked|panic in thread/.test(log));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
} finally {
  await browser?.close().catch(() => {});
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1000);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exit(bad ? 1 : 0);
