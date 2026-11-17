import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

import {
  answerUpdateConsent,
  dismissSplash,
  openSettings,
  seedPreferences,
  storedPreferences,
} from './support';

/**
 * The first-run agreement — § F-27's `eula_gate.spec.ts`.
 *
 * ⛔ **Every entry point is inert before acceptance.** That is the claim, and it
 * is the one worth testing hardest: a gate that only *looks* like a gate is
 * worse than none, because everybody stops checking.
 */

/** ⚠ Playwright's context is fresh per test, so every run is a first run. */
async function firstRun(page: Page): Promise<void> {
  // ⚠ The splash is seeded away: this file is about the agreement, and sitting
  // through a two-second title card before each of its cases tests nothing.
  // `splash.spec.ts` covers the splash, including that it precedes the gate.
  await seedPreferences(page, { skipSplash: true, splashSeen: true });
  await page.goto('/');
  await dismissSplash(page);
  await expect(page.getByTestId('eula')).toBeVisible();
}

/** Reads the agreement to the end, the way a user does. */
async function readToEnd(page: Page): Promise<void> {
  await page.getByTestId('eula-text').evaluate((node) => node.scrollTo({ top: node.scrollHeight }));
  await expect(page.getByTestId('eula-agree')).toBeEnabled();
}

test.describe('the first-run agreement', () => {
  test('appears on a first run, before anything else is reachable', async ({ page }) => {
    // ⚠ **The splash is no longer part of this.** From § F-21's amendment it
    // lives in its own window, ahead of this one entirely — the application's
    // window is not even shown until it has finished. So a first run of *this*
    // page is the agreement, immediately. `splash.spec.ts` owns the splash.
    await page.goto('/');
    await expect(page.getByTestId('eula')).toBeVisible();
    // ⛔ The frame renders behind it, and the scrim is what makes it a gate.
    await expect(page.getByTestId('eula-gate')).toBeVisible();
  });

  test('shows the text of EULA.md rather than a copy of it', async ({ page }) => {
    // ⛔ § F-27's `eula_source.test.ts`: never a second copy pasted into a
    // component, which is exactly how a file and a dialog start disagreeing.
    await firstRun(page);
    const shown = await page.getByTestId('eula-text').innerText();
    expect(shown.length, 'the agreement rendered almost nothing').toBeGreaterThan(1000);
    // A line that only exists in the real file.
    expect(shown).toContain('End User License Agreement');
  });

  test('will not let Agree be pressed before the text has been read', async ({ page }) => {
    await firstRun(page);
    await expect(page.getByTestId('eula-agree')).toBeDisabled();
    await expect(page.getByTestId('eula-hint')).toHaveText(/read/i);

    await readToEnd(page);
    await expect(page.getByTestId('eula-hint')).not.toHaveText(/read to the end/i);
  });

  test('cannot be dismissed — no Esc, no click outside', async ({ page }) => {
    // ⛔ The two things every other modal in Wavelyne has, deliberately absent.
    await firstRun(page);
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('eula')).toBeVisible();
    await page.mouse.click(5, 5);
    await expect(page.getByTestId('eula')).toBeVisible();
  });

  test('lets no shortcut work behind it', async ({ page }) => {
    // ⛔ "Nothing works until Agree" has to mean nothing. Without the guard,
    // `Mod+1` toggles a panel behind the gate and `Mod+,` opens Settings on
    // top of it.
    await firstRun(page);

    // ⛔ The frame renders behind the gate, so its buttons are queryable — which
    // is what makes this checkable at all. `Mod+1` had its effect asserted
    // nowhere, and the `settings` assertion below passed instantly against a
    // count that was already 0.
    //
    // ⚠ **Two things enforce this and the test deliberately checks the
    // outcome, not either mechanism.** `App`'s dispatcher refuses to act before
    // acceptance, *and* `useModalKeys` stops the event propagating off the
    // focused gate before `window` ever hears it. Deleting either one alone
    // still leaves the rule true — verified by deleting the dispatcher guard
    // and watching this stay green — which is what belt-and-braces means and
    // why the assertion is written against what the user can reach.
    await expect(page.getByTestId('panel-button-explorer')).toHaveAttribute('aria-pressed', 'true');
    await page.keyboard.press('ControlOrMeta+1');
    await page.keyboard.press('ControlOrMeta+Comma');

    // ⚠ Given time to be wrong. Both of these would be true for a moment even
    // if the guard were gone, so the state has to settle before they are read.
    await expect(page.getByTestId('eula')).toBeVisible();
    await page.waitForTimeout(300);
    await expect(page.getByTestId('panel-button-explorer')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.getByTestId('settings')).toHaveCount(0);
    await expect(page.getByTestId('eula')).toBeVisible();
  });

  test('leaves the application inert on Decline, and reopenable', async ({ page }) => {
    // ⚠ *Decline* is not a penalty. It leaves the application inert with the
    // agreement reopenable, and accepting later makes it usable immediately.
    await firstRun(page);
    await page.getByTestId('eula-decline').click();
    await expect(page.getByTestId('eula-notice')).toBeVisible();
    await expect(page.getByTestId('eula')).toHaveCount(0);

    await page.getByTestId('eula-notice-action').click();
    await expect(page.getByTestId('eula')).toBeVisible();
  });

  test('lets the application through on Agree, and remembers it', async ({ page }) => {
    await firstRun(page);
    await readToEnd(page);
    await page.getByTestId('eula-agree').click();

    await expect(page.getByTestId('eula')).toHaveCount(0);
    await expect(page.getByTestId('app-frame')).toBeVisible();

    // ⛔⛔ **NOT YET — THERE IS A SECOND GATE BEHIND THE FIRST.**
    //
    // ▶ `UpdateConsent` asks once, before anything opens a socket. ⛔ Its
    // scrim stops POINTER events and nothing else, so until 2026-09-17 every
    // chord in the table still fired behind it: `Space` started the transport,
    // `B` chose the blade, `Mod`+`2` swapped the centre. ⚠ A modal that blocks
    // the mouse and not the keyboard is a modal only half the producers meet.
    await page.keyboard.press('ControlOrMeta+1');
    await expect(
      page.getByTestId('panel-button-explorer'),
      'a shortcut fired while the consent question was still on screen',
    ).toHaveAttribute('aria-pressed', 'true');

    await answerUpdateConsent(page);

    // ⚠ And now they do.
    await page.keyboard.press('ControlOrMeta+1');
    await expect(page.getByTestId('panel-button-explorer')).toHaveAttribute(
      'aria-pressed',
      'false',
    );
  });

  test('asks again when the agreement changes', async ({ page }) => {
    // ⛔ § F-27's `eula_hash.rs`: acceptance is recorded against a hash of the
    // text, so a **materially changed** agreement asks again. That is the
    // promise the agreement itself makes, and it has to be true.
    //
    // ⚠ The stale acceptance is planted **before the application ever loads**
    // rather than written over a real one afterwards. Writing over it raced the
    // preferences module's own debounced save and lost — a test failing for a
    // reason that had nothing to do with the hash. This is also closer to the
    // real case: somebody who agreed to last year's text and then updated.
    await seedPreferences(page, {
      eula: { versionHash: 'deadbeefdeadbeef', acceptedAt: 1, appVersion: '0.0.1' },
    });

    await page.goto('/');
    await dismissSplash(page);
    await expect(page.getByTestId('eula')).toBeVisible();
  });

  test('does not ask again for the agreement it already has', async ({ page }) => {
    // The other direction, and the one that makes the test above mean
    // something: a *matching* hash is accepted without a word.
    await firstRun(page);
    await readToEnd(page);
    await page.getByTestId('eula-agree').click();
    await expect(page.getByTestId('app-frame')).toBeVisible();

    await expect
      .poll(
        async () =>
          (await storedPreferences<{ eula?: { versionHash?: string } }>(page))?.eula?.versionHash ??
          null,
      )
      .not.toBeNull();

    await page.reload();
    await dismissSplash(page);
    // ⛔⛔ **THE FRAME FIRST, OR THE ASSERTION BELOW CANNOT FAIL** — CRH5,
    // 2026-09-24. `main.tsx` renders nothing until `loadPreferences()` has
    // resolved, so straight after `reload()` there is no React tree at all and
    // "the agreement is absent" is true of an empty page — including on a build
    // that WOULD ask again a moment later. ⚠ `App` draws the frame and the
    // agreement in the same render (`{!accepted && <Eula />}` beside the
    // `app-frame` it covers), so once the frame is visible the decision has
    // been made, and a count of zero means it was "do not ask".
    await expect(page.getByTestId('app-frame')).toBeVisible();
    await expect(page.getByTestId('eula')).toHaveCount(0);
  });

  test('is reopenable from Settings → About at any time', async ({ page }) => {
    await firstRun(page);
    await readToEnd(page);
    await page.getByTestId('eula-agree').click();
    await expect(page.getByTestId('app-frame')).toBeVisible();

    // ⛔⛔ **THE CONSENT QUESTION FOLLOWS THE AGREEMENT, AND ITS SCRIM BLOCKS
    // EVERYTHING.** ▶ `UpdateConsent` arrived 2026-09-17 and asks once, on a
    // first run, before anything opens a socket — and Playwright gives every
    // test a fresh context, so this IS a first run. ⚠ The cases above never
    // reach the frame, so they never meet it; this one clicks a titlebar button
    // and sat retrying against the scrim until the test timed out.
    await answerUpdateConsent(page);

    await openSettings(page, 'about');
    await page.getByTestId('about-view-agreement').click();

    await expect(page.getByTestId('eula')).toBeVisible();
    // ⚠ Reading it again *is* an ordinary modal, so `Esc` closes this one.
    await page.getByTestId('eula-close').click();
    await expect(page.getByTestId('eula')).toHaveCount(0);
  });

  test('is operable from the keyboard alone', async ({ page }) => {
    // ⛔ Without this the whole application is unusable for a keyboard user:
    // *Agree* only enables once the text has been scrolled, and a scroll region
    // that cannot be focused cannot be scrolled.
    await firstRun(page);
    const text = page.getByTestId('eula-text');
    await text.focus();
    await expect(text).toBeFocused();
    await page.keyboard.press('End');
    await expect(page.getByTestId('eula-agree')).toBeEnabled();
  });

  test('is translated', async ({ page }) => {
    // ⛔ Charter rule 6 applies to the first thing a user ever sees.
    await firstRun(page);
    const english = await page.getByTestId('eula-agree').innerText();
    await page.evaluate(() => {
      localStorage.setItem(
        'freally-wavelyne.preferences',
        JSON.stringify({ locale: 'ja', panels: {}, panelSizes: {}, shortcuts: {} }),
      );
    });
    await page.reload();
    await dismissSplash(page);
    await expect(page.getByTestId('eula-agree')).not.toHaveText(english);
  });
});
