// A key held down lends the dial its one thing, on a test copy (virtual modules, off screen): the like key goes back through
// the songs that played and gives one its heart, a program's key turns that program's volume (held back here), a short
// press stays the key's own, the dial's press leaves it, a key with a hold of its own is not touched, the switch works.
// Songs come from the walk; Spotify, his music and his volumes are never reached.
//   node scripts/ui/held.mjs [hubdeck.exe] [out-dir]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import zlib from "node:zlib";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "held"));
const dir = path.join(os.tmpdir(), "hubdeck-held"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const app = {};
const start = () => (app.now = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9499" }, stdio: "ignore" }));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, icon, more = {}) => ({ action, params, look: { label, icon, bg: "#1b1a20", fg: "#ffffff", ...more } });
const controls = {
  dial: key("core.clock", {}, "Mine", "clock"),
  "keys.3": key("core.launch", { target: "C:\\Apps\\Player.exe" }, "Player", "music", { iconColor: "#8ecbff" }),
  "keys.4": key("core.launch", { target: "C:\\Apps\\Other.exe" }, "Other", "music"),
  "keys.4:hold": key("core.page", { page: "two" }, "Two"),
  "keys.5": key("spotify.like", {}, "Like", "heart", { iconColor: "#ff6b8b" }),
  "keys.6": key("core.page", { page: "two" }, "Two", "layers"),
  "two/keys.6": key("core.page", { page: "" }, "Back", "arrow-left"),
};
for (const i of [0, 1, 2, 7, 8, 9, 10, 11, 12, 13, 14]) controls[`keys.${i}`] = key("core.clock", {}, `K${i}`, "clock");
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "h.json"), JSON.stringify({ id: "h", name: "Held", apps: [], pages: [{ id: "two", name: "Two" }], controls }));
const settings = (hold) => fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "h", fallback: "h", motion: { page: false, song: false, hold, moments: { song: false } } }));
/** A cover: one colour with a stripe, as a PNG. */
function png([r, g, b]) {
  const n = 96, raw = Buffer.alloc((n * 3 + 1) * n);
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) raw.set(x > 30 && x < 66 && y > 30 && y < 66 ? [255, 255, 255] : [r, g, b], y * (n * 3 + 1) + 1 + x * 3);
  const chunk = (t, d) => { const c = Buffer.concat([Buffer.from(t), d]), l = Buffer.alloc(4), e = Buffer.alloc(4); l.writeUInt32BE(d.length); e.writeUInt32BE(zlib.crc32(c)); return Buffer.concat([l, c, e]); };
  const head = Buffer.alloc(13); head.writeUInt32BE(n, 0); head.writeUInt32BE(n, 4); head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", head), chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]).toString("base64");
}
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const stop = () => spawnSync("taskkill", ["/F", "/T", "/PID", String(app.now.pid)]);
setTimeout(() => (console.log("FAIL  the walk took over 90 s"), stop(), process.exit(1)), 90000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const ready = async () => { for (let i = 0; i < 160; i++) { if (fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "h") return sleep(3000); await sleep(250); } throw new Error("the test copy did not start"); };
const go = (kind, index, gesture, value) => api("POST", "test/input", { kind, index, gesture, value }), held = async () => (await api("GET", "test/held")).held ?? {};
const save = async (name) => { await sleep(450); for (const s of ["dial", "keys"]) { const p = await api("GET", `deck/${s}`); if (p.jpeg) fs.writeFileSync(path.join(out, `${name}-${s}.jpg`), Buffer.from(p.jpeg, "base64")); } };
/** Until it is so: a debug build draws slowly. */
const until = async (f, ms = 6000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) if (await f()) return true; return false; };
const song = (t) => until(async () => (await held()).song === t), page = (p) => until(async () => (await api("GET", "state")).page === p), free = () => until(async () => !(await held()).key);
try {
  settings(true);
  start();
  await ready();
  const songs = [["Night tram", [21, 42, 107]], ["Wet asphalt", [25, 199, 154]], ["Last show", [255, 63, 109]], ["Cold lights", [176, 107, 255]]];
  await api("POST", "test/song", { title: "Not Spotify's", artist: "A page" });
  for (const [i, [title, c]] of songs.entries()) (await api("POST", "test/song", { title, artist: "Line 13", cover: png(c), uri: `spotify:track:${i}`, liked: i === 1 }), await sleep(150));
  await go("keys", 5, "down");
  check("held, the like key gives the dial the song that plays", await song("Cold lights"), (await held()).song);
  await save("song-now");
  await go("dial", 0, "turn", -1);
  await go("dial", 0, "turn", -1);
  check("turned back twice, the song before the last", await song("Wet asphalt"), (await held()).song);
  await save("song-liked-already");
  await go("dial", 0, "turn", -1);
  await save("song-old");
  await go("dial", 0, "turn", -5);
  check("the last one there is: one without a name at Spotify is passed over", await song("Night tram"), (await held()).song);
  await go("keys", 5, "up");
  await free();
  await go("keys", 5, "down");
  await song("Cold lights");
  const list = (await held()).songs ?? [];
  check("let go: that song has its heart, no other changed", JSON.stringify(list.map((s) => [s.title, s.liked])) === JSON.stringify([["Cold lights", false], ["Last show", false], ["Wet asphalt", true], ["Night tram", true], ["Not Spotify's", null]]), JSON.stringify(list));
  await go("dial", 0, "turn", -1);
  await song("Last show");
  await go("dial", 0, "press");
  check("the dial's press leaves it", await free());
  await go("keys", 5, "up");
  await sleep(500);
  await go("keys", 5, "down");
  await song("Cold lights");
  check("and nothing was liked by it", (await held()).songs?.[1]?.liked === false);
  await go("keys", 5, "up");
  await free();
  await go("keys", 3, "down");
  await until(async () => (await held()).level === 0.5);
  const before = (await held()).level;
  for (let i = 0; i < 5; i++) (await go("dial", 0, "turn", 1), await sleep(130));
  check("a program's key turns its volume", before === 0.5 && (await until(async () => (await held()).level > 0.55)), `${before} -> ${(await held()).level}`);
  await save("volume");
  await go("keys", 3, "up");
  check("let go, the dial is his again", await free());
  await save("after");
  await go("keys", 6, "press");
  check("a key with nothing to lend acts at once", await page("two"));
  await go("keys", 6, "press");
  await page(null);
  await go("keys", 4, "down");
  check("a key with a hold of its own keeps it", (await page("two")) && !(await held()).key);
  await go("keys", 4, "up");
  stop();
  await sleep(800);
  fs.rmSync(path.join(dir, "api-http-port"), { force: true });
  settings(false);
  start();
  await ready();
  await go("keys", 3, "down");
  await sleep(700);
  await go("dial", 0, "turn", 1);
  await sleep(200);
  check("switched off, a held key lends nothing", !(await held()).key);
  await go("keys", 3, "up");
  check("no panic in the log", !fs.readdirSync(path.join(dir, "logs")).some((f) => /panicked|panic in thread/.test(fs.readFileSync(path.join(dir, "logs", f), "utf8"))));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
} finally {
  stop();
  check("nothing came up on the owner's screen", ...screenClean(dir));
  process.exit(bad ? 1 : 0);
}
