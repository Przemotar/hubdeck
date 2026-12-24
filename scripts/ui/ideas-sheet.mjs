// Pictures of a page of moving ideas (private/reports/*/index.html with stage.js): every idea's film at chosen seconds,
// one row an idea, all at once; page errors are printed.   node scripts/ui/ideas-sheet.mjs <folder> <out-prefix> [seconds,...]
import { createRequire } from "node:module";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
const { chromium } = createRequire(new URL("./package.json", import.meta.url))("playwright-core");
const [dir, out, at = "1.5,3,5,7,9.5,12"] = process.argv.slice(2), TYPES = { ".html": "text/html", ".js": "text/javascript", ".webp": "image/webp", ".jpg": "image/jpeg" };
const server = http.createServer((q, r) => { const f = path.join(dir, path.basename(new URL(q.url, "http://x").pathname) || "index.html"); fs.existsSync(f) ? r.writeHead(200, { "content-type": TYPES[path.extname(f)] ?? "text/plain" }).end(fs.readFileSync(f)) : r.writeHead(404).end(); });
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const url = `http://127.0.0.1:${server.address().port}/index.html`;
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", headless: true });
const told = new Set(), open = async (hash, o = {}) => { const c = await browser.newContext({ viewport: { width: 1280, height: 900 }, colorScheme: "light", ...o }), p = await c.newPage(); p.on("pageerror", (e) => { const m = `ERROR ${hash} ${e.message} ${e.stack.split("\n")[1] ?? ""}`; if (!told.has(m)) told.add(m), console.log(m); }); await p.goto(`${url}#${hash}`); return p; };
const first = await open(""), ids = await first.$$eval("#tabs button", (b) => b.map((q) => q.dataset.id));
const times = at.split(",").map(Number), W = 420, sheet = await (await browser.newContext()).newPage();
const rows = await Promise.all(ids.map(async (id) => { const p = await open(id), t0 = Date.now(), pics = []; for (const t of times) { await p.waitForTimeout(Math.max(0, t * 1000 - (Date.now() - t0))); pics.push([await p.$eval("#deck", (c) => c.toDataURL("image/jpeg", 0.85)), await p.$eval("#say", (e) => e.textContent)]); } await p.context().close(); return pics; }));
await sheet.setViewportSize({ width: W * times.length, height: 450 });
for (const [i, r] of rows.entries()) { await sheet.setContent(`<style>body{margin:0;display:flex;font:15px sans-serif;background:#ffc62e}figure{margin:0;width:${W}px;padding:4px;box-sizing:border-box}img{width:100%}</style>${r.map(([d, s]) => `<figure><img src="${d}"><figcaption>${s}</figcaption></figure>`).join("")}`); await sheet.screenshot({ path: `${out}-${ids[i]}.png`, fullPage: true }); }
await Promise.all([["wide", { width: 1280, height: 900 }, "light"], ["phone", { width: 390, height: 844 }, "dark"]].map(async ([n, viewport, colorScheme]) => { const p = await open(ids[0], { viewport, colorScheme }); await p.waitForTimeout(1500); await p.screenshot({ path: `${out}-page-${n}.png`, fullPage: true }); console.log(n, "overflow", await p.evaluate(() => document.documentElement.scrollWidth > innerWidth)); }));
await browser.close(); server.close(); console.log(ids.join(" "));
