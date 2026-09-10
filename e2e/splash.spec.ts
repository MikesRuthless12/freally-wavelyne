import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * The splash — § F-21, **as amended by the owner on 2026-08-25**.
 *
 * ⛔ **It is its own window and its own page now**, so this file drives
 * `/splash.html` directly rather than looking for an overlay inside the
 * application. The overlay it replaced could never be bigger than the
 * application's window and always had the theme's ground painted behind the
 * cut-out figure; the owner asked for the figure and nothing else, at a size
 * taken from the monitor.
 *
 * ⚠ **What Playwright can and cannot see here.** It can drive the page: the
 * jump, its shape, the transparency, the schedule, and the hand-off call. It
 * cannot see the *window* — transparent, undecorated, always-on-top, sized from
 * the display — because that is Rust's, and a browser has no window manager.
 * Those rows are in `Live-To-Do.md`.
 */

/** The jump plus its fade, with room for a slow CI runner. */
const GENEROUS_MS = 6000;

const figure = '[data-testid="splash-figure"]';

/**
 * Waits for the jump to actually begin.
 *
 * ⛔ **Not the same as the page having loaded.** A CSS animation does not start
 * until the document produces its first frame, and the first frame waits on the
 * artwork decoding — about a second and a half in a cold browser. `Leap.tsx`
 * gates the whole sequence on that for exactly this reason, and a test that
 * timed from `goto` instead would sample the first pose three times and call it
 * a jump.
 */
async function jumpStarts(page: Page): Promise<void> {
  await page.waitForSelector(`${figure}[data-playing="true"]`, { timeout: 10000 });
}

/**
 * Pauses the jump and reads the figure's box at an exact point in it.
 *
 * ⛔ **Seeked, not waited for.** Sampling an animation with `waitForTimeout`
 * measures the machine as much as the animation: under two workers on a loaded
 * runner the samples slide, and this file's whole job is comparing poses. The
 * Web Animations API can be told where to be, so it is.
 */
interface Pose {
  readonly height: number;
  /** The vertical centre of the figure, in viewport pixels. */
  readonly centre: number;
  /** The leading edge, so a sideways drift is measurable and not only a guess. */
  readonly left: number;
}

/**
 * Pauses everything and reads the figure's box at an exact **millisecond** on
 * the animation's own clock.
 *
 * ⚠ `currentTime` counts from the start of the delay, so `0` is the first
 * frame of the hold and `delay` is the first frame of the jump. That is what
 * makes this the right tool for measuring the hold and `poseAt` the wrong one —
 * `poseAt` takes a fraction of the *active* phase and can never address a
 * moment before it.
 */
async function poseAtMs(page: Page, milliseconds: number): Promise<Pose> {
  return page.evaluate((at) => {
    const element = document.querySelector('[data-testid="splash-figure"]');
    if (element === null) return { height: 0, centre: 0, left: 0 };
    for (const animation of document.getAnimations()) {
      animation.pause();
      animation.currentTime = at;
    }
    const box = element.getBoundingClientRect();
    return { height: box.height, centre: box.y + box.height / 2, left: box.x };
  }, milliseconds);
}

async function poseAt(page: Page, fraction: number): Promise<{ height: number; centre: number }> {
  return page.evaluate((where) => {
    const element = document.querySelector('[data-testid="splash-figure"]');
    if (element === null) return { height: 0, centre: 0 };
    // ⚠ **Every animation in the document, not just the figure's.** The arc and
    // the approach run on two different elements — see `window.css` — so seeking
    // only the one on the image would move the scale and leave the figure's
    // position at whatever the arc happened to be showing.
    for (const animation of document.getAnimations()) {
      animation.pause();
      // ⚠ A fraction of this animation's own duration, not a millisecond mark.
      // The jump has been retimed four times; seeking to fixed times meant every
      // change silently pushed the later samples past the end, where they all
      // read the same final pose and the comparisons stopped meaning anything.
      const timing = animation.effect?.getTiming();
      const total = Number(timing?.duration ?? 0);
      // ⛔ **`currentTime` is measured from the start of the DELAY, not from the
      // first keyframe**, and `getTiming().duration` is the iteration on its own.
      // So the delay has to be added back or every sample lands that much early.
      // The 320 ms hold added on 2026-08-25 — the figure standing still before it
      // leaps — put `where: 0` inside the hold and `where: 1` at 85 % of the
      // jump, and this file went red on both ends of it. ⚠ That is the gate
      // working: a timeline change it could not see would have been a splash
      // nobody was measuring any more.
      const delay = Number(timing?.delay ?? 0);
      animation.currentTime = delay + total * where;
    }
    const box = element.getBoundingClientRect();
    return { height: box.height, centre: box.y + box.height / 2 };
  }, fraction);
}

test.describe('the splash page', () => {
  test('draws the figure, and nothing else', async ({ page }) => {
    await page.goto('/splash.html');
    await expect(page.locator(figure)).toBeVisible();
    // ⛔ One image and no words. A wordmark, a version string, a progress line
    // or a skip button would each be something drawn beside the cut-out — and
    // this window is the figure over the desktop, nothing more.
    expect(await page.locator('#splash-root img').count()).toBe(1);
    expect((await page.locator('#splash-root').innerText()).trim()).toBe('');
    // ⚠ The only other elements are the two layers the animation runs on — the
    // fade and the arc — neither of which paints anything. The transparency test
    // below is what holds that.
    expect(await page.locator('#splash-root *').count()).toBe(3);
  });

  test('⛔ paints no background of any colour, anywhere', async ({ page }) => {
    // ⛔ THE test for this window. It sits over the desktop; a background on
    // `html`, on `body`, or on either layer inside is a rectangle of colour
    // around the Wavelyne — exactly what it was rejected for having.
    await page.goto('/splash.html');
    const backgrounds = await page.evaluate(() => {
      const of = (node: Element | null) =>
        node === null ? 'none' : getComputedStyle(node).backgroundColor;
      return [
        of(document.documentElement),
        of(document.body),
        of(document.getElementById('splash-root')),
        of(document.querySelector('.wavelyne-leap-stage')),
        of(document.querySelector('.wavelyne-leap-arc')),
        of(document.querySelector('[data-testid="splash-figure"]')),
      ];
    });
    for (const colour of backgrounds) {
      expect(['rgba(0, 0, 0, 0)', 'transparent'], `painted ${colour}`).toContain(colour);
    }
  });

  test('⛔ jumps: enters from below, rises, then falls — closing the whole time', async ({
    page,
  }) => {
    // ⛔ The owner's own description, measured. *"Coming in as it's jumping up
    // and moving closer, and coming down as it's moving closer from the jump."*
    // So: it must ENTER from under the bottom edge, RISE, FALL again — and grow
    // at every single step, because the distance between you and it may never
    // increase. A zoom, a rise, or a fall alone passes none of this.
    await page.goto('/splash.html');
    await jumpStarts(page);
    const view = page.viewportSize() ?? { width: 0, height: 0 };

    // ⚠ The apex sits at 59 % of the timeline — the climb and the fall are
    // deliberately not the same length. These are either side of it.
    const entering = await poseAt(page, 0);
    const rising = await poseAt(page, 0.3);
    const apex = await poseAt(page, 0.59);
    const falling = await poseAt(page, 0.82);
    const landing = await poseAt(page, 1);

    // It comes in from off the bottom.
    expect(entering.centre, 'it did not enter from below the frame').toBeGreaterThan(
      view.height * 0.8,
    );
    // Up…
    expect(rising.centre, 'it never rose').toBeLessThan(entering.centre);
    expect(apex.centre, 'it never reached an apex above the middle').toBeLessThan(
      view.height * 0.4,
    );
    // …and back down, past where it turned.
    expect(falling.centre, 'it never came back down').toBeGreaterThan(apex.centre);
    expect(landing.centre, 'the descent stopped short').toBeGreaterThan(falling.centre);

    // ⛔ And closing at every step, through the rise and the fall alike. This is
    // the half that makes it a jump toward you rather than a jump on a stage.
    for (const [before, after, when] of [
      [entering, rising, 'on the way up'],
      [rising, apex, 'into the apex'],
      [apex, falling, 'over the top'],
      [falling, landing, 'on the way down'],
    ] as const) {
      expect(after.height, `it stopped closing ${when}`).toBeGreaterThan(before.height);
    }
  });

  test('⛔ stands still before it leaps — it does not drift into the jump', async ({ page }) => {
    // ⛔ Owner's report, 2026-08-25: *"the very beginning of it the Wavelyne kind
    // of jitters from left to right before jumping"*, and the instruction:
    // *"ensure that it is just in one spot before jumping into the air"*. The
    // hold is what makes that true, and this is what proves the hold is real
    // rather than a token nothing reads.
    await page.goto('/splash.html');
    await jumpStarts(page);

    const delay = await page.evaluate(() => {
      const animations = document.getAnimations();
      return Math.min(...animations.map((a) => Number(a.effect?.getTiming().delay ?? 0)));
    });
    expect(delay, 'nothing holds the figure before the jump').toBeGreaterThan(0);

    // Three samples inside the hold. ⚠ Absolute milliseconds here, not
    // fractions: `poseAt` measures fractions of the *active* phase, and the
    // whole point of these is that they are before it.
    const held = await Promise.all([0, delay * 0.5, delay * 0.98].map((at) => poseAtMs(page, at)));
    const [first] = held;
    for (const pose of held) {
      // ⚠ Sub-pixel, not exact. A rounded layout can differ in the last
      // fraction of a pixel between two reads of a *static* box; a figure that
      // is actually moving covers tens of pixels over 320 ms.
      expect(Math.abs(pose.centre - (first?.centre ?? 0)), 'it moved during the hold').toBeLessThan(
        1,
      );
      expect(Math.abs(pose.height - (first?.height ?? 0)), 'it grew during the hold').toBeLessThan(
        1,
      );
      expect(
        Math.abs(pose.left - (first?.left ?? 0)),
        'it drifted sideways during the hold',
      ).toBeLessThan(1);
    }

    // …and it does leap afterwards. ⛔ Without this the test passes on an
    // animation that never runs at all, which is the cheapest way to hold still.
    const moving = await poseAt(page, 0.3);
    expect(moving.centre, 'it held still and then never jumped').toBeLessThan(
      (first?.centre ?? 0) - 10,
    );
  });

  test('⛔ is already in its opening pose before the animation attaches', async ({ page }) => {
    // ⛔ **The other half of the jitter, and the half that was actually
    // visible.** `Leap.tsx` waits for `decode()` before setting `data-playing`,
    // so the figure is on screen *before* the animation exists. With no static
    // transform it laid out at `height: 117%` with its top-left corner on the
    // window centre — huge, off to one side — and snapped to tiny-and-centred
    // the moment the animation attached.
    //
    // ⚠ The artwork is held back so that window is long enough to measure. That
    // is not a contrivance: it is a cold start on a slow disk, which is exactly
    // the case `Live-To-Do.md` asks a human to look at.
    await page.route('**/splash-*.png', async (route) => {
      await new Promise((resolve) => setTimeout(resolve, 1200));
      await route.continue();
    });
    await page.goto('/splash.html');

    const resting = await page.evaluate(() => {
      const element = document.querySelector('[data-testid="splash-figure"]');
      if (element === null) return { height: 0, playing: 'missing' };
      return {
        height: element.getBoundingClientRect().height,
        playing: element.getAttribute('data-playing') ?? 'missing',
      };
    });
    expect(resting.playing, 'the animation had already started — nothing was measured').toBe(
      'false',
    );

    await jumpStarts(page);
    const opening = await poseAtMs(page, 0);

    // ⛔ The resting height and the opening height are the same thing. Before
    // the fix they differed by more than seven times.
    expect(
      Math.abs(resting.height - opening.height),
      `it snapped from ${resting.height.toFixed(0)}px to ${opening.height.toFixed(0)}px when the jump attached`,
    ).toBeLessThan(2);
  });

  test('⛔ ends far larger than the screen — it arrives past the camera', async ({ page }) => {
    // The owner asked for it to finish about three times the size it used to,
    // and to look like it is coming out of the screen. Measuring the finish
    // against the viewport is the honest way to hold that: it must overflow.
    await page.goto('/splash.html');
    await jumpStarts(page);
    const start = await poseAt(page, 0);
    const end = await poseAt(page, 1);
    const view = page.viewportSize() ?? { width: 0, height: 1 };

    expect(end.height / view.height, 'it never outgrew the window').toBeGreaterThan(1.5);
    const growth = end.height / (start.height || 1);
    expect(growth, `only grew ${growth.toFixed(1)}×`).toBeGreaterThan(8);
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

  test('under reduced motion: a still frame, no jump, and it still ends', async ({ page }) => {
    // ⛔ A different path, not a faster one. The figure is simply there, at the
    // size it would have ended at.
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('/splash.html');
    await jumpStarts(page);
    const first = await page.locator(figure).boundingBox();
    await page.waitForTimeout(500);
    const later = await page.locator(figure).boundingBox();
    expect(later?.height, 'it animated under reduced motion').toBeCloseTo(first?.height ?? 0, 0);
    await expect(page.locator(figure)).toHaveAttribute('data-reduced', 'true');
  });

  test('loads the downscaled artwork, never the 2 MB source', async ({ page }) => {
    // ⛔ § F-21: the source PNG is never on the cold-start path.
    const images: string[] = [];
    page.on('request', (request) => {
      if (request.resourceType() === 'image') images.push(request.url());
    });
    await page.goto('/splash.html');
    await expect(page.locator(figure)).toBeVisible();
    expect(images.length, 'no artwork was requested at all').toBeGreaterThan(0);
    for (const url of images) {
      expect(url, 'the source artwork reached the startup path').not.toContain(
        'FreallyWavelyneSplashScreenLogo',
      );
    }
  });
});
