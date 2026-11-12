/**
 * EXP-05 — a category lists its devices, and every one of them can be REACHED.
 *
 * ⛔⛔ **§ 9 GATE 14, AND IT IS PHASE GATE 7'S WORST DEFECT WRITTEN AS A GATE.**
 * ▶ *"Fifty-four devices, their panels and their curves, all built and all
 * tested, and a producer could not add one — because every gate asked whether a
 * device WORKED and none asked whether anybody could REACH one."* A category
 * that lists a device nothing can add is that defect with a new screen on it.
 *
 * ⚠ **The other half of this gate is Rust**, in `plugins.rs`:
 * `every_device_the_browser_lists_is_in_the_index_that_adds_it` walks all five
 * places and checks each `type_id` against the index `device_add` resolves
 * against. That is the half that would catch 248 unreachable instruments;
 * **this** half is the half that catches a screen which never asks.
 *
 * ⛔ Both are needed and neither replaces the other. A row wired to a command
 * that resolves nothing, and a device the index knows about that no row offers,
 * are the same defect entered from opposite ends.
 */

import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';
import { Browser } from './Browser';
import type { DeviceRow } from '../../bindings/DeviceRow';
import type { Home } from '../../bindings/Home';
import { resetBrowserForTest, useBrowser } from '../../state/browser';
import { resetPreviewForTest } from '../../state/preview';
import { resetAddGuardForTest, useRack } from '../../state/plugins';
import { useMixer } from '../../state/seam';

vi.mock('../../lib/backend', () => ({
  // ⚠ The real module exports this; a mock that omits it throws
  // \"No hasBackend export is defined\" as soon as any path reaches it.
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
}));

const { callBackend, callBackendResult } = await import('../../lib/backend');

const HOME: Home = {
  places: [
    { place: 'instruments', labelKey: 'places.instruments', count: 3, needsNotes: true },
    { place: 'drumPacks', labelKey: 'places.drumPacks', count: 0, needsNotes: false },
    { place: 'audioEffects', labelKey: 'places.audioEffects', count: 0, needsNotes: false },
    { place: 'midiEffects', labelKey: 'places.midiEffects', count: 0, needsNotes: true },
    { place: 'plugins', labelKey: 'places.plugins', count: 0, needsNotes: false },
  ],
  roots: [],
  kits: [],
};

/**
 * ⚠ **Three rows that are deliberately different from one another**: one that
 * sounds unaided, one that is a sampler waiting on a file, and one factory
 * instrument. A gate driven by three copies of the same row proves one row.
 */
const DEVICES: DeviceRow[] = [
  {
    typeId: 'modelled_synth',
    name: 'Wavelyne Modelled Synth',
    whatItIs: 'front panel for the modelled synthesis engines',
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod: true,
    family: 'Keys',
    roles: ['chords', 'melody'],
  },
  {
    typeId: 'sampler',
    name: 'Wavelyne Sampler',
    whatItIs: 'fast one-shot and loop sampler for one sample',
    domain: 'instrument',
    canHear: false,
    needsSample: true,
    pitchMod: false,
    family: '',
    roles: [],
  },
  {
    typeId: 'factory.cello',
    name: 'Cello',
    whatItIs: 'Bowed strings',
    domain: 'instrument',
    canHear: true,
    needsSample: false,
    pitchMod: true,
    family: 'Orchestral',
    roles: ['chords', 'melody', 'counter'],
  },
];

/** In the Instruments category, with a track selected to add onto. */
function inInstruments(): void {
  useBrowser.setState({
    home: HOME,
    devices: DEVICES,
    history: {
      entries: [{ kind: 'categories' }, { kind: 'place', place: 'instruments' }],
      cursor: 1,
    },
  });
  // ⛔ **A track has to be selected**, or every Add is disabled for a reason
  // that has nothing to do with reachability — and the gate would go green over
  // a screen that can never add anything.
  useMixer.setState({ selected: 'track-1' });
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
}

beforeEach(() => {
  resetBrowserForTest();
  resetPreviewForTest();
  resetAddGuardForTest();
  vi.mocked(callBackend).mockClear();
  vi.mocked(callBackendResult).mockClear();
  vi.mocked(callBackendResult).mockResolvedValue({ value: undefined });
});

/** ⚠ The rows of the grid (TASK-437I) — a device's name and its actions, each a cell. */
const deviceRows = (): HTMLElement[] =>
  within(screen.getByTestId('browser-devices')).getAllByRole('row');

describe('a category lists its devices', () => {
  it('draws a row for every device the backend gave', () => {
    inInstruments();
    render(<Browser />);

    expect(deviceRows()).toHaveLength(DEVICES.length);
    for (const device of DEVICES) {
      expect(screen.getByTestId(`browser-device-${device.typeId}`)).toBeTruthy();
    }
  });

  it('⛔ shows the NAME, never the internal id', () => {
    // ▶ `factory.cello` on a screen is an identifier leaking into a product.
    inInstruments();
    render(<Browser />);

    const cello = screen.getByTestId('browser-device-factory.cello');
    expect(cello.textContent).toContain('Cello');
    expect(cello.textContent).not.toContain('factory.');
  });
});

describe('⛔⛔ gate 14 — every device listed can be ADDED to a track', () => {
  it('every row offers an Add, and it reaches the backend with that row’s id', () => {
    inInstruments();
    render(<Browser />);

    for (const device of DEVICES) {
      const add = screen.getByTestId(`plugin-add-${device.typeId}`);
      // ⚠ **Present AND enabled.** A disabled Add is a device a producer
      // cannot reach, which is precisely what this gate is about.
      expect(add).toBeTruthy();
      expect(add).not.toBeDisabled();
    }
  });

  it('⛔ pressing Add asks device_add for THAT device', () => {
    inInstruments();
    render(<Browser />);

    fireEvent.click(screen.getByTestId('plugin-add-factory.cello'));

    // ⛔ **`device_add`, with the row's own `typeId`.** The Rust half asserts
    // that this id resolves in the index; this half asserts the id that gets
    // sent is the one the producer pressed.
    expect(vi.mocked(callBackendResult)).toHaveBeenCalledWith('device_add', {
      track: 'track-1',
      uid: 'factory.cello',
      at: 0,
    });
  });

  it('⛔⛔ every row’s Add is reached from the KEYBOARD, and Enter adds THAT device', () => {
    // ⛔ TASK-437I: the list is a grid of one tab stop, so its Add keys are no longer tab
    // stops of their own — and a device only the mouse can add is this gate's defect
    // entered from the keyboard. ⚠ End from the name is the row's last cell, its Add.
    inInstruments();
    render(<Browser />);

    for (const device of DEVICES) {
      const name = screen.getByTestId(`browser-device-${device.typeId}`);
      act(() => name.focus());
      fireEvent.keyDown(name, { key: 'End' });
      expect(document.activeElement, device.name).toBe(
        screen.getByTestId(`plugin-add-${device.typeId}`),
      );
    }

    const cello = screen.getByTestId('plugin-add-factory.cello');
    act(() => cello.focus());
    fireEvent.keyDown(cello, { key: 'Enter' });
    expect(vi.mocked(callBackendResult)).toHaveBeenCalledWith('device_add', {
      track: 'track-1',
      uid: 'factory.cello',
      at: 0,
    });
    expect(
      vi.mocked(callBackendResult).mock.calls.filter((call) => call[0] === 'device_add'),
    ).toHaveLength(1);
  });

  it('⛔ a sampler that needs a file is still ADDABLE', () => {
    // ⚠ **"Cannot be previewed" and "cannot be added" are different things**,
    // and conflating them is how a whole class of device becomes unreachable.
    // `Wavelyne Sampler` has nothing loaded, so it will not sound — and putting it on a
    // track is exactly how a producer gives it something to load.
    inInstruments();
    render(<Browser />);

    const add = screen.getByTestId('plugin-add-sampler');
    expect(add).not.toBeDisabled();

    fireEvent.click(add);

    expect(vi.mocked(callBackendResult)).toHaveBeenCalledWith('device_add', {
      track: 'track-1',
      uid: 'sampler',
      at: 0,
    });
  });

  it('⛔ with NO track selected, Add is disabled and says why', () => {
    // ⚠ **The honest refusal, and it is not the same as being unreachable.**
    // There is nowhere to put a device, so the button says so on its title
    // rather than failing silently when pressed.
    inInstruments();
    useMixer.setState({ selected: null });
    render(<Browser />);

    const add = screen.getByTestId('plugin-add-modelled_synth');
    expect(add).toBeDisabled();
    // ⚠ On the kit's tooltip (TASK-437I): its name, and why.
    expect(add.getAttribute('data-tip')).toBe('Add — Select a track first.');

    fireEvent.click(add);
    expect(vi.mocked(callBackendResult)).not.toHaveBeenCalled();
  });

  it('⛔ two fast presses add ONE device, not two', () => {
    // ▶ `state/plugins.ts` carries an in-flight guard because constructing a
    // Secretarium instrument costs a measured mean of 1 390 ms, and a producer
    // who clicks twice used to get two of them back to back.
    inInstruments();
    render(<Browser />);

    const add = screen.getByTestId('plugin-add-factory.cello');
    fireEvent.click(add);
    fireEvent.click(add);

    expect(
      vi.mocked(callBackendResult).mock.calls.filter((call) => call[0] === 'device_add'),
    ).toHaveLength(1);
  });
});
