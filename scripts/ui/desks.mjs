// "Arrange windows" and "Desk" on a test copy (virtual modules, off screen). The copy knows its own window alone and everything
// it moves or frames stays 30000 points left of his screens; his windows are never touched.
//   node scripts/ui/desks.mjs [hubdeck.exe] [out-dir]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "desks"));
const dir = path.join(os.tmpdir(), "hubdeck-desks"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let app;
const start = () => (app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9503" }, stdio: "ignore" })), stop = () => spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, icon) => ({ action, params, look: { label, icon, bg: "#204060", fg: "#ffffff" } });
const controls = { dial: key("core.clock", {}, "Mine", "clock"), "keys.0": key("core.arrange", {}, "Screen", "monitor"), "keys.1": key("core.page", { page: "two" }, "Two", "layers"), "keys.5": key("core.desk", {}, "Desk", "layers"), "keys.6": key("core.desk", {}, "Desk", "layers"), "keys.7": key("core.multi", { steps: [{ action: "core.arrange", params: {} }] }, "Steps", "layers") };
for (let i = 8; i < 15; i++) controls[`keys.${i}`] = key("core.page", { page: "two" }, `K${i}`, "layers");
fs.mkdirSync(path.join(dir, "profiles"));
const profile = path.join(dir, "profiles", "d.json"), write = (c) => fs.writeFileSync(profile, JSON.stringify({ id: "d", name: "Desks", apps: [], pages: [{ id: "two", name: "Two" }], controls: c }));
write(controls);
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "d", fallback: "d", motion: { page: false } }));
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
setTimeout(() => (console.log("FAIL  the walk took over 115 s"), stop(), process.exit(1)), 115000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const ready = async () => { for (let i = 0; i < 160; i++) { if (fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "d") return sleep(3000); await sleep(250); } throw new Error("the test copy did not start"); };
const go = (kind, index, gesture = "press", value) => api("POST", "test/input", { kind, index, gesture, value }), tap = async (i) => (await go("keys", i, "down"), go("keys", i, "up"));
const held = () => api("GET", "test/held"), picture = async (s) => (await api("GET", `deck/${s}`)).jpeg;
const save = async (name) => { await sleep(700); const of = {}; for (const s of ["dial", "keys"]) { const p = await picture(s); if (p) fs.writeFileSync(path.join(out, `${name}-${s}.jpg`), Buffer.from((of[s] = p), "base64")); } return of; };
const until = async (f, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) if (await f()) return true; return false; };
/** The copy's visible windows of a class. */
const seen = (name) => Number(spawnSync("powershell", ["-NoProfile", "-c", `Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class W{public delegate bool F(IntPtr h,IntPtr l);[DllImport("user32.dll")]public static extern bool EnumWindows(F f,IntPtr l);[DllImport("user32.dll")]public static extern int GetClassName(IntPtr h,StringBuilder s,int n);[DllImport("user32.dll")]public static extern int GetWindowThreadProcessId(IntPtr h,out int p);[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);public static int N(int pid,string c){int n=0;EnumWindows((h,l)=>{var s=new StringBuilder(64);GetClassName(h,s,64);int p;GetWindowThreadProcessId(h,out p);if(p==pid&&s.ToString()==c&&IsWindowVisible(h))n++;return true;},IntPtr.Zero);return n;}}'; [W]::N(${app.pid},'${name}')`]).stdout.toString().trim() || -1);
try {
  start();
  await ready();
  const mine = await save("0-before");
  // the screen on the keys
  const pressed = Date.now();
  await tap(0);
  // his desktop is behind the places: the last large change of the picture is when it came
  const seenAt = [];
  while (Date.now() - pressed < 2500) { const n = (await picture("keys")).length; if (n !== seenAt.at(-1)?.[1]) seenAt.push([Date.now() - pressed, n]); await sleep(15); }
  const most = Math.max(...seenAt.map((q) => q[1])), came = seenAt.find((q) => q[1] > most * 0.8)?.[0] ?? 9999;
  check("the live picture is there within half a second", came < 500, `${came} ms; ${JSON.stringify(seenAt)}`);
  const open = await save("1-screen");
  check("the key lays the screen over the keys", open.keys !== mine.keys && open.dial !== mine.dial);
  await go("keys", 6, "down");
  const hold = await save("2-held");
  check("a held place is marked on the keys and said on the dial", hold.keys !== open.keys && hold.dial !== open.dial);
  check("a frame shows where the window will come", seen("HubDeckFrame") === 1);
  await go("keys", 6, "up");
  check("the window took the left half", await until(async () => (await held()).placed?.done === true));
  const { asked, is } = (await held()).placed ?? {};
  check("to the point, far off his screens", !!asked && asked.every((v, i) => Math.abs(v - is[i]) <= 1 || (i === 2 && is[i] > v)) && is[0] < -20000, JSON.stringify({ asked, is }));
  check("the keys are back", await until(async () => (await picture("keys")) === mine.keys));
  await sleep(600);
  check("and the frame is gone", seen("HubDeckFrame") === 0);
  await tap(0);
  await sleep(700);
  await go("dial", 0);
  check("the dial's press cancels", await until(async () => (await picture("keys")) === mine.keys));
  await tap(0);
  await sleep(700);
  await go("keys", 5, "down"), await go("keys", 11, "down");
  await save("3-two-keys");
  await go("keys", 5, "up"), await go("keys", 11, "up");
  check("two keys together are the part between them", await until(async () => { const p = (await held()).placed; return p && Math.abs(p.asked[2] / asked[2] - 0.8) < 0.02; }), JSON.stringify((await held()).placed?.asked));
  await until(async () => (await picture("keys")) === mine.keys);
  await tap(7);
  check("it works as a step of a multi-action, too", await until(async () => (await picture("keys")) !== mine.keys));
  await sleep(500);
  await go("dial", 0);
  await until(async () => (await picture("keys")) === mine.keys);
  // desks
  await tap(6);
  check("a press goes to the other desk", await until(async () => (await held()).desks.here === "d|keys.6"));
  const kept = async (k) => (await held()).desks.kept.find(([n]) => n === `d|${k}`)?.[1] ?? 0;
  check("the one he left keeps its window", (await kept("keys.5")) === 1, JSON.stringify((await held()).desks));
  await save("4-empty");
  // longer than a passing word (1.5 s)
  await sleep(1500);
  check("the dial says which desk is empty", (await held()).desks.note === "Desk 2", String((await held()).desks.note));
  await go("dial", 0);
  check("until the dial is touched", await until(async () => (await held()).desks.note === null, 1500));
  await save("4-touched");
  await go("keys", 5, "down");
  await sleep(700);
  check("a held desk is a look at it", seen("HubDeckWindowPeek") === 1 && (await held()).desks.here === "d|keys.6");
  await save("5-look");
  await go("keys", 5, "up");
  await sleep(500);
  check("let go, it is gone and he is where he was", seen("HubDeckWindowPeek") === 0 && (await held()).desks.here === "d|keys.6");
  stop();
  await sleep(800);
  check("what lies where is written down, without titles", !/HubDeck"|title/.test(read("desks.json")) && JSON.parse(read("desks.json")).here === "d|keys.6", read("desks.json").slice(0, 160));
  fs.rmSync(path.join(dir, "api-http-port"), { force: true });
  start();
  await ready();
  check("a restart knows the desk he is on", (await held()).desks.here === "d|keys.6");
  // on a busy PC its window comes seconds after the deck: a press before that finds no window to keep
  await until(async () => (read("logs/hubdeck.log").match(/window: page started/g) ?? []).length > 1, 15000);
  await sleep(1000);
  await tap(6);
  check("the lit key goes back to the one before", await until(async () => (await held()).desks.here === "d|keys.5"));
  check("a desk he left empty is said, too", await until(async () => (await held()).desks.note === "Desk 1", 1500), "its window went with the copy that ended");
  await save("6-back");
  // the copy that started anew has a new window: it was on the desk he just left
  check("the desk he left has the window", await until(async () => (await kept("keys.6")) === 1), JSON.stringify((await held()).desks));
  const down = () => fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("").match(/a key is gone, its (\d+) windows come back/)?.[1];
  const { "keys.6": _, ...without } = controls;
  // written again now and then: a copy that makes profiles by itself just then may take the change for its own
  const off = async () => { for (let i = 0; i < 6; i++) { write(without); if (await until(async () => (await held()).desks.kept.every(([n]) => n !== "d|keys.6"), 4000)) return true; } return false; };
  check("a key that is taken off gives its windows back", (await off()) && down() === "1", `${down()} window(s)`);
  await tap(1);
  check("the other keys do their own jobs", await until(async () => (await api("GET", "state")).page === "two"));
  const wrong = fs.readdirSync(path.join(dir, "logs")).flatMap((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8").split("\n")).filter((l) => /panicked|ERROR/.test(l) && !l.includes("wgpu_hal"));
  check("no error in the log", !wrong.length, wrong[0]?.slice(0, 200) ?? "");
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
} finally {
  stop();
  check("nothing came up on the owner's screen", ...screenClean(dir));
  process.exit(bad ? 1 : 0);
}
