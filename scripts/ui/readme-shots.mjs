// The README's and the site's screenshots of the window (docs/images: main, living-deck, can, plugins), from a test copy with a deck written here: its
// window off screen, virtual modules, nothing of the owner's (no programs, windows, songs). The engine draws the keys, so the scenes are real.
//   node scripts/ui/readme-shots.mjs <hubdeck.exe> [out-dir] [deck,plugins]     # default docs/images, both
import { spawn, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { clipped } from "./clipped.mjs";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const exe = path.resolve(process.argv[2]), out = path.resolve(process.argv[3] ?? "docs/images"), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.mkdirSync(out, { recursive: true });
const PL = process.env.SHOT_LANG === "pl", LANG = PL ? "pl" : "en"; // SHOT_LANG=pl: the same in Polish, for "What's new"
const SAY = { Mic: "Mikrofon", Record: "Nagraj", Replay: "Powtórka", Screenshot: "Zrzut", Focus: "Skupienie", Copy: "Kopiuj", Paste: "Wklej", Undo: "Cofnij", Find: "Szukaj", "Lights out": "Wygaś", Previous: "Wstecz", Play: "Graj", Next: "Dalej", Mute: "Wycisz", Clock: "Zegar", Brightness: "Jasność", Volume: "Głośność", "Mic level": "Mikrofon", Scroll: "Przewijanie", Sideways: "Na boki", "My deck": "Mój deck" };
const HUE = { talk: "#ff7d7d", media: "#4fe0c0", work: "#8fb4ff", time: "#ffc46b", fun: "#c79bff" };
const key = (action, label, icon, hue, params = {}) => ({ action, params, look: { label: PL ? (SAY[label] ?? label) : label, icon, bg: "#1b1a20", fg: "#e6e4ee", iconColor: HUE[hue] } });
const KEYS = [
  key("core.mic", "Mic", "mic", "talk"), key("obs.record", "Record", "circle-dot", "talk"), key("obs.replay", "Replay", "rotate-ccw", "talk"), key("core.hotkey", "Screenshot", "camera", "work", { keys: "Win+Shift+S" }), key("core.pomodoro", "Focus", "timer", "time", { focus: 25, short: 5, long: 15, rounds: 4, press: "startPause", sound: "on" }),
  key("core.hotkey", "Copy", "copy", "work", { keys: "Ctrl+C" }), key("core.hotkey", "Paste", "clipboard-paste", "work", { keys: "Ctrl+V" }), key("core.hotkey", "Undo", "undo-2", "work", { keys: "Ctrl+Z" }), key("core.hotkey", "Find", "search", "work", { keys: "Ctrl+F" }), key("core.saver", "Lights out", "moon", "fun", { effect: "" }),
  key("core.media", "Previous", "skip-back", "media", { command: "previous" }), key("core.media", "Play", "play", "media", { command: "playPause" }), key("core.media", "Next", "skip-forward", "media", { command: "next" }), key("core.volume", "Mute", "volume-x", "media", { target: "system" }), key("core.pet", "Mochi", "heart", "fun", { name: "Mochi", press: "dial" }),
];
const led = (action, label, icon, hue, params) => { const b = key(action, label, icon, hue, params); b.look.led = HUE[hue]; b.look.ledLevel = true; return b; };
const profile = {
  version: 1, id: "5e0c7b1a-1111-4222-8333-944445555666", name: PL ? "Mój deck" : "My deck", apps: [], pages: [],
  controls: {
    ...Object.fromEntries(KEYS.map((k, i) => [`keys.${i}`, k])),
    dial: key("core.clock", "Clock", "clock", "work", { hours: "24", press: "stopwatch", show: "timeDate" }),
    "knobs.0": led("core.brightness", "Brightness", "sun-medium", "time"), "knobs.1": led("core.volume", "Volume", "volume-2", "media", { target: "system" }), "knobs.2": led("core.mic", "Mic level", "mic", "talk"),
    "rollers.0": key("core.scroll", "Scroll", "arrow-up-down", "work", { amount: 3, axis: "vertical" }), "rollers.1": key("core.scroll", "Sideways", "arrow-left-right", "work", { amount: 3, axis: "horizontal" }),
  },
};
const SEEN = [...fs.readFileSync("app/src/components/WhatCan.tsx", "utf8").matchAll(/\{ id: "([a-z]+)", group:/g)].map((m) => m[1]);
const PORT = 9571, MODULES = "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3,rollers@6.3.3";

async function copy(name, port, onboarded, work) {
  const dir = path.join(os.tmpdir(), `hubdeck-readme-${name}`);
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
  fs.writeFileSync(path.join(dir, "profiles", `${profile.id}.json`), JSON.stringify(profile));
  fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded, autoSwitch: false, autoProfiles: false, active: profile.id, fallback: profile.id, language: LANG }));
  const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port), HUBDECK_VIRTUAL_MODULES: MODULES }, stdio: "ignore" });
  let browser, win;
  try {
    for (let i = 0; i < 80 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(400).then(() => null));
    for (let i = 0; i < 60 && !(win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))); i++) await sleep(250);
    win.setDefaultTimeout(15000);
    const cdp = await win.context().newCDPSession(win);
    await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1.5, mobile: false });
    await win.evaluate(([ids, lang]) => (localStorage.setItem("hubdeck.language", lang), localStorage.setItem("hubdeck.theme", "dark"), localStorage.setItem("hubdeck.canSeen", JSON.stringify(ids)), 0), [SEEN, LANG]);
    await win.reload();
    await win.waitForSelector(".sh-rail, .tour-page");
    await sleep(2500);
    for (let i = 0; i < 3 && (await win.locator(".sheet-backdrop, .confirm-backdrop, .wn").count()); i++) (await win.keyboard.press("Escape"), await sleep(500));
    const shot = async (file) => {
      await win.mouse.move(5, 895);
      fs.writeFileSync(path.join(out, `${file}.png`), await win.screenshot({ timeout: 20000 }));
      const cut = await clipped(win);
      console.log(`${file}: ${cut.length ? `CUT ${cut.map((x) => x.text).join(" | ")}` : "no word cut"}`);
    };
    await work(win, shot);
  } finally {
    await browser?.close().catch(() => {});
    spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
    console.log(name, ...screenClean(dir));
  }
}
const wants = (name) => !process.argv[4] || process.argv[4].split(",").includes(name);
await Promise.all([
  wants("deck") && copy("window", PORT, true, async (win, shot) => {
    const wear = async (id) => {
      await win.locator('[data-place="look"]').click();
      await win.locator('[data-part="scenes"]').click();
      await win.locator(`[data-scene="${id}"]`).first().click();
      await sleep(7000);
    };
    await wear("christmas-gingerbread");
    await win.locator(`[data-scene="christmas-gingerbread"]`).first().scrollIntoViewIfNeeded();
    await shot("hubdeck-living-deck");
    await wear("winter-aurora");
    await win.locator('[data-place="deck"]').click();
    await sleep(2500);
    await shot("hubdeck-main");
    await win.locator('.change-panel [data-go="can"]').click();
    await sleep(700);
    await shot("hubdeck-can");
  }),
  // the catalog, as a picture for the site and as a moving one for the README: a search typed, then "Tried in HubDeck"
  wants("plugins") && copy("plugins", PORT + 1, true, async (win, shot) => {
    await win.locator('[data-place="services"]').click();
    await win.getByText("Plugin catalog", { exact: true }).first().click();
    await sleep(8000);
    await shot("hubdeck-plugins");
    const frames = fs.mkdtempSync(path.join(os.tmpdir(), "hubdeck-gif-"));
    let n = 0;
    const grab = async (times) => { const png = await win.screenshot({ scale: "css" }); for (let i = 0; i < times; i++) fs.writeFileSync(path.join(frames, `f${String(n++).padStart(4, "0")}.png`), png); };
    await grab(10);
    const search = win.getByPlaceholder("Search plugins");
    for (const ch of "spotify") (await search.pressSequentially(ch), await sleep(60), await grab(2));
    await sleep(500);
    await grab(12);
    await search.fill("");
    await sleep(500);
    await grab(4);
    await win.getByText("Tried in HubDeck", { exact: true }).first().click();
    await sleep(700);
    await grab(14);
    const gif = path.join(out, "hubdeck-plugins.gif"), r = spawnSync("ffmpeg", ["-y", "-v", "error", "-framerate", "6", "-i", path.join(frames, "f%04d.png"), "-lavfi", "scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128[p];[b][p]paletteuse=dither=bayer:bayer_scale=4", "-loop", "0", gif]);
    fs.rmSync(frames, { recursive: true, force: true });
    console.log(`hubdeck-plugins.gif: ${n} frames, ${r.status === 0 ? (fs.statSync(gif).size / 1e6).toFixed(1) + " MB" : `FAILED ${r.stderr}`}`);
  }),
]);
