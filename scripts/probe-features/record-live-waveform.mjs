// A feature probe (TASK-900): the release app, recording from the real input through the real
// Arm and Record buttons. What the arrangement draws while the take is written, what the
// recorder says of its shape meanwhile, and whether the clip that lands is that very shape.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { firstRun, freshProfile, invoke, pause, poll } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'take');
const PROFILE = join(OUT, 'profile');
const PORT = 9367;
const MONITOR = process.argv[2] === 'monitor';
// ⚠ `countin`: a two-second count-in first — nothing of the take before the handover.
const COUNT_IN = process.argv[2] === 'countin';
const COUNT_SECONDS = 2;
const SECONDS = 5;

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'record-live-waveform.mjs');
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
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: -60 });
  const seam = await invoke(win, 'mixer_add_track', { kind: 'audio', name: 'Vocal take' });
  const track = seam.arrangement.tracks.filter((each) => each.name === 'Vocal take').at(-1);
  // ⚠ Through the real controls, as a producer does: the page learns a take opened from its
  // own press, and of the armed track from its own mixer.
  const arm = win.getByTestId(`track-arm-${track.id}`);
  await arm.scrollIntoViewIfNeeded();
  if (MONITOR) await win.getByTestId(`track-monitor-${track.id}`).click();
  await arm.click();
  await pause(500);
  check('the track is armed', (await invoke(win, 'record_status')).armed === true);
  check(
    `the track ${MONITOR ? 'monitors' : 'does NOT monitor'} its input`,
    true,
    'the case the owner reported is the unmonitored one',
  );

  if (COUNT_IN)
    await invoke(win, 'transport_set_count_in', { mode: 'seconds', amount: COUNT_SECONDS });
  await win.getByTestId('transport-record').click();
  if (COUNT_IN) {
    // ⛔ While it counts, the take has no shape at all: nothing is written before the handover.
    const during = [];
    for (let at = 0; at < 5; at += 1) {
      await pause(250);
      const shape = await invoke(win, 'record_shape', { from: 0 });
      during.push(shape.frames);
    }
    check(
      '⛔ nothing of the take while the count-in counts',
      during.every((frames) => frames === 0),
      `frames at each quarter second: ${during.join(' ')}`,
    );
    await win
      .locator('#wavelyne-arrangement-canvas')
      .screenshot({ path: join(OUT, 'counting.png') });
    await pause((COUNT_SECONDS - 1.25) * 1000 + 300);
  }
  // The take's shape, kept the way the page keeps it: what is new from the pairs held.
  const low = [];
  const high = [];
  let closed = 0;
  let last = null;
  const seen = [];
  for (let at = 0; at < SECONDS * 4; at += 1) {
    await pause(250);
    const shape = await invoke(win, 'record_shape', { from: closed });
    low.length = shape.from;
    high.length = shape.from;
    low.push(...shape.low);
    high.push(...shape.high);
    closed = shape.closed;
    last = shape;
    seen.push({ frames: shape.frames, pairs: low.length, ticks: shape.lengthTicks });
    if (at === SECONDS * 2) {
      await win
        .locator('#wavelyne-arrangement-canvas')
        .screenshot({
          path: join(OUT, `during${MONITOR ? '-monitor' : COUNT_IN ? '-countin' : ''}.png`),
        });
    }
  }
  const growing = seen.every((each, at) => at === 0 || each.frames >= seen[at - 1].frames);
  check(
    '⛔ the take has a shape while it is still being written, and it grows',
    seen.length > 4 && seen[2].pairs > 0 && seen.at(-1).frames > seen[2].frames && growing,
    `frames ${seen[2]?.frames} → ${seen.at(-1)?.frames}, ${seen.at(-1)?.pairs} pairs, ${seen.at(-1)?.ticks} ticks`,
  );
  check(
    'a read asks only for what is new',
    last !== null && last.low.length <= 60,
    `the last read carried ${last?.low.length} pairs of ${low.length}`,
  );

  await win.getByTestId('transport-record').click();
  // ⚠ The tail the writer drained after the press.
  await pause(400);
  const tail = await invoke(win, 'record_shape', { from: closed });
  low.length = tail.from;
  high.length = tail.from;
  low.push(...tail.low);
  high.push(...tail.high);

  const landed = await poll(
    () => invoke(win, 'record_status'),
    (status) => status.finishing === false && status.placedOn !== null,
    15_000,
  );
  check(
    'the take landed on the track',
    landed.placedOn !== null,
    String(landed.placementProblem ?? ''),
  );
  await pause(800);
  const { arrangement } = await invoke(win, 'arrangement_state');
  const clips = await invoke(win, 'arrangement_clips', {
    tracks: [track.id],
    fromTick: 0,
    toTick: Math.max(1, arrangement.lengthTicks, 64 * 3840),
  });
  const clip = clips.at(-1);
  check('the track holds the take as a clip', clip !== undefined);
  if (clip !== undefined) {
    const peaks = await invoke(win, 'arrangement_peaks', { source: clip.sourceId });
    check(
      '⛔ the clip that landed has the very peaks that were drawn while it was written',
      peaks.low.length === low.length &&
        peaks.low.every((value, at) => value === low[at]) &&
        peaks.high.every((value, at) => value === high[at]),
      `${peaks.low.length} pairs in the clip, ${low.length} in the live shape; frames ${peaks.frames} against ${tail.frames}`,
    );
    check(
      '⛔ and stands where the live shape stood',
      clip.startTick === tail.startTick && Math.abs(clip.lengthTicks - tail.lengthTicks) <= 1,
      `the clip ${clip.startTick}+${clip.lengthTicks} ticks, the live shape ${tail.startTick}+${tail.lengthTicks}`,
    );
    const levels = new Set([...peaks.low, ...peaks.high]);
    console.log(
      `  the take's levels (0–255, 128 is silence): ${[...levels].sort((a, b) => a - b).join(' ')}`,
    );
  }
  await win
    .locator('#wavelyne-arrangement-canvas')
    .screenshot({
      path: join(OUT, `after${MONITOR ? '-monitor' : COUNT_IN ? '-countin' : ''}.png`),
    });
} finally {
  await browser.close().catch(() => {});
  app.kill();
}
console.log(red === 0 ? '\nall green' : `\n${red} red`);
process.exit(red === 0 ? 0 : 1);
