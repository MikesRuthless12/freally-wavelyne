/**
 * ⛔⛔ **THE OPEN DEVICE PANEL IS RE-READ WHEN THE PROJECT CHANGES** — CRA9.
 *
 * ▶ Nothing re-read an open panel after an undo, a redo or a peer's edit, so it
 * kept drawing the device as it was before. `refreshOpenDevicePanel` is the
 * call that does; ⚠ WIRING it to every seam answer is `state/seam.ts absorb`'s
 * job, and this file asserts what the call itself must get right.
 *
 * ⚠ **Replies are held open by hand**, so the order they land in is the test's
 * decision rather than the microtask queue's.
 */

import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { DevicePanelView } from '../../bindings/DevicePanelView';

type Reply = { value?: unknown; error?: string };

const reads = vi.hoisted(
  () => [] as { args: Record<string, unknown>; answer: (reply: Reply) => void }[],
);

vi.mock('../../lib/backend', () => ({
  hasBackend: vi.fn(() => true),
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(
    (_name: string, args: Record<string, unknown>) =>
      new Promise<Reply>((resolve) => {
        reads.push({ args, answer: resolve });
      }),
  ),
}));

const { useRack } = await import('../../state/plugins');
const { refreshOpenDevicePanel } = await import('./openPanel');

function panel(name: string): DevicePanelView {
  return {
    id: 'device-1',
    typeId: 'filter',
    name,
    whatItIs: 'A filter',
    latencySamples: 0,
    latencyMs: 0,
    params: [],
    face: { visual: 'none', width: 'normal', headline: 3 },
    curve: [],
    reductionDb: null,
    correlation: null,
    transfer: [],
    movedNotes: null,
    voiceOverflow: null,
  };
}

function openOn(track: string | null): void {
  useRack.setState({
    view: {
      track,
      cards: [],
      totalLatencySamples: 0,
      totalLatencyMs: 0,
      collapsed: false,
      groups: [],
      drops: [],
    },
    panel: panel('before the undo'),
    panelFor: 'device-1',
  });
}

beforeEach(() => {
  reads.length = 0;
});

describe('⛔ CRA9 — the open device panel', () => {
  it('⛔ is re-read, for the device on the track it belongs to', async () => {
    openOn('track-1');
    const refreshing = refreshOpenDevicePanel();
    expect(reads.map((read) => read.args)).toEqual([{ track: 'track-1', device: 'device-1' }]);
    reads[0]?.answer({ value: panel('after the undo') });
    await refreshing;
    expect(useRack.getState().panel?.name).toBe('after the undo');
  });

  it('⛔ a reply that lands after the panel was CLOSED does not reopen it', async () => {
    openOn('track-1');
    const refreshing = refreshOpenDevicePanel();
    useRack.setState({ panel: undefined, panelFor: undefined });
    reads[0]?.answer({ value: panel('stale') });
    await refreshing;
    expect(useRack.getState().panel).toBeUndefined();
    expect(useRack.getState().panelFor).toBeUndefined();
  });

  it('⛔ of two reads in flight, the older landing last is dropped', async () => {
    openOn('track-1');
    const older = refreshOpenDevicePanel();
    const newer = refreshOpenDevicePanel();
    reads[1]?.answer({ value: panel('newest') });
    await newer;
    reads[0]?.answer({ value: panel('older') });
    await older;
    expect(useRack.getState().panel?.name).toBe('newest');
  });

  it('⛔ closes when the device is gone — an undo took the insert back', async () => {
    openOn('track-1');
    const refreshing = refreshOpenDevicePanel();
    reads[0]?.answer({ error: 'there is no such device on that track' });
    await refreshing;
    expect(useRack.getState().panel).toBeUndefined();
    expect(useRack.getState().panelFor).toBeUndefined();
  });

  it('⚠ asks for nothing when no panel is open', async () => {
    openOn('track-1');
    useRack.setState({ panel: undefined, panelFor: undefined });
    await refreshOpenDevicePanel();
    expect(reads).toEqual([]);
  });
});
