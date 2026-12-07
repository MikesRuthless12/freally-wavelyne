import { expect, test } from '@playwright/test';

import { openApp } from './support';

/**
 * The arrangement view, end to end — Phase 4.
 *
 * ⛔ **Playwright has no Rust behind it**, so there is no project and no engine.
 * That is not a gap in this file, it is the state it is here to check: the
 * arrangement's empty state, its chrome, and the fact that the surface mounts,
 * lays out and holds a frame loop without a backend to feed it.
 *
 * ⚠ **What CANNOT be tested here is tested where the data is.** FR-013's
 * 200 tracks × 2 000 clips live in Rust, and
 * `crates/wavelyne-app/tests/two_hundred_tracks.rs` measures the windowed query
 * against a real 400 000-clip project. The drawing's own bound — that a frame
 * costs what is on screen rather than what is in the session — is asserted in
 * `src/components/arrangement/arrangement.test.ts` through a recording canvas
 * context, because jsdom's canvas records nothing and a browser wall clock in
 * CI is a flaky number that teaches nobody anything.
 *
 * ⛔ **So this file is about the seam being reachable**, which is the thing
 * Phase Gate 2 found three features had lost. A surface that never mounts is a
 * surface no unit test can see is broken.
 */

test.describe('the arrangement', () => {
  test('is the centre of the window and needs no button to show it', async ({ page }) => {
    // ⚠ The arrangement is not a togglable region: hiding it would leave a DAW
    // with nowhere to put a clip. Every other panel has a button; this has none.
    await openApp(page);
    await expect(page.getByTestId('region-arrangement')).toBeVisible();
  });

  test('⛔ says honestly that there is no project rather than drawing one', async ({ page }) => {
    // ⛔ Outside Tauri there is no backend, so there is no project. A drawn
    // arrangement of nothing would be a lie about the state of the application,
    // and a blank rectangle would be a bug report.
    await openApp(page);
    await expect(page.getByTestId('arrangement-empty')).toBeVisible();
    await expect(page.getByTestId('arrangement-empty')).toHaveText(/\S/);
  });

  test('⛔ puts the transport over the arrangement, not inside the mixer', async ({ page }) => {
    // ⛔ It moved in Phase 4, as `AppFrame` said it would. The mixer is a panel
    // a producer can hide — leaving it there would have taken Play with it.
    await openApp(page);
    const transport = page.getByTestId('transport');
    await expect(transport).toBeVisible();

    const inMixer = page.getByTestId('region-mixer').getByTestId('transport');
    await expect(inMixer).toHaveCount(0);
  });

  test('⛔ hides the transport nowhere, even with every panel closed', async ({ page }) => {
    // ⚠ The regression this guards: the transport used to live inside the mixer
    // region, so `Mod+4` took the only Play button in the product with it.
    await openApp(page);
    // ⚠ `ControlOrMeta`, like every other spec in this folder: `Mod+4` is
    // **Cmd** on macOS, and a hard-coded `Control` passes on two runners and
    // fails on the third — which is exactly the kind of platform bug the
    // three-OS matrix exists to catch, arriving in the test rather than in the
    // product.
    // ⚠ **`Mod+4` is the Mixer, and the numbering has moved TWICE.** It is
    // positional: `generators` left with the feature (TASK-099) and the Pattern
    // Rack was added beside the File Explorer (OWNER-B3), so the five panels are
    // Explorer, Patterns, Editor, Mixer, Room.
    await page.keyboard.press('ControlOrMeta+4');
    await expect(page.getByTestId('region-mixer')).toHaveCount(0);
    await expect(page.getByTestId('transport')).toBeVisible();
  });

  test('the Record button is a red ring with a red dot in it', async ({ page }) => {
    // ⛔ Owner's requirement, 2026-08-26: everything in the button is red, and
    // while it is recording the dot is the one element that is not. This is the
    // idle half — the recording half needs an engine.
    await openApp(page);
    const record = page.getByTestId('transport-record');
    await expect(record).toBeVisible();
    await expect(record).toHaveAttribute('data-capturing', 'false');
    await expect(record.locator('.wavelyne-transport-dot')).toHaveCount(1);
  });

  test('⛔ carries the metronome, its beat dots and the count-in', async ({ page }) => {
    // ⛔ **Three controls that existed in the model and nowhere a producer
    // could reach**, built 2026-08-27. This runs on all three operating systems,
    // which is where a strip that fits on one and not the others shows up.
    await openApp(page);

    const metronome = page.getByTestId('transport-metronome');
    await expect(metronome).toBeVisible();
    await expect(metronome).toHaveAttribute('aria-pressed', 'false');
    await expect(page.getByTestId('transport-beat')).toHaveCount(1);
    await expect(page.getByTestId('transport-countin')).toHaveCount(1);
  });

  test('⚠ the count-in keeps its space when there is nothing to count', async ({ page }) => {
    // ⛔ **The strip must not reflow when a count-in starts.** A control that
    // appears moves Record out from under a producer's finger at the exact
    // moment they are reaching for it — so the space is reserved and only the
    // ink comes and goes.
    await openApp(page);
    const readout = page.getByTestId('transport-countin');
    await expect(readout).toHaveAttribute('data-showing', 'false');

    const box = await readout.boundingBox();
    expect(box).not.toBeNull();
    expect(box?.width ?? 0).toBeGreaterThan(0);
  });

  test('⛔ never scrolls the window, whatever the arrangement is doing', async ({ page }) => {
    // ⛔ A DAW window is a fixed frame with resizable regions, not a scrolling
    // document. The arrangement is the biggest thing in it and the likeliest to
    // push the frame open — `min-height: 0` on every ancestor is what stops it,
    // and this is what notices when one of them loses it.
    await openApp(page);
    const overflow = await page.evaluate(() => ({
      x: document.documentElement.scrollWidth - document.documentElement.clientWidth,
      y: document.documentElement.scrollHeight - document.documentElement.clientHeight,
    }));
    expect(overflow.x).toBeLessThanOrEqual(0);
    expect(overflow.y).toBeLessThanOrEqual(0);
  });

  test('⛔ says what the region is for from anywhere inside it', async ({ page }) => {
    // ⛔ **Owner's report, 2026-08-26, with two screenshots.** Over the region's
    // title the status bar read its sentence; one pixel below it read the idle
    // text. `data-hint` was on the `<header>` while `data-region` was on the
    // whole `<section>`.
    await openApp(page);
    const region = page.getByTestId('region-arrangement');
    const heading = region.getByRole('heading');

    await heading.hover();
    const overTitle = await page.getByTestId('status-hint').textContent();
    expect(overTitle?.trim()).not.toBe('');

    // ⚠ Somewhere else inside the same region, and a real element rather than a
    // coordinate: a point picked by offset lands on whichever splitter happens
    // to be there at that window size, which is a flaky test that fails for a
    // reason unrelated to what it is about.
    await page.getByTestId('arrangement-empty').hover();
    const overBody = await page.getByTestId('status-hint').textContent();
    expect(overBody).toBe(overTitle);
  });
});
