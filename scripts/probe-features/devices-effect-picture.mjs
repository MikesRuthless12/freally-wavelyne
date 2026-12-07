// A feature probe (TASK-679C and TASK-990, the owner, 2026-11-16: *"now can you have the rest of
// my stock plugins look that good? and can you create the face and UI cards of all of them"*):
// on the release app, every stock audio effect's rack card draws its own picture, from the
// engine. One device of each kind the one rule knows:
//
// - one that declares a curve (Wavelyne Filter): the engine answers it (`shape_view`: drawn,
//   256 points) and the card draws it, redrawn when a control moves;
// - one that declares a transfer (Wavelyne Drive) and one its levels (Wavelyne Compressor);
// - one whose declared picture has nothing to draw (Wavelyne Ducker, whose levels need a key):
//   the engine says so, and its card draws its answer to a hit instead;
// - one whose answer to a hit is over in a blink (Wavelyne Phaser): the engine calls it a
//   `response`, and the card draws its spectrum, never one spike on a time line;
// - one that rings on (Wavelyne Spring: a `tail`) and one that repeats (Wavelyne Tape Echo:
//   `echoes`);
// - and an instrument is sent no hit.
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass at the phase's end). Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { addDevice, addTrack, cardShown, trackWith } from '../lib/probe-rack.mjs';
import { firstRun, freshProfile, invoke, poll, shows } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(
  process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features',
  'effect-picture',
);
const PROFILE = join(OUT, 'profile');
const PORT = 9381;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-effect-picture.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** The lit line of the card's drawing `part` (`curve`, `transfer`, `levels`, `tail`). */
const lineOf = (page, device, part) =>
  page
    .getByTestId(`device-picture-${device}-${part}`)
    .locator('.wavelyne-look-band-line')
    .first()
    .getAttribute('d', { timeout: 10_000 })
    .catch(() => null);

/** How far a response's levels reach, dB: a flat line is 0. */
const reachOf = (points) => {
  const levels = points.map((point) => point.db);
  return levels.length === 0 ? 0 : Math.max(...levels) - Math.min(...levels);
};

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);
  const track = await addTrack(win, 'audio', 'Voice');
  const ask = (command, device) => invoke(win, command, { track, device });

  // ── The pictures an effect declares: a curve, a transfer, its levels ────────────────────
  const declared = [
    { type: 'filter', part: 'curve', family: 'tone', list: 'curve', least: 200 },
    { type: 'drive', part: 'transfer', family: 'colour', list: 'transfer', least: 16 },
    { type: 'compressor', part: 'levels', family: 'dynamics', list: 'levels', least: 4 },
  ];
  const cards = {};
  for (const each of declared) cards[each.type] = await addDevice(win, track, each.type);
  for (const each of declared) {
    const device = cards[each.type].id;
    const shape = await ask('shape_view', device);
    check(
      `${each.type}: the engine answers the picture it declares`,
      shape !== null && shape.drawn === true && shape[each.list].length > each.least,
      JSON.stringify({ drawn: shape?.drawn, points: shape?.[each.list]?.length }),
    );
    const page = await cardShown(win, track, device);
    check(`${each.type}: its card is on the rack`, page !== null);
    if (page === null) continue;
    const picture = page.getByTestId(`device-picture-${device}`);
    check(`${each.type}: the card draws a picture`, await shows(picture, 'visible', 15_000));
    check(
      `${each.type}: …in its family’s accent`,
      (await picture.getAttribute('data-family')) === each.family,
      String(await picture.getAttribute('data-family')),
    );
    const line = await poll(
      () => lineOf(page, device, each.part),
      (d) => d !== null && d.length > 40,
      15_000,
    );
    check(`${each.type}: …its ${each.part}, drawn`, line !== null && line.length > 40);
  }

  // ── A control turned on the card: the picture is asked again and redrawn ────────────────
  {
    const card = cards.filter;
    const page = await cardShown(win, track, card.id);
    const knob = card.knobs.find(({ param }) => param.id === 'cutoff') ?? card.knobs[0];
    if (page === null || knob === undefined) {
      check('the filter’s card carries a knob to turn', false);
    } else {
      const first = await lineOf(page, card.id, 'curve');
      const before = await ask('shape_view', card.id);
      const control = page.getByTestId(`device-knob-${card.id}-${knob.param.id}`);
      await control.focus();
      for (let press = 0; press < 12; press += 1) await page.keyboard.press('ArrowDown');
      const after = await ask('shape_view', card.id);
      check(
        `a card knob turned (${knob.param.id}): the engine answers another curve`,
        JSON.stringify(after?.curve) !== JSON.stringify(before?.curve),
      );
      const redrawn = await poll(
        () => lineOf(page, card.id, 'curve'),
        (d) => d !== first,
        15_000,
      );
      check('…and the card redraws it', redrawn !== null && redrawn !== first);
    }
  }

  // ── A declared picture with nothing to draw: the device's hit instead ───────────────────
  {
    const card = await addDevice(win, track, 'ducker');
    const shape = await ask('shape_view', card.id);
    check(
      'the ducker’s levels need a key: the engine says its picture has nothing to draw',
      shape !== null && shape.drawn === false && shape.levels.length === 0,
    );
    const hit = await ask('time_view', card.id);
    check('…and answers its hit', hit !== null && hit.spanS > 0, JSON.stringify(hit?.kind));
    const page = await cardShown(win, track, card.id);
    const picture = page?.getByTestId(`device-picture-${card.id}`);
    check(
      '…which its card draws, never an empty body',
      page !== null && (await shows(picture, 'visible', 15_000)),
    );
    if (page !== null) {
      check(
        '…as a drawing, not the waiting line',
        (await poll(
          () => picture.locator('path').count(),
          (count) => count > 0,
          15_000,
        )) > 0,
      );
    }
  }

  // ── An answer over in a blink is drawn by its spectrum ──────────────────────────────────
  {
    const card = await addDevice(win, track, 'phaser');
    const hit = await ask('time_view', card.id);
    check(
      'a phaser’s answer to a hit is over in a blink: the engine calls it a response',
      hit !== null && hit.kind === 'response' && hit.response.length > 200,
      JSON.stringify({ kind: hit?.kind, ringsS: hit?.ringsS, points: hit?.response?.length }),
    );
    check(
      '…and its notches are in it: the spectrum is no flat line',
      hit !== null && reachOf(hit.response) > 3,
      `${reachOf(hit?.response ?? []).toFixed(1)} dB`,
    );
    const page = await cardShown(win, track, card.id);
    if (page === null) {
      check('the phaser’s card is on the rack', false);
    } else {
      const line = await poll(
        () => lineOf(page, card.id, 'curve'),
        (d) => d !== null && d.length > 40,
        15_000,
      );
      check('…drawn on its card as a curve over frequency', line !== null && line.length > 40);
      check(
        '…never as a spike on a time line',
        (await page.getByTestId(`device-picture-${card.id}-tail`).count()) === 0,
      );
    }
  }

  // ── One that rings on, one that repeats ─────────────────────────────────────────────────
  for (const each of [
    { type: 'spring', kind: 'tail', part: 'tail' },
    { type: 'tape_echo', kind: 'echoes', part: 'echoes' },
  ]) {
    const card = await addDevice(win, track, each.type);
    const hit = await ask('time_view', card.id);
    check(
      `${each.type}: the engine calls its answer ${each.kind}`,
      hit !== null && hit.kind === each.kind,
      JSON.stringify({ kind: hit?.kind, ringsS: hit?.ringsS, echoes: hit?.echoes?.length }),
    );
    const page = await cardShown(win, track, card.id);
    check(
      `${each.type}: …and its card draws it so`,
      page !== null &&
        (await shows(
          page.getByTestId(`device-picture-${card.id}-${each.part}`),
          'visible',
          15_000,
        )),
    );
  }

  // ── An instrument is no effect ──────────────────────────────────────────────────────────
  const synth = await trackWith(win, 'midi', 'Synth', 'modelled_synth');
  const none = await invoke(win, 'time_view', { track: synth.track, device: synth.device });
  check('an instrument is sent no hit', none === null, JSON.stringify(none)?.slice(0, 60));
  const shapeless = await invoke(win, 'shape_view', { track: synth.track, device: synth.device });
  check(
    '…and its declared picture is not its card’s (its card draws its note)',
    shapeless !== null && shapeless.drawn === false,
  );
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
