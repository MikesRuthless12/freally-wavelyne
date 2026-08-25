import { expect } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * Opening the application, the way every spec needs it.
 *
 * ⚠ **Three things happen between `goto` and a usable window, and each has
 * already broken a test in this suite.**
 *
 * 1. `goto` resolves before React has mounted. The first render waits on this
 *    machine's stored preferences (`main.tsx`), so there is a real gap in which
 *    the document exists and the application does not — a key pressed in that
 *    gap goes nowhere, because no listener is attached yet.
 * 2. From TASK-022 the **splash** covers everything at startup. It is a
 *    full-screen overlay that deliberately takes the first click, so a test that
 *    starts pressing immediately has its first action swallowed by a skip.
 * 3. From TASK-024A the **agreement** follows it. Playwright gives every test a
 *    fresh context, so **every test is a first run** and every test meets
 *    § F-27's gate.
 *
 * ⛔ None of it is worked around — it is *waited for*, because all three are how
 * the application really behaves. A test that hid the splash or seeded an
 * acceptance would be testing a build no user ever runs, and the gate is
 * precisely the thing least worth faking.
 */
export async function openApp(page: Page): Promise<void> {
  await page.goto('/');
  await enterApp(page);
}

/** Gets past the splash and the first-run agreement, and waits for the frame. */
export async function enterApp(page: Page): Promise<void> {
  await dismissSplash(page);
  await acceptAgreement(page);
  await expect(page.getByTestId('app-frame')).toBeVisible();
}

/**
 * Skips the splash and waits for it to finish leaving.
 *
 * ⚠ `Escape` rather than a click: a click lands somewhere, and "somewhere" is a
 * control in half the tests that call this.
 */
export async function dismissSplash(page: Page): Promise<void> {
  const splash = page.getByTestId('splash');

  // ⛔ **Waited for, not sampled.** `goto` resolves before React mounts — this
  // file's own docblock says so — so a bare `count()` returns 0 in that gap, no
  // `Escape` is sent, and the `toHaveCount(0)` below passes instantly against a
  // splash that has not rendered yet. The overlay then mounts *after* this
  // function returns and swallows the caller's first click. Every test that
  // opens the app went through here.
  await splash.waitFor({ state: 'visible', timeout: 5000 }).catch(() => undefined);

  if ((await splash.count()) > 0) await page.keyboard.press('Escape');
  // ⚠ The exit is the cut, so it takes `--duration-cut` to actually go. Acting
  // while it is still on screen means acting through a full-screen overlay.
  await expect(splash).toHaveCount(0);
}

/** Reads the agreement to the end and accepts it, if it is being asked for. */
export async function acceptAgreement(page: Page): Promise<void> {
  const gate = page.getByTestId('eula');

  // ⛔ **Wait for the gate itself, not for whichever of two things appears
  // first.** The frame renders *behind* the agreement — deliberately, so the
  // first frame after acceptance is not a flash of layout — so racing the two
  // resolves on the frame instantly and this returns while the gate is still
  // mounting. Every click afterwards then lands on the scrim.
  //
  // ⚠ The catch is for the handful of tests that plant an acceptance before
  // loading, where no gate ever appears. It is bounded, so a gate that genuinely
  // fails to appear still fails the test that needed it.
  await gate.waitFor({ state: 'visible', timeout: 5000 }).catch(() => undefined);
  if ((await gate.count()) === 0) return;

  // ⚠ Scrolled with `scrollTo` rather than by pressing `End`, because this runs
  // inside tests that are about something else entirely, and a keystroke here
  // would be one more thing for them to be wrong about.
  await page.getByTestId('eula-text').evaluate((node) => {
    node.scrollTo({ top: node.scrollHeight });
  });
  await page.getByTestId('eula-agree').click();
  // ⚠ The **scrim**, not just the dialog: the scrim is what intercepts clicks,
  // and it outlives the dialog by the length of the cut.
  await expect(page.getByTestId('eula-scrim')).toHaveCount(0);
}

/**
 * Is anything actually **painted** inside this box that was not there before?
 *
 * ⛔ The assertion the rest of the suite could not make. Ronin's modals and
 * regions appear through a CSS **mask**, and a mask does not affect hit
 * testing — so an element wiped to fully transparent stays `visible` to
 * Playwright, stays clickable, and passes every attribute assertion, while the
 * window is blank. That shipped for a whole task and was caught by eye.
 *
 * Comparing real pixels before and after is the only check that can see it.
 */
export async function paintsSomethingNew(
  page: Page,
  clip: { x: number; y: number; width: number; height: number },
  before: Buffer,
): Promise<boolean> {
  const after = await page.screenshot({ clip });
  return !after.equals(before);
}
