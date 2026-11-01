/**
 * The drum kit on the stage (PRD FR-148, FR-153): while the kit plays the drums it stands in the
 * pad controller's place — gliding there and back as the pianos crossfade, the song's clock
 * running on through the switch — the hands on its sticks, its sheets on its stand, its own
 * three shots, and the mirror for a left-handed drummer.
 */

import * as THREE from 'three';
import { afterEach, describe, expect, it, vi } from 'vitest';

import GENERATIONS from '../../score/test/ipc-generations.json';
import { mockKitPlan } from '../../score/test/ipc-mock-kit';
import type { HandsModel } from '../hands/rig';
import type { StageSong } from '../input';
import type { Arrangement, HandPlan } from '../../bindings/score';
import { VisualClock, msPerTick } from '../../score/state/transport';
import { Stage } from '../Stage';
import { kitShotPose } from '../camera/shots';
import { STICK } from './layout';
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
/** The real grand, pad controller and kit, and the real hands, read from disk. */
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

const arrangement = (
  GENERATIONS.records[3] as unknown as { playable: { arrangement: Arrangement } }
).playable.arrangement;

/** The loop on stage, its kit's plan with it (the plugin sends it while the kit plays). */
function song(): StageSong {
  const handPlan = {
    arrangementId: arrangement.id,
    instrument: { piano: 'grand' },
    events: [],
    frets: [],
    strokes: [],
    pads: [],
    offPads: [],
    anchors: [],
    unreachable: [],
    cost: 0,
    kit: mockKitPlan(arrangement, { leftHanded: false, openHanded: false }),
  } as unknown as HandPlan;
  return { arrangement, handPlan, match: null } as unknown as StageSong;
}

interface Internals {
  tick(now: number): void;
  running: boolean;
  camera: THREE.PerspectiveCamera;
  hands: { ready: boolean };
  pads: { root: THREE.Object3D | null };
  drumKit: { root: THREE.Object3D | null; anchors: THREE.Object3D | null };
  piano: { root: THREE.Object3D } | null;
  topAnchor: THREE.Vector3;
}

async function standing() {
  const room = document.createElement('div');
  const canvas = document.createElement('canvas');
  room.append(canvas);
  const stage = new Stage(canvas);
  stage.resize(1280, 800);
  await stage.setPiano('grand');
  const internals = stage as unknown as Internals;
  for (let i = 0; i < 200 && !internals.hands.ready; i++)
    await new Promise((r) => setTimeout(r, 5));
  // The still a switch fades out over: a 2D context to draw it with (jsdom has none).
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
    () => ({ drawImage() {} }) as unknown as RenderingContext,
  );
  const loaded = song();
  stage.setSong(loaded);
  const clock = new VisualClock();
  clock.report(
    { playing: true, tick: 0, bpm: arrangement.bpm, loopTicks: arrangement.loopTicks },
    0,
  );
  stage.setClock(clock);
  internals.running = true;
  const fades = () => room.querySelectorAll('[data-testid="stage-crossfade"]').length;
  return { stage, internals, clock, fades, loaded };
}

describe('the drum kit on the stage (PRD FR-148, FR-153)', () => {
  it('stands in the pad controller’s place while it plays the drums, gliding there and back', async () => {
    const { stage, internals, clock, fades } = await standing();
    await stage.setPads(true);
    expect(internals.pads.root!.visible).toBe(true);
    const before = fades();
    // Switched to the kit while the song plays: a glide, the kit in the pads' place.
    await stage.setKit(true);
    expect(fades()).toBe(before + 1);
    expect(internals.drumKit.root!.visible).toBe(true);
    expect(internals.pads.root!.visible).toBe(false);
    expect(internals.piano!.root.visible).toBe(false);
    // The song plays on through it: the next frame's sticks are where its moment has them.
    expect(clock.running).toBe(true);
    const ms = msPerTick(arrangement.bpm);
    const plan = song().handPlan.kit!;
    const hit = plan.events.find((e) => e.limb === 'rightHand' && e.startTick > 0)!;
    internals.tick(hit.startTick * ms);
    const sticks = stage.kitSticks();
    expect(sticks.right.piece).toBe(hit.piece);
    expect(
      new THREE.Vector3(...sticks.right.contact).distanceTo(
        new THREE.Vector3(...sticks.right.zone!),
      ),
    ).toBeLessThan(0.01);
    // And back to the machine: the pad controller again, gliding.
    await stage.setKit(false);
    expect(fades()).toBe(before + 2);
    expect(internals.pads.root!.visible).toBe(true);
    expect(internals.drumKit.root!.visible).toBe(false);
    // Off stage, the piano again — and the kit chosen with the drums off stage stands nothing.
    await stage.setPads(false);
    await stage.setKit(true);
    expect(internals.piano!.root.visible).toBe(true);
    expect(internals.drumKit.root!.visible).toBe(false);
    stage.dispose();
  });

  it('has its own shots, and its sheets on its stand facing the drummer', async () => {
    const { stage, internals } = await standing();
    await stage.setPads(true);
    await stage.setKit(true);
    for (const shot of ['front', 'top', 'side'] as const) {
      stage.setView(shot, 'reduce');
      internals.tick(0);
      const pose = kitShotPose(shot, 1280 / 800, internals.topAnchor);
      expect(internals.camera.position.distanceTo(pose.position), shot).toBeLessThan(1e-6);
    }
    // The sheets hang from the kit's own anchors (outside its mirror), the top one beyond the kick.
    const sheets = internals.drumKit.anchors!.children.find(
      (c) => c.name !== 'sheet_anchor_front' && c.name !== 'sheet_anchor_top',
    );
    expect(sheets).toBeDefined();
    expect(internals.topAnchor.z).toBeLessThan(-1);
    stage.dispose();
  });

  it('mirrors the kit and the drummer for a left-handed drummer', async () => {
    const { stage, internals } = await standing();
    // Nothing to play: the drummer at rest.
    stage.setSong(null);
    await stage.setPads(true);
    await stage.setKit(true);
    internals.tick(0);
    const right = stage.kitSticks();
    await stage.setKit(true, true);
    const model = internals.drumKit.root!.getObjectByName('kit')!;
    model.updateWorldMatrix(true, false);
    expect(model.matrixWorld.determinant()).toBeLessThan(0);
    // The hats on the drummer's right now; the side shot from the floor toms' side, the left.
    const hats = internals.drumKit
      .root!.getObjectByName('hihat_top')!
      .getWorldPosition(new THREE.Vector3());
    expect(hats.x).toBeGreaterThan(0.3);
    stage.setView('side', 'reduce');
    internals.tick(0);
    expect(internals.camera.position.x).toBeLessThan(0);
    // At rest, the left hand's stick over the hats where the right's was, mirrored.
    const left = stage.kitSticks();
    expect(left.left.tip[0]).toBeCloseTo(-right.right.tip[0]!, 6);
    stage.dispose();
  });

  /**
   * ⛔ No keyboard across the kit (the owner, 2026-10-31, the 0.9.0 window opened on the Drums
   * track: a bare 88-key keyboard stood over the snare). The keys the stage draws until a piano
   * loads were hidden only by a piano's loading; opened straight on the drums, none ever loads.
   */
  it('stands the kit with no stand-in keys, nor their names, across it when it opens on the drums', async () => {
    const canvas = document.createElement('canvas');
    document.createElement('div').append(canvas);
    const stage = new Stage(canvas);
    stage.resize(1280, 800);
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(
      () => ({ drawImage() {} }) as unknown as RenderingContext,
    );
    await stage.setPads(true);
    await stage.setKit(true);
    const parts = stage as unknown as Record<'whites' | 'blacks' | 'keySlip', THREE.Object3D> &
      Pick<Internals, 'drumKit'>;
    expect(parts.drumKit.root!.visible).toBe(true);
    for (const part of ['whites', 'blacks', 'keySlip'] as const)
      expect(parts[part].visible, `the stand-in ${part}`).toBe(false);
    // Nor their names, hanging in mid-air over the kit where the keys were.
    const labels = (stage as unknown as { labels: { mesh: THREE.Object3D } }).labels.mesh;
    expect(labels.visible, 'the stand-in keys’ names').toBe(false);
    stage.dispose();
  });

  /**
   * ⛔ The sticks in the drummer's hands (the owner, 2026-10-31, the 0.9.0 window stopped on the
   * kit after its Left-handed switch went on and off: *"the drumsticks aren't in the drummers
   * hands"*): each hand's thumb and index finger pinch the stick it holds, as drawn, at every
   * turn of the switch.
   */
  it('keeps the sticks in the drummer’s hands as Left-handed goes on and off again', async () => {
    const { stage, internals } = await standing();
    await stage.setPads(true);
    await stage.setKit(true);
    const hands = (internals.hands as unknown as { model: HandsModel }).model;
    const pinched = (lefty: boolean) => {
      internals.tick(0);
      for (const side of ['right', 'left'] as const) {
        // A left-handed drummer's right hand holds the mirrored kit's left stick.
        const held = lefty ? (side === 'right' ? 'left' : 'right') : side;
        const stick = internals.drumKit.root!.getObjectByName(`stick_${held}`)!;
        stick.updateWorldMatrix(true, false);
        const fulcrum = new THREE.Vector3().setFromMatrixPosition(stick.matrixWorld);
        const dir = new THREE.Vector3().setFromMatrixColumn(stick.matrixWorld, 2).normalize();
        for (const finger of ['thumb', 'index'] as const) {
          const chain = hands[side].fingers[finger];
          chain.bones[2].updateWorldMatrix(true, false);
          const rel = chain.pad.clone().applyMatrix4(chain.bones[2].matrixWorld).sub(fulcrum);
          const off = rel.addScaledVector(dir, -rel.dot(dir)).length() - STICK.diameter / 2;
          expect(
            Math.abs(off) * 1000,
            `left-handed ${lefty}: ${side} ${finger} off its stick's surface (mm)`,
          ).toBeLessThan(3);
        }
      }
    };
    pinched(false);
    await stage.setKit(true, true);
    pinched(true);
    await stage.setKit(true, false);
    pinched(false);
    stage.dispose();
  });
});
