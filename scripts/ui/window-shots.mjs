// Pictures of every place of the window in the browser demo, for an eye before the owner's and for an outside judge.
//   node scripts/ui/window-shots.mjs <out-dir> [lang] [width]x[height] [light] [only,names]
import { chromium } from 'playwright-core';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { clipped } from './clipped.mjs';

const [out, lang = 'en', size = '1280x820', theme = 'dark', only] = process.argv.slice(2);
fs.mkdirSync(out, { recursive: true });
const find = (d) => {
  for (const e of fs.readdirSync(d, { withFileTypes: true })) {
    const p = path.join(d, e.name);
    if (e.isDirectory()) {
      const f = find(p);
      if (f) return f;
    } else if (/^(chrome-headless-shell|headless_shell)(\.exe)?$/.test(e.name)) return p;
  }
};
const [width, height] = size.split('x').map(Number);
const click = (sel) => async (p) => p.locator(sel).first().click();
const SHOTS = [
  ['01-deck', ''],
  ['01b-tip', '&tip=next'],
  ['02-key', '&select=keys.1'],
  ['03-knob', '&select=knobs.0'],
  ['04-dial', '&select=dial'],
  ['05-profiles', '&panel=profiles'],
  ['06-new-profile', '&panel=new'],
  ['07-find', '', async (p) => (await p.keyboard.press('Control+k'), await p.keyboard.type(lang === 'pl' ? 'ciemniej' : 'darker'))],
  ['08-scenes', '&look=scenes'],
  ['08b-scene-worn', '&look=scenes', click('[data-scene="winter-aurora"]')],
  ['09-lights', '&look=lights'],
  ['10-saver', '&look=saver'],
  ['11-controls', '&look=controls'],
  ['11b-motion', '&look=motion'],
  ['12-text', '&look=text'],
  ['13-assistant', '&panel=assistant'],
  ['14-services', '&panel=connections'],
  ['15-plugins', '&panel=plugins'],
  ['16-settings', '&panel=settings'],
  ['17-not-connected', '&panel=connections', async (p) => (await click('[data-place="deck"]')(p), await click('[data-go="things"]')(p), await click('.change-panel .tool.wide')(p), await p.locator('.chooser-group-head', { hasText: 'Spotify' }).click())],
  // what is seldom seen: the guide, panels over the window, banners, the settings' other parts
  ['20-tour', '&panel=tour'],
  ['20b-tour-touch', '&panel=tour', async (p) => p.locator('.tour-big').click()],
  ['20c-tour-felt', '&panel=tour', async (p) => (await p.locator('.tour-big').click(), await p.evaluate(() => window.demoTouch?.('knobs', 2)), await p.waitForTimeout(1200))],
  ['20d-tour-look', '&panel=tour', async (p) => { await p.locator('.tour-big').click(); for (let i = 0; i < 3; i++) await p.locator('.tour-stop > .tool').first().click(); }],
  ['20e-tour-rest', '&panel=tour', async (p) => { await p.locator('.tour-big').click(); for (let i = 0; i < 3; i++) await p.locator('.tour-stop > .tool').first().click(); await p.locator('.tour-big').click(); }],
  ['20f-tour-end', '&panel=tour', async (p) => (await p.locator('.tour-big').click(), await p.locator('.tour-enough').click())],
  ['22-calibrate', '&panel=calibrate'],
  ['23-gallery', '&panel=gallery'],
  ['24-profile', '&panel=profile'],
  ['25-builder', '&panel=builder'],
  ['26-for-app', '&panel=forapp'],
  ['27-plugin-file', '&panel=pluginfile'],
  ['28-letter', '&letter=due'],
  ['29-insights', '&insights=ask'],
  ['30-banners', '&banner=paused,dial,error'],
  ['31-service-open', '&panel=connections&svc=obs'],
  ['32-installed', '&panel=installed'],
  ...['backups', 'updates', 'diagnostics', 'help'].map((x, i) => [`33-settings-${x}`, '&panel=settings', async (p) => p.locator('.settings-nav-item').nth(i + 1).click()]),
  ['34-question', '&panel=profiles', async (p) => (await p.locator('.prow').nth(2).hover(), await p.locator('.prow').nth(2).locator('.icon-btn.danger').click())],
  ['35-key-editor', '&select=keys.1', async (p) => (await p.locator('details.more-looks > summary').first().click(), await p.getByRole('button', { name: /Full editor|Duży edytor|大きなエディター/ }).click())],
  ['36-music', '&look=lights', click('[data-style="music"]')],
].filter(([n]) => !only || only.split(',').some((o) => n.includes(o)));
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || find(path.join(os.homedir(), 'AppData/Local/ms-playwright')) });
let bad = 0;
await Promise.all([0, 1, 2, 3, 4, 5].map(async (k) => {
  for (const [name, query, act] of SHOTS.filter((_, i) => i % 6 === k)) {
    const page = await browser.newPage({ viewport: { width, height } });
    page.on('pageerror', (e) => (bad++, console.log(`${name}: script error: ${String(e.message || e).split('\n')[0]}`)));
    await page.addInitScript(([th, l]) => (localStorage.setItem('hubdeck.theme', th), l !== 'pl' && l !== 'en' && localStorage.setItem('hubdeck.language', l)), [theme, lang]);
    await page.goto(`${process.env.HUBDECK_URL || 'http://localhost:1460/'}?demo=everyday${lang === 'pl' ? '&lang=pl' : ''}${query}`);
    await page.waitForSelector('.sh-rail, .sh-word');
    await page.waitForTimeout(450);
    if (act) await act(page).catch((e) => (bad++, console.log(`${name}: ${String(e.message).split('\n')[0]}`)));
    await page.waitForTimeout(300);
    // the modules' pictures are there (a shot too early shows a black deck)
    await page.waitForFunction(async () => (await Promise.all([...document.querySelectorAll('svg image[href^="/device/"]')].map((i) => fetch(i.getAttribute('href')).then((r) => r.blob()))), true), null, { timeout: 8000 }).catch(() => (bad++, console.log(`${name}: the deck's pictures did not come`)));
    await page.waitForTimeout(150);
    // nothing in the window wider than the window, no word cut in the rail or the bar
    const over = await page.evaluate(() => {
      const cut = [...document.querySelectorAll('.sh-rail *, .sh-bar .status, .sh-bar button')].filter((e) => e.scrollWidth > e.clientWidth + 1 && e.clientWidth > 0 && getComputedStyle(e).textOverflow !== 'ellipsis').map((e) => e.className || e.tagName);
      return [document.documentElement.scrollWidth > innerWidth ? 'window scrolls sideways' : '', ...cut].filter(Boolean);
    });
    if (over.length) (bad++, console.log(`${name}: ${over.join(', ')}`));
    // words cut or standing out of their row, in this language
    for (const c of await clipped(page)) (bad++, console.log(`${name}: ${typeof c === 'string' ? c : JSON.stringify(c)}`));
    await page.screenshot({ path: path.join(out, `${name}.png`) });
    await page.close();
  }
}));
await browser.close();
console.log(`${SHOTS.length} pictures in ${out}${bad ? `, ${bad} to look at` : ''}`);
process.exit(bad ? 1 : 0);
