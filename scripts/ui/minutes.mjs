// The first minutes on test copies with an empty data folder (virtual modules, off screen): the desk's check, the deck made at once, every
// thing touched as a hand would, "Not for me" with another job, saved at the end; a second run that is left puts everything back; then the
// question "should it always do that?" after a key lit up by itself. One copy per kit, two at a time.
//   node scripts/ui/minutes.mjs <hubdeck.exe> <out-dir> [only,names]
import { spawn, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { clipped } from "./clipped.mjs";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");

const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3]), only = process.argv[4]?.split(",");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const RUNS = [
  { name: "whole-pl", lang: "pl", theme: "dark", size: [1280, 820], modules: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3,rollers@6.3.3", steps: 5, no: ["sound", "mic"], next: true },
  { name: "faders-ja", lang: "ja", theme: "light", size: [960, 640], modules: "base@6.1.4.4,keys@6.2.3,faders@6.1.3.4", steps: 4, no: [] },
  { name: "dial-pl", lang: "pl", theme: "light", size: [1100, 720], modules: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4", steps: 5, no: ["sound"], again: true },
  { name: "skip-en", lang: "en", theme: "dark", size: [1280, 820], modules: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4", steps: 5, no: [], skip: true },
].filter((r) => !only || only.includes(r.name));
fs.mkdirSync(out, { recursive: true });
let bad = 0;

async function walk(r, port) {
  const dir = path.join(os.tmpdir(), `hubdeck-minutes-${r.name}`), lines = [], began = Date.now();
  const check = (what, ok, more = "") => (ok || bad++, lines.push(`${ok ? "PASS" : "FAIL"}  ${r.name}: ${what}${more ? `: ${more}` : ""}`));
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port), HUBDECK_VIRTUAL_MODULES: r.modules, HUBDECK_SAMPLE_LEVEL: "0.4" }, stdio: "ignore" });
  let browser, win, n = 0;
  const shot = async (name) => fs.writeFileSync(path.join(out, `${r.name}-${String(n++).padStart(2, "0")}-${name}.png`), await win.screenshot({ timeout: 15000 }));
  const file = (f) => { try { return JSON.parse(fs.readFileSync(path.join(dir, f), "utf8")); } catch { return null; } };
  const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
  const api = (method, url, body) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { method, headers: { Authorization: `Bearer ${read("api-token")}`, "Content-Type": "application/json" }, body: body && JSON.stringify(body) }).then((x) => x.json());
  const until = async (f, ms = 12000) => { for (const end = Date.now() + ms; Date.now() < end; await sleep(100)) if (await f().catch(() => false)) return true; return false; };
  const active = () => { const id = file("settings.json")?.active; return id && file(`profiles/${id}.json`); };
  const words = async (where) => { const c = await clipped(win); check(`no word is cut: ${where}`, !c.length, c.map((x) => `${x.text} (${x.w})`).join(" | ")); };
  const title = () => win.locator(".tour-stop h3").innerText();
  try {
    for (let i = 0; i < 80 && !browser?.isConnected(); i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(400).then(() => null));
    for (let i = 0; i < 60 && !(win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))); i++) await sleep(250);
    win.setDefaultTimeout(12000);
    await win.evaluate(([l, th]) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", th), 0), [r.lang, r.theme]);
    await win.setViewportSize({ width: r.size[0], height: r.size[1] });
    await win.reload();
    await win.waitForSelector(".tour-desk-actions .primary");
    await sleep(700);
    await shot("desk");
    await words("the desk");
    const go = Date.now();
    await win.locator(".tour-desk-actions .primary").click();
    await win.waitForSelector(".tour-stop > .tour-big", { timeout: 30000 });
    check("the deck is made at once", true, `${((Date.now() - go) / 1000).toFixed(1)} s`);
    await shot("hello");
    await words("hello");
    const run = async () => {
      await win.locator(".tour-stop > .tour-big").click();
      const count = await win.locator(".tour-steps i").count();
      check("as many steps as the deck has things for", count === r.steps, String(count));
      for (let i = 0; i < count; i++) {
        await sleep(500);
        const view = await win.evaluate(() => ({ title: document.querySelector(".tour-stop h3")?.textContent, focus: document.activeElement?.tagName }));
        check(`step ${i + 1}: the question has the focus`, view.focus === "H3", view.title);
        await shot(`step${i + 1}`);
        await words(`step ${i + 1}`);
        const picks = win.locator(".tour-scenes .dl-tile, .tour-choices .tour-choice");
        if (await picks.count()) {
          await picks.nth(1).click();
          await sleep(1800);
          await shot(`step${i + 1}-picked`);
          check(`step ${i + 1}: the pick is marked`, (await picks.nth(1).getAttribute("aria-checked")) === "true");
          await win.locator(".tour-stop > .tour-big").click();
          continue;
        }
        const id = ["sound", "mic", "apps"][i];
        const kind = id !== "sound" ? "keys" : r.modules.includes("knobs") ? "knobs" : r.modules.includes("faders") ? "faders" : "dial";
        const index = id === "mic" ? 5 : id === "apps" ? Number(await win.evaluate(() => 0)) : kind === "faders" ? 4 : kind === "knobs" ? 2 : 0;
        const keysBefore = await api("GET", "deck/keys").catch(() => null);
        if (id === "apps") {
          // the program HubDeck has keys for is not always the first
          let felt = false;
          for (let k = 0; k < 5 && !felt; k++) (await api("POST", "test/input", { kind, index: k, gesture: "press" }), (felt = await win.locator(".tour-felt").waitFor({ timeout: 1500 }).then(() => true, () => false)));
        } else await api("POST", "test/input", { kind, index, gesture: kind === "keys" ? "press" : kind === "faders" ? "slide" : "turn", value: kind === "faders" ? 30 : 1 });
        const felt = await win.locator(".tour-felt").waitFor({ timeout: 5000 }).then(() => true, () => false);
        check(`step ${i + 1} (${id}): the touch is felt`, felt);
        if (!felt) { await shot(`step${i + 1}-nofelt`); await win.locator(".tour-stop > .tool").first().click(); continue; }
        await sleep(500);
        if (id === "apps") { const after = await api("GET", "deck/keys").catch(() => null); check("the program's own keys are on the deck", !!after && JSON.stringify(after) !== JSON.stringify(keysBefore)); }
        await shot(`step${i + 1}-felt`);
        await words(`step ${i + 1}, felt`);
        if (r.no.includes(id)) {
          await win.locator(".tour-stop .row .tool").nth(1).click();
          await sleep(300);
          await shot(`step${i + 1}-instead`);
          await words(`step ${i + 1}, instead`);
          await win.locator(".tour-choice").first().click();
        } else await win.locator(".tour-stop .row .primary").click();
      }
    };
    if (r.skip) {
      // "Skip" beside "Your deck works already" leaves out the showing, not the deck
      await win.locator(".tour-head .ghost").click();
      await win.waitForSelector(".deck-area", { timeout: 15000 });
      await sleep(800);
      const p = active(), s = file("settings.json");
      check("skipped: the deck made is kept and is the home one", !s.drafts?.length && s.fallback === p?.id && Object.keys(p?.controls ?? {}).length > 5, `${p?.name}: ${Object.keys(p?.controls ?? {}).length} controls`);
      check("skipped: the first start is over", s.onboarded === true);
      await shot("skipped");
      return;
    }
    await run();
    await win.waitForSelector(".tour-kept", { timeout: 15000 });
    await sleep(500);
    await shot("saved");
    await words("saved");
    const p = active(), c = p?.controls ?? {};
    check("the deck is saved and is the home one", !!p && !file("settings.json").drafts?.length && file("settings.json").fallback === p.id, p?.name);
    if (r.no.includes("mic")) check("the microphone's key has the other job", c["keys.5"]?.action === "core.launch", c["keys.5"]?.action);
    if (r.no.includes("sound")) check("the sound's other way is on the deck", r.modules.includes("knobs") ? c["knobs.0"]?.action === "core.brightness" : true, c["knobs.0"]?.action ?? c.dial?.action);
    check("the scene picked is worn", !!p?.effects?.theme, p?.effects?.theme);
    if (r.steps === 5) check("the round screen shows the pick", c.dial?.action === "core.clock", c.dial?.action);
    check("the first start is over", file("settings.json").onboarded === true);
    await win.locator(".tour-stop > .tour-big").click();
    check("the last button opens Change something", await win.locator(".change-panel").waitFor({ timeout: 5000 }).then(() => true, () => false));
    await sleep(500);
    await shot("change");
    if (r.next) {
      // three times one key after another: the second one is lit by itself, and the panel asks about it once
      const press = (i) => api("POST", "test/input", { kind: "keys", index: i, gesture: "press" });
      for (let i = 0; i < 5; i++) (await press(10), await sleep(500), await press(13), await sleep(500));
      await press(10);
      check("the button over the deck has a dot: a question waits", await win.locator(".change-chip .chip-dot").waitFor({ timeout: 6000 }).then(() => true, () => false));
      await win.locator(".change-chip").click();
      check("the question comes once a key lit up by itself", await win.locator(".tip-card").waitFor({ timeout: 6000 }).then(() => true, () => false));
      await shot("tip");
      await words("the question");
      await win.locator(".tip-card .tool").nth(1).click();
      await sleep(700);
      check("\"Don't\" switches it off, and the question goes", file("settings.json").motion?.next === false && !(await win.locator(".tip-card").count()));
    }
    if (r.again) {
      // the same from the list of what it can do, left in the middle
      const was = JSON.stringify(active()), before = fs.readdirSync(path.join(dir, "profiles")).length;
      await win.locator('[data-place="assistant"], .sh-rail button').filter({ hasText: /Asystent|Assistant/ }).first().click();
      await win.locator(".as-start button, .assistant button").filter({ hasText: /Pokaż mi|jeszcze raz|przewodnik/i }).first().click();
      await win.waitForSelector(".tour-stop > .tour-big", { timeout: 30000 });
      await win.locator(".tour-stop > .tour-big").click();
      await sleep(500);
      await win.locator(".tour-head .ghost").click();
      await sleep(1200);
      check("left in the middle: the deck is as it was", JSON.stringify(active()) === was && fs.readdirSync(path.join(dir, "profiles")).length === before);
    }
    const log = fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
    check("no panic in the log", !/panicked/.test(log));
  } catch (e) {
    if (win) await shot("failed").catch(() => {});
    check("the walk", false, `${e.message.split("\n")[0]} (${win ? await title().catch(() => "") : ""})`);
  } finally {
    await browser?.close().catch(() => {});
    spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
    check("nothing came up on the owner's screen", ...screenClean(dir));
    lines.push(`      ${r.name}: ${((Date.now() - began) / 1000).toFixed(0)} s`);
    console.log(lines.join("\n"));
  }
}
setTimeout(() => (console.log("FAIL  the walk ends in time"), process.exit(1)), 170000);
const queue = [...RUNS];
await Promise.all([9581, 9582].map(async (port) => { for (let r; (r = queue.shift()); ) await walk(r, port); }));
process.exit(bad ? 1 : 0);
