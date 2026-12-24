// The look's lights and screensaver as a user sets them (it replaces `preset-lights.mjs` and `saver-panel.mjs`, written for the
// window before its redesign): on a test copy with his profiles (virtual modules, off screen) every preset picked in Look lights
// the edge in its own first colour; the screensaver's list offers every preset once, each scene that was a screensaver is one of
// them, a saved old name shows as its preset, a pick is kept and shown on the deck without the icons.
//   node scripts/ui/look-walk.mjs <hubdeck.exe> <out-dir>
import { chromium } from 'playwright-core';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pastGreeting, screenClean } from './screen.mjs';

const [exe, out] = process.argv.slice(2);
const root = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1')), '..', '..');
fs.mkdirSync(out, { recursive: true });
const dir = path.join(os.tmpdir(), 'hubdeck-look-walk');
const real = path.join(process.env.APPDATA, 'dev.hubdeck.app');
const PORT = 9493;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
for (const item of ['profiles', 'images', 'settings.json', 'placements.json', 'pet.json', 'taste.json']) if (fs.existsSync(path.join(real, item))) fs.cpSync(path.join(real, item), path.join(dir, item), { recursive: true });
const settings = JSON.parse(fs.readFileSync(path.join(dir, 'settings.json'), 'utf8'));
// the old name of the aquarium, as a user of 0.2.9 has it saved, for all profiles
Object.assign(settings, { autoSwitch: false, saver: 'aquarium', saverLayers: undefined });
fs.writeFileSync(path.join(dir, 'settings.json'), JSON.stringify(settings, null, 2));
const file = path.join(dir, 'profiles', `${settings.active}.json`);
const mine = JSON.parse(fs.readFileSync(file, 'utf8'));
delete mine.saver;
fs.writeFileSync(file, JSON.stringify(mine));
const lights = Object.fromEntries([...fs.readFileSync(path.join(root, 'app/src/engine.ts'), 'utf8').split('export const PRESET_LIGHTS')[1].split('\n};')[0].matchAll(/^ {2}"?([\w-]+)"?: \["(#[0-9a-f]{6})"/gm)].map((m) => [m[1], m[2]]));
const app = spawn(exe, [], { env: { ...process.env, HUBDECK_AUTOMATION: dir, HUBDECK_CDP_PORT: String(PORT) }, stdio: 'ignore' });
let bad = 0;
const say = (name, ok, detail = '') => (ok || bad++, console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? `: ${detail}` : ''}`));
const hue = (hex) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)), max = Math.max(r, g, b), d = max - Math.min(r, g, b);
  return d ? (60 * (max === r ? (g - b) / d + 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4)) % 360 : -1;
};
const near = (a, b) => Math.min(Math.abs(hue(a) - hue(b)), 360 - Math.abs(hue(a) - hue(b))) < 12;
let browser;
try {
  for (let i = 0; i < 60 && !browser; i++) (await sleep(1000), (browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => null)));
  let page;
  for (let i = 0; i < 40 && !page; i++) (await sleep(500), (page = browser.contexts()[0]?.pages().find((p) => /tauri.localhost/.test(p.url()))));
  await page.setViewportSize({ width: 1600, height: 1025 });
  await page.waitForSelector('.sh-rail');
  await pastGreeting(page);
  await sleep(4000);
  for (let i = 0; i < 3 && (await page.locator('.sheet-backdrop, .confirm-backdrop').count()); i++) (await page.keyboard.press('Escape'), await sleep(500));
  const inv = (c, a) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [c, a]);
  const edge = async () => Object.entries(await inv('leds_get')).filter(([id, v]) => id.startsWith('base') && v).flatMap(([, v]) => v.map((l) => l.color));
  await page.locator('[data-place="look"]').click();
  await page.locator('[data-part="scenes"]').click();
  await sleep(1000);
  const ids = await page.locator('[data-scene]').evaluateAll((all) => all.map((e) => e.dataset.scene).filter((id) => !id.startsWith('x-')));
  say('every preset is offered once', new Set(ids).size === ids.length && ids.length === 19, String(ids.length));
  const off = [];
  for (const id of ids) {
    await page.locator(`[data-scene="${id}"]`).first().evaluate((e) => e.click());
    // a scene out of its season is compiled when it is picked, some seconds on a busy PC
    const right = (c) => c.length > 0 && c.every((x) => near(x, lights[id.replace(/-up$/, '')]));
    let c = [];
    for (let i = 0; i < 20 && !right(c); i++) (await sleep(500), (c = await edge()));
    if (!right(c)) off.push(`${id} ${c[0]} for ${lights[id.replace(/-up$/, '')]}`);
  }
  say('the edge wears each preset\'s own first colour', !off.length, off.join('; '));
  // the first scene picked makes itself the screensaver; back to the one all profiles share
  await page.locator('[data-part="saver"]').click();
  await page.locator('#saver-after').waitFor();
  await page.locator('.scope-pick button').first().click();
  await sleep(1000);
  const way = () => page.locator('.saver-ways [aria-checked="true"]').getAttribute('data-way');
  const kept = async () => (await inv('screens_get')).saver ?? '';
  // one question (his word, 2026-12-23): the list of scenes is only under "another scene"
  say('an old "aquarium" is another scene now', (await way()) === 'other' && (await page.locator('.saver-ways button').count()) === 4, await way());
  const tiles = await page.locator('.living-panel .dl-tile').evaluateAll((all) => all.map((e) => [e.querySelector('.dl-name')?.textContent, e.getAttribute('aria-checked')]));
  const names = tiles.map((x) => x[0]);
  say('no name twice in the screensaver\'s list', names.length > 15 && new Set(names).size === names.length, names.join(', '));
  say('the preset Aquarium is the one picked', tiles.filter((x) => x[1] === 'true').map((x) => x[0]).join() === 'Aquarium', JSON.stringify(tiles.filter((x) => x[1] === 'true')));
  fs.writeFileSync(path.join(out, 'saver-other.png'), await page.screenshot());
  await page.locator('[data-way="same"]').click();
  await sleep(1500);
  say('"the same scene" is kept, its list is gone', (await kept()) === 'preset' && (await page.locator('.living-panel .dl-tile').count()) === 0, await kept());
  fs.writeFileSync(path.join(out, 'saver-same.png'), await page.screenshot());
  await page.locator('[data-way="none"]').click();
  await sleep(800);
  say('"nothing" switches it off', (await kept()) === '' && (await page.locator('#saver-after').count()) === 0, await kept());
  await page.locator('[data-way="other"]').click();
  await sleep(500);
  say('"another scene" opens the list, nothing changes yet', (await kept()) === '' && (await page.locator('.living-panel .dl-tile').count()) > 15, await kept());
  await page.locator('.living-panel .dl-tile', { hasText: 'Fireplace' }).first().click();
  await sleep(4000);
  const now = await inv('screens_get').catch(() => null) ?? JSON.parse(fs.readFileSync(path.join(dir, 'settings.json'), 'utf8'));
  say('a pick is kept as the preset, with its layers', now.saver === 'preset:calm-fireplace' && (now.saverLayers ?? now.saver_layers)?.[0]?.kind === 'hearth', JSON.stringify([now.saver, now.saverLayers]));
  fs.writeFileSync(path.join(out, 'saver-on.png'), await page.screenshot());
  say('it runs on the deck', /screensaver (on|now) \(preset:calm-fireplace\)/.test(fs.readFileSync(path.join(dir, 'logs', 'hubdeck.log'), 'utf8')));
  // the first touch only wakes the deck: the pressed key goes to another page, the page must stay
  const token = fs.readFileSync(path.join(dir, 'api-token'), 'utf8').trim(), port = fs.readFileSync(path.join(dir, 'api-http-port'), 'utf8').trim();
  const press = () => fetch(`http://127.0.0.1:${port}/api/test/input`, { method: 'POST', headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' }, body: JSON.stringify({ kind: 'keys', index: 14, gesture: 'press' }) });
  const at = async () => JSON.stringify((await inv('engine_state')).page ?? null);
  const page0 = await at();
  await press();
  await sleep(1500);
  say('the first touch ends it and does nothing else', (await inv('saver_shown')) === null && (await at()) === page0, `${JSON.stringify(await inv('saver_shown'))} ${page0} ${await at()}`);
  await press();
  await sleep(1500);
  say('the second one is a press', (await at()) !== page0, await at());
} catch (e) {
  say('the walk', false, String(e.message).split('\n').slice(0, 6).join(' | '));
  await browser?.contexts()[0].pages()[0].screenshot({ path: path.join(out, 'stopped.png'), timeout: 8000 }).catch(() => {});
} finally {
  await browser?.close().catch(() => {});
  app.kill();
  await sleep(1200);
}
const clean = screenClean(dir);
say('nothing came up on his screen', clean[0], clean[1]);
fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
process.exit(bad ? 1 : 0);
