/**
 * ⛔⛔ **A LESSON'S ASK FOR THE LYRIC LANE IS NOT A CLIP OPENED AGAIN** — 425.2 (F2R6).
 *
 * ▶ The ask rides the attention counter (`state/lyricLane.ts`, Rust's `lyric_lane_ask`), and
 * every window re-applied the whole attention on every move of it: the selection, and the clip
 * through the routing rule — which raises a detached editor (`windows.ts`' `apply`). So each
 * making step that asked for the lane pulled an editor with a clip open out from behind the
 * lesson and gave it the focus. ⚠ A move that only carries a new ask applies nothing; a clip
 * shared again — the same one double-clicked — still reaches the editor as it always did.
 */

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { MeterSnapshot } from '../lib/meterBridge';
import { idleSignals } from '../test/snapshot';
import { publishSnapshot, resetMetersForTest } from './meters';
import { resetPanelsForTest } from './panels';
import { DETACHABLE_IDS, type DetachableId } from './preferences';
import { useMixer } from './seam';

const asked: string[] = [];
/** What `attention` answers, per step. */
let attention: unknown;

const routed = vi.hoisted(() => [] as unknown[]);

vi.mock('../lib/backend', () => ({
  hasBackend: () => true,
  callBackend: vi.fn((name: string) => {
    asked.push(name);
    if (name === 'attention') return Promise.resolve(attention);
    return Promise.resolve(undefined);
  }),
  callBackendResult: vi.fn((name: string) => {
    asked.push(name);
    return Promise.resolve({ value: undefined, error: undefined });
  }),
}));

vi.mock('../components/editors/routing', () => ({
  openEditorFor: vi.fn((clip: unknown) => {
    routed.push(clip);
    return Promise.resolve(true);
  }),
}));

/** ⚠ The editor is out on its own window: the one a re-applied clip raises. */
const EDITOR_OUT = 1 << DETACHABLE_IDS.indexOf('editor');

function snapshot(count: number): MeterSnapshot {
  return {
    channels: [],
    overflowed: false,
    transport: { position: 0, state: 'stopped', xruns: 0, seconds: 0, countIn: 0 },
    signals: idleSignals({ attention: count, panels: EDITOR_OUT }),
  };
}

async function settle(): Promise<void> {
  for (let i = 0; i < 4; i += 1) await Promise.resolve();
}

const CLIP = { id: 'clip-1', content: 'midi', drumKit: false };

function looking(clip: unknown, asks: number, flow = false): unknown {
  return { selected: 'track-1', clip, lyricLane: { asked: asks, flow } };
}

const raised = () => asked.filter((name) => name === 'panel_detach').length;

const connected: (() => void)[] = [];

async function connect(region: DetachableId | undefined): Promise<void> {
  const { connectWindows } = await import('./windows');
  connected.push(connectWindows(region));
}

describe('⛔⛔ the attention counter, moved by a lyric ask', () => {
  beforeEach(() => {
    asked.length = 0;
    routed.length = 0;
    resetMetersForTest();
    resetPanelsForTest();
    useMixer.setState({ selected: null });
  });

  afterEach(() => {
    for (const stop of connected.splice(0)) stop();
  });

  it('⛔ a move that only carries a new ask opens nothing and raises nothing', async () => {
    await connect('editor');
    attention = looking(CLIP, 0);
    publishSnapshot(snapshot(1));
    await settle();
    expect(routed).toHaveLength(1);
    expect(raised()).toBe(1);

    // ⛔ A lesson's making step asks for the lane: the counter moves, nothing else.
    attention = looking(CLIP, 1, true);
    publishSnapshot(snapshot(2));
    await settle();
    expect(routed, 'the lyric ask opened the clip again').toHaveLength(1);
    expect(raised(), 'the lyric ask raised the detached editor over the lesson').toBe(1);
  });

  it('⛔ another clip, or the same clip shared again, still reaches the editor', async () => {
    await connect('editor');
    attention = looking(CLIP, 0);
    publishSnapshot(snapshot(1));
    await settle();

    attention = looking({ ...CLIP, id: 'clip-2' }, 0);
    publishSnapshot(snapshot(2));
    await settle();
    expect(routed).toHaveLength(2);
    expect(raised()).toBe(2);

    // ⚠ The same clip double-clicked again: `set_attention` with nothing new in it — the
    // producer bringing the detached editor forward.
    publishSnapshot(snapshot(3));
    await settle();
    expect(routed).toHaveLength(3);
    expect(raised()).toBe(3);
  });

  it('⚠ a new clip that comes with a new ask is still opened', async () => {
    await connect('editor');
    attention = looking(CLIP, 0);
    publishSnapshot(snapshot(1));
    await settle();

    attention = looking({ ...CLIP, id: 'clip-2' }, 1);
    publishSnapshot(snapshot(2));
    await settle();
    expect(routed).toHaveLength(2);
  });

  it('⚠ an attention with no ask in it (an older Rust) is applied as before', async () => {
    await connect('editor');
    attention = { selected: 'track-1', clip: CLIP };
    publishSnapshot(snapshot(1));
    await settle();
    publishSnapshot(snapshot(2));
    await settle();
    expect(routed).toHaveLength(2);
  });
});
