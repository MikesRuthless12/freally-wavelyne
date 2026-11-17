// A feature probe (TASK-102's collapse; the owner, 2026-11-17: *"it should be like ableton's
// collapsed rack where it shows the main knobs"*, with Ableton's EQ Eight small and expanded): on
// the release app, a rack of more than four devices draws collapsed, and each folded card is
// Ableton's small card: its head, its picture, its main knobs and its acts.
//
// - five devices on a track (an instrument and four effects): the rack draws collapsed;
// - every folded card shows its name, its picture, its main knobs, and its Open, Reload and Remove;
// - its *Sidechain from* and its latency wait for the rack to be expanded;
// - a main knob turned on a folded card reaches the engine;
// - Open on a folded card opens its face, the rack still folded; Remove takes its device off;
// - expanded, the cards are whole again (the Sidechain from and the latency back);
// - a picture of the folded rack in both themes.
//
// ⚠ Written 2026-11-17 and run on the release build of the same night.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { addDevice, addTrack, cardShown, rackExpanded } from '../lib/probe-rack.mjs';
import { firstRun, freshProfile, invoke, poll, setTheme, shows } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'rack-fold');
const PROFILE = join(OUT, 'profile');
const PORT = 9397;
const TAG = process.argv[2] ?? 'run';
const EFFECTS = ['eq', 'compressor', 'phaser', 'limiter'];

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-rack-fold.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** What each card on `page`'s rack shows: its name and which of its parts have a box. */
const partsShown = (page) =>
  page.getByTestId('device-rack').evaluate((rack) => {
    const seen = (node) => node !== null && node.getBoundingClientRect().width > 0;
    return [...rack.querySelectorAll('.wavelyne-device-card')].map((card) => ({
      name: card.querySelector('.wavelyne-device-name')?.textContent ?? '',
      knobs: seen(card.querySelector('.wavelyne-device-card-knobs')),
      open: seen(card.querySelector('[data-testid^="device-open-"]')),
      reload: seen(card.querySelector('[data-testid^="device-reload-"]')),
      remove: seen(card.querySelector('[data-testid^="device-remove-"]')),
      picture: seen(card.querySelector('.wavelyne-device-card-picture')),
      sidechain: seen(card.querySelector('.wavelyne-device-sidechain')),
      latency: seen(card.querySelector('.wavelyne-device-latency')),
    }));
  });

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);
  const track = await addTrack(win, 'midi', 'Fold');
  const piano = await addDevice(win, track, 'factory.grandpiano');
  const cards = { piano };
  for (const type of EFFECTS) cards[type] = await addDevice(win, track, type);

  const page = await cardShown(win, track, piano.id, { fold: 'leave' });
  check('the rack of five is shown', page !== null);
  if (page === null) throw new Error('no rack');
  const rack = page.getByTestId('device-rack');
  const folded = await poll(
    () => rack.getAttribute('data-collapsed').catch(() => null),
    (state) => state !== null,
    10_000,
  );
  check('a rack of more than four devices draws collapsed', folded === 'true', String(folded));

  // ── Each folded card: its head, its main knobs, its acts ────────────────────────────────────
  const shown = await partsShown(page);
  check('…all five cards on it', shown.length === 5, String(shown.length));
  check(
    '⛔ every folded card shows its picture and its main knobs',
    shown.every((card) => card.picture && card.knobs),
    JSON.stringify(shown.filter((card) => !(card.picture && card.knobs))),
  );
  check(
    '⛔ …and its Open, Reload and Remove',
    shown.every((card) => card.open && card.reload && card.remove),
    JSON.stringify(shown.filter((card) => !(card.open && card.reload && card.remove))),
  );
  check(
    '…its Sidechain from and its latency wait for the rack to be expanded',
    shown.every((card) => !card.sidechain && !card.latency),
    JSON.stringify(shown.filter((card) => card.sidechain || card.latency)),
  );
  const heights = await page
    .getByTestId('device-rack')
    .evaluate((rack) =>
      [...rack.querySelectorAll('.wavelyne-device-card')].map((card) =>
        Math.round(card.getBoundingClientRect().height),
      ),
    );
  check(
    '…so the folded cards stand one height, a side chain or none',
    Math.max(...heights) - Math.min(...heights) <= 2,
    heights.join(' '),
  );

  // ── A main knob turned on a folded card reaches the engine ──────────────────────────────────
  {
    const knobOf = async () =>
      (await invoke(win, 'device_rack', { track })).cards.find((card) => card.id === cards.eq.id)
        ?.knobs[0]?.param ?? null;
    const before = await knobOf();
    const control = page.getByTestId(`device-knob-${cards.eq.id}-${before?.id ?? ''}`);
    await control.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
    await control.focus().catch(() => {});
    await page.keyboard.press('ArrowUp');
    const after = await poll(
      knobOf,
      (param) => param !== null && param.value !== before?.value,
      10_000,
    );
    check(
      '⛔ a main knob turned on a folded card reaches the engine',
      before !== null && after !== null && after.value !== before.value,
      `${before?.id}: ${String(before?.value)} → ${String(after?.value)}`,
    );
  }

  // ── Open from a folded card: its face, the rack still folded ────────────────────────────────
  {
    const open = page.getByTestId(`device-open-${cards.compressor.id}`);
    await open.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
    await open.click({ timeout: 10_000 }).catch(() => {});
    const panel = page.getByTestId('device-panel-compressor');
    check('⛔ Open on a folded card opens its face', await shows(panel, 'visible', 15_000));
    check(
      '…and the rack stays folded',
      (await rack.getAttribute('data-collapsed').catch(() => null)) === 'true',
    );
    await open.click({ timeout: 10_000 }).catch(() => {});
    check('…and Open again closes it', await shows(panel, 'hidden', 10_000));
  }

  // ── Remove from a folded card ───────────────────────────────────────────────────────────────
  {
    const remove = page.getByTestId(`device-remove-${cards.phaser.id}`);
    await remove.scrollIntoViewIfNeeded({ timeout: 5_000 }).catch(() => {});
    await remove.click({ timeout: 10_000 }).catch(() => {});
    const left = await poll(
      () => invoke(win, 'device_rack', { track }),
      (view) => !view.cards.some((card) => card.id === cards.phaser.id),
      10_000,
    );
    check(
      'Remove on a folded card takes its device off',
      left !== null && !left.cards.some((card) => card.id === cards.phaser.id),
      String(left?.cards.length),
    );
    await invoke(win, 'project_undo').catch(() => {});
    await poll(
      () => invoke(win, 'device_rack', { track }),
      (view) => view.cards.length === 5,
      10_000,
    );
  }

  // ── Pictures of the folded rack ─────────────────────────────────────────────────────────────
  for (const theme of ['dark', 'light']) {
    await setTheme(win, theme).catch(() => {});
    await page
      .waitForFunction(
        (wanted) => globalThis.document.documentElement.getAttribute('data-theme') === wanted,
        theme,
        { timeout: 10_000 },
      )
      .catch(() => {});
    await page.mouse.move(3, 3).catch(() => {});
    await page.waitForTimeout(800);
    await rack.screenshot({ path: join(OUT, `rack-folded-${theme}.png`) }).catch(() => {});
  }
  await setTheme(win, 'dark').catch(() => {});

  // ── Expanded, the cards are whole again ─────────────────────────────────────────────────────
  check('the rack expands', await rackExpanded(page));
  const whole = await poll(
    () => partsShown(page),
    (each) => each.every((card) => card.latency),
    10_000,
  );
  check(
    '…and its cards are whole again: the Sidechain from and the latency back',
    whole !== null &&
      whole.filter((card) => card.sidechain).length >= 1 &&
      whole.every((card) => card.latency && card.picture),
    JSON.stringify(whole?.map((card) => [card.name, card.sidechain, card.latency])),
  );
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
