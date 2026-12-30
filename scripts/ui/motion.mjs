// What moves across the deck, on a test copy (virtual modules, off screen): a key that opens a page starts the cards from
// itself, a press during it acts at once, Look > Motion switches it off, its settings are kept. The song's cover is not
// here: a test copy hears no player of its own.   node scripts/ui/motion.mjs [hubdeck.exe] [out-dir]
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = path.resolve(process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe"));
const out = path.resolve(process.argv[3] ?? path.join(root, "logs", "motion", "walk"));
const dir = path.join(os.tmpdir(), "hubdeck-motion"), PORT = 9496;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
const key = (label, bg, more = {}) => ({ action: "core.clock", params: {}, look: { label, bg, fg: "#ffffff" }, ...more });
const controls = { dial: { action: "core.clock", params: {}, look: {} } };
for (let i = 0; i < 15; i++) (controls[`keys.${i}`] = key(`A${i}`, "#a02020")), (controls[`two/keys.${i}`] = key(`B${i}`, "#2040c0"));
controls["keys.0"] = { action: "core.page", params: { page: "two" }, look: { label: "Two", bg: "#a02020" } };
controls["two/keys.14"] = { action: "core.page", params: { page: "" }, look: { label: "Back", bg: "#2040c0" } };
fs.mkdirSync(path.join(dir, "profiles"));
fs.writeFileSync(path.join(dir, "profiles", "m.json"), JSON.stringify({ id: "m", name: "Motion", apps: [], pages: [{ id: "two", name: "Two" }], controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, active: "m", fallback: "m" }));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
let bad = 0, browser;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
const done = () => {
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  check("nothing came up on the owner's screen", ...screenClean(dir));
  process.exit(bad ? 1 : 0);
};
setTimeout(() => (check("the walk ends in time", false), done()), 100000);
try {
  for (let i = 0; i < 160 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(250);
  for (let i = 0; i < 60 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => sleep(250).then(() => null));
  let win;
  for (let i = 0; i < 60 && !win; i++) (win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))) || (await sleep(250));
  win.on("pageerror", (e) => check("no error in the page", false, e.message));
  win.setDefaultTimeout(15000);
  await win.evaluate(() => localStorage.setItem("hubdeck.whatsNewSeen", "99.0"));
  await win.waitForSelector('[data-place="look"]');
  await sleep(1500);
  for (const b of await win.locator(".sheet-backdrop button, .confirm button").all()) await b.click({ timeout: 500 }).catch(() => {});
  const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
  const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((r) => r.json());
  const tap = async (i) => (await api("POST", "test/input", { kind: "keys", index: i, gesture: "down" }), api("POST", "test/input", { kind: "keys", index: i, gesture: "up" }));
  /** The panel's pictures for `ms`, each once, with when they came. */
  const film = async (ms) => {
    const got = [], from = Date.now();
    while (Date.now() - from < ms) {
      const { jpeg, page } = await api("GET", "deck/keys");
      if (jpeg && jpeg !== got.at(-1)?.jpeg) got.push({ jpeg, page, at: Date.now() - from });
      await sleep(12);
    }
    return got;
  };
  const save = (name, shots) => shots.forEach((s, i) => fs.writeFileSync(path.join(out, `${name}-${String(i).padStart(2, "0")}-${s.at}ms.jpg`), Buffer.from(s.jpeg, "base64")));
  await film(1200);
  await tap(0);
  const cards = await film(1500);
  save("cards", cards);
  const kb = cards.map((s) => Math.round((s.jpeg.length * 0.75) / 1024));
  check("a page change is several pictures", cards.length >= 5, `${cards.length} in ${cards.at(-1)?.at} ms, KB ${kb.join(" ")}`);
  check("it ends on the other page", (await api("GET", "state")).page === "two");
  await tap(14);
  await sleep(60);
  await tap(0);
  await sleep(120);
  check("a press in the middle of one acts at once", (await api("GET", "state")).page === "two");
  await film(1200);
  await win.locator('[data-place="look"]').click();
  await win.locator('[data-part="motion"]').click();
  await win.screenshot({ path: path.join(out, "panel.png") });
  await win.locator('[data-kind="wave"]').click();
  await win.locator("#motion-around").uncheck();
  await sleep(300);
  const kept = JSON.parse(read("settings.json")).motion;
  check("the settings are kept", kept.kind === "wave" && kept.around === false && kept.page === true, JSON.stringify(kept));
  await win.locator("#motion-page").uncheck();
  await sleep(300);
  await tap(14);
  const cut = await film(900);
  save("off", cut);
  // the far key of each picture is whole: the one page's red or the other's blue, never a card on its way
  const edge = (shots) => win.evaluate((list) => Promise.all(list.map(async (jpeg) => { const i = new Image(); i.src = `data:image/jpeg;base64,${jpeg}`; await i.decode(); const c = Object.assign(document.createElement("canvas"), { width: 480, height: 272 }).getContext("2d"); c.drawImage(i, 0, 0); const [r, , b] = c.getImageData(4, 130, 1, 1).data; return r > 90 && b < 90 ? "red" : b > 90 && r < 90 ? "blue" : "between"; })), shots.map((s) => s.jpeg));
  const [on, off] = [await edge(cards), await edge(cut)];
  check("switched on, a key is seen turning; off, the page just changes", on.includes("between") && !off.includes("between"), `on ${on.join(" ")}; off ${off.join(" ")}`);
  const log = fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
  check("no panic in the log", !/panicked|panic in/.test(log));
} catch (e) {
  check("the walk", false, e.message.split("\n")[0]);
}
await browser?.close().catch(() => {});
done();
