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

/** Every command name the titlebar asked the backend for, in order. */
const commands = (): string[] => callBackend.mock.calls.map((call) => String(call[0]));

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

  it('names the product in the bar', () => {
    render(<Titlebar />);
    expect(screen.getByTestId('titlebar-wordmark')).toHaveTextContent('Freally Ronin');
  });
});
