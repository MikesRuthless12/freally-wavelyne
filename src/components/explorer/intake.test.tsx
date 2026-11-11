/**
 * ⛔⛔ **IMPORT AS PARTS HAS A CALLER** — TASK-362.
 *
 * ▶ This project's signature defect is a correct mechanism with nothing calling
 * it, so this renders the real `Browser`, right-clicks a real row, presses the
 * real menu entry and asserts what reached the seam — and the same for the
 * picker's key on the home screen. ⚠ A plain click still plays the file.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { Browser } from './Browser';
import type { BrowseEntry } from '../../bindings/BrowseEntry';
import type { BrowseListing } from '../../bindings/BrowseListing';
import type { Home } from '../../bindings/Home';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { resetIntakeForTest, useIntake } from '../../state/intake';
import { usePlugins } from '../../state/plugins';
import { resetPreviewForTest } from '../../state/preview';

vi.mock('../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

const { callBackend, callBackendResult } = await import('../../lib/backend');

const FOLDER = 'C:\\Samples';

const HOME: Home = {
  places: [{ place: 'instruments', labelKey: 'places.instruments', count: 0, needsNotes: true }],
  roots: [{ name: 'Samples', path: FOLDER, available: true }],
  kits: [],
};

const ENTRIES: BrowseEntry[] = [
  { name: 'Loops', path: `${FOLDER}\\Loops`, kind: 'folder' },
  { name: 'Hook.wav', path: `${FOLDER}\\Hook.wav`, kind: 'audio' },
  { name: 'Song.mid', path: `${FOLDER}\\Song.mid`, kind: 'midi' },
];

const LISTING: BrowseListing = { path: FOLDER, parent: null, entries: ENTRIES, hasRoot: true };

function inFolder(): void {
  usePlugins.setState({ loaded: true });
  useBrowser.setState({
    home: HOME,
    listing: LISTING,
    history: {
      entries: [{ kind: 'categories' }, { kind: 'folder', path: FOLDER }],
      cursor: 1,
    },
  });
}

function atHome(): void {
  usePlugins.setState({ loaded: true });
  useBrowser.setState({
    home: HOME,
    history: { entries: [{ kind: 'categories' }], cursor: 0 },
  });
}

const row = (name: string): HTMLElement => {
  const found = within(screen.getByTestId('browser-files'))
    .getAllByRole('option')
    .find((option) => option.textContent?.includes(name));
  if (found === undefined) throw new Error(`no row named ${name}`);
  return found;
};

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  resetIntakeForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackendResult).mockReset();
  vi.mocked(callBackendResult).mockResolvedValue({ value: undefined });
});

describe('⛔ a file in the explorer comes in as parts', () => {
  it('⛔⛔ right-clicking a row opens its menu, and Import as parts sends that row', async () => {
    inFolder();
    render(<Browser />);
    vi.mocked(callBackendResult).mockResolvedValue({
      value: { state: 'refused', refused: { why: 'outside', format: 'WAV', detail: '' } },
    });

    fireEvent.contextMenu(row('Hook.wav'), { clientX: 40, clientY: 60 });
    const menu = screen.getByTestId('intake-menu');
    expect(menu.getAttribute('role')).toBe('menu');
    const entry = within(menu).getByRole('menuitem');
    expect(entry.textContent).toBe('Import as parts');
    // ⚠ Focus moves in, so a keyboard reaches it.
    expect(document.activeElement).toBe(entry);

    await act(() => {
      fireEvent.click(entry);
      return Promise.resolve();
    });
    expect(vi.mocked(callBackendResult)).toHaveBeenCalledWith(
      'intake_browsed',
      expect.objectContaining({ path: `${FOLDER}\\Hook.wav` }),
    );
    expect(screen.queryByTestId('intake-menu')).toBeNull();
    // ⚠ And the answer reached the store the arrangement's bar reads.
    const answer = useIntake.getState().answer;
    expect(answer !== null && 'refused' in answer ? answer.refused.why : null).toBe('outside');
  });

  it('⛔ a .mid row has the same menu; a folder row has none', async () => {
    inFolder();
    render(<Browser />);
    fireEvent.contextMenu(row('Loops'));
    expect(screen.queryByTestId('intake-menu')).toBeNull();
    fireEvent.contextMenu(row('Song.mid'));
    await act(() => {
      fireEvent.click(screen.getByTestId('intake-menu-parts'));
      return Promise.resolve();
    });
    expect(vi.mocked(callBackendResult)).toHaveBeenCalledWith(
      'intake_browsed',
      expect.objectContaining({ path: `${FOLDER}\\Song.mid` }),
    );
  });

  it('closes on Escape without asking anything', () => {
    inFolder();
    render(<Browser />);
    fireEvent.contextMenu(row('Hook.wav'));
    expect(screen.getByTestId('intake-menu')).toBeTruthy();
    // ⚠ Pressed where a real key lands — on what holds focus, bubbling up
    // through the document, where the menu listens (`useLayerEscape`).
    fireEvent.keyDown(document.activeElement ?? document.body, { key: 'Escape' });
    expect(screen.queryByTestId('intake-menu')).toBeNull();
    expect(vi.mocked(callBackendResult)).not.toHaveBeenCalledWith(
      'intake_browsed',
      expect.anything(),
    );
  });

  it('⚠ the menu key opens it at the row, which has no pointer', () => {
    inFolder();
    render(<Browser />);
    const hook = row('Hook.wav');
    vi.spyOn(hook, 'getBoundingClientRect').mockReturnValue({
      left: 12,
      bottom: 34,
    } as DOMRect);
    fireEvent.contextMenu(hook, { clientX: 0, clientY: 0 });
    const menu = screen.getByTestId('intake-menu');
    expect(menu.style.left).toBe('12px');
    expect(menu.style.top).toBe('34px');
  });

  it('⛔ a plain click still plays the file, and imports nothing', async () => {
    inFolder();
    render(<Browser />);
    await act(() => {
      fireEvent.click(row('Hook.wav'));
      return Promise.resolve();
    });
    expect(vi.mocked(callBackendResult)).not.toHaveBeenCalledWith(
      'intake_browsed',
      expect.anything(),
    );
    expect(vi.mocked(callBackend)).toHaveBeenCalledWith(
      'preview_file',
      expect.objectContaining({ path: `${FOLDER}\\Hook.wav` }),
    );
  });

  it('⛔⛔ the home screen’s Import as parts… key opens the picker, sending no path', async () => {
    atHome();
    render(<Browser />);
    const key = screen.getByTestId('browser-import-parts');
    // ⚠ THE LAYOUT PASS (TASK-437I): a text button under the home screen's one key.
    expect(key.classList.contains('wavelyne-textbutton')).toBe(true);
    expect(key.textContent).toContain('Import as parts…');
    await act(() => {
      fireEvent.click(key);
      return Promise.resolve();
    });
    const call = vi
      .mocked(callBackendResult)
      .mock.calls.find(([command]) => command === 'intake_pick');
    expect(call).toBeDefined();
    expect(call?.[1]).not.toHaveProperty('path');
  });
});
