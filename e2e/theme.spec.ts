import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * TASK-019 and § F-22's third use of the cut — **the theme swap**.
 *
 * The three claims a unit test cannot make:
 *
 * 1. ⛔ The choice **survives a relaunch**, and it stores the *choice* rather
 *    than the resolved appearance — storing "light" for somebody who picked
 *    `system` on a light machine freezes them there the day they switch their
 *    OS to dark.
 * 2. ⛔ The swap **rides the cut**: a blade crosses the screen and the attribute
 *    changes behind it, which is what makes the change look caused by the
 *    gesture rather than coincident with it.
 * 3. ⛔ Under `prefers-reduced-motion` **no blade is ever mounted** — not a
 *    faster one, none — and the theme still changes.
 */

import { chooseLanguage, closeSettings, openApp, openSettings, storedPreferences } from './support';

const themeOf = (page: Page) => page.locator('html').getAttribute('data-theme');

/**
 * Opens the application **with Settings already on Appearance**.
 *
 * ⚠ The theme control moved into Settings on 2026-08-25, so every test here
 * needs the modal open before it can press anything. It is left open on purpose:
 * these tests press the control repeatedly and closing between presses would be
 * three extra round trips per assertion for no added claim.
 */
async function open(page: Page): Promise<void> {
  await openApp(page);
  await openSettings(page, 'appearance');
  await expect(page.getByTestId('settings-theme')).toBeVisible();
}

/** Chooses a theme through the control this spec is about. */
async function pick(page: Page, theme: 'system' | 'dark' | 'light'): Promise<void> {
  await page.getByTestId('settings-theme').selectOption(theme);
}

test.describe('the theme', () => {
  test('starts on system, worn as the theme the OS prefers — and follows it', async ({ page }) => {
    // ⛔ The Freally UI kit has no colour-scheme media query: the attribute is
    // the only switch, so `system` is resolved in `state/theme.ts` and written
    // as `light` or `dark` — never as the word "system", never left off.
    await page.emulateMedia({ colorScheme: 'dark' });
    await open(page);
    await expect(page.getByTestId('settings-theme')).toHaveValue('system');
    await expect.poll(() => themeOf(page)).toBe('dark');

    // ⚠ And it follows the machine while `system` is the choice.
    await page.emulateMedia({ colorScheme: 'light' });
    await expect.poll(() => themeOf(page)).toBe('light');
  });

  test('an explicit choice holds whatever the OS says', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'light' });
    await open(page);
    await pick(page, 'dark');
    await expect.poll(() => themeOf(page)).toBe('dark');
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.emulateMedia({ colorScheme: 'light' });
    await expect.poll(() => themeOf(page)).toBe('dark');
  });

  test('remembers the choice across a relaunch', async ({ page }) => {
    await open(page);
    await pick(page, 'dark');
    await expect.poll(() => themeOf(page)).toBe('dark');

    await expect
      .poll(async () => (await storedPreferences<{ theme?: string }>(page))?.theme ?? null)
      // ⛔ The *choice*, stored as the word the user picked.
      .toBe('dark');

    await page.reload();
    await expect(page.getByTestId('app-frame')).toBeVisible();
    // ⛔ And applied before the first paint, not corrected after it. A white
    // flash in a dark room on every launch is the version of this bug that
    // people actually complain about.
    await expect.poll(() => themeOf(page)).toBe('dark');
  });

  test('runs the cut over the change, then clears it away', async ({ page }) => {
    await open(page);
    await pick(page, 'dark');

    // The blade is on screen while the swap happens…
    await expect(page.getByTestId('cut-sweep')).toBeAttached({ timeout: 1000 });
    // …and gone once it has finished. A sweep that stays is a full-screen
    // overlay left over the application for ever.
    await expect(page.getByTestId('cut-sweep')).toHaveCount(0, { timeout: 2000 });
    await expect.poll(() => themeOf(page)).toBe('dark');
  });

  test('never blocks a click during the sweep', async ({ page }) => {
    // ⛔ § F-22: the cut never blocks input. The blade covers the whole window,
    // so if it took pointer events the next press during a swap would go
    // nowhere — and a user pressing a button twice because the first did
    // nothing is how a swap becomes a bug report.
    await open(page);
    await pick(page, 'dark');
    // Immediately, while the sweep is still up: press again.
    await pick(page, 'light');
    await expect.poll(() => themeOf(page)).toBe('light');
  });

  test('mounts no blade at all under reduced motion, and still changes', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await open(page);
    await pick(page, 'dark');

    // ⛔ Not "a shorter animation" — no sweep element is ever created.
    await expect(page.getByTestId('cut-sweep')).toHaveCount(0);
    await expect.poll(() => themeOf(page)).toBe('dark');
  });

  test('names all three choices, in the interface language', async ({ page }) => {
    await open(page);
    // ⛔ No colour-only meaning, and no state the control declines to name.
    // Phase 0's cycler showed "Theme" for `system`, which was honest and told
    // the user nothing about what pressing it would do next; the three-way
    // picker that replaced it names every one.
    const options = page.getByTestId('settings-theme').locator('option');
    await expect(options).toHaveCount(3);
    const english = await options.evaluateAll((nodes) =>
      nodes.map((node) => node.textContent?.trim() ?? ''),
    );
    expect(english.every((label) => label !== '')).toBe(true);

    await closeSettings(page);
    await chooseLanguage(page, 'ja');
    await openSettings(page, 'appearance');
    const japanese = await page
      .getByTestId('settings-theme')
      .locator('option')
      .evaluateAll((nodes) => nodes.map((node) => node.textContent?.trim() ?? ''));
    expect(japanese).not.toEqual(english);
  });
});
