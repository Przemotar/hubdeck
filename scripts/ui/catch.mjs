// Knobs that catch what plays, on a test copy (virtual modules, off screen): a program that plays takes the knob nobody
// set, in its colour; a second one the knob set to "What plays now"; the third knob, set by the user, stays; a pause keeps
// the knob, a profile that sets the program itself lets it go, the switch works. The programs come from the walk: the
// owner's sound is never asked for or changed.
//   node scripts/ui/catch.mjs [hubdeck.exe] [out-dir]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "catch"));
const dir = path.join(os.tmpdir(), "hubdeck-catch"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, icon, more = {}) => ({ action, params, look: { label, icon, bg: "#1b1a20", fg: "#ffffff", ...more } });
const controls = { dial: key("core.clock", {}, "Mine", "clock"), "knobs.0": key("core.scroll", { axis: "vertical", amount: 3 }, "Mine", "arrow-left-right", { led: "#0000ff" }), "knobs.2": key("core.volume", { target: "playing" }, "", "") };
fs.mkdirSync(path.join(dir, "profiles"));
const profile = (id, more) => fs.writeFileSync(path.join(dir, "profiles", `${id}.json`), JSON.stringify({ id, name: id, apps: [], controls: { ...controls, ...more } }));
profile("k", {});
profile("own", { "knobs.0": key("core.volume", { target: "app", app: "Tune.exe" }, "Tune", "music") });
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "k", fallback: "k" }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9477" }, stdio: "ignore" });
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const done = () => (spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]), check("nothing came up on the owner's screen", ...screenClean(dir)), process.exit(bad ? 1 : 0));
setTimeout(() => (check("the walk ends in time", false), done()), 90000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const logged = () => fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
const until = async (f, ms = 5000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) if (await f()) return true; return false; };
const plays = async (sounds, times = 2) => { for (let i = 0; i < times; i++) (await api("POST", "test/sounds", { sounds }), await sleep(60)); };
const level = async (id) => (await api("GET", "controls")).values?.find((c) => c.control === id)?.value ?? null;
const [tune, game, talk] = [{ path: "C:\\Apps\\Tune.exe", level: 0.7 }, { path: "C:\\Apps\\Game.exe", level: 0.4 }, { path: "C:\\Apps\\Talk.exe", level: 0.9 }];
try {
  await until(async () => fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "k", 40000);
  await sleep(2500);
  await plays([tune], 1);
  await sleep(300);
  check("heard once, no knob is taken", !/caught/.test(logged()));
  await plays([tune], 1);
  check("the free knob catches the program", await until(() => /knobs\.1 caught tune/.test(logged())));
  await sleep(400);
  fs.writeFileSync(path.join(out, "caught-dial.jpg"), Buffer.from((await api("GET", "deck/dial")).jpeg, "base64"));
  await plays([tune, game]);
  check("the next one takes the knob set to what plays", await until(() => /knobs\.2 caught game/.test(logged())));
  await plays([tune, game, talk], 3);
  check("his own knob is never taken", !/knobs\.0 caught/.test(logged()) && !/caught talk/.test(logged()));
  check("its light follows the program's level", (await level("knobs.1")) === 70, String(await level("knobs.1")));
  await plays([{ ...tune, loud: false }, game], 5);
  check("a pause keeps the knob", !/free again/.test(logged()));
  await api("POST", "profiles/own/activate", {});
  await until(async () => (await api("GET", "state")).active === "own");
  await plays([tune, game]);
  check("a profile that sets the program itself lets it go", await until(() => /knobs\.1 is free again/.test(logged())));
  check("no panic in the log", !/panicked/.test(logged()));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
}
done();
