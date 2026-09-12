#!/usr/bin/env node
/**
 * ⛔⛔ **THE VERY FIRST RUN — THE ONE WITH THE EULA ON IT.**
 *
 * ▶ **Owner, 2026-09-10:** *"for the first load, the app needs to start
 * maximized, not half or 1/4 the size of full-sized"*, then, when I had been
 * measuring the wrong thing: *"on it's initial running of the app first time
 * ever … i'm talking about the very first run with the eula agreement."*
 *
 * ⛔ **Every other probe here measures a SECOND run, and cannot help it.** The
 * moment the application has been opened once, `preferences.json` holds a
 * `window` block, `restore_or_default` takes the stored branch, and the
 * first-run path is never reached. ⚠ Worse: an earlier probe maximised the
 * window itself to get at the explorer, the app saved `maximized: true` on quit,
 * and every run after that restored maximised — the fix appearing to work when
 * nothing had been tested at all.
 *
 * ⛔ **So the profile is moved aside, not deleted.** `%APPDATA%\Freally
 * Wavelyne` holds the owner's accepted EULA, their panel sizes and their author
 * id. It is renamed for the length of the run and renamed back in a `finally`,
 * and the throwaway profile the run creates is removed. ⚠ If this script is
 * killed between the two, the backup is still on disk under `.first-run-backup`
 * — it is never overwritten and never removed.
 *
 * ⚠ **It does not wait for the transport.** `driveShippedApp` waits for
 * `transport-play`, which on a genuine first run is behind the EULA. This drives
 * the window itself.
 *
 * Run: `node scripts/probe-first-run.mjs`
 */

import { execFileSync, spawn } from 'node:child_process';
import { existsSync, renameSync, rmSync } from 'node:fs';
import { join } from 'node:path';

import { chromium } from '@playwright/test';

import { shippedExe, waitForDebugger } from './lib/shipped-app.mjs';

const PORT = 9227;
const PROFILE = join(process.env.APPDATA ?? '', 'Freally Wavelyne');
const BACKUP = `${PROFILE}.first-run-backup`;

const line = (label, value) => console.log(`  ${label.padEnd(30)} ${value}`);

function main() {
  if (existsSync(BACKUP)) {
    console.error(
      `\n  A backup is already at:\n    ${BACKUP}\n` +
        '  A previous run was interrupted. Put it back by hand before running this\n' +
        '  again — this script will not overwrite it.\n',
    );
    process.exit(1);
  }

  const had = existsSync(PROFILE);
  if (had) renameSync(PROFILE, BACKUP);
  line('profile moved aside', had ? 'yes' : 'there was none');

  return run().finally(() => {
    // ⛔ The throwaway first-run profile goes; the owner's comes back.
    try {
      if (existsSync(PROFILE)) rmSync(PROFILE, { recursive: true, force: true });
    } catch {
      /* ⚠ Reported below by the restore failing, which is the one that matters. */
    }
    if (had && existsSync(BACKUP)) renameSync(BACKUP, PROFILE);
    console.log('\n  profile restored');
  });
}

async function run() {
  const exe = shippedExe();
  const child = spawn(exe, [`--remote-debugging-port=${PORT}`], {
    stdio: 'ignore',
    detached: false,
    env: {
      ...process.env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
    },
  });

  let browser;
  try {
    await waitForDebugger(PORT);
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
    const context = browser.contexts()[0];
    const page = context.pages()[0] ?? (await context.waitForEvent('page'));
    await page.waitForLoadState('domcontentloaded');
    // ⚠ Long enough for the splash to hand over and the window to settle.
    await page.waitForTimeout(9000);

    const seen = await page.evaluate(async () => {
      const invoke = globalThis.__TAURI_INTERNALS__?.invoke;
      return {
        maximized: invoke ? await invoke('window_is_maximized', {}) : null,
        inner: `${globalThis.innerWidth}x${globalThis.innerHeight}`,
        screen: `${globalThis.screen.availWidth}x${globalThis.screen.availHeight}`,
        eula: document.querySelector('[data-testid="eula"]') !== null,
        // ⚠ Whatever modal is up, by whatever name it uses.
        dialog: document.querySelector('[role="dialog"]') !== null,
        body: document.body.innerText.slice(0, 120).replace(/\s+/g, ' '),
      };
    });

    console.log('\n  == THE FIRST RUN EVER ==');
    line('EULA on screen', seen.eula || seen.dialog);
    line('reports maximized', seen.maximized);
    line('webview', seen.inner);
    line('screen available', seen.screen);
    const [w, h] = seen.inner.split('x').map(Number);
    const [sw, sh] = seen.screen.split('x').map(Number);
    line('share of the screen', `${Math.round(((w * h) / (sw * sh)) * 100)}%`);
    line('what it says', seen.body);

    console.log('\n  READ IT LIKE THIS:');
    console.log('    - "reports maximized true" and a share near 100% is the fix.');
    console.log('    - anything near 34% is the defect the owner reported.');
  } finally {
    try {
      browser?.close();
    } catch {
      /* closing a browser that already went is not a failure */
    }
    try {
      child.kill();
      execFileSync('taskkill', ['/F', '/T', '/PID', String(child.pid)], { stdio: 'ignore' });
    } catch {
      /* it was already gone */
    }
    // ⚠ The app writes its preferences on the way out; give it the moment.
    await new Promise((resolve) => setTimeout(resolve, 2500));
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
