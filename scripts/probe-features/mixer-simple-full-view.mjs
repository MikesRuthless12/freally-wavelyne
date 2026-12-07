// A feature probe (TASK-866): the release app's mixer in its two views, through the real
// switch. What each strip draws, how wide it is, that the project holds the view (and one undo
// puts it back), that the selected strip and the leading strip are kept, in both themes.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import {
  firstRun,
  freshProfile,
  invoke,
  openPanel,
  pause,
  poll,
  setTheme,
  windowOf,
} from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'mixerview');
const PROFILE = join(OUT, 'profile');
const PORT = 9372;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'mixer-simple-full-view.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');

/** The project's own view token. */
const held = async () => (await invoke(win, 'arrangement_state')).arrangement.settings.mixerView;
const operations = async () => (await invoke(win, 'project_summary')).operations;

/** ⚠ The page the rack is drawn in: the mixer's own window, where its key opens one. */
let mix = win;

/** What the rack draws now: its view, each strip's width and parts, the leading strip. */
const rack = () =>
  mix.evaluate(() => {
    const root = globalThis.document.querySelector('[data-testid="mixer-rack"]');
    const row = root.querySelector('.wavelyne-mixer-strips');
    const edge = row.getBoundingClientRect().left;
    const has = (strip, part) => strip.querySelector(`[data-testid^="strip-${part}-"]`) !== null;
    const strips = [...row.querySelectorAll('[data-strip]')].map((strip) => {
      const box = strip.getBoundingClientRect();
      return {
        id: strip.dataset.strip,
        kind: strip.dataset.kind,
        width: Math.round(box.width),
        height: Math.round(box.height),
        left: Math.round(box.left - edge),
        right: Math.round(box.right - edge),
        selected: strip.dataset.selected === 'true',
        parts: [
          'pan',
          'fader',
          'meter',
          'solo',
          'mute',
          'arm',
          'vu',
          'fx',
          'comp',
          'monitor',
          'input',
          'lock',
        ].filter((part) => has(strip, part)),
        // ⚠ Nothing of a strip may hang out of it (the keys once did).
        overflow: [...strip.querySelectorAll('button, [role="slider"], [role="meter"]')].some(
          (each) => {
            const at = each.getBoundingClientRect();
            return at.width > 0 && (at.left < box.left - 0.5 || at.right > box.right + 0.5);
          },
        ),
      };
    });
    const leading = strips.find((strip) => strip.right > 0);
    return {
      view: root.dataset.view,
      scroll: Math.round(row.scrollLeft),
      scrollable: row.scrollWidth > row.clientWidth,
      strips,
      leading: leading === undefined ? null : { id: leading.id, offset: leading.left },
      keys: ['mixer-meters', 'mixer-knobs', 'mixer-loudness', 'mixer-radar', 'mixer-view'].filter(
        (id) => globalThis.document.querySelector(`[data-testid="${id}"]`) !== null,
      ),
    };
  });

const SIMPLE = ['pan', 'fader', 'meter', 'solo', 'mute', 'arm'];
const sameParts = (strip, want) =>
  want.every((part) => strip.parts.includes(part)) && strip.parts.length === want.length;

try {
  await firstRun(win, 120_000);
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: -60 });
  // ⚠ Enough strips that the row scrolls in both views.
  for (let n = 1; n <= 14; n += 1) {
    await invoke(win, 'mixer_add_track', {
      kind: n % 2 === 0 ? 'midi' : 'audio',
      name: `Track ${n}`,
    });
  }
  await openPanel(win, 'mixer');
  const panel = await poll(
    () => windowOf(win, 'mixer'),
    (each) => each?.visible === true,
    15_000,
  ).catch(() => null);
  if (panel?.page) mix = panel.page;
  console.log(`  the mixer is drawn in ${mix === win ? 'the main window' : 'a window of its own'}`);
  await mix.getByTestId('mixer-rack').waitFor({ state: 'visible', timeout: 15_000 });
  await pause(800);

  const first = await win.evaluate(() =>
    globalThis.document.documentElement.getAttribute('data-theme'),
  );
  const other = first === 'dark' ? 'light' : 'dark';

  // ── Full, as a project that never chose opens ──────────────────────────────────────────
  let full = await rack();
  check(
    'a project that never chose opens Full',
    full.view === 'full' && (await held()) !== 'simple',
    `view ${full.view}, the project holds "${await held()}"`,
  );
  const tracksFull = full.strips.filter((strip) => strip.kind !== 'master');
  check(
    'Full: every track’s strip draws its VU, its input, its monitor key and its lock as well',
    tracksFull.every((strip) =>
      ['vu', 'input', 'monitor', 'lock', ...SIMPLE].every((part) => strip.parts.includes(part)),
    ),
    `${tracksFull[0]?.parts.join(' ')}`,
  );
  await mix.getByTestId('mixer-rack').screenshot({ path: join(OUT, `${TAG}-${first}-full.png`) });

  // A strip selected, and the row scrolled so a later strip leads.
  const pick = tracksFull[6];
  await mix.getByTestId(`strip-${pick.id}`).scrollIntoViewIfNeeded();
  await mix.locator(`[data-strip="${pick.id}"] .wavelyne-strip-name`).click();
  await mix.evaluate(() => {
    const row = globalThis.document.querySelector('.wavelyne-mixer-strips');
    row.scrollLeft = 470;
    row.dispatchEvent(new Event('scroll'));
  });
  await pause(400);
  full = await rack();
  check(
    'the row is scrolled, a later strip leading',
    full.scroll > 0 && full.leading !== null && full.leading.id !== full.strips[0].id,
    JSON.stringify(full.leading),
  );
  const before = await operations();

  // ── Simple, by the real switch ─────────────────────────────────────────────────────────
  await mix.getByTestId('mixer-view-simple').click();
  await poll(rack, (now) => now.view === 'simple', 5000);
  await pause(500);
  const simple = await rack();
  const tracksSimple = simple.strips.filter((strip) => strip.kind !== 'master');
  check(
    '⛔ the project holds the view: simple, in ONE operation',
    (await held()) === 'simple' && (await operations()) === before + 1,
    `"${await held()}", operations ${before} → ${await operations()}`,
  );
  check(
    '⛔ Simple: each track’s strip is pan, fader, meter, solo, mute and arm, and nothing else',
    tracksSimple.length === tracksFull.length &&
      tracksSimple.every((strip) => sameParts(strip, SIMPLE)),
    `${tracksSimple.length} strips; the first draws: ${tracksSimple[0]?.parts.join(' ')}`,
  );
  check(
    '⛔ the strips are narrower, and nothing hangs out of one',
    tracksSimple.every((strip) => strip.width < tracksFull[0].width) &&
      simple.strips.every((strip) => !strip.overflow),
    `${tracksFull[0].width}px → ${tracksSimple[0].width}px wide, ${tracksFull[0].height}px → ${tracksSimple[0].height}px tall`,
  );
  check(
    '⛔ the Meters and Knobs keys are put away; the view switch, Loudness and Radar stay',
    !simple.keys.includes('mixer-meters') &&
      !simple.keys.includes('mixer-knobs') &&
      ['mixer-view', 'mixer-loudness', 'mixer-radar'].every((id) => simple.keys.includes(id)),
    simple.keys.join(' '),
  );
  check(
    '⛔ the selected strip is still selected',
    simple.strips.find((strip) => strip.id === pick.id)?.selected === true,
  );
  check(
    '⛔ the strip that led the row still leads it, as far past the edge as it was',
    simple.leading?.id === full.leading?.id &&
      Math.abs((simple.leading?.offset ?? 999) - (full.leading?.offset ?? 0)) <= 1,
    `Full ${JSON.stringify(full.leading)} at scroll ${full.scroll}; Simple ${JSON.stringify(simple.leading)} at scroll ${simple.scroll}`,
  );
  await mix.getByTestId('mixer-rack').screenshot({ path: join(OUT, `${TAG}-${first}-simple.png`) });

  // ── One undo puts the view back; the keyboard works the switch ──────────────────────────
  // ⚠ What Ctrl+Z asks for, asked for directly: the mixer's window may not hold the keys.
  await invoke(win, 'project_undo');
  await poll(rack, (now) => now.view === 'full', 5000).catch(() => {});
  check(
    '⛔ one undo puts the view back',
    (await rack()).view === 'full' && (await held()) !== 'simple',
    `view ${(await rack()).view}`,
  );
  await mix.bringToFront().catch(() => {});
  await mix.getByTestId('mixer-view-full').focus();
  await mix.keyboard.press('ArrowLeft');
  await poll(rack, (now) => now.view === 'simple', 5000).catch(() => {});
  check(
    '⛔ the switch is worked from the keyboard (an arrow key)',
    (await rack()).view === 'simple' && (await held()) === 'simple',
    `view ${(await rack()).view}`,
  );

  // ── The other theme ─────────────────────────────────────────────────────────────────────
  await setTheme(win, other);
  await pause(600);
  await mix.getByTestId('mixer-rack').screenshot({ path: join(OUT, `${TAG}-${other}-simple.png`) });
  await mix.getByTestId('mixer-view-full').click();
  await poll(rack, (now) => now.view === 'full', 5000);
  await pause(500);
  await mix.getByTestId('mixer-rack').screenshot({ path: join(OUT, `${TAG}-${other}-full.png`) });
  check('the other theme: both views drawn', (await rack()).view === 'full');
} finally {
  await browser.close().catch(() => {});
  app.kill();
}
console.log(red === 0 ? 'all green' : `${red} red`);
process.exit(red === 0 ? 0 : 1);
