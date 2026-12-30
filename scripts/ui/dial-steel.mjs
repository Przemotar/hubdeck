// The dial's steel face on a test copy (virtual modules, off screen): a knob turned slowly, fast and against its end, a mute and back,
// one of several sound devices, modes and profiles, then still; the plain face by the switch in Look. The sounds and devices are made
// up (HUBDECK_SAMPLE_LEVEL). Films what the dial is sent, each picture at its time.
//   node scripts/ui/dial-steel.mjs <hubdeck.exe> <out-dir> [scene id, or none]      DIAL_FACE=plain films the plain face through the same walk
import { spawn, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");

const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3]), scene = process.argv[4], plainly = process.env.DIAL_FACE === "plain", port = plainly ? 9562 : scene ? 9561 : 9560;
const dir = path.join(os.tmpdir(), `hubdeck-steel${scene ? "-scene" : ""}${plainly ? "-plain" : ""}`), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (action, params, label, icon, hue = "#79d9ec") => ({ action, params, look: { label, icon, iconColor: hue, bg: "#1b1a20", fg: "#ffffff" } });
const volume = (label, icon = "volume-2") => key("core.volume", { target: "system", step: 2 }, label, icon);
const controls = {
  dial: volume("System"),
  "knobs.0": key("core.volume", { target: "app", app: "Spotify.exe", step: 2 }, "Spotify", "music", "#79ecc2"),
  "knobs.1": { ...key("core.modes", { modes: [{ label: "Spotify", action: "core.volume", params: { target: "app", app: "Spotify.exe" } }, { label: "Scroll", action: "core.scroll", params: {} }, { label: "Światło", action: "core.brightness", params: {} }] }, "Modes", "layers") },
  "knobs.2": key("core.audioDevice", { kind: "output" }, "Output", "headphones"),
  "keys.0": key("core.audioDevice", { kind: "output", device: "Speakers (Realtek(R) Audio)", with: "SPDIF Interface (FiiO USB DAC-E10)" }, "", "volume-2"),
  "keys.1": key("core.profile", { which: "next" }, "Next", "layers", "#8c79ec"),
};
fs.mkdirSync(path.join(dir, "profiles"));
for (const [id, name, color] of [["a", "My deck", "#8c79ec"], ["b", "Music", "#79ecc2"], ["c", "Photoshop", "#79b6ec"], ["d", "Streaming", "#ec7993"]])
  fs.writeFileSync(path.join(dir, "profiles", `${id}.json`), JSON.stringify({ id, name, color, apps: [], controls, ...(scene ? { effects: { layers: [{ kind: scene }], theme: scene } } : {}) }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "a", fallback: "a", dialPicked: true, dialFace: plainly ? "plain" : "steel", motion: { page: false, next: false } }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port), HUBDECK_SAMPLE_LEVEL: "0.42" }, stdio: "ignore" });
let bad = 0;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const done = () => (spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]), check("nothing came up on the owner's screen", ...screenClean(dir)), process.exit(bad ? 1 : 0));
setTimeout(() => (check("the walk ends in time", false), done()), 110000);
const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
const input = (kind, index, gesture, value = 0) => api("POST", "test/input", { kind, index, gesture, value });
const press = (kind, index) => input(kind, index, "press");
try {
  for (let i = 0; i < 200 && !(fs.existsSync(path.join(dir, "api-http-port")) && (await api("GET", "state").catch(() => null))?.active === "a"); i++) await sleep(250);
  await sleep(scene ? 9000 : 3500);
  let filming = true;
  const times = [], start = Date.now();
  const film = (async () => {
    for (let last; filming; await sleep(9)) {
      const { jpeg } = await api("GET", "deck/dial");
      if (!jpeg || jpeg === last) continue;
      last = jpeg;
      fs.writeFileSync(path.join(out, `dial-${String(times.length).padStart(4, "0")}.jpg`), Buffer.from(jpeg, "base64"));
      times.push(Date.now() - start);
    }
  })();
  const marks = [], part = async (name, f) => { const from = Date.now() - start; await f(); marks.push([name, from, Date.now() - start]); };
  const rate = (name) => { const [, a, b] = marks.find((m) => m[0] === name); return (times.filter((t) => t >= a && t < b).length / (b - a)) * 1000; };
  const turn = async (kind, index, steps, every) => { for (const d of steps) (await input(kind, index, "turn", d), await sleep(every)); };
  await part("rest", () => sleep(1500));
  await part("slow", async () => (await turn("dial", 0, [1, 1, 1, 1], 260), await sleep(900)));
  await part("fast", async () => (await turn("dial", 0, [1, 2, 3, 4, 5, 5, 5, 4, 3, 2, 1, 1], 55), await sleep(900)));
  await part("back", async () => (await turn("dial", 0, [-2, -4, -5, -6, -6, -6, -6, -6, -5, -5, -4], 55), await sleep(1100)));
  await turn("dial", 0, [3, 5, 6, 5, 3], 60);
  // the shutter moves for half a second after each press: only that counts for its rate, the picture stands after (2026-12-24)
  await part("mute", async () => {
    await sleep(500);
    for (const rest of [1800, 1200]) (await press("dial", 0), marks.push(["shutter", Date.now() - start, Date.now() - start + 500]), await sleep(rest));
  });
  await part("still", async () => (await sleep(1600), marks.push(["quiet", Date.now() - start, Date.now() - start + 2500]), await sleep(2500)));
  await part("knob", async () => (await turn("knobs", 0, [1, 2, 2, 1], 90), await sleep(1900)));
  await part("devices", async () => { for (const d of [1, 1, 1, -1]) (await turn("knobs", 2, [d], 750)); await turn("knobs", 2, [1, 1, 1], 130); await sleep(1700); });
  await part("two", async () => (await press("keys", 0), await sleep(1000), await press("keys", 0), await sleep(1700)));
  await part("modes", async () => { for (let i = 0; i < 3; i++) (await press("knobs", 1), await sleep(750)); await sleep(900); });
  await part("profiles", async () => { for (let i = 0; i < 3; i++) (await press("keys", 1), await sleep(850)); await sleep(1000); });
  filming = false;
  await film;
  for (const m of plainly ? [] : ["fast", "shutter", "devices", "profiles"]) check(`${m}: the dial is drawn often enough to move`, rate(m) > (scene ? 18 : 10), `${rate(m).toFixed(1)} a second over the whole part`);
  if (!scene) check("a wheel at rest sends nothing", rate("quiet") === 0, `${rate("quiet").toFixed(1)} a second`);
  fs.writeFileSync(path.join(out, "times.json"), JSON.stringify({ times, marks, length: Date.now() - start }));
  // the switch in Look
  const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`), win = browser.contexts()[0].pages().find((p) => /localhost/.test(p.url()));
  const invoke = (cmd, args) => win.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
  if (!scene && !plainly) {
    const steel = (await api("GET", "deck/dial")).jpeg;
    await sleep(300);
    for (let i = 0; i < 3 && (await win.locator(".sheet-backdrop, .confirm-backdrop, .wn").count()); i++) (await win.keyboard.press("Escape"), await sleep(400));
    await win.locator('[data-place="look"]').click();
    await win.locator('[data-part="text"]').click();
    const faces = win.locator("#dial-face [role=radio]");
    await faces.first().waitFor({ timeout: 8000 });
    await win.locator("#dial-face").scrollIntoViewIfNeeded();
    await sleep(400);
    fs.writeFileSync(path.join(out, "window.png"), await win.screenshot());
    check("the choice stands in Look, on steel", (await faces.count()) === 2 && (await faces.first().getAttribute("aria-checked")) === "true");
    await faces.nth(1).click();
    await sleep(900);
    const plain = (await api("GET", "deck/dial")).jpeg;
    fs.writeFileSync(path.join(out, "plain.jpg"), Buffer.from(plain, "base64"));
    check("the plain face stands on the dial at once", plain !== steel && (await invoke("screens_get")).dialFace === "plain");
    await turn("dial", 0, [2, 2], 60);
    await sleep(200);
    fs.writeFileSync(path.join(out, "plain-turned.jpg"), Buffer.from((await api("GET", "deck/dial")).jpeg, "base64"));
    await faces.first().click();
    await sleep(900);
    check("and steel again", (await invoke("screens_get")).dialFace === "steel");
  }
  const log = fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
  check("no panic and no failed picture in the log", !/panicked|draw dial/.test(log));
  console.log(log.split("\n").filter((l) => /deck: /.test(l)).slice(-4).join("\n"));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
}
done();
