// The film of "A new way to change it" in What's new, taken from the real window on a test copy (virtual modules, off screen): a word is
// typed, a ready key goes on trial, is kept, then the deck gets another look and that is kept too. A drawn hand shows where it is pressed.
//   node scripts/ui/film-change.mjs <hubdeck.exe> <pl|en> <out-dir>      # change-<lang>.mp4 and .webp
import { spawn, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const [exe, lang, outDir] = process.argv.slice(2), out = path.resolve(outDir), dir = path.join(os.tmpdir(), `hubdeck-film-change-${lang}`), port = lang === "pl" ? 9571 : 9573;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)), pl = lang === "pl", say = (p, e) => (pl ? p : e);
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
fs.mkdirSync(out, { recursive: true });
const key = (action, params, label, icon, iconColor) => ({ action, params, look: { label, icon, iconColor } });
const controls = {
  dial: key("core.volume", { target: "system" }, say("Głośność", "Volume"), "volume-2", "#4db8ff"),
  "keys.0": key("core.launch", { target: "chrome.exe" }, "Internet", "globe", "#4aa8ff"), "keys.1": key("core.hotkey", { keys: "Ctrl+C" }, say("Kopiuj", "Copy"), "copy", "#8c79ec"),
  "keys.2": key("core.hotkey", { keys: "Ctrl+V" }, say("Wklej", "Paste"), "clipboard-list", "#8c79ec"), "keys.3": key("core.hotkey", { keys: "Win+Shift+S" }, say("Zrzut", "Screenshot"), "camera", "#b379ec"),
  "keys.4": key("core.mic", {}, say("Mikrofon", "Mic"), "mic", "#ff6b6b"), "keys.5": key("core.media", { command: "previous" }, say("Wstecz", "Back"), "skip-back", "#79ecc6"),
  "keys.6": key("core.media", { command: "playPause" }, say("Graj", "Play"), "play", "#79ecc6"), "keys.7": key("core.media", { command: "next" }, say("Dalej", "Next"), "skip-forward", "#79ecc6"),
  "knobs.0": key("core.volume", { target: "system" }, "System", "volume-2"), "knobs.1": key("core.brightness", {}, say("Jasność", "Brightness"), "sun-medium"), "knobs.2": key("core.scroll", { axis: "vertical", amount: 3 }, say("Przewijanie", "Scroll"), "arrow-up-down"),
  "rollers.0": key("core.scroll", { axis: "vertical", amount: 3 }, say("Przewijanie", "Scroll"), "arrow-up-down"), "rollers.1": key("core.hotkey", { clockwise: "Ctrl+=", counterClockwise: "Ctrl+-" }, "Zoom", "zoom-in"),
};
fs.writeFileSync(path.join(dir, "profiles", "mine.json"), JSON.stringify({ id: "mine", name: say("Mój deck", "My deck"), apps: [], controls }));
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, autoProfiles: false, active: "mine", fallback: "mine", language: lang }));
const app = spawn(path.resolve(exe), [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port), HUBDECK_SAMPLE_LEVEL: "62", HUBDECK_VIRTUAL_MODULES: "base@6.1.4.4,keys@6.2.3,dial@6.1.3.4,knobs@6.1.4.3,rollers@6.3.3" }, stdio: "ignore" });
let browser, win, ok = false;
try {
  for (let i = 0; i < 80 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(400).then(() => null));
  for (let i = 0; i < 60 && !(win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))); i++) await sleep(250);
  win.setDefaultTimeout(8000);
  await win.evaluate((l) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", "dark"), localStorage.setItem("hubdeck.whatsNewSeen", "99.0"), 0), lang);
  await win.setViewportSize({ width: 900, height: 563 });
  await win.reload();
  await win.waitForSelector(".change-panel");
  await sleep(7000);
  await win.evaluate(() => {
    const h = document.createElement("div");
    h.id = "hand";
    h.style.cssText = "position:fixed;z-index:9999;left:0;top:0;width:26px;height:26px;margin:-13px;border-radius:50%;background:rgba(255,255,255,.35);border:2px solid #fff;box-shadow:0 2px 12px rgba(0,0,0,.6);transition:transform .45s cubic-bezier(.3,.7,.2,1),background .12s;transform:translate(560px,560px);pointer-events:none";
    document.body.append(h);
  });
  const hand = async (sel, n = 0) => {
    const b = await win.locator(sel).nth(n).boundingBox(), x = b.x + Math.min(b.width / 2, 120), y = b.y + b.height / 2;
    await win.evaluate(([x, y]) => (document.getElementById("hand").style.transform = `translate(${x}px,${y}px)`), [x, y]);
    await sleep(520);
    await win.evaluate(() => (document.getElementById("hand").style.background = "rgba(139,124,246,.95)"));
    await win.mouse.click(x, y);
    await sleep(140);
    await win.evaluate(() => (document.getElementById("hand").style.background = "rgba(255,255,255,.35)"));
  };
  const cdp = await win.context().newCDPSession(win), frames = [];
  cdp.on("Page.screencastFrame", (f) => (frames.push([f.metadata.timestamp, f.data]), cdp.send("Page.screencastFrameAck", { sessionId: f.sessionId }).catch(() => {})));
  await cdp.send("Page.startScreencast", { format: "jpeg", quality: 95, maxWidth: 2048, maxHeight: 1280, everyNthFrame: 1 });
  await sleep(500);
  await hand("#change-q");
  await win.keyboard.type(say("minutnik", "timer"), { delay: 55 });
  await sleep(350);
  await hand("#change-found .change-row button");
  await win.waitForSelector(".change-bar");
  await sleep(900);
  await hand(".change-bar button", 0);
  await sleep(450);
  if (await win.locator(".change-back").count()) await hand(".change-back");
  else await win.fill("#change-q", "");
  await sleep(200);
  await hand('[data-go="look"]');
  await sleep(500);
  await hand('.dl-tile[data-scene="winter-aurora"]');
  await win.waitForSelector(".change-bar");
  await sleep(1500);
  await hand(".change-bar button", 1);
  await sleep(1500);
  await hand(".change-bar button", 0);
  await sleep(1000);
  await cdp.send("Page.stopScreencast");
  const raw = path.join(dir, "raw");
  fs.mkdirSync(raw);
  const list = [];
  frames.forEach(([at, data], i) => (fs.writeFileSync(path.join(raw, `${i}.jpg`), Buffer.from(data, "base64")), list.push(`file '${i}.jpg'\nduration ${Math.max(0.001, (frames[i + 1]?.[0] ?? at + 0.05) - at).toFixed(4)}`)));
  fs.writeFileSync(path.join(raw, "list.txt"), list.join("\n"));
  console.log(`${frames.length} frames in ${(frames.at(-1)[0] - frames[0][0]).toFixed(1)} s`);
  const ff = (...a) => spawnSync("ffmpeg", ["-v", "error", "-y", ...a], { stdio: "inherit" });
  ff("-f", "concat", "-safe", "0", "-i", path.join(raw, "list.txt"), "-vf", "setpts=PTS/1.3,fps=24,scale=1120:700:flags=lanczos", "-c:v", "libx264", "-preset", "slow", "-crf", "21", "-pix_fmt", "yuv420p", "-movflags", "+faststart", "-an", path.join(out, `change-${lang}.mp4`));
  ff("-i", path.join(out, `change-${lang}.mp4`), "-frames:v", "1", "-c:v", "libwebp", "-quality", "82", path.join(out, `change-${lang}.webp`));
  ok = true;
} catch (e) {
  console.log("FAIL", e.message.split("\n").slice(0, 3).join(" | "));
  if (win) fs.writeFileSync(path.join(out, `failed-${lang}.png`), await win.screenshot({ timeout: 8000 }).catch(() => Buffer.alloc(0)));
} finally {
  await browser?.close().catch(() => {});
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  console.log(...screenClean(dir));
}
process.exit(ok ? 0 : 1);
