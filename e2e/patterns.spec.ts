import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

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
  /**
   * ⛔⛔ **THE RACK IS A CENTRE VIEW SINCE 2026-09-16, NOT A LEFT-COLUMN PANEL.**
   *
   * ▶ Owner: *"ensure that the patterns and the arrangement view replace each
   * other and that they have toggles like the other buttons at the top right"*.
   * So the app opens on the **arrangement** and the rack is one press away, and
   * every case below has to press it first. ⚠ This spec still asserted the old
   * shape after the change and would have failed on the owner's `ci:local` —
   * Playwright no longer runs in GitHub CI, so nothing else could have said so.
   */
  const showRack = async (page: Page): Promise<void> => {
    await page.getByTestId('panel-button-patterns').click();
  };

  test('⛔⛔ it is THERE, with content, one press from the arrangement', async ({ page }) => {
    await openApp(page);

    // ⛔ **The centre starts on the arrangement**, which is the rule
    // `CENTRE_VIEWS` protects: neither press can leave a producer with nowhere
    // to put a clip.
    await expect(page.getByTestId('region-arrangement')).toBeVisible();
    await expect(page.getByTestId('region-patterns')).toHaveCount(0);

    await showRack(page);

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

  test('⛔⛔ the two titlebar buttons swap the centre, and never empty it', async ({ page }) => {
    // ⛔ **They behave like radio, not like a pair of show/hide toggles.**
    // Pressing *Patterns* puts the rack in the centre and pressing *Arrangement*
    // puts the timeline back; there is no third state in which the centre is
    // empty, which is what lets the arrangement keep its *"no hide button"*
    // rule. ▶ Both directions, because a view a producer can reach and not
    // leave is one they have lost.
    await openApp(page);
    const patterns = page.getByTestId('panel-button-patterns');
    const arrangement = page.getByTestId('panel-button-arrangement');
    await expect(patterns).toBeVisible();
    await expect(arrangement).toBeVisible();

    await patterns.click();
    await expect(page.getByTestId('region-patterns')).toBeVisible();
    await expect(page.getByTestId('region-arrangement')).toHaveCount(0);
    await expect(patterns).toHaveAttribute('aria-pressed', 'true');

    await arrangement.click();
    await expect(page.getByTestId('region-arrangement')).toBeVisible();
    await expect(page.getByTestId('region-patterns')).toHaveCount(0);
    await expect(arrangement).toHaveAttribute('aria-pressed', 'true');
  });

  /**
   * ⛔⛔ **AND THE CHORD REACHES THE SAME SWITCH.**
   *
   * ▶ `Mod`+`2` ran `togglePanel('patterns')` until 2026-09-17 — a preference
   * the frame had stopped reading — so the key was listed in Settings, printed
   * in the Patterns button's own tooltip, and did **nothing a producer could
   * see**. ⚠ In a built page, which is the only place the whole chain from
   * keystroke to region is real.
   */
  test('⛔⛔ Ctrl+2 switches the centre in a built page', async ({ page }) => {
    await openApp(page);
    await expect(page.getByTestId('region-arrangement')).toBeVisible();

    await page.keyboard.press('Control+Digit2');
    await expect(page.getByTestId('region-patterns')).toBeVisible();

    await page.keyboard.press('Control+Digit2');
    await expect(page.getByTestId('region-arrangement')).toBeVisible();
  });

  test('⛔ it can be detached, like every other region', async ({ page }) => {
    // ⚠ `DETACHABLE` is a BIT ORDER shared with Rust, and `window.rs` records
    // what happened when one side changed alone. A detach button that is not
    // there means the new region never joined that list.
    await openApp(page);
    await showRack(page);
    await expect(page.getByTestId('detach-patterns')).toBeVisible();
  });
});
