// What's new in the browser demo (vite on :1460): every scene in three languages and four window sizes. No word is cut or leaves its place, the
// caption stays over the footer and beside its button, the words on the drawn dial stay in its circle.
//   node scripts/ui/whats-new-edges.mjs [out-dir]
import { createRequire } from "node:module";
import fs from "node:fs";
import path from "node:path";
import { clipped } from "./clipped.mjs";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const out = process.argv[2] ?? "logs/whats-new-edges";
fs.mkdirSync(out, { recursive: true });
const b = await chromium.launch({ channel: "chrome", headless: true });
let bad = 0;
const RUNS = ["pl", "en", "ja"].flatMap((l) => [["dark", 960, 640], ["light", 1000, 720], ["dark", 1280, 820], ["light", 1920, 1080]].map((r) => [l, ...r]));
const one = async ([l, th, w, h]) => {
  const c = await b.newContext({ viewport: { width: w, height: h } }), p = await c.newPage(), errors = [], wrong = [];
  p.on("pageerror", (e) => errors.push(e.message));
  await p.addInitScript(([l, th]) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", th)), [l, th]);
  await p.goto(`http://localhost:1460/?demo=everyday&lang=${l}&version=1.1.1`);
  await p.waitForSelector(".wn");
  await p.waitForTimeout(700);
  await p.evaluate(() => document.querySelectorAll(".wn details").forEach((d) => (d.open = true)));
  for (const id of await p.locator(".wn-list [data-new]").evaluateAll((e) => e.map((x) => x.dataset.new))) {
    await p.locator(`.wn-list [data-new="${id}"]`).click();
    await p.waitForTimeout(1000);
    const m = await p.evaluate(() => {
      const r = (s) => document.querySelector(s)?.getBoundingClientRect(), o = r(".wn"), out = [];
      const words = document.createRange(), wide = (e) => (words.selectNodeContents(e), words.getBoundingClientRect());
      const cap = [...document.querySelectorAll(".wn-cap :is(h2, p)")].map(wide), go = r(".wn-go"), foot = r(".wn-free"), stage = r(".n-stage");
      if (o.top < 0 || o.bottom > innerHeight || o.left < 0 || o.right > innerWidth) out.push("out of the window");
      if (Math.max(...cap.map((x) => x.bottom)) > foot.top - 2) out.push(`the caption ${Math.round(Math.max(...cap.map((x) => x.bottom)) - foot.top)} px into the footer`);
      if (Math.max(...cap.map((x) => x.right)) > (go ? go.left - 8 : o.right - 20)) out.push(`the caption ${Math.round(Math.max(...cap.map((x) => x.right)) - (go?.left ?? o.right))} px into the button`);
      if (cap[0].top < stage.bottom - 60) out.push("the caption is high up");
      for (const e of document.querySelectorAll(".wn-list :is(b, span, small, p, h3)")) if (e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== "inline") out.push(`cut in the list: ${e.textContent}`);
      if (document.querySelector(".wn-list").scrollWidth > document.querySelector(".wn-list").clientWidth + 1) out.push("the list is wider than its place");
      for (const e of document.querySelectorAll(".n-main .n-o text")) { const b = e.getBBox(); if (b.y > 200 && b.width > 92) out.push(`on the dial ${Math.round(b.width)}: ${e.textContent}`); }
      return out;
    });
    const cut = (await clipped(p)).filter((x) => !x.outOfRow).map((x) => `cut: ${x.text}`);
    if (m.length + cut.length) wrong.push(`${id}: ${[...new Set([...m, ...cut])].join(", ")}`);
    if (["hubs", "two", "live", "assistant"].includes(id)) await p.screenshot({ path: path.join(out, `${l}-${th}-${w}-${id}.png`) });
  }
  await p.locator(".wn-details").click();
  await p.waitForTimeout(400);
  const c2 = (await clipped(p)).map((x) => x.text);
  if (c2.length) wrong.push(`the whole list: ${c2.join(" | ")}`);
  await p.screenshot({ path: path.join(out, `${l}-${th}-${w}-list.png`) });
  await c.close();
  wrong.length + errors.length && bad++;
  console.log(`${wrong.length + errors.length ? "FAIL" : "PASS"}  ${l} ${th} ${w}x${h}${wrong.length ? `\n      ${wrong.join("\n      ")}` : ""}${errors.length ? ` errors: ${errors.join(" | ")}` : ""}`);
};
for (let i = 0; i < RUNS.length; i += 4) await Promise.all(RUNS.slice(i, i + 4).map(one));
await b.close();
process.exit(bad ? 1 : 0);
