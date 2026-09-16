import { expect, test } from '@playwright/test';

/**
 * ⛔⛔ **THE PATTERN RACK REACHES A BUILT PAGE** — OWNER-B3.
 *
 * ▶ Owner instruction, 2026-09-15: *"create different patterns like you can in
 * FL Studio ... add as many rows to each pattern as you want"*.
 *
 * # ⛔⛔ THIS EXISTS BECAUSE OF WHAT HAPPENED TO THE ROOM
 *
 * ⚠ **`RoomPanel` was written, tested and reachable by nobody.** Its `Region`
 * reserved the width, drew the title and the detach button, and passed **no
 * children** — so the whole of Phase 9 was invisible in the product while every
 * unit test stayed green. ▶ It was found by `room_no_broker.spec.ts` looking for
 * `room-panel` **in a built page**, which is the only kind of check that can see
 * it. This is that check, for this panel.
 *
 * # ⚠ WHAT THIS CANNOT SAY, STATED RATHER THAN IMPLIED
 *
 * ⛔ **The e2e harness drives the built front end with NO Tauri backend**, so
 * `pattern_rack` answers nothing and the rack draws its reading state. ▶ That is
 * enough for the claim this file makes — *the panel is wired into the product
 * and a producer can reach it* — and it is not enough for any claim about
 * patterns themselves. Those are gated in Rust (`a_pattern_rack.rs`, 10 cases)
 * and at the seam (`patternrack.test.tsx`, 14).
 */

import { openApp } from './support';

test.describe('⛔ the Pattern Rack is in the product', () => {
  test('⛔⛔ it is THERE, with content, the moment the app opens', async ({ page }) => {
    await openApp(page);

    // ⛔ **The REGION, and then its CONTENT.** The two are different claims and
    // the room's failure was passing the first and failing the second.
    await expect(page.getByTestId('region-patterns')).toBeVisible();
    await expect(
      page.getByTestId('pattern-rack'),
      'the region drew no content — `contentFor` was never called, which is how ' +
        'the whole of Phase 9 stayed invisible',
    ).toBeVisible();

    // ⚠ **With no backend this is the EMPTY state, not the reading one.**
    // Nothing will ever answer `pattern_rack` here, so a spinner would be a lie
    // that never resolves — and it made the documentation screenshot drift
    // 6.7 % run to run, because whether it had painted was a race.
    await expect(page.getByTestId('pattern-rack-empty')).toBeVisible();
    await expect(page.getByTestId('pattern-rack-reading')).toHaveCount(0);
  });

  test('⚠ the titlebar button puts it away, and brings it back', async ({ page }) => {
    // ⛔ Every region opens showing — `panel-buttons.spec` states that rule — so
    // the button's first press HIDES. ▶ Both directions, because a panel a
    // producer can close and not reopen is one they have lost.
    await openApp(page);
    const button = page.getByTestId('panel-button-patterns');
    await expect(button).toBeVisible();

    await button.click();
    await expect(page.getByTestId('region-patterns')).toHaveCount(0);

    await button.click();
    await expect(page.getByTestId('region-patterns')).toBeVisible();
  });

  test('⛔ it can be detached, like every other region', async ({ page }) => {
    // ⚠ `DETACHABLE` is a BIT ORDER shared with Rust, and `window.rs` records
    // what happened when one side changed alone. A detach button that is not
    // there means the new region never joined that list.
    await openApp(page);
    await expect(page.getByTestId('detach-patterns')).toBeVisible();
  });
});
