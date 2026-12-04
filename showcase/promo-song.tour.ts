import { type Browser, expect, test } from '@playwright/test';

import { Camera, openApp, openPlugin } from './director';
import { MIDI_MASTER, generateAll, pastFirstRun, pickArtist } from './midimaster';
import {
  addDevice,
  laneAt,
  lightSteps,
  lineOf,
  listenTo,
  newPattern,
  play,
  selectTrack,
  sweepSteps,
  trackOf,
} from './steps';

/**
 * ⛔ **PROMO STORY 1: "From a beat to a song."** (TASK-679B; the owner,
 * 2026-11-14: *"ensure that you create a demo video like Freally MIDI Master
 * just got done doing for Wavelyne"*). A pattern painted in the Pattern Rack,
 * Freally MIDI Master writing the parts inside Wavelyne, and the pattern laid
 * into the arrangement as a song. The beat drops on the frame the hand presses
 * Play with the drums painted — `camera.mark('drop')`.
 *
 * ⚠ MIDI Master's window is its own (a native window of the plugin sandbox):
 * the camera follows the hand into it (`director.onto`) and back, and its first
 * run is cut out of the take (`camera.pause`).
 */
test('promo: from a beat to a song', async () => {
  const { browser, page, director } = await openApp();
  const camera = new Camera(page);
  director.films(camera);
  let plugin: Browser | null = null;
  try {
    // the factory template's two MIDI tracks: Drums, then Keys
    const drums = await trackOf(page, 'midi', 0);
    const keys = await trackOf(page, 'midi', 1);

    await camera.roll();
    await director.card(
      'Freally Wavelyne',
      'From a beat to a song.',
      'One app, from the first hit to the last bar',
      3800,
    );

    await director.caption('Start with a pattern', 'the Pattern Rack, right over the arrangement');
    await newPattern(page, director);
    await director.hold(400);

    await director.caption('Paint the drums', 'press a step, or sweep a whole run', 3600);
    await lightSteps(page, director, drums, [0, 6, 10], await lineOf(page, drums, /kick/i, 0));
    await lightSteps(page, director, drums, [4, 12], await lineOf(page, drums, /snare|clap/i, 1));
    await sweepSteps(page, director, drums, 0, 14, await lineOf(page, drums, /hat/i, 2));
    await director.hold(300);

    // the build: the hand waits on Play while the beat rises
    await director.caption('Hear it loop', 'the pattern, round and round', 2600);
    await listenTo(page, director, 'pattern');
    const playKey = page.getByTestId('transport-play');
    await director.moveTo(playKey);
    await director.hold(1400);
    camera.mark('drop');
    await page.mouse.down();
    await director.hold(90);
    await page.mouse.up();
    await expect(playKey).toHaveAttribute('aria-pressed', 'true');
    await director.hold(1400);
    camera.poster();

    await director.caption('Freally MIDI Master writes the parts', 'built into Wavelyne', 3200);
    await selectTrack(page, director, keys);
    const card = await addDevice(page, director, {
      place: 'plugins',
      search: 'MIDI Master',
      typeId: MIDI_MASTER,
    });
    await director.click(page.getByTestId(`device-open-${card}`));

    // ⚠ Its own window and its own first run: off camera, then the take goes on in it.
    camera.pause();
    const midiMaster = await openPlugin();
    plugin = midiMaster.browser;
    await pastFirstRun(midiMaster.page);
    await director.onto(midiMaster.page);
    await camera.resume();

    await director.caption('Pick an artist', 'their style, on your track', 2800);
    await pickArtist(midiMaster.page, director, 'pierre', /^Pi'erre Bourne/);
    await director.caption(
      'One press. Every part.',
      'drums · 808 · chords · melody · counter',
      2800,
    );
    await generateAll(midiMaster.page, director);
    await director.hold(1600);

    // back in Wavelyne's window
    await director.onto(page);
    await director.caption('Lay it into the song', 'pick the pattern, paint it across', 3400);
    await listenTo(page, director, 'song');
    const entry = page.locator('[data-testid^="arrangement-picker-rack:"]').first();
    await expect(entry, 'the picker lists no pattern of the rack').toBeVisible();
    await director.click(entry);
    await expect(page.getByTestId('arrangement-canvas')).toHaveAttribute('data-tool', 'paint');
    await director.trace([await laneAt(page, drums, 0.04), await laneAt(page, drums, 0.5)], 1500);
    await director.hold(500);

    await director.caption('Arrange it', 'copy a section on, then play it through', 3400);
    await director.press('v', 'V  ·  pointer');
    await director.click(await laneAt(page, drums, 0.08));
    await director.press('Shift+D', 'Shift + D  ·  duplicate after');
    await director.click(page.getByTestId('arrangement-fit'));
    await play(page, director);
    await director.hold(3000);

    camera.mark('end');
    await director.card(
      'Freally Wavelyne',
      'Make the whole song tonight.',
      'Free  ·  No account  ·  No subscription',
      4200,
    );
    await camera.cut('promo-song');
  } finally {
    await plugin?.close();
    await browser.close();
  }
});
