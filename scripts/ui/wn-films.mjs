// What's new, every film: does it play and move, with its size, in the browser demo (vite on :1460).
// On the Mac's engine: node --import ./scripts/ui/on-webkit.mjs scripts/ui/wn-films.mjs [out-dir]
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const out = process.argv[2] ?? "logs/wn-films";
fs.mkdirSync(out, { recursive: true });
const b = await chromium.launch({ headless: true });
let bad = 0;
await Promise.all([["pl", "dark"], ["en", "light"]].map(async ([l, th]) => {
  const p = await b.newPage({ viewport: { width: 1280, height: 820 } });
  await p.addInitScript(([l, th]) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", th)), [l, th]);
  await p.goto(`http://localhost:1460/?demo=everyday&lang=${l}`);
  await p.waitForSelector(".sh-rail");
  await p.waitForTimeout(700);
  await p.evaluate(() => (window.dispatchEvent(new CustomEvent("hubdeck:whats-new")), 0));
  await p.waitForSelector(".wn");
  for (const id of await p.locator(".wn-list [data-new]").evaluateAll((e) => e.map((x) => x.dataset.new))) {
    await p.locator(`.wn-list [data-new="${id}"]`).click();
    await p.waitForTimeout(1300);
    const at = () => p.evaluate(() => { const v = [...document.querySelectorAll(".wn video")].find((v) => getComputedStyle(v).opacity !== "0" && v.checkVisibility?.({ opacityProperty: true }) !== false && !v.paused); return v && { t: v.currentTime, w: v.videoWidth, src: v.currentSrc.split("/").pop(), err: v.error?.message ?? null }; });
    const a = await at();
    await p.waitForTimeout(500);
    const z = await at(), ok = !!a && !!z && z.t !== a.t && z.w > 0 && !z.err;
    if (!ok) bad++;
    console.log(`${ok ? "PASS" : "FAIL"}  ${l} ${id}: ${JSON.stringify(z ?? a)}`);
    await p.screenshot({ path: path.join(out, `${l}-${id}.png`) });
  }
  await p.locator(".wn-details").click();
  await p.waitForTimeout(500);
  await p.screenshot({ path: path.join(out, `${l}-details.png`) });
  await p.keyboard.press("Escape");
  await p.waitForTimeout(500);
  const back = await p.locator(".wn-list").isVisible();
  if (!back) bad++;
  console.log(`${back ? "PASS" : "FAIL"}  ${l}: Escape goes from the details to the list`);
}));
await b.close();
process.exit(bad ? 1 : 0);
