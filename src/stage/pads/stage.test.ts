/**
 * ⛔ The 16-pad controller on the stage (TASK-376; Handscore's PRD FR-136, FR-137, FR-139): the
 * real model, lit as the song hits it and fingered by the hands the plan gives, each pad its
 * layout's note — and, played live (TASK-381's pad hits), the pad under the mouse struck at once,
 * and every pad whose note a door holds lit with it.
 */

import { fireEvent } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Arrangement, HandPlan, PadEvent } from '../../bindings/score';
import { VisualClock, msPerTick } from '../../score/state/transport';
import type { StageSong } from '../input';
import { playKeys } from '../liveKeys';
import { Stage } from '../Stage';
import { shotsOf } from '../camera/order';
import type * as ThreeModule from 'three';
import type * as PianoLoadModule from '../pianos/load';
import type * as HandRigModule from '../hands/rig';

/** jsdom has no WebGL: a renderer that draws nothing. */
vi.mock('three', async (importOriginal) => {
  const three = await importOriginal<typeof ThreeModule>();
  class WebGLRenderer {
    shadowMap = { enabled: false, type: 0 };
    capabilities = { getMaxAnisotropy: () => 1 };
    render() {}
    info = { autoReset: true, reset() {}, render: { calls: 0, triangles: 0 } };
    getContext() {
      return null;
    }
    setPixelRatio() {}
    setSize() {}
    setClearColor() {}
    dispose() {}
    forceContextLoss() {}
  }
  return { ...three, WebGLRenderer };
});
vi.mock('../studio', async () => {
  const three = await import('three');
  return {
    studioEnvironment: () => new three.Texture(),
    loadStudio: () => new Promise(() => {}),
    studioFromFile: () => new three.Texture(),
  };
});
vi.mock('../pipeline', () => ({
  createPipeline: () => ({
    render() {},
    setSize() {},
    setPixelRatio() {},
    configure() {},
    dispose() {},
  }),
}));
/** The real grand and pad controller, and the real hands, read from disk. */
vi.mock('../pianos/load', async (importOriginal) => {
  const actual = await importOriginal<typeof PianoLoadModule>();
  const { modelBytes, withoutImages } = await import('../../score/test/glb');
  const { GLTFLoader } = await import('three/addons/loaders/GLTFLoader.js');
  return {
    ...actual,
    loadPiano: (id: 'grand') => actual.parsePiano(id, withoutImages(modelBytes(id))),
    stageCopy: async (id: string) =>
      (await new GLTFLoader().parseAsync(withoutImages(modelBytes(id)), '')).scene,
  };
});
/** The one door the mouse plays through (`note_play`), watched. */
const backend = vi.hoisted(() => ({
  callBackend: vi.fn((_command: string, _args?: Record<string, unknown>): Promise<unknown> =>
    Promise.resolve(undefined),
  ),
}));
vi.mock('../../lib/backend', () => backend);
vi.mock('../hands/rig', async (importOriginal) => {
  const actual = await importOriginal<typeof HandRigModule>();
  const { modelBytes, withoutImages } = await import('../../score/test/glb');
  const { GLTFLoader } = await import('three/addons/loaders/GLTFLoader.js');
  return {
    ...actual,
    loadHands: async () =>
      actual.handsFrom(
        (await new GLTFLoader().parseAsync(withoutImages(modelBytes('hands')), '')).scene,
      ),
  };
});

afterEach(() => {
  vi.restoreAllMocks();
});

/** Handscore's performance layout: the kick under both thumbs, the snare under both index fingers. */
const PERFORMANCE = [45, 36, 36, 41, 39, 38, 38, 37, 46, 42, 42, 46, 49, 50, 47, 51];

/** A hit as the finger planner plans it (`sticking::pads`). */
const hit = (
  noteId: number,
  startTick: number,
  pitch: number,
  pad: number,
  hand: 'left' | 'right',
  finger: number,
): PadEvent => ({ noteId, startTick, lenTicks: 240, pitch, vel: 112, pad, hand, finger });

/** A kick under the left thumb on beat one, the snare under the right index finger on two. */
const HITS = [hit(1, 0, 36, 1, 'left', 1), hit(2, 960, 38, 6, 'right', 2)];

function song(): StageSong {
  const arrangement = {
    id: '1',
    bpm: 120,
    loopTicks: 0,
    timeSig: [4, 4],
    parts: [],
    drums: { notes: [], muted: false, solo: false },
  } as unknown as Arrangement;
  const handPlan = {
    arrangementId: '1',
    instrument: { piano: 'grand' },
    events: [],
    frets: [],
    strokes: [],
    pads: HITS,
    offPads: [],
    anchors: [],
    unreachable: [],
    cost: 0,
  } as unknown as HandPlan;
  return { arrangement, handPlan };
}

interface Internals {
  tick(now: number): void;
  running: boolean;
  hands: { ready: boolean };
}

/** The pad controller standing in the performance layout, the clock paused at `tick`. */
async function standing(tick = 0) {
  const canvas = document.createElement('canvas');
  document.createElement('div').append(canvas);
  const stage = new Stage(canvas);
  stage.resize(1280, 800);
  const internals = stage as unknown as Internals;
  for (let i = 0; i < 200 && !internals.hands.ready; i++)
    await new Promise((r) => setTimeout(r, 5));
  // The still a switch fades out over: a 2D context to draw it with (jsdom has none).
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
    () => ({ drawImage() {} }) as unknown as RenderingContext,
  );
  stage.setSong(song());
  const clock = new VisualClock();
  clock.report({ playing: false, tick, bpm: 120, loopTicks: 0 }, 0);
  stage.setClock(clock);
  await stage.setPads(true);
  stage.setPadNotes(PERFORMANCE, getComputedStyle(document.documentElement));
  internals.running = true;
  return { stage, internals };
}

describe('⛔ the pad controller on the stage (TASK-376)', () => {
  it('lights the pad the song hits, and the finger the plan gives strikes it', async () => {
    // 40 ms after the snare: its light risen to full (`lights.ts`' RISE_MS), its finger still down.
    const tick = 960 + Math.round(40 / msPerTick(120));
    const { stage, internals } = await standing(tick);
    internals.tick(0);
    const lit = stage.padLights();
    // The snare's pad, struck now: lit; the kick's, a beat ago, dark again.
    expect(lit[6]).toBeGreaterThan(0.5);
    expect(lit.filter((light) => light > 0)).toHaveLength(1);
    expect(stage.handsState.pads.right.index).toBe(true);
    expect(stage.handsState.pads.left.thumb).toBe(false);
    stage.dispose();
  });

  it('finds the pad under the mouse, and plays it as its layout’s note', async () => {
    const { stage, internals } = await standing();
    internals.tick(0);
    for (const pad of [0, 5, 10, 15]) {
      const at = stage.padPoint(pad);
      expect(at, `pad ${pad}`).not.toBeNull();
      expect(stage.padAt(at!.x, at!.y)).toEqual({ pad, note: PERFORMANCE[pad] });
    }
    // Off the pads: nothing.
    expect(stage.padAt(2, 2)).toBeNull();
    stage.dispose();
  });

  it('⛔ strikes a pad pressed by the mouse at once, and lights every pad a held note plays', async () => {
    // Two bars on: the song's hits long faded.
    const { stage, internals } = await standing(1920 * 4);
    stage.pressPad(12, true, 1000);
    internals.tick(1040);
    expect(stage.padLights()[12]).toBeGreaterThan(0.5);
    stage.pressPad(12, false, 1100);
    // ⛔ What every door holds: the snare's note lights both its pads (the mirrored pair).
    stage.setHostPitches([38], 2000);
    internals.tick(2040);
    const lit = stage.padLights();
    expect(lit[5]).toBeGreaterThan(0.5);
    expect(lit[6]).toBeGreaterThan(0.5);
    // A note the layout has no pad for lights none.
    stage.setHostPitches([60], 4000);
    internals.tick(4400);
    expect(stage.padLights().every((light) => light === 0)).toBe(true);
    stage.dispose();
  });

  it('⛔ plays no hidden key while the pads stand: a press off a pad strikes nothing (R1-1)', async () => {
    const { stage, internals } = await standing(1920 * 4);
    // ⚠ The grand loaded and waiting, unseen, for its turn — three's raycaster ignores `visible`,
    // and its keys sit in the pads' frame.
    await stage.setPiano('grand');
    internals.tick(0);
    const canvas = document.createElement('canvas');
    const stop = playKeys(canvas, stage);
    const keys: string[] = [];
    for (let x = 0; x <= 1280; x += 32) {
      for (let y = 0; y <= 800; y += 32) {
        const key = stage.keyAt(x, y);
        if (key !== null) keys.push(`${key} at ${x},${y}`);
        // ⚠ Off a pad: the mouse plays nothing, and its ring stays plain.
        if (stage.padAt(x, y) !== null) continue;
        fireEvent.pointerDown(canvas, { pointerId: 1, button: 0, clientX: x, clientY: y });
        fireEvent.pointerUp(window, { pointerId: 1 });
      }
    }
    stop();
    expect(keys).toEqual([]);
    expect(backend.callBackend.mock.calls.filter(([command]) => command === 'note_play')).toEqual(
      [],
    );
    stage.dispose();
  });

  it('plays no pad while the piano stands', async () => {
    const { stage, internals } = await standing();
    const at = stage.padPoint(5)!;
    await stage.setPads(false);
    internals.tick(0);
    expect(stage.padAt(at.x, at.y)).toBeNull();
    expect(stage.padPoint(5)).toBeNull();
    stage.dispose();
  });
});

describe('⛔ the cameras and Auto on the drums (TASK-377)', () => {
  it('⛔ probes Auto once the pads stand, though no piano ever has, and keeps High at 60 fps', async () => {
    const { stage, internals } = await standing(1920 * 4);
    // ⚠ Handscore's probe waited for a piano: a drum track's stage never stands one.
    expect(stage.probing).toBe(true);
    for (let now = 16; stage.probing && now < 10_000; now += 16) internals.tick(now);
    expect(stage.probing).toBe(false);
    expect(stage.currentQuality).toBe('high');
    stage.dispose();
  });

  it('⛔ frames every shot of the pads and then the kit, in V’s order, the hand shots on their hands', async () => {
    const { stage, internals } = await standing(1920 * 4);
    let now = 0;
    const visit = (stand: 'pads' | 'kit') => {
      for (const shot of shotsOf(stand)) {
        stage.setView(shot, 'reduce', now);
        internals.tick((now += 16));
        expect(stage.viewState.shot, `${stand} ${shot}`).toBe(shot);
        expect(stage.viewState.moving, `${stand} ${shot}`).toBe(false);
        const followed = stage.handShotState;
        if (shot === 'hands' || shot === 'feet') {
          expect(followed.hand, `${stand} ${shot}`).not.toBeNull();
          expect(followed.aim, `${stand} ${shot}`).not.toBeNull();
        } else expect(followed.hand, `${stand} ${shot}`).toBeNull();
      }
    };
    visit('pads');
    await stage.setKit(true);
    visit('kit');
    stage.dispose();
  });
});
