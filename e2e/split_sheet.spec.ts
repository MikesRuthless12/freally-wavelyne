import { expect, test } from '@playwright/test';

/**
 * ⛔⛔ **THE SPLIT SHEET IS A ROOM DOCUMENT, AND IT DOES NOT LEAK OUT OF ONE** —
 * TASK-115A.
 *
 * ## ⚠ What this harness can answer, and what it cannot — said before the tests
 *
 * ⛔ **Playwright drives the built front end with NO Tauri backend.** So
 * `split_sheet` resolves `undefined` here, and `inRoom` is `members.length > 1`
 * with members supplied by a sidecar that is not running. ▶ **The panel cannot
 * be reached in this harness at all**, and a test that pretended otherwise —
 * by planting `__TAURI_INTERNALS__`, or by exporting the room store for tests —
 * would be asserting over a build no producer runs. `[[lesson-tests-covered-pieces-not-seams]]`
 * is exactly that lesson: **a stub is not the code under test.**
 *
 * ⚠ **So the positive claim lives in two other places, and both are real:**
 *
 * | *"the panel calls `split_sheet` and draws what comes back"* | `src/components/room/splitsheet.test.tsx`, driven red three ways before it was believed |
 * | *"the command exists and the page can reach it"* | `scripts/check-commands.mjs` — a set comparison over `#[tauri::command]` against `generate_handler!`, which is what makes a dead command impossible |
 * | *"a producer can actually see it"* | the shipped binary over CDP at the phase gate — `[[lesson-drive-the-shipped-app]]` |
 *
 * ## ⛔ WHAT IS ANSWERABLE HERE IS A REAL CLAIM, NOT A CONSOLATION
 *
 * A Split Sheet names people and the share of a work they wrote. ⚠ **Drawn
 * outside a room it would be a credit document about a session that never
 * happened** — and an underived sheet renders "not worked out yet", which over
 * a solo project reads as *Wavelyne is about to tell me who else wrote this*. ▶
 * That it is absent until there is a room to be absent from is the honest
 * behaviour, and it is answerable without a single line of Rust.
 */

import { openApp } from './support';

test.describe('the Split Sheet', () => {
  test('⛔ is not drawn before there is a room', async ({ page }) => {
    await openApp(page);

    // ⚠ The room panel itself IS reachable — this is not a test that passes
    // because nothing rendered. Asserting it first is what stops the check
    // below being vacuously true of a blank page.
    await expect(page.getByTestId('room-panel')).toBeVisible();

    await expect(page.getByTestId('split-sheet')).toHaveCount(0);
  });

  test('⛔ is still not drawn after a code is made and nobody has joined', async ({ page }) => {
    await openApp(page);

    // ⛔ The gesture that opens a room. ⚠ It cannot complete without a sidecar,
    // which is the point: **one person with a code is not a collaboration**, and
    // the sheet must not appear the moment somebody presses Create.
    await page.getByTestId('room-make').click();
    await page.waitForTimeout(500);

    await expect(page.getByTestId('split-sheet')).toHaveCount(0);
    // ⚠ And neither half of the empty state leaked out on its own — a panel
    // that drew its "not worked out yet" line without its container would be
    // the same false promise wearing different markup.
    await expect(page.getByTestId('split-sheet-pending')).toHaveCount(0);
    await expect(page.getByTestId('split-sheet-empty')).toHaveCount(0);
  });
});
