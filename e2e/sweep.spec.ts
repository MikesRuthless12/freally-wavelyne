import { expect, test } from '@playwright/test';

import { LOCALE_CODES } from '../src/i18n/locales';
import { NO_CURSOR, chooseLanguage, chooseTheme, openApp } from './support';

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
 * ⚠ It runs at 1280×720 — the minimum window Wavelyne supports. German, Russian
 * and Vietnamese are where strings clip, and they clip at the smallest size
 * first.
 */

const THEMES = ['dark', 'light'] as const;

/*
 * ⚠ **The click-until-it-matches loop that used to live here is gone**, and
 * `chooseTheme` in `support.ts` replaced it. The footer's toggle was a
 * three-state cycler, so reaching a named theme meant pressing and re-reading
 * up to three times — with a `poll` in the loop, because the attribute changes
 * at the *midpoint* of the cut rather than on the press. Settings offers the
 * three choices by name, so there is nothing to loop over and nothing to race.
 *
 * ⚠ It still drives the **real control** rather than setting the attribute. If
 * the picker breaks, the sweep goes red instead of screenshotting eighteen
 * locales in a theme no user can reach.
 */

/**
 * English's prose, captured once, so every other locale can be compared to it.
 *
 * ⛔ **The frame, and the frame only.**
 *
 * The first version of this compared all of `main` *including the chrome*, and
 * it could not fail: the theme toggle's own label was part of that text and it
 * read "Theme", "Dark" or "Light" depending on which state the test drove it to
 * — so English-at-system never equalled German-at-dark, whatever the German
 * catalogue said. It passed for a reason that had nothing to do with
 * translation.
 *
 * ⚠ **It moved from `workspace` to `app-frame` on 2026-08-25, and that is safe
 * now for the reason it was not safe then.** The footer that carried the
 * `workspace` region is gone, and with it the theme control that made the
 * chrome unusable as an anchor. What is left inside the frame is six region
 * names and six empty-state sentences — all translated, none of them dependent
 * on any state this sweep drives. It is also several times the prose the old
 * anchor had, which makes the comparison stronger rather than weaker.
 *
 * ⛔ The **status bar is deliberately outside it**. Its line changes with what
 * the pointer is over, and a sweep that clicked through Settings on the way
 * would be comparing hover states rather than translations — the exact shape of
 * the bug this anchor already had once.
 *
 * ⚠ Watched failing, twice: with `de.json` replaced by a copy of `en.json`,
 * and again after the move, to prove the new anchor still catches it.
 */
let englishProse = '';

test.beforeAll(async ({ browser }) => {
  // ⚠ A context of our own, closed explicitly. `browser.newPage()` opens one
  // implicitly and `page.close()` does not close it — a leak for the whole run.
  const context = await browser.newContext();
  const page = await context.newPage();
  await openApp(page);
  englishProse = (await page.getByTestId('app-frame').innerText()).replace(/\s+/g, ' ').trim();
  await context.close();
  if (englishProse === '') throw new Error('the English frame rendered nothing to compare against');
});

for (const locale of LOCALE_CODES) {
  for (const theme of THEMES) {
    test(`${locale} · ${theme}`, async ({ page }, testInfo) => {
      await openApp(page);
      await chooseLanguage(page, locale);
      await chooseTheme(page, theme);

      await expect(page.locator('html')).toHaveAttribute('lang', locale);
      await expect(page.getByTestId('spinning-wordmark')).toBeVisible();
      // ⛔ The strip has to say something in every one of the eighteen. It is
      // outside the prose comparison below — see the note on `englishProse` —
      // so this is the only thing asserting it rendered at all.
      await expect(page.getByTestId('status-hint')).toHaveText(/\S/);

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
        const prose = (await page.getByTestId('app-frame').innerText()).replace(/\s+/g, ' ').trim();
        expect(prose, `${locale}: the frame rendered identically to English`).not.toBe(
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
        body: await page.screenshot({ fullPage: false, style: NO_CURSOR }),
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
    await expect(page.getByTestId('spinning-wordmark')).toBeVisible();
  });
});
