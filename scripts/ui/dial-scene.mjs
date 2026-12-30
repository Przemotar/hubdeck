// The presets' own scenes on the dial and their switch, on a test copy of the real app (his profiles,
// virtual modules, off screen); Mochi on the dial before it.
//   node scripts/ui/dial-scene.mjs <hubdeck.exe> <out-dir>
import { chromium } from 'playwright-core';
import { pastGreeting } from './screen.mjs';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const [exe, out, only] = process.argv.slice(2);   // only: scenes by commas, for a part of the list
fs.mkdirSync(out, { recursive: true });
const dir = path.join(os.tmpdir(), 'hubdeck-dial-scene');
const real = path.join(process.env.APPDATA, 'dev.hubdeck.app');
const PORT = 9494;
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
  // a picture taken from outside sometimes never comes, while the window itself draws on at 100 a second (its log, 2026-12-23): once more, and said
  const photo = (o) => page.screenshot({ timeout: 6000, ...o }).catch((e) => (console.log(`      a picture did not come, once more: ${e.message.split('\n')[0]}`), page.screenshot({ timeout: 15000, ...o })));
  const shot = async (n) => fs.writeFileSync(path.join(out, `${n}.png`), await photo({}));
  // the dial as the window draws it, photographed five times: how many of the pictures differ
  const dial = async () => {
    const b = await page.locator('.dk').first().boundingBox();
    const clip = { x: b.x + b.width * 0.72, y: b.y + b.height * 0.58, width: b.width * 0.2, height: b.height * 0.28 };
    const s = new Set();
    for (let i = 0; i < 5; i++) (s.add((await photo({ clip })).toString('base64')), await sleep(350));
    return s.size;
  };
  await sleep(6000);
  await shot('mochi');
  const seen = await dial();
  say('the dial moves', seen >= 4, `${seen} of 5 pictures differ`);
  await page.locator('[data-place="look"]').click();
  await page.locator('[data-part="scenes"]').click();
  await page.locator('[data-scene="clockwork"]').click();
  await sleep(9000);
  await page.locator('.look-scenes').evaluate((e) => e.scrollTo(0, 0));
  await shot('clockwork-on');
  const box = page.locator('label.check', { hasText: /scene on the dial|na dialu/ }).locator('input');
  say('the switch is there and on', (await box.count()) === 1 && (await box.isChecked()));
  const read = () => { const p = JSON.parse(fs.readFileSync(path.join(dir, 'settings.json'), 'utf8')).fallback; return JSON.parse(fs.readFileSync(path.join(dir, 'profiles', `${p}.json`), 'utf8')).effects; };
  await box.click();
  await sleep(3000);
  await shot('clockwork-off');
  say('off is kept in the profile', read()?.dial === false, JSON.stringify(read()));
  await page.locator('[data-scene="clockwork"]').click();
  await sleep(2500);
  say('it stays off with the next scene', read()?.dial === false && !(await box.isChecked()), read()?.theme);
  await box.click();
  await sleep(1500);
  say('on again leaves nothing behind', read()?.dial === undefined);
  // every preset with a scene of its own there: it moves, and its picture is kept to look at
  for (const id of only ? only.split(',') : ['japan-sakura-up', 'japan-koi-up', 'japan-tokyo-rain', 'calm-aquarium', 'calm-fireplace', 'calm-lava-lamp', 'calm-summer-night', 'teardown', 'newyear-midnight', 'christmas-gingerbread', 'christmas-first-star', 'winter-aurora', 'winter-frost-pane', 'matrix-rain', 'neon-synthwave', 'neon-circuit', 'space-nebula', 'music-spectrum']) {
    // one out of its season is folded
    await page.locator(`[data-scene="${id}"]`).first().evaluate((e) => e.click()).catch(async (e) => {
      // what stood there instead: the list, and whether the page answers at all
      console.log(`      ${id} not found: ${await page.evaluate(() => [...document.querySelectorAll('[data-scene]')].map((x) => x.dataset.scene).join(' ')).catch((x) => x.message.split('\n')[0])}`);
      throw e;
    });
    await sleep(3500);
    let n = await dial();
    // a scene out of its season is compiled when it is picked, some seconds on a busy PC
    if (n < 4) (await sleep(6000), (n = await dial()));
    say(`${id}: its dial moves`, n >= 4 && (await box.count()) === 1, `${n} of 5`);
    await shot(id);
  }
  await page.locator('[data-scene="halloween-hill"]').first().evaluate((e) => e.click());
  await sleep(1200);
  say('a scene without one shows no switch', (await box.count()) === 0);
  say('no script errors', !errors.length, errors[0]);
} catch (e) {
  say('the walk', false, String(e.message).split('\n').slice(0, 6).join(' | '));
  await browser?.contexts()[0].pages()[0].screenshot({ path: path.join(out, 'stopped.png'), timeout: 8000 }).catch(() => {});
} finally {
  await browser?.close().catch(() => {});
  app.kill();
}
process.exit(bad ? 1 : 0);
