// A feature probe (TASK-679D): what the page costs while the session plays, part by part.
// Each variant hides one more thing, and the tree's CPU is read with Playwright disconnected.
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { chromium } from '@playwright/test';

import { SESSION, addTrack, costOver, pageOf } from '../../perf-app.mjs';
import { firstRun, freshProfile, invoke, pause } from '../../lib/probe-window.mjs';
import { driveShippedApp, wavelyneIsRunning, shippedExe } from '../../lib/shipped-app.mjs';

const OUT = resolve(process.env.PROBE_FEATURES_OUT ?? 'target/probe-runs/features', 'hunt');
const PROFILE = join(OUT, 'profile');
const PORT = 9347;
const SECONDS = Number(process.argv[2] ?? 12);

if (wavelyneIsRunning()) throw new Error('an Wavelyne is open');
mkdirSync(OUT, { recursive: true });
freshProfile(PROFILE, join(OUT, '.perf-app-profile'), 'page-cost-while-playing.mjs');
process.env.HANDSCORE_DATA_DIR = join(PROFILE, 'Handscore');
mkdirSync(process.env.HANDSCORE_DATA_DIR, { recursive: true });

const app = await driveShippedApp(PORT, {
  exe: shippedExe(),
  profile: PROFILE,
  readySelector: null,
});
const pid = app.child.pid;
let browser = app.page.context().browser();
let win = await pageOf(browser, 'main');
try {
  await firstRun(win, 120_000);
  await invoke(win, 'mixer_set_gain', { track: null, gainDb: -40 });
  for (const track of SESSION) await addTrack(win, track);
  await invoke(win, 'arrangement_edit', {
    edit: { do: 'setLoop', start: 0, end: 16 * 3840, enabled: true },
  }).catch(() => {});
  const listening = await invoke(win, 'transport_listening').catch(() => null);
  if (listening?.mode !== 'song') {
    await invoke(win, 'transport_listen', { mode: 'song', pattern: null }).catch(() => {});
  }
  await invoke(win, 'transport_locate', { subticks: 0 }).catch(() => {});
  await invoke(win, 'transport_play');
  await pause(4000);

  const VARIANTS = [
    ['as it is', () => 0],
    [
      'the arrangement’s canvas not painted',
      () => {
        const canvas = globalThis.document.querySelector('#wavelyne-arrangement-canvas');
        if (canvas?.parentElement) canvas.parentElement.style.display = 'none';
        return canvas ? 1 : 0;
      },
    ],
    [
      '… and no other canvas painted',
      () => {
        let hidden = 0;
        for (const canvas of globalThis.document.querySelectorAll('canvas')) {
          if (canvas.parentElement && canvas.parentElement.style.display !== 'none') {
            canvas.parentElement.style.display = 'none';
            hidden += 1;
          }
        }
        return hidden;
      },
    ],
    [
      '… and the wordmark and the logo hidden',
      () => {
        let hidden = 0;
        for (const element of globalThis.document.querySelectorAll(
          '.wavelyne-wordmark, .wavelyne-status-logo, img[src*="logo"]',
        )) {
          element.style.display = 'none';
          hidden += 1;
        }
        return hidden;
      },
    ],
    [
      '… and the transport bar hidden',
      () => {
        const bar = globalThis.document
          .querySelector('[data-testid="transport-cluster"]')
          ?.closest('header, div');
        const top = globalThis.document.querySelector('[data-testid="transport-play"]');
        let node = top;
        // The bar itself: the widest ancestor that is not the whole page.
        while (node?.parentElement && node.parentElement !== globalThis.document.body) {
          if (node.parentElement.clientHeight > 120) break;
          node = node.parentElement;
        }
        if (node) node.style.display = 'none';
        return bar ? 1 : 0;
      },
    ],
  ];
  for (const [name, hide] of VARIANTS) {
    const hidden = await win.evaluate(hide);
    await pause(1500);
    await browser.close().catch(() => {});
    const cost = await costOver(pid, SECONDS);
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
    win = await pageOf(browser, 'main');
    const kinds = cost.cpu.byKind;
    console.log(
      `${name} (${hidden}): total ${cost.cpu.total} — renderer ${kinds.renderer}, gpu ${kinds.gpu}, ` +
        `browser ${kinds.browser}, app ${kinds.app}; main thread ${cost.mainThread.busyPercent}, ` +
        `compositor ${cost.mainThread.compositorPercent}`,
    );
  }
  await invoke(win, 'transport_stop').catch(() => {});
} finally {
  await browser.close().catch(() => {});
  app.kill();
}
