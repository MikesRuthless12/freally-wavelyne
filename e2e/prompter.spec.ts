import { expect, test } from '@playwright/test';
import type { Locator, Page } from '@playwright/test';

/**
 * ⛔⛔ **§ F-14'S PROMPTER, MEASURED — TASK-119.**
 *
 * § F-14: *"a vocalist reads this from two metres away, so the minimum prompter
 * type size is much larger than the app's body size and is its own token"*, plus
 * *"font size, scroll speed, mirror, and a high-contrast mode"*.
 *
 * ⛔ **Every claim in that sentence is invisible to jsdom, and two of them are
 * invisible to the token gates as well.** `tokens.defined.test.ts` proves a token
 * is declared and referenced; it has no declared-but-never-applied check, so a
 * `--text-prompter-min` that exists and reaches no element passes it. `A declared
 * number is not a measurement`: what is asserted here is the **computed**
 * `font-size` of the rendered words against the **computed** `font-size` of the
 * body, in a real layout engine, at the smallest the control can be dragged to.
 *
 * ⚠ **Playwright has no Rust behind it**, so there is no project, no track and
 * no sheet — the prompter draws its honest *"select a track"* line. That is
 * enough and it is the point: the three things measured here (type size, the
 * mirror, the contrast pair) are properties of the surface, not of the words on
 * it. ⛔ The floating mode is reachable with no project precisely because
 * § F-14's *"never require the second window"* put its button in the transport
 * bar rather than inside the Lyric Lane.
 */

import { openApp, seedPreferences } from './support';

/**
 * ⛔ **The floor, in CSS pixels** — `--text-prompter-min` is `3rem` and
 * `PROMPTER_MIN_PX` is 48.
 *
 * ⚠ Written out rather than read from the token, deliberately: a test that read
 * the token and compared it with the token would pass on any value at all. This
 * number is the *claim*, and the assertions below measure whether the product
 * meets it.
 */
const PROMPTER_MIN_PX = 48;

/**
 * ⛔ **How much larger than body copy "much larger" means.**
 *
 * ▶ `--text-body` is `0.9375rem` — 15 px. Three times it is 45 px, and the floor
 * is 48. A prompter that quietly fell back to a heading size would clear neither.
 */
const AT_LEAST_TIMES_BODY = 3;

/** Opens the application and raises the floating prompter. */
async function openPrompter(page: Page): Promise<Locator> {
  await openApp(page);
  await page.getByTestId('prompter-float').click();
  const stage = page.getByTestId('prompter-view');
  await expect(stage).toBeVisible();
  return stage;
}

/** The computed `font-size` of an element, in pixels. */
async function fontPx(target: Locator): Promise<number> {
  return target.evaluate((element) => Number.parseFloat(window.getComputedStyle(element).fontSize));
}

/**
 * WCAG's relative-luminance contrast ratio between two computed colours.
 *
 * ⚠ It parses `rgb(...)`/`rgba(...)` because that is what `getComputedStyle`
 * returns whatever the stylesheet said — a test that compared the *strings*
 * would be asserting how the browser spells a colour.
 */
function contrastRatio(one: string, two: string): number {
  const channels = (colour: string): number[] =>
    (/rgba?\(([^)]+)\)/.exec(colour)?.[1] ?? '0,0,0')
      .split(',')
      .slice(0, 3)
      .map((part) => Number.parseFloat(part.trim()));
  const luminance = (colour: string): number => {
    const [r = 0, g = 0, b = 0] = channels(colour).map((value) => {
      const channel = value / 255;
      return channel <= 0.03928 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const a = luminance(one);
  const b = luminance(two);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

test.describe('the prompter is readable from two metres', () => {
  test('⛔⛔ its smallest type is still three times body copy', async ({ page }) => {
    // ▶ **Watch it go red**: in `src/styles/prompter.css` change the column's
    // `font-size: max(var(--text-prompter-min), var(--prompter-size))` to
    // `var(--text-body)`. The ratio drops to 1 and both assertions fail. ⛔ No
    // unit test in this repository can see that edit — jsdom has no CSS.
    const stage = await openPrompter(page);

    // ⚠ **Dragged to the bottom of the control**, not left at the default. The
    // default is comfortable; the floor is the claim. ⛔ Playwright refuses a
    // value outside a range input's own `min`/`max` — *"Malformed value"* — so
    // the below-the-floor case is the seeded-preference one at the end of this
    // file, which comes in through `parsePreferences` where a hand-edited
    // document actually arrives.
    await page.getByTestId('prompter-size').fill(String(PROMPTER_MIN_PX));

    const line = stage.getByTestId('prompter-line');
    const prompter = await fontPx(line);
    const body = await fontPx(page.locator('body'));

    expect(prompter, `the prompter measured ${prompter}px`).toBeGreaterThanOrEqual(PROMPTER_MIN_PX);
    expect(
      prompter / body,
      `${prompter}px against ${body}px of body copy — § F-14 asks for "much larger"`,
    ).toBeGreaterThanOrEqual(AT_LEAST_TIMES_BODY);
  });

  test('⛔ and it holds at the narrowest window the app supports', async ({ page }) => {
    // ⚠ **`resize.spec.ts` sweeps down to 900 px**, and `--ui-type-scale` shrinks
    // type in a narrow window — which is the opposite of what a two-metre
    // prompter needs. ⛔ So the prompter deliberately does not multiply by it,
    // and this is the measurement that says so.
    const stage = await openPrompter(page);
    await page.setViewportSize({ width: 900, height: 700 });
    await page.getByTestId('prompter-size').fill(String(PROMPTER_MIN_PX));

    const prompter = await fontPx(stage.getByTestId('prompter-line'));
    expect(prompter, `narrow window: ${prompter}px`).toBeGreaterThanOrEqual(PROMPTER_MIN_PX);
  });

  test('⛔ the size control actually changes the rendered type', async ({ page }) => {
    // ⛔ **A slider that writes a preference nothing applies is this project's
    // most-recorded defect wearing a different hat.** ▶ **Watch it go red**:
    // delete the inline `--prompter-size` from `PrompterView`'s `style`.
    const stage = await openPrompter(page);
    await page.getByTestId('prompter-size').fill(String(PROMPTER_MIN_PX));
    const small = await fontPx(stage.getByTestId('prompter-line'));
    await page.getByTestId('prompter-size').fill('160');
    const large = await fontPx(stage.getByTestId('prompter-line'));
    expect(large, `${small}px did not grow`).toBeGreaterThan(small + 40);
  });
});

test.describe('mirror and high contrast are visible, not merely stored', () => {
  test('⛔ mirrored words are actually flipped', async ({ page }) => {
    // ▶ **Watch it go red**: drop `transform: scaleX(-1)` from the mirrored rule
    // in `prompter.css`. ⛔ A gate that checked the `data-mirror` attribute or a
    // class name would pass straight over that — which is why this reads the
    // computed matrix off the element that draws the words.
    const stage = await openPrompter(page);
    const line = stage.getByTestId('prompter-line');

    const plain = await line.evaluate((element) => window.getComputedStyle(element).transform);
    expect(plain === 'none' || plain.startsWith('matrix(1'), `unmirrored: ${plain}`).toBe(true);

    await page.getByTestId('prompter-mirror').click();
    const flipped = await line.evaluate((element) => window.getComputedStyle(element).transform);
    expect(flipped, `mirrored: ${flipped}`).toMatch(/^matrix\(-1[,)]/);
  });

  test('⛔⛔ high contrast changes BOTH the ink and the ground, past AAA', async ({ page }) => {
    // ⛔ **Both, and the ratio.** ▶ **Watch it go red** two ways: make the mode
    // change only the colour and not the ground, or point it at a token pair
    // that is merely different rather than maximal. § F-14's use case is two
    // metres away past a stage light, so the bar is WCAG **AAA** (7:1) rather
    // than AA — and white on black measures 21.
    const stage = await openPrompter(page);
    const line = stage.getByTestId('prompter-line');

    const before = {
      ink: await line.evaluate((element) => window.getComputedStyle(element).color),
      ground: await stage.evaluate((element) => window.getComputedStyle(element).backgroundColor),
    };

    await page.getByTestId('prompter-contrast').click();
    const after = {
      ink: await line.evaluate((element) => window.getComputedStyle(element).color),
      ground: await stage.evaluate((element) => window.getComputedStyle(element).backgroundColor),
    };

    expect(after.ink, 'the words did not change colour').not.toBe(before.ink);
    expect(after.ground, 'the ground did not change').not.toBe(before.ground);
    expect(
      contrastRatio(after.ink, after.ground),
      `${after.ink} on ${after.ground}`,
    ).toBeGreaterThanOrEqual(7);
  });
});

test.describe('every mode works on one screen', () => {
  test('⛔ the prompter is reachable with no project open at all', async ({ page }) => {
    // ⛔ § F-14: *"Never require the second window."* ⚠ Playwright has no Rust,
    // so this really is a session with nothing loaded — and the button is still
    // there, which is the whole reason it lives in the transport bar rather than
    // inside the Lyric Lane. ▶ **Watch it go red**: move either button into
    // `LyricLane`.
    await openApp(page);
    await expect(page.getByTestId('prompter-float')).toBeVisible();
    await expect(page.getByTestId('detach-prompter')).toBeVisible();
  });

  test('⛔ Esc puts the floating prompter away', async ({ page }) => {
    // ⛔ § F-15's rule, and it matters more here: a layer covering the whole
    // window with no keyboard way out is a trap.
    const stage = await openPrompter(page);
    await page.keyboard.press('Escape');
    await expect(stage).toHaveCount(0);
  });

  test('⛔ a stored size below the floor is corrected, not obeyed', async ({ page }) => {
    // ⛔ **The preferences document is untrusted input** — `preferences.ts` says
    // so, and this is the measurement of it. A hand-edited `"size": 9` must not
    // put 9 px type on a stage. ▶ **Watch it go red**: have `readPrompter` take
    // `source.size` straight through instead of `clampPrompterSize`.
    await seedPreferences(page, {
      prompter: { size: 9, glideMs: 120, mirror: false, contrast: false },
    });
    const stage = await openPrompter(page);
    const prompter = await fontPx(stage.getByTestId('prompter-line'));
    expect(prompter, `a hand-edited 9 rendered as ${prompter}px`).toBeGreaterThanOrEqual(
      PROMPTER_MIN_PX,
    );
  });
});
