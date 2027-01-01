// What's new on test copies, virtual modules, the window off screen: once for somebody who updated, with every version they missed; the scenes
// go on by themselves until somebody picks; every button leads to what it names; a scene goes on trial and the window comes back after Undo;
// the whole list, Escape, arrows and Tab; calm with reduced motion; a first install never sees it. The version is told to the window here.
//   node scripts/ui/whats-new.mjs <hubdeck.exe> [out-dir] [only,names]
import { spawn, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { clipped } from "./clipped.mjs";
import { tellVersion } from "./hidden-copy.mjs";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3] ?? "logs/whats-new"), only = process.argv[4]?.split(","), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
let bad = 0;
const profile = { version: 1, id: "5e0c7b1a-1111-4222-8333-944445555666", name: "Deck", apps: [], pages: [], controls: { "keys.0": { action: "core.media", params: { command: "playPause" }, look: { label: "Play", icon: "play" } } } };
const RUNS = [
  { name: "skipped-pl", lang: "pl", theme: "dark", size: [1280, 820], version: "1.1.1", mark: null, first: "hubs", versions: ["1.1.1", "1.1", "1.0.1", "1.0", "0.2.9", "0.2.8"], title: /ominęło/, buttons: true },
  { name: "one-pl", lang: "pl", theme: "dark", size: [1280, 820], version: "1.1.0", mark: "1.0", first: "hubs", versions: [], title: /w 1\.1$/, yours: /^7 z tych nowości/, keyboard: true },
  { name: "updated-ja", lang: "ja", theme: "light", size: [960, 640], version: "1.1.1", mark: "1.1", first: "hubs", versions: ["1.1.1", "1.1"], title: /1\.1/, calm: true },
  { name: "first-install", lang: "en", theme: "dark", size: [1280, 820], version: "1.1.1", fresh: true },
  { name: "jumped-pl", lang: "pl", theme: "dark", size: [1280, 820], version: "1.1.2", mark: "1.0", first: "hubs", versions: ["1.1.2", "1.1.1", "1.1"], title: /1\.1/ },
  { name: "mends-only", lang: "en", theme: "dark", size: [1280, 820], version: "1.1.2", mark: "1.1.1", quiet: true },
].filter((r) => !only || only.includes(r.name));
const LEADS = {
  hubs: ".wn-pages h2", lamp: '[data-action-row="core.lamp"]', twitch: "#svc-twitch", keep: "#motion-keep", clip: '[data-action-row="core.clip"]', camera: '[data-action-row="core.camera"]', two: ".dk-ctl.is-selected", pages: '[data-action-row="core.nextPage"]',
  window: ".finder.is-open #find", assistant: '[data-place="assistant"][aria-current="page"]', change: ".change-panel", self: ".can-group", dial: "#dial-face", live: '[data-action-row="core.cutout"]', icons: "#icon-material", start: ".tour-page",
};
async function run(r, port) {
  const { name, lang } = r, dir = path.join(os.tmpdir(), `hubdeck-new-${name}`), lines = [], check = (what, ok, more = "") => (ok || bad++, lines.push(`${ok ? "PASS" : "FAIL"}  ${name}: ${what}${more ? `: ${more}` : ""}`));
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
  if (!r.fresh) {
    fs.writeFileSync(path.join(dir, "profiles", `${profile.id}.json`), JSON.stringify(profile));
    fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, autoProfiles: false, active: profile.id, fallback: profile.id, language: lang }));
  }
  const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port), HUBDECK_VIRTUAL_MODULES: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3" }, stdio: "ignore" });
  let browser, win;
  try {
    for (let i = 0; i < 80 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(400).then(() => null));
    for (let i = 0; i < 60 && !(win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))); i++) await sleep(250);
    win.setDefaultTimeout(12000);
    await tellVersion(win, r.version);
    await win.evaluate(([l, th, mark]) => (localStorage.clear(), localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", th), mark && localStorage.setItem("hubdeck.whatsNewSeen", mark), 0), [lang, r.theme, r.mark]);
    if (r.calm) await win.emulateMedia({ reducedMotion: "reduce" });
    await win.setViewportSize({ width: r.size[0], height: r.size[1] });
    await win.reload();
    if (r.fresh) {
      await win.waitForSelector(".tour-page");
      await win.locator(".tour-head .ghost").click();
      await win.waitForSelector(".change-panel");
      await sleep(2500);
      check("somebody new does not see it", !(await win.locator(".wn").count()));
      check("nothing is new since the last version", !/\d/.test(await win.locator('[data-go="can"] small').innerText()), await win.locator('[data-go="can"] small').innerText());
      check("and this version counts as seen", (await win.evaluate(() => localStorage.getItem("hubdeck.whatsNewSeen"))) === r.version);
      return;
    }
    if (r.quiet) {
      await win.waitForSelector(".deck-area");
      await sleep(3000);
      check("mends alone do not open it", !(await win.locator(".wn").count()));
      await win.evaluate(() => (window.dispatchEvent(new CustomEvent("hubdeck:whats-new")), 0));
      await win.waitForSelector(".wn-list");
      const first = win.locator(".wn-list section").first();
      check("the menu has them, on top", (await first.locator("h2 > b").innerText()) === r.version);
      await first.locator("summary").click();
      check("each by name", (await first.locator("details p").count()) === 4, (await first.locator("details p").allInnerTexts()).join(" | "));
      fs.writeFileSync(path.join(out, `${name}-1.png`), await win.screenshot({ timeout: 15000 }));
      return;
    }
    await win.waitForSelector(".wn");
    await sleep(1200);
    const shot = async (n) => fs.writeFileSync(path.join(out, `${name}-${n}.png`), await win.screenshot({ timeout: 15000 }));
    const words = async (where) => { const c = (await clipped(win)).filter((x) => !x.outOfRow); check(`no word is cut: ${where}`, !c.length, c.map((x) => x.text).join(" | ")); };
    const now = () => win.locator('.wn-list [aria-current="true"]').getAttribute("data-new");
    const again = async () => (await win.evaluate(() => (window.dispatchEvent(new CustomEvent("hubdeck:whats-new")), 0)), await win.waitForSelector(".wn-list"));
    check("it comes up by itself", true, await win.locator("#wn-title").innerText());
    check("its title says which news it is", r.title.test(await win.locator("#wn-title").innerText()));
    check("the versions somebody missed, newest first", (await win.locator(".wn-list h2 > b").allInnerTexts()).join() === r.versions.join(), (await win.locator(".wn-list h2 > b").allInnerTexts()).join(" "));
    if (r.yours) check("how many came from people", r.yours.test(await win.locator(".wn-head .wn-yours").innerText()), await win.locator(".wn-head .wn-yours").innerText());
    check("the biggest thing plays first", (await now()) === r.first, await now());
    check("at most three ordinary things stand open in a version, the rest is folded", await win.locator(".wn-list section").evaluateAll((l) => l.every((s) => s.querySelectorAll(":scope > .wn-mid").length <= 3 && !s.querySelector("details[open]"))));
    check("one scene is drawn", (await win.locator(".n-act").count()) === 1);
    await shot("1");
    await words("the stage");
    if (r.calm) {
      check("nothing moves with reduced motion", (await win.evaluate(() => document.querySelector(".wn").getAnimations({ subtree: true }).filter((a) => a.playState === "running").length)) === 0);
      await sleep(8500);
      check("and it goes nowhere by itself", (await now()) === r.first, await now());
    } else {
      const first = await now();
      await sleep(7600);
      check("it goes on by itself", (await now()) !== first, `${first} -> ${await now()}`);
      check("the scene before is gone", await win.waitForFunction(() => document.querySelectorAll(".n-act").length === 1, null, { timeout: 2500 }).then(() => true, () => false));
    }
    if (r.keyboard) {
      await win.locator('[data-new="hubs"]').click();
      await win.keyboard.press("ArrowDown");
      check("the arrows pick the next", (await now()) === "lamp" && (await win.evaluate(() => document.activeElement.dataset.new)) === "lamp");
      let inside = true;
      for (let i = 0; i < 30; i++) (await win.keyboard.press(i < 20 ? "Tab" : "Shift+Tab"), (inside &&= await win.evaluate(() => !!document.activeElement.closest(".wn"))));
      check("Tab stays in the window", inside);
      await sleep(8500);
      check("what was picked stays", (await now()) === "lamp", await now());
    }
    if (r.buttons) {
      await win.locator('[data-new="scenes"]').click();
      await win.locator(".wn-go").click();
      await win.waitForSelector(".change-bar");
      await sleep(900);
      check("scenes: on trial over the deck, the window stands aside", !(await win.locator(".wn").count()), await win.locator(".change-bar b").innerText());
      await shot("trial");
      await win.locator(".change-bar .tool").last().click();
      await win.waitForSelector(".wn");
      check("scenes: after Undo the window is back at it", (await now()) === "scenes");
      for (const [id, there] of Object.entries(LEADS)) {
        await win.evaluate(() => (localStorage.removeItem("hubdeck.whatsNewSeen"), 0));
        await win.reload();
        await win.waitForSelector(".wn");
        const row = win.locator(`[data-new="${id}"]`);
        if (!(await row.isVisible())) await row.evaluate((e) => (e.closest("details").open = true));
        await row.click();
        const says = await win.locator(".wn-go").innerText();
        await sleep(900);
        const dead = await win.evaluate(() => [...document.querySelectorAll(".n-act :is(.n-cam, .n-screen > div, .n-to1, .n-to2, .n-l1, .n-l2, .n-v1, .n-v2, .n-v3, .n-ask p, .n-chat p, .n-win, .n-res, .n-pre, .n-tap, .n-turn, .n-arc, .n-ring, .n-while, .n-zoom, .n-flipa, .n-flipb, .n-spin, .n-swap, .n-side, .n-rim)")].filter((e) => !e.getAnimations().some((a) => a.playState === "running")).map((e) => e.getAttribute("class") ?? e.tagName));
        check(`${id}: every part that moves moves`, !dead.length, [...new Set(dead)].join(" "));
        await win.locator(".wn-go").click();
        const at = await win.locator(there).first().waitFor({ timeout: 6000 }).then(() => true, () => false);
        await sleep(700);
        const seen = at && (await win.locator(there).first().evaluate((e) => { const b = e.getBoundingClientRect(); return b.height > 0 && b.top < innerHeight - 10 && b.bottom > 0; }));
        check(`${id}: "${says}" leads there`, seen && (id === "hubs") === !!(await win.locator(".wn").count()));
        if (["two", "lamp", "live", "keep"].includes(id)) await shot(`leads-${id}`);
      }
      await win.locator(".tour-head .ghost").click();
      await win.waitForSelector(".sh-rail");
      await again();
      check("from the menu: this line's news", /1\.1/.test(await win.locator("#wn-title").innerText()), await win.locator("#wn-title").innerText());
      await win.keyboard.press("Escape");
    } else {
      await win.locator(".wn-details").click();
      await win.waitForSelector(".wn-pages h2");
      await sleep(400);
      check("the whole list has every version", (await win.locator(".wn-log nav button").count()) >= 24, String(await win.locator(".wn-log nav button").count()));
      await shot("list");
      await words("the whole list");
      await win.keyboard.press("Escape");
      await win.waitForSelector(".wn-list");
      await win.keyboard.press("Escape");
    }
    await sleep(400);
    check("Escape closes it", !(await win.locator(".wn").count()));
    check("the version is remembered", (await win.evaluate(() => localStorage.getItem("hubdeck.whatsNewSeen"))) === r.version);
    await win.reload();
    await win.waitForSelector(".sh-rail");
    await sleep(2000);
    check("it does not come again", !(await win.locator(".wn").count()));
    const want = r.buttons ? ["news.seen", "news.picked", "news.tried", "news.details"] : r.keyboard ? ["news.seen", "news.picked", "news.details"] : ["news.seen", "news.details"];
    const steps = await win.evaluate(() => window.__steps);
    check("it counts what was seen and pressed", want.every((s) => steps.includes(s)), [...new Set(steps)].join(" "));
  } catch (e) {
    if (win) fs.writeFileSync(path.join(out, `${name}-failed.png`), await win.screenshot().catch(() => Buffer.alloc(0)));
    check("the walk", false, e.message.split("\n").slice(0, 3).join(" "));
  } finally {
    await browser?.close().catch(() => {});
    spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
    check("nothing came up on the owner's screen", ...screenClean(dir));
    console.log(lines.join("\n"));
  }
}
for (let i = 0; i < RUNS.length; i += 3) await Promise.all(RUNS.slice(i, i + 3).map((r, k) => run(r, 9651 + (i + k) * 2)));
process.exit(bad ? 1 : 0);
