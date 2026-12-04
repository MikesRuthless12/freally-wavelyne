import { expect, test, type Page } from '@playwright/test';

import { closeSettings, openApp, openSettings, storedPreferences } from './support';

/**
 * The turning title under the motion settings — Settings ▸ Appearance ▸ Speed
 * and Reduced motion, the Freally family's pair (Freally Flipcopy's
 * `e2e/motion.spec.ts`, ported).
 *
 * - ▶ **Reduce lays it flat** (owner, 2026-10-06: *"when you click the
 *   'Reduce' button … it actually straightens the titlebar label so that it is
 *   flat, instead of kind of tilted"*; TASK-F01): with reduced motion — the
 *   producer's or the system's — the wordmark stops square to the viewer.
 * - ⛔⛔ **And since 2026-11-22 it never turns** (TASK-679O, the fleet's rule:
 *   nothing moves while idle; *"The family's turning wordmark stands still,
 *   facing front"*): held flat and square at every setting. *Quick* (TASK-F02)
 *   no longer reaches it; it speeds the stage's camera and the sheets' turn.
 */

const SPIN = '.wavelyne-wordmark__spin';

/** The stored motion pair, as much of it as has been written. */
const storedMotion = async (page: Page) =>
  (await storedPreferences<{ motion?: { speed?: string; reduce?: string } }>(page))?.motion;

/** The wordmark's animation, if any: its name and its duration. */
const turn = (page: Page) =>
  page.locator(SPIN).evaluate((el) => {
    const style = getComputedStyle(el);
    return { duration: style.animationDuration, name: style.animationName };
  });

/** Chooses one of the two motion settings, and closes Settings again. */
async function chooseMotion(
  page: Page,
  testId: 'settings-speed' | 'settings-reduce',
  value: string,
): Promise<void> {
  await openSettings(page, 'appearance');
  await page.getByTestId(testId).selectOption(value);
  await closeSettings(page);
}

/**
 * ⛔ **Held flat and still**: no turn running, and a transform that is
 * `rotateY(0)` — no foreshortening at all, flat and level — which stays put.
 */
async function expectTitleHeld(page: Page): Promise<void> {
  const spin = page.locator(SPIN);
  await expect.poll(async () => (await turn(page)).name).toBe('none');
  const matrix = await spin.evaluate((el) => {
    const m = new DOMMatrixReadOnly(getComputedStyle(el).transform);
    return [m.m11, m.m13, m.m31, m.m33];
  });
  expect(matrix[0]).toBeCloseTo(1, 6);
  expect(matrix[1]).toBeCloseTo(0, 6);
  expect(matrix[2]).toBeCloseTo(0, 6);
  expect(matrix[3]).toBeCloseTo(1, 6);
  const first = await spin.evaluate((el) => getComputedStyle(el).transform);
  await page.waitForTimeout(600);
  expect(await spin.evaluate((el) => getComputedStyle(el).transform)).toBe(first);
}

test.describe('the title and the motion settings', () => {
  test('stands still by default, flat and square to the viewer', async ({ page }) => {
    await openApp(page);
    await expectTitleHeld(page);
    await expect(page.locator('html')).not.toHaveAttribute('data-motion', /.*/);
    await expect(page.locator('html')).not.toHaveAttribute('data-speed', /.*/);
  });

  test('Reduce keeps it flat, square to the viewer — not tilted', async ({ page }) => {
    await openApp(page);
    await chooseMotion(page, 'settings-reduce', 'reduce');
    await expect(page.locator('html')).toHaveAttribute('data-motion', 'reduce');
    await expectTitleHeld(page);
    // ⛔ And it is remembered — the choice is saved per machine. ⚠ Only the
    // field that moved is written (`update` sends the parts of an object that
    // changed — #15), so the poll reads that field, not the whole pair.
    await expect.poll(async () => (await storedMotion(page))?.reduce ?? null).toBe('reduce');
  });

  test('the system’s reduced motion keeps it flat as well', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await openApp(page);
    await expectTitleHeld(page);
  });

  test('Quick leaves it still', async ({ page }) => {
    await openApp(page);
    await chooseMotion(page, 'settings-speed', 'quick');
    await expect(page.locator('html')).toHaveAttribute('data-speed', 'quick');
    await expectTitleHeld(page);
    await chooseMotion(page, 'settings-speed', 'normal');
    await expect(page.locator('html')).not.toHaveAttribute('data-speed', /.*/);
  });

  test('a saved choice is worn from the first frame after a relaunch', async ({ page }) => {
    await openApp(page);
    await chooseMotion(page, 'settings-speed', 'quick');
    await expect.poll(async () => (await storedMotion(page))?.speed ?? null).toBe('quick');
    await page.reload();
    await expect(page.getByTestId('app-frame')).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('data-speed', 'quick');
  });
});
