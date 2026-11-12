/**
 * ⛔⛔ **INSERT THE PAIR, WHERE WAVELYNE SUB AND WAVELYNE WIDTH ARE LISTED** — TASK-610.
 *
 * ▶ Found by the release window's probe (`probe-m11`): the key was mounted on the Plugins place's
 * rows for a *bundled plugin* whose id was `sub` or `width` — a row that cannot exist, because the
 * Plugins place lists scanned plugins and no stock device. Sub and Width are listed with the other
 * effects, and their rows had no such key, so *Insert the pair* could never be pressed in the app.
 * ⛔ It is a cell of their own rows now — a column of the grid, so the keyboard's walk reaches it
 * as it reaches Add — and on no other row.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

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

/** An effect row as the backend serves it. */
function effect(typeId: string, name: string): DeviceRow {
  return {
    typeId,
    name,
    whatItIs: 'An effect',
    domain: 'audioEffect',
    canHear: false,
    needsSample: false,
    pitchMod: false,
    family: '',
    roles: [],
  };
}

const DEVICES: readonly DeviceRow[] = [
  effect('sub', 'Wavelyne Sub'),
  effect('width', 'Wavelyne Width'),
  effect('compressor', 'Wavelyne Compressor'),
];

const settle = async (): Promise<void> => {
  await act(async () => {
    for (let at = 0; at < 4; at += 1) await Promise.resolve();
  });
};

/** ⛔ A row of the grid, by its device's id. */
function rowOf(typeId: string): HTMLElement {
  const row = screen.getByTestId(`browser-device-${typeId}`).closest<HTMLElement>('[role="row"]');
  if (row === null) throw new Error(`${typeId} is not in a row of a grid`);
  return row;
}

beforeEach(() => {
  vi.mocked(callBackend).mockReset();
  vi.mocked(callBackendResult).mockReset();
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(command === 'browser_place' ? [...DEVICES] : undefined),
  );
  vi.mocked(callBackendResult).mockImplementation(() => Promise.resolve({ value: {} }));
  resetAddGuardForTest();
  useBrowser.setState({
    home: { places: [], roots: [], kits: [] },
    history: {
      entries: [{ kind: 'categories' }, { kind: 'place', place: 'audioEffects' }],
      cursor: 1,
    },
    devices: [...DEVICES],
    listing: { path: '', parent: null, entries: [], hasRoot: false },
  });
  usePreview.setState({ filter: '', pitchMod: null });
  usePlugins.setState({ state: undefined });
  useRack.setState({
    view: {
      track: 'track-1',
      cards: [],
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [],
    },
  });
  useMixer.setState({ selected: 'track-1', strips: [] });
});

describe('⛔ TASK-610 — Insert the pair on the rows that hold the pair', () => {
  it('⛔ Wavelyne Sub and Wavelyne Width each carry it, as a cell of their own, and no other row does', async () => {
    render(<Browser />);
    await settle();
    for (const typeId of ['sub', 'width']) {
      const key = within(rowOf(typeId)).getByTestId('plugin-insert-pair');
      const cell = key.closest('[role="gridcell"]');
      expect(cell, `${typeId}'s key is in no cell`).not.toBeNull();
      expect(cell).toHaveAttribute('aria-colindex', '6');
    }
    expect(within(rowOf('compressor')).queryByTestId('plugin-insert-pair')).toBeNull();
    expect(screen.getByTestId('browser-devices')).toHaveAttribute('aria-colcount', '6');
  });

  it('⛔ pressing it asks for the pair on the selected track', async () => {
    render(<Browser />);
    await settle();
    fireEvent.click(within(rowOf('sub')).getByTestId('plugin-insert-pair'));
    await settle();
    const asked = [
      ...vi.mocked(callBackend).mock.calls,
      ...vi.mocked(callBackendResult).mock.calls,
    ].filter(([command]) => command === 'pair_insert');
    expect(asked).toEqual([['pair_insert', { track: 'track-1', at: 0 }]]);
  });
});
