// Walk the window as a user would and check that each click shows what it should: a fresh install's
// tour from its desk check (Fix it goes and comes back, Yes, Skip), a key's editor, the places of the rail, a scene, the search, services,
// panels never stay over the editor. Runs on any system against the browser demo (`pnpm dev` in
// app/, the vite server on :1460), headless, no focus taken.
//
//   node scripts/ui/flows.mjs [out-dir]        # screenshots of every step land in out-dir
//   CHROMIUM=/path/to/chrome node scripts/ui/flows.mjs   # a browser of your own
//
// Exit code 1 when a step fails. (Owner, 2026-10-13)
import { chromium } from 'playwright-core';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const out = process.argv[2] || path.join(os.tmpdir(), 'hubdeck-flows');
fs.mkdirSync(out, { recursive: true });
const base = process.env.HUBDECK_URL || 'http://localhost:1460/';

/** A browser Playwright downloaded before, when none is given. */
function findChromium() {
  if (process.env.CHROMIUM) return process.env.CHROMIUM;
  const cache = process.platform === 'win32' ? path.join(os.homedir(), 'AppData', 'Local', 'ms-playwright') : process.platform === 'darwin' ? path.join(os.homedir(), 'Library', 'Caches', 'ms-playwright') : path.join(os.homedir(), '.cache', 'ms-playwright');
  if (!fs.existsSync(cache)) return undefined;
  for (const dir of fs.readdirSync(cache).filter((d) => d.startsWith('chromium')).sort().reverse()) {
    const stack = [path.join(cache, dir)];
    while (stack.length) {
      const d = stack.pop();
      for (const e of fs.readdirSync(d, { withFileTypes: true })) {
        const p = path.join(d, e.name);
        if (e.isDirectory() && !p.includes('.app/Contents/Frameworks')) stack.push(p);
        else if (/^(chrome-headless-shell|chrome|Chromium|headless_shell)(\.exe)?$/.test(e.name)) return p;
      }
    }
  }
  return undefined;
}

const browser = await chromium.launch({ executablePath: findChromium() });
const results = [];
let n = 0;

async function step(page, name, check) {
  const at = (n += 1);
  let ok = false;
  let note = '';
  try {
    const r = await check();
    // true passes; false or a string (what went wrong) fails
    ok = r === true;
    if (typeof r === 'string') note = r;
  } catch (e) {
    note = String(e.message || e).split('\n')[0];
  }
  const errs = page.hubdeckErrors?.splice(0) ?? [];
  if (errs.length) {
    ok = false;
    note = `${note ? `${note}; ` : ''}script error: ${errs[0]}`;
  }
  const shot = path.join(out, `${String(at).padStart(2, '0')}-${name.replace(/[^a-z0-9]+/gi, '-').toLowerCase()}.png`);
  await page.screenshot({ path: shot }).catch(() => {});
  results.push({ step: at, name, ok, note });
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${at}. ${name}${note ? ` (${note})` : ''}`);
}

const visible = (page, sel) => page.locator(sel).first().isVisible();

await Promise.all([['wide', { width: 1440, height: 900 }], ['half', { width: 960, height: 760 }]].map(async ([label, viewport]) => {
  const page = await browser.newPage({ viewport });
  page.setDefaultTimeout(5000);
  // a script error in the window is a failure of the step it happens in
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e.message || e).split('\n')[0]));
  page.hubdeckErrors = errors;
  // a fresh install: straight into the tour, at its desk check (owner's pick 1a, 2026-10-14)
  await page.goto(`${base}?demo=welcome`);
  await page.waitForSelector('.tour-page, .deck-area', { timeout: 15000 });
  await step(page, `${label}: fresh start shows the tour's desk check over the whole window`, async () => (await visible(page, '.tour-desk .dk-ctl')) && !(await visible(page, '.deck-area')));
  await step(page, `${label}: Fix it opens Edit layout and Done comes back to the desk check`, async () => {
    await page.locator('.tour-desk button', { hasText: /Fix it/ }).first().click();
    await page.waitForTimeout(300);
    if (!(await visible(page, '.deck-area'))) return 'the deck did not show for Edit layout';
    await page.locator('.chip.layout-chip').click();
    await page.waitForTimeout(300);
    return visible(page, '.tour-desk');
  });
  await step(page, `${label}: Yes makes the deck and says it works, Skip leaves for the deck`, async () => {
    await page.locator('.tour-desk button', { hasText: /Yes, make my deck/ }).click();
    await page.getByRole('button', { name: 'Show me', exact: true }).waitFor();
    await page.locator('.tour-head button', { hasText: 'Skip' }).click();
    await page.waitForTimeout(400);
    return (await visible(page, '.dk-ctl')) && !(await visible(page, '.tour-page'));
  });
  await page.goto(`${base}?demo=welcome`);
  await page.waitForSelector('.tour-page, .deck-area', { timeout: 15000 });
  await step(page, `${label}: Skip leaves the first start for the deck`, async () => {
    await page.locator('.tour-head button', { hasText: 'Skip' }).click();
    await page.waitForTimeout(400);
    return (await visible(page, '.dk-ctl')) && !(await visible(page, '.tour-page'));
  });
  await step(page, `${label}: with nothing selected the actions are listed and one dragged lands on a key`, async () => {
    if (!(await visible(page, '.change-panel'))) return 'no "Change something" with nothing selected';
    await page.locator('[data-go="things"]').click();
    await page.locator('.change-panel .tool.wide').click();
    if (!(await visible(page, '.inspector .chooser-browse'))) return 'no action list behind "Everything a key can do"';
    const ctl = page.locator('.dk-ctl');
    await page.locator('#action-search').fill('microphone');
    await page.locator('.chooser-item', { has: page.locator('.nm', { hasText: /^Microphone mute$/ }) }).dragTo(ctl.nth(9));
    await page.waitForTimeout(400);
    await ctl.nth(9).click();
    await page.waitForTimeout(250);
    return (await page.locator('#action-name').getAttribute('data-action')) === 'core.mic' || 'key 10 is not Microphone mute';
  });
  await step(page, `${label}: a key click opens its editor`, async () => {
    await page.locator('.dk-ctl').first().click();
    await page.waitForTimeout(300);
    return visible(page, '.inspector .action-card, .inspector .chooser:not(:has(.chooser-browse))');
  });
  await step(page, `${label}: Settings is a page of its own`, async () => {
    await page.locator('[data-place="settings"]').click();
    await page.waitForTimeout(300);
    return (await visible(page, '.settings-page')) && !(await visible(page, '.dk-ctl'));
  });
  await step(page, `${label}: Settings sections switch`, async () => {
    for (const s of ['Backups', 'Updates', 'Diagnostics', 'Help and about', 'General']) {
      await page.locator('.settings-nav-item', { hasText: s }).click();
      await page.waitForTimeout(120);
      if (!(await page.locator('.settings-nav-item.is-active', { hasText: s }).isVisible())) return `section ${s} not active`;
    }
    return true;
  });
  await step(page, `${label}: Deck in the rail goes back to the deck`, async () => {
    await page.locator('[data-place="deck"]').click();
    await page.waitForTimeout(200);
    return (await visible(page, '.dk-ctl')) && !(await visible(page, '.settings-page'));
  });
  await step(page, `${label}: every place of the rail opens and says where it is`, async () => {
    for (const [place, sel] of [['look', '.look-scenes'], ['assistant', '.library .assistant'], ['services', '.svc-list'], ['settings', '.settings-page'], ['deck', '.stage-bar']]) {
      await page.locator(`[data-place="${place}"]`).click();
      await page.waitForTimeout(150);
      if (!(await visible(page, sel))) return `${place} did not show ${sel}`;
      if ((await page.locator('.sh-go[aria-current="page"]').getAttribute('data-place')) !== place) return `${place} is not marked in the rail`;
    }
    return true;
  });
  await step(page, `${label}: Look's six parts, each saying which profiles it changes`, async () => {
    await page.locator('[data-place="look"]').click();
    for (const part of ['lights', 'saver', 'motion', 'controls', 'text', 'scenes']) {
      await page.locator(`[data-part="${part}"]`).click();
      await page.waitForTimeout(120);
      if (!(await visible(page, '.sh-look .inspector :is(.scope, .scope-pick)'))) return `${part} does not say its scope`;
    }
    return true;
  });
  await step(page, `${label}: a scene is worn at a press with its lights and screensaver, Undo takes it back`, async () => {
    const tile = page.locator('[data-scene="winter-aurora"]');
    await tile.click();
    await page.waitForTimeout(250);
    if ((await tile.getAttribute('aria-checked')) !== 'true') return 'the scene is not worn';
    const checks = page.locator('.look-scenes .check input');
    if ((await checks.count()) !== 4) return `${await checks.count()} switches under the scene, not 4`;
    for (let i = 0; i < 4; i++) if (!(await checks.nth(i).isChecked())) return `switch ${i + 1} is off after the first scene`;
    // what is switched off stays off for the next scene
    await checks.nth(0).click();
    await page.waitForTimeout(150);
    await page.locator('[data-scene="winter-frost-pane"]').first().click();
    await page.waitForTimeout(200);
    if (await checks.nth(0).isChecked()) return 'the edge came back on with the next scene';
    if (!(await checks.nth(1).isChecked())) return 'the knobs went off with the next scene';
    for (let i = 0; i < 3; i++) {
      await page.locator('.ls-now .link-btn', { hasText: 'Undo' }).click();
      await page.waitForTimeout(150);
    }
    return (await page.locator('[data-scene][aria-checked="true"]').count()) === 0 || 'three undos left a scene on';
  });
  await step(page, `${label}: Ctrl+K finds a setting by a plain word and lights it`, async () => {
    await page.keyboard.press('Control+k');
    await page.keyboard.type('dim');
    await page.waitForTimeout(150);
    if (!(await page.locator('.find-row.is-at', { hasText: 'Screen brightness' }).isVisible())) return 'Screen brightness is not first for "dim"';
    await page.keyboard.press('Enter');
    await page.waitForTimeout(400);
    return (await page.locator('.is-found #screen-brightness, #screen-brightness.is-found').count()) === 1 || 'the slider was not lit';
  });
  await step(page, `${label}: Ctrl+K finds a service, an action, a control and the new profile`, async () => {
    const find = async (words) => {
      await page.keyboard.press('Control+k');
      await page.keyboard.type(words);
      await page.waitForTimeout(150);
      await page.keyboard.press('Enter');
      await page.waitForTimeout(400);
    };
    await find('spotify');
    if (!(await page.locator('#svc-spotify').evaluate((d) => d.open).catch(() => false))) return 'Spotify did not open its sign-in';
    await find('hotkey');
    if (!(await visible(page, '[data-action-row="core.hotkey"]'))) return 'the Hotkey action is not in view';
    await find('new profile');
    if (!(await visible(page, '.pm-ways'))) return 'no ways to a new profile';
    await page.keyboard.press('Escape');
    return !(await visible(page, '.pm-ways')) || 'Escape did not close the profile menu';
  });
  await step(page, `${label}: a service not connected says so where its actions are, Connect opens its sign-in over the window`, async () => {
    await page.locator('[data-place="deck"]').click();
    await page.keyboard.press('Escape');
    const group = page.locator('.chooser-group', { hasText: 'Spotify' });
    if (!(await group.locator('.svc-line').isVisible())) await group.locator('.chooser-group-head').click();
    await group.locator('.svc-line button').click();
    await page.waitForTimeout(250);
    if (!(await visible(page, '.svc-sheet .svc[open]'))) return 'no sign-in';
    await page.keyboard.press('Escape');
    await page.waitForTimeout(200);
    return !(await visible(page, '.svc-sheet')) || 'Escape did not close it';
  });
  await step(page, `${label}: a new profile from the menu, a copy of the one on the deck`, async () => {
    const before = await page.locator('.sh-profile-name b').innerText();
    await page.locator('.sh-profile').click();
    if (!(await visible(page, '.sh-profiles .prow.is-active'))) return 'the profile on the deck is not first';
    await page.locator('.pm-add').click();
    await page.locator('.pm-ways .menu-row', { hasText: 'A copy of the one on your deck' }).click();
    await page.locator('#new-profile-name').fill('My copy');
    await page.keyboard.press('Enter');
    await page.waitForTimeout(350);
    if ((await page.locator('.sh-profile-name b').innerText()) !== 'My copy') return 'the copy is not on the deck';
    await page.locator('.sh-profile').click();
    await page.locator('.sh-profiles .prow-main', { hasText: before }).first().click();
    await page.waitForTimeout(250);
    return (await page.locator('.sh-profile-name b').innerText()) === before || 'the first profile did not come back';
  });
  await step(page, `${label}: Actions and Escape go back from a control to the action list`, async () => {
    for (const back of ['button', 'Escape']) {
      await page.locator('.dk-ctl').first().click();
      await page.waitForTimeout(150);
      if (await visible(page, '.change-panel')) return 'the control did not open';
      if (back === 'button') await page.locator('.insp-back').click();
      else await page.keyboard.press('Escape');
      await page.waitForTimeout(150);
      if (!(await visible(page, '.change-panel'))) return `${back} did not go back`;
    }
    return true;
  });
  await step(page, `${label}: another control's click keeps the editor`, async () => {
    const ctl = page.locator('.dk-ctl');
    await ctl.nth(Math.min(5, (await ctl.count()) - 1)).click();
    await page.waitForTimeout(250);
    return visible(page, '.inspector .action-card, .inspector .chooser:not(:has(.chooser-browse))');
  });
  await step(page, `${label}: an action dragged from What should it do? lands on another key`, async () => {
    const ctl = page.locator('.dk-ctl');
    await ctl.nth(2).click();
    await page.waitForTimeout(250);
    if (!(await visible(page, '.inspector .chooser'))) await page.locator('.inspector .action-card button', { hasText: 'Change' }).click();
    await page.waitForTimeout(250);
    await page.locator('.chooser-tile', { has: page.locator('.nm', { hasText: /^Hotkey$/ }) }).dragTo(ctl.nth(7));
    await page.waitForTimeout(400);
    await ctl.nth(7).click();
    await page.waitForTimeout(250);
    return (await page.locator('#action-name').getAttribute('data-action')) === 'core.hotkey' || 'key 8 is not a Hotkey';
  });
  await step(page, `${label}: Settings while a key is picked, then back to the same editor`, async () => {
    await page.locator('[data-place="settings"]').click();
    await page.waitForTimeout(200);
    await page.locator('[data-place="deck"]').click();
    await page.waitForTimeout(250);
    return visible(page, '.inspector .action-card, .inspector .chooser:not(:has(.chooser-browse))');
  });
  await step(page, `${label}: Build it yourself, step by step opens its page, a card can be tried, Back returns`, async () => {
    await page.locator('[data-place="assistant"]').click();
    await page.waitForTimeout(200);
    // a row of its own under the tour (owner's pick M2, 2026-10-14)
    await page.getByRole('button', { name: /Build it yourself, step by step/ }).click();
    await page.waitForTimeout(500);
    if (!(await visible(page, '.builder-page'))) return 'no builder page';
    if ((await page.locator('.builder-card').count()) < 2) return 'no option cards';
    await page.locator('.builder-card button', { hasText: 'Pick' }).first().click();
    await page.waitForTimeout(300);
    if (!(await page.locator('.builder-step.is-current', { hasText: 'Knob 1' }).isVisible())) return 'Pick did not move on to the knobs';
    await page.getByRole('button', { name: /Back to the deck/ }).click();
    await page.waitForTimeout(300);
    await page.locator('[data-place="deck"]').click();
    return (await visible(page, '.deck-area')) && !(await visible(page, '.builder-page'));
  });
  // the first minutes again, from the Assistant's place: the deck is made at once, then up to five things to touch (session 73)
  const minutes = async () => {
    await page.locator('[data-place="assistant"]').click();
    await page.waitForTimeout(200);
    await page.getByRole('button', { name: /Show me on my deck/ }).click();
    await page.getByRole('button', { name: 'Show me', exact: true }).waitFor();
  };
  await step(page, `${label}: the first minutes: made at once, each thing can be skipped or kept, the end leads to Change something`, async () => {
    await minutes();
    if (!(await visible(page, '.tour-deck .dk-ctl'))) return 'no deck';
    await page.getByRole('button', { name: 'Show me', exact: true }).click();
    let n = 0;
    for (; n < 8 && !(await page.locator('.tour-side, .tour-text', { hasText: 'You can close the window' }).count()); n++) {
      if (!(await visible(page, '.tour-steps'))) return `no steps at ${n + 1}`;
      await page.getByRole('button', { name: /^(Skip this|Keep this)$/ }).click();
      await page.waitForTimeout(300);
    }
    if (n < 3) return `only ${n} things`;
    if (await page.getByRole('button', { name: /^Exit/ }).count()) return 'two ways out on the last page';
    await page.getByRole('button', { name: /See .Change something/ }).click();
    await page.waitForTimeout(400);
    return (await visible(page, '.deck-area')) && !(await visible(page, '.tour-page'));
  });
  await step(page, `${label}: the first minutes left as they are: one press and the deck is saved`, async () => {
    await minutes();
    await page.getByRole('button', { name: 'Leave it as it is' }).click();
    await page.getByRole('button', { name: /See .Change something/ }).click();
    await page.waitForTimeout(400);
    return (await visible(page, '.deck-area')) && !(await visible(page, '.tour-page'));
  });
  await step(page, `${label}: the assistant card sends with Enter, a short consent asks once, then never again`, async () => {
    await page.evaluate(() => localStorage.removeItem('hubdeck.assistantConsent'));
    await page.locator('[data-place="assistant"]').click();
    await page.waitForTimeout(400);
    // examples come from the user's own deck, and only once a tour deck was kept
    if ((await page.locator('.as-examples .chip').count()) > 2) return 'more than two examples';
    await page.locator('#as-know').fill('Use my two free knobs');
    await page.keyboard.press('Enter');
    await page.waitForTimeout(500);
    if (!(await page.locator('.as-consent .as-msg', { hasText: 'Use my two free knobs' }).isVisible())) return 'no consent with the message';
    if (await page.locator('.as-starter').count()) return 'Start with buttons are back';
    if (!(await page.locator('.as-consent input[type=checkbox]').isChecked())) return "Don't ask again is not checked";
    await page.keyboard.press('Enter');
    await page.waitForTimeout(700);
    if (!(await page.locator('.as-body > .as-msg.is-user', { hasText: 'Use my two free knobs' }).isVisible()) || (await visible(page, '.as-consent'))) return 'Enter did not send';
    await page.locator('.as-head .icon-btn').click();
    await page.waitForTimeout(300);
    await page.locator('#as-know').fill('A deck for meetings');
    await page.keyboard.press('Enter');
    await page.waitForTimeout(700);
    const again = (await visible(page, '.as-body > .as-msg.is-user')) && !(await visible(page, '.as-consent'));
    await page.locator('.as-head .icon-btn').click();
    await page.locator('[data-place="deck"]').click();
    return again || 'asked again';
  });
  await step(page, `${label}: Ready for your apps lists its profiles, off, and a switch turns one on`, async () => {
    await page.locator('.sh-profile').click();
    await page.waitForTimeout(200);
    if (!(await page.locator('.ready-apps .plist-head', { hasText: /Ready for your apps \(3\)/ }).isVisible())) return 'no group';
    // folded until opened (owner's pick A, 2026-10-22)
    if (!(await page.locator('.ready-apps').evaluate((d) => d.open))) await page.locator('.ready-apps > summary').click();
    const sw = page.locator('.ready-apps input[type=checkbox]').first();
    if (await sw.isChecked()) return 'on by default';
    await sw.click();
    await page.waitForTimeout(300);
    const on = await sw.isChecked();
    await sw.click();
    await page.keyboard.press('Escape');
    return on || 'the switch did not turn on';
  });
  await page.close();
}));

await browser.close();
const failed = results.filter((r) => !r.ok);
console.log(`\n${results.length - failed.length}/${results.length} steps passed; screenshots in ${out}`);
process.exit(failed.length ? 1 : 0);
