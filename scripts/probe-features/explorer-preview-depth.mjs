// A feature probe (TASK-679I; the owner, 2026-11-16: *"the waveforms need to look ultra-realistic
// too though not just filled in lines"*): on the release app, the Explorer's preview strip draws
// what it plays in depth, from the engine's three figures for each column: its lowest sample, its
// highest, and its loudness (RMS).
//
// - a stock instrument previewed (`preview_device`, the call a device row's press makes);
// - the engine's shape (`preview_shape`) carries a loudness for every column, each within the
//   column's own extremes, and some of it sounding;
// - the strip draws the fleet pen's layers twice: matte (`preview-wave-rest`) and lit under the
//   playhead's clip (`preview-wave-played`), the lit body filled with the kit's `core` ink;
// - the kit's stylesheet is in the release bundle (its edge keeps 1 px at any stretch);
// - a picture of the strip in both themes.
//
// ⚠ Written 2026-11-17 and not yet run on a release build. Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import {
  firstRun,
  freshProfile,
  invoke,
  openPanel,
  poll,
  setTheme,
  shows,
  windowOf,
} from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(
  process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features',
  'preview-depth',
);
const PROFILE = join(OUT, 'profile');
const PORT = 9389;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'explorer-preview-depth.mjs');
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
  const sounded = await invoke(win, 'preview_device', { typeId: 'factory.grandpiano' });
  check('a stock instrument is previewed', sounded === true, JSON.stringify(sounded));

  // ── The engine's shape: a loudness for every column ────────────────────────────────────────
  const shape = await poll(
    () => invoke(win, 'preview_shape', { columns: 400 }).catch(() => null),
    (read) => read !== null && read.low.length > 0,
    20_000,
  );
  const columns = shape?.low.length ?? 0;
  const rms = shape?.rms ?? [];
  check(
    'its shape carries a loudness for every column',
    columns > 0 && rms.length === columns,
    `${String(rms.length)} of ${String(columns)}`,
  );
  check(
    "…each within the column's own extremes",
    rms.every((loud, at) => loud <= Math.max(shape.high[at], -shape.low[at]) + 1e-4),
  );
  const loudest = rms.length === 0 ? 0 : Math.max(...rms);
  check('…and the instrument sounding in it', loudest > 0.01, String(loudest));

  // ── The strip draws it in depth ─────────────────────────────────────────────────────────────
  // ⚠ The Explorer opened, docked in the main window or a window of its own (found by the release
  // pass of 2026-11-17: a fresh profile's Explorer was not on the main window).
  await openPanel(win, 'explorer').catch(() => {});
  const explorer = await poll(
    async () => {
      const own = await windowOf(win, 'explorer');
      if (own !== null) return own.page;
      return (await win.getByTestId('preview-wave').count()) > 0 ? win : null;
    },
    (page) => page !== null,
    20_000,
  );
  const shown = explorer ?? win;
  const strip = shown.getByTestId('preview-wave');
  check('the preview strip is on screen', await shows(strip, 'visible', 15_000));
  const played = shown.getByTestId('preview-wave-played');
  const rest = shown.getByTestId('preview-wave-rest');
  const drawn = await poll(
    () => played.locator('.plot-wave-body').count(),
    (count) => count > 0,
    15_000,
  );
  check('the strip draws the lit body inside the band', drawn > 0);
  check(
    '…over the matte layers the clip does not reveal',
    (await rest.locator('.plot-wave-peak').count()) === 1 &&
      (await rest.locator('.plot-wave-edge').count()) === 2,
  );
  const ink = await played
    .locator('.plot-wave-body')
    .first()
    .evaluate((body) => {
      const fill = body.getAttribute('fill') ?? '';
      const id = /^url\(#(.+)\)$/.exec(fill)?.[1] ?? '';
      return { fill, defined: id !== '' && body.ownerDocument.getElementById(id) !== null };
    })
    .catch(() => ({ fill: '', defined: false }));
  check("…its body lit with the kit's core ink", /core\)$/.test(ink.fill) && ink.defined, ink.fill);
  const edge = await played
    .locator('.plot-wave-edge')
    .first()
    .evaluate((path) => {
      const style = globalThis.getComputedStyle(path);
      return { effect: style.vectorEffect, fill: style.fill };
    })
    .catch(() => null);
  check(
    "the kit's stylesheet is in the release bundle (its edge keeps 1 px at any stretch)",
    edge?.effect === 'non-scaling-stroke' && edge.fill === 'none',
    JSON.stringify(edge),
  );
  check(
    '⛔ never the one filled outline',
    (await strip.locator('.wavelyne-preview-outline').count()) === 0,
  );

  for (const theme of ['dark', 'light']) {
    await setTheme(win, theme).catch(() => {});
    await shown
      .waitForFunction(
        (wanted) => globalThis.document.documentElement.getAttribute('data-theme') === wanted,
        theme,
        { timeout: 10_000 },
      )
      .catch(() => {});
    await shown.waitForTimeout(600);
    await strip.screenshot({ path: join(OUT, `preview-strip-${theme}.png`) }).catch(() => {});
  }
  await setTheme(win, 'dark').catch(() => {});
} finally {
  await invoke(win, 'preview_stop', {}).catch(() => {});
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
