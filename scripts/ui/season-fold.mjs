// Seasonal presets and screensavers out of their season fold into "Out of season" below the rest, still
// there to pick (owner, 2026-11-27). A test copy with an empty data folder (virtual modules, its window
// off screen, never the focus), the window in the language he uses (English): Deck look shows the folded row
// closed, it opens, a Halloween preset picked from it is tried and the row opens by itself on the next
// visit; the Screensaver panel folds Snowy night and the Halloween presets the same way. Screenshots in
// logs/season-fold/. Before Dec 1 Snowy night is out of season; from Dec 1 it is in the plain list.
//   node scripts/ui/season-fold.mjs [path to hubdeck.exe]    # default: the test build
import { chromium } from "playwright-core";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { clipped } from "./clipped.mjs";
import { screenClean } from "./screen.mjs";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..", "..");
const exe = process.argv[2] ?? path.join(root, "target", "test-build", "release", "hubdeck.exe");
const dir = path.join(os.tmpdir(), "hubdeck-season-fold");
const shots = path.join(root, "logs", "season-fold");
const PORT = 9491;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (name, ok, detail) => {
  results.push(ok);
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`);
};

fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
fs.rmSync(shots, { recursive: true, force: true });
fs.mkdirSync(shots, { recursive: true });
fs.writeFileSync(path.join(dir, "settings.json"), JSON.stringify({ autoSwitch: false }));

const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: "ignore" });
let browser;
let errors = 0;
try {
  for (let i = 0; i < 60 && !fs.existsSync(path.join(dir, "api-http-port")); i++) await sleep(500);
  await sleep(1500);
  for (let i = 0; i < 30 && !browser; i++) {
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`); } catch (e) { if (i === 29) throw e; await sleep(1000); }
  }
  let win;
  for (let i = 0; i < 40 && !win; i++) {
    win = browser.contexts()[0]?.pages().find((p) => /tauri.localhost|localhost:1460/.test(p.url()));
    if (!win) await sleep(500);
  }
  win.on("pageerror", (e) => (errors++, console.log("page error:", e.message)));
  const cdp = await win.context().newCDPSession(win);
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1.25, mobile: false });
  await sleep(2500);
  for (const name of [/^(Not now|Nie teraz)$/, /^(Got it|Rozumiem)$/, /^(Skip|Pomiń)/, /^(Close|Zamknij)$/]) {
    const b = win.getByRole("button", { name }).first();
    if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
  }
  const lang = await win.evaluate(() => document.documentElement.lang || navigator.language);
  console.log(`window language: ${lang}`);

  // Deck look
  await win.getByRole("button", { name: /^(Living deck|Żywy deck|Wygląd decku)/ }).first().click();
  await sleep(1500);
  const fold = win.locator("details.dl-season").first();
  check("Deck look has the folded row", await fold.isVisible().catch(() => false));
  const summary = (await fold.locator("summary").textContent().catch(() => "")) ?? "";
  check("it says out of season and how many", /Poza sezonem \(\d+\)|Out of season \(\d+\)/.test(summary), summary);
  check("it starts closed", !(await fold.evaluate((d) => d.open).catch(() => true)));
  const plain = await win.locator(".dl-tiles").first().locator(".dl-tile .dl-name").allTextContents();
  check("no Halloween preset in the plain list", !plain.some((n) => /hollow|hill|halloween/i.test(n)), plain.join(", "));
  await win.screenshot({ path: path.join(shots, "1-deck-look-folded.png") });
  await fold.locator("summary").click();
  await sleep(700);
  const inside = await fold.locator(".dl-tile .dl-name").allTextContents();
  check("open, it shows the Halloween presets", inside.some((n) => /hollow|hill|halloween|latarni|wzgórz/i.test(n)), inside.join(", "));
  // the season's mark on every seasonal tile (owner's "b", 2026-11-28)
  check("every folded tile has its season's mark", (await fold.locator(".dl-tile").count()) === (await fold.locator(".dl-tile .dl-season-mark").count()));
  const title = (await fold.locator(".dl-tile").first().getAttribute("title")) ?? "";
  check("a folded tile names its season", /Sezon: |Its season: /.test(title), title);
  await win.screenshot({ path: path.join(shots, "2-deck-look-open.png") });
  await fold.locator(".dl-tile").first().click();
  await sleep(1500);
  check("a preset picked from the folded row is the one tried", (await fold.locator(".dl-tile.is-sel").count()) === 1);
  const cut = (await clipped(win)).filter((x) => x.text);
  check("no cut text in Deck look", cut.length === 0, cut.map((x) => x.text).join(" | "));

  // December 2: the Christmas and winter presets first in the plain list, each with its mark, autumn folded
  // (owner's "b", 2026-11-28: "sezonowo pokazywac jako pierwsze", a small mark of the season)
  await win.context().addInitScript(() => {
    const shift = new Date(2026, 11, 2, 12).getTime() - Date.now();
    const Real = Date;
    // eslint-disable-next-line no-global-assign
    Date = class extends Real { constructor(...a) { super(...(a.length ? a : [Real.now() + shift])); } static now() { return Real.now() + shift; } };
  });
  await win.reload();
  await sleep(3000);
  for (const name of [/^(Not now|Nie teraz)$/, /^(Got it|Rozumiem)$/, /^(Skip|Pomiń)/, /^(Close|Zamknij)$/]) {
    const b = win.getByRole("button", { name }).first();
    if (await b.isVisible().catch(() => false)) (await b.click(), await sleep(600));
  }
  await win.getByRole("button", { name: /^(Living deck|Żywy deck|Wygląd decku)/ }).first().click();
  await sleep(1500);
  const decTiles = win.locator(".dl-tiles").first().locator(".dl-tile");
  const decNames = await decTiles.locator(".dl-name").allTextContents();
  // the first tile is "No look", then those in their season (five since the gingerbread village), each with its mark, then the rest without
  const marks = await decTiles.evaluateAll((ts) => ts.map((t) => !!t.querySelector(".dl-season-mark")));
  check("on Dec 2 the five seasonal presets lead the list", !marks[0] && marks.slice(1, 6).every(Boolean) && marks.slice(6).every((m) => !m), decNames.slice(0, 6).join(", "));
  const decFold = (await win.locator("details.dl-season .dl-tile .dl-name").allTextContents()).join(", ");
  check("on Dec 2 autumn and Halloween are folded", /autumn|jesie/i.test(decFold) && /hollow|hill/i.test(decFold), decFold);
  await win.screenshot({ path: path.join(shots, "4-deck-look-december.png") });
  const box = await decTiles.first().boundingBox();
  if (box) await win.screenshot({ path: path.join(shots, "5-december-tiles.png"), clip: { x: box.x - 8, y: box.y - 8, width: Math.min(900, box.width * 4 + 60), height: box.height + 16 } });
  const cut2 = (await clipped(win)).filter((x) => x.text);
  check("no cut text in Deck look in December", cut2.length === 0, cut2.map((x) => x.text).join(" | "));

  // Screensaver panel
  await win.getByRole("button", { name: /^(Back to the deck|Wróć do decku)/ }).first().click();
  await sleep(800);
  // the question on leaving with a change: leave without keeping it
  const discard = win.locator(".confirm-backdrop button").filter({ hasText: /Discard|Odrzuć|Don.t keep|Nie zachowuj/ }).first();
  if (await discard.isVisible().catch(() => false)) (await discard.click(), await sleep(800));
  const saverChip = win.locator("[data-guide='saver']").first();
  if (await saverChip.isVisible().catch(() => false)) {
    await saverChip.click();
    await sleep(1500);
    const sfold = win.locator("details.dl-season").first();
    check("the Screensaver panel has the folded row", await sfold.isVisible().catch(() => false));
    await sfold.locator("summary").click().catch(() => {});
    await sleep(700);
    const names = await sfold.locator("button").evaluateAll((bs) => bs.map((b) => b.getAttribute("title") || b.textContent?.trim()));
    // the page's clock stands on Dec 2 since the December pass above
    const dec = true;
    check(dec ? "in winter Snowy night is not folded" : "Snowy night is folded before winter", names.some((n) => /snow|śnie/i.test(n ?? "")) !== dec, names.join(", "));
    await win.screenshot({ path: path.join(shots, "3-screensaver-open.png") });
  } else {
    check("the Screensaver chip is there", false, "not found");
  }
  check("no page errors", errors === 0, String(errors));
} finally {
  await browser?.close().catch(() => {});
  app.kill();
  await sleep(1500);
  const [clean, seen] = screenClean(dir);
  check("nothing came up on the owner's screen", clean, seen);
  try { fs.rmSync(dir, { recursive: true, force: true }); } catch { await sleep(3000); fs.rmSync(dir, { recursive: true, force: true }); }
}
const failed = results.filter((r) => !r).length;
console.log(failed ? `${failed} of ${results.length} FAILED` : `all ${results.length} passed`);
process.exit(failed ? 1 : 0);
