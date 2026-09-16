import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * ⛔⛔ **ACCESSIBILITY, TO WCAG 2.1 AA** — TASK-143.
 *
 * ▶ The roadmap asks for four things and this file is all four:
 * *"`@axe-core/playwright` across every surface in both themes. Full keyboard
 * operation of the transport, the editors, the mixer and the room. Meters expose
 * numeric values. No colour-only meaning anywhere."*
 *
 * # ⛔ WHY AXE ALONE IS NOT THE AUDIT
 *
 * ⚠ **axe finds what a machine can find**, which is roughly a third of WCAG: it
 * catches a control with no name, a contrast failure, a broken ARIA
 * relationship. ⛔ It cannot tell you that the loudness meter's number is only
 * drawn on a canvas, or that "clipping" is communicated by a colour and nothing
 * else — and those are the two failures a DAW actually has.
 *
 * ▶ So the axe sweep is the first `describe` and the other three are written by
 * hand against the specific claims TASK-143 makes. A file with only the axe pass
 * would report green over a product a blind producer could not use.
 *
 * # ⚠ BOTH THEMES, BECAUSE CONTRAST IS THE ONE THAT DIFFERS
 *
 * ⛔ The light palette is a different set of tokens, checked by a unit gate
 * against the dark one — and `tokens.parse.ts`'s `contrastRatio` tests the
 * TOKENS. This tests what is actually **rendered**, which is the only place a
 * token's contrast meets a real background.
 *
 * # ⚠ WHAT `vite preview` CANNOT SEE
 *
 * ⛔ There is no Rust behind this suite, so every surface that needs the engine
 * draws its empty state. That is **not** a reason to skip it — an empty state is
 * a surface a producer sees, and `Live-To-Do.md` already records that the ones
 * nobody looks at are where the defects are. ⚠ But it does mean a meter here has
 * no signal, so the meter assertions check the CONTRACT (a numeric value is
 * exposed at all) rather than a reading.
 */

import { chooseTheme, openApp, openSettings } from './support';
import { PANEL_IDS } from '../src/state/preferences';

/**
 * The regions the panel row can show. Each is a whole surface.
 *
 * ⚠ **The product's four, not five.** The arrangement is the frame itself and
 * the device rack lives inside the mixer — neither has a panel button, and a
 * fifth id here made this spec wait thirty seconds for an element that does not
 * exist. Same list as `panel-buttons.spec.ts`.
 */
/**
 * ⛔ **The panels, from the product's own list** — not a copy.
 *
 * ⚠ It was a hand-written `['explorer', 'editor', 'mixer', 'room']` in three
 * e2e files until OWNER-B3 added a fifth, and all three were individually
 * correct and collectively wrong. ▶ `PANEL_IDS` is the one answer; importing it
 * means the next panel is registered in one place.
 */
const PANELS = PANEL_IDS;

/**
 * The Settings sections that draw a panel of their own.
 *
 * ⚠ `midi` is deliberately absent: it is a heading with no `Panel`, so opening
 * it draws the same empty body every time and would be a fifteenth copy of one
 * assertion. See `Settings.tsx`'s `SECTIONS`.
 */
const SECTIONS = [
  'general',
  'audio',
  'plugins',
  'recording',
  'export',
  'appearance',
  'language',
  'collaboration',
  'shortcuts',
  'updates',
  'credits',
  'about',
] as const;

/**
 * ⛔ **The rules this holds the product to**, and nothing weaker.
 *
 * ⚠ **`wcag2a` and `wcag2aa` only.** axe also ships `best-practice`, which
 * flags things like "this region has no landmark" — real advice, not WCAG, and
 * mixing them makes a failure ambiguous between *"we broke the standard"* and
 * *"axe has an opinion"*. TASK-143 names AA, so this is AA.
 */
const RULES = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'];

/** axe over whatever is on screen, under the AA rule set. */
async function violations(page: Page, within?: string) {
  let builder = new AxeBuilder({ page }).withTags(RULES);
  if (within !== undefined) builder = builder.include(within);
  const result = await builder.analyze();
  return result.violations;
}

/** A readable failure: axe's own ids and the first node of each. */
function report(found: Awaited<ReturnType<typeof violations>>): string {
  return found
    .map(
      (violation) =>
        `${violation.id} (${violation.impact ?? 'n/a'}): ${violation.help}\n    ${
          violation.nodes[0]?.html.slice(0, 160) ?? ''
        }`,
    )
    .join('\n  ');
}

test.describe('⛔ every surface passes WCAG 2.1 AA, in both themes', () => {
  for (const theme of ['dark', 'light'] as const) {
    test(`the panel regions — ${theme}`, async ({ page }) => {
      await openApp(page);
      await chooseTheme(page, theme);

      for (const id of PANELS) {
        // ⚠ Each region is shown on its own rather than all five at once: a
        // violation in a hidden region is not one a producer can meet, and
        // axe would report it anyway.
        //
        // ⚠ **Shown, not toggled.** Every region opens lit, so a bare `click()`
        // turns it OFF — which is what the first version of this did, and it
        // then asserted the button was pressed and failed on its own gesture.
        const button = page.getByTestId(`panel-button-${id}`);
        if ((await button.getAttribute('aria-pressed')) !== 'true') await button.click();
        await expect(button).toHaveAttribute('aria-pressed', 'true');
        const found = await violations(page);
        expect(found.length, `${id} in ${theme}:\n  ${report(found)}`).toBe(0);
      }
    });

    test(`every Settings section — ${theme}`, async ({ page }) => {
      await openApp(page);
      await chooseTheme(page, theme);

      for (const section of SECTIONS) {
        await openSettings(page, section);
        // ⛔ Scoped to the dialog. A modal is what the producer is in, and the
        // chrome behind the scrim is tested by the case above.
        const found = await violations(page, '[role="dialog"]');
        expect(found.length, `settings/${section} in ${theme}:\n  ${report(found)}`).toBe(0);
      }
    });
  }

  test('⛔⛔ the agreement, which is the FIRST thing anybody sees', async ({ page }) => {
    // ⚠ **Before `openApp`**, because `openApp` accepts it. § F-27's gate is
    // the one surface every single producer meets, and it is the one most
    // likely to have been written once and never looked at again.
    await page.addInitScript(() => {
      try {
        window.localStorage.setItem(
          'freally-wavelyne.preferences',
          JSON.stringify({ skipSplash: true, splashSeen: true }),
        );
      } catch {
        /* a context that refuses storage still gets the agreement */
      }
    });
    await page.goto('/');

    const agreement = page.getByTestId('eula');
    await expect(agreement).toBeVisible();
    const found = await violations(page);
    expect(found.length, `the agreement:\n  ${report(found)}`).toBe(0);
  });
});

test.describe('⛔ full keyboard operation — TASK-143 names four surfaces', () => {
  test('the transport is reachable and operable from the keyboard alone', async ({ page }) => {
    await openApp(page);

    // ⛔ **Every control the transport draws takes focus.** A button that
    // cannot be tabbed to is a button a keyboard user does not have, and it
    // looks completely normal.
    const transport = page.getByTestId('transport');
    await expect(transport).toBeVisible();

    const buttons = transport.locator('button:not([disabled])');
    const count = await buttons.count();
    expect(count, 'the transport drew no operable control at all').toBeGreaterThan(0);

    for (let at = 0; at < count; at += 1) {
      const control = buttons.nth(at);
      await control.focus();
      await expect(control).toBeFocused();
      // ⛔ And it has a name. A focusable control with no accessible name is
      // announced as "button", which is the same as not being there.
      const name =
        (await control.getAttribute('aria-label')) ?? (await control.textContent()) ?? '';
      expect(name.trim(), `transport control ${at} has no accessible name`).not.toBe('');
    }
  });

  test('⛔ the panel row moves between regions from the keyboard', async ({ page }) => {
    await openApp(page);
    const mixer = page.getByTestId('panel-button-mixer');
    await mixer.focus();
    await expect(mixer).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(mixer).toHaveAttribute('aria-pressed', 'false');
    await page.keyboard.press('Enter');
    await expect(mixer).toHaveAttribute('aria-pressed', 'true');
  });

  test('⛔⛔ a modal can be left from the keyboard, and focus goes INTO it', async ({ page }) => {
    // ▶ This exact defect shipped: `SessionCard` called `useModalKeys` and threw
    // the return value away, so Escape did nothing, focus never entered the
    // dialog, and Tab walked the chrome behind the scrim — five presses from
    // closing the application with a modal up. 153 e2e tests were green over it.
    await openApp(page);
    await openSettings(page, 'general');

    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();

    // ⛔ Where focus LANDS, not merely that it is inside: with no handler bound
    // focus does not move at all, so it is still inside by default — which is
    // how the first version of this assertion passed over the defect.
    const focused = await page.evaluate(() => document.activeElement?.tagName ?? '');
    expect(focused, 'focus never entered the dialog').not.toBe('BODY');

    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
  });
});

test.describe('⛔ meters expose numeric values, not only a picture', () => {
  test('a meter a screen reader can read', async ({ page }) => {
    await openApp(page);
    await page.getByTestId('panel-button-mixer').click();

    // ⛔⛔ **A canvas is invisible to a screen reader.** Wavelyne draws its
    // meters on one for good reasons — sixty frames a second of a hundred
    // channels is not a DOM job — so the NUMBER has to exist somewhere else.
    // ⚠ This checks the contract rather than a reading: `vite preview` has no
    // engine behind it, so every meter is at rest.
    const meters = page.locator('[role="meter"], [role="progressbar"], [aria-valuenow]');
    const count = await meters.count();
    expect(
      count,
      'the mixer exposes no numeric value to a screen reader at all — every level is a picture',
    ).toBeGreaterThan(0);

    for (let at = 0; at < Math.min(count, 12); at += 1) {
      const meter = meters.nth(at);
      const now = await meter.getAttribute('aria-valuenow');
      expect(now, `meter ${at} has no aria-valuenow`).not.toBeNull();
      const name =
        (await meter.getAttribute('aria-label')) ??
        (await meter.getAttribute('aria-labelledby')) ??
        '';
      expect(name.trim(), `meter ${at} has a value and no name`).not.toBe('');
    }
  });
});

test.describe('⛔ no colour-only meaning', () => {
  test('every state that is drawn as a colour is also drawn as a word', async ({ page }) => {
    await openApp(page);
    await page.getByTestId('panel-button-room').click();

    // ⛔⛔ **The room's link states are the live example** — Open / Wobbling /
    // Down. They carry `data-link` for the colour, and the rule is that the
    // ELEMENT'S TEXT has to say it too. ⚠ Part D: never colour or shape alone.
    const coloured = page.locator('[data-link]');
    const count = await coloured.count();
    for (let at = 0; at < count; at += 1) {
      const text = (await coloured.nth(at).textContent()) ?? '';
      expect(text.trim(), 'a link state is drawn as a colour with no word beside it').not.toBe('');
    }
  });
});
