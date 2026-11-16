// A feature probe (TASK-679C, the owner's note on the look's samples: *an instrument card with
// no picture leaves its body empty — instruments need a picture too*): on the release app, a
// stock instrument's rack card draws the note it plays, from the engine. That the engine answers
// the note (`note_view`: 96 bins, the note played, its span); that the card draws it (a shape,
// its span in the corner) in the instrument family's accent; that a control turned on the card
// redraws it from a new answer; that an instrument that sounds nothing (a sampler holding no
// file) says so and draws no shape; that an effect is not asked for a note.
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass at the phase's end). Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import {
  firstRun,
  freshProfile,
  invoke,
  poll,
  selectTrack,
  shows,
  windowOf,
} from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(
  process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features',
  'instrument-picture',
);
const PROFILE = join(OUT, 'profile');
const PORT = 9380;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-instrument-picture.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** A track of `kind` named `name` with stock device `type` on it. Answers `{ track, device }`. */
async function trackWith(win, kind, name, type) {
  const seam = await invoke(win, 'mixer_add_track', { kind, name });
  const made = seam.arrangement.tracks.filter((each) => each.name === name).at(-1);
  if (made === undefined) throw new Error(`no ${name} track was made`);
  const before = new Set(
    (await invoke(win, 'device_rack', { track: made.id })).cards.map((card) => card.id),
  );
  await invoke(win, 'device_add', { track: made.id, uid: type, at: before.size });
  const rack = await poll(
    () => invoke(win, 'device_rack', { track: made.id }),
    (view) => view.cards.some((card) => !before.has(card.id)),
    30_000,
  );
  const card = rack.cards.find((each) => !before.has(each.id));
  if (card === undefined) throw new Error(`${type} did not land`);
  return { track: made.id, device: card.id, card };
}

/** Wherever the Editor is: its own window, or docked in the main one. */
async function editorPage(win) {
  const find = async () => {
    const own = await windowOf(win, 'editor');
    if (own !== null) return own.page;
    const docked = win.getByTestId('region-editor');
    return (await docked.count()) > 0 && (await docked.first().isVisible()) ? win : null;
  };
  const already = await find();
  if (already !== null) return already;
  for (let press = 0; press < 3; press += 1) {
    await win
      .getByTestId('panel-button-editor')
      .click({ timeout: 10_000 })
      .catch(() => {});
    const page = await poll(find, (each) => each !== null, press === 0 ? 25_000 : 12_000);
    if (page !== null) return page;
  }
  return null;
}

/** The rack of `track` shown, and `device`'s card on it. Answers the page, or `null`. */
async function cardShown(win, track, device) {
  await selectTrack(win, track).catch(() => false);
  const page = await editorPage(win);
  if (page === null) return null;
  const tab = page.getByTestId('editor-tab-rack');
  if (await shows(tab, 'visible', 10_000)) await tab.click({ timeout: 10_000 }).catch(() => {});
  return (await shows(page.getByTestId(`device-card-${device}`), 'visible', 15_000)) ? page : null;
}

/** The card's drawn line, as the page holds it: the note's shape. */
const shapeOf = (page, device) =>
  page
    .getByTestId(`device-picture-${device}-whole`)
    .locator('.wavelyne-look-band-line')
    .getAttribute('d', { timeout: 10_000 })
    .catch(() => null);

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);

  // ── An instrument that sounds: the engine answers its note, and the card draws it ──────
  const synth = await trackWith(win, 'midi', 'Synth', 'modelled_synth');
  const note = await invoke(win, 'note_view', { track: synth.track, device: synth.device });
  check('the engine answers the instrument’s note', note !== null && note.whole.length === 96);
  check(
    '…the note it was played, how long it was held and how long is drawn',
    note !== null && note.note > 0 && note.heldS > 0 && note.spanS > 0,
    JSON.stringify({ note: note?.note, heldS: note?.heldS, spanS: note?.spanS }),
  );
  check(
    '…its loudest bin at 0 dB and none above it',
    note !== null && note.whole.includes(0) && note.whole.every((db) => db <= 0),
  );
  let page = await cardShown(win, synth.track, synth.device);
  check('the instrument’s card is on the rack', page !== null);
  if (page === null) throw new Error('no card to read');
  const picture = page.getByTestId(`device-picture-${synth.device}`);
  check('the card draws a picture', await shows(picture, 'visible', 15_000));
  check(
    '…in the instrument family’s accent',
    (await picture.getAttribute('data-family')) === 'instrument',
  );
  const first = await poll(
    () => shapeOf(page, synth.device),
    (d) => d !== null && d.length > 40,
    15_000,
  );
  check('…the note’s shape, drawn', first !== null && first.length > 40, `${first?.length ?? 0}`);
  const span = await picture.locator('.wavelyne-look-span-text').textContent();
  check('…and the time it covers', span !== null && /\d/.test(span), String(span));

  // ── A control turned on the card: the picture is asked again and redrawn ────────────────
  const knob = synth.card.knobs[0]?.param.id;
  if (knob === undefined) {
    check('the instrument’s card carries a knob to turn', false);
  } else {
    const control = page.getByTestId(`device-knob-${synth.device}-${knob}`);
    await control.focus();
    for (let press = 0; press < 12; press += 1) await page.keyboard.press('ArrowUp');
    const after = await invoke(win, 'note_view', { track: synth.track, device: synth.device });
    const moved = JSON.stringify(after?.whole) !== JSON.stringify(note?.whole);
    // ⚠ A knob that does not shape the note (a tuning, a pan) leaves the picture as it was:
    // then the card must be unchanged too. Either way the card shows what the engine says.
    const redrawn = await poll(
      () => shapeOf(page, synth.device),
      (d) => (moved ? d !== first : d === first),
      15_000,
    );
    check(
      `a card knob turned (${knob}): the card shows the engine’s new answer`,
      moved ? redrawn !== first : redrawn === first,
      moved ? 'the note changed' : 'the note did not change',
    );
  }

  // ── An instrument that sounds nothing says so ───────────────────────────────────────────
  const empty = await trackWith(win, 'midi', 'Empty', 'sampler');
  const silent = await invoke(win, 'note_view', { track: empty.track, device: empty.device });
  check('a sampler holding no file answers no bins', silent !== null && silent.whole.length === 0);
  page = await cardShown(win, empty.track, empty.device);
  if (page === null) {
    check('the sampler’s card is on the rack', false);
  } else {
    const quiet = page.getByTestId(`device-picture-${empty.device}`);
    check('…its card says so in words', await shows(quiet, 'visible', 15_000));
    check('…and draws no shape', (await quiet.locator('path').count()) === 0);
    const words = (await quiet.textContent()) ?? '';
    check('…the words are not the waiting line', words.trim() !== '' && !/Waiting/.test(words));
  }

  // ── An effect is no instrument ──────────────────────────────────────────────────────────
  const effect = await trackWith(win, 'audio', 'Voice', 'eq');
  const none = await invoke(win, 'note_view', { track: effect.track, device: effect.device });
  check('an effect is answered no note', none === null, JSON.stringify(none)?.slice(0, 60));
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
