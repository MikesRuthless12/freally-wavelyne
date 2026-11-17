// A feature probe (the owner, 2026-11-17: *"there should be an "OK", "Apply" and "Cancel" button
// for the settings just like Sourcerer, so it doesn't apply any settings unless you actually mean
// to change them"*; *"all my apps should have the "Restore Defaults" and "OK", "Apply" and
// "Cancel" buttons for their settings"*): on the release app, Settings saves nothing until Apply
// or OK. The theme is the setting driven, because it is the one a producer sees change:
//
// - chosen, it is shown on the window at once, its panel wears a dot and Apply lights — and the
//   stored document (`preferences_read`) still holds the theme in effect;
// - Cancel puts the window back and saves nothing;
// - Apply saves it and leaves the dialog open, Apply dark again;
// - a change closed with Escape is a Cancel: nothing saved;
// - Restore Defaults stages the panel's defaults and OK saves them and closes.
//
// ⚠ Written 2026-11-17 and run on the release build of the same day.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../perf-app.mjs';
import { firstRun, freshProfile, invoke, poll, shows } from '../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../lib/shipped-app.mjs';

const OUT = resolve(
  process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features',
  'settings-apply',
);
const PROFILE = join(OUT, 'profile');
const PORT = 9398;
const TAG = process.argv[2] ?? 'run';

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'shell-settings-apply.mjs');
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

/** The theme the stored document holds (`system` when it holds none). */
const saved = async () => {
  const text = await invoke(win, 'preferences_read').catch(() => null);
  try {
    return JSON.parse(String(text ?? '{}')).theme ?? 'system';
  } catch {
    return 'system';
  }
};
/** The theme the window wears now. */
const worn = () =>
  win.evaluate(() => globalThis.document.documentElement.getAttribute('data-theme'));

async function openAppearance() {
  await win.getByTestId('panel-button-settings').click({ timeout: 10_000 });
  await shows(win.getByTestId('settings'), 'visible', 10_000);
  await win.getByTestId('settings-tab-appearance').click({ timeout: 10_000 });
  await shows(win.getByTestId('settings-theme'), 'visible', 10_000);
}

try {
  await firstRun(win, 120_000);
  const before = await saved();
  const wornBefore = await worn();
  const other = wornBefore === 'light' ? 'dark' : 'light';

  // ── Chosen: shown at once, marked, Apply lit — and not saved ──────────────────────────────
  await openAppearance();
  check(
    'Apply is dark while nothing has changed',
    await win.getByTestId('settings-apply').isDisabled(),
  );
  await win.getByTestId('settings-theme').selectOption(other);
  const shown = await poll(worn, (theme) => theme === other, 5_000);
  check('⛔ the theme chosen is shown on the window at once', shown === other, String(shown));
  check(
    '…its panel wears a dot, and Apply lights',
    (await shows(win.getByTestId('settings-tab-appearance-mark'), 'visible', 3_000)) &&
      (await win.getByTestId('settings-apply').isEnabled()),
  );
  await win.waitForTimeout(1_500);
  check('⛔ …and nothing is saved', (await saved()) === before, `${await saved()} / ${before}`);

  // ── Cancel ──────────────────────────────────────────────────────────────────────────────
  await win.getByTestId('settings-cancel').click({ timeout: 10_000 });
  check('Cancel closes Settings', await shows(win.getByTestId('settings'), 'hidden', 10_000));
  const back = await poll(worn, (theme) => theme === wornBefore, 5_000);
  check('⛔ …puts the window back as it was', back === wornBefore, String(back));
  await win.waitForTimeout(1_500);
  check('⛔ …and saves nothing', (await saved()) === before);

  // ── Apply ───────────────────────────────────────────────────────────────────────────────
  await openAppearance();
  await win.getByTestId('settings-theme').selectOption(other);
  await win.getByTestId('settings-apply').click({ timeout: 10_000 });
  const stored = await poll(saved, (theme) => theme === other, 8_000);
  check('⛔ Apply saves it', stored === other, String(stored));
  check(
    '…and leaves the dialog open, Apply dark again',
    (await win.getByTestId('settings').isVisible()) &&
      (await win.getByTestId('settings-apply').isDisabled()),
  );

  // ── Escape is Cancel ────────────────────────────────────────────────────────────────────
  await win.getByTestId('settings-theme').selectOption(wornBefore === 'light' ? 'light' : 'dark');
  await win.keyboard.press('Escape');
  check('Escape closes Settings', await shows(win.getByTestId('settings'), 'hidden', 10_000));
  await win.waitForTimeout(1_500);
  check(
    '⛔ …and is a Cancel: the change is not saved, the window wears what is',
    (await saved()) === other && (await worn()) === other,
    `${await saved()} / ${await worn()}`,
  );

  // ── Restore Defaults, then OK ───────────────────────────────────────────────────────────
  await openAppearance();
  await win.getByTestId('settings-restore').click({ timeout: 10_000 });
  check(
    'Restore Defaults stages the panel’s defaults: Apply lights',
    await win.getByTestId('settings-apply').isEnabled(),
  );
  await win.getByTestId('settings-ok').click({ timeout: 10_000 });
  check('OK closes Settings', await shows(win.getByTestId('settings'), 'hidden', 10_000));
  const restored = await poll(saved, (theme) => theme === 'system', 8_000);
  check('⛔ …and saves the defaults', restored === 'system', String(restored));
} finally {
  await browser.close().catch(() => {});
  app.kill();
}

console.log(red === 0 ? `${TAG}: all green` : `${TAG}: ${red} red`);
process.exit(red === 0 ? 0 : 1);
