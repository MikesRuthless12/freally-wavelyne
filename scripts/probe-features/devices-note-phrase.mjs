// A feature probe (TASK-679L; the owner, 2026-11-16: "ensure that you do the rest of the fleet's
// app faces and UI cards, all of them, not just a few of them"): on the release app, a stock
// note device's card and face draw what it does to a played phrase, from the engine.
//
// - every note device on the roster answers `phrase_view` (the phrase in, the notes out);
// - an arpeggiator's answer is a run made of the held chord, a scale's moves the off-scale
//   notes, a velocity shaper's keeps every note where it was;
// - its card draws the picture (the notes in and out), and its face draws it large, with the
//   ruler in bars and beats;
// - a control turned on the face: the engine answers another phrase, and the picture redraws;
// - a note device is sent no hit, no shape and no note.
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass at the phase's end). Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { addDevice, addTrack, cardShown, panelOpened } from '../lib/probe-rack.mjs';
import { firstRun, freshProfile, invoke, poll, shows } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'note-phrase');
const PROFILE = join(OUT, 'profile');
const PORT = 9385;
const TAG = process.argv[2] ?? 'run';

/** The note devices the roster declares (`look/roster.json`'s `picture: "phrase"`). */
const NOTE_DEVICES = [
  'arpeggiator',
  'chord_builder',
  'scale',
  'velocity',
  'note_length',
  'randomizer',
  'note_echo',
  'humanizer',
  'voice_leading',
  'range_avoid',
  'fill_builder',
  'groove_extract',
  'strummer',
  'auto_comp',
  'phrase_mutate',
  'mpe_shaper',
  'groove',
  'chord_trigger',
  'glide',
];

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'devices-note-phrase.mjs');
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
try {
  await firstRun(win, 120_000);
  const track = await addTrack(win, 'midi', 'Phrases');
  const ask = (command, device) => invoke(win, command, { track, device });

  // ── Every note device answers its phrase ────────────────────────────────────────────────
  const cards = {};
  for (const type of NOTE_DEVICES) {
    const card = await addDevice(win, track, type, 0);
    cards[type] = card;
    const view = await ask('phrase_view', card.id);
    check(
      `${type}: the engine answers the phrase it was played`,
      view !== null && view.played.length === 7 && view.spanBeats > 0,
      JSON.stringify({ played: view?.played?.length, answered: view?.answered?.length }),
    );
    for (const command of ['time_view', 'shape_view', 'note_view']) {
      const none = await ask(command, card.id).catch(() => null);
      check(`${type}: …and is sent no ${command}`, none === null || none?.drawn === false);
    }
  }

  // ── What each kind does, from the engine ─────────────────────────────────────────────────
  {
    const arp = await ask('phrase_view', cards.arpeggiator.id);
    const run = arp.answered.filter((note) => note.atBeats < 1.9);
    check(
      'an arpeggiator makes a run of the held chord',
      run.length > 3 && run.every((note) => [60, 64, 67].includes(note.note)),
      `${String(run.length)} notes: ${run.map((note) => note.note).join(' ')}`,
    );
    const scale = await ask('phrase_view', cards.scale.id);
    check(
      'a scale moves the F♯ that went in',
      scale.played.some((note) => note.note === 66) &&
        !scale.answered.some((note) => note.note === 66),
      scale.answered.map((note) => note.note).join(' '),
    );
    const velocity = await ask('phrase_view', cards.velocity.id);
    check(
      'a velocity shaper keeps every note where it was',
      velocity.answered.length === velocity.played.length,
    );
  }

  // ── Its card and its face ────────────────────────────────────────────────────────────────
  {
    const card = cards.arpeggiator;
    const page = await cardShown(win, track, card.id);
    check('the arpeggiator’s card is on the rack', page !== null);
    if (page !== null) {
      const picture = page.getByTestId(`device-picture-${card.id}`);
      check('…its card draws a picture', await shows(picture, 'visible', 15_000));
      const bars = await poll(
        () => picture.locator('[data-part="out"] rect').count(),
        (count) => count > 3,
        15_000,
      );
      check('…the notes it sends on, drawn', bars > 3, String(bars));
      check(
        '…and the phrase that went in',
        (await picture.locator('[data-part="in"] rect').count()) === 7,
      );
      const opened = await panelOpened(page, card.id, 'arpeggiator');
      check('its panel opens', opened);
      if (!opened) {
        await page.screenshot({ path: join(OUT, 'panel-not-open.png') }).catch(() => {});
      }
      const face = page.getByTestId('arpeggiator-picture');
      check('…its face draws the picture large', await shows(face, 'visible', 15_000));
      const ruler = await face
        .getByTestId('arpeggiator-picture-ruler')
        .locator('text')
        .allTextContents()
        .catch(() => []);
      check('…with the ruler in bars and beats', ruler[0] === '1.1', ruler.join(' '));

      // ── A control turned: another phrase, redrawn ──
      const before = await ask('phrase_view', card.id);
      const first = await face.locator('[data-part="out"]').innerHTML();
      const knob = page.getByTestId('param-rate');
      if ((await knob.count()) > 0) {
        await knob.first().focus();
        // ⚠ The rate is a choice of note values, drawn as the kit's dropdown: ArrowDown opens it
        // and moves through it, and only Enter chooses (found by the release pass of 2026-11-17).
        const popup = await knob.first().getAttribute('aria-haspopup');
        for (let press = 0; press < 3; press += 1) await page.keyboard.press('ArrowDown');
        if (popup !== null) await page.keyboard.press('Enter');
        const after = await poll(
          () => ask('phrase_view', card.id),
          (view) => JSON.stringify(view?.answered) !== JSON.stringify(before?.answered),
          10_000,
        );
        check(
          'its rate turned: the engine answers another run',
          JSON.stringify(after?.answered) !== JSON.stringify(before?.answered),
        );
        const redrawn = await poll(
          () => face.locator('[data-part="out"]').innerHTML(),
          (html) => html !== first,
          10_000,
        );
        check('…and the face redraws it', redrawn !== first);
      } else {
        check('the arpeggiator’s face has its rate', false, 'no param-rate');
      }
    }
  }
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
