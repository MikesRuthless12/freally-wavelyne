import { expect, test } from '@playwright/test';

/**
 * The splash — § F-21's own three tests, plus the one that matters most.
 *
 * ⛔ **It must never extend cold start.** The application loads behind it, so
 * the splash is measured against how long it stands between a launch and a
 * usable arrangement — not against how long its animation is.
 */

/** § F-21's floor plus the cut, with room for a slow CI runner. */
const GENEROUS_MS = 4000;

test.describe('the splash', () => {
  test('appears, then leaves on its own', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('splash')).toBeVisible();
    await expect(page.getByTestId('splash-wordmark')).toHaveText('Freally Ronin');
    // ⛔ It goes away by itself. A splash that needs to be dismissed is a modal.
    await expect(page.getByTestId('splash')).toHaveCount(0, { timeout: GENEROUS_MS });
    await expect(page.getByTestId('app-frame')).toBeVisible();
  });

  test('is actually drawn, not merely present', async ({ page }) => {
    // ⛔ The splash leaves through the same mask every modal uses, and a
    // masked-out overlay is invisible while still covering the window. This
    // compares pixels against the application underneath it.
    await page.goto('/');
    await expect(page.getByTestId('splash')).toBeVisible();
    const clip = { x: 400, y: 200, width: 400, height: 300 };
    const covered = await page.screenshot({ clip });

    await expect(page.getByTestId('splash')).toHaveCount(0, { timeout: GENEROUS_MS });
    const uncovered = await page.screenshot({ clip });

    expect(covered.equals(uncovered), 'the splash covered nothing').toBe(false);
  });

  test('is skipped by any key, immediately', async ({ page }) => {
    // § F-21's `splash_skip.spec.ts`: a key press at 100 ms lands on the
    // arrangement.
    await page.goto('/');
    await expect(page.getByTestId('splash')).toBeVisible();
    await page.waitForTimeout(100);
    await page.keyboard.press('a');
    await expect(page.getByTestId('splash')).toHaveCount(0, { timeout: 1500 });
  });

  test('is skipped by a click', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('splash')).toBeVisible();
    await page.mouse.click(400, 400);
    await expect(page.getByTestId('splash')).toHaveCount(0, { timeout: 1500 });
  });

  test('is not skipped by a bare modifier', async ({ page }) => {
    // ⚠ Somebody holding Shift is on their way to a chord, not asking to skip.
    // A splash that vanishes at the first modifier feels like it is dodging.
    await page.goto('/');
    await expect(page.getByTestId('splash')).toBeVisible();
    await page.keyboard.down('Shift');
    await expect(page.getByTestId('splash')).toBeVisible();
    await page.keyboard.up('Shift');
  });

  test('offers a real button, reachable from the keyboard', async ({ page }) => {
    // ⛔ The button's job is **discoverability**, not mechanism: any key and any
    // click already skip. What it adds is that a keyboard user tabbing through,
    // and a screen-reader user listening, are told that skipping is possible at
    // all — which "press anything" never tells anybody.
    //
    // ⚠ It is focused and pressed rather than clicked. A `click()` sends
    // `pointerdown` first, the window-level skip fires on that, and the element
    // is gone before the click lands — the button removing itself out from under
    // its own click. That is correct behaviour and a useless assertion.
    await page.goto('/');
    const skip = page.getByTestId('splash-skip');
    await expect(skip).toBeVisible();
    await expect(skip).toHaveText(/\S/);

    await skip.focus();
    await expect(skip).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('splash')).toHaveCount(0, { timeout: 1500 });
  });

  test('announces itself rather than sitting there silently', async ({ page }) => {
    await page.goto('/');
    const splash = page.getByTestId('splash');
    await expect(splash).toHaveRole('status');
    expect(await splash.getAttribute('aria-label')).toBeTruthy();
  });

  test('never stands between a launch and a usable window for long', async ({ page }) => {
    // ⛔ § F-21: the three-second budget is measured to a *usable arrangement*.
    // This is the part of it the splash is responsible for.
    const started = Date.now();
    await page.goto('/');
    await expect(page.getByTestId('app-frame')).toBeVisible();
    await expect(page.getByTestId('splash')).toHaveCount(0, { timeout: GENEROUS_MS });
    const elapsed = Date.now() - started;
    expect(elapsed, `the splash held the window for ${elapsed}ms`).toBeLessThan(GENEROUS_MS);
  });

  test('renders the arrangement behind it, not after it', async ({ page }) => {
    // ⛔ "The app loads behind it." If the frame only mounted once the splash
    // had gone, the splash would be pure added time rather than covered time.
    await page.goto('/');
    await expect(page.getByTestId('splash')).toBeVisible();
    await expect(page.getByTestId('app-frame')).toBeAttached();
  });

  test('under reduced motion: a still frame and a determinate line, no blade', async ({ page }) => {
    // ⛔ § F-21's `splash_reduced.spec.ts`: the animation layer never mounts.
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('/');

    const splash = page.getByTestId('splash');
    await expect(splash).toHaveAttribute('data-reduced', 'true');
    // A determinate progress line, with a real value on it.
    const progress = page.getByTestId('splash-progress');
    await expect(progress).toHaveRole('progressbar');
    expect(await progress.getAttribute('aria-valuenow')).toBeTruthy();

    // ⛔ And no wipe layer at all — the class that carries the mask is absent.
    await expect(splash).not.toHaveClass(/ronin-cut/);
    await expect(splash).toHaveClass(/ronin-fade/);

    await expect(splash).toHaveCount(0, { timeout: GENEROUS_MS });
  });

  test('loads the downscaled artwork, never the 2 MB source', async ({ page }) => {
    // ⛔ § F-21: "never decode the 2 MB source PNG on the startup path". Decode
    // cost is a function of pixels, and this is the one screen whose whole job
    // is to appear immediately.
    const images: string[] = [];
    page.on('request', (request) => {
      if (request.resourceType() === 'image') images.push(request.url());
    });

    await page.goto('/');
    await expect(page.getByTestId('splash')).toBeVisible();
    await expect(page.getByTestId('splash')).toHaveCount(0, { timeout: GENEROUS_MS });

    expect(images.length, 'the splash requested no artwork at all').toBeGreaterThan(0);
    for (const url of images) {
      expect(url, 'the splash reached for the full-size source').not.toMatch(
        /FreallyRoninSplashScreenLogo/i,
      );
    }
  });
});
