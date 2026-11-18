/**
 * ⛔ The mallets on the real marimba, in the real hands (Phase M14.2, TASK-956): every bar has its
 * strike point, a head lands on its bar at its note and the bar dips under it, and each hand
 * holds its inner mallet in the kit's own grip — the thumb's and the index finger's pads on it.
 */
import * as THREE from 'three';
import { beforeAll, describe, expect, it, vi } from 'vitest';

import type { HandPlan, TouchEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { parseHands } from '../../score/test/models';
import { driver, type HandDriver } from '../hands/pose';
import type { Finger, Side } from '../hands/rig';
import type * as PianoLoadModule from '../pianos/load';
import { TouchLayer } from './layer';

/** The real models, read from disk. */
vi.mock('../pianos/load', async (importOriginal) => {
  const actual = await importOriginal<typeof PianoLoadModule>();
  const { modelBytes, withoutImages } = await import('../../score/test/glb');
  const { GLTFLoader } = await import('three/addons/loaders/GLTFLoader.js');
  const parse = async (id: string) =>
    (await new GLTFLoader().parseAsync(withoutImages(modelBytes(id)), '')).scene;
  return { ...actual, original: parse, stageCopy: parse };
});

let drivers: { right: HandDriver; left: HandDriver };
beforeAll(async () => {
  const hands = await parseHands();
  drivers = { right: driver(hands.right), left: driver(hands.left) };
});

const BPM = 240;
const MS = msPerTick(BPM);

function touch(tick: number, pitch: number, hand: 'left' | 'right', finger = 1): TouchEvent {
  return {
    noteId: tick + pitch,
    startTick: tick,
    lenTicks: 200,
    pitch,
    vel: 100,
    hand,
    finger,
    part: `bar_${String(pitch).padStart(3, '0')}`,
    action: 'strike',
    at: 0,
  };
}

const plan = (touches: TouchEvent[]) => ({ touches }) as unknown as HandPlan;

/** Finger `finger`'s pad of `side`'s hand, now (stage). */
function pad(side: Side, finger: Finger): THREE.Vector3 {
  const chain = drivers[side].rig.fingers[finger];
  chain.bones[2].updateWorldMatrix(true, false);
  return chain.pad.clone().applyMatrix4(chain.bones[2].matrixWorld);
}

describe('⛔ the marimba on stage (TASK-956)', () => {
  it('has every bar from C2 to C7, each with its strike point, and its four mallets', async () => {
    const layer = new TouchLayer();
    const model = await layer.load('marimba');
    expect(model.parts.size).toBe(61);
    expect(model.contacts.size).toBe(61);
    for (let p = 36; p <= 96; p++) {
      const bar = `bar_${String(p).padStart(3, '0')}`;
      expect(model.parts.has(bar), bar).toBe(true);
      expect(model.contacts.has(bar), bar).toBe(true);
    }
    for (const m of ['L1', 'L2', 'R1', 'R2'] as const)
      expect(model.mallets![m].length).toBeGreaterThan(0.3);
  });

  it('lands each head on its bar at its note, the bar dipping under it', async () => {
    const layer = new TouchLayer();
    const model = await layer.load('marimba');
    layer.setSong(
      plan([touch(0, 60, 'right'), touch(480, 64, 'left'), touch(960, 67, 'right')]),
      BPM,
    );
    const bar = model.parts.get('bar_064')!;
    layer.update(0);
    const rest = bar.position.y;
    for (const [tick, part, mallet] of [
      [0, 'bar_060', 'R1'],
      [480, 'bar_064', 'L1'],
      [960, 'bar_067', 'R1'],
    ] as const) {
      layer.update(tick * MS);
      model.root.updateMatrixWorld(true);
      const at = model.contacts.get(part)!.getWorldPosition(new THREE.Vector3());
      // The head lands where the bar was struck (the bar itself just dipping under it).
      expect(layer.head(mallet).distanceTo(at), `${mallet} on ${part}`).toBeLessThan(0.004);
      // The mallet's head node, as drawn, is where the head is.
      const drawn = model.root
        .getObjectByName(`mallet_${mallet}_head`)!
        .getWorldPosition(new THREE.Vector3());
      expect(drawn.distanceTo(layer.head(mallet)), `${mallet} drawn`).toBeLessThan(0.002);
    }
    layer.update(480 * MS + 20);
    expect(bar.position.y).toBeLessThan(rest);
    layer.update(480 * MS + 400);
    expect(bar.position.y).toBeCloseTo(rest, 9);
  });

  it('holds each inner mallet in the stick grip: thumb and index pads on its shaft', async () => {
    const layer = new TouchLayer();
    const model = await layer.load('marimba');
    layer.setSong(plan([touch(0, 55, 'left'), touch(0, 72, 'right')]), BPM);
    layer.update(0);
    layer.poseHands(drivers);
    model.root.updateMatrixWorld(true);
    for (const [side, m] of [
      ['left', 'L1'],
      ['right', 'R1'],
    ] as const) {
      const node = model.mallets![m].node;
      const butt = node.getWorldPosition(new THREE.Vector3());
      const head = layer.head(m);
      const dir = head.clone().sub(butt).normalize();
      for (const finger of ['thumb', 'index'] as const) {
        const p = pad(side, finger).sub(butt);
        const along = p.dot(dir);
        const off = p.addScaledVector(dir, -along).length();
        // On the shaft, near the grip, within a finger's pad of its surface.
        expect(along, `${side} ${finger} along`).toBeGreaterThan(0);
        expect(along, `${side} ${finger} along`).toBeLessThan(0.25);
        expect(off, `${side} ${finger} off`).toBeLessThan(0.02);
      }
    }
  });
});

describe('⛔ the rest of the tuned percussion (TASK-956)', () => {
  it.each([
    ['tubularbells', 'bar_062', 'bar_072'],
    ['timpani', 'bar_000', 'bar_003'],
    ['steelpan', 'bar_060', 'bar_084'],
    ['gong', 'bar_000', 'bar_000'],
  ] as const)(
    'on the real %s: one mallet a hand, each head on its strike point at its note, rising along its face',
    async (id, low, high) => {
      const layer = new TouchLayer();
      const model = await layer.load(id);
      const strike = (tick: number, part: string, hand: 'left' | 'right'): TouchEvent => ({
        ...touch(tick, 60, hand),
        part,
      });
      layer.setSong(plan([strike(0, low, 'left'), strike(480, high, 'right')]), BPM);
      for (const [tick, part, mallet] of [
        [0, low, 'L1'],
        [480, high, 'R1'],
      ] as const) {
        layer.update(tick * MS);
        model.root.updateMatrixWorld(true);
        const contact = model.contacts.get(part)!;
        const at = contact.getWorldPosition(new THREE.Vector3());
        expect(layer.head(mallet).distanceTo(at), `${mallet} on ${part}`).toBeLessThan(0.004);
        // Just before, the head stands off the face along the face's own way out.
        layer.update(tick * MS - 40);
        model.root.updateMatrixWorld(true);
        const normal = new THREE.Vector3(0, 1, 0).applyQuaternion(
          contact.getWorldQuaternion(new THREE.Quaternion()),
        );
        const off = layer.head(mallet).clone().sub(contact.getWorldPosition(new THREE.Vector3()));
        expect(off.length(), `${mallet} off ${part}`).toBeGreaterThan(0.002);
        expect(off.normalize().dot(normal), `${mallet} along the face`).toBeGreaterThan(0.9);
      }
      // The outer mallets are never drawn: one a hand.
      for (const m of ['L2', 'R2'] as const) {
        let meshes = 0;
        model.mallets![m].node.traverse((n) => {
          if ((n as THREE.Mesh).isMesh) meshes += 1;
        });
        expect(meshes, m).toBe(0);
      }
    },
  );

  it('on the real kalimba: each thumb presses its side’s tine', async () => {
    const layer = new TouchLayer();
    const model = await layer.load('kalimba');
    const thumb = (tick: number, part: string, hand: 'left' | 'right'): TouchEvent => ({
      ...touch(tick, 60, hand, 1),
      part,
      action: 'press',
    });
    const touches = [
      thumb(0, 'wkey_t060', 'right'),
      thumb(0, 'wkey_t062', 'left'),
      thumb(480, 'wkey_t083', 'left'),
      thumb(480, 'wkey_t088', 'right'),
    ];
    layer.setSong(plan(touches), BPM);
    for (const at of [0, 480]) {
      layer.update(at * MS + 30);
      layer.poseHands(drivers);
      model.root.updateMatrixWorld(true);
      for (const t of touches.filter((x) => x.startTick === at)) {
        const spot = model.held!.presses.get(t.part)!.contact.getWorldPosition(new THREE.Vector3());
        expect(pad(t.hand, 'thumb').distanceTo(spot), `${t.hand} thumb on ${t.part}`).toBeLessThan(
          0.012,
        );
      }
    }
  });
});

describe('⛔ the hand percussion (TASK-960)', () => {
  it.each([
    ['congas', 'bar_000', 'bar_001'],
    ['bongos', 'bar_000', 'bar_001'],
    ['djembe', 'bar_000', 'bar_002'],
    ['tabla', 'bar_000', 'bar_001'],
    ['cajon', 'bar_000', 'bar_001'],
    ['darbuka', 'bar_000', 'bar_001'],
    ['framedrum', 'bar_000', 'bar_001'],
    ['handpan', 'bar_050', 'bar_067'],
  ] as const)(
    'on the real %s: each hand falls flat onto its zone at its note, its fingers on the face',
    async (id, low, high) => {
      const layer = new TouchLayer();
      const model = await layer.load(id);
      expect(model.mallets).toBeNull();
      expect(model.strikeHands).toBe(true);
      const strike = (tick: number, part: string, hand: 'left' | 'right'): TouchEvent => ({
        ...touch(tick, 60, hand),
        part,
      });
      layer.setSong(plan([strike(0, low, 'left'), strike(480, high, 'right')]), BPM);
      for (const [tick, part, side] of [
        [0, low, 'left'],
        [480, high, 'right'],
      ] as const) {
        layer.update(tick * MS);
        layer.poseHands(drivers);
        model.root.updateMatrixWorld(true);
        const contact = model.contacts.get(part)!;
        const at = contact.getWorldPosition(new THREE.Vector3());
        const normal = new THREE.Vector3(0, 1, 0).applyQuaternion(
          contact.getWorldQuaternion(new THREE.Quaternion()),
        );
        // The long fingers' pads on the face, near the zone.
        for (const finger of ['index', 'middle', 'ring'] as const) {
          const p = pad(side, finger);
          expect(
            Math.abs(p.clone().sub(at).dot(normal)),
            `${side} ${finger} on the face`,
          ).toBeLessThan(0.012);
          expect(p.distanceTo(at), `${side} ${finger} near ${part}`).toBeLessThan(0.07);
        }
      }
    },
  );

  it('on the real percussion table: each instrument struck with a stick', async () => {
    const layer = new TouchLayer();
    const model = await layer.load('perctable');
    expect(model.mallets).not.toBeNull();
    layer.setSong(
      plan([
        { ...touch(0, 60, 'left'), part: 'bar_001' },
        { ...touch(480, 60, 'right'), part: 'bar_013' },
      ]),
      BPM,
    );
    layer.update(480 * MS);
    model.root.updateMatrixWorld(true);
    const at = model.contacts.get('bar_013')!.getWorldPosition(new THREE.Vector3());
    expect(layer.head('R1').distanceTo(at)).toBeLessThan(0.004);
  });
});
