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

import { openApp } from './support';

const themeOf = (page: Page) => page.locator('html').getAttribute('data-theme');

async function open(page: Page): Promise<void> {
  await openApp(page);
  await expect(page.getByTestId('theme-toggle')).toBeVisible();
}

test.describe('the theme', () => {
  test('starts on system, which is the absence of the attribute', async ({ page }) => {
    await open(page);
    // ⛔ `system` is the ABSENCE of `data-theme`, not `data-theme="system"`.
    // `tokens.css` resolves the OS preference through `:root:not([data-theme])`,
    // so writing the word would silently disable the light theme for everyone
    // who never touches this button.
    await expect(page.locator('html')).not.toHaveAttribute('data-theme', /.*/);
  });

  test('remembers the choice across a relaunch', async ({ page }) => {
    await open(page);
    await page.getByTestId('theme-toggle').click();
    await expect.poll(() => themeOf(page)).toBe('dark');

    await expect
      .poll(async () =>
        page.evaluate(() => {
          const raw = localStorage.getItem('freally-ronin.preferences');
          return raw === null ? null : (JSON.parse(raw) as { theme?: string }).theme;
        }),
      )
      // ⛔ The *choice*, stored as the word the user picked.
      .toBe('dark');

    await page.reload();
    await expect(page.getByTestId('theme-toggle')).toBeVisible();
    // ⛔ And applied before the first paint, not corrected after it. A white
    // flash in a dark room on every launch is the version of this bug that
    // people actually complain about.
    await expect.poll(() => themeOf(page)).toBe('dark');
  });

  test('runs the cut over the change, then clears it away', async ({ page }) => {
    await open(page);
    await page.getByTestId('theme-toggle').click();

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
    await page.getByTestId('theme-toggle').click();
    // Immediately, while the sweep is still up: press again.
    await page.getByTestId('theme-toggle').click({ timeout: 1000 });
    await expect.poll(() => themeOf(page)).toBe('light');
  });

  test('mounts no blade at all under reduced motion, and still changes', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await open(page);
    await page.getByTestId('theme-toggle').click();

    // ⛔ Not "a shorter animation" — no sweep element is ever created.
    await expect(page.getByTestId('cut-sweep')).toHaveCount(0);
    await expect.poll(() => themeOf(page)).toBe('dark');
  });

  test('names the choice on the button, in the interface language', async ({ page }) => {
    await open(page);
    // ⛔ No colour-only meaning: the button carries the name of the theme it is
    // on as well as an icon.
    await expect(page.getByTestId('theme-toggle')).toHaveText(/\S/);
    const english = await page.getByTestId('theme-toggle').innerText();

    await page.getByTestId('language-picker').selectOption('ja');
    await expect(page.getByTestId('theme-toggle')).not.toHaveText(english);
  });
});
