/**
 * ⛔⛔ **A PANEL WHOSE TRACK OR DEVICE IS GONE ASKS THE BACKEND NOTHING** — the M12–M14
 * release-window probe (2026-11-14): the guard caught `device_panel` refused 34 times in one run,
 * *"that track is not in this project"*.
 *
 * ▶ A track taken away while its device's panel was open in the Editor's rack moved the project
 * under the window, and the window's follow (`state/windows.ts`'s `followTheProject`) re-read the
 * open panel at once — for a track the project no longer had. The refusal closed the panel, but
 * only after the call had failed, and every failed call is a failure. The same for every door
 * that takes a track or a device away without passing the panel: a peer's remove, an undo of an
 * add, a redo of a remove, an open of another project.
 *
 * ⚠ **The backend here is a project of its own** (tracks, their devices, an undo history), and it
 * refuses a gone track the way `src-tauri`'s `track_in` does. The rack is rendered for real, its
 * panel and the panel's live face too, and the window's own follow is registered as
 * `connectWindows` registers it. ⛔ After each change: no call refused, no `device_panel` asked
 * about what went, the panel closed, and its face no longer in the window's watch.
 */

import { act, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { DeviceCard } from '../../bindings/DeviceCard';
import type { DevicePanelView } from '../../bindings/DevicePanelView';
import type { RackView } from '../../bindings/RackView';
import type { SeamState } from '../../bindings/SeamState';
import { emptyView } from '../../test/arrangement';

type Reply = { value?: unknown; error?: string };
type Args = Record<string, unknown>;

/** ⛔ The backend's project: each track's devices in chain order, and its history. */
const fake = vi.hoisted(() => ({
  tracks: new Map<string, string[]>(),
  past: [] as Map<string, string[]>[],
  future: [] as Map<string, string[]>[],
  serial: 0,
  /** Every call, in order. */
  calls: [] as { command: string; args: Record<string, unknown> }[],
  /** ⛔ Every call the backend refused — what the probe's guard counts. */
  refused: [] as string[],
  serve: undefined as
    | undefined
    | ((command: string, args: Record<string, unknown>) => { value?: unknown; error?: string }),
}));

vi.mock('../../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn((command: string, args: Record<string, unknown> = {}) => {
    const reply = fake.serve?.(command, args) ?? {};
    return Promise.resolve(reply.error === undefined ? reply.value : undefined);
  }),
  callBackendResult: vi.fn((command: string, args: Record<string, unknown> = {}) =>
    Promise.resolve(fake.serve?.(command, args) ?? {}),
  ),
}));

// ⚠ No engine to poll: the face mounts, asks for its device, and reads nothing.
vi.mock('../../lib/faceBridge', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  readFaces: vi.fn(() => Promise.resolve(null)),
}));

const { DeviceRack } = await import('./DeviceRack');
const { openDevicePanel, resetPluginsForTest, useRack } = await import('../../state/plugins');
const { absorb, resetSeamForTest, useMixer, whenProjectMovesUnder } =
  await import('../../state/seam');
const { followTheProject } = await import('../../state/windows');
const { openProject, redo, undo } = await import('../../state/project');
const { facesWanted, resetFaces } = await import('../../state/faces');

const KEYS = '11111111-1111-4111-8111-111111111111';
const BASS = '22222222-2222-4222-8222-222222222222';
const SYNTH = '33333333-3333-4333-8333-333333333333';
const ECHO = '44444444-4444-4444-8444-444444444444';

function card(id: string): DeviceCard {
  return {
    id,
    name: 'A device',
    vendor: 'Freally',
    badge: 'STOCK',
    domain: 'audio',
    enabled: true,
    presetName: null,
    latencySamples: 0,
    latencyMs: 0,
    missing: false,
    foundByName: false,
    hasEditor: true,
    group: null,
    face: { visual: 'spectrum', width: 'wide', headline: 0 },
    knobs: [],
  };
}

function rack(track: string | null, devices: readonly string[]): RackView {
  return {
    track,
    cards: devices.map(card),
    totalLatencySamples: 0,
    totalLatencyMs: 0,
    collapsed: false,
    groups: [],
    drops: [],
  };
}

/** ⚠ A device of a made-up type, so no dedicated face takes it over: the generic panel and its live spectrum. */
function panel(id: string): DevicePanelView {
  return {
    id,
    typeId: 'probe_device',
    name: 'A device',
    whatItIs: '',
    latencySamples: 0,
    latencyMs: 0,
    params: [],
    face: { visual: 'spectrum', width: 'wide', headline: 0 },
    curve: [],
    transfer: [],
    reductionDb: null,
    correlation: null,
    movedNotes: null,
    voiceOverflow: null,
  };
}

/** ⛔ Every answer that changes the project carries the whole seam, at the next serial. */
function seam(): SeamState {
  fake.serial += 1;
  return {
    serial: fake.serial,
    summary: {
      name: 'Session',
      path: null,
      dirty: true,
      readOnly: false,
      trackCount: fake.tracks.size,
      clipCount: 0,
      patternCount: 0,
      canUndo: fake.past.length > 0,
      canRedo: fake.future.length > 0,
      undoLabelKey: null,
      redoLabelKey: null,
      operations: fake.past.length,
      flushIntervalMs: 2000,
    },
    arrangement: emptyView(),
    mixer: { strips: [] },
  };
}

function copy(tracks: Map<string, string[]>): Map<string, string[]> {
  return new Map([...tracks].map(([track, devices]) => [track, [...devices]]));
}

/** ⚠ One undoable operation, as the session records it. */
function change(apply: () => void): Reply {
  fake.past.push(copy(fake.tracks));
  fake.future = [];
  apply();
  return { value: seam() };
}

function answer(command: string, args: Args): Reply {
  const track = typeof args.track === 'string' ? args.track : undefined;
  const device = typeof args.device === 'string' ? args.device : undefined;
  const chain = track === undefined ? undefined : fake.tracks.get(track);
  switch (command) {
    // ⚠ As `wavelyne_app::plugins::rack` answers: a gone track's rack is an empty one.
    case 'device_rack':
      return { value: chain === undefined ? rack(null, []) : rack(track ?? null, chain) };
    // ⚠ As `src-tauri`'s `device_panel` answers: a gone track is refused, a gone device is null.
    case 'device_panel':
      if (chain === undefined) return { error: 'that track is not in this project' };
      return { value: device !== undefined && chain.includes(device) ? panel(device) : null };
    case 'mixer_remove_track':
      if (chain === undefined) return { error: 'that track is not in this project' };
      return change(() => fake.tracks.delete(track ?? ''));
    case 'project_undo': {
      const before = fake.past.pop();
      if (before === undefined) return { value: null };
      fake.future.push(copy(fake.tracks));
      fake.tracks = before;
      return { value: seam() };
    }
    case 'project_redo': {
      const after = fake.future.pop();
      if (after === undefined) return { value: null };
      fake.past.push(copy(fake.tracks));
      fake.tracks = after;
      return { value: seam() };
    }
    // ⚠ Another project: other tracks, other devices, no history.
    case 'project_open':
      fake.tracks = new Map([['55555555-5555-4555-8555-555555555555', []]]);
      fake.past = [];
      fake.future = [];
      return { value: seam() };
    default:
      return {};
  }
}

fake.serve = (command, args) => {
  fake.calls.push({ command, args });
  const reply = answer(command, args);
  if (reply.error !== undefined) fake.refused.push(`${command} ${JSON.stringify(args)}`);
  return reply;
};

/** Lets every promise the last step started settle. */
async function settle(): Promise<void> {
  await act(async () => {
    for (let turn = 0; turn < 8; turn += 1) {
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
  });
}

/** ⛔ The panel of `device` on `track`, open in the rendered rack, its face shown. */
async function openOn(track: string, device: string): Promise<void> {
  act(() => {
    useMixer.setState({ selected: track });
  });
  await settle();
  await act(async () => {
    await openDevicePanel(track, device);
  });
  await settle();
  expect(screen.getByTestId('device-panel-probe_device')).toBeTruthy();
  expect(facesWanted().map((want) => want.device)).toContain(device);
}

/** Every `device_panel` asked since call `from`, naming `id` as its track or device. */
function panelAsksAbout(id: string, from: number): string[] {
  return fake.calls
    .slice(from)
    .filter(
      ({ command, args }) =>
        command === 'device_panel' && (args.track === id || args.device === id),
    )
    .map(({ args }) => JSON.stringify(args));
}

/** ⛔ What every case asserts once the project moved: nothing refused, the panel gone with its face. */
function expectClosedQuietly(gone: string, device: string, from: number): void {
  expect(fake.refused, 'a call was refused').toEqual([]);
  expect(panelAsksAbout(gone, from), 'the panel asked about what went').toEqual([]);
  expect(useRack.getState().panelFor).toBeUndefined();
  expect(useRack.getState().panel).toBeUndefined();
  expect(screen.queryByTestId('device-panel-probe_device')).toBeNull();
  expect(facesWanted().map((want) => want.device)).not.toContain(device);
}

let stopFollowing: () => void = () => undefined;

beforeEach(() => {
  fake.tracks = new Map([
    [KEYS, [SYNTH, ECHO]],
    [BASS, []],
  ]);
  fake.past = [];
  fake.future = [];
  fake.serial = 0;
  fake.calls.length = 0;
  fake.refused.length = 0;
  resetSeamForTest();
  resetPluginsForTest();
  useRack.setState({ panel: undefined, panelFor: undefined });
  resetFaces();
  // ⛔ What every window registers (`connectWindows`): the open rack and panel follow the project.
  stopFollowing = whenProjectMovesUnder(followTheProject);
  render(<DeviceRack />);
});

afterEach(() => {
  stopFollowing();
  useMixer.setState({ selected: null });
  resetFaces();
});

describe('⛔ a panel whose track or device is gone asks the backend nothing', () => {
  it("⛔ a peer's remove of the track", async () => {
    await openOn(KEYS, SYNTH);
    const from = fake.calls.length;
    // ⚠ A peer's operation: the backend's project moves, and this window absorbs it (`local: false`).
    fake.tracks.delete(KEYS);
    act(() => {
      absorb(seam(), false);
    });
    await settle();
    expectClosedQuietly(KEYS, SYNTH, from);
  });

  it('⛔ an undo of the add, then a redo of it', async () => {
    // ⚠ The track was this author's last operation.
    fake.past.push(new Map([[BASS, []]]));
    await openOn(KEYS, SYNTH);
    let from = fake.calls.length;
    await act(async () => {
      await undo();
    });
    await settle();
    expectClosedQuietly(KEYS, SYNTH, from);

    // ⚠ And back: the track and its devices return, and the panel opens on them again.
    from = fake.calls.length;
    await act(async () => {
      await redo();
    });
    await settle();
    expect(fake.refused).toEqual([]);
    await openOn(KEYS, SYNTH);
    expect(fake.refused).toEqual([]);
    expect(panelAsksAbout(KEYS, from).length).toBeGreaterThan(0);
  });

  it('⛔ a remove, its undo, and its redo with the panel open again', async () => {
    await openOn(KEYS, SYNTH);
    let from = fake.calls.length;
    // ⚠ Removed by another window's Delete: this one hears it as the project moving under it.
    answer('mixer_remove_track', { track: KEYS });
    act(() => {
      absorb(seam(), false);
    });
    await settle();
    expectClosedQuietly(KEYS, SYNTH, from);

    // ⚠ The undo brings it back; the producer opens the same panel again.
    await act(async () => {
      await undo();
    });
    await settle();
    expect(fake.refused).toEqual([]);
    await openOn(KEYS, SYNTH);

    // ⛔ The redo takes it away again, with its panel open.
    from = fake.calls.length;
    await act(async () => {
      await redo();
    });
    await settle();
    expectClosedQuietly(KEYS, SYNTH, from);
  });

  it('⛔ an undo that takes the device back, the track staying', async () => {
    fake.past.push(
      new Map([
        [KEYS, [SYNTH]],
        [BASS, []],
      ]),
    );
    await openOn(KEYS, ECHO);
    const from = fake.calls.length;
    await act(async () => {
      await undo();
    });
    await settle();
    expectClosedQuietly(ECHO, ECHO, from);
    // ⚠ The rack follows too: the card for the device the undo took back is gone.
    expect(useRack.getState().view.cards.map((shown) => shown.id)).toEqual([SYNTH]);
  });

  it('⛔ an open of another project', async () => {
    await openOn(KEYS, SYNTH);
    const from = fake.calls.length;
    await act(async () => {
      await openProject('C:/Music/Another.wavelyne');
    });
    await settle();
    expectClosedQuietly(KEYS, SYNTH, from);
  });

  it('⚠ a project that moved and kept the device re-reads the panel, as CRA9 asks', async () => {
    await openOn(KEYS, SYNTH);
    const from = fake.calls.length;
    act(() => {
      absorb(seam(), false);
    });
    await settle();
    expect(fake.refused).toEqual([]);
    expect(panelAsksAbout(SYNTH, from)).toEqual([JSON.stringify({ track: KEYS, device: SYNTH })]);
    expect(useRack.getState().panelFor).toBe(SYNTH);
  });
});
