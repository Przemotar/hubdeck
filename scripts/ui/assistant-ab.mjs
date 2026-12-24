// The same requests to Claude in the window of two builds, on test copies (off screen): what it said, how long it took, what is on the deck
// after it, one copy at a time (run the two builds beside each other). For a judge who does not know which build is which (`private/ab/session73/claude`). It uses the owner's Claude plan.
//   node scripts/ui/assistant-ab.mjs <hubdeck.exe> <out-dir> <new-person-profile.json> [requests by id] [first port]
import { spawn, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { screenClean } from "./screen.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const [exe, out, person] = process.argv.slice(2, 5).map((p) => path.resolve(p)), only = process.argv[5] ? process.argv[5].split(",") : null, PORT = Number(process.argv[6] ?? 9591);
const src = path.join(process.env.APPDATA, "dev.hubdeck.app"), HIS = "8e2c7be7-07ec-436a-bf88-a9aac0e94cd7", sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const ASKS = [
  ["n1", "Ciemniej i mniej klawiszy"],
  ["n2", "Chcę mieć minutnik do nauki"],
  ["n3", "Daj większe podpisy, słabo widzę"],
  ["n4", "Zrób mi coś do montażu filmów"],
  ["n5", "Co to jest ta Zabawa i czy mogę to wywalić?"],
  ["h1", "Czego nie używam? Zrób z tym porządek"],
  ["h2", "Jeden klawisz, który od razu otwiera Ridera, Chrome i Discorda"],
  ["h3", "Środkowa gałka ma robić głośność Spotify, a wciśnięcie dodaje piosenkę do ulubionych"],
  ["h4", "Zimowe tło, ale żeby ikony były czytelne"],
  ["h5", "Zrób deck do Unity"],
].filter(([id]) => !only || only.includes(id));
fs.mkdirSync(out, { recursive: true });

async function one([id, text], port) {
  const his = id[0] === "h", dir = path.join(os.tmpdir(), `hubdeck-ab-${path.basename(out)}-${id}`), began = Date.now();
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(path.join(dir, "profiles"), { recursive: true });
  const profile = JSON.parse(fs.readFileSync(his ? path.join(src, "profiles", `${HIS}.json`) : person, "utf8"));
  fs.writeFileSync(path.join(dir, "profiles", `${profile.id}.json`), JSON.stringify(profile));
  const images = his ? path.join(src, "images") : path.join(path.dirname(person), "new-person-images");
  if (fs.existsSync(images)) fs.cpSync(images, path.join(dir, "images"), { recursive: true });
  for (const f of ["presses.json", "usage.json", "installed.json"]) if ((his || f !== "presses.json") && fs.existsSync(path.join(src, f))) fs.copyFileSync(path.join(src, f), path.join(dir, f));
  fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ onboarded: true, autoSwitch: false, autoProfiles: false, countPresses: his, active: profile.id, fallback: profile.id, language: "pl", motion: { page: false, next: false } }));
  const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(port) }, stdio: "ignore" });
  const read = (f) => fs.readFileSync(path.join(dir, f), "utf8").trim();
  const api = (url) => fetch(`http://127.0.0.1:${read("api-http-port")}/api/${url}`, { headers: { Authorization: `Bearer ${read("api-token")}` } }).then((r) => r.json());
  const result = { id, text, turns: [] };
  let browser, win;
  const picture = async (n) => { for (const s of ["keys", "dial"]) { const p = await api(`deck/${s}`).catch(() => null); if (p?.jpeg) fs.writeFileSync(path.join(out, `${id}-${n}-${s}.jpg`), Buffer.from(p.jpeg, "base64")); } };
  try {
    for (let i = 0; i < 100 && !browser; i++) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => sleep(400).then(() => null));
    for (let i = 0; i < 60 && !(win = browser.contexts()[0]?.pages().find((p) => /localhost/.test(p.url()))); i++) await sleep(250);
    win.setDefaultTimeout(20000);
    await win.waitForSelector(".sh-rail");
    await win.evaluate(() => (localStorage.setItem("hubdeck.language", "pl"), localStorage.setItem("hubdeck.assistantConsent", "apps"), 0));
    await win.setViewportSize({ width: 1500, height: 900 });
    await win.reload();
    await win.waitForSelector(".sh-rail");
    await sleep(2500);
    for (let i = 0; i < 3 && (await win.locator(".sheet-backdrop, .confirm-backdrop, .wn").count()); i++) (await win.keyboard.press("Escape"), await sleep(400));
    await win.locator('.sh-rail [data-place="assistant"]').click();
    await win.waitForSelector("#as-know", { timeout: 40000 });
    await picture("0-before");
    const invoke = (cmd, args) => win.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args]);
    const turn = async (say, first) => {
      const from = Date.now();
      if (first) (await win.fill("#as-know", say), await win.locator(".as-card form button[type=submit]").click());
      else (await win.fill(".as-input input", say), await win.locator(".as-input button[type=submit]").click());
      await win.waitForFunction((t) => document.querySelectorAll(".as-msg.is-user").length >= t, result.turns.length + 1, { timeout: 60000 });
      await win.waitForFunction(() => !document.querySelector(".as-work.is-live"), null, { timeout: 280000 });
      const state = await invoke("engine_state", {}).catch(() => null);
      const said = await win.evaluate(() => { const all = [...document.querySelectorAll(".as-msg")]; const last = all.map((e) => e.classList.contains("is-user")).lastIndexOf(true); return all.slice(last + 1).map((e) => e.innerText.trim()).filter(Boolean); });
      const choices = await win.evaluate(() => [...document.querySelectorAll(".as-choices .chip")].map((e) => e.innerText.trim()));
      result.turns.push({ say, seconds: Math.round((Date.now() - from) / 1000), said, choices, change: state?.change ?? null, drafts: (state?.profiles ?? []).filter((p) => p.draft).map((p) => [p.id, p.name]) });
      return result.turns.at(-1);
    };
    let t = await turn(text, true);
    const made = (x) => x.change || x.drafts.length;
    // it asked: answered as somebody who trusts it
    for (let i = 0; i < 2 && !made(t) && id !== "n5" && (t.choices.length || /\?\s*$/.test(t.said.at(-1) ?? "")); i++) t = await turn("Zrób tak, jak uważasz za najlepsze.", false);
    if (!t.change && t.drafts.length) await invoke("profile_try", { id: t.drafts.at(-1)[0] });
    await sleep(3500);
    if (t.change || t.drafts.length) await picture("1-after");
    fs.writeFileSync(path.join(out, `${id}-window.png`), await win.screenshot({ timeout: 15000 }));
    const st = await invoke("engine_state", {}).catch(() => null), shown = st?.change ? fs.readdirSync(path.join(dir, "profiles")).find((f) => f.startsWith("trial-")) : t.drafts.length ? `${t.drafts.at(-1)[0]}.json` : null;
    const after = shown ? JSON.parse(fs.readFileSync(path.join(dir, "profiles", shown), "utf8")) : null, line = (b) => b && `${b.look?.label ?? ""} (${b.action} ${JSON.stringify(b.params ?? {})})`;
    if (after) result.changed = [...new Set([...Object.keys(profile.controls), ...Object.keys(after.controls)])].filter((c) => line(profile.controls[c]) !== line(after.controls[c])).map((c) => `${c}: ${line(profile.controls[c]) ?? "puste"} -> ${line(after.controls[c]) ?? "puste"}`), (result.scene = [profile.effects?.theme ?? null, after.effects?.theme ?? null]), (result.apps = after.apps);
    if (st?.change?.of > 1) (await win.locator(".change-bar button").nth(1).click(), await sleep(3500), await picture("2-other"), (result.other = (await invoke("engine_state", {}))?.change?.name));
  } catch (e) {
    result.error = e.message.split("\n")[0];
    if (win) fs.writeFileSync(path.join(out, `${id}-failed.png`), await win.screenshot({ timeout: 15000 }).catch(() => Buffer.alloc(0)));
  }
  await browser?.close().catch(() => {});
  spawnSync("taskkill", ["/F", "/T", "/PID", String(app.pid)]);
  result.screen = screenClean(dir)[0];
  result.seconds = Math.round((Date.now() - began) / 1000);
  fs.writeFileSync(path.join(out, `${id}.json`), JSON.stringify(result, null, 1));
  console.log(`${id}: ${result.error ?? `${result.turns.length} turns, ${result.turns.map((t) => t.seconds).join("+")} s, ${result.changed?.length ?? 0} controls changed, ${result.turns.at(-1)?.change ? "on trial" : `${result.turns.at(-1)?.drafts.length} drafts`}`}`);
}
const queue = [...ASKS];
await Promise.all([PORT].map(async (port) => { for (let a; (a = queue.shift()); ) await one(a, port); }));
process.exit(0);
