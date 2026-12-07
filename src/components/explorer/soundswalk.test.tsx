/**
 * ⛔⛔ **MY SOUNDS IS A GRID, WALKED FROM THE KEYBOARD** — TASK-382's list, TASK-437I's axe pass.
 *
 * ▶ My Sounds was a `listbox` whose rows carried their Remove and Add beside the option, and a
 * listbox may hold only options (axe's `aria-required-children`, the layout pass's one named
 * exception). It is an ARIA grid now, as the instrument list is (`devicewalk.test.tsx`): each sound
 * a `row`, its name, Remove and Add each a `gridcell`, the whole list ONE tab stop. ↑/↓ walk the
 * sounds and play each (as before), ←/→ step between a row's cells (mirrored right to left), Home
 * and End go to the row's ends, Ctrl+Home and Ctrl+End to the list's, Enter acts.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ChannelStrip } from '../../bindings/ChannelStrip';
import type { Soundbook } from '../../bindings/Soundbook';
import '../../i18n';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { resetPackForTest } from '../../state/pack';
import { usePlugins, useRack } from '../../state/plugins';
import { resetPreviewForTest } from '../../state/preview';
import { useMixer } from '../../state/seam';
import { resetSoundbookForTest } from '../../state/soundbook';

import { Browser } from './Browser';

vi.mock('../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

const { callBackend, callBackendResult } = await import('../../lib/backend');

function sound(id: string, name: string, instrument: string) {
  return {
    id,
    name,
    category: 'Strings',
    typeId: `factory.${instrument.toLowerCase()}`,
    instrument,
    recipe: `wavelyne:1:factory.${instrument.toLowerCase()}:AAAA`,
  };
}

const BOOK: Soundbook = {
  stars: [],
  sounds: [
    sound('s1', 'Warm Cello', 'Cello'),
    sound('s2', 'Dry Flute', 'Flute'),
    sound('s3', 'Soft Harp', 'Harp'),
  ],
};

const settle = async (): Promise<void> => {
  await act(async () => {
    for (let at = 0; at < 6; at += 1) await Promise.resolve();
  });
};

const sent = (command: string): unknown[] =>
  [...vi.mocked(callBackend).mock.calls, ...vi.mocked(callBackendResult).mock.calls]
    .filter(([called]) => called === command)
    .map(([, args]) => args);

/** A sound's name cell — what a click selects and plays. */
const name = (id: string): HTMLElement => screen.getByTestId(`sound-${id}`);

function rowOf(id: string): HTMLElement {
  const row = name(id).closest<HTMLElement>('[role="row"]');
  if (row === null) throw new Error(`sound ${id} is not in a row of a grid`);
  return row;
}

const focused = (): string | undefined =>
  document.activeElement instanceof HTMLElement
    ? document.activeElement.dataset['testid']
    : undefined;

function press(key: string, options: { ctrlKey?: boolean } = {}): void {
  const at = document.activeElement;
  if (!(at instanceof HTMLElement)) throw new Error('nothing holds focus');
  fireEvent.keyDown(at, { key, ...options });
}

const heard = vi.fn();

function midiTrack(): void {
  useMixer.setState({
    selected: 'track-1',
    strips: [{ trackId: 'track-1', kind: 'midi' } as unknown as ChannelStrip],
  });
}

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  resetSoundbookForTest();
  resetPackForTest();
  vi.mocked(callBackend).mockReset();
  vi.mocked(callBackendResult).mockReset();
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(command === 'browser_library' ? BOOK : undefined),
  );
  vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({ value: null }));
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
  midiTrack();
  useBrowser.setState({
    history: { entries: [{ kind: 'categories' }, { kind: 'place', place: 'sounds' }], cursor: 1 },
    devices: [],
  });
  heard.mockClear();
  window.addEventListener('keydown', heard);
});

afterEach(() => {
  window.removeEventListener('keydown', heard);
  document.documentElement.removeAttribute('dir');
});

describe('⛔ TASK-437I — My Sounds is a grid', () => {
  it('⛔ rows of cells: the name, Remove and Add, each its own cell, the row named for its sound', async () => {
    render(<Browser />);
    await settle();

    const grid = screen.getByTestId('sounds-list');
    expect(grid).toHaveAttribute('role', 'grid');
    expect(within(grid).getAllByRole('row')).toHaveLength(3);
    expect(within(grid).queryAllByRole('option')).toHaveLength(0);

    const row = rowOf('s2');
    expect(row).toHaveAccessibleName('Dry Flute');
    expect(row).toHaveAttribute('aria-rowindex', '2');
    const cells = within(row).getAllByRole('gridcell');
    expect(cells).toHaveLength(3);
    expect(cells[0]).toBe(name('s2'));
    expect(within(cells[1] as HTMLElement).getByTestId('sound-remove-s2')).toBeInTheDocument();
    expect(within(cells[2] as HTMLElement).getByTestId('sound-add-s2')).toBeInTheDocument();
  });

  it('⛔ ONE tab stop, and it follows focus', async () => {
    render(<Browser />);
    await settle();
    const grid = screen.getByTestId('sounds-list');
    const stops = (): HTMLElement[] => [...grid.querySelectorAll<HTMLElement>('[tabindex="0"]')];

    expect(stops()).toEqual([name('s1')]);
    for (const button of grid.querySelectorAll('button')) {
      expect(button, button.dataset['testid']).toHaveAttribute('tabindex', '-1');
    }
    act(() => screen.getByTestId('sound-add-s3').focus());
    expect(stops()).toEqual([screen.getByTestId('sound-add-s3')]);
  });

  it('⛔ → from a sound’s name reaches its Remove, then its Add; ← and Home come back', async () => {
    render(<Browser />);
    await settle();
    act(() => name('s1').focus());
    vi.mocked(callBackend).mockClear();

    press('ArrowRight');
    expect(focused()).toBe('sound-remove-s1');
    press('ArrowRight');
    expect(focused()).toBe('sound-add-s1');
    press('ArrowRight');
    expect(focused()).toBe('sound-add-s1');
    press('ArrowLeft');
    expect(focused()).toBe('sound-remove-s1');
    press('Home');
    expect(document.activeElement).toBe(name('s1'));
    press('End');
    expect(focused()).toBe('sound-add-s1');
    await settle();

    // ⚠ Stepping along a row plays nothing, and the arrangement never hears the keys.
    expect(sent('preview_sound')).toEqual([]);
    expect(heard).not.toHaveBeenCalled();
  });

  it('⛔ right to left, ← steps on', async () => {
    document.documentElement.setAttribute('dir', 'rtl');
    render(<Browser />);
    await settle();
    act(() => name('s2').focus());
    press('ArrowLeft');
    expect(focused()).toBe('sound-remove-s2');
  });

  it('⛔ ↓ and ↑ walk the sounds and play each, in the column focus is in', async () => {
    render(<Browser />);
    await settle();
    act(() => name('s1').focus());

    press('ArrowDown');
    await settle();
    expect(document.activeElement).toBe(name('s2'));
    expect(rowOf('s2')).toHaveAttribute('aria-selected', 'true');
    expect(sent('preview_sound')).toEqual([{ sound: 's2', track: 'track-1' }]);

    press('End');
    press('ArrowDown');
    await settle();
    expect(focused()).toBe('sound-add-s3');
    expect(rowOf('s3')).toHaveAttribute('aria-selected', 'true');

    press('Home', { ctrlKey: true });
    await settle();
    expect(document.activeElement).toBe(name('s1'));
    expect(rowOf('s1')).toHaveAttribute('aria-selected', 'true');
    expect(heard).not.toHaveBeenCalled();
  });

  it('⛔ Enter on Add adds THAT sound; Enter on a name plays it', async () => {
    render(<Browser />);
    await settle();
    act(() => name('s2').focus());

    press('Enter');
    await settle();
    expect(sent('preview_sound')).toEqual([{ sound: 's2', track: 'track-1' }]);

    press('End');
    press('Enter');
    await settle();
    expect(sent('sound_add')).toEqual([{ track: 'track-1', sound: 's2', at: 0 }]);
  });

  it('⚠ with no track, Add is reached as its own cell, which says why', async () => {
    useMixer.setState({ selected: null, strips: [] });
    render(<Browser />);
    await settle();
    act(() => name('s1').focus());

    press('End');
    const add = screen.getByTestId('sound-add-s1');
    expect(add).toBeDisabled();
    expect(document.activeElement).toBe(add.closest('[role="gridcell"]'));
    expect(document.activeElement).toHaveAttribute('data-tip', 'Add — Select a track first.');
    expect([
      ...screen.getByTestId('sounds-list').querySelectorAll<HTMLElement>('[tabindex="0"]'),
    ]).toEqual([add.closest('[role="gridcell"]')]);
    press('Enter');
    await settle();
    expect(sent('sound_add')).toEqual([]);
  });
});
