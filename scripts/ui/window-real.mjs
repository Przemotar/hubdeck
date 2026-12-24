// The new window on a test copy of the real app (his profiles, virtual modules, off screen): what the browser demo cannot
// show, that a scene picked in Look is on the keys of the drawing, and how smooth the window stays with the drawing in it.
//   node scripts/ui/window-real.mjs <hubdeck.exe> <out-dir>
import { chromium } from 'playwright-core';
import { pastGreeting } from './screen.mjs';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const [exe, out] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });
const dir = path.join(os.tmpdir(), 'hubdeck-window-real');
const real = path.join(process.env.APPDATA, 'dev.hubdeck.app');
const PORT = 9492;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
for (const item of ['profiles', 'images', 'settings.json', 'placements.json', 'pet.json', 'taste.json', 'shader-dir.txt']) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const settings = JSON.parse(fs.readFileSync(path.join(dir, 'settings.json'), 'utf8'));
settings.autoSwitch = false;
fs.writeFileSync(path.join(dir, 'settings.json'), JSON.stringify(settings, null, 2));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: 'ignore' });
let bad = 0;
const say = (name, ok, detail = '') => (ok || bad++, console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? `: ${detail}` : ''}`));
let browser;
try {
  for (let i = 0; i < 50 && !browser; i++) (await sleep(500), (browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => undefined)));
  const page = browser.contexts()[0].pages()[0];
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.waitForSelector('.sh-rail');
  await pastGreeting(page);
  say('the window is off his screen', (await page.evaluate(() => screenX)) < -5000);
  await sleep(2500);
  // What's new comes over the window on a fresh data folder
  for (let i = 0; i < 3 && (await page.locator('.sheet-backdrop, .confirm-backdrop').count()); i++) (await page.keyboard.press('Escape'), await sleep(500));
  const shot = async (n) => fs.writeFileSync(path.join(out, `${n}.png`), await page.screenshot({ timeout: 15000 }));
  // pictures a second the window draws, and its longest stop, over 5 s
  const smooth = () => page.evaluate(() => new Promise((done) => { const t = []; const f = (n) => (t.push(n), n - t[0] < 5000 ? requestAnimationFrame(f) : done({ fps: Math.round((t.length - 1) / ((t.at(-1) - t[0]) / 1000)), worst: Math.round(Math.max(...t.slice(1).map((x, i) => x - t[i]))) })); requestAnimationFrame(f); }));
  await page.locator('[data-place="deck"]').click();
  await sleep(600);
  await shot('deck');
  const d = await smooth();
  say('the deck page', d.fps >= 50, `${d.fps} a second, longest stop ${d.worst} ms`);
  await page.locator('[data-place="look"]').click();
  await page.locator('[data-part="scenes"]').click();
  const src = () => page.evaluate(() => document.querySelector('.dk-front image[id$="kpanel"]')?.getAttribute('href')?.length ?? 0);
  const other = await page.evaluate(() => [...document.querySelectorAll('[data-scene]')].find((x) => x.getAttribute('aria-checked') !== 'true').dataset.scene);
  await page.locator(`[data-scene="${other}"]`).click();
  await sleep(3000);
  say(`the scene ${other} is worn`, (await page.locator(`[data-scene="${other}"]`).getAttribute('aria-checked')) === 'true');
  say('the drawing shows the deck\'s own picture', (await src()) > 0);
  // the picture moves: the frames change
  // right after a start the scenes are still being compiled (~14 s), so it is given 25 s to begin
  const count = () => page.evaluate(() => new Promise((done) => { const s = new Set(); const t = setInterval(() => s.add(document.querySelector('.dk-front image[id$="kpanel"]')?.getAttribute('href')), 40); setTimeout(() => (clearInterval(t), done(s.size)), 2000); }));
  let seen = 0;
  const t0 = Date.now();
  while (seen < 20 && Date.now() - t0 < 25000) seen = await count();
  say('it moves in the window', seen >= 20, `${Math.round(seen / 2)} pictures a second`);
  const l = await smooth();
  say('Look with a moving scene', l.fps >= 50, `${l.fps} a second, longest stop ${l.worst} ms`);
  await page.locator('.look-scenes').evaluate((e) => e.scrollTo(0, 0));
  await sleep(300);
  await shot('look');
  await page.locator('.ls-now .link-btn').first().click();
  await sleep(800);
  say('Undo takes it back', (await page.locator(`[data-scene="${other}"]`).getAttribute('aria-checked')) !== 'true');
  for (const p of ['services', 'settings', 'assistant']) (await page.locator(`[data-place="${p}"]`).click(), await sleep(500), await shot(p));
  say('no script errors', !errors.length, errors[0]);
} catch (e) {
  say('the walk', false, String(e.message).split('\n').slice(0, 6).join(' | '));
  await browser?.contexts()[0].pages()[0].screenshot({ path: path.join(out, 'stopped.png'), timeout: 8000 }).catch(() => {});
} finally {
  await browser?.close().catch(() => {});
  app.kill();
}
process.exit(bad ? 1 : 0);
