import { expect, test } from '@playwright/test';

import { Camera, openApp } from './director';
import {
  FIGURE,
  addDevice,
  exportFolder,
  instrumentRow,
  lightSteps,
  listenTo,
  newPattern,
  openCard,
  play,
  selectTrack,
  spot,
  themeTo,
  turn,
} from './steps';

/**
 * ⛔ **PROMO STORY 2: "Mix it like a record."** (TASK-679B: *"Wavelyne EQ's
 * sketch and match, Wavelyne Resonance taming a harsh vocal, the Compressor's
 * transfer curve, the Limiter's loudness, the mix exported"*). The beat drops
 * as the hand's pen touches Wavelyne EQ's surface — `camera.mark('drop')`.
 *
 * ▶ Off camera: a voice and a reference, each an instrument on a row of its
 * own with a figure lit, the pattern looping (every face's picture needs sound
 * through it); Wavelyne Resonance, the Compressor and the Limiter already on
 * the voice; an Wavelyne EQ on the reference, so the voice's can match it; an
 * export folder in the scratch profile, so File ▸ Export asks no system dialog.
 * On camera: Wavelyne EQ added to the voice and every face at work.
 */
test('promo: the flagship devices', async () => {
  const { browser, page, director } = await openApp();
  const camera = new Camera(page);
  director.films(camera);
  try {
    await exportFolder(page);
    await newPattern(page, null);
    const reference = await instrumentRow(page, null, { search: 'piano' });
    await lightSteps(page, null, reference, FIGURE);
    await selectTrack(page, null, reference);
    await addDevice(page, null, { place: 'audioEffects', search: 'Wavelyne EQ', typeId: 'eq' });
    // the voice: a choir, the nearest thing to a harsh vocal the factory holds
    const voice = await instrumentRow(page, null, { search: 'choir' });
    await lightSteps(page, null, voice, [0, 2, 4, 8, 10, 12]);
    await selectTrack(page, null, voice);
    const resonance = await addDevice(page, null, {
      place: 'audioEffects',
      search: 'Wavelyne Resonance',
      typeId: 'resonance',
    });
    const compressor = await addDevice(page, null, {
      place: 'audioEffects',
      search: 'Compressor',
      typeId: 'compressor',
    });
    const limiter = await addDevice(page, null, {
      place: 'audioEffects',
      search: 'Limiter',
      typeId: 'limiter',
    });
    await listenTo(page, null, 'pattern');
    await play(page, null);

    await camera.roll();
    await director.card(
      'Freally Wavelyne',
      'Mix it like a record.',
      'Flagship devices, built in',
      3800,
    );

    await director.caption('Wavelyne EQ', 'from the Explorer, onto the vocal', 2800);
    const eq = await addDevice(page, director, {
      place: 'audioEffects',
      search: 'Wavelyne EQ',
      typeId: 'eq',
    });
    await openCard(page, director, eq, 'face-eq');
    await director.caption('Sketch the curve you hear', 'it becomes the bands', 3200);
    await director.click(page.getByTestId('eq-mode-sketch'));
    const surface = page.getByTestId('eq-surface');
    const shape = [
      [0.06, 0.62],
      [0.2, 0.5],
      [0.34, 0.34],
      [0.5, 0.52],
      [0.66, 0.66],
      [0.8, 0.44],
      [0.94, 0.5],
    ] as const;
    const points = await Promise.all(shape.map(([sx, sy]) => spot(surface, sx, sy)));
    const [pen] = points;
    if (pen) await director.moveTo(pen);
    await director.hold(1300);
    camera.mark('drop');
    await director.trace(points, 1500);
    await expect(page.getByTestId('eq-curve')).toBeVisible();
    await director.hold(900);
    camera.poster();

    await director.caption('Match another track', 'its tone, learned while it plays', 3200);
    // ⚠ The reference's EQ, the list's last entry (the first is no reference at all).
    await director.click(page.getByTestId('eq-compare-with'));
    await director.click(
      page.locator('[data-testid="eq-compare-with-list"] [role="option"]').last(),
    );
    await director.click(page.getByTestId('eq-match'));
    const said =
      (await page
        .getByTestId('eq-said')
        .textContent()
        .catch(() => '')) ?? '';
    if (/play/i.test(said)) throw new Error(`Wavelyne EQ refused the match: ${said}`);
    await director.hold(1200);

    await director.caption('Wavelyne Resonance', 'finds the harsh ones, and tames them', 3400);
    const res = await openCard(page, director, resonance, 'face-resonance');
    await turn(director, page.getByTestId('resonance-amount'), 90);
    await director.point(res.getByTestId('resonance-cut'), 1400);

    await director.caption('The Compressor', 'its curve moves as you turn it', 3400);
    await openCard(page, director, compressor, 'face-compressor');
    await turn(director, page.getByTestId('compressor-threshold'), -70);
    await turn(director, page.getByTestId('compressor-ratio'), 60);
    await director.point(page.getByTestId('compressor-dot'), 1000);

    await director.caption('In the light, too', 'every face, in both themes', 2600);
    await themeTo(page, director, 'light');

    await director.caption('The Limiter', 'loud, and measured while it plays', 3400);
    await openCard(page, director, limiter, 'face-limiter');
    await turn(director, page.getByTestId('limiter-gain'), 80);
    await director.point(page.getByTestId('limiter-loudness'), 1000);
    await director.point(page.getByTestId('limiter-integrated'), 1000);

    await director.caption(
      'The mix, exported',
      'the master, its stems and its MIDI, in one press',
      3400,
    );
    await director.click(page.getByTestId('file-menu-button'));
    await director.click(page.getByTestId('menu-export-companion'));
    const done = page.getByTestId('export-companion-done');
    await expect(done, 'the export never finished').toBeVisible({ timeout: 90_000 });
    await director.point(done, 1400);

    camera.mark('end');
    await director.card(
      'Freally Wavelyne',
      'Every device a flagship.',
      'Free  ·  No account  ·  No subscription',
      4200,
    );
    await camera.cut('promo-devices');
  } finally {
    await browser.close();
  }
});
