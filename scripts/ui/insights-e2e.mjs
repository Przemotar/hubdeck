// The daily usage report from end to end: a test copy of HubDeck (window off screen, virtual modules,
// the owner's profiles) against the local server (`cd server/insights && pnpm dev`). Asked, shown, sent
// after the yes, deleted after the no; a crash report sent with a click. Reads the server's database.
//   node scripts/ui/insights-e2e.mjs [path to hubdeck.exe]
import { chromium } from "playwright-core";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { isDeepStrictEqual } from "node:util";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const server = path.join(root, "server", "insights");
const dir = path.join(os.tmpdir(), "hubdeck-insights-e2e");
const real = path.join(process.env.APPDATA, "dev.hubdeck.app");
const shots = path.join(root, "logs", "insights-e2e");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
for (const d of [dir, shots]) (fs.rmSync(d, { recursive: true, force: true }), fs.mkdirSync(d, { recursive: true }));
for (const item of ["profiles", "images", "settings.json", "placements.json", "nudges.json", "usage.json"]) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
fs.writeFileSync(path.join(dir, "last-crash.json"), JSON.stringify({ at: "2026-12-17 01:00:00", restarted: true, exit: "c0000005", ranSeconds: 7, panic: "panic in thread engine: panicked at app\\src-tauri\\src\\engine\\canvas.rs:77:5:", log: ["a line"] }));

// a harmless key to press: the profile in use, its first key goes to the main page, no switching by apps
{
  const at = path.join(dir, "settings.json"), settings = JSON.parse(fs.readFileSync(at, "utf8"));
  settings.autoSwitch = false;
  fs.writeFileSync(at, JSON.stringify(settings));
  const file = path.join(dir, "profiles", `${settings.active}.json`), p = JSON.parse(fs.readFileSync(file, "utf8"));
  for (const k of Object.keys(p.controls)) if (/^keys\.0(:|$)/.test(k)) delete p.controls[k];
  p.controls["keys.0"] = { action: "core.page", params: { page: "" }, look: {} };
  fs.writeFileSync(file, JSON.stringify(p));
}

const results = [];
const check = (name, ok, detail) => (results.push(ok), console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`));
const sql = (q) => {
  const r = spawnSync(process.execPath, ["isolated.mjs", "wrangler", "d1", "execute", "INSIGHTS", "--local", "--json", "--command", q], { cwd: server, encoding: "utf8" });
  return JSON.parse(r.stdout.slice(r.stdout.indexOf("[")))[0].results;
};
const own = () => JSON.parse(fs.readFileSync(path.join(dir, "insights.json"), "utf8"));
const until = async (f, ms = 15000) => { for (let t = 0; t < ms; t += 500) { try { if (await f()) return true; } catch {} await sleep(500); } return false; };

const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: "9499", HUBDECK_INSIGHTS_URL: "http://127.0.0.1:8791" }, stdio: "ignore" });
for (let i = 0; i < 60 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
await sleep(1500);
let browser;
try {
  // a busy PC takes its time to open the window's port
  for (let i = 0; i < 60 && !browser; i++) browser = await chromium.connectOverCDP("http://127.0.0.1:9499").catch(() => sleep(1000));
  if (!browser) throw new Error("the window's port did not open in a minute");
  let win;
  for (let i = 0; i < 40 && !win; i++) {
    win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
    if (!win) await sleep(500);
  }
  await win.setViewportSize({ width: 1280, height: 800 });
  await sleep(2500);
  for (const name of [/^(Not now|Nie teraz)$/, /^(Got it|Rozumiem)$/, /^(Skip|Pomiń)/, /^(Close|Zamknij)$/]) {
    const b = win.getByRole("button", { name }).first();
    if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
  }
  // the crash stands first, the question waits behind "N more"
  const more = win.getByRole("button", { name: /^(\d+ more|jeszcze \d+)$/ }).first();
  if (await more.isVisible().catch(() => false)) (await more.click(), await sleep(400));
  const before = sql("SELECT count(*) n FROM crashes")[0].n;
  const see = win.getByRole("button", { name: /^(See what is sent|Zobacz, co wysyła)$/ });
  check("the question is there", await see.isVisible());
  check("before the yes nothing is counted or numbered", !fs.existsSync(path.join(dir, "insights.json")) || !own().install);
  await win.screenshot({ path: path.join(shots, "1-question.png") });
  await see.click();
  const dialog = win.locator(".confirm.insights");
  await dialog.locator("summary").click();
  const shown = JSON.parse(await dialog.locator("pre").innerText());
  await win.screenshot({ path: path.join(shots, "2-report.png") });
  check("the report would say what failed and how", typeof shown.faults === "object", JSON.stringify(shown.faults));
  // nothing of the owner's own words: profile names, labels, apps
  const words = new Set();
  for (const f of fs.readdirSync(path.join(dir, "profiles")).filter((f) => f.endsWith(".json"))) {
    const p = JSON.parse(fs.readFileSync(path.join(dir, "profiles", f), "utf8"));
    [p.name, ...(p.apps ?? []), ...Object.values(p.controls ?? {}).map((c) => c.look?.label)].forEach((w) => w && w.length > 4 && words.add(w));
  }
  // programs on the closed list are named in one place of the report, and nowhere else
  const text = JSON.stringify({ ...shown, programs: undefined }), found = [...words].filter((w) => text.includes(`"${w}"`));
  check("none of the profiles' names, labels and apps is in it", found.length === 0, found.length ? found.join(", ") : `${words.size} looked for`);
  check("it holds presets, actions and modules", shown.presets.length > 0 && Object.keys(shown.actions).length > 5 && shown.modules.keys === 1, `${shown.presets.join(", ")}; ${Object.keys(shown.actions).length} actions`);
  await dialog.getByRole("button", { name: /^(Yes, send once a day|Tak, wysyłaj raz dziennie)$/ }).click();
  const yes = Date.now();
  check("after the yes the report goes", await until(() => own().sent));
  const install = own().install;
  const row = sql(`SELECT * FROM reports WHERE install = '${install}'`)[0];
  check("the server has it, marked as a test copy's", !!row && JSON.parse(row.body).test === true);
  const { install: a, ...mine } = shown, kept = JSON.parse(row.body), lost = ["presets", "layers", "savers", "features", "modules", "actions"].filter((k) => !isDeepStrictEqual(kept[k], mine[k]));
  check("the server kept what was shown", lost.length === 0, lost.map((k) => `${k}: ${JSON.stringify(mine[k])} -> ${JSON.stringify(kept[k])}`).join("; ").slice(0, 400));
  check("known programs, the others as a number, and how the layout was made", kept.daily === true && Object.keys(kept.programs).length > 1 && ["starter", "assistant", "hand"].includes(kept.start) && isDeepStrictEqual(kept.programs, mine.programs), `${kept.start}; ${JSON.stringify(kept.programs)}`);
  check("the question is gone", !(await see.isVisible()));

  const api = { token: fs.readFileSync(path.join(dir, "api-token"), "utf8").trim(), port: fs.readFileSync(path.join(dir, "api-http-port"), "utf8").trim() };
  for (let i = 0; i < 3; i++) {
    await fetch(`http://127.0.0.1:${api.port}/api/test/input`, { method: "POST", headers: { Authorization: `Bearer ${api.token}` }, body: JSON.stringify({ kind: "keys", index: 0, gesture: "press" }) });
    await sleep(700);
  }
  const uses = (await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("insights_report", { asked: false }))).actions["core.page"];
  await sleep(62000 - (Date.now() - yes));
  const on = (await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("insights_report", { asked: false }))).shown;
  check("a minute of the preset on the keys is a minute", on[shown.presets[0]]?.minutes === 1 && Object.keys(on).length === 1, JSON.stringify(on));
  console.log(`      a report: ${Buffer.byteLength(JSON.stringify(shown))} bytes`);
  const page = (await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("insights_report", { asked: false }))).actions["core.page"];
  check("a minute of an action on the shown page is a minute", page?.minutes === 1 && page.dialMinutes === 0, JSON.stringify(page));
  check("three presses are three uses", uses?.used === 3 && uses.failed === 0, JSON.stringify(uses));

  await win.getByRole("button", { name: /^(Settings|Ustawienia)$/ }).click();
  await win.locator(".settings-nav-item").last().click();
  const box = win.getByLabel(/^(Send a daily report|Wysyłaj raz dziennie)/);
  const { places } = await win.evaluate(() => window.__TAURI_INTERNALS__.invoke("insights_report", { asked: false }));
  check("the place of the window opened is counted", places?.settings === 1, JSON.stringify(places));
  check("Settings > Help shows it on", await box.isChecked());
  await box.scrollIntoViewIfNeeded();
  await win.screenshot({ path: path.join(shots, "3-settings.png") });
  await box.click();
  check("off: the number is gone here", await until(() => !own().install && !own().on));
  check("off: the server deleted the report", await until(() => own().forget.length === 0 && sql(`SELECT count(*) n FROM reports WHERE install = '${install}'`)[0].n === 0));
  await box.click();
  check("on again only beside the report", (await dialog.isVisible()) && !own().on);
  await win.keyboard.press("Escape");
  await win.locator('[data-place="deck"]').click();

  await win.getByRole("button", { name: /^(Report this crash|Zgłoś tę awarię)$/ }).click();
  await win.screenshot({ path: path.join(shots, "4-crash.png") });
  await dialog.getByRole("button", { name: /^(Send report|Wyślij raport)$/ }).click();
  check("a crash report goes with a click, the daily one off", await until(() => sql("SELECT count(*) n FROM crashes")[0].n === before + 1));
  check("its place in the code is read", sql("SELECT place FROM crashes ORDER BY id DESC LIMIT 1")[0].place === "engine/canvas.rs:77");
  const log = fs.readdirSync(path.join(dir, "logs")).map((f) => fs.readFileSync(path.join(dir, "logs", f), "utf8")).join("\n");
  const bad = log.split("\n").filter((l) => l.includes("[ERROR]"));
  check("no error in the log, its format as before", bad.length === 0 && /^\[\d{4}-\d\d-\d\d\]\[\d\d:\d\d:\d\d\]\[INFO\]\[hubdeck_lib/m.test(log), bad[0]);
} catch (e) {
  check("the walk went to its end", false, e.message.split("\n")[0]);
} finally {
  await browser?.close().catch(() => {});
  app.kill();
}
await sleep(800);
check("nothing came up on the owner's screen", ...screenClean(dir));
process.exit(results.every(Boolean) ? 0 : 1);
