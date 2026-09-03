/**
 * ⛔ **A hidden window is not an idle one** — TASK-063A, FR-008.
 *
 * ⛔ **The hardest note in the task, and the one nothing on screen can show
 * you.** A detached panel that a producer closed goes on running: its webview
 * is hidden, not stopped. A hidden mixer polling `meter://` at frame rate would
 * drain the meter bank sixty times a second for a window nobody can see, on the
 * machine whose audio thread must not be starved — and the only symptom is
 * xruns somebody blames on their interface.
 */

import { beforeEach, afterEach, describe, expect, it, vi } from 'vitest';

import {
  isPanelAwake,
  panelRegion,
  resetPanelsForTest,
  usePanels,
  watchPanelVisibility,
} from './panels';
import { resetMetersForTest, watchMeters } from './meters';

const read = vi.fn(() => Promise.resolve(null));

vi.mock('../lib/meterBridge', () => ({
  readMeters: () => read(),
}));

/** What `panel_region` answers, per test. */
let answer: string | null = null;

vi.mock('../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn((name: string) =>
    Promise.resolve(name === 'panel_region' ? answer : undefined),
  ),
}));

/** The frame the poller asked for, so a test can be the clock. */
let nextFrame: FrameRequestCallback | undefined;

describe('a hidden window', () => {
  beforeEach(() => {
    read.mockClear();
    nextFrame = undefined;
    resetPanelsForTest();
    resetMetersForTest();
    vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
      nextFrame = callback;
      return 1;
    });
    vi.stubGlobal('cancelAnimationFrame', () => undefined);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('⛔ does no frame-rate work at all', () => {
    // ⛔ The claim, stated as the thing that would go wrong: the bank is drained
    // by reading it, so a window nobody can see would be taking peaks away from
    // the window somebody is watching.
    const stop = watchMeters();
    usePanels.setState({ awake: false });
    nextFrame?.(0);
    expect(read).not.toHaveBeenCalled();
    stop();
  });

  it('⛔ and starts again the moment it is shown', () => {
    // ⛔ The other half. A guard that never lifted would be a detached mixer
    // whose meters are dead for the rest of the session — and it would look
    // exactly like a mixer with nothing playing.
    const stop = watchMeters();
    usePanels.setState({ awake: false });
    nextFrame?.(0);
    usePanels.setState({ awake: true });
    nextFrame?.(0);
    expect(read).toHaveBeenCalledTimes(1);
    stop();
  });

  it('⚠ the loop keeps running while hidden, so showing it is instant', () => {
    // ⚠ Cancelling the loop and restarting it would cost a frame and a
    // subscription dance on every visibility change. One comparison per frame
    // is what the alternative costs.
    const stop = watchMeters();
    usePanels.setState({ awake: false });
    nextFrame?.(0);
    expect(nextFrame).not.toBeUndefined();
    stop();
  });

  it('⚠ every window is awake until something says otherwise', () => {
    // ⚠ The main window is never hidden in the sense that matters, and a
    // default of "asleep" would be an application whose meters never start.
    expect(isPanelAwake()).toBe(true);
  });

  it('⛔ follows the document rather than asking Tauri', () => {
    // ⚠ `visibilitychange` is one listener for every window, and a hidden
    // webview reports itself hidden — rather than a subscription per window
    // that has to be torn down.
    const hidden = vi.spyOn(document, 'visibilityState', 'get');
    hidden.mockReturnValue('hidden');
    const stop = watchPanelVisibility();
    expect(isPanelAwake()).toBe(false);

    hidden.mockReturnValue('visible');
    document.dispatchEvent(new Event('visibilitychange'));
    expect(isPanelAwake()).toBe(true);

    stop();
    hidden.mockReturnValue('hidden');
    document.dispatchEvent(new Event('visibilitychange'));
    expect(isPanelAwake()).toBe(true);
    hidden.mockRestore();
  });

  it('⚠ knows which region it is from its own LABEL, and trusts nothing else', async () => {
    // ⛔ **The window asks; it is not told.** Its Tauri label is what says
    // which region it is, and the page cannot choose that. ⛔ A URL query was
    // tried first and does not survive `WebviewUrl::App` in the built
    // application — the window loaded `about:blank` while `vite dev` was
    // perfect. Found by driving the shipped binary at Phase Gate 5.
    answer = 'mixer';
    await expect(panelRegion()).resolves.toBe('mixer');

    // ⛔ **The arrangement is a region of its own since 2026-09-02.** It was
    // asserted here as the example of something that is *not* one, because it
    // has no titlebar button — but *"i want the arrangment view to be able to
    // pop out"* made it detachable without making it hideable, and a window
    // that did not recognise its own label would draw the whole application
    // inside the popped-out timeline.
    answer = 'arrangement';
    await expect(panelRegion()).resolves.toBe('arrangement');

    // ⚠ And something that is genuinely not a region is `undefined`, so the
    // window draws the whole application rather than an empty rectangle with no
    // way out of it.
    answer = 'transport';
    await expect(panelRegion()).resolves.toBeUndefined();
    answer = null;
    await expect(panelRegion()).resolves.toBeUndefined();
  });
});
