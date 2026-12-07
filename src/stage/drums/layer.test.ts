/**
 * The drum kit on stage against its model (`public/models/drumkit.glb`): every node it moves is
 * found, and moved the model's way — the beater's felt on the kick's head and each stick's
 * contact on its zone node at the hit, the hats up their stand, a head dipping, a cymbal
 * swinging (and not under Reduce motion), the feet on their pedals — and the whole kit mirrored
 * for a left-handed drummer, its wordmark and its sheets' anchors the right way round.
 */

import * as THREE from 'three';
import { beforeAll, describe, expect, it, vi } from 'vitest';

import type { KitEvent, KitPlan } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import {
  BRUSH,
  HIHAT,
  KICK_BEATER,
  REST,
  RODS,
  STICK,
  ZONES,
  toStage,
  zoneNode,
  zoneOf,
} from './layout';
import { DrumKitLayer } from './layer';
import { kitSong } from './pose';
import type * as PianoLoadModule from '../pianos/load';

/** The kit read from disk, as the stage would load it (jsdom decodes no images). */
vi.mock('../pianos/load', async (importOriginal) => {
  const actual = await importOriginal<typeof PianoLoadModule>();
  const { modelBytes, withoutImages } = await import('../../score/test/glb');
  const { GLTFLoader } = await import('three/addons/loaders/GLTFLoader.js');
  return {
    ...actual,
    stageCopy: async (id: string) =>
      (await new GLTFLoader().parseAsync(withoutImages(modelBytes(id)), '')).scene,
  };
});

const BPM = 100;
const LOOP = 4 * 3840;
const ms = msPerTick(BPM);

function event(
  tick: number,
  piece: KitEvent['piece'],
  limb: KitEvent['limb'],
  technique: KitEvent['technique'],
  noteId: number,
  vel = 100,
): KitEvent {
  return {
    noteId,
    startTick: tick,
    pitch: 38,
    vel,
    piece,
    limb,
    stroke: 'full',
    technique,
    level: 'normal',
    heightCm: 15,
    layered: [],
  };
}

/** A bar of each: the kick, the snare, a rimshot, a cross-stick, the hats opening, a crash, the ride's bell, a tom, the china. */
const PLAN: KitPlan = {
  events: [
    event(0, 'kick', 'rightFoot', 'heelUp', 0, 120),
    event(0, 'hatClosed', 'rightHand', 'bow', 1),
    event(960, 'snare', 'leftHand', 'normal', 2),
    event(1920, 'rimshot', 'leftHand', 'rimshot', 3),
    event(2880, 'crossStick', 'leftHand', 'crossStick', 4),
    event(3840, 'hatOpen', 'rightHand', 'edge', 5),
    event(4800, 'crashRight', 'rightHand', 'edge', 6, 127),
    event(5760, 'rideBell', 'rightHand', 'bell', 7),
    event(6720, 'tom3', 'leftHand', 'normal', 8),
    event(7680, 'china', 'rightHand', 'edge', 9),
    event(8640, 'tom1', 'leftHand', 'normal', 10),
    event(9600, 'cowbell', 'rightHand', 'normal', 11),
    event(10560, 'crashLeft', 'leftHand', 'edge', 12),
  ],
  hats: [
    { tick: 0, open: 0 },
    { tick: 3744, open: 0 },
    { tick: 3840, open: 1 },
    { tick: 4700, open: 1 },
    { tick: 4800, open: 0 },
  ],
  implement: 'sticks',
  doublePedal: false,
  notOnKit: [],
  unplayable: [],
};

let layer: DrumKitLayer;
let lefty: DrumKitLayer;
beforeAll(async () => {
  layer = new DrumKitLayer();
  await layer.load();
  layer.setSong(kitSong(PLAN, BPM, LOOP));
  lefty = new DrumKitLayer();
  lefty.setLeftHanded(true);
  await lefty.load();
  const mirrored: KitPlan = {
    ...PLAN,
    events: PLAN.events.map((e) => ({
      ...e,
      limb: (
        {
          rightHand: 'leftHand',
          leftHand: 'rightHand',
          rightFoot: 'leftFoot',
          leftFoot: 'rightFoot',
        } as const
      )[e.limb],
    })),
  };
  lefty.setSong(kitSong(mirrored, BPM, LOOP, true));
});

const world = (node: THREE.Object3D, local: THREE.Vector3) => {
  node.updateWorldMatrix(true, false);
  return local.clone().applyMatrix4(node.matrixWorld);
};
const named = (l: DrumKitLayer, name: string) => l.root!.getObjectByName(name)!;
const zoneOnStage = (l: DrumKitLayer, id: keyof typeof ZONES) =>
  named(l, zoneNode(id)).getWorldPosition(new THREE.Vector3());

describe('the drum kit on stage (PRD FR-148, FR-150)', () => {
  it('strikes the kick’s head with the beater’s felt at a kick, and rests it back', () => {
    layer.update(0, false);
    const face = world(
      named(layer, 'kick_beater'),
      new THREE.Vector3(0, KICK_BEATER.length, -KICK_BEATER.felt),
    );
    expect(face.distanceTo(zoneOnStage(layer, 'kick'))).toBeLessThan(0.01);
    expect(layer.report.beater).toEqual(face.toArray().map((v): unknown => expect.closeTo(v, 4)));
    layer.update(600, false);
    const rest = world(
      named(layer, 'kick_beater'),
      new THREE.Vector3(0, KICK_BEATER.length, -KICK_BEATER.felt),
    );
    // At rest the felt stands about ten centimetres off the head.
    expect(rest.distanceTo(zoneOnStage(layer, 'kick'))).toBeGreaterThan(0.08);
  });

  it('lands each stick’s contact on its zone node at its hit', () => {
    for (const e of PLAN.events) {
      const zone = zoneOf(e);
      if (!zone) continue;
      layer.update(e.startTick * ms, false);
      const hand = e.limb === 'rightHand' ? 'right' : 'left';
      const stick = named(layer, `stick_${hand}`);
      // The implement's tip runs along its local −z, its axis a stick's radius over the zone.
      const report = layer.report[hand];
      const node = zoneOnStage(layer, zone);
      // The hats' zones ride up with the top cymbal.
      if (zone.startsWith('hihat'))
        node.y += layer.root!.getObjectByName('hihat_top')!.position.y - HIHAT.closed;
      expect(new THREE.Vector3(...report.contact).distanceTo(node), `${e.piece}`).toBeLessThan(
        0.01,
      );
      expect(report.piece).toBe(e.piece);
      if (zone !== 'snare_rim' && zone !== 'cross_stick') {
        const tip = world(stick, new THREE.Vector3(0, 0, -(STICK.length - STICK.fulcrum)));
        expect(tip.distanceTo(node), `${e.piece}'s tip`).toBeLessThan(0.012);
      }
    }
  });

  it('raises the hats’ top cymbal up its stand as the pedal opens, its pedal with it', () => {
    layer.update(0, false);
    const top = named(layer, 'hihat_top');
    const pedal = named(layer, 'hihat_pedal');
    expect(top.position.y).toBeCloseTo(HIHAT.closed, 6);
    const closed = pedal.quaternion.clone();
    layer.update(4000 * ms, false);
    expect(top.position.y).toBeCloseTo(HIHAT.open, 6);
    expect(pedal.quaternion.angleTo(closed)).toBeGreaterThan(0.05);
  });

  it('dips a head under its stroke and lets it back within a few tens of milliseconds', () => {
    const head = named(layer, 'snare_head');
    layer.update(960 * ms + 10, false);
    expect(head.position.y).toBeLessThan(-0.001);
    layer.update(960 * ms + 120, false);
    expect(head.position.y).toBeGreaterThan(-0.0002);
  });

  it('swings a crash after it is struck — but not under Reduce motion', () => {
    const crash = named(layer, 'crash_right');
    layer.update(0, false);
    const rest = crash.quaternion.clone();
    layer.update(4800 * ms + 120, false);
    expect(crash.quaternion.angleTo(rest)).toBeGreaterThan(0.01);
    layer.update(4800 * ms + 120, true);
    expect(crash.quaternion.angleTo(rest)).toBeLessThan(1e-9);
  });

  /**
   * ⛔ Real shoes on the drummer's feet (the owner, 2026-10-31: *"can i get real looking shoes
   * instead of nothing for the actual shoes like hi-tops"*, *"with the laces and all"*): a plain
   * near-black shoe on the dark rug read as nothing. Each foot wears a hi-top, its shaft up past
   * the ankle, black canvas on a white rubber sole, laced in white through metal eyelets.
   */
  it('dresses each foot in a laced hi-top on a white sole', () => {
    for (const side of ['right', 'left'] as const) {
      const foot = named(layer, `foot_${side}`);
      const materials = new Map<string, THREE.MeshStandardMaterial>();
      foot.traverse((obj) => {
        const mesh = obj as THREE.Mesh;
        if (mesh.isMesh) {
          const material = mesh.material as THREE.MeshStandardMaterial;
          materials.set(material.name, material);
        }
      });
      for (const name of ['shoe_upper', 'shoe_midsole', 'lace', 'eyelet', 'sock'])
        expect(materials.has(name), `${side} foot: ${name}`).toBe(true);
      const hsl = { h: 0, s: 0, l: 0 };
      expect(materials.get('shoe_midsole')!.color.getHSL(hsl).l, 'a white sole').toBeGreaterThan(
        0.75,
      );
      expect(materials.get('lace')!.color.getHSL(hsl).l, 'white laces').toBeGreaterThan(0.75);
      expect(materials.get('shoe_upper')!.color.getHSL(hsl).l, 'a black upper').toBeLessThan(0.15);
      expect(materials.get('eyelet')!.metalness, 'metal eyelets').toBeGreaterThan(0.5);
      // The shaft past the ankle: the shoe stands 8 cm over its ankle joint, the sock above it.
      foot.updateWorldMatrix(true, true);
      const ankle = foot.getWorldPosition(new THREE.Vector3());
      const top = new THREE.Box3().setFromObject(foot).max.y;
      expect((top - ankle.y) * 1000, `${side} shoe over its ankle (mm)`).toBeGreaterThan(70);
    }
  });

  it('keeps the feet on their pedals: the kick foot rides its board down, its heel up for a loud kick', () => {
    const foot = named(layer, 'foot_right');
    const toes = named(layer, 'foot_right_toes');
    layer.update(1500, false);
    const ankle = foot.position.clone();
    // Heel up for the kick at velocity 120: the ankle lifted off the board, the toes bent back.
    layer.update(-40, false);
    expect(foot.position.y).toBeGreaterThan(ankle.y + 0.01);
    expect(toes.quaternion.angleTo(new THREE.Quaternion())).toBeGreaterThan(0.1);
    // The ball stays on the board as it goes down.
    const pedal = named(layer, 'kick_pedal');
    for (const t of [-60, -30, 0]) {
      layer.update(t, false);
      const ball = world(toes, new THREE.Vector3());
      const board = pedal.getWorldPosition(new THREE.Vector3());
      const along = new THREE.Vector3(0, 0, -1).applyQuaternion(pedal.quaternion);
      const up = new THREE.Vector3(0, 1, 0).applyQuaternion(pedal.quaternion);
      const height = ball.clone().sub(board).dot(up);
      expect(height, `${t}`).toBeCloseTo(0.0448, 2);
      expect(ball.clone().sub(board).dot(along)).toBeGreaterThan(0.1);
    }
  });

  it.each([
    ['brushes', 'brush', BRUSH],
    ['rods', 'rods', RODS],
  ] as const)(
    'puts the %s in the hands, the sticks back across the floor tom',
    async (implement, node, kind) => {
      const held = new DrumKitLayer();
      await held.load();
      held.setSong(kitSong({ ...PLAN, implement }, BPM, LOOP));
      const snare = PLAN.events.find((e) => e.piece === 'snare')!;
      held.update(snare.startTick * ms, false);
      const left = named(held, `${node}_left`);
      const tip = world(left, new THREE.Vector3(0, 0, -(kind.length - kind.fulcrum)));
      expect(tip.distanceTo(zoneOnStage(held, 'snare'))).toBeLessThan(0.012);
      // The sticks where they rest as built.
      const stick = named(held, 'stick_left');
      expect(stick.position.distanceTo(toStage(REST.stick_left.at))).toBeLessThan(1e-6);
    },
  );

  it('mirrors the kit for a left-handed drummer, its wordmark and its sheets’ anchors the right way round', () => {
    expect(named(lefty, 'kit').getWorldPosition(new THREE.Vector3()).x).toBe(0);
    const kick = zoneOnStage(lefty, 'kick');
    expect(kick.x).toBeCloseTo(-toStage(ZONES.kick).x, 6);
    const det = (n: THREE.Object3D) => {
      n.updateWorldMatrix(true, false);
      return n.matrixWorld.determinant();
    };
    expect(det(named(lefty, 'kick_wordmark'))).toBeGreaterThan(0);
    for (const name of ['sheet_anchor_front', 'sheet_anchor_top'])
      expect(det(lefty.anchors!.getObjectByName(name)!), name).toBeGreaterThan(0);
    // The desk's anchor stands where the mirrored desk's does.
    const desk = named(lefty, 'music_desk').getWorldPosition(new THREE.Vector3());
    const anchor = lefty
      .anchors!.getObjectByName('sheet_anchor_front')!
      .getWorldPosition(new THREE.Vector3());
    expect(anchor.distanceTo(desk)).toBeLessThan(0.05);
    expect(anchor.x).toBeGreaterThan(0.5);
    // The drummer's left hand on the hats, mirrored: the report the right-handed one's mirror.
    for (const e of PLAN.events) {
      if (!zoneOf(e)) continue;
      layer.update(e.startTick * ms, false);
      lefty.update(e.startTick * ms, false);
      const right = layer.report[e.limb === 'rightHand' ? 'right' : 'left'];
      const left = lefty.report[e.limb === 'rightHand' ? 'left' : 'right'];
      expect(left.piece).toBe(right.piece);
      const [x, y, z] = right.contact;
      expect(left.contact).toEqual([-x!, y, z].map((v): unknown => expect.closeTo(v!, 9)));
    }
  });
});
