// How fast the window answers a hand (the owner, 2026-12-23: start the app, click through it and
// measure it): the real app on a test copy (his profiles, a scene moving, virtual modules, off screen), real clicks through every place of
// the window, twice: the first visit and again. For each click: the time from the press to the next picture on the screen (the browser's own
// Event Timing), the longest stop of the pictures in the second after it, and when the last picture and word of the new view was there.
//   node scripts/ui/clicks.mjs <hubdeck.exe> [out-dir]         # clicks.json, the worst ten in words; exit 1 over the limits
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";

const LIMIT = { answer: 200, typical: 100, stop: 150, shown: 800, again: 400 };
const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3] ?? "logs/clicks"), dir = path.join(os.tmpdir(), "hubdeck-clicks"), port = 9581;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), real = path.join(process.env.APPDATA ?? "", "dev.hubdeck.app");
for (const d of [dir, out]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
for (const item of ["profiles", "images", "settings.json", "placements.json", "pet.json", "taste.json"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const settings = JSON.parse(fs.readFileSync(path.join(dir, "settings.json"), "utf8"));
Object.assign(settings, { autoSwitch: false, onboarded: true });
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify(settings));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port) }, stdio: "ignore" });
const rows = [];
let bad = 0, browser, win;
const check = (what, ok, more = "") => (ok || bad++, console.log(`${ok ? "PASS" : "FAIL"}  ${what}${more ? `: ${more}` : ""}`));
try {
  for (let i = 0; i < 80 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(400).then(() => null));
  for (let i = 0; i < 60 && !(win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))); i++) await sleep(250);
  win.setDefaultTimeout(4000);
  await win.setViewportSize({ width: 1500, height: 940 });
  await win.waitForSelector(".sh-rail");
  await sleep(8000); // the scenes are compiled ahead, the first pictures are in
  await win.evaluate(() => {
    const m = (window.__m = { events: [], gaps: [], last: 0, dom: 0 });
    new PerformanceObserver((l) => l.getEntries().forEach((e) => /^(pointerdown|pointerup|click|keydown)$/.test(e.name) && m.events.push([e.startTime, e.duration]))).observe({ type: "event", durationThreshold: 16, buffered: false });
    const tick = (t) => (m.last && m.gaps.push([t, t - m.last]), (m.last = t), requestAnimationFrame(tick));
    requestAnimationFrame(tick);
    // what the view itself brings, not the living pictures of the deck
    new MutationObserver((all) => all.some((x) => !(x.target.closest?.("svg.dk, .wn-list u, .sh-profile") ?? false) && (x.addedNodes.length || x.removedNodes.length)) && (m.dom = performance.now())).observe(document.body, { subtree: true, childList: true });
  });
  const press = async (name, sel, n = 0) => {
    const target = win.locator(sel).nth(n);
    const box = await target.boundingBox({ timeout: 2500 }).catch(() => null);
    if (!box) return void rows.push({ name, missing: true });
    if (box.y > 930 || box.y < 0) await target.scrollIntoViewIfNeeded().catch(() => {});
    const b = (await target.boundingBox()) ?? box, x = b.x + Math.min(b.width / 2, 60), y = b.y + b.height / 2;
    await win.mouse.move(x, y);
    await sleep(120);
    const from = await win.evaluate(() => performance.now());
    await win.mouse.click(x, y);
    await sleep(1000);
    const r = await win.evaluate(async (from) => {
      const m = window.__m, now = performance.now();
      const pics = [...document.images].filter((i) => i.getBoundingClientRect().width && i.getBoundingClientRect().top < innerHeight && !i.closest("svg"));
      const done = pics.filter((i) => i.complete).length;
      const load = performance.getEntriesByType("resource").filter((e) => e.startTime >= from && /\.(webp|jpg|png|mp4|js|json)/.test(e.name)).map((e) => e.responseEnd);
      const r = { answer: Math.max(0, ...m.events.filter((e) => e[0] >= from - 5).map((e) => e[1])), stop: Math.max(0, ...m.gaps.filter((g) => g[0] > from && g[0] < now).map((g) => g[1])), shown: Math.max(m.dom > from ? m.dom - from : 0, ...load.map((t) => t - from), 0), waiting: pics.length - done };
      m.events.length = 0;
      m.gaps.length = 0;
      performance.clearResourceTimings();
      return r;
    }, from);
    rows.push({ name, ...Object.fromEntries(Object.entries(r).map(([k, v]) => [k, Math.round(v)])) });
  };
  const idle = async () => (await sleep(1500), await win.evaluate(() => { const g = window.__m.gaps.splice(0).map((x) => x[1]); return { fps: Math.round(1000 / (g.reduce((a, b) => a + b, 0) / g.length)), worst: Math.round(Math.max(...g)) }; }));
  const steps = async (t) => {
    if (await win.locator(".wn-x").count()) {
      for (const id of ["scenes", "icons", "change", "dial", "smooth", "self", "keys", "window"]) await press(`${t} What's new: ${id}`, `[data-new="${id}"]`);
      await press(`${t} What's new: details`, ".wn-details");
      await press(`${t} What's new: version 0.2.6`, ".wn-log nav button", 4);
      await press(`${t} What's new: close`, ".wn-x");
    }
    for (const g of ["things", "look", "program", "can"]) if (await win.locator(`[data-go="${g}"]`).count()) (await press(`${t} Change something: ${g}`, `[data-go="${g}"]`), await press(`${t} Change something: back`, ".change-back"));
    for (const n of [0, 4, 7, 12]) await press(`${t} a key`, "g.dk-ctl", n);
    for (const n of [1, 2]) await press(`${t} the key's Hold, Double press`, ".inspector .tab, .insp .tab", n);
    await press(`${t} back to Change something`, ".change-chip");
    await press(`${t} Look`, '[data-place="look"]');
    for (const p of await win.locator("[data-part]").evaluateAll((all) => all.map((e) => e.dataset.part))) await press(`${t} Look: ${p}`, `[data-part="${p}"]`);
    await press(`${t} Look: scenes again`, '[data-part="scenes"]');
    for (const id of ["winter-aurora", "calm-aquarium", "japan-tokyo-rain"]) await press(`${t} a scene: ${id}`, `[data-scene="${id}"]`);
    await press(`${t} Assistant`, '[data-place="assistant"]');
    await press(`${t} Services`, '[data-place="services"]');
    await press(`${t} Services: plugin catalog`, "button.tab", 1);
    await press(`${t} Services: installed`, "button.tab", 2);
    await press(`${t} Settings`, '[data-place="settings"]');
    for (const n of [1, 2, 3, 4]) await press(`${t} Settings: section ${n + 1}`, ".settings-page .settings-nav-item, .settings-nav-item", n);
    await press(`${t} Deck`, '[data-place="deck"]');
    await press(`${t} the list of profiles`, ".sh-profile");
    await win.keyboard.press("Escape");
    await sleep(300);
    await press(`${t} the search`, ".finder input, .sh-find input, [role=combobox]");
    await win.keyboard.press("Escape");
    await sleep(300);
  };
  const before = await idle();
  await steps("first");
  await win.evaluate(() => (window.dispatchEvent(new CustomEvent("hubdeck:whats-new")), 0));
  await sleep(1200);
  await steps("again");
  const after = await idle();
  fs.writeFileSync(path.join(out, "clicks.json"), JSON.stringify(rows, null, 1));
  const real_ = rows.filter((r) => !r.missing), by = (k) => real_.map((r) => r[k]).sort((a, b) => a - b), q = (k, p) => by(k)[Math.floor((real_.length - 1) * p)];
  const worst = (k, n = 6) => [...real_].sort((a, b) => b[k] - a[k]).slice(0, n).map((r) => `${r.name} ${r[k]}`).join(" | ");
  check("every place was there to press", !rows.some((r) => r.missing), rows.filter((r) => r.missing).map((r) => r.name).join(", ") || `${real_.length} presses`);
  check(`the window answers: half under ${q("answer", 0.5)} ms, 9 of 10 under ${q("answer", 0.9)}, limit ${LIMIT.typical}`, q("answer", 0.9) <= LIMIT.typical);
  check(`no press waits over ${LIMIT.answer} ms`, by("answer").at(-1) <= LIMIT.answer, worst("answer"));
  check(`the pictures never stop for over ${LIMIT.stop} ms after a press`, by("stop").at(-1) <= LIMIT.stop, worst("stop"));
  const back = real_.filter((r) => r.name.startsWith("again")).map((r) => r.shown);
  check(`everything is on the screen in ${LIMIT.shown} ms the first time, in ${LIMIT.again} after`, by("shown").at(-1) <= LIMIT.shown && Math.max(...back) <= LIMIT.again && !real_.some((r) => r.waiting), worst("shown") + (real_.some((r) => r.waiting) ? ` | still loading: ${real_.filter((r) => r.waiting).map((r) => r.name).join(", ")}` : ""));
  console.log(`      at rest: ${before.fps} pictures a second before (longest stop ${before.worst} ms), ${after.fps} after (${after.worst} ms)`);
} catch (e) {
  check("the walk", false, e.message.split("\n").slice(0, 3).join(" | "));
} finally {
  await browser?.close().catch(() => {});
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  check("nothing came up on the owner's screen", ...screenClean(dir));
}
process.exit(bad ? 1 : 0);
