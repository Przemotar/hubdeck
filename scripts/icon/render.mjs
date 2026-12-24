// Renders SVG icons to PNGs at given sizes in Playwright's headless shell, transparent around them.
//   node scripts/icon/render.mjs <out-folder> <file.svg>:16,32,256 [<file.svg>:sizes ...]
// Not through Edge: its headless mode hung on the first screenshot (2026-12-24).
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createRequire } from "node:module";

const { chromium } = createRequire(path.resolve(import.meta.dirname, "../ui/window-shots.mjs"))("playwright-core");
const [outDir, ...items] = process.argv.slice(2);
if (!outDir || !items.length) {
  console.error("node scripts/icon/render.mjs <out-folder> <file.svg>:sizes ...");
  process.exit(2);
}
/** The newest headless shell Playwright has downloaded. */
function shell(dir) {
  if (!fs.existsSync(dir)) return undefined;
  const entries = fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => b.name.localeCompare(a.name, "en", { numeric: true }));
  for (const e of entries) {
    const p = path.join(dir, e.name);
    const found = e.isDirectory() ? shell(p) : /^(chrome-)?headless[-_]shell(\.exe)?$/i.test(e.name) ? p : undefined;
    if (found) return found;
  }
}
const caches = [path.join(os.homedir(), "AppData/Local/ms-playwright"), path.join(os.homedir(), "Library/Caches/ms-playwright"), path.join(os.homedir(), ".cache/ms-playwright")];
fs.mkdirSync(outDir, { recursive: true });
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || caches.map(shell).find(Boolean), timeout: 20000 });
try {
  const page = await browser.newPage();
  for (const item of items) {
    const [file, list] = item.split(/:(?=[\d,]+$)/);
    const src = `data:image/svg+xml;base64,${fs.readFileSync(file).toString("base64")}`;
    for (const s of list.split(",").map(Number)) {
      await page.setViewportSize({ width: s, height: s });
      await page.setContent(`<style>*{margin:0}body{background:transparent}img{display:block;width:${s}px;height:${s}px}</style><img src="${src}">`);
      await page.waitForFunction(() => document.images[0].complete && document.images[0].naturalWidth > 0);
      await page.screenshot({ path: path.join(outDir, `${path.basename(file, ".svg")}-${s}.png`), omitBackground: true, timeout: 10000 });
    }
  }
} finally {
  await browser.close();
}
console.log("written to", outDir);
