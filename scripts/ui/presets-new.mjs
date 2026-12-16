// The presets built in for the holidays (session 51, 2026-12-15) in the window, as a user meets them: a test
// copy with his profiles (virtual modules, the window off screen) on Dec 15 and Dec 30 of 2026 (the page's
// clock): each in its season's place with its mark, its thumbnail drawn and moving, its name and help in
// English, Polish and Japanese uncut; picked, the deck draws it; applied, the profile wears it.
// Screenshots in logs/presets-new/.
//   node scripts/ui/presets-new.mjs [path to hubdeck.exe]
//   node scripts/ui/presets-new.mjs --no-vulkan   # a Windows PC with DirectX 12 only: neither preset is offered
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { clipped } from "./clipped.mjs";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const noVulkan = process.argv.includes("--no-vulkan");
const exe = process.argv.slice(2).find((a) => !a.startsWith("--")) ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-presets-new");
const real = path.join(process.env.APPDATA, "dev.hubdeck.app");
const shots = path.join(root, "logs", "presets-new");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
fs.rmSync(shots, { recursive: true, force: true });
fs.mkdirSync(shots, { recursive: true });
for (const item of ["profiles", "images", "settings.json", "placements.json", "nudges.json"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const settings = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
settings.autoSwitch = false;
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify(settings, null, 2));

const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9497", ...(noVulkan ? { WGPU_BACKEND: "dx12" } : {}) }, stdio: "ignore" });
for (let i = 0; i < 60 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
await sleep(1500);
const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
let browser;
try {
  browser = await chromium.connectOverCDP("http://127.0.0.1:9497");
  let win;
  for (let i = 0; i < 40 && !win; i++) {
    win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
    if (!win) await sleep(500);
  }
  await win.setViewportSize({ width: 1606, height: 1000 });
  await sleep(2500);
  // a first start of the copy may greet with a tour or What's new: closed as a user would
  for (const name of [/^Not now$/, /^Got it$/, /^Skip/, /^Close$/]) {
    const b = win.getByRole("button", { name }).first();
    if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
  }
  const inv = (c, a) => win.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [c, a]);
  const api = (route) => {
    const token = fs.readFileSync(path.join(dir, "api-token"), "utf8").trim();
    const port = fs.readFileSync(path.join(dir, "api-http-port"), "utf8").trim();
    return fetch(`http://127.0.0.1:${port}/api/${route}`, { headers: { Authorization: `Bearer ${token}` } }).then((r) => r.json());
  };
  const NEW = [
    { id: "christmas-gingerbread", name: /Gingerbread|Piernikowe|ジンジャーブレッド/ },
    { id: "newyear-midnight", name: /Midnight over|Północ nad|真夜中/ },
  ];
  await win.context().addInitScript(() => {
    const at = Number(sessionStorage.getItem("walk-day"));
    const lang = sessionStorage.getItem("walk-lang");
    if (lang) localStorage.setItem("hubdeck.language", lang);
    if (!at) return;
    const Real = Date;
    const shift = at - Real.now();
    // eslint-disable-next-line no-global-assign
    Date = class extends Real { constructor(...a) { super(...(a.length ? a : [Real.now() + shift])); } static now() { return Real.now() + shift; } };
  });
  const open = async (day, lang) => {
    await win.evaluate(([d, l]) => (sessionStorage.setItem("walk-day", String(d)), sessionStorage.setItem("walk-lang", l)), [day.getTime(), lang]);
    await win.reload();
    await sleep(3000);
    for (const name of [/^(Not now|Nie teraz)$/, /^(Got it|Rozumiem)$/, /^(Skip|Pomiń)/, /^(Close|Zamknij)$/]) {
      const b = win.getByRole("button", { name }).first();
      if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
    }
    await win.getByRole("button", { name: /^(Living deck|Żywy deck|Wygląd decku|生きているデッキ)/ }).first().click();
    await sleep(1800);
  };
  const list = () => win.locator(".dl-tiles").first().locator(".dl-tile");
  if (noVulkan) {
    await open(new Date(2026, 11, 30, 12), "en");
    await sleep(4000);
    const left = await inv("living_left_out");
    check("the card is opened through DirectX 12 and leaves the two scenes out", left.length === 2, left.join(", "));
    const all = await win.locator(".dl-tile .dl-name").allTextContents();
    check("Deck look offers neither, in the season or out of it", all.length > 10 && !all.some((n) => NEW.some((p) => p.name.test(n))), `${all.length} tiles: ${all.slice(0, 8).join(", ")}`);
    await win.screenshot({ path: path.join(shots, "no-vulkan.png") });
    // the warm-up compiles the other big scenes first (The Tree in the Room alone 37 s through DirectX 12),
    // and a look picked meanwhile waits for the card
    const lines = () => fs.readFileSync(path.join(dir, "logs", "hubdeck.log"), "utf8").split("\n");
    for (let i = 0; i < 150 && !lines().some((l) => /scene programs compiled ahead/.test(l)); i++) await sleep(1000);
    const other = win.locator(".dl-tile", { hasText: /Frost Pane/ }).first();
    await other.click();
    await sleep(6000);
    const pictures = [];
    for (let i = 0; i < 4; i++) (pictures.push((await api("deck/keys"))?.jpeg ?? ""), await sleep(300));
    check("another preset runs there", new Set(pictures).size > 2, `${Math.round((pictures[3].length * 3) / 4 / 1024)} KB`);
    await win.reload();
    await sleep(3000);
    await win.getByRole("button", { name: /Screensaver/ }).first().click();
    await win.locator(".saver-tiles .dl-tile").first().waitFor({ timeout: 8000 });
    await sleep(1500);
    const savers = await win.locator(".saver-tiles .dl-tile").allTextContents();
    check("the Screensaver panel offers neither", savers.length > 10 && !savers.some((n) => NEW.some((p) => p.name.test(n))), `${savers.length} tiles`);
    const log = lines();
    check("the log says so and has no error", log.some((l) => /is left out, it is too big for DirectX 12/.test(l)) && !log.some((l) => /panicked|ERROR/.test(l)), log.find((l) => /living deck: GPU/.test(l))?.slice(-90));
  } else {
  // his trial slots (shader-dir.txt) may wear the same names: theirs have no season's mark
  await open(new Date(2026, 11, 15, 12), "en");
  const dec15 = await list().locator(".dl-name").allTextContents();
  check("on Dec 15 the gingerbread village is among the first", dec15.slice(0, 6).some((n) => NEW[0].name.test(n)), dec15.slice(0, 7).join(", "));
  check("on Dec 15 New Year's Eve waits out of season", (await list().filter({ hasText: NEW[1].name }).filter({ has: win.locator(".dl-season-mark") }).count()) === 0 && (await win.locator("details.dl-season .dl-tile .dl-name").allTextContents()).some((n) => NEW[1].name.test(n)));
  for (const lang of ["en", "pl", "ja"]) {
    await open(new Date(2026, 11, 30, 12), lang);
    const names = await list().locator(".dl-name").allTextContents();
    check(`${lang}: on Dec 30 both lead the list`, NEW.every((p) => names.slice(0, 7).some((n) => p.name.test(n))), names.slice(0, 7).join(", "));
    for (const p of NEW) {
      const tile = list().filter({ hasText: p.name }).first();
      const pictures = await tile.locator("img").evaluateAll((is) => is.map((i) => `${i.getAttribute("src")} ${i.complete && i.naturalWidth}`));
      check(`${lang}: ${p.id} has its thumbnail`, pictures.length > 0 && pictures.every((x) => /looks\/(christmas-gingerbread|newyear-midnight)\.(jpg|webp) [1-9]/.test(x)), pictures.join(" | "));
      check(`${lang}: ${p.id} has its season's mark`, (await tile.locator(".dl-season-mark svg").count()) === 1, await tile.getAttribute("title"));
      await tile.click();
      await sleep(1500);
      const cut = (await clipped(win)).filter((x) => x.text);
      check(`${lang}: ${p.id} picked, nothing cut`, cut.length === 0, cut.map((x) => x.text).join(" | "));
    }
    await win.screenshot({ path: path.join(shots, `${lang}.png`) });
  }
  await open(new Date(2026, 11, 30, 12), "en");
  for (const p of NEW) {
    await list().filter({ hasText: p.name }).first().click();
    await sleep(4000);
    const pictures = [];
    for (let i = 0; i < 4; i++) (pictures.push((await api("deck/keys"))?.jpeg ?? ""), await sleep(300));
    fs.writeFileSync(path.join(shots, `${p.id}.jpg`), Buffer.from(pictures[3], "base64"));
    check(`${p.id} tried: the deck draws it and it moves`, new Set(pictures).size > 2 && pictures[3].length > 60_000, `${Math.round((pictures[3].length * 3) / 4 / 1024)} KB`);
  }
  await win.getByRole("button", { name: "Apply", exact: true }).click();
  await sleep(2500);
  const saved = JSON.parse(fs.readFileSync(path.join(dir, "profiles", `${settings.active}.json`), "utf8"));
  check("applied: the profile wears New Year's Eve", saved.effects?.theme === "newyear-midnight" && saved.effects.layers.some((l) => l.kind === "midnightriver"), JSON.stringify(saved.effects)?.slice(0, 160));
  const log = fs.readFileSync(path.join(dir, "logs", "hubdeck.log"), "utf8").split("\n").filter((l) => /does not compile|panicked|ERROR/.test(l));
  check("no error in the log", log.length === 0, log.slice(-3).join(" / "));
  }
} finally {
  await browser?.close().catch(() => {});
  app.kill();
  spawn("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  await sleep(1500);
}
check("nothing came up on the owner's screen", ...screenClean(dir));
const passed = results.filter(Boolean).length;
console.log(`${passed}/${results.length}${passed === results.length ? "" : " FAILED"}`);
process.exit(passed === results.length ? 0 : 1);
