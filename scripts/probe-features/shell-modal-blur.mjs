// A feature probe (TASK-868): a dialog over the release app blurs the room behind it. Found
// on the release build of 2026-11-16: the built stylesheet had lost `backdrop-filter` (its
// minifier kept only the `-webkit-` twin, which WebView2 does not read), so every dialog showed
// the mixer or the arrangement sharp straight through its glass. What the scrim and the dialog
// COMPUTE to is read from the real window, in the mixer's window and the main one.
//
// ⚠ Written from the diagnostic that found it (run 2026-11-16 on builds 11 and 12) and not yet
// run in this form on a release build. Its first run is its own check too.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import {
  firstRun,
  freshProfile,
  invoke,
  openPanel,
  pause,
  poll,
  windowOf,
} from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'modal-blur');
const PROFILE = join(OUT, 'profile');
const PORT = 9375;
if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'shell-modal-blur.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

let red = 0;
const check = (name, ok, why = '') => {
  if (!ok) red += 1;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${why ? `: ${why}` : ''}`);
};

/** What a dialog and the scrim it stands on compute to, and whether the viewer asked for less motion. */
const glassOf = (page, testId) =>
  page.evaluate((id) => {
    const dialog = globalThis.document.querySelector(`[data-testid="${id}"]`);
    if (dialog === null) return null;
    const scrim = dialog.closest('.wavelyne-modal-scrim');
    const read = (node) => {
      const style = globalThis.getComputedStyle(node);
      return { backdrop: style.backdropFilter, background: style.backgroundColor };
    };
    return {
      reduce:
        globalThis.matchMedia('(prefers-reduced-motion: reduce)').matches ||
        globalThis.document.documentElement.dataset.motion === 'reduce',
      dialog: read(dialog),
      scrim: scrim === null ? null : read(scrim),
    };
  }, testId);

const blurs = (value) => typeof value === 'string' && /blur\(/.test(value);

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

  // ── A dialog of the main window: Settings ──────────────────────────────────────────────
  await win.getByTestId('panel-button-settings').click();
  await win.getByTestId('settings').waitFor({ state: 'visible', timeout: 10_000 });
  await pause(800);
  const settings = await glassOf(win, 'settings');
  check(
    'Settings stands on a scrim',
    settings?.scrim !== null && settings !== null,
    JSON.stringify(settings),
  );
  if (settings?.reduce === true) {
    // ⚠ Reduced motion turns the scrim's blur off on purpose: the glass's own stays.
    check(
      'reduced motion is asked for, so the scrim does not blur (as written)',
      !blurs(settings.scrim?.backdrop),
      settings.scrim?.backdrop,
    );
  } else {
    check(
      '⛔ the scrim behind Settings blurs the app',
      blurs(settings?.scrim?.backdrop),
      String(settings?.scrim?.backdrop),
    );
  }
  check(
    '⛔ the dialog’s glass blurs what is behind it',
    blurs(settings?.dialog?.backdrop),
    String(settings?.dialog?.backdrop),
  );
  await win.screenshot({ path: join(OUT, 'settings.png') });
  await win.keyboard.press('Escape');
  await win.getByTestId('settings').waitFor({ state: 'detached', timeout: 5000 });

  // ── A dialog of the mixer's window: Headphones ─────────────────────────────────────────
  await openPanel(win, 'mixer');
  const panel = await poll(
    () => windowOf(win, 'mixer'),
    (each) => each?.visible === true,
    15_000,
  ).catch(() => null);
  const mix = panel?.page ?? win;
  await mix.getByTestId('mixer-rack').waitFor({ state: 'visible', timeout: 15_000 });
  await pause(800);
  await mix.getByTestId('headphones-key').click();
  await mix.getByTestId('headphones-dialog').waitFor({ state: 'visible', timeout: 5000 });
  await pause(800);
  const headphones = await glassOf(mix, 'headphones-dialog');
  if (headphones?.reduce !== true) {
    check(
      '⛔ the scrim behind the Headphones dialog blurs the mixer',
      blurs(headphones?.scrim?.backdrop),
      String(headphones?.scrim?.backdrop),
    );
  }
  check(
    '⛔ and its glass blurs what is behind it',
    blurs(headphones?.dialog?.backdrop),
    String(headphones?.dialog?.backdrop),
  );
  await mix.screenshot({ path: join(OUT, 'headphones.png') });
  await mix.getByTestId('headphones-close').click();
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? '\nall green' : `\n${red} red`);
process.exit(red === 0 ? 0 : 1);
