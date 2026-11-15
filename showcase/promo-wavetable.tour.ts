import { type Locator, expect, test } from '@playwright/test';

import { Camera, openApp } from './director';
import {
  FIGURE,
  addDevice,
  cardsOf,
  instrumentRow,
  lightSteps,
  listenTo,
  newPattern,
  openCard,
  play,
  selectTrack,
  spot,
  turn,
} from './steps';

/**
 * ⛔ **PROMO STORY 3: "Wavelyne Wavetable."** (TASK-679B: *"a table drawn and
 * morphed in its editor, the 3-D view, modulation dragged onto a knob, the
 * Shaper's curves in time, Echo Reverb's freeze"*). The beat drops as the
 * hand's pen touches the editor's pad — `camera.mark('drop')`.
 *
 * ▶ Off camera: Wavelyne Wavetable on a row of its own with a figure lit and
 * the pattern looping (the lit frame follows the voice), Wavelyne Shaper and
 * Wavelyne Echo Reverb after it, its face open.
 *
 * ⚠ **Two faces this story needs were not built when it was written**
 * (2026-11-14): Wavelyne Shaper's (TASK-654; its curves drawn in time) and
 * Wavelyne Echo Reverb's. Shaper's part waits on `face-shaper`, and fails
 * there, naming it, until that face is merged; Echo Reverb's freeze is its
 * panel's own `param-freeze` until its face replaces it. Settle both ids at
 * the closeout's rehearsal.
 */

/** Points across the editor's pad: `y(t)` from −1 (foot) to 1 (top), t from 0 to 1. */
async function stroke(pad: Locator, y: (t: number) => number, count = 14) {
  return Promise.all(
    Array.from({ length: count + 1 }, (_, i) => {
      const t = i / count;
      // the pad reads x across its whole width; the ends are kept a hair inside
      return spot(pad, 0.005 + 0.99 * t, 0.5 - 0.5 * Math.max(-0.96, Math.min(0.96, y(t))));
    }),
  );
}

test('promo: Wavelyne Wavetable', async () => {
  const { browser, page, director } = await openApp();
  const camera = new Camera(page);
  director.films(camera);
  try {
    await newPattern(page, null);
    const track = await instrumentRow(page, null, { search: 'Wavetable', typeId: 'wavetable' });
    await lightSteps(page, null, track, FIGURE);
    await selectTrack(page, null, track);
    const [synth] = await cardsOf(page);
    if (synth === undefined) throw new Error('Wavelyne Wavetable put no card in the rack');
    const shaper = await addDevice(page, null, {
      place: 'audioEffects',
      search: 'Wavelyne Shaper',
      typeId: 'shaper',
    });
    const echo = await addDevice(page, null, {
      place: 'audioEffects',
      search: 'Echo Reverb',
      typeId: 'echo_reverb',
    });
    await listenTo(page, null, 'pattern');
    await play(page, null);
    await openCard(page, null, synth, 'face-wavetable');

    await camera.roll();
    await director.card(
      'Freally Wavelyne',
      'Wavelyne Wavetable.',
      'Draw it. Morph it. Move it.',
      3800,
    );

    await director.caption('Draw a table', 'right in its own editor', 3000);
    await director.click(page.getByTestId('wt-osc1-edit'));
    await expect(page.getByTestId('wt-editor-1')).toBeVisible();
    const pad = page.locator('svg[data-testid="wt-editor-pad"]');
    const first = await stroke(pad, (t) => Math.sin(2 * Math.PI * t) * (1 - 0.35 * t));
    const [pen] = first;
    if (pen) await director.moveTo(pen);
    await director.hold(1300);
    camera.mark('drop');
    await director.trace(first, 1600);
    await director.hold(500);
    camera.poster();

    await director.caption('A second frame', 'then morph from one to the other', 3200);
    await director.click(page.getByTestId('wt-editor-insert'));
    await director.trace(await stroke(pad, (t) => (t < 0.5 ? 0.85 : -0.85) * (1 - t * 0.3)), 1400);
    await director.click(page.getByTestId('wt-editor-tools-morph'));
    await director.click(page.getByTestId('wt-editor-spread'));
    // ⚠ The Morph panel shares its test id with its Fill key: the key, inside the tool.
    await director.click(page.locator('#wt-editor-1-tool button[data-testid="wt-editor-morph"]'));
    await director.click(page.getByTestId('wt-editor-frame-32'));
    await director.hold(700);

    await director.caption('Use it', 'one press, and the oscillator plays it', 2600);
    await director.click(page.getByTestId('wt-editor-use'));
    await expect(page.getByTestId('wt-editor-kept')).toBeVisible({ timeout: 15_000 });
    await director.hold(500);
    await director.click(page.getByTestId('wt-editor-close'));
    await expect(page.getByTestId('wt-view-1-stack')).toBeVisible({ timeout: 15_000 });

    await director.caption('Every frame, in 3-D', 'the lit one is the one you hear', 3400);
    await director.point(page.getByTestId('wt-view-1-stack'), 900);
    await turn(director, page.getByTestId('wt-param-osc1_position'), 120, 1400);
    await director.hold(600);

    await director.caption('Drag modulation onto any knob', 'LFO 1, onto the position', 3400);
    const lfo = await spot(page.getByTestId('wt-source-8'));
    const position = await spot(page.locator('.wavelyne-wt-knob[data-wt-dest="12"]'));
    await director.trace(
      [lfo, { x: (lfo.x + position.x) / 2, y: Math.min(lfo.y, position.y) - 40 }, position],
      1500,
    );
    await expect(page.locator('[data-testid^="wt-ring-12"]').first()).toBeVisible();
    await director.hold(2200);

    await director.caption('Wavelyne Shaper', 'its curves, played in time', 3000);
    const shaperFace = await openCard(page, director, shaper, 'face-shaper');
    await director.point(shaperFace, 2200);

    await director.caption('Echo Reverb', 'freeze the tail, and play over it', 3000);
    const echoPanel = await openCard(page, director, echo, 'device-panel-echo_reverb');
    await director.click(echoPanel.getByTestId('param-freeze'));
    await director.hold(2400);

    camera.mark('end');
    await director.card(
      'Freally Wavelyne',
      'Draw the sound you hear.',
      'Free  ·  No account  ·  No subscription',
      4200,
    );
    await camera.cut('promo-wavetable');
  } finally {
    await browser.close();
  }
});
