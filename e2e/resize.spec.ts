import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * § F-35 — **the seamless stretch**, measured in a browser that actually lays
 * out.
 *
 * ⚠ *"This is what separates a native-feeling DAW from a web page in a window,
 * and it is the single most common way a Tauri app gives itself away."* The
 * failure is a **dead gutter**: a toolbar that stops halfway across, a panel
 * that grows while the row inside it does not. It is invisible in a unit test,
 * invisible at the one window size the developer happens to use, and obvious in
 * a screenshot from anybody else.
 *
 * ⛔ Rows that must meet their container's edge carry `data-fluid-row`, and this
 * file sweeps **every** element carrying it. A new toolbar joins the gate by
 * existing rather than by somebody remembering to add it to a list — the same
 * reason the Playwright projects are defined by a rule.
 */

/** § F-35's own list, plus 1280 (the minimum) and the two common laptop widths. */
import { openApp } from './support';

const WIDTHS = [1280, 1366, 1440, 1600, 1920, 2560, 3200, 3840];

/** The height is fixed: this is a width sweep, and 720 is the documented floor. */
const HEIGHT = 720;

async function open(page: Page, width: number): Promise<void> {
  await page.setViewportSize({ width, height: HEIGHT });
  await openApp(page);
}

test.describe('§ F-35: the seamless stretch', () => {
  for (const width of WIDTHS) {
    test(`leaves no gutter at ${width}px`, async ({ page }) => {
      await open(page, width);

      const rows = page.locator('[data-fluid-row]');
      const count = await rows.count();
      // ⛔ Zero rows is a failure, not a pass. If the attribute is renamed or
      // dropped, this whole sweep silently measures nothing at eight widths.
      expect(count, 'no fluid rows found — the gate is measuring nothing').toBeGreaterThan(0);

      for (let index = 0; index < count; index += 1) {
        const gap = await rows.nth(index).evaluate((row) => {
          const last = row.lastElementChild;
          if (last === null) return { label: 'empty row', gap: 0 };
          const style = getComputedStyle(row);
          const rowRight =
            row.getBoundingClientRect().right - Number.parseFloat(style.paddingRight);
          return {
            label: row.getAttribute('aria-label') ?? row.tagName,
            gap: rowRight - last.getBoundingClientRect().right,
          };
        });
        // ⚠ 1 px, from § F-35's own wording. Sub-pixel rounding is real at
        // fractional scale factors; four pixels of empty space is a gutter.
        expect(
          Math.abs(gap.gap),
          `${gap.label} leaves ${gap.gap.toFixed(2)}px at its trailing edge`,
        ).toBeLessThanOrEqual(1);
      }
    });

    test(`keeps every hit target at ${width}px`, async ({ page }) => {
      await open(page, width);
      // ⛔ § F-35: "hit targets never go below 24 × 24 CSS px, whatever the
      // scale factor says". `--ui-scale` bottoms out at 0.85, so anything sized
      // purely by the factor would be 20 px on a narrow window.
      const small = await page.evaluate(() => {
        const offenders: string[] = [];
        const interactive = document.querySelectorAll(
          'button:not(:disabled), [role="separator"], select, input',
        );
        for (const node of interactive) {
          const box = node.getBoundingClientRect();
          if (box.width === 0 && box.height === 0) continue; // not rendered
          if (box.width < 24 || box.height < 24) {
            offenders.push(
              `${node.tagName}${node.getAttribute('data-testid') ?? ''} ` +
                `${box.width.toFixed(1)}x${box.height.toFixed(1)}`,
            );
          }
        }
        return offenders;
      });
      expect(small, `below 24x24:\n${small.join('\n')}`).toEqual([]);
    });
  }

  test('never scrolls the page sideways, at any width', async ({ page }) => {
    // ⚠ **Entered once, then resized.** Re-entering the application for each of
    // eight widths means eight splashes and eight first-run agreements, which
    // takes the test past its timeout — and resizing a live window is the
    // situation the rule is actually about. A user drags a window edge; they do
    // not relaunch at each size.
    await open(page, WIDTHS[0] ?? 1280);
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: HEIGHT });
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(overflow, `${width}px: the layout is ${overflow}px too wide`).toBeLessThanOrEqual(0);
    }
  });

  test('publishes one scale factor, clamped, and type at a lower rate', async ({ page }) => {
    // ⚠ Entered once and resized, for the same reason as above.
    await open(page, 1440);
    for (const [width, expected] of [
      [1280, 0.889],
      [1440, 1],
      [1920, 1.333],
      [3840, 1.35],
    ] as const) {
      await page.setViewportSize({ width, height: HEIGHT });

      // ⛔ **Polled, not read once.** `setViewportSize` resolves as soon as the
      // viewport is set; `observeScale`'s `ResizeObserver` publishes on the
      // frame *after* that. A single `evaluate` reads the previous width's
      // factor — it read exactly `1` here, the value from 1440, and the only
      // reason this was ever green is that the tests before it happened to give
      // the observer a frame. Found by `ci:local`, which runs two workers.
      await expect
        .poll(
          async () =>
            page
              .getByTestId('app-frame')
              .evaluate((node) => Number(getComputedStyle(node).getPropertyValue('--ui-scale'))),
          { message: `${width}px: the scale factor never reached the new width` },
        )
        .toBeCloseTo(expected, 1);

      const values = await page.getByTestId('app-frame').evaluate((node) => ({
        scale: Number(getComputedStyle(node).getPropertyValue('--ui-scale')),
        type: Number(getComputedStyle(node).getPropertyValue('--ui-type-scale')),
      }));
      // ⚠ The frame is narrower than the viewport by its own borders, so the
      // factor is close to but not exactly the viewport's ratio.
      expect(values.scale, `${width}px`).toBeCloseTo(expected, 1);
      // ⛔ Type moves in the same direction and by less. Equal rates make a 4K
      // display read as a zoomed screenshot.
      if (expected !== 1) {
        expect(Math.abs(values.type - 1)).toBeLessThan(Math.abs(values.scale - 1));
      }
    }
  });
});

test.describe('the collapse order', () => {
  test('sheds regions in the documented order as the window narrows', async ({ page }) => {
    // ⛔ peers → explorer → mixer → editor, from `product-vision.md` § Layout
    // system. ⚠ These widths are reached in real life: the window's own minimum
    // is 1280 *physical* pixels, and at the 150 % scaling Windows ships with on
    // a laptop that is about 853 CSS pixels.
    await open(page, 1280);
    for (const id of ['room', 'explorer', 'mixer', 'editor']) {
      await expect(page.getByTestId(`region-${id}`)).toBeVisible();
    }

    await page.setViewportSize({ width: 1100, height: HEIGHT });
    await expect(page.getByTestId('region-room')).toBeHidden();
    await expect(page.getByTestId('region-explorer')).toBeVisible();

    await page.setViewportSize({ width: 900, height: HEIGHT });
    await expect(page.getByTestId('region-explorer')).toBeHidden();
    await expect(page.getByTestId('region-mixer')).toBeVisible();

    await page.setViewportSize({ width: 780, height: HEIGHT });
    await expect(page.getByTestId('region-mixer')).toBeHidden();
    await expect(page.getByTestId('region-editor')).toBeVisible();

    await page.setViewportSize({ width: 650, height: HEIGHT });
    await expect(page.getByTestId('region-editor')).toBeHidden();
    // ⛔ The arrangement never goes. It is what the window is for, and a DAW
    // with nowhere to put a clip is not a smaller DAW.
    await expect(page.getByTestId('region-arrangement')).toBeVisible();
  });

  test('marks the button for a region the window cannot fit, and still opens it', async ({
    page,
  }) => {
    // ⛔⛔ **THIS USED TO ASSERT THE BUTTON WAS *DISABLED*, AND THAT WAS THE
    // BUG.**
    //
    // ▶ § F-34's disabled state is right for a control that can do nothing. ⚠ But
    // this button is a collapsed region's **only opener** — so disabling it made
    // the region unreachable, and for the room that made § F-07's sixty-second
    // target unreachable rather than slow. ⛔ A 1280-*physical*-pixel laptop at
    // the 150 % scaling Windows ships with is about **853 CSS px**, so it was
    // every ordinary machine, not an edge.
    //
    // ✅ **Collapsing is a default a producer can overrule.** The sentence stays,
    // as a hint rather than a refusal: the region will be cramped, and saying so
    // before the press is the honest half of what the disabled state was doing.
    await open(page, 900);
    const room = page.getByTestId('panel-button-room');
    await expect(room).toBeEnabled();
    await expect(room).toHaveAttribute('aria-pressed', 'false');
    await expect(page.getByTestId('region-room')).toBeHidden();
    // ⚠ The *why* is still carried, on the hint rather than in a refusal.
    expect(await room.getAttribute('data-hint')).toMatch(/narrow|schmal|狭|窄|étroit/i);

    // ⛔⛔ **AND PRESSING IT ACTUALLY OPENS THE ROOM.** ▶ This is the property
    // that was broken — not the attribute, the reachability. A button that is
    // enabled and does nothing would pass every assertion above.
    await room.click();
    await expect(page.getByTestId('region-room')).toBeVisible();
    await expect(room).toHaveAttribute('aria-pressed', 'true');

    // ⚠ **THE NEGATIVE CONTROL** — a region nobody asked for stays collapsed at
    // this width, so overruling one is not overruling the table.
    await expect(page.getByTestId('region-explorer')).toBeHidden();
  });
});

test.describe('the splitters', () => {
  test('resize a region with the keyboard alone', async ({ page }) => {
    // ⛔ A splitter you can only drag is a layout a keyboard user cannot change.
    await open(page, 1440);
    const splitter = page.getByTestId('splitter-explorer');
    const widthOf = () =>
      page.getByTestId('region-explorer').evaluate((node) => node.getBoundingClientRect().width);

    await splitter.focus();
    await expect(splitter).toBeFocused();
    const before = await widthOf();

    await page.keyboard.press('ArrowRight');
    await page.keyboard.press('ArrowRight');
    await expect.poll(widthOf).toBeGreaterThan(before);

    // ⚠ `Home` collapses to the minimum rather than to zero: a region dragged to
    // nothing has no handle left to drag back, and `End` needs something to
    // restore from.
    await page.keyboard.press('Home');
    await expect.poll(widthOf).toBeLessThan(before);
    await page.keyboard.press('End');
    await expect.poll(widthOf).toBeGreaterThan(before);
  });

  test('resizes with the pointer, and remembers it', async ({ page }) => {
    await open(page, 1440);
    const widthOf = () =>
      page.getByTestId('region-explorer').evaluate((node) => node.getBoundingClientRect().width);
    const before = await widthOf();

    const handle = page.getByTestId('splitter-explorer');
    const box = await handle.boundingBox();
    expect(box).not.toBeNull();
    if (box === null) return;

    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width / 2 + 90, box.y + box.height / 2, { steps: 8 });
    await page.mouse.up();

    await expect.poll(widthOf).toBeGreaterThan(before + 60);

    // Per machine, and it survives a relaunch.
    const after = await widthOf();
    await page.reload();
    await expect(page.getByTestId('app-frame')).toBeVisible();
    // ⚠ Reloading immediately is deliberate, and it found a real defect: the
    // write is debounced by 250 ms, so closing the window inside that window
    // used to drop the change silently. `flushPreferences` on `pagehide` is why
    // this passes now — remove it and this line goes red with the default.
    await expect.poll(widthOf).toBeCloseTo(after, 0);
  });

  test('announces itself as an adjustable separator', async ({ page }) => {
    // ⚠ A separator that is focusable is announced as adjustable and screen
    // readers offer the arrow keys for it; a bare div with a grab cursor is
    // announced as nothing at all.
    await open(page, 1440);
    const splitter = page.getByTestId('splitter-explorer');
    await expect(splitter).toHaveRole('separator');
    await expect(splitter).toHaveAttribute('aria-orientation', 'vertical');
    expect(await splitter.getAttribute('aria-valuenow')).toBeTruthy();
    expect(await splitter.getAttribute('aria-label')).toBeTruthy();
  });
});
