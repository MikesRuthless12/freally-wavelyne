import { expect, test } from '@playwright/test';

import { LOCALE_CODES, PICKER_ORDER } from '../src/i18n/locales';
import {
  chooseLanguage,
  closeSettings,
  offOrigin,
  openApp,
  openSettings,
  recordRequests,
} from './support';

/**
 * The first end-to-end test that has ever existed for this product.
 *
 * It asserts three things, and they are the three the whole Phase 0 spine
 * rests on: the window renders at all, the theme swap reaches the document,
 * and the language picker's order is what the charter says it is.
 *
 * ⚠ **Every control this file drives moved on 2026-08-25.** The footer that
 * carried the theme cycler, the language `<select>` and the build line is gone;
 * the identity is on the titlebar, the two controls are in Settings, and the
 * bottom of the window is a status strip. What is asserted has not changed —
 * only where the test has to go to press it, which is where a user has to go.
 */

test.describe('the window', () => {
  test('names itself and the build it is', async ({ page }) => {
    await openApp(page);

    // ⛔ **The version is part of the identity, and it is asserted as a shape.**
    // A literal `0.0.1` here makes the release that bumps the version fail a
    // smoke test, and the obvious fix is to edit the number — which finds
    // nothing and teaches nobody anything.
    // ▶ Read off the mark's `aria-label`. The visible text is ten stacked
    // copies of it, one per extrusion layer, so a text assertion would match
    // all ten; the label is the single announced identity.
    await expect(page.getByTestId('spinning-wordmark')).toHaveAttribute(
      'aria-label',
      /^Freally Wavelyne v\d+\.\d+\.\d+/,
    );
    // ⛔ And it is a real version. Outside Tauri there is no `build_info` to
    // ask, so this is the one assertion that proves the build-time fallback
    // exists at all — without it the bar reads "vundefined" in the browser.
    await expect(page.getByTestId('spinning-wordmark')).not.toHaveAttribute(
      'aria-label',
      /undefined/,
    );
  });

  test('⛔ still says there are no downloads before 1.0.0', async ({ page }) => {
    // ⛔ Charter rule 5 belongs in the product, not only in the README. It used
    // to be a line in the footer; the footer is gone, so it is asserted where it
    // now lives. If this disappears before v1.0.0, that is a promise quietly
    // withdrawn.
    await openApp(page);
    await openSettings(page, 'about');
    await expect(page.getByTestId('about-no-downloads')).toBeVisible();
    await expect(page.getByTestId('about-no-downloads')).toContainText('1.0.0');
    await closeSettings(page);
  });

  test('paints a background rather than leaving the page transparent', async ({ page }) => {
    await openApp(page);
    const background = await page.evaluate(() => getComputedStyle(document.body).backgroundColor);
    expect(background).not.toBe('rgba(0, 0, 0, 0)');
    expect(background).not.toBe('transparent');
  });
});

/**
 * The strip that replaced the footer.
 *
 * ⛔ **The claim is that it says what a control does, which is the whole reason
 * it exists.** Playwright is the only place this can be checked end to end: it
 * needs a real pointer over a real element, and the mechanism is a delegated
 * listener on the document rather than a prop the component test could pass.
 */
test.describe('the status bar', () => {
  test('spans the whole window and says something when nothing is hovered', async ({ page }) => {
    await openApp(page);
    const bar = page.getByTestId('status-bar');
    await expect(bar).toBeVisible();
    await expect(page.getByTestId('status-hint')).toHaveText(/\S/);

    // ⛔ Owner's rule: *"the status bar should run all the way across the bottom
    // of the app"*. Measured, because "it looks like it does" is exactly the
    // claim a screenshot cannot settle at every width.
    const gap = await bar.evaluate((node) => {
      const box = node.getBoundingClientRect();
      return {
        left: box.left,
        right: document.documentElement.clientWidth - box.right,
        bottom: document.documentElement.clientHeight - box.bottom,
      };
    });
    expect(Math.abs(gap.left), 'the strip does not reach the leading edge').toBeLessThanOrEqual(1);
    expect(Math.abs(gap.right), 'the strip does not reach the trailing edge').toBeLessThanOrEqual(
      1,
    );
    expect(Math.abs(gap.bottom), 'the strip is not at the bottom').toBeLessThanOrEqual(1);
  });

  test('⛔ is a thin strip that is still readable', async ({ page }) => {
    await openApp(page);
    const measured = await page.getByTestId('status-hint').evaluate((node) => ({
      barHeight: (node.parentElement as HTMLElement).getBoundingClientRect().height,
      fontSize: Number.parseFloat(getComputedStyle(node).fontSize),
    }));
    // ⚠ Both halves of the owner's instruction, as numbers: *"it should be a
    // small strip, but ensure that the end user can read everything in it"*.
    // A strip under 28 px is thin; type at or above 12 px is body copy rather
    // than the `--text-micro` tier `tokens.css` reserves for numbers.
    expect(measured.barHeight, 'the strip is not thin any more').toBeLessThanOrEqual(28);
    expect(measured.fontSize, 'the strip is too small to read').toBeGreaterThanOrEqual(12);
  });

  test('says what the pointer is over, and goes back to idle after', async ({ page }) => {
    await openApp(page);
    const line = page.getByTestId('status-hint');
    const idle = await line.textContent();

    await page.getByTestId('panel-button-mixer').hover();
    await expect(line).not.toHaveText(idle ?? '');
    // The hint names the region the button toggles, which is what "what does
    // this do" means for a row of glyphs with no words on them.
    await expect(line).toContainText('Mixer');

    // ⛔ Off the row and onto the window's own ground: the strip must let go.
    await page.getByTestId('region-arrangement').hover();
    await expect(line).not.toContainText('Mixer');
  });

  test('⛔ every hint is translated, not just the English one', async ({ page }) => {
    await openApp(page);
    const line = page.getByTestId('status-hint');

    await page.getByTestId('panel-button-mixer').hover();
    const english = await line.textContent();

    await chooseLanguage(page, 'ja');
    await page.getByTestId('panel-button-mixer').hover();
    // ⛔ Owner's rule: *"everything in the small strip should be translated"*.
    // A `data-hint` built from an untranslated literal would pass every other
    // test in this file and fail exactly here.
    await expect(line).not.toHaveText(english ?? '');
    await expect(line).toContainText('ミキサー');
  });

  test('follows the keyboard as well as the pointer', async ({ page }) => {
    await openApp(page);
    const line = page.getByTestId('status-hint');
    // ⛔ Wavelyne's commitment is *full* keyboard operation. A status bar that only
    // answers to a mouse is blank for exactly the people who most need to be
    // told what the control they have landed on does.
    await page.getByTestId('window-close').focus();
    await expect(line).toContainText(/close/i);
  });
});

test.describe('the theme', () => {
  test('switches data-theme, and starts on the theme the OS prefers', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'light' });
    await openApp(page);
    const root = page.locator('html');

    // ⛔ "system" is resolved and WRITTEN — the Freally UI kit has no
    // colour-scheme media query, so the attribute is the only switch there is.
    await expect(root).toHaveAttribute('data-theme', 'light');

    await openSettings(page, 'appearance');
    await page.getByTestId('settings-theme').selectOption('dark');
    await expect(root).toHaveAttribute('data-theme', 'dark');

    await page.getByTestId('settings-theme').selectOption('light');
    await expect(root).toHaveAttribute('data-theme', 'light');

    await page.getByTestId('settings-theme').selectOption('dark');
    // ⛔ **Dark first, and seen to land.** The swap writes `data-theme` at the
    // cut's midpoint, and choosing `system` straight after cancels that write —
    // so the attribute was still `light` from the step above, and the check
    // below passed on its first poll whether `system` resolved or not (DoD
    // review, 2026-10-09). From `dark`, `light` can only come from `system`.
    await expect(root).toHaveAttribute('data-theme', 'dark');
    await page.getByTestId('settings-theme').selectOption('system');
    await expect(root).toHaveAttribute('data-theme', 'light');
    await closeSettings(page);
  });

  test('actually changes the colours', async ({ page }) => {
    // A control that sets an attribute nothing reads is a control that does
    // nothing, and the attribute assertions above would still pass.
    await openApp(page);
    const background = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);

    await openSettings(page, 'appearance');
    await page.getByTestId('settings-theme').selectOption('dark');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    const dark = await background();

    await page.getByTestId('settings-theme').selectOption('light');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
    const light = await background();
    await closeSettings(page);

    expect(dark).not.toBe(light);
  });

  test('⛔ is reachable from nowhere but Settings', async ({ page }) => {
    // ⛔ Owner's decision, 2026-08-25: one theme control and one language
    // control, both in Settings. A second pair in the chrome is what this
    // replaced, and the language half of it had already shipped a real bug —
    // one picker persisted the choice and the other silently did not.
    await openApp(page);
    await expect(page.getByTestId('settings')).toHaveCount(0);
    await expect(page.getByTestId('settings-theme')).toHaveCount(0);
    await expect(page.getByTestId('settings-language')).toHaveCount(0);
  });
});

test.describe('the language picker', () => {
  test('lists English first and the other 17 alphabetically', async ({ page }) => {
    await openApp(page);
    await openSettings(page, 'language');
    const options = page.getByTestId('settings-language').locator('option');

    await expect(options).toHaveCount(18);

    const values = await options.evaluateAll((nodes) =>
      nodes.map((node) => (node as HTMLOptionElement).value),
    );
    expect(values[0]).toBe('en');
    const rest = values.slice(1);
    expect(rest).toEqual([...rest].sort((a, b) => a.localeCompare(b)));
    // The rendered order is the derived order, not a second opinion about it.
    expect(values).toEqual([...LOCALE_CODES]);
    await closeSettings(page);
  });

  test('names each language in itself', async ({ page }) => {
    await openApp(page);
    await openSettings(page, 'language');
    const labels = await page
      .getByTestId('settings-language')
      .locator('option')
      .evaluateAll((nodes) => nodes.map((node) => node.textContent?.trim() ?? ''));
    expect(labels).toEqual(PICKER_ORDER.map((locale) => locale.nativeName));
    await closeSettings(page);
  });

  test('changes the interface language, and the document with it', async ({ page }) => {
    await openApp(page);
    // ⛔⛔ **THE TAGLINE WAS THE PROBE HERE AND IT IS GONE** — removed from the
    // titlebar on the owner's instruction, 2026-09-16. This needs some piece of
    // translated prose that is always on screen, and the arrangement's empty
    // state is one. ⚠ Deliberately NOT the wordmark: it is a brand and is not
    // translated, so it would pass this test in every language by standing still.
    const prose = page.getByTestId('arrangement-empty');
    const english = await prose.textContent();

    await chooseLanguage(page, 'ja');
    await expect(prose).not.toHaveText(english ?? '');

    // ⚠ RTL is real. Arabic must flip the document's direction, not merely its
    // words — `lang` without `dir` is how an Arabic UI renders left to right.
    await chooseLanguage(page, 'ar');
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');

    await chooseLanguage(page, 'en');
    await expect(page.locator('html')).toHaveAttribute('dir', 'ltr');
  });
});

test.describe('the charter, in the shipped page', () => {
  test('loads nothing from anywhere but itself', async ({ page, baseURL }) => {
    // ⛔ Charter rule 3. A font CDN, an analytics beacon or a remote image
    // would each show up here as a request to a host that is not the preview
    // server — and each is the kind of thing that arrives with a dependency
    // rather than with a decision.
    //
    // ⚠ `recordRequests` + `offOrigin`, the suite's one copy: it records
    // websockets too, and its allowlist is this ORIGIN rather than two
    // hostnames — so another port on localhost is foreign here as well.
    const asked = recordRequests(page);

    await openApp(page);
    await openSettings(page, 'appearance');
    await page.getByTestId('settings-theme').selectOption('light');
    await openSettings(page, 'language');
    await page.getByTestId('settings-language').selectOption('zh-CN');
    await closeSettings(page);
    await page.waitForLoadState('networkidle');

    const foreign = offOrigin(asked, baseURL);
    expect(foreign, `the page reached outside itself:\n${foreign.join('\n')}`).toEqual([]);
  });
});
