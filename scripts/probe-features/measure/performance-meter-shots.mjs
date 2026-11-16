// A feature probe (TASK-638): the performance meter and its detail, photographed in both
// themes in the release app, with what the line and the process rows say.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { pageOf } from '../../perf-app.mjs';
import { firstRun, freshProfile, invoke, pause, setTheme } from '../../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'm638/both');
const PROFILE = join(OUT, 'profile');
const PORT = 9371;

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'performance-meter-shots.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const browser = app.page.context().browser();
const win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);
  // ⚠ A few seconds, so the last-minute graphs have something in them.
  await pause(8000);
  const first = await win.evaluate(() =>
    globalThis.document.documentElement.getAttribute('data-theme'),
  );
  const other = first === 'dark' ? 'light' : 'dark';
  for (const theme of [first, other]) {
    if (theme !== first) await setTheme(win, theme);
    await win.mouse.move(600, 500);
    await pause(1200);
    const line = (await win.getByTestId('perf-meter').innerText()).replace(/\s+/g, ' ').trim();
    await win.getByTestId('perf-meter').screenshot({ path: join(OUT, `${theme}-line.png`) });
    await win.getByTestId('perf-open').click();
    await win.getByTestId('perf-detail').waitFor({ state: 'visible', timeout: 5000 });
    await pause(2500);
    await win.getByTestId('perf-detail').screenshot({ path: join(OUT, `${theme}-detail.png`) });
    const rows = await win.evaluate(() =>
      [
        ...globalThis.document.querySelectorAll(
          '[data-testid="perf-detail"] table tr, [data-testid="perf-processes"] li',
        ),
      ]
        .map((row) => row.textContent.replace(/\s+/g, ' ').trim())
        .filter(Boolean),
    );
    const reading = await invoke(win, 'perf_reading').catch(() => null);
    console.log(`${theme}: ${line}`);
    console.log(`  rows: ${rows.slice(0, 12).join(' | ')}`);
    if (theme === first) console.log(`  perf_reading: ${JSON.stringify(reading).slice(0, 600)}`);
    await win.keyboard.press('Escape');
    await win
      .getByTestId('perf-detail')
      .waitFor({ state: 'detached', timeout: 5000 })
      .catch(() => {});
  }
} finally {
  await browser.close().catch(() => {});
  app.kill();
}
