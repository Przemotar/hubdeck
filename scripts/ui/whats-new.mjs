// What's new (the owner's own shape, 2026-12-23) on a test copy, virtual modules, the window off screen: it comes up by itself once for somebody
// who updated, the preview goes on by itself and its film plays, a scene goes on trial and the window comes back
// after Undo, the details have every version, Escape closes, it does not come again; a first install never sees it.
//   node scripts/ui/whats-new.mjs <hubdeck.exe> [out-dir]
import { spawn, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { clipped } from "./clipped.mjs";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3] ?? "logs/whats-new"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
let bad = 0;
const profile = { version: 1, id: "5e0c7b1a-1111-4222-8333-944445555666", name: "Deck", apps: [], pages: [], controls: { "keys.0": { action: "core.media", params: { command: "playPause" }, look: { label: "Play", icon: "play" } } } };
async function run([name, lang, theme, w, h], port) {
  const dir = path.join(os.tmpdir(), `hubdeck-new-${name}`), lines = [], check = (what, ok, more = "") => (ok || bad++, lines.push(`${ok ? "PASS" : "FAIL"}  ${name}: ${what}${more ? `: ${more}` : ""}`));
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
  const fresh = name === "first-install";
  if (!fresh) {
    fs.writeFileSync(path.join(dir, "profiles", `${profile.id}.json`), JSON.stringify(profile));
    fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, autoProfiles: false, active: profile.id, fallback: profile.id, language: lang }));
  }
  const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port), HUBDECK_VIRTUAL_MODULES: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3" }, stdio: "ignore" });
  let browser, win;
  try {
    for (let i = 0; i < 80 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(400).then(() => null));
    for (let i = 0; i < 60 && !(win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))); i++) await sleep(250);
    win.setDefaultTimeout(12000);
    await win.evaluate(([l, th]) => (localStorage.clear(), localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", th), 0), [lang, theme]);
    await win.setViewportSize({ width: w, height: h });
    await win.reload();
    if (fresh) {
      await win.waitForSelector(".tour-page");
      await win.locator(".tour-head .ghost").click();
      await win.waitForSelector(".change-panel");
      await sleep(2500);
      check("somebody new does not see it", !(await win.locator(".wn").count()));
      check("nothing is new since the last version", !/\d/.test(await win.locator('[data-go="can"] small').innerText()), await win.locator('[data-go="can"] small').innerText());
      return;
    }
    await win.waitForSelector(".wn");
    await sleep(1500);
    const shot = async (n) => fs.writeFileSync(path.join(out, `${name}-${n}.png`), await win.screenshot({ timeout: 15000 }));
    const words = async (where) => { const c = await clipped(win); check(`no word is cut: ${where}`, !c.length, c.map((x) => x.text).join(" | ")); };
    const now = () => win.locator('.wn-list [aria-current="true"]').getAttribute("data-new");
    check("it comes up by itself", true, `${await win.locator(".wn-list button").count()} things`);
    check("its film plays", await win.evaluate(() => [...document.querySelectorAll(".wn video")].some((v) => !v.paused && v.currentTime > 0)));
    await shot("1");
    await words("the list");
    const first = await now();
    await sleep(6500);
    check("the preview goes on by itself", (await now()) !== first, `${first} -> ${await now()}`);
    // a pick shows at once and stays (the owner, 2026-12-23: switching was very slow)
    await sleep(2500);
    const slow = [];
    for (const id of ["icons", "change", "dial", "smooth", "self", "keys", "window", "scenes"]) {
      const ms = await win.evaluate(
        (id) =>
          new Promise((done) => {
            const from = performance.now(), v = () => document.querySelector(`.wn-shot.is-on[data-film="${id}"] video`);
            const look = () => (v() && !v().paused && v().readyState > 2 ? done(performance.now() - from) : performance.now() - from > 3000 ? done(3000) : requestAnimationFrame(look));
            document.querySelector(`[data-new="${id}"]`).click();
            look();
          }),
        id,
      );
      slow.push([id, Math.round(ms)]);
      if (id === "change") (await sleep(900), await shot("5-change"));
      else await sleep(250);
    }
    check("a pick plays its film within 120 ms", slow.every(([, ms]) => ms <= 120), slow.map((x) => x.join(" ")).join(", "));
    await sleep(9800);
    check("and stays with it", (await now()) === "scenes", await now());
    for (const id of ["scenes"]) {
      await win.locator(`[data-new="${id}"]`).click();
      await win.locator(".wn-captions .is-on .wn-go").click();
      await win.waitForSelector(".change-bar");
      await sleep(900);
      check(`${id}: on trial over the deck, the window stands aside`, !(await win.locator(".wn").count()), await win.locator(".change-bar b").innerText());
      await shot("2-trial");
      await win.locator(".change-bar .tool").last().click();
      await win.waitForSelector(".wn");
      check(`${id}: after Undo the window is back at it`, (await now()) === id);
    }
    await win.locator('[data-new="change"]').click();
    await sleep(2600);
    await shot("3");
    await win.locator(".wn-details").first().click();
    await win.waitForSelector(".wn-pages h2");
    await sleep(400);
    check("the details have every version", (await win.locator(".wn-log nav button").count()) >= 24, String(await win.locator(".wn-log nav button").count()));
    check("in the person's language", lang !== "pl" || /Okno od nowa/.test(await win.locator(".wn-pages article").first().innerText()));
    await shot("4");
    await words("the details");
    await win.keyboard.press("Escape");
    await win.waitForSelector(".wn-list");
    await win.keyboard.press("Escape");
    await sleep(400);
    check("Escape closes it", !(await win.locator(".wn").count()));
    // where the buttons lead, from Help and feedback's way in
    for (const [id, there] of [["icons", "#icon-material"], ["dial", "#dial-face"], ["change", ".change-panel"], ["window", ".finder.is-open"], ["keys", ".can-group"]]) {
      await win.evaluate(() => (window.dispatchEvent(new CustomEvent("hubdeck:whats-new")), 0));
      await win.locator(`[data-new="${id}"]`).click();
      await win.locator(".wn-captions .is-on .wn-go").click();
      check(`${id}: the button leads there`, await win.locator(there).first().waitFor({ timeout: 6000 }).then(() => true, () => false));
      await win.keyboard.press("Escape");
      await sleep(300);
    }
    await win.reload();
    await win.waitForSelector(".sh-rail");
    await sleep(2000);
    check("it does not come again", !(await win.locator(".wn").count()));
  } catch (e) {
    if (win) fs.writeFileSync(path.join(out, `${name}-failed.png`), await win.screenshot().catch(() => Buffer.alloc(0)));
    check("the walk", false, e.message.split("\n")[0]);
  } finally {
    await browser?.close().catch(() => {});
    spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
    check("nothing came up on the owner's screen", ...screenClean(dir));
    console.log(lines.join("\n"));
  }
}
await Promise.all([["pl-dark", "pl", "dark", 1440, 900], ["ja-small", "ja", "light", 960, 640], ["first-install", "en", "dark", 1280, 820]].map((r, i) => run(r, 9651 + i * 2)));
process.exit(bad ? 1 : 0);
