import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * § F-34's panel row, in a real browser — the three claims jsdom cannot check.
 *
 * 1. ⛔ **On and off differ in more than colour.** jsdom has no CSS, so a unit
 *    test can only assert that the attribute changed. Whether the *appearance*
 *    changed in more than hue needs a layout engine, and § F-34 is explicit
 *    that colour alone is not enough.
 * 2. ⛔ **The state survives a relaunch.** Region visibility is per machine, and
 *    a preference that is written but never read back is the same as no
 *    preference at all.
 * 3. ⛔ **The tooltip is translated.** A glyph row with English tooltips in
 *    Japanese is eighteen languages of icons nobody can name.
 */

// ⚠ `generators` was removed with the feature — see `PANEL_IDS`.
/**
 * ⛔ **The panels, from the product's own list** — not a copy.
 *
 * ⚠ It was a hand-written `['explorer', 'editor', 'mixer', 'room']` in three
 * e2e files until OWNER-B3 added a fifth, and all three were individually
 * correct and collectively wrong. ▶ `PANEL_IDS` is the one answer; importing it
 * means the next panel is registered in one place.
 */
/**
 * ⛔⛔ **AND `patterns` IS NOT ONE OF THEM ANY MORE.**
 *
 * ▶ The rack moved into the centre on 2026-09-16 — owner: *"ensure that the
 * patterns and the arrangement view replace each other"*. Its button is one of a
 * RADIO PAIR with the arrangement's, not a show/hide toggle: it opens **unlit**,
 * because the centre starts on the timeline, and pressing the lit one does
 * nothing because there is no state in which the centre is empty.
 *
 * ⛔ So every claim in this file — *"every region opens showing, so every
 * button opens lit"*, *"toggles the region it names"* — is false of it. ⚠ It
 * stays in `PANEL_IDS` because `DETACHABLE_IDS` is positional and `window.rs`
 * builds its bitmask from that order, so it has to be filtered out HERE rather
 * than removed there. `patterns.spec.ts` is where the pair is tested.
 */
const PANELS = PANEL_IDS.filter((id) => id !== 'patterns');

import { chooseLanguage, openApp } from './support';
import { PANEL_IDS } from '../src/state/preferences';

const button = (page: Page, id: string) => page.getByTestId(`panel-button-${id}`);

/**
 * Opens the app and waits until it is actually there.
 *
 * ⚠ **`goto` resolves before React has mounted.** The first render waits on
 * this machine's stored preferences (`main.tsx`), so there is a real gap in
 * which the document exists and the application does not — and a key pressed
 * in that gap goes nowhere, because the dispatcher's listener is not attached
 * yet. Watched happening: the shortcut test failed for exactly this and the
 * shortcut itself was fine.
 */
async function open(page: Page): Promise<void> {
  await openApp(page);
  await expect(button(page, 'explorer')).toBeVisible();
}

test.describe('the panel button row', () => {
  test('draws one button per region, each pressed and named', async ({ page }) => {
    await open(page);
    for (const id of PANELS) {
      await expect(button(page, id)).toBeVisible();
      // Every region opens showing, so every button opens lit. ⚠ The rack is
      // excluded above — it is a view, and the centre starts on the timeline.
      await expect(button(page, id)).toHaveAttribute('aria-pressed', 'true');
      const label = await button(page, id).getAttribute('aria-label');
      expect(label?.trim(), `${id} has no accessible name`).toBeTruthy();
    }
  });

  test('toggles the region it names', async ({ page }) => {
    await open(page);
    await button(page, 'mixer').click();
    await expect(button(page, 'mixer')).toHaveAttribute('aria-pressed', 'false');
    await button(page, 'mixer').click();
    await expect(button(page, 'mixer')).toHaveAttribute('aria-pressed', 'true');
  });

  test('answers the keyboard, and the row follows', async ({ page }) => {
    await open(page);
    // ⛔ The button IS the state: the shortcut does not touch the button, and
    // the button has to have noticed anyway.
    await page.keyboard.press('ControlOrMeta+1');
    await expect(button(page, 'explorer')).toHaveAttribute('aria-pressed', 'false');
    await page.keyboard.press('ControlOrMeta+1');
    await expect(button(page, 'explorer')).toHaveAttribute('aria-pressed', 'true');
  });

  /** The four things § F-34 says the on/off states differ in. */
  const appearanceOf = (page: Page, id: string) =>
    button(page, id).evaluate((node) => {
      const style = getComputedStyle(node);
      return {
        background: style.backgroundColor,
        border: style.borderColor,
        shadow: style.boxShadow,
        glyph: style.color,
      };
    });

  test('differs by more than colour between on and off', async ({ page }) => {
    await open(page);
    // ⚠ The pointer is parked away from the row for the whole test. `:hover`
    // raises the same `--color-surface-2` the lit state uses, so a click that
    // leaves the mouse where it landed turns this into lit-vs-hovered — a
    // different question, with a different answer.
    await page.mouse.move(600, 400);
    const lit = await appearanceOf(page, 'room');

    await button(page, 'room').click();
    await page.mouse.move(600, 400);

    // ⚠ **Polled, not read once.** The button cross-fades over
    // `--duration-fast`, and `getComputedStyle` during a transition returns the
    // value part way through it — which is how this test first “proved” that
    // the lit and dim states were identical. Waiting for the settled value is
    // the honest fix; pretending the transition is not there is not.
    await expect.poll(async () => (await appearanceOf(page, 'room')).shadow).toBe('none');
    const dim = await appearanceOf(page, 'room');

    // ⛔ § F-34: "never rely on colour alone — on/off differ in background and
    // ring as well as in glyph colour". Somebody who cannot separate purple
    // from grey still has three other signals.
    expect(lit.glyph, 'the glyph colour did not change').not.toBe(dim.glyph);
    expect(lit.background, 'the lit and dim backgrounds are the same').not.toBe(dim.background);
    expect(lit.border, 'the lit and dim rings are the same').not.toBe(dim.border);
    expect(lit.shadow, 'the lit state has no glow the dim state lacks').not.toBe(dim.shadow);
  });

  test('is still distinguishable from a hovered button that is off', async ({ page }) => {
    // ⛔ The state § F-34's table makes hardest: hover and on share a
    // background by design, so those two are told apart by the ring and the
    // glow alone. If either is ever dropped, a dim button under the pointer
    // becomes indistinguishable from a lit one.
    await open(page);
    await button(page, 'room').click();
    await button(page, 'room').hover();

    await expect
      .poll(async () => (await appearanceOf(page, 'room')).background)
      .toBe((await appearanceOf(page, 'mixer')).background);

    const hovered = await appearanceOf(page, 'room');
    const pressed = await appearanceOf(page, 'mixer');
    expect(pressed.border, 'a hovered-off button has the lit ring').not.toBe(hovered.border);
    expect(pressed.shadow, 'a hovered-off button has the lit glow').not.toBe(hovered.shadow);
  });

  test('remembers which regions were hidden, across a relaunch', async ({ page }) => {
    await open(page);
    await button(page, 'mixer').click();
    await button(page, 'room').click();
    await expect(button(page, 'mixer')).toHaveAttribute('aria-pressed', 'false');

    // ⚠ The write is debounced. Waiting for the stored document rather than for
    // a fixed delay is the difference between a test that is slow and one that
    // is flaky.
    await expect
      .poll(async () =>
        page.evaluate(() => {
          const raw = localStorage.getItem('freally-wavelyne.preferences');
          return raw === null ? null : (JSON.parse(raw) as { panels?: Record<string, boolean> });
        }),
      )
      .toMatchObject({ panels: { mixer: false, room: false } });

    await page.reload();
    await expect(button(page, 'mixer')).toHaveAttribute('aria-pressed', 'false');
    await expect(button(page, 'room')).toHaveAttribute('aria-pressed', 'false');
    await expect(button(page, 'explorer')).toHaveAttribute('aria-pressed', 'true');
  });

  test('names every region in the language the app is in', async ({ page }) => {
    await open(page);
    const english = await button(page, 'explorer').getAttribute('aria-label');

    await chooseLanguage(page, 'ja');
    // ⚠ A retrying assertion before the one-shot read: i18next's language change
    // and the React re-render are both asynchronous, so `getAttribute` straight
    // after `selectOption` can still see the English label.
    await expect(button(page, 'explorer')).toHaveAttribute('aria-label', /ファイル/);
    const japanese = await button(page, 'explorer').getAttribute('aria-label');

    expect(japanese).not.toBe(english);
    expect(japanese).toContain('ファイル');
    // The tooltip and the accessible name stay the same string.
    await expect(button(page, 'explorer')).toHaveAttribute('title', japanese ?? '');
  });

  test('is reachable and operable from the keyboard alone', async ({ page }) => {
    await open(page);
    const target = button(page, 'editor');
    await target.focus();
    await expect(target).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(target).toHaveAttribute('aria-pressed', 'false');
  });
});
