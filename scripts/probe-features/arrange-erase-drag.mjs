// A feature probe (TASK-903): the release app, the real mouse. Four clips on one track, the
// Erase tool, and a drag that goes out and comes back: what the project holds after each
// release, whether an undo step was written, and photographs taken while the button is down.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { firstRun, freshProfile, invoke, pause, poll } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'erase');
const PROFILE = join(OUT, 'profile');
const PORT = 9370;
const TAG = process.argv[2] ?? 'run';
const BAR = 3840;

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'arrange-erase-drag.mjs');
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
  const { arrangement } = await invoke(win, 'arrangement_state');
  // ⚠ The topmost audio track: on screen with the rack docked above.
  const track = arrangement.tracks.find((each) => each.kind === 'audio');
  if (track === undefined) throw new Error('the template has no audio track');

  /** The bars (from zero) that hold a clip on the track. */
  const bars = async () => {
    const clips = await invoke(win, 'arrangement_clips', {
      tracks: [track.id],
      fromTick: 0,
      toTick: 64 * BAR,
    });
    return clips.map((clip) => Math.round(clip.startTick / BAR)).sort((a, b) => a - b);
  };
  const operations = async () => (await invoke(win, 'project_summary')).operations;

  // Four one-bar clips, bars 1 to 4, drawn with the real Draw tool.
  const header = await win.getByTestId(`track-header-${track.id}`).boundingBox();
  const canvas = await win.getByTestId('arrangement-canvas').boundingBox();
  if (header === null || canvas === null) throw new Error('no row');
  const y = header.y + header.height / 2;
  // ⚠ A fresh profile's zoom: 0.05 px a tick, nothing scrolled. The last check (a click on
  // the third clip erases the third) fails loudly if that is ever not so.
  const pxPerTick = 0.05;
  for (let bar = 0; bar < 4; bar += 1) {
    await invoke(win, 'arrangement_edit', {
      edit: { do: 'drawBlankClip', track: track.id, startTick: bar * BAR, lengthTicks: BAR },
    });
  }
  await poll(bars, (now) => now.length === 4, 10_000);
  await pause(600);
  check(
    'four clips on the track, bars 1 to 4',
    (await bars()).join() === '0,1,2,3',
    (await bars()).join(),
  );
  /** The middle of bar `n`, on screen. */
  const mid = (bar) => canvas.x + (bar + 0.5) * BAR * pxPerTick;
  if (mid(3) > canvas.x + canvas.width - 8) throw new Error('bar 4 is off the canvas');

  await win.getByTestId('arrangement-tool-erase').click();
  const before = await operations();

  // ── Out to the fourth clip and all the way back: nothing goes ───────────────────────────
  await win.mouse.move(mid(0), y);
  await win.mouse.down();
  await win.mouse.move(mid(3), y, { steps: 24 });
  await pause(300);
  await win.screenshot({ path: join(OUT, `${TAG}-1-out.png`) });
  await win.mouse.move(mid(1), y, { steps: 16 });
  await pause(300);
  await win.screenshot({ path: join(OUT, `${TAG}-2-back-part-way.png`) });
  await win.mouse.move(mid(0), y, { steps: 12 });
  await pause(300);
  await win.screenshot({ path: join(OUT, `${TAG}-3-back-all-the-way.png`) });
  await win.mouse.up();
  await pause(700);
  check(
    '⛔ out and all the way back: every clip is still there',
    (await bars()).join() === '0,1,2,3',
    (await bars()).join(),
  );
  check(
    '⛔ and nothing was written: no operation, nothing to undo',
    (await operations()) === before,
    `operations ${before} → ${await operations()}`,
  );

  // ── Out to the fourth and back to the second: the first two go, in one step ─────────────
  await win.mouse.move(mid(0), y);
  await win.mouse.down();
  await win.mouse.move(mid(3), y, { steps: 24 });
  await win.mouse.move(mid(1), y, { steps: 16 });
  await win.mouse.up();
  await poll(bars, (now) => now.length !== 4, 5000).catch(() => {});
  await pause(400);
  check(
    '⛔ out and back part of the way: what the span let go stays, the rest goes',
    (await bars()).join() === '2,3',
    (await bars()).join(),
  );
  check(
    '⛔ in ONE operation',
    (await operations()) === before + 1,
    `operations ${before} → ${await operations()}`,
  );
  await win.keyboard.press('Control+z');
  await poll(bars, (now) => now.length === 4, 5000).catch(() => {});
  check(
    '⛔ and one undo brings both back',
    (await bars()).join() === '0,1,2,3',
    (await bars()).join(),
  );

  // ── The right button the same way, back to where it began ───────────────────────────────
  const mark = await operations();
  await win.mouse.move(mid(3), y);
  await win.mouse.down({ button: 'right' });
  await win.mouse.move(mid(0), y, { steps: 24 });
  await win.mouse.move(mid(3), y, { steps: 24 });
  await win.mouse.up({ button: 'right' });
  await pause(700);
  check(
    '⛔ the right button, out and back: nothing goes, nothing written, no menu',
    (await bars()).join() === '0,1,2,3' &&
      (await operations()) === mark &&
      (await win.getByRole('menu').count()) === 0,
    `${(await bars()).join()}; operations ${mark} → ${await operations()}`,
  );

  // ── A press that never left is still the click it was ───────────────────────────────────
  await win.mouse.click(mid(2), y);
  await poll(bars, (now) => now.length !== 4, 5000).catch(() => {});
  check(
    '⛔ a click on a clip still erases that clip',
    (await bars()).join() === '0,1,3',
    (await bars()).join(),
  );
} finally {
  await browser.close().catch(() => {});
  app.kill();
}
console.log(red === 0 ? 'all green' : `${red} red`);
process.exit(red === 0 ? 0 : 1);
