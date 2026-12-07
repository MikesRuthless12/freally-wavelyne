// A feature probe (TASK-867): the release app's strip compressor by source, and Tame, through
// the real controls. What each strip draws, that a choice and a turn reach the real backend as
// one project operation each (and undo puts them back), that nothing hangs out of a strip, and
// what the audio thread itself spends with Tame up, at zero and up again. Both themes.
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

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'strip');
const PROFILE = join(OUT, 'profile');
const PORT = 9373;
const TAG = process.argv[2] ?? 'run';
const TRACKS = 6;

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'mixer-strip.mjs');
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

const operations = async () => (await invoke(win, 'project_summary')).operations;
/** The real backend's strips. */
const strips = async () => {
  const state = await invoke(win, 'mixer_state');
  return state.mixer.strips;
};
const stripOf = async (id) => (await strips()).find((each) => String(each.id) === String(id));

/** The audio thread's own mean time a block, in microseconds, over a few readings. */
const blockTime = async (readings = 4) => {
  const seen = [];
  for (let n = 0; n < readings; n += 1) {
    await pause(1100);
    const reading = await invoke(win, 'perf_reading').catch(() => null);
    const load = reading?.audio?.load;
    if (load && load.blocks > 0) seen.push(load.meanUs);
  }
  if (seen.length === 0) return null;
  return seen.reduce((sum, each) => sum + each, 0) / seen.length;
};

/** ⚠ The page the rack is drawn in: the mixer's own window, where its key opens one. */
let mix = win;

/** What the rack draws now, strip by strip. */
const rack = () =>
  mix.evaluate(() => {
    const root = globalThis.document.querySelector('[data-testid="mixer-rack"]');
    const row = root.querySelector('.wavelyne-mixer-strips');
    return [...row.querySelectorAll('[data-strip]')].map((strip) => {
      const box = strip.getBoundingClientRect();
      const one = (part) => strip.querySelector(`[data-testid^="strip-${part}-"]`);
      const comp = one('comp');
      const source = one('compressorSource');
      const tameRow = one('tame-row');
      // ⚠ The knob itself, not its row (`strip-tame-row-…` starts the same way).
      const tame = strip.querySelector('[role="slider"][data-testid^="strip-tame-"]');
      const visible = (each) => {
        if (each === null) return false;
        const at = each.getBoundingClientRect();
        return at.width > 0 && at.height > 0;
      };
      return {
        id: strip.dataset.strip,
        kind: strip.dataset.kind,
        width: Math.round(box.width),
        height: Math.round(box.height),
        source: visible(source),
        sourceInComp: comp !== null && source !== null && comp.contains(source),
        sourceLabel:
          source === null ? null : source.closest('label')?.querySelector('span')?.textContent,
        sourceName: source === null ? null : source.getAttribute('aria-label'),
        options:
          source === null
            ? []
            : [...source.querySelectorAll('option')].map((each) => each.textContent),
        chosen: source === null ? null : source.value,
        tame: visible(tame),
        tameInOwnRow: tame !== null && tameRow !== null && tameRow.contains(tame),
        tameInComp: comp !== null && tame !== null && comp.contains(tame),
        tameText: tame === null ? null : tame.getAttribute('aria-valuetext'),
        tameName: tame === null ? null : tame.getAttribute('aria-label'),
        // ⚠ What the two new rows add to a strip's height.
        sourceRow:
          source === null ? 0 : Math.round(source.closest('label').getBoundingClientRect().height),
        tameRow: tameRow === null ? 0 : Math.round(tameRow.getBoundingClientRect().height),
        compBlock: comp === null ? 0 : Math.round(comp.getBoundingClientRect().height),
        // ⚠ Nothing of a strip may hang out of it.
        overflow: [
          ...strip.querySelectorAll('button, select, [role="slider"], [role="meter"]'),
        ].some((each) => {
          const at = each.getBoundingClientRect();
          return at.width > 0 && (at.left < box.left - 0.5 || at.right > box.right + 0.5);
        }),
      };
    });
  });

const SOURCES = ['General', 'Vocal', 'Guitar', 'Bass', 'Synth', 'Drums'];

/** A photograph of the window with a strip's compressor, Source and Tame in view. */
const shoot = async (id, name) => {
  await mix.getByTestId(`strip-comp-${id}`).scrollIntoViewIfNeeded();
  await mix.getByTestId(`strip-tame-row-${id}`).scrollIntoViewIfNeeded();
  await pause(300);
  await mix.screenshot({ path: join(OUT, name) });
};

try {
  await firstRun(win, 120_000);
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: -60 });
  for (let n = 1; n <= TRACKS; n += 1) {
    await invoke(win, 'mixer_add_track', { kind: 'audio', name: `Track ${n}` });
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

  // ⚠ The knobs are folded until their key asks for them (the owner's default).
  let drawn = await rack();
  if (!drawn.some((strip) => strip.source)) {
    await mix.getByTestId('mixer-knobs').click();
    await poll(rack, (now) => now.some((strip) => strip.source), 5000);
    await pause(400);
    drawn = await rack();
  }
  const first = await win.evaluate(() =>
    globalThis.document.documentElement.getAttribute('data-theme'),
  );
  const other = first === 'dark' ? 'light' : 'dark';

  // ── What a strip draws ─────────────────────────────────────────────────────────────────
  const made = drawn.filter((strip) => strip.kind !== 'master').slice(-TRACKS);
  const master = drawn.find((strip) => strip.kind === 'master');
  check(
    'every track’s strip has the compressor’s Source picker, in the compressor’s block, with its word above it',
    made.length === TRACKS &&
      made.every((strip) => strip.source && strip.sourceInComp && strip.sourceLabel === 'Source'),
    `${made.filter((strip) => strip.source).length} of ${made.length}; label "${made[0]?.sourceLabel}"`,
  );
  check(
    'the six sources, in the engine’s order, a new strip on General',
    made.every((strip) => strip.options.join('|') === SOURCES.join('|') && strip.chosen === '0'),
    `${made[0]?.options.join(' ')} · chosen ${made[0]?.chosen}`,
  );
  check(
    'every track’s strip has a Tame knob on a row of its own, off at rest',
    made.every(
      (strip) => strip.tame && strip.tameInOwnRow && !strip.tameInComp && strip.tameText === '0%',
    ),
    `${made[0]?.tameName} reads ${made[0]?.tameText}`,
  );
  check(
    'the master has no source and no Tame',
    master !== undefined && !master.source && !master.tame,
  );
  check(
    'nothing hangs out of a strip',
    drawn.every((strip) => !strip.overflow),
    `strips ${made[0]?.width} px wide, ${made[0]?.height} px tall (the Source row ${made[0]?.sourceRow} px, Tame's row ${made[0]?.tameRow} px, the compressor's block ${made[0]?.compBlock} px)`,
  );
  const view = await mix.evaluate(() => ({
    width: globalThis.innerWidth,
    height: globalThis.innerHeight,
  }));
  console.log(`  the mixer's window is ${view.width} by ${view.height} px`);
  await shoot(made[0].id, `${TAG}-${first}-rest.png`);

  // ── A source, chosen with the real picker ──────────────────────────────────────────────
  const a = made[0];
  const picker = mix.getByTestId(`strip-compressorSource-${a.id}`);
  let before = await operations();
  await picker.selectOption('5');
  await poll(
    () => stripOf(a.id),
    (strip) => strip?.fx?.compressorSource === 5,
    5000,
  ).catch(() => null);
  let held = await stripOf(a.id);
  check(
    '⛔ Drums chosen: the real backend holds it, as one operation',
    held?.fx?.compressorSource === 5 && (await operations()) === before + 1,
    `the backend holds ${held?.fx?.compressorSource}; ${(await operations()) - before} operation(s)`,
  );
  check(
    'every other strip is still on General',
    (await strips())
      .filter((each) => String(each.id) !== String(a.id))
      .every((each) => (each.fx?.compressorSource ?? 0) === 0),
  );
  // Each of the others, one after the other: the picker is walked whole.
  const walked = [];
  for (const value of ['1', '2', '3', '4', '0', '3']) {
    await picker.selectOption(value);
    await poll(
      () => stripOf(a.id),
      (strip) => String(strip?.fx?.compressorSource) === value,
      5000,
    ).catch(() => null);
    walked.push(`${value}→${(await stripOf(a.id))?.fx?.compressorSource}`);
  }
  check(
    'every source reaches the backend',
    walked.every((pair) => pair.split('→')[0] === pair.split('→')[1]),
    walked.join(' '),
  );
  await invoke(win, 'project_undo');
  await pause(500);
  held = await stripOf(a.id);
  check(
    '⛔ one undo takes the last choice back, and the picker shows it',
    held?.fx?.compressorSource === 0 &&
      (await rack()).find((strip) => strip.id === a.id)?.chosen === '0',
    `the backend holds ${held?.fx?.compressorSource}; the picker shows ${(await rack()).find((strip) => strip.id === a.id)?.chosen}`,
  );
  await picker.selectOption('1');
  await pause(300);

  // ── Tame, turned with the real knob ────────────────────────────────────────────────────
  const knob = mix.locator(`[role="slider"][data-testid="strip-tame-${a.id}"]`);
  await knob.focus();
  // ⚠ Each press waited for: a knob's turn goes to the backend and comes back before the
  // next press reads where the knob is (a press made sooner starts from the older value, on
  // every strip knob), and this counts presses.
  let lost = 0;
  for (let n = 1; n <= 30; n += 1) {
    await knob.press('ArrowUp');
    const landed = await poll(
      () => stripOf(a.id),
      (strip) => Math.abs((strip?.fx?.tame ?? 0) - n / 100) < 0.002,
      3000,
    ).catch(() => null);
    if (landed === null) lost += 1;
  }
  if (lost > 0) console.log(`  ${lost} press(es) did not land where they should have`);
  held = await stripOf(a.id);
  const shown = (await rack()).find((strip) => strip.id === a.id);
  check(
    '⛔ Tame turned up: the real backend holds it and the knob reads it',
    Math.abs((held?.fx?.tame ?? 0) - 0.3) < 0.005 && shown?.tameText === '30%',
    `the backend holds ${held?.fx?.tame?.toFixed(3)}; the knob reads ${shown?.tameText}`,
  );
  await knob.press('End');
  await poll(
    () => stripOf(a.id),
    (strip) => strip?.fx?.tame === 1,
    5000,
  ).catch(() => null);
  const top = (await stripOf(a.id))?.fx?.tame;
  await knob.press('Home');
  await poll(
    () => stripOf(a.id),
    (strip) => strip?.fx?.tame === 0,
    5000,
  ).catch(() => null);
  const bottom = (await stripOf(a.id))?.fx?.tame;
  check(
    'Tame to both ends of its travel',
    top === 1 && bottom === 0,
    `top ${top}, bottom ${bottom}`,
  );
  await shoot(a.id, `${TAG}-${first}-turned.png`);

  // ── The engine, in the plan that is playing ────────────────────────────────────────────
  // ⚠ What the audio thread itself spends a block. Tame is `Wavelyne Resonance`'s engine, a
  // spectrum a frame, on every strip that has it: up, the thread spends more; at zero the
  // engine is not run, and the thread is back where it was.
  const ids = made.map((strip) => strip.id);
  const tracks = (await strips()).filter((each) => ids.includes(String(each.id)));
  const tameAll = async (value) => {
    for (const each of tracks) {
      await invoke(win, 'mixer_set_fx', { track: each.trackId, field: 'tame', value });
    }
  };
  // The strips in the plan, as late as nothing: an EQ band each, so the comparison is fair.
  for (const each of tracks) {
    await invoke(win, 'mixer_set_fx', { track: each.trackId, field: 'eqLowDb', value: 1 });
  }
  const rest = await blockTime();
  await tameAll(0.8);
  await pause(1500);
  const up = await blockTime();
  await tameAll(0);
  await pause(2500);
  const zero = await blockTime();
  await tameAll(0.6);
  await pause(1500);
  const again = await blockTime();
  const us = (value) => (value === null ? 'no reading' : `${value.toFixed(1)} µs`);
  const budget = (await invoke(win, 'perf_reading').catch(() => null))?.audio?.load;
  if (budget)
    console.log(
      `  a block is ${budget.frames} frames, its budget ${budget.budgetUs.toFixed(0)} µs`,
    );
  console.log(
    `  a block: ${us(rest)} at rest, ${us(up)} with Tame up on ${TRACKS} strips, ${us(zero)} back at zero, ${us(again)} up again`,
  );
  if (rest === null || up === null || zero === null || again === null) {
    check(
      '⛔ the audio thread was read',
      false,
      'no device was rendering, so the engine could not be measured here',
    );
  } else {
    check(
      '⛔ Tame up: the engine runs on the audio thread',
      up > rest * 1.5 && up - rest > 20,
      `${us(rest)} → ${us(up)}`,
    );
    check(
      '⛔ Tame back at zero: the engine is not run',
      zero < rest + (up - rest) * 0.25,
      `${us(zero)} against ${us(rest)} at rest and ${us(up)} up`,
    );
    check('Tame up again from zero: the engine runs again', again > rest * 1.5, `${us(again)}`);
  }
  const faults = await invoke(win, 'perf_reading').catch(() => null);
  check(
    'no block ran late through all of it',
    (faults?.audio?.xruns ?? 0) === 0,
    `${faults?.audio?.xruns} xruns`,
  );
  await tameAll(0);

  // ── Put away with the knobs, and by the simple view ────────────────────────────────────
  await mix.getByTestId('mixer-knobs').click();
  await pause(500);
  let folded = await rack();
  check(
    'the Knobs key folds the source and Tame away',
    folded.every((strip) => !strip.source && !strip.tame),
  );
  await mix.getByTestId('mixer-knobs').click();
  await pause(500);
  await mix.getByTestId('mixer-view-simple').click();
  await pause(600);
  folded = await rack();
  check(
    'the simple view puts them away',
    folded.every((strip) => !strip.source && !strip.tame),
  );
  await mix.getByTestId('mixer-view-full').click();
  await pause(600);
  const back = await rack();
  check(
    'the full view brings them back, the source as chosen',
    back.find((strip) => strip.id === a.id)?.chosen === '1',
  );

  // ── The other theme ────────────────────────────────────────────────────────────────────
  await tameAll(0.45);
  await pause(400);
  for (const [index, value] of [5, 1, 2, 3, 4].entries()) {
    await mix
      .getByTestId(`strip-compressorSource-${made[index + 1].id}`)
      .selectOption(String(value));
  }
  await invoke(win, 'mixer_set_fx', { track: tracks[0].trackId, field: 'compressorOn', value: 1 });
  await pause(400);
  await shoot(a.id, `${TAG}-${first}-set.png`);
  await setTheme(win, other);
  await pause(900);
  await shoot(a.id, `${TAG}-${other}-set.png`);
  const themed = await rack();
  check(
    `in the ${other} theme the strips draw the same, nothing hanging out`,
    themed.every((strip) => !strip.overflow) &&
      themed
        .filter((strip) => strip.kind !== 'master')
        .slice(-TRACKS)
        .every((strip) => strip.source && strip.tame),
  );
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? '\nall green' : `\n${red} red`);
process.exit(red === 0 ? 0 : 1);
