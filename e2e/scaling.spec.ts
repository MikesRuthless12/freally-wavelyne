import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * ⛔⛔ **HiDPI, OS SCALING, AND THE LANGUAGES THAT CLIP FIRST** — TASK-144, and
 * the two halves of TASK-149 the locale sweep does not reach.
 *
 * ▶ TASK-144: *"Tested at 125 % and 150 %, which is where clipped strings appear
 * — especially in German, Russian and Vietnamese."* ▶ TASK-149: *"RTL correct,
 * no clipped strings at 150 %."*
 *
 * # ⛔ WHAT "150 %" MEANS HERE, AND WHY IT IS A VIEWPORT
 *
 * ⚠ **OS display scaling does not make the app's CSS pixels bigger — it makes
 * the VIEWPORT SMALLER in CSS pixels.** A 1920-wide screen at 150 % hands the
 * webview 1280 CSS px. So "run it at 150 %" is *"run it in the viewport 150 %
 * leaves you"*, and that is a thing Playwright can do exactly.
 *
 * ⛔ **And it compounds with Wavelyne's own factor**, which is derived from the
 * window's width — `scaleFor(width) = clamp(width / 1440, 0.85, 1.35)`. So a
 * narrower window is smaller geometry AND the type only shrinks at 60 % of that
 * rate (`TYPE_RATE`), which is precisely the regime where text outgrows the
 * boxes drawn for it. ▶ That is why this file tests small viewports rather than
 * a `deviceScaleFactor`, which changes nothing about layout at all.
 *
 * # ⛔⛔ WHAT "CLIPPED" MEANS, MEASURED RATHER THAN EYEBALLED
 *
 * ⚠ A clipped string is **not** a horizontal scrollbar — the sweep already
 * checks for that, and the product's own style is `text-overflow: ellipsis`,
 * which hides the overflow instead of causing one. ▶ A clipped element is one
 * whose `scrollWidth` exceeds its `clientWidth`: the text is there, and some of
 * it cannot be read. That is what this measures.
 */

import { chooseLanguage, openApp } from './support';

/**
 * ⛔ The viewports, as the OS scale factors a producer actually sets.
 *
 * ⚠ `1280 × 720` is Wavelyne's minimum window and is what 150 % leaves of a
 * 1920 × 1080 screen — the commonest laptop setting there is. 1536 × 864 is
 * 125 %. ▶ Both are real; neither is a stress test.
 */
const VIEWPORTS = [
  { name: '125 % of 1920×1080', width: 1536, height: 864 },
  { name: '150 % of 1920×1080', width: 1280, height: 720 },
] as const;

/**
 * ⚠ **The four that clip first**, and each is here for a stated reason rather
 * than to make a round number.
 */
const LANGUAGES = [
  { code: 'de', why: 'German compounds — the longest words in the product' },
  { code: 'ru', why: 'Cyrillic is wider per character than Latin' },
  { code: 'vi', why: 'Vietnamese stacks diacritics and runs long' },
  { code: 'ar', why: 'Arabic is the RTL case, and it must MIRROR' },
] as const;

/** Every element whose text is wider than the box drawn for it. */
async function clipped(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const found: string[] = [];
    for (const element of document.querySelectorAll<HTMLElement>('body *')) {
      // ⚠ Only elements that hold text of their own. A container whose child
      // overflows is the child's finding, reported once.
      const own = [...element.childNodes].some(
        (node) => node.nodeType === Node.TEXT_NODE && (node.textContent ?? '').trim() !== '',
      );
      if (!own) continue;
      const style = window.getComputedStyle(element);
      if (style.display === 'none' || style.visibility === 'hidden') continue;
      // ⚠ A deliberately scrollable region is not a clipped string — it is a
      // region a producer can scroll, and `a11y.spec.ts` checks it takes focus.
      if (style.overflowX === 'auto' || style.overflowX === 'scroll') continue;
      // ⛔⛔ **`text-overflow: ellipsis` IS A DESIGN DECISION, NOT A DEFECT** —
      // for text whose length the product does not choose. A producer's project
      // name is arbitrary and has to be cut somewhere, and an ellipsis says so.
      //
      // ⚠ **It is a defect for a FIXED string**, which is why those are listed
      // separately below rather than left to this sweep: a strapline either
      // reads or it does not, and half of one says less than none. ▶ Found by
      // running this against Russian at 150 %, where it reported both and only
      // one of them was wrong.
      if (style.textOverflow === 'ellipsis') continue;
      // ⚠ One pixel of tolerance: sub-pixel text metrics round against us and a
      // 1 px "overflow" is not something anybody can see.
      if (element.scrollWidth - element.clientWidth > 1) {
        found.push(
          `${element.tagName.toLowerCase()}.${element.className || '(no class)'} — ` +
            `${element.scrollWidth}px of text in ${element.clientWidth}px: ` +
            `"${(element.textContent ?? '').trim().slice(0, 60)}"`,
        );
      }
    }
    return found;
  });
}

for (const viewport of VIEWPORTS) {
  test.describe(`at ${viewport.name}`, () => {
    test.use({ viewport: { width: viewport.width, height: viewport.height } });

    for (const language of LANGUAGES) {
      test(`${language.code} — nothing is clipped (${language.why})`, async ({ page }) => {
        await openApp(page);
        await chooseLanguage(page, language.code);

        const found = await clipped(page);
        expect(
          found,
          `${language.code} at ${viewport.name}: ${found.length} string(s) do not fit\n  ` +
            found.join('\n  '),
        ).toEqual([]);
      });
    }

    test('the window never scrolls sideways', async ({ page }) => {
      // ⛔ The other half, and a different failure: this one is a string that
      // pushed the LAYOUT wider rather than one the layout cut off.
      await openApp(page);
      await chooseLanguage(page, 'de');
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(overflow, `the layout is ${overflow}px too wide`).toBeLessThanOrEqual(0);
    });
  });
}

/**
 * ⛔ **Fixed strings that must never be truncated, in any language.**
 *
 * ⚠ These are the product's own words — not a producer's — so their length is
 * something Wavelyne chose and can lay out for. ▶ A cut one is a localisation
 * defect: a word the product uses for its own controls, missing its end.
 *
 * ⛔⛔ **THIS LIST WAS `.wavelyne-tagline` ALONE, AND THE TAGLINE WAS REMOVED
 * ON 2026-09-16** (owner: *"remove the tag line … from the left side"* — see
 * `Titlebar.tsx`). The loop below skipped a selector that matched nothing, so
 * all eight tests in this group ran **zero** assertions for a week and reported
 * green (CRH6, 2026-09-24). ▶ A selector that matches nothing, or matches only
 * hidden boxes, now FAILS, and the list names strings that exist today:
 *
 * - **The menu names** (`File`, `Edit`, `View` …) — the first words of the
 *   window, fixed per language, and `flex: none` in `menus.css`: they are never
 *   meant to shrink, so any cut means the row itself overflowed.
 * - **The transport's state word** (`Stopped`, `Playing` …) — the one readout a
 *   producer glances at mid-take, and short enough in English that a longer
 *   translation is exactly what would clip it.
 *
 * ⚠ These are also caught by the general sweep above TODAY, because neither
 * carries `text-overflow: ellipsis`. ⛔ Listing them here is what keeps them
 * checked the day somebody adds one: the sweep deliberately skips ellipsised
 * text, and this does not.
 */
const MUST_FIT = [
  { selector: '.wavelyne-menu-button', what: 'a menu name on the titlebar' },
  { selector: '[data-testid="transport-state"]', what: "the transport's state word" },
] as const;

for (const viewport of VIEWPORTS) {
  test.describe(`fixed strings at ${viewport.name}`, () => {
    test.use({ viewport: { width: viewport.width, height: viewport.height } });

    for (const language of LANGUAGES) {
      test(`${language.code} — every fixed string is shown whole`, async ({ page }) => {
        await openApp(page);
        await chooseLanguage(page, language.code);

        for (const fixed of MUST_FIT) {
          const elements = await page.locator(fixed.selector).all();
          // ⛔ **Nothing matched is a failure, not a pass.** That exact `continue`
          // is how this group asserted nothing for a week.
          expect(
            elements.length,
            `${fixed.selector} (${fixed.what}) matched nothing — this check would be vacuous`,
          ).toBeGreaterThan(0);

          for (const element of elements) {
            await expect(element, `${fixed.what} is not shown`).toBeVisible();
            const box = await element.evaluate((node) => {
              const html = node as HTMLElement;
              return {
                cut: html.scrollWidth - html.clientWidth,
                width: html.clientWidth,
                text: (html.textContent ?? '').trim(),
              };
            });
            // ⚠ A box with no width measures nothing — an inline element
            // reports 0 for both sides and would pass with any text in it.
            expect(box.width, `${fixed.what} "${box.text}" has no measurable box`).toBeGreaterThan(
              0,
            );
            expect(
              box.cut,
              `${language.code} at ${viewport.name}: ${fixed.what} "${box.text}" is cut by ${box.cut}px`,
            ).toBeLessThanOrEqual(1);
          }
        }
      });
    }
  });
}

test.describe('⛔⛔ Arabic MIRRORS, it does not merely right-align', () => {
  test('the interface is laid out right to left', async ({ page }) => {
    await openApp(page);
    await chooseLanguage(page, 'ar');

    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');

    // ⛔⛔ **The attribute is not the claim.** `dir="rtl"` on `<html>` is one
    // line and it is what a product that had only right-aligned its text would
    // also have. ▶ What mirroring MEANS is that the first thing in reading
    // order is drawn on the RIGHT — so this asks where the panel row's first
    // button actually is, in pixels.
    const first = page.getByTestId('panel-button-explorer');
    const last = page.getByTestId('panel-button-room');
    await expect(first).toBeVisible();

    const [left, right] = await Promise.all([first.boundingBox(), last.boundingBox()]);
    expect(left, 'the first panel button was not drawn').not.toBeNull();
    expect(right, 'the last panel button was not drawn').not.toBeNull();
    expect(
      left?.x ?? 0,
      'the first region is to the LEFT of the last one — the layout is right-aligned, not mirrored',
    ).toBeGreaterThan(right?.x ?? 0);
  });

  test('⚠ the negative control — English is NOT mirrored', async ({ page }) => {
    // ⛔ Without this the case above passes on a product that draws the panel
    // row backwards in every language, which is trap 15: a gate that cannot
    // tell the two apart looks exactly like one that passed.
    await openApp(page);
    const first = page.getByTestId('panel-button-explorer');
    const last = page.getByTestId('panel-button-room');
    const [left, right] = await Promise.all([first.boundingBox(), last.boundingBox()]);
    expect(left?.x ?? 0).toBeLessThan(right?.x ?? 0);
  });
});
