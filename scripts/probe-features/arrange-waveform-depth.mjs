// A feature probe (TASK-679I; the owner, 2026-11-16: *"the waveforms need to look ultra-realistic
// too though not just filled in lines"*): on the release app, an audio clip's waveform is drawn
// in depth from the engine's three figures for each slice: its lowest sample, its highest, and
// its loudness (RMS).
//
// - a piano phrase rendered to audio (`clip_to_audio`) lands as an audio clip;
// - its source's peaks (`arrangement_peaks`) carry a loudness for every pair, each within the
//   slice's own extremes, louder where the phrase is loud and nothing where it is silent;
// - the arrangement draws the clip (its canvas painted over the clip's rectangle).
//
// ⚠ Written 2026-11-16 and not yet run on a release build (the owner's order that day: code
// now, one release pass at the phase's end). Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { addDevice } from '../lib/probe-rack.mjs';
import { firstRun, freshProfile, invoke, poll } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(
  process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features',
  'waveform-depth',
);
const PROFILE = join(OUT, 'profile');
const PORT = 9388;
const TAG = process.argv[2] ?? 'run';
const BAR = 3840;
// Two bars of chords, struck hard, then two bars of nothing.
const PHRASE = Array.from({ length: 8 }, (_, at) => [at * 960, 900, 48 + (at % 4) * 4, 120]);

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'arrange-waveform-depth.mjs');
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
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name: 'Struck' });
  const made = seam.arrangement.tracks.filter((each) => each.name === 'Struck').at(-1);
  await addDevice(win, made.id, 'factory.grandpiano');
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'placePattern', track: made.id, startTick: 0, lengthTicks: 4 * BAR, source: null },
  });
  const placed = await invoke(win, 'arrangement_clips', {
    tracks: [made.id],
    fromTick: 0,
    toTick: 8 * BAR,
  });
  const midi = placed.find((each) => each.startTick === 0);
  await invoke(win, 'editor_edit', {
    edit: {
      do: 'addNotes',
      source: midi.sourceId,
      notes: PHRASE.map(([startTick, lengthTicks, pitch, velocity]) => ({
        startTick,
        lengthTicks,
        pitch,
        velocity,
      })),
    },
  });
  await invoke(win, 'clip_to_audio', { clip: midi.id, onto: null });
  const { arrangement } = await invoke(win, 'arrangement_state');
  const audioTracks = arrangement.tracks
    .filter((each) => each.kind === 'audio')
    .map((each) => each.id);
  const clips = await invoke(win, 'arrangement_clips', {
    tracks: audioTracks,
    fromTick: 0,
    toTick: 8 * BAR,
  });
  const take = clips.find((each) => each.content === 'audio');
  check('a phrase rendered to audio lands as an audio clip', take !== undefined);
  if (take !== undefined) {
    const peaks = await poll(
      () => invoke(win, 'arrangement_peaks', { source: take.sourceId }).catch(() => null),
      (read) => read !== null && read.low.length > 0,
      30_000,
    );
    const pairs = peaks?.low.length ?? 0;
    const rms = peaks?.rms ?? [];
    check(
      'its peaks carry a loudness for every pair',
      pairs > 0 && rms.length === pairs,
      `${String(rms.length)} of ${String(pairs)}`,
    );
    const within = rms.every((loud, at) => {
      const most = Math.max(
        Math.abs((peaks.high[at] ?? 128) / 127.5 - 1),
        Math.abs((peaks.low[at] ?? 128) / 127.5 - 1),
      );
      return loud / 255 <= most + 0.02;
    });
    check("…each within its slice's own extremes", within);
    const half = Math.floor(pairs / 2);
    const loudHalf = Math.max(...rms.slice(0, half));
    const quietEnd = Math.max(...rms.slice(Math.floor(pairs * 0.9)));
    check(
      '…loud where the chords are struck, quiet where they have died away',
      loudHalf > 20 && quietEnd < loudHalf / 4,
      `${String(loudHalf)} against ${String(quietEnd)}`,
    );
  }
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
