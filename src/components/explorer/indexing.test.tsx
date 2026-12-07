/**
 * TASK-092 — the indexing bar, and it is never a spinner.
 *
 * ⛔⛔ **THE WHOLE TASK IS ONE LINE:** *"a determinate indexing bar with a file
 * count — **never** an indeterminate spinner."* Build Philosophy § 5.
 *
 * ⚠ **An indeterminate `<progress>` is not a different element, it is the same
 * element with no `value`** — which is precisely why this is gated rather than
 * trusted. Deleting one attribute turns the bar this task specifies into the
 * one it forbids, and nothing about the markup would look wrong.
 *
 * ⚠ **The cache half is Rust** — `index::PeakCache`'s staleness, bound and
 * eviction are claims about files on a disk, and `index.rs` drives them against
 * real ones.
 */

import { render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { ExplorerPanel } from './ExplorerPanel';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { resetPreviewForTest, usePreview } from '../../state/preview';
import { usePlugins } from '../../state/plugins';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve(undefined)),
}));

const { callBackend } = await import('../../lib/backend');

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackend).mockResolvedValue(undefined);
  usePlugins.setState({ loaded: true });
  useBrowser.setState({
    home: { places: [], roots: [], kits: [] },
  });
});

describe('⛔⛔ the bar is determinate — never a spinner', () => {
  it('carries a value AND a max, which is what determinate MEANS', () => {
    usePreview.setState({ indexing: { done: 40, total: 120, current: 'kick_01.wav' } });
    render(<ExplorerPanel />);

    const bar = screen.getByTestId('index-bar');
    // ⛔ **A `<progress>` with no `value` renders as the indeterminate one.**
    // Asserting the attribute is present is asserting it is not that.
    expect(bar).toHaveAttribute('value', '40');
    expect(bar).toHaveAttribute('max', '120');
  });

  it('⛔ says the COUNT in words as well as drawing it', () => {
    // ⚠ *"Eleven thousand samples, four thousand done"* is the sentence; the
    // bar is the picture of it. A producer glancing at a bar cannot tell 90 %
    // of forty files from 90 % of forty thousand.
    usePreview.setState({ indexing: { done: 40, total: 120, current: 'kick_01.wav' } });
    render(<ExplorerPanel />);

    const line = screen.getByTestId('index-progress');
    expect(line.textContent).toContain('40');
    expect(line.textContent).toContain('120');
    expect(line.textContent).toContain('kick_01.wav');
  });

  it('is a live region, so it is not silent to a screen reader', () => {
    usePreview.setState({ indexing: { done: 1, total: 9, current: 'a.wav' } });
    render(<ExplorerPanel />);

    expect(screen.getByTestId('index-progress')).toHaveAttribute('role', 'status');
  });

  it('⛔ draws NOTHING when nothing is indexing', () => {
    // ⚠ `null` is not a pass at zero. One draws nothing; the other draws an
    // empty bar, which reads as a pass that is stuck.
    usePreview.setState({ indexing: null });
    render(<ExplorerPanel />);

    expect(screen.queryByTestId('index-progress')).toBeNull();
    expect(screen.queryByTestId('index-bar')).toBeNull();
  });

  it('⛔ a pass over an EMPTY folder still has a max of at least one', () => {
    // ⚠ `max="0"` is invalid and the browser falls back to indeterminate — the
    // spinner, arrived at through a division nobody wrote.
    usePreview.setState({ indexing: { done: 0, total: 0, current: '' } });
    render(<ExplorerPanel />);

    const bar = screen.getByTestId('index-bar');
    expect(Number(bar.getAttribute('max'))).toBeGreaterThanOrEqual(1);
  });

  it('the bar and the words agree about how far through it is', () => {
    // ⚠ Two readouts of one number is the shape that drifts — the same rule
    // the preview player follows by drawing everything from `position`.
    usePreview.setState({ indexing: { done: 7, total: 11, current: 'x.wav' } });
    render(<ExplorerPanel />);

    const bar = screen.getByTestId('index-bar');
    const line = screen.getByTestId('index-progress');
    expect(bar.getAttribute('value')).toBe('7');
    expect(line.textContent).toContain('7');
    expect(line.textContent).toContain('11');
  });
});
