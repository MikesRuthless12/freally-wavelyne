import { expect, test } from '@playwright/test';

import { LOCALE_CODES, PICKER_ORDER } from '../src/i18n/locales';
import { openApp } from './support';

/**
 * The first end-to-end test that has ever existed for this product.
 *
 * It asserts three things, and they are the three the whole Phase 0 spine
 * rests on: the window renders at all, the theme swap reaches the document,
 * and the language picker's order is what the charter says it is.
 */

test.describe('the window', () => {
  test('renders', async ({ page }) => {
    await openApp(page);

    await expect(page.getByTestId('app-name')).toHaveText('Freally Ronin');

    // ⛔ Charter rule 5 belongs in the product, not only in the README. If this
    // line ever disappears before v1.0.0, that is a promise quietly withdrawn.
    await expect(page.getByTestId('no-downloads')).toBeVisible();
    await expect(page.getByTestId('no-downloads')).toContainText('1.0.0');
  });

  test('paints a background rather than leaving the page transparent', async ({ page }) => {
    await openApp(page);
    const background = await page.evaluate(() => getComputedStyle(document.body).backgroundColor);
    expect(background).not.toBe('rgba(0, 0, 0, 0)');
    expect(background).not.toBe('transparent');
  });
});

test.describe('the theme toggle', () => {
  test('switches data-theme, and starts with the attribute absent', async ({ page }) => {
    await openApp(page);
    const root = page.locator('html');
    const toggle = page.getByTestId('theme-toggle');

    // ⛔ "system" is the ABSENCE of the attribute, not `data-theme="system"`.
    // `tokens.css` resolves the OS preference through
    // `:root:not([data-theme])`, so writing the word would silently disable the
    // light theme for everyone who never touches this button.
    await expect(root).not.toHaveAttribute('data-theme', /.*/);

    await toggle.click();
    await expect(root).toHaveAttribute('data-theme', 'dark');

    await toggle.click();
    await expect(root).toHaveAttribute('data-theme', 'light');

    // …and back to system, which means the attribute is gone again.
    await toggle.click();
    await expect(root).not.toHaveAttribute('data-theme', /.*/);
  });

  test('actually changes the colours', async ({ page }) => {
    // A toggle that sets an attribute nothing reads is a toggle that does
    // nothing, and the attribute assertions above would still pass.
    await openApp(page);
    const root = page.locator('html');
    const background = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);

    // ⚠ **Wait for the swap to land before reading the colour.** From TASK-019
    // the theme rides the cut and the attribute changes at the *midpoint* of the
    // sweep, ~130 ms after the press. This test read the background immediately
    // after each click, so under CI's timing both reads could land on the same
    // theme and it failed intermittently — a real flake, in a test that was
    // right when it was written and was quietly invalidated by a later task.
    await page.getByTestId('theme-toggle').click();
    await expect(root).toHaveAttribute('data-theme', 'dark');
    const dark = await background();

    await page.getByTestId('theme-toggle').click();
    await expect(root).toHaveAttribute('data-theme', 'light');
    const light = await background();

    expect(dark).not.toBe(light);
  });

  test('says what it does, in the accessibility tree', async ({ page }) => {
    await openApp(page);
    const toggle = page.getByTestId('theme-toggle');
    const label = await toggle.getAttribute('aria-label');
    expect(label?.trim()).toBeTruthy();
    // ⛔ No colour-only meaning: the button names the theme as well as drawing
    // an icon for it.
    await expect(toggle).toHaveText(/\S/);
  });
});

test.describe('the language picker', () => {
  test('lists English first and the other 17 alphabetically', async ({ page }) => {
    await openApp(page);
    const options = page.getByTestId('language-picker').locator('option');

    await expect(options).toHaveCount(18);

    const values = await options.evaluateAll((nodes) =>
      nodes.map((node) => (node as HTMLOptionElement).value),
    );
    expect(values[0]).toBe('en');
    const rest = values.slice(1);
    expect(rest).toEqual([...rest].sort((a, b) => a.localeCompare(b)));
    // The rendered order is the derived order, not a second opinion about it.
    expect(values).toEqual([...LOCALE_CODES]);
  });

  test('names each language in itself', async ({ page }) => {
    await openApp(page);
    const labels = await page
      .getByTestId('language-picker')
      .locator('option')
      .evaluateAll((nodes) => nodes.map((node) => node.textContent?.trim() ?? ''));
    expect(labels).toEqual(PICKER_ORDER.map((locale) => locale.nativeName));
  });

  test('changes the interface language, and the document with it', async ({ page }) => {
    await openApp(page);
    const english = await page.getByTestId('no-downloads').textContent();

    await page.getByTestId('language-picker').selectOption('ja');
    await expect(page.locator('html')).toHaveAttribute('lang', 'ja');
    await expect(page.getByTestId('no-downloads')).not.toHaveText(english ?? '');

    // ⚠ RTL is real. Arabic must flip the document's direction, not merely its
    // words — `lang` without `dir` is how an Arabic UI renders left to right.
    await page.getByTestId('language-picker').selectOption('ar');
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');

    await page.getByTestId('language-picker').selectOption('en');
    await expect(page.locator('html')).toHaveAttribute('dir', 'ltr');
  });
});

test.describe('the charter, in the shipped page', () => {
  test('loads nothing from anywhere but itself', async ({ page }) => {
    // ⛔ Charter rule 3. A font CDN, an analytics beacon or a remote image
    // would each show up here as a request to a host that is not the preview
    // server — and each is the kind of thing that arrives with a dependency
    // rather than with a decision.
    const foreign: string[] = [];
    page.on('request', (request) => {
      const url = new URL(request.url());
      if (url.hostname !== '127.0.0.1' && url.hostname !== 'localhost') {
        foreign.push(request.url());
      }
    });

    await openApp(page);
    await page.getByTestId('theme-toggle').click();
    await page.getByTestId('language-picker').selectOption('zh-CN');
    await page.waitForLoadState('networkidle');

    expect(foreign, `the page reached outside itself:\n${foreign.join('\n')}`).toEqual([]);
  });
});
