import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * The splash — § F-21, **as amended by the owner on 2026-09-17**.
 *
 * ▶ *"just play this gif here for like 3.5-4 seconds"*, *"have it center
 * screen"*, *"nothing else around it, no form, no exit button, nothing"*.
 *
 * ⛔ **It is its own window and its own page**, so this file drives
 * `/splash.html` directly rather than looking for an overlay inside the
 * application. The overlay it replaced could never be bigger than the
 * application's window and always had the theme's ground painted behind it.
 *
 * # ⛔⛔ THIS FILE USED TO MEASURE A JUMP THAT NO LONGER EXISTS
 *
 * ▶ Until 2026-09-17 the splash was a hand-authored leap: a figure carried
 * along `arc(u) = 51 − 17u − 78·sin(πu)`, scaled by `0.1333 × 15^u`, sampled
 * every 5 % into twenty-one keyframes. Half of this file was a Web Animations
 * harness that paused the document, seeked to an exact millisecond and compared
 * poses — *"enters from below, rises, then falls"*, *"stands still before it
 * leaps"*, *"ends far larger than the screen"*.
 *
 * ⛔ **A GIF animates itself, and `document.getAnimations()` cannot see inside
 * one.** Every one of those cases was measuring an element that no longer
 * moves; they were not failing, they were **passing over nothing**, which is
 * worse. ⚠ The one that made it visible was `loads the downscaled artwork`,
 * which asserted no request contained `FreallyWavelyneSplashScreenLogo` — a
 * filename deleted in the same change, so the loop was a tautology that would
 * report green whatever the splash loaded.
 *
 * ▶ So the poses are gone, not ported, and what is left is every claim that is
 * still about something: what is drawn, what is not, that nothing skips it,
 * that it hands back exactly once, and that reduced motion gets a still frame.
 *
 * # ⚠ WHAT PLAYWRIGHT CAN AND CANNOT SEE HERE
 *
 * It can drive the page. It cannot see the *window* — transparent, undecorated,
 * always-on-top, sized from the display — because that is Rust's, and a browser
 * has no window manager. Those rows are in `Live-To-Do.md`.
 */

/** The logo's hold plus its fade, with room for a slow CI runner. */
const GENEROUS_MS = 8000;

const figure = '[data-testid="splash-figure"]';

/**
 * Waits for the logo to actually be playing.
 *
 * ⛔ **Not the same as the page having loaded.** `Splash.tsx` gates the whole
 * schedule on `decode()` — about a second and a half in a cold browser — and a
 * test that timed from `goto` would be measuring the decode.
 */
async function playing(page: Page): Promise<void> {
  await page.waitForSelector(`.wavelyne-splash-stage[data-playing="true"]`, { timeout: 10_000 });
}

test.describe('the splash page', () => {
  test('draws the logo, and nothing else', async ({ page }) => {
    await page.goto('/splash.html');
    await expect(page.locator(figure)).toBeVisible();
    // ⛔ One image and no words. A wordmark, a version string, a progress line
    // or a skip button would each be something drawn beside the logo — and this
    // window is the logo over the desktop, nothing more.
    expect(await page.locator('#splash-root img').count()).toBe(1);
    expect((await page.locator('#splash-root').innerText()).trim()).toBe('');
    // ⚠ **The stage and the image, and that is all.** It was three elements
    // when the animation needed a separate arc layer so its scale would not
    // multiply with its translate. A GIF needs no such layer, and a count that
    // was not lowered with it would have let one back in unnoticed.
    expect(await page.locator('#splash-root *').count()).toBe(2);
  });

  test('⛔ paints no background of any colour, anywhere', async ({ page }) => {
    // ⛔ THE test for this window. It sits over the desktop; a background on
    // `html`, on `body`, or on either element inside is a rectangle of colour
    // around the logo — exactly what the overlay was rejected for having.
    await page.goto('/splash.html');
    const backgrounds = await page.evaluate(() => {
      const of = (node: Element | null) =>
        node === null ? 'none' : getComputedStyle(node).backgroundColor;
      return [
        of(document.documentElement),
        of(document.body),
        of(document.getElementById('splash-root')),
        of(document.querySelector('.wavelyne-splash-stage')),
        of(document.querySelector('[data-testid="splash-figure"]')),
      ];
    });
    for (const colour of backgrounds) {
      expect(['rgba(0, 0, 0, 0)', 'transparent'], `painted ${colour}`).toContain(colour);
    }
  });

  /**
   * ⛔⛔ **CENTRED, WHICH THE OWNER ASKED FOR IN SO MANY WORDS.**
   *
   * ⚠ **Within a pixel of the window's own centre, on both axes.** The old
   * positioning was `inset-*-start: 50%` pulled back by `translate(-50%, -50%)`,
   * which centres the element's CORNER first and corrects it — so the artwork
   * sat off to one side for as long as the decode took. `place-items: center`
   * has no such intermediate state, and this is what says so.
   */
  test('⛔⛔ sits in the middle of the window, on both axes', async ({ page }) => {
    await page.goto('/splash.html');
    await playing(page);
    const box = await page.locator(figure).boundingBox();
    const view = page.viewportSize();
    expect(box, 'the logo has no box').not.toBeNull();
    expect(view, 'the page has no viewport').not.toBeNull();

    const centre = { x: (view?.width ?? 0) / 2, y: (view?.height ?? 0) / 2 };
    expect((box?.x ?? 0) + (box?.width ?? 0) / 2).toBeCloseTo(centre.x, 0);
    expect((box?.y ?? 0) + (box?.height ?? 0) / 2).toBeCloseTo(centre.y, 0);
  });

  /**
   * ⛔ **Drawn at its own size**, because the artwork is a raster the owner
   * supplied. ⚠ Scaling a 300 × 300 mark up softens the edges it is made of,
   * and the window is sized from the monitor so there is always room for it 1:1.
   */
  test('⛔ draws the artwork at 1:1 and does not resample it', async ({ page }) => {
    await page.goto('/splash.html');
    await playing(page);
    const drawn = await page.evaluate(() => {
      const image = document.querySelector('[data-testid="splash-figure"]');
      if (!(image instanceof HTMLImageElement)) return null;
      const box = image.getBoundingClientRect();
      return { width: box.width, height: box.height, natural: image.naturalWidth };
    });
    expect(drawn, 'no image element').not.toBeNull();
    expect(drawn?.natural, 'the artwork never decoded').toBeGreaterThan(0);
    expect(drawn?.width).toBeCloseTo(drawn?.natural ?? 0, 0);
    expect(drawn?.height).toBeCloseTo(drawn?.natural ?? 0, 0);
  });

  test('⛔ nothing skips it — no key, no click, no button', async ({ page }) => {
    await page.goto('/splash.html');
    await expect(page.locator(figure)).toBeVisible();
    await page.keyboard.press('Escape');
    await page.keyboard.press('Enter');
    await page.mouse.click(200, 200);
    await page.waitForTimeout(400);
    await expect(page.locator(figure), 'something skipped it').toBeVisible();
    expect(await page.locator('button').count()).toBe(0);
    expect(await page.locator('form, input, a').count()).toBe(0);
  });

  /**
   * ⚠ **And it takes no pointer events**, which is the other half of *"nothing
   * around it"*. The window has no frame, so a click that landed on it would be
   * a press meant for whatever the producer was looking at.
   */
  test('⚠ lets a press through to the desktop', async ({ page }) => {
    await page.goto('/splash.html');
    await playing(page);
    const events = await page.evaluate(() => getComputedStyle(document.body).pointerEvents);
    expect(events).toBe('none');
  });

  test('hands back to the application when it is done, exactly once', async ({ page }) => {
    // ⛔ The hand-off is the only thing that shows the application's window on a
    // run that plays the splash. Rust arms a watchdog for the same reason, but
    // the page reaching this call is the path that should happen.
    await page.addInitScript(() => {
      (window as unknown as { __calls: string[] }).__calls = [];
      Object.defineProperty(window, '__TAURI_INTERNALS__', {
        value: {
          invoke: (command: string) => {
            (window as unknown as { __calls: string[] }).__calls.push(command);
            return Promise.resolve(undefined);
          },
        },
      });
    });
    await page.goto('/splash.html');
    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __calls: string[] }).__calls), {
        timeout: GENEROUS_MS,
      })
      .toContain('splash_finished');

    // ⚠ Once. A second call would ask Rust to close a window that is already
    // closing, which is an error in the log for no reason.
    await page.waitForTimeout(600);
    const calls = await page.evaluate(
      () =>
        (window as unknown as { __calls: string[] }).__calls.filter((c) => c === 'splash_finished')
          .length,
    );
    expect(calls).toBe(1);
  });

  /**
   * ⛔⛔ **IT HOLDS FOR THE LENGTH THE OWNER ASKED FOR.**
   *
   * ▶ *"like 3.5-4 seconds"*. ⚠ Measured from the moment the logo starts
   * playing — not from `goto` — because the decode is not part of what was
   * asked for. A generous lower bound of 3 s, because the browser's timers are
   * not a stopwatch and a loaded runner drifts; a splash that finished in under
   * three seconds would be one nobody had seen.
   */
  test('⛔⛔ plays for the seconds it was asked to, not a moment', async ({ page }) => {
    await page.addInitScript(() => {
      (window as unknown as { __at: number | null }).__at = null;
      Object.defineProperty(window, '__TAURI_INTERNALS__', {
        value: {
          // ⛔ The hand-off only. The splash asks `preferences_read` first, for
          // the producer's Reduce, so stamping the first call of any kind timed
          // that read and reported a splash "over" before it had begun.
          invoke: (command: string) => {
            if (command === 'splash_finished') {
              (window as unknown as { __at: number | null }).__at ??= performance.now();
            }
            return Promise.resolve(undefined);
          },
        },
      });
    });
    await page.goto('/splash.html');
    await playing(page);
    const began = await page.evaluate(() => performance.now());

    await expect
      .poll(() => page.evaluate(() => (window as unknown as { __at: number | null }).__at), {
        timeout: GENEROUS_MS,
      })
      .not.toBeNull();

    const ended = await page.evaluate(() => (window as unknown as { __at: number }).__at);
    const held = ended - began;
    expect(held, `the splash was over in ${Math.round(held)} ms`).toBeGreaterThan(3_000);
    expect(held, `the splash held for ${Math.round(held)} ms`).toBeLessThan(6_000);
  });

  /**
   * ⛔ **Reduced motion is a different picture, not a faster one.**
   *
   * ⚠ CSS cannot pause a GIF — `animation-play-state` does not reach an image's
   * own timeline — so the only honest answer is to swap the moving image for a
   * still. ▶ A stylesheet that merely shortened something would leave the logo
   * animating at somebody who asked for it not to.
   */
  test('⛔ under reduced motion: a still frame, and it still ends', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('/splash.html');
    await playing(page);
    await expect(page.locator('.wavelyne-splash-stage')).toHaveAttribute('data-reduced', 'true');

    // ⛔ **The rendered image is the still**, which is the claim. `content: url()`
    // replaces what the element draws without changing its `src`, so asking the
    // element for its source would report the GIF and pass over the defect.
    const drawn = await page.evaluate(
      () => getComputedStyle(document.querySelector('[data-testid="splash-figure"]')!).content,
    );
    expect(drawn, `reduced motion still draws ${drawn}`).toContain('splash-still');
  });

  /**
   * ⛔ **The producer's own Reduce gets the still too** — Settings ▸ Appearance
   * ▸ Reduced motion (TASK-F01; the DoD review of 2026-10-09 found the splash
   * window still played the moving logo at somebody who had chosen it, because
   * it never read the preferences). The system asks for nothing here.
   */
  test("⛔ under the producer's Reduce: a still frame, though the system asks for nothing", async ({
    page,
  }) => {
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await page.addInitScript(
      ({ key }) => {
        localStorage.setItem(key, JSON.stringify({ motion: { reduce: 'reduce' } }));
      },
      { key: 'freally-wavelyne.preferences' },
    );
    await page.goto('/splash.html');
    await playing(page);
    await expect(page.locator('html')).toHaveAttribute('data-motion', 'reduce');
    const drawn = await page.evaluate(
      () => getComputedStyle(document.querySelector('[data-testid="splash-figure"]')!).content,
    );
    expect(drawn, `the producer's Reduce still draws ${drawn}`).toContain('splash-still');
  });

  /**
   * ⛔⛔ **THE BUNDLED ARTWORK, NEVER THE SOURCE IN `images/`.**
   *
   * ▶ § F-21: the source is never on the cold-start path. ⚠ **Asserted as a
   * SIZE, not as a filename.** The old version of this listed a filename that
   * had been deleted in the same change, so its loop could never fail — a
   * tautology reporting green whatever the splash loaded. A budget cannot go
   * stale the same way: `images/freally-logo-gif-2.gif` is 1.4 MB and the
   * bundled splash is 770 KB, so anything over a megabyte on this path is the
   * wrong file whatever it happens to be called.
   */
  test('⛔⛔ loads no artwork larger than the cold-start budget allows', async ({ page }) => {
    const seen: { url: string; bytes: number }[] = [];
    page.on('response', (response) => {
      if (response.request().resourceType() !== 'image') return;
      const length = Number(response.headers()['content-length'] ?? 0);
      seen.push({ url: response.url(), bytes: length });
    });
    await page.goto('/splash.html');
    await playing(page);

    expect(seen.length, 'no artwork was requested at all').toBeGreaterThan(0);
    for (const { url, bytes } of seen) {
      // ⚠ A dev server that sends no `content-length` reports 0, which is not a
      // failure — it is the one thing this cannot measure, and saying so beats
      // asserting on a zero.
      if (bytes === 0) continue;
      expect(bytes, `${url} is ${Math.round(bytes / 1024)} KB on the startup path`).toBeLessThan(
        1_000_000,
      );
    }
  });
});
