// A feature probe (TASK-901): the release app, its real keys. A pattern added in the Pattern
// Rack, or pressed in its list, and then the Draw and Paint tools pressed on a track's row.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { firstRun, freshProfile, invoke, openPanel, pause, poll } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'pick');
const PROFILE = join(OUT, 'profile');
const PORT = 9368;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'arrange-paint-picked-pattern.mjs');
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

/** The clips on `track`, each with the pattern it is a copy of (by the picker's own list). */
async function clipsOn(track) {
  const { arrangement } = await invoke(win, 'arrangement_state');
  const clips = await invoke(win, 'arrangement_clips', {
    tracks: [track],
    fromTick: 0,
    toTick: Math.max(1, arrangement.lengthTicks, 256 * 3840),
  });
  const palette = await invoke(win, 'arrangement_palette');
  return clips.map((clip) => ({
    start: clip.startTick,
    of: palette.items.find((item) => item.sources.includes(clip.sourceId))?.name ?? '?',
  }));
}

/** A press and release on `track`'s row, `dx` px into the canvas. */
async function pressRow(track, dx) {
  const header = await win.getByTestId(`track-header-${track}`).boundingBox();
  const canvas = await win.getByTestId('arrangement-canvas').boundingBox();
  if (header === null || canvas === null) throw new Error('no row to press');
  const at = { x: canvas.x + dx, y: header.y + header.height / 2 };
  // ⚠ A press that would miss the canvas proves nothing either way.
  if (
    at.x > canvas.x + canvas.width - 4 ||
    at.y < canvas.y ||
    at.y > canvas.y + canvas.height - 4
  ) {
    throw new Error(`the press at ${dx} on ${track} is off the canvas ${JSON.stringify(canvas)}`);
  }
  await win.mouse.click(at.x, at.y);
  await pause(500);
}

const tool = (name) => win.getByTestId(`arrangement-tool-${name}`).click();
const problem = async () =>
  (await win.getByTestId('arrangement-problem').count()) > 0
    ? (await win.getByTestId('arrangement-problem').innerText()).trim()
    : '';
const rackNow = (page = win) => invoke(page, 'pattern_rack', { open: null });

try {
  await firstRun(win, 120_000);
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: -60 });
  const seam = await invoke(win, 'mixer_add_track', { kind: 'midi', name: 'Keys' });
  const keys = seam.arrangement.tracks.filter((each) => each.name === 'Keys').at(-1);
  // ⚠ The topmost audio track: one that is on screen with the rack docked above.
  const audio = seam.arrangement.tracks.find((each) => each.kind === 'audio');
  if (audio === undefined) throw new Error('the template has no audio track');
  await openPanel(win, 'patterns');
  await win.getByTestId('pattern-rack').waitFor({ state: 'visible', timeout: 15_000 });
  await win.getByTestId('arrangement-canvas').waitFor({ state: 'visible', timeout: 15_000 });

  // ── Nothing picked yet: the tool says so ────────────────────────────────────────────────
  await tool('draw');
  await pressRow(keys.id, 150);
  check(
    '⛔ with nothing picked, the Draw tool says to pick one',
    (await problem()).startsWith('Nothing is picked'),
    `said: "${await problem()}"`,
  );

  // ── A pattern added with the rack's own key ─────────────────────────────────────────────
  const before = await rackNow();
  await win.getByTestId('pattern-add').click();
  const withNew = await poll(
    rackNow,
    (view) => view.patterns.length > before.patterns.length,
    10_000,
  );
  const made = withNew.patterns.find((one) => !before.patterns.some((was) => was.id === one.id));
  check('New pattern made a pattern', made !== undefined, made?.name ?? '');
  // ⚠ It needs a row to be placed at all: the Keys track's.
  const rows = (await invoke(win, 'arrangement_palette')).items.find((item) => item.id === made.id);
  if (!rows.tracks.includes(keys.id)) {
    await invoke(win, 'pattern_rack_edit', {
      edit: { kind: 'addRow', pattern: made.id, track: keys.id },
    });
    await pause(400);
  }
  console.log(
    `  the new pattern "${made.name}", its rows: ${JSON.stringify((await invoke(win, 'arrangement_palette')).items.find((item) => item.id === made.id).tracks.length)}`,
  );

  await tool('draw');
  await pressRow(keys.id, 150);
  let clips = await clipsOn(keys.id);
  check(
    '⛔ the Draw tool pressed on a MIDI row draws the pattern just added',
    clips.length === 1 && clips[0].of === made.name,
    `${clips.length} clip(s): ${JSON.stringify(clips)}; said: "${await problem()}"`,
  );
  await win.screenshot({ path: join(OUT, `${TAG}-1-drawn.png`) });

  await tool('paint');
  await pressRow(keys.id, 450);
  clips = await clipsOn(keys.id);
  check(
    '⛔ the Paint tool pressed on a MIDI row paints it too',
    clips.filter((clip) => clip.of === made.name).length === 2,
    `${clips.length} clip(s): ${JSON.stringify(clips)}; said: "${await problem()}"`,
  );

  // ── Another pattern, pressed in the rack's list ─────────────────────────────────────────
  await win.getByTestId('pattern-add').click();
  const withTwo = await poll(
    rackNow,
    (view) => view.patterns.length > withNew.patterns.length,
    10_000,
  );
  const second = withTwo.patterns.find((one) => !withNew.patterns.some((was) => was.id === one.id));
  // The first one again, by the list.
  await win.getByTestId('pattern-open').click();
  await win.getByTestId(`pattern-option-${made.id}`).click();
  await pause(500);
  await tool('draw');
  await pressRow(keys.id, 750);
  clips = await clipsOn(keys.id);
  check(
    '⛔ a pattern pressed in the rack’s list is the one the Draw tool draws next',
    clips.at(-1)?.of === made.name && clips.length === 3,
    `${clips.length} clip(s): ${JSON.stringify(clips)}; the other pattern is "${second?.name}"`,
  );

  // ── Where it cannot go, it says why ─────────────────────────────────────────────────────
  // A pattern with no rows at all.
  const bare = await invoke(win, 'pattern_rack', { open: null });
  void bare;
  await tool('paint');
  await pressRow(audio.id, 150);
  check(
    '⛔ where a clip is in the way, it says there is no room',
    (await problem()).startsWith('There is no room') && (await clipsOn(keys.id)).length === 3,
    `said: "${await problem()}"`,
  );

  // ── The rack in a window of its own ─────────────────────────────────────────────────────
  await win.getByTestId('detach-patterns').click();
  const rack = await pageOf(browser, 'panel-patterns', 20_000);
  check('the rack opened in a window of its own', rack !== null);
  if (rack !== null) {
    await rack.getByTestId('pattern-rack').waitFor({ state: 'visible', timeout: 15_000 });
    await rack.getByTestId('pattern-open').click();
    await rack.getByTestId(`pattern-option-${second.id}`).click();
    await pause(900);
    await win.bringToFront().catch(() => {});
    await tool('draw');
    await pressRow(keys.id, 1050);
    clips = await clipsOn(keys.id);
    check(
      '⛔ a pattern pressed in the rack’s own window is the one drawn in the main window',
      clips.at(-1)?.of === second.name && clips.length === 4,
      `${clips.length} clip(s): ${JSON.stringify(clips)}`,
    );
    await win.screenshot({ path: join(OUT, `${TAG}-2-windows.png`) });
  }
} finally {
  await browser.close().catch(() => {});
  app.kill();
}
console.log(red === 0 ? '\nall green' : `\n${red} red`);
process.exit(red === 0 ? 0 : 1);
