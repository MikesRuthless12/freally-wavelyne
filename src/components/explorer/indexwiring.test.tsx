/**
 * ⛔⛔ **THE INDEXER HAS A CALLER** — TASK-092, and it did not until now.
 *
 * ▶ **This project's signature defect, seventeen instances deep.** `indexFolder`
 * was exported from `state/preview.ts` and imported by **nothing — not a
 * component, not a test**. `preview_index` was a registered Tauri command no
 * page code ever called, `absorbIndexing` had no caller, and `ExplorerPanel`'s
 * determinate bar could never appear. The task was ticked on 2026-09-04 and this
 * was found on 2026-09-05, one day later, while building something else.
 *
 * ⛔ **And the progress could not have arrived even if a pass had started.** The
 * command published each file with `app.emit('preview://indexing')`, which needs
 * `core:event:allow-listen` — a capability this product grants nowhere. See the
 * closing note in `lib/backend.ts`, where exactly that mistake is written up.
 *
 * ⛔ **A test is not a caller**, so this renders the real `Browser`, presses the
 * real *Add Folder* button, and asserts what reached the seam.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import { absorbIndexing, usePreview } from '../../state/preview';
import { usePlugins } from '../../state/plugins';
import { useBrowser } from '../../state/browser';

import { Browser } from './Browser';
import { ExplorerPanel } from './ExplorerPanel';

import type { Home } from '../../bindings/Home';

const { callBackend, callBackendResult } = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve(undefined),
  ),
  callBackendResult: vi.fn((_command: string, _args?: Record<string, unknown>) =>
    Promise.resolve<{ value?: unknown; error?: string }>({ value: undefined }),
  ),
}));

vi.mock('../../lib/backend', () => ({
  callBackend,
  callBackendResult,
  hasBackend: vi.fn(() => false),
}));

const EMPTY: Home = { places: [], roots: [], kits: [] };

/** The home screen after a folder was chosen in the dialog. */
const WITH_ROOT: Home = {
  places: [],
  roots: [{ name: 'Samples', path: 'D:\\Samples', available: true }],
  kits: [],
};

/** What a command was asked for, if it was asked at all. */
function asked(command: string): Record<string, unknown> | undefined {
  return vi.mocked(callBackend).mock.calls.find(([name]) => name === command)?.[1];
}

beforeEach(() => {
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackendResult).mockClear();
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(
      command === 'preview_pick_root'
        ? (WITH_ROOT as never)
        : command === 'preview_indexing'
          ? ({ done: 3, total: 11, current: 'Kick.wav' } as never)
          : (undefined as never),
    ),
  );
  act(() => {
    useBrowser.setState({ home: EMPTY });
    usePreview.setState({ indexing: null });
  });
});

afterEach(() => {
  act(() => {
    usePreview.setState({ indexing: null });
  });
});

describe('adding a folder to the browser', () => {
  it('⛔⛔ indexes it, which is the only thing that ever starts a pass', async () => {
    await act(async () => {
      render(<Browser />);
      await Promise.resolve();
    });

    await act(async () => {
      fireEvent.click(screen.getByTestId('browser-add-folder'));
      // ⚠ The dialog, the home refresh and the index are three awaits deep.
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    // ⛔ **The folder that was just added**, by difference — the backend owns
    // the order and a cancelled dialog adds nothing at all.
    expect(asked('preview_index')).toEqual({ path: 'D:\\Samples' });
  });

  it('⚠ indexes nothing when the dialog was cancelled', async () => {
    vi.mocked(callBackend).mockImplementation((command: string) =>
      Promise.resolve(command === 'preview_pick_root' ? (EMPTY as never) : (undefined as never)),
    );

    await act(async () => {
      render(<Browser />);
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(screen.getByTestId('browser-add-folder'));
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(asked('preview_index')).toBeUndefined();
  });
});

describe('the indexing bar', () => {
  /**
   * ⛔⛔ **IT IS A NUMBER, NOT A SPINNER** — TASK-092's own sentence.
   *
   * ⚠ **The real `ExplorerPanel`, and a real `<progress>`.** Asserting the
   * store would pass over a panel that never drew the bar, which is half of
   * what was wrong here.
   */
  it('⛔ draws the count the backend reported, in the panel', () => {
    // ⚠ **The panel says "no engine" until something has answered**, which is
    // right and is its own gate. This test is about the bar, so the engine is
    // present.
    act(() => {
      usePlugins.setState({ loaded: true });
    });
    render(<ExplorerPanel />);
    expect(screen.queryByTestId('index-bar')).toBeNull();

    // ⚠ Driven through `absorbIndexing`, which is the exact path the poll takes.
    act(() => {
      absorbIndexing({ done: 4000, total: 11000, current: 'Snare.wav' });
    });

    const bar = screen.getByTestId('index-bar');
    expect(bar.getAttribute('value')).toBe('4000');
    expect(bar.getAttribute('max')).toBe('11000');
    expect(screen.getByTestId('index-progress').textContent ?? '').toContain('Snare.wav');
  });
});
