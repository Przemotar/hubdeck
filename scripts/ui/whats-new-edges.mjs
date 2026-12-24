// The distances of What's new from its own edge, in the browser demo (vite on :1460), in three sizes, three languages and both looks:
// every corner the same (the owner, 2026-12-23: the bottom and the right had another margin), nothing cut, the list as high as the film.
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
await Promise.all([["pl", "dark", 960, 640], ["en", "light", 960, 640], ["ja", "dark", 1280, 820], ["pl", "light", 1440, 900], ["en", "dark", 1920, 1080], ["ja", "light", 1920, 1080]].map(async ([l, th, w, h]) => {
  const p = await b.newPage({ viewport: { width: w, height: h } });
  await p.addInitScript(([l, th]) => (localStorage.setItem("hubdeck.language", l), localStorage.setItem("hubdeck.theme", th)), [l, th]);
  await p.goto(`http://localhost:1460/?demo=everyday&lang=${l}`);
  await p.waitForSelector(".sh-rail");
  await p.waitForTimeout(700);
  await p.evaluate(() => (window.dispatchEvent(new CustomEvent("hubdeck:whats-new")), 0));
  await p.waitForSelector(".wn");
  await p.waitForTimeout(900);
  const m = await p.evaluate(() => {
    const r = (s) => document.querySelector(s).getBoundingClientRect(), o = r(".wn"), n = (v) => Math.round(v * 10) / 10;
    const x = r(".wn-x"), d = r(".wn-details"), g = r(".wn-captions .is-on .wn-go"), f = r(".wn-view"), k = r(".wn-list"), key = r(".wn-key");
    return { corners: { "close, right": n(o.right - x.right), "close, top": n(x.top - o.top), "details, left": n(d.left - o.left), "details, bottom": n(o.bottom - d.bottom), "button, right": n(o.right - g.right), "button, bottom": n(o.bottom - g.bottom), "film, right": n(o.right - f.right), "keys, left": n(key.left - o.left) }, list: n(k.height - f.height), inside: o.top >= 0 && o.bottom <= innerHeight && o.left >= 0 && o.right <= innerWidth };
  });
  const cut = (await clipped(p)).map((c) => c.text), name = `${l} ${th} ${w}x${h}`;
  await p.screenshot({ path: path.join(out, `${l}-${th}-${w}.png`) });
  await p.locator(".wn-details").click();
  await p.waitForTimeout(400);
  const c2 = (await clipped(p)).map((c) => c.text), e = await p.evaluate(() => { const o = document.querySelector(".wn").getBoundingClientRect(), a = document.querySelector(".wn-back-to").getBoundingClientRect(), x = document.querySelector(".wn-x").getBoundingClientRect(); return [a.left - o.left, a.top - o.top, o.right - x.right, x.top - o.top].map((v) => Math.round(v * 10) / 10); });
  const off = Object.entries(m.corners).filter(([, v]) => Math.abs(v - 20) > 0.6), ok = !off.length && Math.abs(m.list) < 1 && m.inside && !cut.length && !c2.length && e.every((v) => Math.abs(v - 20) <= 0.6);
  ok || bad++;
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}: ${off.length ? off.map((x) => x.join(" ")).join(", ") : "20 px in every corner"}; the whole list ${e.join(" ")}${m.inside ? "" : "; out of the window"}${m.list ? `; list - film ${m.list}` : ""}${cut.length + c2.length ? `; cut: ${[...cut, ...c2].join(" | ")}` : ""}`);
}));
await b.close();
process.exit(bad ? 1 : 0);
