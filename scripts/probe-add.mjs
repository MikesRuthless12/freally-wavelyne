#!/usr/bin/env node
/**
 * ⛔⛔ **WHERE THE ADD ACTUALLY SPENDS ITS ELEVEN SECONDS.**
 *
 * ▶ **Owner, 2026-09-10:** *"put debugging in the 'Add' Instrument to see what's
 * holding and stalling the app and where it is stalling at exactly"*, then
 * *"then fix it"*.
 *
 * ⛔ **Two hypotheses have already been wrong.** `device_add`'s own comment says
 * the cost is `SynthEngine::prime` and that `async` keeps it off the UI thread;
 * measurement said the whole application stalls for 9.5 s anyway, and moving the
 * body onto `spawn_blocking` changed nothing at all. ⚠ So this stops reasoning
 * about which stage is slow and reads the number off each one.
 *
 * ⚠ **The timings come from the binary's stderr**, printed by `device_add_now`.
 * `driveShippedApp` spawns with `stdio: 'ignore'`, which throws them away — so
 * this spawns the process itself, with a pipe.
 *
 * Run: `node scripts/probe-add.mjs`
 */

import { execFileSync, spawn } from 'node:child_process';

import { chromium } from '@playwright/test';

import { shippedExe, waitForDebugger } from './lib/shipped-app.mjs';

const PORT = 9228;

async function main() {
  const exe = shippedExe();
  console.log(`  launching ${exe}`);
  const child = spawn(exe, [], {
    stdio: ['ignore', 'pipe', 'pipe'],
    env: {
      ...process.env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
    },
  });

  /** ⚠ Every `[add]` line, in order. Everything else the process says is noise. */
  const stages = [];
  const take = (chunk) => {
    for (const raw of String(chunk).split(/\r?\n/)) {
      if (raw.includes('[add]')) stages.push(raw.trim());
    }
  };
  child.stdout.on('data', take);
  child.stderr.on('data', take);

  let browser;
  try {
    await waitForDebugger(PORT);
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
    const context = browser.contexts()[0];
    const page = context.pages()[0] ?? (await context.waitForEvent('page'));
    await page.waitForLoadState('domcontentloaded');
    await page.waitForSelector('[data-testid="transport-play"]', { timeout: 40_000 });

    // ⚠ Maximise, or the explorer is collapsed and there is no Add button.
    await page.evaluate(async () => {
      const invoke = globalThis.__TAURI_INTERNALS__?.invoke;
      if (invoke && !(await invoke('window_is_maximized', {}))) {
        await invoke('window_toggle_maximize', {});
      }
    });
    await page.waitForTimeout(1200);

    // ⚠ A MIDI track, or the add is refused before it costs anything.
    const track = await page.evaluate(() => {
      const header = document.querySelector('[data-testid^="track-header-"][data-kind="midi"]');
      header?.click();
      return header?.getAttribute('data-testid')?.replace('track-header-', '') ?? null;
    });
    await page.locator('[data-testid="browser-place-instruments"]').click();
    await page.waitForTimeout(1500);

    const uid = (
      await page.locator('[data-testid^="plugin-add-"]').first().getAttribute('data-testid')
    )?.replace('plugin-add-', '');
    console.log(`  track ${track}`);
    console.log(`  uid   ${uid}\n`);

    // ⛔ **How big is the answer?** The stages inside the command summed to
    // 1,431 ms against a 6,040 ms round trip, so most of the time is NOT in the
    // function — it is in getting the answer back. A `SeamState` carries the
    // whole arrangement, and JSON is not free.
    const weigh = await page.evaluate(async () => {
      const invoke = globalThis.__TAURI_INTERNALS__.invoke;
      const began = performance.now();
      const state = await invoke('seam_read', {}).catch(() => null);
      const ms = Math.round(performance.now() - began);
      if (state === null) return { ms, note: 'no seam_read command' };
      const text = JSON.stringify(state);
      return { ms, bytes: text.length, keys: Object.keys(state).join(', ') };
    });
    console.log(`  seam payload: ${weigh.bytes ?? weigh.note} bytes in ${weigh.ms} ms`);
    if (weigh.keys) console.log(`  seam keys:    ${weigh.keys}`);

    const took = await page.evaluate(
      async ({ track: t, uid: u }) => {
        const invoke = globalThis.__TAURI_INTERNALS__.invoke;
        const began = performance.now();
        try {
          await invoke('device_add', { track: t, uid: u, at: 0 });
        } catch (error) {
          return { ms: Math.round(performance.now() - began), error: String(error) };
        }
        return { ms: Math.round(performance.now() - began) };
      },
      { track, uid },
    );

    // ⚠ stderr arrives on its own schedule; let the last line land.
    await page.waitForTimeout(1500);

    console.log('  == WHERE THE TIME WENT ==');
    if (stages.length === 0) {
      console.log('    (no [add] lines — is this the instrumented build?)');
    }
    for (const each of stages) console.log(`    ${each}`);
    console.log(`\n  round trip seen by the page: ${took.ms} ms`);
    if (took.error) console.log(`  refused: ${took.error.slice(0, 140)}`);

    console.log('\n  READ IT LIKE THIS:');
    console.log('    - the stage with the big number is the one to fix. Everything');
    console.log('      else is noise, however plausible it sounded.');
    console.log('    - if the stages add up to far LESS than the round trip, the');
    console.log('      time is not in this function at all — it is in getting to it.');
  } finally {
    try {
      browser?.close();
    } catch {
      /* already gone */
    }
    try {
      child.kill();
      execFileSync('taskkill', ['/F', '/T', '/PID', String(child.pid)], { stdio: 'ignore' });
    } catch {
      /* already gone */
    }
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
