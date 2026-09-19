/**
 * The drag-region test, and it is the whole reason this file exists.
 *
 * ⛔ **A custom titlebar whose drag region swallows its own buttons is the
 * defect every one of these ships with once.** The handler goes on the bar, the
 * buttons are inside the bar, and `start_dragging` hands the window to the
 * operating system's move loop on `mousedown` — so the `click` never completes
 * and pressing ✕ does nothing at all. It is invisible in a screenshot, it looks
 * fine in a video of somebody dragging the window, and it is only found by
 * pressing a button.
 *
 * ⚠ Watched failing: with `isInteractive` removed, `presses close` and
 * `does not start a drag` both go red and `starts a drag` stays green — which
 * is exactly the shape of the bug in the wild.
 */

import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { Titlebar } from './Titlebar';

const { callBackend, hasBackend } = vi.hoisted(() => ({
  // ⚠ The parameters are declared even though the stub ignores them: without
  // them `mock.calls` is typed as an empty tuple and `call[0]` is a type error,
  // which is easy to “fix” by casting away the very thing being asserted.
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  hasBackend: vi.fn(() => false),
}));

vi.mock('../../lib/backend', () => ({ callBackend, hasBackend }));

/**
 * Every **window** command the titlebar asked the backend for, in order.
 *
 * ⚠ **Filtered to `window_`, and that is not a loosening.** Every assertion in
 * this file is about the drag region — does a press on a control reach the
 * control, or does the OS move loop swallow it. The File menu inside the bar
 * reads the project, the recent list and the recovery offer when it mounts;
 * those are a different feature with its own tests, and letting them into this
 * list would mean every future read anywhere in the titlebar breaks a drag-region
 * test for no reason. The strictness that matters — `toEqual`, exact order — is
 * kept.
 */
const commands = (): string[] =>
  callBackend.mock.calls
    .map((call) => String(call[0]))
    .filter((name) => name.startsWith('window_'));

beforeEach(() => {
  callBackend.mockClear();
});

describe('the titlebar', () => {
  it('draws the window controls, each with a name in the accessibility tree', () => {
    render(<Titlebar />);
    // ⛔ Not `toBeVisible` on an icon: the assertion is that a screen reader can
    // tell these three apart, which is the thing a glyph alone cannot do.
    expect(screen.getByRole('button', { name: 'Minimise' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Maximise' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Close' })).toBeInTheDocument();
  });

  it('presses close instead of starting a drag', () => {
    render(<Titlebar />);
    const close = screen.getByTestId('window-close');

    // The real sequence: mousedown bubbles to the bar first, then click fires.
    fireEvent.mouseDown(close, { button: 0, detail: 1 });
    fireEvent.click(close);

    expect(commands()).toEqual(['window_close']);
  });

  it('does not start a drag from any of the three controls', () => {
    render(<Titlebar />);
    for (const id of ['window-minimize', 'window-maximize', 'window-close']) {
      fireEvent.mouseDown(screen.getByTestId(id), { button: 0, detail: 1 });
    }
    expect(commands()).not.toContain('window_start_drag');
  });

  it('starts a drag from the bar itself', () => {
    render(<Titlebar />);
    fireEvent.mouseDown(screen.getByTestId('titlebar'), { button: 0, detail: 1 });
    expect(commands()).toEqual(['window_start_drag']);
  });

  it('maximises on a double click rather than dragging', () => {
    // ⚠ `detail` is the click count and it is already 2 on the *first* event of
    // the pair. Checking it after `start_dragging` would be too late — the OS
    // owns the pointer by then and no second mousedown ever arrives.
    render(<Titlebar />);
    fireEvent.mouseDown(screen.getByTestId('titlebar'), { button: 0, detail: 2 });
    expect(commands()).toEqual(['window_toggle_maximize']);
  });

  it('leaves the right button to the system menu', () => {
    // ⛔ Starting the move loop on a right-click swallows the window menu
    // Windows and most Linux window managers put there.
    render(<Titlebar />);
    fireEvent.mouseDown(screen.getByTestId('titlebar'), { button: 2, detail: 1 });
    expect(commands()).toEqual([]);
  });

  it('names the product AND the build, on the turning mark', () => {
    render(<Titlebar />);
    // ⛔ **The version is part of the identity**, and the assertion is a shape
    // rather than a literal: hard-coding a number here makes the release that
    // bumps the version fail a titlebar test, and the obvious fix is to edit
    // the number — which teaches nobody anything and finds nothing.
    //
    // ▶ Read off the mark's `aria-label`, because the visible text is eleven
    // stacked copies of it and `toHaveTextContent` would match all eleven.
    expect(screen.getByTestId('spinning-wordmark')).toHaveAttribute(
      'aria-label',
      expect.stringMatching(/^Freally Wavelyne v\d+\.\d+\.\d+/),
    );
  });

  it('⛔⛔ spins the version WITH the name, as one object', () => {
    // ▶ Owner, 2026-09-16: *"the v1.0.0RC needs to be spinning with it"*. A
    // version parked beside the mark would satisfy a text assertion and be the
    // wrong thing on screen, so this asserts it is INSIDE the turning element.
    render(<Titlebar />);
    const mark = screen.getByTestId('spinning-wordmark');
    // ⚠ The name and the version are ADJACENT elements, so `textContent`
    // runs them together with no space — asserting a space here passes only
    // by accident of whitespace in the JSX.
    expect(mark.textContent).toContain('Freally Wavelyne');
    expect(mark.querySelector('.wavelyne-wordmark__version')?.textContent).toMatch(
      /^v\d+\.\d+\.\d+/,
    );
    // ⛔ And nowhere else in the bar. The left-hand copy was removed on the
    // same instruction; a second one would be two statements of one fact.
    expect(screen.queryByTestId('app-name')).toBeNull();
    expect(screen.queryByTestId('app-tagline')).toBeNull();
  });

  it('⛔ shows a real version with no backend behind it', () => {
    // ⛔ `hasBackend` is stubbed `false` in this file, which is the browser and
    // the Playwright case. Without the build-time fallback the bar reads
    // "vundefined" in `vite dev` and in every e2e screenshot — two of the three
    // places this application is ever looked at.
    render(<Titlebar />);
    expect(screen.getByTestId('spinning-wordmark').getAttribute('aria-label')).not.toContain(
      'undefined',
    );
  });

  it('⚠ tells the status bar what the bar itself does', () => {
    // ⚠ The hint is on the **header**, not on the identity block inside it. A
    // borderless window has no system chrome to explain itself, so every empty
    // pixel of titlebar has to answer "what happens if I press here".
    render(<Titlebar />);
    expect(screen.getByTestId('titlebar')).toHaveAttribute(
      'data-hint',
      expect.stringContaining('move the window'),
    );
  });
});
