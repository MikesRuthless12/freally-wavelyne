#!/usr/bin/env node
/**
 * ⛔⛔ **DOES CLICKING A FILE IN THE BROWSER ACTUALLY PLAY IT?**
 *
 * ▶ **Owner's report, 2026-09-10:** *"ensure that all Factory packs including
 * the Instruments play on first click, and it does not just not play anything
 * when you click a file in the File Explorer."*
 *
 * ⛔ **This measures rather than reasons.** Reading `preview_file` suggests a
 * cause — `load_preview` pushes a buffer into the preview voice and answers
 * `true` without ever asking whether an audio **device** is open — but that is a
 * hypothesis from source, and the only thing that settles it is the shipped
 * binary. This project's own record is unambiguous: *"drive the SHIPPED app —
 * the only check that catches a green suite over a broken product."*
 *
 * ⚠ **It reports; it does not assert.** A gate that failed here would be a gate
 * about a machine's sound card. What this answers is the sequence:
 *
 *   1. Is the audio engine running when the application has just opened?
 *   2. Does clicking a factory instrument report success?
 *   3. Does the preview store say something was loaded, or a refusal?
 *   4. Does a SECOND click behave differently from the first?
 *
 * ⛔ **Step 4 is the whole point.** *"Plays on first click"* is a claim about
 * the difference between click one and click two, and a probe that clicked once
 * could not see it.
 *
 * Run: `node scripts/probe-preview.mjs`
 */

import { driveShippedApp } from './lib/shipped-app.mjs';

const PORT = 9224;

/** ⚠ Whatever the page's own stores say, read from the page. */
async function look(page) {
  return page.evaluate(async () => {
    const invoke = window.__TAURI_INTERNALS__?.invoke;
    const status = invoke ? await invoke('audio_status', {}) : null;
    const row = document.querySelector('[data-testid="browser-file"]');
    return {
      engineRunning: status?.running ?? null,
      device: status?.device ?? null,
      transport: status?.transport ?? null,
      firstFile: row?.textContent?.trim().slice(0, 40) ?? null,
      selectedRows: document.querySelectorAll('[data-selected="true"]').length,
    };
  });
}

async function main() {
  const { page, kill } = await driveShippedApp(PORT);
  try {
    const opening = await look(page);
    console.log('\n  ── when the application has just opened ──');
    console.log(`  audio engine running   ${opening.engineRunning}`);
    console.log(`  device                 ${opening.device ?? '(none)'}`);
    console.log(`  transport              ${opening.transport}`);

    // ▶ Open the File Explorer if it is not already showing.
    const explorer = page.locator('[data-testid="region-explorer"]');
    if ((await explorer.count()) === 0) {
      await page.locator('[data-testid="panel-button-explorer"]').click();
      await page.waitForTimeout(500);
    }

    // ▶ Into Instruments — a Factory pack, which is what was reported.
    const instruments = page.getByRole('button', { name: /instrument/i }).first();
    if ((await instruments.count()) > 0) {
      await instruments.click();
      await page.waitForTimeout(800);
    }

    const rows = page.locator('[data-testid="browser-file"]');
    const count = await rows.count();
    console.log(`\n  ── the browser ──`);
    console.log(`  rows visible           ${count}`);
    if (count === 0) {
      console.log('\n  ⛔ NOTHING TO CLICK — the browser listed no files, so this');
      console.log('     probe cannot answer the question. Check the pack roots.');
      return;
    }

    for (const attempt of [1, 2]) {
      const before = Date.now();
      await rows.first().click();
      await page.waitForTimeout(1200);
      const after = await page.evaluate(() => {
        const el = document.querySelector('[data-testid="preview-title"]');
        const refusal = document.querySelector('[data-testid="preview-refusal"]');
        return {
          loaded: el?.textContent?.trim() ?? null,
          refusal: refusal?.textContent?.trim() ?? null,
          selectedRows: document.querySelectorAll('[data-selected="true"]').length,
        };
      });
      console.log(`\n  ── click ${attempt} (${Date.now() - before} ms) ──`);
      console.log(`  preview loaded         ${after.loaded ?? '(nothing)'}`);
      console.log(`  refusal                ${after.refusal ?? '(none)'}`);
      console.log(`  rows marked selected   ${after.selectedRows}`);
    }

    const closing = await look(page);
    console.log('\n  ── after clicking ──');
    console.log(`  audio engine running   ${closing.engineRunning}`);
    console.log(`  rows marked selected   ${closing.selectedRows}`);

    console.log('\n  ⚠ READ IT LIKE THIS:');
    console.log('    · engine NOT running while a click reports success means the');
    console.log('      buffer went somewhere nothing renders — silence with no error.');
    console.log('    · zero rows marked selected after a click means the highlight');
    console.log('      is driven by focus and a mouse click never delivered it.');
  } finally {
    kill();
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
