// Whose cover and colours the deck wears (Wesley, Discord; owner, 2026-12-28), on a test copy (virtual modules, off screen): a
// music program's new song does, a film in a browser does not until its switch in Look > Motion is on, a knob with a colour of
// its own keeps it. The songs come from the walk; his player is not heard.
//   node scripts/ui/song-source.mjs [hubdeck.exe] [out-dir]
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import zlib from "node:zlib";
import { chromium } from "playwright-core";
import { pastGreeting, screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe")), out = path.resolve(process.argv[3] ?? path.join(root, "logs", "song-source"));
const dir = path.join(os.tmpdir(), "hubdeck-song-source"), PORT = 9496, sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, look) => ({ action, params, look });
const controls = { dial: key("core.volume", {}, { label: "Volume" }), "knobs.0": key("core.volume", {}, { label: "Own", led: "#ff8800" }), "knobs.1": key("core.volume", {}, { label: "Plain" }), "knobs.2": key("core.volume", {}, { label: "Plain" }) };
for (let i = 0; i < 15; i++) controls[`keys.${i}`] = key("core.hotkey", { keys: "F24" }, { label: `K${i}`, bg: "#1b1a20", fg: "#ffffff" });
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "s.json"), JSON.stringify({ id: "s", name: "Songs", apps: [], pages: [], controls }));
// as an older HubDeck left them: the new switch is not there
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "s", fallback: "s", motion: { page: false, song: true, songSeconds: 2, songColours: true } }));
/** A cover: one colour with a stripe, as a PNG. */
function png([r, g, b]) {
  const n = 96, raw = Buffer.alloc((n * 3 + 1) * n);
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) raw.set(x > 40 && x < 56 ? [255, 255, 255] : [r, g, b], y * (n * 3 + 1) + 1 + x * 3);
  const chunk = (t, d) => { const c = Buffer.concat([Buffer.from(t), d]), l = Buffer.alloc(4), e = Buffer.alloc(4); l.writeUInt32BE(d.length); e.writeUInt32BE(zlib.crc32(c)); return Buffer.concat([l, c, e]); };
  const head = Buffer.alloc(13); head.writeUInt32BE(n, 0); head.writeUInt32BE(n, 4); head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", head), chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]).toString("base64");
}
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
const stop = () => spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
setTimeout(() => (console.log("FAIL  the walk took over 90 s"), stop(), process.exit(1)), 90000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const until = async (f, ms = 5000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) if (await f()) return true; return false; };
const picture = async () => (await api("GET", "deck/keys")).jpeg;
const lights = async () => JSON.stringify((await api("GET", "leds")).shown);
const song = (title, colour, music) => api("POST", "test/song", { title, artist: "Walk", cover: typeof colour === "string" ? colour : png(colour), music });
/** A red picture as a JPEG. */
const JPEG = "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAYEBQYFBAYGBQYHBwYIChAKCgkJChQODwwQFxQYGBcUFhYaHSUfGhsjHBYWICwgIyYnKSopGR8tMC0oMCUoKSj/2wBDAQcHBwoIChMKChMoGhYaKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCj/wAARCABgAGADASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwDhKKKK88/XwooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKAP/9k=";
/** The middle of a panel's picture, [r, g, b], read by the copy's own window. */
const middle = (jpeg) => win.evaluate(async (src) => { const i = new Image(); i.src = src; await i.decode(); const c = document.createElement("canvas"); c.width = c.height = 1; const x = c.getContext("2d"); x.drawImage(i, i.width / 2 - 20, i.height / 2 - 20, 40, 40, 0, 0, 1, 1); return [...x.getImageData(0, 0, 1, 1).data].slice(0, 3); }, jpeg.startsWith("data:") ? jpeg : `data:image/jpeg;base64,${jpeg}`);
let browser, win;
try {
  await until(async () => fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "s", 40000);
  // what plays in the first ten seconds was on before HubDeck
  await sleep(11500);
  const keys = await picture(), own = await lights();
  /** What came of a song: the cover over the keys, the lights in its colours, the dial's word. */
  const came = async (playing) => { let k = false, l = false, d = false; for (const end = Date.now() + 1900; Date.now() < end; await sleep(120)) (k ||= (await picture()) !== keys, l ||= (await lights()) !== own, d ||= (await api("GET", "test/moment")).title === playing); return `keys ${k}, lights ${l}, dial ${d}`; };
  await song("A film", [30, 160, 90], false);
  const film = await came("A film");
  check("a film in a browser: nothing on the keys, the lights or the dial", film === "keys false, lights false, dial false", film);
  await song("A song", [200, 30, 60], true);
  const first = await came("A song");
  check("a music program's song: all three", first === "keys true, lights true, dial true", first);
  const worn = (await api("GET", "leds")).shown;
  fs.writeFileSync(path.join(out, "leds.json"), JSON.stringify({ own: JSON.parse(own), worn }, null, 1));
  const knobs = (all) => Object.entries(all).find(([id, v]) => JSON.stringify(v).length && /KB|knobs/i.test(id))?.[1];
  const [was, is] = [knobs(JSON.parse(own)), knobs(worn)], led = (v, i) => JSON.stringify((v?.leds ?? v?.colors ?? v)?.[i]);
  check("the knob with a colour of its own keeps it, the others wear the cover's", !!is && led(was, 0) === led(is, 0) && led(was, 1) !== led(is, 1) && led(was, 2) !== led(is, 2), `${led(was, 0)} ${led(is, 0)} | ${led(was, 1)} ${led(is, 1)}`);
  await song("Between", [30, 90, 200], false);
  await sleep(2500);
  const quiet = await picture();
  const shown = async (title, cover) => { await song(title, cover, true); const seen = new Set(); for (const end = Date.now() + 1900; Date.now() < end; await sleep(120)) seen.add(await picture()); return [...seen].filter((p) => p !== quiet); };
  const nothing = await shown("Its cover cannot be read", Buffer.alloc(4096).toString("base64"));
  check("a cover nobody can read: the keys stay as they are", nothing.length === 0, `${nothing.length} other pictures`);
  // a JPEG with fill bytes between its segments, as the standard allows: Apple Music's songs left the keys blank (1.1.1)
  const jpeg = Buffer.from(JPEG, "base64"), filled = Buffer.concat([jpeg.subarray(0, 2), Buffer.from([255, 255, 255]), jpeg.subarray(2)]).toString("base64");
  const over = await shown("A cover with fill bytes", filled);
  browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
  win = browser.contexts()[0].pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
  const seen = [];
  for (const p of over) seen.push(await middle(p));
  check("a cover with fill bytes lies over the keys, no blank panel", seen.some(([r, g, b]) => r > 150 && g < 80 && b < 110) && !seen.some((c) => Math.max(...c) < 12), `${seen.length} pictures, their middles ${seen.map((c) => c.join(" ")).join(" | ")}`);
  await song("Another film", [30, 90, 200], false);
  check("a film after it: the lights are his own again", await until(async () => (await lights()) === own));
  await win.setViewportSize({ width: 1280, height: 860 });
  for (const theme of ["light", "dark"]) {
    await win.evaluate((th) => (localStorage.setItem("hubdeck.language", "pl"), localStorage.setItem("hubdeck.theme", th), 0), theme);
    await win.reload();
    await win.locator("#find").waitFor({ timeout: 15000 });
    await pastGreeting(win);
    await win.locator("#find").fill("okładk");
    await win.locator(".find-row").filter({ hasText: "Nowa piosenka pokazuje okładkę" }).first().click();
    await win.locator("#motion-any").waitFor({ timeout: 6000 });
    await win.locator("#motion-any").scrollIntoViewIfNeeded();
    await sleep(400);
    await win.locator("#motion-any").locator("xpath=ancestor::*[.//input[@id='motion-colours'] or .//*[@id='motion-song']][1]/..").screenshot({ path: path.join(out, `window-${theme}.png`) });
  }
  check("the switch is off in the window", !(await win.locator("#motion-any").isChecked()));
  await win.locator("#motion-any").check();
  await until(() => JSON.parse(read("settings.json")).motion.songAny === true);
  check("switched on, it is saved, and nothing else of the motion changed", JSON.stringify([JSON.parse(read("settings.json")).motion].map((m) => [m.songAny, m.song, m.songSeconds, m.songColours, m.page])[0]) === "[true,true,2,true,false]");
  await song("A third film", [220, 160, 20], false);
  const wanted = await came("A third film");
  check("then a film counts as well", wanted === "keys true, lights true, dial true", wanted);
  check("no panic in the log", !fs.readdirSync(path.join(dir, "logs")).some((f) => /panicked|panic in thread/.test(fs.readFileSync(path.join(dir, "logs", f), "utf8"))));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
} finally {
  await browser?.close().catch(() => {});
  stop();
  check("nothing came up on the owner's screen", ...screenClean(dir));
  process.exit(bad ? 1 : 0);
}
