/**
 * ⛔⛔ **THE DEVICE LIST IS A GRID, WALKED FROM THE KEYBOARD** — CRA8, then TASK-437I's axe pass.
 *
 * ▶ CRA8: the device list's rows answered only ←/→, though ↑/↓ are what every list walks with and
 * what the file list next door has done since TASK-091A. The arrows fell through to the window's
 * shortcuts, which read ↑/↓ as *move the selected clips a track up or down* — so a producer walking
 * the instruments with the keyboard rearranged their song instead.
 *
 * ▶ TASK-437I: the list was a `listbox` whose rows carried their Hear, star, PACK and Add beside the
 * option, and a listbox may hold only options — axe's `aria-required-children`, which the layout
 * pass named as its one exception. It is an ARIA grid now (the APG *grid* pattern): each row a
 * `row`, its name and each of its actions a `gridcell`, the whole list ONE tab stop.
 *
 * | Key | On a name | On an action |
 * |---|---|---|
 * | ↑ ↓ | the row above or below: selected, played, focus in the same column (CRA8) | the same |
 * | ← → | ⛔ the owner's binding, kept: ← plays it backwards, → forwards | the cell before or after (mirrored right to left); ← from the first action is the name |
 * | Home End | the row's first and last cells | the same |
 * | Ctrl+Home Ctrl+End | the list's first and last rows | the same |
 * | Enter | plays it, as a click does | presses the action |
 *
 * ⚠ **Space stays the transport's** (§ 7, `removal.test.tsx`'s gate 10): a row never takes it.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { isPressable } from '../../cursor-kit/cursor.js';
import type { DeviceRow } from '../../bindings/DeviceRow';
import '../../i18n';
import { useBrowser } from '../../state/browser';
import { resetAddGuardForTest, usePlugins, useRack } from '../../state/plugins';
import { usePreview } from '../../state/preview';
import { useMixer } from '../../state/seam';

import { Browser } from './Browser';

vi.mock('../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

const { callBackend, callBackendResult } = await import('../../lib/backend');

function device(name: string): DeviceRow {
  return {
    typeId: `factory.${name.toLowerCase()}`,
    name,
    whatItIs: 'An instrument',
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod: false,
    family: 'Keys',
    roles: ['melody'],
  };
}

/** ⚠ An effect: no voice to hear and not a factory instrument, so no star and no PACK — a ragged row. */
const VISE: DeviceRow = {
  typeId: 'compressor',
  name: 'Wavelyne Compressor',
  whatItIs: 'A compressor',
  domain: 'audioEffect',
  canHear: false,
  needsSample: false,
  pitchMod: false,
  family: '',
  roles: [],
};

const DEVICES: readonly DeviceRow[] = [device('Piano'), device('Organ'), device('Clav'), VISE];

const settle = async (): Promise<void> => {
  await act(async () => {
    for (let at = 0; at < 4; at += 1) await Promise.resolve();
  });
};

const idOf = (who: string): string =>
  who === 'Wavelyne Compressor' ? 'compressor' : `factory.${who.toLowerCase()}`;

/** A row's name cell — what a click selects and plays. */
const name = (who: string): HTMLElement => screen.getByTestId(`browser-device-${idOf(who)}`);

/** ⛔ A row of the grid, by its device's name. */
function rowOf(who: string): HTMLElement {
  const row = name(who).closest<HTMLElement>('[role="row"]');
  if (row === null) throw new Error(`${who} is not in a row of a grid`);
  return row;
}

/** The cell holding `element`. */
function cellOf(element: HTMLElement): HTMLElement {
  const cell = element.closest<HTMLElement>('[role="gridcell"]');
  if (cell === null)
    throw new Error(`${element.dataset['testid'] ?? element.tagName} is in no cell`);
  return cell;
}

const focused = (): string | undefined =>
  document.activeElement instanceof HTMLElement
    ? document.activeElement.dataset['testid']
    : undefined;

/** Press `key` where focus is, as a held key would arrive. */
function press(key: string, options: { ctrlKey?: boolean } = {}): void {
  const at = document.activeElement;
  if (!(at instanceof HTMLElement)) throw new Error('nothing holds focus');
  fireEvent.keyDown(at, { key, ...options });
}

const sent = (command: string): unknown[] =>
  [...vi.mocked(callBackend).mock.calls, ...vi.mocked(callBackendResult).mock.calls]
    .filter(([called]) => called === command)
    .map(([, args]) => args);

const heard = vi.fn();

beforeEach(() => {
  // ⚠ The browser re-fetches its place on mount — see `pitchmod.test.tsx` —
  // so the rows are SERVED, not only seeded.
  vi.mocked(callBackend).mockReset();
  vi.mocked(callBackendResult).mockReset();
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(command === 'browser_place' ? [...DEVICES] : undefined),
  );
  vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({}));
  resetAddGuardForTest();
  useBrowser.setState({
    home: { places: [], roots: [], kits: [] },
    history: {
      entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
      cursor: 1,
    },
    devices: [...DEVICES],
    listing: { path: '', parent: null, entries: [], hasRoot: false },
  });
  usePreview.setState({ filter: '', pitchMod: null });
  usePlugins.setState({ state: undefined });
  useRack.setState({
    view: {
      track: null,
      cards: [],
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [],
    },
  });
  // ⚠ A track to add onto, so every Add is enabled and takes focus — the disabled case sets none.
  useMixer.setState({ selected: 'track-1', strips: [] });
  heard.mockClear();
  window.addEventListener('keydown', heard);
});

afterEach(() => {
  window.removeEventListener('keydown', heard);
  document.documentElement.removeAttribute('dir');
});

describe('⛔ TASK-437I — the device list is a grid', () => {
  it('⛔ rows of cells: the name, then each action its own cell, the row named for its device', async () => {
    render(<Browser />);
    await settle();

    const grid = screen.getByTestId('browser-devices');
    expect(grid).toHaveAttribute('role', 'grid');
    // ⚠ Six since TASK-610: Wavelyne Sub's and Width's rows carry Insert the pair as a cell.
    expect(grid).toHaveAttribute('aria-colcount', '6');
    expect(within(grid).getAllByRole('row')).toHaveLength(DEVICES.length);
    expect(within(grid).queryAllByRole('option')).toHaveLength(0);

    const piano = rowOf('Piano');
    expect(piano).toHaveAccessibleName('Piano');
    const cells = within(piano).getAllByRole('gridcell');
    expect(cells.map((cell) => cell.getAttribute('aria-colindex'))).toEqual([
      '1',
      '2',
      '3',
      '4',
      '5',
    ]);
    expect(cells[0]).toBe(name('Piano'));
    expect(cellOf(screen.getByTestId('plugin-preview-factory.piano'))).toBe(cells[1]);
    expect(cellOf(screen.getByTestId('browser-star-factory.piano'))).toBe(cells[2]);
    expect(cellOf(screen.getByTestId('browser-pack-factory.piano'))).toBe(cells[3]);
    expect(cellOf(screen.getByTestId('plugin-add-factory.piano'))).toBe(cells[4]);

    // ⚠ A ragged row keeps its columns' numbers: an effect's Add is still the fifth.
    expect(
      within(rowOf('Wavelyne Compressor'))
        .getAllByRole('gridcell')
        .map((cell) => cell.getAttribute('aria-colindex')),
    ).toEqual(['1', '5']);
  });

  it('⛔ ONE tab stop: the walk’s cell, every other cell out of the tab order', async () => {
    render(<Browser />);
    await settle();
    const grid = screen.getByTestId('browser-devices');
    const stops = (): HTMLElement[] => [...grid.querySelectorAll<HTMLElement>('[tabindex="0"]')];

    // ⚠ Nothing chosen yet: the first row's name.
    expect(stops()).toEqual([name('Piano')]);
    for (const button of grid.querySelectorAll('button')) {
      expect(button, button.dataset['testid']).toHaveAttribute('tabindex', '-1');
    }

    // ⛔ The stop follows focus — onto a star, which selects nothing.
    act(() => screen.getByTestId('browser-star-factory.organ').focus());
    expect(stops()).toEqual([screen.getByTestId('browser-star-factory.organ')]);
    expect(name('Piano')).toHaveAttribute('tabindex', '-1');
  });

  it('⛔ the name cell is still a press target for the fleet cursor', async () => {
    render(<Browser />);
    await settle();
    expect(isPressable(name('Organ'))).toBe(true);
  });
});

describe('⛔ CRA8 — ↑/↓ walk the rows', () => {
  it('⛔ ↓ selects and focuses the next row, and the window never hears it', async () => {
    render(<Browser />);
    await settle();
    act(() => {
      name('Piano').focus();
    });
    fireEvent.keyDown(name('Piano'), { key: 'ArrowDown' });
    await settle();

    expect(rowOf('Organ')).toHaveAttribute('aria-selected', 'true');
    expect(rowOf('Piano')).toHaveAttribute('aria-selected', 'false');
    expect(document.activeElement).toBe(name('Organ'));
    expect(sent('preview_device')).toEqual([{ typeId: 'factory.organ' }]);
    // ⛔ The window's shortcuts read ↓ as "move the selected clips down".
    expect(heard).not.toHaveBeenCalled();
  });

  it('⛔ ↑ walks back, and stops at the top rather than wrapping', async () => {
    render(<Browser />);
    await settle();
    fireEvent.keyDown(name('Organ'), { key: 'ArrowUp' });
    await settle();
    expect(rowOf('Piano')).toHaveAttribute('aria-selected', 'true');

    fireEvent.keyDown(name('Piano'), { key: 'ArrowUp' });
    await settle();
    expect(rowOf('Piano')).toHaveAttribute('aria-selected', 'true');
    expect(heard).not.toHaveBeenCalled();
  });

  it('⛔ ↓ from an action lands on the same action of the next row, selecting it and playing it', async () => {
    render(<Browser />);
    await settle();
    act(() => screen.getByTestId('plugin-add-factory.piano').focus());
    press('ArrowDown');
    await settle();

    expect(focused()).toBe('plugin-add-factory.organ');
    expect(rowOf('Organ')).toHaveAttribute('aria-selected', 'true');
    expect(sent('preview_device')).toEqual([{ typeId: 'factory.organ' }]);

    // ⚠ A row without that column: the star's column lands on the effect's name.
    act(() => screen.getByTestId('browser-star-factory.clav').focus());
    press('ArrowDown');
    await settle();
    expect(document.activeElement).toBe(name('Wavelyne Compressor'));
    expect(heard).not.toHaveBeenCalled();
  });

  it('⛔ Ctrl+End reaches the last row’s last cell, Ctrl+Home the first row’s name', async () => {
    render(<Browser />);
    await settle();
    act(() => name('Organ').focus());

    press('End', { ctrlKey: true });
    await settle();
    expect(focused()).toBe('plugin-add-compressor');
    expect(rowOf('Wavelyne Compressor')).toHaveAttribute('aria-selected', 'true');

    press('Home', { ctrlKey: true });
    await settle();
    expect(document.activeElement).toBe(name('Piano'));
    expect(rowOf('Piano')).toHaveAttribute('aria-selected', 'true');
    expect(heard).not.toHaveBeenCalled();
  });
});

describe('⛔ TASK-437I — a row’s own cells, by the arrows', () => {
  it('⛔ End from a name reaches its Add; ← walks back through PACK, the star and Hear to the name', async () => {
    render(<Browser />);
    await settle();
    act(() => name('Piano').focus());
    vi.mocked(callBackend).mockClear();

    press('End');
    expect(focused()).toBe('plugin-add-factory.piano');
    press('ArrowLeft');
    expect(focused()).toBe('browser-pack-factory.piano');
    press('ArrowLeft');
    expect(focused()).toBe('browser-star-factory.piano');
    press('ArrowLeft');
    expect(focused()).toBe('plugin-preview-factory.piano');
    press('ArrowLeft');
    expect(document.activeElement).toBe(name('Piano'));
    await settle();

    // ⚠ Moving between cells plays nothing — and leaving Hear by ← is not the name's ←.
    expect(sent('preview_set_reverse')).toEqual([]);
    expect(sent('preview_device')).toEqual([]);
    expect(heard).not.toHaveBeenCalled();
  });

  it('⛔ → steps on through the row and stops at its end; Home returns to the name', async () => {
    render(<Browser />);
    await settle();
    act(() => screen.getByTestId('plugin-preview-factory.organ').focus());

    press('ArrowRight');
    expect(focused()).toBe('browser-star-factory.organ');
    press('ArrowRight');
    expect(focused()).toBe('browser-pack-factory.organ');
    press('ArrowRight');
    expect(focused()).toBe('plugin-add-factory.organ');
    press('ArrowRight');
    expect(focused()).toBe('plugin-add-factory.organ');
    press('Home');
    expect(document.activeElement).toBe(name('Organ'));
    expect(heard).not.toHaveBeenCalled();
  });

  it('⛔ ← and → on a name still play it backwards and forwards — the owner’s binding — and stay on it', async () => {
    render(<Browser />);
    await settle();
    act(() => name('Clav').focus());
    vi.mocked(callBackend).mockClear();

    press('ArrowLeft');
    await settle();
    expect(sent('preview_set_reverse')).toEqual([{ reverse: true }]);
    expect(sent('preview_device')).toEqual([{ typeId: 'factory.clav' }]);
    press('ArrowRight');
    await settle();
    expect(sent('preview_set_reverse')).toEqual([{ reverse: true }, { reverse: false }]);
    expect(document.activeElement).toBe(name('Clav'));
    expect(heard).not.toHaveBeenCalled();
  });

  it('⛔ right to left, ← steps on and → steps back', async () => {
    document.documentElement.setAttribute('dir', 'rtl');
    render(<Browser />);
    await settle();
    act(() => screen.getByTestId('browser-star-factory.piano').focus());

    press('ArrowLeft');
    expect(focused()).toBe('browser-pack-factory.piano');
    press('ArrowRight');
    expect(focused()).toBe('browser-star-factory.piano');
  });

  it('⛔ Enter on a name plays it, as a click does', async () => {
    render(<Browser />);
    await settle();
    act(() => name('Organ').focus());
    vi.mocked(callBackend).mockClear();

    press('Enter');
    await settle();
    expect(sent('preview_device')).toEqual([{ typeId: 'factory.organ' }]);
    expect(rowOf('Organ')).toHaveAttribute('aria-selected', 'true');
  });

  it('⛔ a disabled Add is reached as its own cell, which says why — and Enter there does nothing', async () => {
    // ⚠ No track: every Add is disabled, and a disabled button takes no focus.
    useMixer.setState({ selected: null });
    render(<Browser />);
    await settle();
    act(() => name('Piano').focus());

    press('End');
    const add = screen.getByTestId('plugin-add-factory.piano');
    expect(add).toBeDisabled();
    expect(document.activeElement).toBe(cellOf(add));
    // ⛔ The kit's tooltip, on keyboard focus: the Add's own words, with why.
    expect(cellOf(add)).toHaveAttribute('data-tip', add.getAttribute('data-tip') ?? '');
    expect(cellOf(add)).toHaveAttribute('data-tip', 'Add — Select a track first.');
    // ⚠ Still ONE tab stop: the cell, never the disabled button inside it as well.
    expect([
      ...screen.getByTestId('browser-devices').querySelectorAll<HTMLElement>('[tabindex="0"]'),
    ]).toEqual([cellOf(add)]);

    press('Enter');
    await settle();
    expect(sent('device_add')).toEqual([]);
  });
});
