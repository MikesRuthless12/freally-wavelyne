/**
 * ⛔ **A METER TICK RE-RENDERS THE METERS, NOT THE STRIPS** — TASK-679D's
 * render-count check (the owner, 2026-11-14: *"fast and nimble"*).
 *
 * ▶ Sixty snapshots a second reach every window while the transport rolls. A
 * strip that subscribed to its reading — or a rack that subscribed to the
 * snapshot — would reconcile every fader, knob and insert of every strip at
 * frame rate. The selectors are primitives (`useMeterPeak`, `useMeterClipped`,
 * the reduction light in a component of its own), so a tick re-renders the
 * meter and nothing around it; this counts it rather than reading it. Coverage
 * id: `@perf.ui-frames`.
 */

import { act, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import '../../i18n';

import type { ChannelStrip as Strip } from '../../bindings/ChannelStrip';
import type * as StripModule from './ChannelStrip';
import { idleSnapshot } from '../../test/snapshot';

vi.mock('../../lib/backend', () => ({
  callBackend: vi.fn(() => Promise.resolve(undefined)),
  callBackendResult: vi.fn(() => Promise.resolve({ value: undefined })),
  hasBackend: vi.fn(() => true),
}));

/** How many times each strip rendered, by its id. */
const renders = vi.hoisted(() => new Map<number, number>());

vi.mock('./ChannelStrip', async (original) => {
  const real = await original<typeof StripModule>();
  return {
    ...real,
    ChannelStripView: (props: Parameters<typeof real.ChannelStripView>[0]) => {
      renders.set(props.strip.id, (renders.get(props.strip.id) ?? 0) + 1);
      return real.ChannelStripView(props);
    },
  };
});

const { publishSnapshot, resetMetersForTest } = await import('../../state/meters');
const { resetMixerForTest, useMixer } = await import('../../state/mixer');
const { MixerRack } = await import('./MixerRack');

function strip(id: number, slot: number): Strip {
  return {
    id,
    trackId: `0000000${String(id)}-1111-4111-8111-111111111111`,
    parentId: null,
    name: `Track ${String(id)}`,
    kind: 'audio',
    gainDb: 0,
    pan: 0,
    mute: false,
    solo: false,
    audible: true,
    meter: slot,
    input: null,
    notesFrom: null,
    monitor: false,
    armed: false,
  };
}

/** A snapshot playing at `position`, each channel at `peak`. */
function tick(position: number, peak: number): void {
  act(() => {
    publishSnapshot(
      idleSnapshot(
        {},
        {
          transport: { position, state: 'playing', xruns: 0, seconds: 0, countIn: 0 },
          channels: [0, 1, 2].map(() => ({ peak, rms: peak, frames: 128, clipped: false })),
        },
      ),
    );
  });
}

afterEach(() => {
  act(() => {
    resetMixerForTest();
    resetMetersForTest();
  });
  renders.clear();
});

describe('⛔ meter ticks and the mixer', () => {
  it('⛔ sixty ticks of moving levels re-render no strip', () => {
    render(<MixerRack />);
    act(() => {
      useMixer.setState({ strips: [strip(1, 0), strip(2, 1), strip(3, 2)], loaded: true });
    });
    const before = new Map(renders);
    expect(before.size).toBe(3);
    for (let at = 0; at < 60; at += 1) tick(at * 128, 0.1 + (at % 10) / 20);
    expect(renders).toEqual(before);
  });

  it('⚠ the count counts: a strip whose own fields changed does re-render', () => {
    render(<MixerRack />);
    act(() => {
      useMixer.setState({ strips: [strip(1, 0), strip(2, 1), strip(3, 2)], loaded: true });
    });
    const before = renders.get(1) ?? 0;
    act(() => {
      useMixer.setState((state) => ({
        strips: state.strips.map((each) => (each.id === 1 ? { ...each, gainDb: -3 } : each)),
      }));
    });
    expect(renders.get(1) ?? 0).toBeGreaterThan(before);
  });
});
