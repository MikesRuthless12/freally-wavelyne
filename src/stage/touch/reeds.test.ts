/**
 * ⛔ The free reeds on their real models and the real hands (Phase M14.2, TASK-953): the hands go
 * to what they press — an accordion's right hand down its keyboard, its left to its bass buttons,
 * a melodica's right hand along its keys — each pressing finger's pad on its key; the bellows open
 * at an even pace, their folds spread between the boards; the harmonica carried past the mouth.
 */
import * as THREE from 'three';
import { beforeAll, describe, expect, it, vi } from 'vitest';

import type { HandPlan, TouchEvent } from '../../bindings/score';
import { msPerTick } from '../../score/state/transport';
import { parseHands } from '../../score/test/models';
import { driver, type HandDriver } from '../hands/pose';
import type { Finger } from '../hands/rig';
import type * as PianoLoadModule from '../pianos/load';
import { heldSong, slideAt } from './held';
import { TouchLayer } from './layer';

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

const BPM = 120;
const MS = msPerTick(BPM);
const FINGER: Record<number, Finger> = {
  1: 'thumb',
  2: 'index',
  3: 'middle',
  4: 'ring',
  5: 'little',
};

function press(
  tick: number,
  part: string,
  hand: 'left' | 'right',
  finger: number,
  len = 480,
): TouchEvent {
  return {
    noteId: tick + finger,
    startTick: tick,
    lenTicks: len,
    pitch: 60,
    vel: 100,
    hand,
    finger,
    part,
    action: 'press',
    at: 0,
  };
}

const bellows = (tick: number, at: number): TouchEvent => ({
  ...press(tick, 'slide', 'left', 0),
  action: 'bellows',
  at,
});

const plan = (touches: TouchEvent[]) => ({ touches }) as unknown as HandPlan;

/** The pad of `side`'s `finger`, in the world. */
function padOf(side: 'left' | 'right', finger: Finger): THREE.Vector3 {
  const chain = drivers[side].rig.fingers[finger];
  chain.bones[2].updateWorldMatrix(true, false);
  return chain.pad.clone().applyMatrix4(chain.bones[2].matrixWorld);
}

describe('⛔ the free reeds (TASK-953)', () => {
  it('moves the bellows at an even pace from one place to the next', () => {
    const song = heldSong([bellows(0, 0.2), bellows(960, 0.6)], BPM);
    expect(slideAt(song, 0)).toBeCloseTo(0.2, 6);
    expect(slideAt(song, 480 * MS)).toBeCloseTo(0.4, 6);
    expect(slideAt(song, 960 * MS)).toBeCloseTo(0.6, 6);
  });

  it.each([
    [
      'accordion',
      [
        [0, 'wkey_k072', 'right', 3],
        [0, 'wkey_k076', 'right', 5],
        [0, 'wkey_b00', 'left', 3],
        [960, 'wkey_k091', 'right', 4],
        [960, 'wkey_b07', 'left', 3],
      ],
    ],
    [
      'melodica',
      [
        [0, 'wkey_k060', 'right', 1],
        [0, 'wkey_k064', 'right', 3],
        [960, 'wkey_k081', 'right', 3],
      ],
    ],
    [
      'bandoneon',
      [
        [0, 'wkey_k067', 'right', 2],
        [0, 'wkey_k043', 'left', 3],
        [960, 'wkey_k088', 'right', 3],
      ],
    ],
  ] as const)(
    'on the real %s: each hand goes to its chord, each pressing pad on its key',
    async (id, touches) => {
      const layer = new TouchLayer();
      const model = await layer.load(id);
      layer.setSong(
        plan(touches.map(([tick, part, hand, finger]) => press(tick, part, hand, finger))),
        BPM,
      );
      for (const at of [0, 960]) {
        layer.update(at * MS + 100);
        layer.poseHands(drivers);
        model.root.updateMatrixWorld(true);
        for (const [tick, part, hand, finger] of touches) {
          if (tick !== at) continue;
          const spot = model.held!.presses.get(part)!.contact.getWorldPosition(new THREE.Vector3());
          expect(padOf(hand, FINGER[finger]!).distanceTo(spot), `${hand} on ${part}`).toBeLessThan(
            0.012,
          );
        }
      }
    },
  );

  it('on the real accordion: the bellows open, the bass board and its hand going with them, the folds between', async () => {
    const layer = new TouchLayer();
    const model = await layer.load('accordion');
    const board = model.root.getObjectByName('bass_box')!;
    const fold = model.root.getObjectByName('stretch_7_14')!;
    const x = (node: THREE.Object3D) => {
      model.root.updateMatrixWorld(true);
      return node.getWorldPosition(new THREE.Vector3()).x;
    };
    const closed = [x(board), x(fold)];
    layer.setSong(plan([bellows(0, 1), press(0, 'wkey_b00', 'left', 3, 960)]), BPM);
    layer.update(100);
    const open = [x(board), x(fold)];
    const travel = closed[0]! - open[0]!;
    expect(travel).toBeGreaterThan(0.1);
    // The middle fold half the board's way.
    expect(closed[1]! - open[1]!).toBeCloseTo(travel / 2, 4);
    layer.poseHands(drivers);
    const spot = model.held!.presses.get('wkey_b00')!.contact.getWorldPosition(new THREE.Vector3());
    expect(padOf('left', 'middle').distanceTo(spot)).toBeLessThan(0.012);
  });

  it('on the real harmonica: the note’s hole carried to the mouth', async () => {
    const layer = new TouchLayer();
    const model = await layer.load('harmonica');
    const hole = (i: number) => {
      model.root.updateMatrixWorld(true);
      return model.root.getObjectByName(`hole_${i}`)!.getWorldPosition(new THREE.Vector3()).x;
    };
    const mouth = hole(0);
    layer.setSong(plan([{ ...press(0, 'slide', 'right', 0, 960), action: 'slide', at: 1 }]), BPM);
    layer.update(200);
    expect(hole(9)).toBeCloseTo(mouth, 4);
  });
});
