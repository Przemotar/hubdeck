// A Stream Deck plugin's answer that comes after the deck went to another profile (session 55, 2026-12-17): its
// picture and its settings must not land on the control that now stands at that place, another action's. A made-up
// plugin answers 400 ms after its key went away. A test copy of its own (virtual modules, never the focus).
//   node scripts/ui/plugin-late.mjs [path to hubdeck.exe]    # default: the test build
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-plugin-late");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
const UUID = "dev.hubdeck.test.late";
const plugin = path.join(dir, "plugins", `${UUID}.sdPlugin`);
fs.mkdirSync(plugin, { recursive: true });
fs.writeFileSync(
  path.join(plugin, "manifest.json"),
  JSON.stringify({
    Name: "Late test", UUID, Version: "1.0.0", SDKVersion: 2, Author: "HubDeck test", Description: "Answers late", Icon: "icon", CodePath: "plugin.js",
    Nodejs: { Version: "20" },
    OS: [{ Platform: "windows", MinimumVersion: "10" }, { Platform: "mac", MinimumVersion: "10.15" }],
    Software: { MinimumVersion: "6.0" },
    Actions: [{ UUID: `${UUID}.key`, Name: "Late", Icon: "icon", States: [{ Title: "Late" }] }],
  }),
);
const heard = path.join(dir, "heard.txt");
fs.writeFileSync(
  path.join(plugin, "plugin.js"),
  `const fs = require("fs"), a = process.argv, get = (k) => a[a.indexOf(k) + 1];
const ws = new WebSocket("ws://127.0.0.1:" + get("-port"));
const say = (event, context, payload) => ws.send(JSON.stringify({ event, context, payload }));
ws.onopen = () => ws.send(JSON.stringify({ event: get("-registerEvent"), uuid: get("-pluginUUID") }));
ws.onmessage = (m) => {
  const e = JSON.parse(m.data);
  fs.appendFileSync(${JSON.stringify(heard)}, e.event + " " + (e.context ?? "") + "\\n");
  if (e.event === "willAppear") say("setSettings", e.context, { ...e.payload.settings, seen: true });
  if (e.event === "willDisappear") setTimeout(() => {
    say("setTitle", e.context, { title: "LATE" });
    say("setSettings", e.context, { late: true });
  }, 400);
};
`,
);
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
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir }, stdio: "ignore" });
try {
  for (let i = 0; i < 80 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
  await sleep(2500);
  const idOf = (m) => m.profile?.id ?? m.id;
  const one = idOf(await api("profiles", { name: "With the plugin", controls: { "keys.3": { action: `${UUID}/${UUID}.key`, params: { mine: 1 }, look: {} } } }));
  const other = { action: "core.launch", params: { target: "https://example.com/" }, look: { label: "Site" } };
  const two = idOf(await api("profiles", { name: "Without it", controls: { "keys.3": other } }));
  await api(`profiles/${one}/activate`, {});
  for (let i = 0; i < 40 && !(fs.existsSync(heard) && read("heard.txt").includes("willAppear")); i++) await sleep(500);
  await sleep(800);
  const mine = (await api(`profiles/${one}`)).controls["keys.3"].params;
  check("the plugin's own settings are saved", mine.seen === true && mine.mine === 1, JSON.stringify(mine));
  await api(`profiles/${two}/activate`, {});
  await sleep(2000);
  check("the plugin heard its key go", read("heard.txt").includes("willDisappear keys.3"));
  const there = (await api(`profiles/${two}`)).controls["keys.3"];
  check("the other profile's key keeps its address", there.params.target === other.params.target && !there.params.late, JSON.stringify(there.params));
  // back: the key is the plugin's again, and its settings come as they were
  await api(`profiles/${one}/activate`, {});
  await sleep(1200);
  const back = (await api(`profiles/${one}`)).controls["keys.3"].params;
  check("back on its profile the plugin has its settings", back.mine === 1, JSON.stringify(back));
} catch (e) {
  failed++;
  console.log("stopped:", e.message);
} finally {
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exitCode = failed ? 1 : 0;
