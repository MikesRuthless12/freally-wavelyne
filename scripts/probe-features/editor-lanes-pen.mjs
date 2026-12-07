// A feature probe (TASK-679I; the owner, 2026-11-16: *"can you have my whole app look that good
// … and all my lines that crisp and clean for my entire UI?"*): on the release app, the Editor's
// lanes are drawn in the fleet's pen, read off their own canvases' pixels:
//
// - the velocity lane's bars are filled with light (many tones from a bar's top to its foot),
//   never a flat block, each capped at its value;
// - a controller (CC) lane is filled with light under its line, not a line alone;
// - the automation lane draws what the lane does filled with light under a lit line;
// - pictures of the three, in both themes.
//
// ⚠ Written 2026-11-17 and not yet run on a release build. Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { addDevice, addTrack } from '../lib/probe-rack.mjs';
import {
  firstRun,
  freshProfile,
  invoke,
  poll,
  revealTrack,
  setTheme,
  shows,
  windowOf,
} from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'lanes-pen');
const PROFILE = join(OUT, 'profile');
const PORT = 9393;
const TAG = process.argv[2] ?? 'run';
const BAR = 3840;

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'editor-lanes-pen.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** The Editor's page, docked in the main window or a window of its own, or `null`. */
const editorShown = async (win) => {
  const own = await windowOf(win, 'editor');
  if (own !== null) return own.page;
  const docked = win.getByTestId('region-editor');
  return (await docked.count()) > 0 && (await docked.first().isVisible()) ? win : null;
};

/**
 * A lane's canvas read: for the column holding the most drawn pixels, how many there are and how
 * many tones among them (⚠ the most drawn, never a fixed place: a lane's points reach only as far
 * along as the clip's); and for the column at `share` of the width, the same. "Drawn" is any
 * pixel unlike the lane's ground (its top-right corner).
 */
const readLane = (lane, share) =>
  lane.evaluate((element, at) => {
    const canvas = element.querySelector('canvas');
    if (canvas === null || canvas.width === 0) return null;
    const context = canvas.getContext('2d');
    const { width, height } = canvas;
    const data = context.getImageData(0, 0, width, height).data;
    const pixel = (x, y) => {
      const i = (y * width + x) * 4;
      return [data[i], data[i + 1], data[i + 2]];
    };
    const ground = pixel(width - 2, 0);
    const drawn = (rgb) =>
      Math.abs(rgb[0] - ground[0]) + Math.abs(rgb[1] - ground[1]) + Math.abs(rgb[2] - ground[2]) >
      18;
    const column = (x) => {
      const tones = new Set();
      let count = 0;
      for (let y = 0; y < height; y += 1) {
        const rgb = pixel(x, y);
        if (!drawn(rgb)) continue;
        count += 1;
        tones.add(rgb.map((value) => Math.round(value / 6)).join(','));
      }
      return { count, tones: tones.size };
    };
    let best = { x: -1, count: 0, tones: 0 };
    // ⚠ Past a gutter's width: the lane's border is a column of its own.
    for (let x = Math.round(width * 0.08); x < width - 2; x += 1) {
      const read = column(x);
      if (read.count > best.count) best = { x, ...read };
    }
    return { best, at: column(Math.round(width * at)), height };
  }, share);

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);
  const track = await addTrack(win, 'midi', 'Lanes');
  await addDevice(win, track, 'factory.grandpiano');
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'placePattern', track, startTick: 0, lengthTicks: BAR, source: null },
  });
  const [clip] = await invoke(win, 'arrangement_clips', {
    tracks: [track],
    fromTick: 0,
    toTick: 4 * BAR,
  });
  // Four notes, struck from hard to soft; a filter sweep on CC 74; the volume automated.
  await invoke(win, 'editor_edit', {
    edit: {
      do: 'addNotes',
      source: clip.sourceId,
      notes: [127, 96, 64, 32].map((velocity, at) => ({
        startTick: at * 960,
        lengthTicks: 900,
        pitch: 60 + at * 2,
        velocity,
      })),
    },
  });
  await invoke(win, 'editor_edit', {
    edit: {
      do: 'setCcLane',
      source: clip.sourceId,
      controller: 74,
      points: [
        { tick: 0, value: 20 },
        { tick: 960, value: 110 },
        { tick: 1_920, value: 60 },
        { tick: 2_880, value: 100 },
      ],
    },
  });
  await invoke(win, 'editor_edit', {
    edit: {
      do: 'setAutomation',
      track,
      target: { on: 'volume' },
      points: [
        { tick: 0, value: 0.2, curve: 0 },
        { tick: 1_920, value: 0.9, curve: 0 },
        { tick: 3_600, value: 0.4, curve: 0 },
      ],
    },
  });

  // ── The clip opened in the Editor, as a producer opens it ──────────────────────────────────
  let page = null;
  if (await revealTrack(win, track)) {
    const header = await win.getByTestId(`track-header-${track}`).boundingBox();
    const canvas = await win.getByTestId('arrangement-canvas').boundingBox();
    for (const dx of [40, 80, 140, 220]) {
      if (header === null || canvas === null) break;
      await win.mouse.dblclick(canvas.x + dx, header.y + header.height / 2);
      page = await poll(
        () => editorShown(win),
        (shown) => shown !== null,
        4_000,
      );
      if (page !== null && (await shows(page.getByTestId('roll-velocity-lane'), 'visible', 6_000)))
        break;
    }
  }
  const velocity = page?.getByTestId('roll-velocity-lane') ?? null;
  check(
    'the clip opens in the Editor, its velocity lane shown',
    velocity !== null && (await shows(velocity, 'visible', 10_000)),
  );
  if (page !== null && velocity !== null) {
    const cc = page.getByTestId('roll-cc-74');
    const automation = page.getByTestId('automation-panel');
    check('…its CC 74 lane shown', await shows(cc, 'visible', 10_000));
    check('…and its automation lane', await shows(automation, 'visible', 10_000));
    await page.waitForTimeout(800);

    const bars = await readLane(velocity, 0.5).catch(() => null);
    check(
      'a velocity bar is filled with light, never a flat block (many tones from its top to its foot)',
      bars !== null && bars.best.count > 10 && bars.best.tones >= 6,
      JSON.stringify(bars?.best),
    );
    const sweep = await readLane(cc, 0.3).catch(() => null);
    check(
      'the CC lane is filled with light under its line, not a line alone',
      sweep !== null && sweep.best.count > 8 && sweep.best.tones >= 4,
      JSON.stringify(sweep?.best),
    );
    const lane = await readLane(automation, 0.45).catch(() => null);
    check(
      'the automation lane draws what it does filled with light under a lit line',
      lane !== null && lane.best.count > 8 && lane.best.tones >= 4,
      JSON.stringify(lane?.best),
    );

    for (const theme of ['dark', 'light']) {
      await setTheme(win, theme).catch(() => {});
      await page.waitForTimeout(800);
      for (const [name, locator] of [
        ['velocity', velocity],
        ['cc74', cc],
        ['automation', automation],
      ]) {
        await locator.screenshot({ path: join(OUT, `lane-${name}-${theme}.png`) }).catch(() => {});
      }
    }
    await setTheme(win, 'dark').catch(() => {});
  }
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
