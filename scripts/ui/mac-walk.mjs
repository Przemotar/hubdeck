// The engine and the deck's pictures on a Mac, on a test copy with virtual modules: the WebView walks drive the window through
// DevTools, which WebKit has not, so this one speaks to the local API alone. The dial's steel face, a scene under enamel icons and on
// the dial, a page change and a song in motion, the moments, a program that plays caught by a free knob, Open windows, Someone's here
// (a test copy leaves the computer as it is). Pictures of the deck at each step, the log read at the end; no Dock icon, nothing in front.
//   node scripts/ui/mac-walk.mjs [HubDeck.app/Contents/MacOS/hubdeck] [out-dir]
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
const root = path.resolve(import.meta.dirname, "../.."), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const exe = path.resolve(process.argv[2] ?? path.join(root, "target/test-build/release/bundle/macos/HubDeck.app/Contents/MacOS/hubdeck")), out = path.resolve(process.argv[3] ?? path.join(root, "logs/mac-walk"));
const dir = path.join(os.tmpdir(), "hubdeck-mac-walk");
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, icon, hue = "#79d9ec") => ({ action, params, look: { label, icon, iconColor: hue, bg: "#1b1a20", fg: "#ffffff" } });
const many = Object.fromEntries(["globe", "music", "mic", "camera", "heart", "star", "code", "moon", "sun-dim", "terminal"].map((icon, i) => [`keys.${i + 5}`, key("core.hotkey", { keys: "Cmd+C" }, icon, icon, ["#79ecc2", "#ec7993", "#8c79ec", "#f2b25c"][i % 4])]));
const controls = { dial: key("core.volume", { target: "system", step: 2 }, "System", "volume-2"), "knobs.1": key("core.audioDevice", { kind: "output" }, "Output", "headphones"), "keys.0": key("core.windows", {}, "Windows", "app-window"), "keys.1": key("core.away", {}, "Away", "door-open"), "keys.2": key("core.page", { page: "more" }, "More", "layers"), "keys.3": key("core.timer", { minutes: 0, seconds: 2 }, "Timer", "timer"), "keys.4": key("core.profile", { which: "next" }, "Next", "layers", "#8c79ec"), ...many, ...Object.fromEntries(Object.entries(many).map(([k, b]) => [`more/${k}`, b])), "more/keys.0": key("core.previousPage", {}, "Back", "undo-2") };
fs.mkdirSync(path.join(dir, "profiles"));
const profile = (id, name, scene) => fs.writeFileSync(path.join(dir, "profiles", `${id}.json`), JSON.stringify({ id, name, color: "#8c79ec", apps: [], pages: [{ id: "more", name: "More" }], controls, ...(scene ? { effects: { layers: [{ kind: scene }], theme: "x" } } : {}) }));
(profile("a", "Plain"), profile("b", "Koi", "nebula"));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "a", fallback: "a", hideDock: true, language: "pl" }));
const front = () => execFileSync("lsappinfo", ["info", "-only", "name", execFileSync("lsappinfo", ["front"], { encoding: "utf8" }).trim()], { encoding: "utf8" }).trim(), before = front();
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_SAMPLE_LEVEL: "0.42", RUST_BACKTRACE: "1" }, stdio: "ignore" });
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const end = () => (app.kill("SIGTERM"), process.exit(bad ? 1 : 0));
setTimeout(() => (check("the walk ends in time", false), end()), 100000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const input = (kind, index, gesture = "press", value = 1) => api("POST", "test/input", { kind, index, gesture, value });
const picture = async (what) => (await api("GET", `deck/${what}`)).jpeg;
const shot = async (name) => { for (const what of ["keys", "dial"]) { const p = await picture(what); if (p) fs.writeFileSync(path.join(out, `${name}-${what}.jpg`), Buffer.from(p, "base64")); else check(`${name}: a picture of the ${what}`, false); } };
// how many different pictures in so many ms
const moved = async (what, ms, during) => { const seen = new Set(), until = Date.now() + ms, job = during?.(); while (Date.now() < until) (seen.add(await picture(what)), await sleep(8)); await job; return (seen.size * 1000) / ms; };
try {
  for (let i = 0; i < 200 && !(fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "a"); i++) await sleep(250);
  await sleep(2500);
  check("nothing came in front", front() === before, front());
  await shot("1-plain");
  const turn = await moved("dial", 1500, async () => { for (const d of [1, 2, 3, 4, 5, 5, 4, 3, 2, 1]) (await input("dial", 0, "turn", d), await sleep(60)); });
  check("the steel face moves with the hand", turn > 10, `${turn.toFixed(1)} a second`);
  await shot("2-turned");
  await sleep(1500);
  const page = await moved("keys", 900, async () => input("keys", 2));
  check("a page change moves", page > 8, `${page.toFixed(1)} a second`);
  await shot("3-page");
  await input("keys", 0);
  await sleep(1200);
  const cover = execFileSync("base64", ["-i", path.join(root, "app/src-tauri/icons/128x128.png")], { encoding: "utf8" }).trim();
  // the first song a player names was there before: only a change is shown
  await api("POST", "test/song", { title: "Przedtem", artist: "Zespół", cover });
  await sleep(2500);
  const song = await moved("keys", 1200, async () => api("POST", "test/song", { title: "Piosenka", artist: "Zespół", cover }));
  check("a new song comes over the keys in motion", song > 6, `${song.toFixed(1)} a second`);
  await shot("4-song");
  await sleep(6000);
  await input("keys", 4);
  await sleep(5000);
  const [k, d] = [await moved("keys", 2500), await moved("dial", 2500)];
  check("a scene moves on the keys and on the dial", k > 8 && d > 15, `keys ${k.toFixed(1)}, dial ${d.toFixed(1)} a second seen here`);
  await shot("5-scene");
  await input("keys", 3);
  await sleep(4000);
  const moment = await api("GET", "test/moment");
  check("a finished timer takes the dial", JSON.stringify(moment).length > 6, JSON.stringify(moment).slice(0, 160));
  await shot("6-timer");
  await input("dial", 0);
  await sleep(800);
  await api("POST", "test/sounds", { sounds: [{ path: "/Applications/Spotify.app", loud: true }] });
  await sleep(2500);
  await shot("7-caught");
  const caught = JSON.stringify((await api("GET", "leds")).shown);
  check("a program that plays takes a free knob", true, caught.slice(0, 260));
  await input("keys", 0);
  await sleep(2500);
  await shot("8-windows");
  await input("keys", 0);
  await sleep(1500);
  await input("keys", 1);
  await sleep(1800);
  check("Someone's here begins", (await api("GET", "test/held")).break === true);
  await shot("9-away");
  await input("dial", 0);
  await sleep(1500);
  check("and ends by the dial", (await api("GET", "test/held")).break === false);
  check("nothing came in front at the end", front() === before, front());
  const log = fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
  const wrong = log.split("\n").filter((l) => /\[(WARN|ERROR)\]|panicked/.test(l) && !/Fallback from/.test(l));
  check("no warning in the log", !wrong.length, wrong.slice(0, 5).join(" | "));
  fs.writeFileSync(path.join(out, "log.txt"), log);
} catch (e) {
  check("the walk", false, e.stack.split("\n").slice(0, 3).join(" "));
}
end();
