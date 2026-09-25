/**
 * ⛔⛔ **↑/↓ WALK THE DEVICE LIST, AND THE ARRANGEMENT NEVER HEARS THEM** —
 * CRA8.
 *
 * ▶ The device list is a `listbox` whose rows answered only ←/→, though ↑/↓
 * are what every listbox walks with and what the file list next door has done
 * since TASK-091A. The arrows fell through to the window's shortcuts, which
 * read ↑/↓ as *move the selected clips a track up or down* — so a producer
 * walking the instruments with the keyboard rearranged their song instead.
 */

import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { DeviceRow } from '../../bindings/DeviceRow';
import '../../i18n';
import { useBrowser } from '../../state/browser';
import { usePlugins, useRack } from '../../state/plugins';
import { usePreview } from '../../state/preview';
import { useMixer } from '../../state/seam';

import { Browser } from './Browser';

vi.mock('../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({})),
}));

const { callBackend } = await import('../../lib/backend');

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

const DEVICES: readonly DeviceRow[] = [device('Piano'), device('Organ'), device('Clav')];

const settle = async (): Promise<void> => {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
};

const row = (name: string): HTMLElement =>
  screen.getByTestId(`browser-device-factory.${name.toLowerCase()}`);

const heard = vi.fn();

beforeEach(() => {
  // ⚠ The browser re-fetches its place on mount — see `pitchmod.test.tsx` —
  // so the rows are SERVED, not only seeded.
  vi.mocked(callBackend).mockImplementation((command: string) =>
    Promise.resolve(command === 'browser_place' ? [...DEVICES] : undefined),
  );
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
  useMixer.setState({ selected: null });
  heard.mockClear();
  window.addEventListener('keydown', heard);
});

afterEach(() => {
  window.removeEventListener('keydown', heard);
});

describe('⛔ CRA8 — the device list walks with ↑/↓', () => {
  it('⛔ ↓ selects and focuses the next row, and the window never hears it', async () => {
    render(<Browser />);
    await settle();
    act(() => {
      row('Piano').focus();
    });
    fireEvent.keyDown(row('Piano'), { key: 'ArrowDown' });
    await settle();

    expect(row('Organ')).toHaveAttribute('aria-selected', 'true');
    expect(document.activeElement).toBe(row('Organ'));
    // ⛔ The window's shortcuts read ↓ as "move the selected clips down".
    expect(heard).not.toHaveBeenCalled();
  });

  it('⛔ ↑ walks back, and stops at the top rather than wrapping', async () => {
    render(<Browser />);
    await settle();
    fireEvent.keyDown(row('Organ'), { key: 'ArrowUp' });
    await settle();
    expect(row('Piano')).toHaveAttribute('aria-selected', 'true');

    fireEvent.keyDown(row('Piano'), { key: 'ArrowUp' });
    await settle();
    expect(row('Piano')).toHaveAttribute('aria-selected', 'true');
    expect(heard).not.toHaveBeenCalled();
  });
});
