import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

import { LOCALE_CODES } from '../src/i18n/locales';
import { openApp } from './support';

/**
 * The theme and language sweep — **18 locales × 2 themes, screenshotted.**
 *
 * ⛔ The screenshots are the point, and a green sweep nobody looked at is the
 * same as no sweep. CI uploads them as an artifact and THE DEFINITION OF DONE
 * step 5 says they are **downloaded and eyeballed**. What this file can assert
 * on its own is narrower and still worth having: that every locale renders
 * *something*, that nothing overflows the window, and that no string came out
 * as its own key.
 *
 * ⚠ It runs at 1280×720 — the minimum window Ronin supports. German, Russian
 * and Vietnamese are where strings clip, and they clip at the smallest size
 * first.
 */

const THEMES = ['dark', 'light'] as const;

/**
 * Clicks the toggle until `data-theme` reads what we want.
 *
 * ⚠ **It waits for each click to land.** From TASK-019 the theme swap rides the
 * cut and the attribute changes at the **midpoint** of the sweep, ~130 ms after
 * the press. Reading it immediately returns the previous value, so a loop that
 * clicked on a stale read would overshoot the three-state cycle and end up on
 * the theme it started from — a flaky failure that looks like a broken toggle.
 *
 * ⚠ Driving the real control rather than setting the attribute keeps the sweep
 * honest: if the toggle breaks, this goes red instead of screenshotting a theme
 * no user can actually reach.
 */
async function chooseTheme(page: Page, theme: (typeof THEMES)[number]): Promise<void> {
  const root = page.locator('html');
  const toggle = page.getByTestId('theme-toggle');
  // The cycle is system → dark → light → system, so three presses reach any
  // state from any state; the fourth iteration exists only to check the last.
  for (let attempt = 0; attempt < 4; attempt += 1) {
    const current = await root.getAttribute('data-theme');
    if (current === theme) return;
    await toggle.click();
    await expect.poll(() => root.getAttribute('data-theme')).not.toBe(current);
  }
  throw new Error(`could not reach the ${theme} theme`);
}

/**
 * English's prose, captured once, so every other locale can be compared to it.
 *
 * ⛔ **The `workspace` region only**, not the whole `<main>`.
 *
 * The first version of this compared all of `main`, and it could not fail: the
 * theme toggle's own label is part of that text and it reads "Theme", "Dark" or
 * "Light" depending on which state the test drove it to — so English-at-system
 * never equalled German-at-dark, whatever the German catalogue said. It passed
 * for a reason that had nothing to do with translation. Watched failing this
 * time, with `de.json` replaced by a copy of `en.json`.
 *
 * ⚠ It targets a **testid** rather than `<header>`, because from TASK-016 the
 * titlebar is a `<header>` too — the borderless window draws its own — and a
 * bare tag locator matching two elements is a strict-mode failure, not a
 * comparison. `workspace` is the region that carries translated prose and no
 * control whose label depends on any other state.
 */
let englishProse = '';

test.beforeAll(async ({ browser }) => {
  // ⚠ A context of our own, closed explicitly. `browser.newPage()` opens one
  // implicitly and `page.close()` does not close it — a leak for the whole run.
  const context = await browser.newContext();
  const page = await context.newPage();
  await openApp(page);
  englishProse = (await page.getByTestId('workspace').innerText()).replace(/\s+/g, ' ').trim();
  await context.close();
  if (englishProse === '')
    throw new Error('the English workspace rendered nothing to compare against');
});

for (const locale of LOCALE_CODES) {
  for (const theme of THEMES) {
    test(`${locale} · ${theme}`, async ({ page }, testInfo) => {
      await openApp(page);
      await page.getByTestId('language-picker').selectOption(locale);
      await chooseTheme(page, theme);

      await expect(page.locator('html')).toHaveAttribute('lang', locale);
      await expect(page.getByTestId('app-name')).toBeVisible();

      // ⛔ A missing key renders as the key itself — `app.noDownloads` on
      // screen instead of a sentence. It is silent, it looks like a styling
      // bug, and this is the cheapest place to catch it.
      const text = (await page.locator('main').innerText()).replace(/\s+/g, ' ');
      expect(text, `${locale}: a translation key leaked into the UI`).not.toMatch(
        /\b(?:app|theme|language)\.[a-zA-Z]+\b/,
      );
      expect(text.trim().length, `${locale}: the window rendered almost nothing`).toBeGreaterThan(
        40,
      );

      // ⛔ An assertion that CAN fail. `fallbackLng` means a locale whose
      // catalogue is missing — or is a copy of English — renders in English and
      // looks perfect, and nothing else in this suite would notice.
      if (locale !== 'en') {
        const prose = (await page.getByTestId('workspace').innerText()).replace(/\s+/g, ' ').trim();
        expect(prose, `${locale}: the workspace rendered identically to English`).not.toBe(
          englishProse,
        );
      }

      // ⛔ The page body must never scroll horizontally. A DAW window is a
      // fixed frame; a horizontal scrollbar means a string pushed the layout
      // wider than the window, which is what German at 150 % does first.
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(
        overflow,
        `${locale} · ${theme}: the layout is ${overflow}px too wide`,
      ).toBeLessThanOrEqual(0);

      await testInfo.attach(`${locale}-${theme}.png`, {
        body: await page.screenshot({ fullPage: false }),
        contentType: 'image/png',
      });
    });
  }
}

test.describe('reduced motion', () => {
  test('is a different path, not a faster one', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await openApp(page);

    // The floor in `tokens.css`: every duration token collapses to zero, so a
    // component that forgets to check the preference still cannot animate.
    const TOKENS = [
      '--duration-fast',
      '--duration-generate',
      '--duration-cut',
      '--duration-splash',
    ];
    const durations = await page.evaluate((tokens) => {
      const style = getComputedStyle(document.documentElement);
      return tokens.map((token) => style.getPropertyValue(token).trim());
    }, TOKENS);

    // ⚠ Assert the **value**, not its spelling. Chromium normalises `0ms` to
    // `0s` on the way back out of `getPropertyValue`, so a string comparison
    // fails on a token that is correctly zero — and the obvious "fix" is to
    // write `0s` into `tokens.css`, which would be a real change made to
    // satisfy a test that was wrong.
    const milliseconds = durations.map((value) => {
      const match = /^([\d.]+)(ms|s)$/.exec(value);
      return match === null ? Number.NaN : Number(match[1]) * (match[2] === 's' ? 1000 : 1);
    });
    expect(milliseconds, `durations under reduced motion: ${durations.join(', ')}`).toEqual([
      0, 0, 0, 0,
    ]);

    // …and the window still works. A reduced-motion path that renders nothing
    // is not an accessibility feature.
    await expect(page.getByTestId('app-name')).toBeVisible();
  });
});
