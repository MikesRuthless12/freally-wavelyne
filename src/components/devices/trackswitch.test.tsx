/**
 * ⛔⛔ **A DEVICE IS ASKED ABOUT ON ITS OWN TRACK, NEVER THE NEXT ONE** — M3's
 * closeout probe (2026-10-31): the guard caught `device_samples` refused twice,
 * *"that device is not on this track"*.
 *
 * ▶ The rack took its track from the mixer's selection, which moves the moment
 * a producer picks another track — while its cards are still the last track's
 * until `device_rack` answers. So for one render the open drum machine's face
 * (and a sampler's slots) was handed the NEW track with the OLD device, and
 * read that pair: one refusal per selection change while either face was open.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { DeviceCard } from '../../bindings/DeviceCard';
import type { DevicePanelView } from '../../bindings/DevicePanelView';
import type { RackView } from '../../bindings/RackView';
import { callBackend } from '../../lib/backend';
import { resetPluginsForTest, useRack } from '../../state/plugins';
import { useMixer } from '../../state/seam';

import { DeviceRack } from './DeviceRack';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

const KIT = '11111111-1111-4111-8111-111111111111';
const KEYS = '22222222-2222-4222-8222-222222222222';
const MACHINE = '33333333-3333-4333-8333-333333333333';
const FLINT = '44444444-4444-4444-8444-444444444444';

/** Which device is on which track — the backend's own answer. */
const ON: Readonly<Record<string, string>> = { [MACHINE]: KIT, [FLINT]: KEYS };

function card(id: string, name: string): DeviceCard {
  return {
    id,
    name,
    vendor: 'Freally',
    badge: 'STOCK',
    domain: 'instrument',
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: false,
    group: null,
    face: { visual: 'none', width: 'normal', headline: 0 },
    knobs: [],
  };
}

function rack(track: string, cards: DeviceCard[]): RackView {
  return {
    track,
    cards,
    totalLatencySamples: 0,
    totalLatencyMs: 0,
    collapsed: false,
    groups: [],
    drops: [],
  };
}

function panel(id: string, typeId: string): DevicePanelView {
  return {
    id,
    typeId,
    name: typeId,
    whatItIs: '',
    latencySamples: 0,
    latencyMs: 0,
    params: [],
    face: { visual: 'none', width: 'normal', headline: 0 },
    curve: [],
    transfer: [],
    reductionDb: null,
    correlation: null,
    movedNotes: null,
    voiceOverflow: null,
  };
}

const RACKS: Readonly<Record<string, RackView>> = {
  [KIT]: rack(KIT, [card(MACHINE, 'Wavelyne Drum Machine')]),
  [KEYS]: rack(KEYS, [card(FLINT, 'Wavelyne Sampler')]),
};

/** Every device-and-track question asked, and whether the pair belongs together. */
function mismatched(): string[] {
  return vi
    .mocked(callBackend)
    .mock.calls.filter(([, args]) => {
      const asked = args as { track?: unknown; device?: unknown } | undefined;
      return typeof asked?.device === 'string' && typeof asked.track === 'string';
    })
    .flatMap(([command, args]) => {
      const { track, device } = args as { track: string; device: string };
      return ON[device] === track ? [] : [`${command}(${track}, ${device})`];
    });
}

beforeEach(() => {
  resetPluginsForTest();
  vi.mocked(callBackend).mockImplementation((command: string, args?: unknown) => {
    const asked = args as { track?: string } | undefined;
    if (command === 'device_rack' && asked?.track !== undefined) {
      return Promise.resolve(RACKS[asked.track] as never);
    }
    if (command === 'device_samples') return Promise.resolve([] as never);
    return Promise.resolve(undefined as never);
  });
});

afterEach(() => {
  vi.clearAllMocks();
  resetPluginsForTest();
  useMixer.setState({ selected: null });
});

/** The rack on `track`, its device's panel open, as a producer leaves it. */
async function openOn(track: string, device: string, typeId: string): Promise<void> {
  useMixer.setState({ selected: track });
  useRack.setState({ view: RACKS[track] as RackView });
  render(<DeviceRack />);
  await act(async () => {
    await Promise.resolve();
  });
  act(() => {
    useRack.setState({ panel: panel(device, typeId), panelFor: device });
  });
  await act(async () => {
    await Promise.resolve();
  });
}

async function switchTo(track: string): Promise<void> {
  await act(async () => {
    useMixer.setState({ selected: track });
    await Promise.resolve();
  });
  await act(async () => {
    await Promise.resolve();
  });
}

describe('⛔ switching track with a device’s face open', () => {
  it('⛔ the drum machine’s face never asks about its device on the next track', async () => {
    await openOn(KIT, MACHINE, 'drum_machine');
    expect(screen.getByTestId('device-rack')).toBeInTheDocument();
    expect(
      vi.mocked(callBackend).mock.calls.some(([command]) => command === 'device_samples'),
      'the premise: the open face reads its samples',
    ).toBe(true);
    await switchTo(KEYS);
    expect(mismatched()).toEqual([]);
  });

  it('⛔ nor does a sampler’s slots', async () => {
    await openOn(KEYS, FLINT, 'sampler');
    await switchTo(KIT);
    expect(mismatched()).toEqual([]);
  });
});
