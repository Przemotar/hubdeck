// Look at a moving page of ideas (private/reports/<date>/, the kit of 2026-12-22): each idea's page, a contact sheet of its
// own film with the words under each picture, phone and narrow widths, errors, and that a pick is saved (a stand-in database).
//   node scripts/ui/ideas-look.mjs <folder> <out folder> [films|sizes|picks]     # one part at a time is under a minute
import { createRequire } from "node:module";
import http from "node:http"; import fs from "node:fs"; import path from "node:path";
const require = createRequire(new URL("./package.json", import.meta.url)); const { chromium } = require("playwright-core");
const [dir, out, what] = process.argv.slice(2); // what: films or sizes
const T = { html: "text/html", js: "text/javascript", webp: "image/webp", jpg: "image/jpeg" };
const srv = http.createServer((q, r) => { const f = path.join(dir, q.url.split("?")[0] === "/" ? "index.html" : q.url.split("?")[0]); if (!fs.existsSync(f)) return r.writeHead(404).end(); r.writeHead(200, { "content-type": T[path.extname(f).slice(1)] }); r.end(fs.readFileSync(f)); });
await new Promise((k) => srv.listen(0, "127.0.0.1", k)); const url = `http://127.0.0.1:${srv.address().port}/`;
const b = await chromium.launch({ executablePath: "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", headless: true });
const ids = [...fs.readFileSync(path.join(dir, "ideas.js"), "utf8").matchAll(/^ {4}id: "([\w-]+)"/gm)].map((m) => m[1]), log = [];
if (!what || what === "films") await Promise.all(ids.map(async (id) => {
  const c = await b.newContext({ viewport: { width: 1440, height: 1000 }, colorScheme: id === ids[2] ? "dark" : "light" }), p = await c.newPage();
  p.on("pageerror", (e) => log.push(`${id}: ${e.message}`)); p.on("console", (m) => m.type() === "error" && !/favicon|404/.test(m.text()) && log.push(`${id} console: ${m.text()}`));
  await p.goto(`${url}#${id}`); await p.waitForTimeout(1200); await p.screenshot({ path: `${out}/${id}-page.png`, fullPage: true });
  const seen = new Set(), pics = []; const t0 = Date.now();
  while (Date.now() - t0 < 24000) { const s = await p.textContent("#say"); if (!seen.has(s)) { seen.add(s); await p.waitForTimeout(550); pics.push([s, await p.locator("#deck").screenshot({ type: "jpeg", quality: 80 })]); } await p.waitForTimeout(60); }
  // a contact sheet
  const q = await c.newPage(); await q.setViewportSize({ width: 1500, height: 800 }); await q.setContent(`<body style="margin:0;background:#888;display:grid;grid-template-columns:repeat(4,1fr);gap:8px;font:14px sans-serif">${pics.map(([s, j]) => `<div><img style="width:100%" src="data:image/jpeg;base64,${j.toString("base64")}"><br>${s}</div>`).join("")}</body>`); await q.waitForTimeout(300); await q.screenshot({ path: `${out}/${id}-film.png`, fullPage: true });
}));
if (!what || what === "sizes") for (const [w, n] of [[390, "phone"], [720, "pane"]]) { const c = await b.newContext({ viewport: { width: w, height: 844 }, deviceScaleFactor: 1.5, colorScheme: "light" }), p = await c.newPage(); for (const id of ids) { await p.goto(`${url}?${id}#${id}`); await p.waitForTimeout(500); if (id === ids[1]) await p.screenshot({ path: `${out}/${n}.png`, fullPage: true }); const o = await p.evaluate(() => [document.documentElement.scrollWidth, innerWidth]); if (o[0] > o[1]) log.push(`${n} ${id} overflow ${o}`); } }
if (!what || what === "picks") {
  const c = await b.newContext({ viewport: { width: 1440, height: 1000 } }), p = await c.newPage();
  await p.addInitScript(() => { window.kept = {}; window.claude = { use: async (n) => (n === "db" ? { doc: (k) => ({ set: async (v) => void (window.kept[k] = v) }), collection: () => ({ get: async () => ({ docs: [] }) }) } : null) }; });
  for (const id of ids) { await p.goto(`${url}?${id}#${id}`); await p.waitForTimeout(300); await p.click('#picks button:first-child'); await p.fill("#note", "test"); await p.waitForTimeout(1200); console.log(id, JSON.stringify(await p.evaluate(() => window.kept)), await p.textContent("#saved")); }
}
console.log(log.length ? log.join("\n") : "no errors, no overflow"); await b.close(); srv.close();
