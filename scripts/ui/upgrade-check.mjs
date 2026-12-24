// From one version to the next with everything a user has: the old program runs on a data folder first, then the new one
// on the same folder. Every profile, control and setting must still be there as it was; the window opens without an
// error. Twice: a new user of the old version, and a copy of a real data folder (his backup). Off screen, virtual modules.
//   node scripts/ui/upgrade-check.mjs <old hubdeck.exe> <new hubdeck.exe> [folder with profiles/ and settings.json]
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { isDeepStrictEqual } from "node:util";
import { screenClean } from "./screen.mjs";

const [older, newer, real] = process.argv.slice(2);
const shots = path.join(path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", ".."), "logs", "upgrade");
fs.mkdirSync(shots, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0;
const check = (name, ok, detail = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
const json = (f) => JSON.parse(fs.readFileSync(f, "utf8"));
const profiles = (dir) => Object.fromEntries(fs.readdirSync(path.join(dir, "profiles")).filter((f) => f.endsWith(".json")).map((f) => [f, json(path.join(dir, "profiles", f))]));
// what was there must be there, as it was; more is allowed
const lost = (a, b, at = "") => {
  if (a && typeof a === "object" && !Array.isArray(a)) return Object.entries(a).flatMap(([k, v]) => (b && typeof b === "object" && k in b ? lost(v, b[k], `${at}.${k}`) : v === null || v === false ? [] : [`${at}.${k} is gone`]));
  return isDeepStrictEqual(a, b) ? [] : [`${at}: ${JSON.stringify(a)?.slice(0, 60)} -> ${JSON.stringify(b)?.slice(0, 60)}`];
};
const run = async (exe, dir, port, name, work) => {
  const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port) }, stdio: "ignore" });
  let browser;
  const errors = [];
  try {
    for (let i = 0; i < 60 && !browser; i++) (await sleep(500), (browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => undefined)));
    const win = browser.contexts()[0].pages()[0];
    win.on("pageerror", (e) => errors.push(e.message));
    await sleep(6000);
    await work?.(win);
    await win.screenshot({ path: path.join(shots, `${name}.png`), timeout: 15000 });
  } finally {
    await browser?.close().catch(() => {});
    spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
    await sleep(1500);
  }
  return errors;
};
const walk = async (kind, port, fill) => {
  const dir = path.join(os.tmpdir(), `hubdeck-upgrade-${kind}`);
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  fill?.(dir);
  await run(older, dir, port, `${kind}-old`, async (win) => {
    if (fill) return;
    // somebody who made two profiles by hand and a look of their own
    const at = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
    const made = await fetch(`http://127.0.0.1:${at("api-http-port")}/api/profiles`, { method: "POST", headers: { Authorization: `Bearer ${at("api-token")}`, "Content-Type": "application/json" }, body: JSON.stringify({ name: "Moja praca", apps: ["code.exe"], effects: { theme: "clockwork", layers: [{ kind: "clockwork" }] }, controls: { "keys.0": { action: "core.hotkey", params: { keys: "Ctrl+C" }, look: { label: "Kopiuj", icon: "copy", bg: "#203a70" } }, "keys.1": { action: "core.mic", params: {}, look: { label: "Mikrofon", icon: "mic" }, lookOn: { label: "CISZA", bg: "#aa0000" } }, dial: { action: "core.clock", params: {}, look: {} }, "knobs.0": { action: "core.volume", params: { target: "system" }, look: { label: "Głośność" } } } }) });
    if (!made.ok) throw new Error(await made.text());
  });
  const [had, set] = [profiles(dir), json(path.join(dir, "settings.json"))];
  const errors = await run(newer, dir, port + 1, `${kind}-new`);
  const [has, now] = [profiles(dir), json(path.join(dir, "settings.json"))];
  const gone = lost(had, has), changed = lost(set, now);
  check(`${kind}: every profile and control is as it was`, gone.length === 0, gone.length ? gone.slice(0, 5).join("; ") : `${Object.keys(had).length} profiles, ${Object.values(had).reduce((n, p) => n + Object.keys(p.controls ?? {}).length, 0)} controls`);
  check(`${kind}: the settings too`, changed.length === 0, changed.slice(0, 6).join("; "));
  check(`${kind}: no script error`, errors.length === 0, errors[0]);
  const log = fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n").split("\n").filter((l) => l.includes("[ERROR]"));
  check(`${kind}: no error in the log`, log.length === 0, log[0]);
  check(`${kind}: nothing came up on the owner's screen`, ...screenClean(dir));
};
await Promise.all([walk("fresh", 9470), real ? walk("real", 9480, (dir) => fs.cpSync(real, dir, { recursive: true })) : null]);
process.exit(bad ? 1 : 0);
