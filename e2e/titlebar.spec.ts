import { expect, test, type Page } from '@playwright/test';

import { chooseTheme, openApp } from './support';

/**
 * TASK-208 — **the title bar is dark in dark mode, and carries no title.**
 *
 * - ⛔ The bar is painted from the theme (`--color-bg`), so it follows the
 *   choice: dark in dark, light in light — sampled here, not argued.
 * - ⛔ **No title.** The turning wordmark IS the title (owner, 2026-09-16), so
 *   no other text in the bar names the product. `tauri.conf.json`'s `title`
 *   stays, for the taskbar, and is never drawn in the window.
 *
 * ⚠ A detached panel's bar follows the same theme by the same token; it is a
 * Tauri window, so it is sampled over CDP in the shipped app rather than here.
 */

/** The bar's painted background and the page ground, as the browser resolves them. */
const paint = (page: Page) =>
  page.getByTestId('titlebar').evaluate((bar) => {
    const probe = document.createElement('div');
    probe.style.background = 'var(--color-bg)';
    document.body.append(probe);
    const ground = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return { bar: getComputedStyle(bar).backgroundColor, ground };
  });

/** Relative luminance of an `rgb(…)` / `rgba(…)` colour, 0 (black) to 1 (white). */
function luminance(colour: string): number {
  const [r = 0, g = 0, b = 0] = (colour.match(/[\d.]+/g) ?? []).map(Number);
  const lin = (c: number) => {
    const v = c / 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

test.describe('the title bar', () => {
  test('is dark in dark mode and light in light mode', async ({ page }) => {
    await openApp(page);

    await chooseTheme(page, 'dark');
    const dark = await paint(page);
    expect(dark.bar).toBe(dark.ground);
    expect(luminance(dark.bar)).toBeLessThan(0.1);

    await chooseTheme(page, 'light');
    const light = await paint(page);
    expect(light.bar).toBe(light.ground);
    expect(luminance(light.bar)).toBeGreaterThan(0.5);
  });

  test('carries no title — the turning wordmark is the only name in it', async ({ page }) => {
    await openApp(page);
    const words = await page.getByTestId('titlebar').evaluate((bar) => {
      const out: string[] = [];
      const walker = document.createTreeWalker(bar, NodeFilter.SHOW_TEXT);
      for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
        // ⚠ Inside the wordmark the name is the point; anywhere else it is a title.
        if (node.parentElement?.closest('[data-testid="spinning-wordmark"]')) continue;
        const text = node.textContent?.trim() ?? '';
        if (text !== '') out.push(text);
      }
      return out;
    });
    for (const word of words) {
      // ⚠ `Wavelyne` first: written the other way round, the names gate reads
      // the alternation as a misspelt product name.
      expect(word, `the bar draws "${word}"`).not.toMatch(/Wavelyne|Freally/i);
    }
    // ⚠ And the wordmark is there, so the check above is not passing on an empty bar.
    await expect(page.getByTestId('spinning-wordmark')).toBeVisible();
  });
});
